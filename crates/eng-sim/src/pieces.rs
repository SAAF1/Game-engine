//! Things made of pieces that hold on to each other: which list a thing is made from, what its pieces weigh, and what hangs
//! together once some of it has let go or broken is in `snapping.rs`. When a thing falls apart is in `sim/breaking.rs`.

use crate::snapping::Stick;
use crate::*;
use eng_assets::{HeldBy, PieceList};
use std::collections::{BTreeMap, HashMap};

/// What a piece is called for good, also once it lies about as part of something else, and whoever that belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PieceName {
    /// The thing it was made in.
    pub made_in: Name,
    /// Its number in the list that thing was made from.
    pub piece: u32,
    /// Which stretch of it, if it broke: see [`Stretches`]. 0 is the whole piece.
    #[serde(default, skip_serializing_if = "is_whole")]
    pub stretch: u32,
}

fn is_whole(stretch: &u32) -> bool {
    *stretch == 0
}

/// Gives out the numbers of stretches. Each is used once for a piece, wherever its stretches are by then: 812 breaks into
/// 812.1 and 812.2, and when 812.1 breaks again, that gives 812.3 and 812.4.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Stretches(
    /// The last number given out, by the thing it was made in and its number there.
    BTreeMap<(Name, u32), u32>,
);

impl Stretches {
    /// The names of the two stretches that this piece, or stretch of one, broke into.
    pub fn split(&mut self, broken: PieceName) -> [PieceName; 2] {
        let last = self.0.entry((broken.made_in, broken.piece)).or_default();
        *last = (*last).max(broken.stretch) + 2;
        [*last - 1, *last].map(|stretch| PieceName { stretch, ..broken })
    }
}

/// The least and the most that physics lets move, kg.
const LEAST: f64 = 0.01;
const MOST: f64 = 1e7;

/// What is too heavy or too light for physics to move, such as all of a great wall at once, moves as if it weighed the most
/// or the least that physics takes.
pub(crate) fn movable(mass: f64, kind: BodyKind) -> f64 {
    if kind == BodyKind::Dynamic { mass.clamp(LEAST, MOST) } else { mass }
}

/// Instead of the number of a piece.
const GROUND: u32 = u32::MAX;

/// A list of pieces, ready to be made into things. All things made from it share one.
pub(crate) struct Kit {
    pub list: PieceList,
    /// The solids of all pieces, one after the other.
    pub parts: Parts,
    /// The solids of each piece by itself.
    pub solids: Vec<Arc<Vec<(Pose, Shape)>>>,
    /// Where the solids of each piece begin, and where the last ones end.
    first: Vec<u32>,
    /// Of each solid, its piece.
    of: Vec<u32>,
    numbers: HashMap<String, u32>,
    /// Of each piece, kg, and the middle of its weight.
    weights: Vec<(f64, DVec3)>,
    /// Where the fastenings of each piece begin in `holds`, and where the last ones end.
    begin: Vec<u32>,
    holds: Vec<u32>,
    /// What each of `holds` goes to: another piece, or [`GROUND`].
    beside: Vec<u32>,
    /// The fastenings to the ground, each with its piece.
    pub grounded: Vec<(u32, u32)>,
    /// Of each fastening, the pieces at both ends while nothing has broken, or [`GROUND`].
    pub on: Arc<Vec<[u32; 2]>>,
    sticks: Vec<Stick>,
    materials: BTreeMap<String, blows::Material>,
    pub hash: String,
}

impl Kit {
    /// Reads `<name>.pieces.ron` beside the scenario, and what its materials weigh.
    pub fn load(path: &Path, name: &str, materials: &Path) -> Result<Self, SimError> {
        let file = Scenario::beside(path, format!("{name}.pieces.ron"));
        let wrong = |message: String| SimError::Scenario { path: file.clone(), message };
        let text = std::fs::read_to_string(&file).map_err(|error| wrong(error.to_string()))?;
        let list = PieceList::read(&text).map_err(wrong)?;
        let mut known = BTreeMap::new();
        for piece in &list.pieces {
            if !known.contains_key(&piece.of) {
                let file = Scenario::beside(path, materials).join(format!("{}.material.ron", piece.of));
                let text = std::fs::read_to_string(&file).map_err(|error| error.to_string());
                let material = text.and_then(|text| blows::Material::read(&text)).map_err(|error| {
                    wrong(format!("piece `{}` is of `{}`: {}: {error}", piece.name, piece.of, file.display()))
                })?;
                known.insert(piece.of.clone(), material);
            }
        }
        // What they are made of is in other files, and changes how it plays just as much.
        let hash = load::hash(&(&text, &known));
        Self::new(list, known, hash).map_err(wrong)
    }

    fn new(list: PieceList, materials: BTreeMap<String, blows::Material>, hash: String) -> Result<Self, String> {
        let solids = list.pieces.iter().map(|piece| Arc::new(piece.solid.clone())).collect();
        let all = list.pieces.iter().flat_map(|piece| piece.solid.clone()).collect();
        let parts = Parts::new(all).map_err(|error| error.to_string())?;
        let (mut first, mut of) = (vec![0], Vec::new());
        for (number, piece) in list.pieces.iter().enumerate() {
            of.resize(of.len() + piece.solid.len(), number as u32);
            first.push(of.len() as u32);
        }
        let weights = list.pieces.iter().zip(first.windows(2)).map(|(piece, solids)| {
            let density = materials[&piece.of].density;
            weigh((solids[0]..solids[1]).map(|part| (parts.volume(part) * density, parts.center(part))))
        });
        let weights: Vec<_> = weights.collect();
        let ends = |fastening: &eng_assets::Fastening| {
            let b = if let HeldBy::Piece(b) = fastening.b { Some(b) } else { None };
            std::iter::once(fastening.a).chain(b)
        };
        let mut begin = vec![0; list.pieces.len() + 1];
        list.fastenings.iter().flat_map(ends).for_each(|piece| begin[piece as usize + 1] += 1);
        (1..begin.len()).for_each(|i| begin[i] += begin[i - 1]);
        let mut next = begin.clone();
        let mut holds = vec![0; begin.last().map_or(0, |all| *all as usize)];
        let (mut beside, mut grounded) = (holds.clone(), Vec::new());
        let mut on = Vec::with_capacity(list.fastenings.len());
        for (number, fastening) in list.fastenings.iter().enumerate() {
            let b = if let HeldBy::Piece(b) = fastening.b { b } else { GROUND };
            on.push([fastening.a, b]);
            if b == GROUND {
                grounded.push((number as u32, fastening.a));
            }
            for (piece, other) in ends(fastening).zip([b, fastening.a]) {
                let place = &mut next[piece as usize];
                (holds[*place as usize], beside[*place as usize]) = (number as u32, other);
                *place += 1;
            }
        }
        let numbers = list.pieces.iter().enumerate().map(|(i, piece)| (piece.name.clone(), i as u32)).collect();
        let sticks = list.pieces.iter().map(Stick::of).collect();
        Ok(Self {
            list,
            parts,
            solids,
            first,
            of,
            numbers,
            weights,
            begin,
            holds,
            beside,
            grounded,
            on: Arc::new(on),
            sticks,
            materials,
            hash,
        })
    }

    pub fn number(&self, name: &str) -> Option<u32> {
        self.numbers.get(name).copied()
    }

    /// Which piece a part of the shape belongs to.
    pub fn piece_of(&self, part: u32) -> Option<u32> {
        self.of.get(part as usize).copied()
    }

    pub fn material(&self, piece: u32) -> &blows::Material {
        &self.materials[&self.list.pieces[piece as usize].of]
    }

    pub fn stick(&self, piece: u32) -> &Stick {
        &self.sticks[piece as usize]
    }

    pub fn weight(&self, piece: u32) -> (f64, DVec3) {
        self.weights[piece as usize]
    }

    /// The pieces of a thing, in order.
    fn pieces<'a>(&'a self, there: &'a Parts) -> impl Iterator<Item = u32> + 'a {
        // By their first solids. So what little came off something big doesn't look through all of that.
        there.numbers().filter_map(|part| {
            let piece = self.piece_of(part)?;
            (self.first[piece as usize] == part).then_some(piece)
        })
    }

    pub fn solids_of(&self, piece: u32) -> std::ops::Range<u32> {
        self.first[piece as usize]..self.first[piece as usize + 1]
    }

    /// kg, and the middle of the weight.
    fn weigh(&self, pieces: impl Iterator<Item = u32>) -> (f64, DVec3) {
        weigh(pieces.map(|piece| self.weights[piece as usize]))
    }

    /// The numbers of a piece's fastenings.
    pub fn holds(&self, piece: u32) -> &[u32] {
        &self.holds[self.places(piece)]
    }

    /// What each of them goes to: another piece, or what is no piece at all if that is the ground.
    pub fn beside(&self, piece: u32) -> &[u32] {
        &self.beside[self.places(piece)]
    }

    /// Where in `holds` they are.
    fn places(&self, piece: u32) -> std::ops::Range<usize> {
        self.begin[piece as usize] as usize..self.begin[piece as usize + 1] as usize
    }

    /// Makes a thing of this list, whole or as much of it as it says.
    pub fn fit(&self, body: &mut BodyDesc) -> Result<(), String> {
        let parts = match &body.shape {
            Shape::FromModel => self.parts.clone(),
            // It came off something, which has weighed it.
            Shape::Parts(parts) if parts.is_known() && parts.is_of(&self.parts) => return Ok(()),
            Shape::Parts(parts) => parts.known_as(&self.parts)?,
            _ => return Err("what has `pieces` needs `shape: FromModel`".into()),
        };
        let whole: usize = self.pieces(&parts).map(|piece| self.solids_of(piece).len()).sum();
        if parts.is_empty() || whole != parts.len() {
            return Err("its shape has no whole pieces".into());
        }
        let (real, center) = self.weigh(self.pieces(&parts));
        let mass = movable(real, body.kind);
        // Whoever makes something can make it of another size. What came off something is as it is.
        if matches!(body.shape, Shape::FromModel) && mass != real {
            return Err(format!("its pieces weigh {real} kg, and what moves must weigh from 0.01 to 10,000,000 kg"));
        }
        (body.shape, body.mass, body.center_of_mass) = (Shape::Parts(parts), mass, Some(center));
        Ok(())
    }
}

pub(crate) fn weigh(parts: impl Iterator<Item = (f64, DVec3)>) -> (f64, DVec3) {
    let (mass, sum) = parts.fold((0.0, DVec3::ZERO), |(mass, sum), (one, at)| (mass + one, sum + at * one));
    (mass, if mass > 0.0 { sum / mass } else { DVec3::ZERO })
}
