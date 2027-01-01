//! Things made of pieces that hold on to each other: which list a thing is made from, what its pieces weigh, and what hangs
//! together once some of it has let go. When a thing falls apart is in `sim/breaking.rs`.

use crate::*;
use eng_assets::{HeldBy, PieceList};
use std::collections::{BTreeMap, BTreeSet, HashMap};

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

/// Instead of the number of a piece.
const GROUND: u32 = u32::MAX;

/// A list of pieces, ready to be made into things. All things made from it share one.
pub(crate) struct Kit {
    pub list: PieceList,
    /// The solids of all pieces, one after the other.
    pub parts: Parts,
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
    grounded: Vec<(u32, u32)>,
    pub hash: String,
}

/// What a thing that lets go of some of its pieces falls into.
pub(crate) struct Apart {
    /// In order of their numbers. None if nothing holds it up any more.
    pub stays: Vec<u32>,
    /// What hangs together, by the lowest number in each.
    pub loose: Vec<Vec<u32>>,
}

impl Kit {
    /// Reads `<name>.pieces.ron` beside the scenario, and what its materials weigh.
    pub fn load(path: &Path, name: &str, materials: &Path) -> Result<Self, SimError> {
        let file = Scenario::beside(path, format!("{name}.pieces.ron"));
        let wrong = |message: String| SimError::Scenario { path: file.clone(), message };
        let text = std::fs::read_to_string(&file).map_err(|error| wrong(error.to_string()))?;
        let list = PieceList::read(&text).map_err(wrong)?;
        let mut densities = BTreeMap::new();
        for piece in &list.pieces {
            if !densities.contains_key(piece.of.as_str()) {
                let file = Scenario::beside(path, materials).join(format!("{}.material.ron", piece.of));
                let text = std::fs::read_to_string(&file).map_err(|error| error.to_string());
                let material = text.and_then(|text| blows::Material::read(&text)).map_err(|error| {
                    wrong(format!("piece `{}` is of `{}`: {}: {error}", piece.name, piece.of, file.display()))
                })?;
                densities.insert(piece.of.as_str(), material.density);
            }
        }
        let weight = |piece: &eng_assets::Piece| densities[piece.of.as_str()];
        let densities: Vec<_> = list.pieces.iter().map(weight).collect();
        // What they weigh is in other files, and changes how it plays just as much.
        let hash = load::hash(&(&text, &densities));
        Self::new(list, &densities, hash).map_err(wrong)
    }

    fn new(list: PieceList, densities: &[f64], hash: String) -> Result<Self, String> {
        let solids: Vec<_> = list.pieces.iter().flat_map(|piece| piece.solid.clone()).collect();
        let parts = Parts::new(solids).map_err(|error| error.to_string())?;
        let (mut first, mut of) = (vec![0], Vec::new());
        for (number, piece) in list.pieces.iter().enumerate() {
            of.resize(of.len() + piece.solid.len(), number as u32);
            first.push(of.len() as u32);
        }
        let weights = densities.iter().zip(first.windows(2)).map(|(density, solids)| {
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
        for (number, fastening) in list.fastenings.iter().enumerate() {
            let b = if let HeldBy::Piece(b) = fastening.b { b } else { GROUND };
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
        Ok(Self { list, parts, first, of, numbers, weights, begin, holds, beside, grounded, hash })
    }

    pub fn number(&self, name: &str) -> Option<u32> {
        self.numbers.get(name).copied()
    }

    /// Which piece a part of the shape belongs to.
    pub fn piece_of(&self, part: u32) -> Option<u32> {
        self.of.get(part as usize).copied()
    }

    pub fn has(&self, there: &Parts, piece: u32) -> bool {
        self.first.get(piece as usize).is_some_and(|part| there.has(*part))
    }

    /// The pieces of a thing, in order.
    pub fn pieces<'a>(&'a self, there: &'a Parts) -> impl Iterator<Item = u32> + 'a {
        // By their first solids. So what little came off something big doesn't look through all of that.
        there.numbers().filter_map(|part| {
            let piece = self.piece_of(part)?;
            (self.first[piece as usize] == part).then_some(piece)
        })
    }

    /// The solids of these pieces.
    pub fn solids(&self, pieces: &[u32]) -> Vec<u32> {
        pieces.iter().flat_map(|piece| self.first[*piece as usize]..self.first[*piece as usize + 1]).collect()
    }

    /// kg, and the middle of the weight.
    pub fn weigh(&self, pieces: impl Iterator<Item = u32>) -> (f64, DVec3) {
        weigh(pieces.map(|piece| self.weights[piece as usize]))
    }

    /// The same for a body made of them. What is too heavy or too light for physics to move, such as all of a great wall at
    /// once, moves as if it weighed the most or the least that physics takes.
    pub fn weigh_body(&self, pieces: impl Iterator<Item = u32>, kind: BodyKind) -> (f64, DVec3) {
        let (mass, center) = self.weigh(pieces);
        (if kind == BodyKind::Dynamic { mass.clamp(LEAST, MOST) } else { mass }, center)
    }

    /// The numbers of a piece's fastenings.
    pub fn holds(&self, piece: u32) -> &[u32] {
        &self.holds[self.places(piece)]
    }

    /// Where in `holds` they are.
    fn places(&self, piece: u32) -> std::ops::Range<usize> {
        self.begin[piece as usize] as usize..self.begin[piece as usize + 1] as usize
    }

    /// Makes a thing of this list, whole or as much of it as it says.
    pub fn fit(&self, body: &mut BodyDesc) -> Result<(), String> {
        let parts = match &body.shape {
            Shape::FromModel => self.parts.clone(),
            Shape::Parts(parts) => parts.known_as(&self.parts)?,
            _ => return Err("what has `pieces` needs `shape: FromModel`".into()),
        };
        let whole: usize = self.pieces(&parts).map(|piece| self.solids(&[piece]).len()).sum();
        if parts.is_empty() || whole != parts.len() {
            return Err("its shape has no whole pieces".into());
        }
        let (real, _) = self.weigh(self.pieces(&parts));
        let (mass, center) = self.weigh_body(self.pieces(&parts), body.kind);
        // Whoever makes something can make it of another size. What came off something is as it is.
        if matches!(body.shape, Shape::FromModel) && mass != real {
            return Err(format!("its pieces weigh {real} kg, and what moves must weigh from 0.01 to 10,000,000 kg"));
        }
        (body.shape, body.mass, body.center_of_mass) = (Shape::Parts(parts), mass, Some(center));
        Ok(())
    }

    /// The piece nearest to a place in the thing's own space, by the boxes around its solids. Of several, the one whose
    /// middle is nearest, and then the lowest.
    pub fn nearest(&self, there: &Parts, place: DVec3) -> Option<u32> {
        let far = |part: u32| {
            let (low, high) = there.bounds_of(part);
            (place.distance(place.clamp(low, high)), place.distance((low + high) / 2.0))
        };
        let nearer = |a: &(f64, f64), b: &(f64, f64)| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1));
        let nearest = there.numbers().map(|part| (far(part), part)).min_by(|(a, _), (b, _)| nearer(a, b));
        self.piece_of(nearest?.1)
    }

    /// Which of a thing's pieces still hang together without the fastenings in `lost`. Of what is `fixed`, whatever hangs
    /// on to the ground stays. Of all else the heaviest does, and of two as heavy the one with the lowest piece.
    ///
    /// Every fastening holds both ways, also one that only lies there. So what has nothing below it stays up as long as
    /// something lies on it that stands elsewhere.
    pub fn fall_apart(&self, there: &Parts, lost: &BTreeSet<u32>, fixed: bool) -> Apart {
        let mut holds = vec![true; self.list.fastenings.len()];
        lost.iter().for_each(|fastening| holds[*fastening as usize] = false);
        // Pieces that nobody has come to yet.
        let mut open: Vec<bool> = (0..self.weights.len() as u32).map(|piece| self.has(there, piece)).collect();
        let mut stays = Vec::new();
        if fixed {
            for (_, piece) in self.grounded.iter().filter(|(fastening, _)| holds[*fastening as usize]) {
                self.follow(*piece, &mut open, &holds, &mut stays);
            }
            self.put_in_order(&mut stays);
        }
        let mut loose = Vec::new();
        for piece in 0..open.len() as u32 {
            let mut group = Vec::new();
            self.follow(piece, &mut open, &holds, &mut group);
            if !group.is_empty() {
                self.put_in_order(&mut group);
                loose.push(group);
            }
        }
        if !fixed && !loose.is_empty() {
            let mut heaviest = (0, 0.0);
            for (place, group) in loose.iter().enumerate() {
                let (mass, _) = self.weigh(group.iter().copied());
                // The order in which equal pieces are added up may change the last digits.
                if mass > heaviest.1 * (1.0 + 1e-9) {
                    heaviest = (place, mass);
                }
            }
            stays = loose.remove(heaviest.0);
        }
        Apart { stays, loose }
    }

    /// Sorts pieces, each of which is there once. Ticking them off on a list of all is quicker, unless they are few.
    fn put_in_order(&self, pieces: &mut Vec<u32>) {
        if pieces.len() < self.weights.len() / 16 {
            return pieces.sort_unstable();
        }
        let mut among = vec![false; self.weights.len()];
        pieces.iter().for_each(|piece| among[*piece as usize] = true);
        pieces.clear();
        pieces.extend((0..).zip(&among).filter(|(_, among)| **among).map(|(piece, _)| piece));
    }

    /// Adds a piece and all that hangs on it to `found`, as far as it is still open.
    fn follow(&self, from: u32, open: &mut [bool], holds: &[bool], found: &mut Vec<u32>) {
        let mut next = found.len();
        if std::mem::take(&mut open[from as usize]) {
            found.push(from);
        }
        while let Some(piece) = found.get(next).copied() {
            next += 1;
            let places = self.places(piece);
            for (number, other) in self.holds[places.clone()].iter().zip(&self.beside[places]) {
                // The ground isn't among them.
                if open.get(*other as usize) == Some(&true) && holds[*number as usize] {
                    open[*other as usize] = false;
                    found.push(*other);
                }
            }
        }
    }
}

fn weigh(parts: impl Iterator<Item = (f64, DVec3)>) -> (f64, DVec3) {
    let (mass, sum) = parts.fold((0.0, DVec3::ZERO), |(mass, sum), (one, at)| (mass + one, sum + at * one));
    (mass, if mass > 0.0 { sum / mass } else { DVec3::ZERO })
}
