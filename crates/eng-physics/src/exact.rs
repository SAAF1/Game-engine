//! Jolt's own memory of the last step: what resting contacts and characters remember, sleep timers.
//! Only with that does a loaded world go on bit for bit.
//!
//! Jolt reads these bytes without checking them, so [`Reader`] does that first.

use crate::units::*;
use crate::*;
use oxijolt::{CollideShape, MotionType, PhysicsWorld, QueryFilter};
use std::collections::{BTreeMap, BTreeSet, HashSet};

/// Jolt's bytes for the world, and for each character in turn.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct JoltState {
    /// Versions and settings that the bytes depend on.
    pub made_by: String,
    pub world: String,
    pub characters: Vec<String>,
}

fn made_by() -> String {
    format!("oxijolt 2.0.1, Jolt 5.7.0, double precision, {}", std::env::consts::ARCH)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    let digit = |b: u8| char::from(b).to_digit(16).map(|d| d as u8);
    let pairs = text.as_bytes().chunks(2);
    pairs.map(|pair| Some(digit(pair[0])? << 4 | digit(*pair.get(1)?)?)).collect()
}

pub fn export(world: &PhysicsWorld, characters: &[oxijolt::CharacterId]) -> Option<JoltState> {
    let characters = characters.iter().map(|id| Some(hex(&world.character(*id).ok()?.save_state().to_bytes())));
    let characters = characters.collect::<Option<_>>()?;
    Some(JoltState { made_by: made_by(), world: hex(&world.export_state()), characters })
}

/// Whether the world took it. If not, nothing has changed. `sizes` tells about each body whether it is in one
/// piece, and how far it reaches from its origin, metres.
pub fn import(
    world: &mut PhysicsWorld,
    sizes: &dyn Fn(oxijolt::BodyId) -> (bool, f64),
    characters: &[oxijolt::CharacterId],
    state: &JoltState,
) -> Result<bool, PhysicsError> {
    if state.made_by != made_by() {
        return Ok(false);
    }
    let bad = || invalid("can't load this save: what it kept of Jolt makes no sense");
    let bytes = unhex(&state.world).ok_or_else(bad)?;
    let ids: Vec<_> = world.body_ids().collect();
    let moves = |id| world.body(id).is_ok_and(|b| b.motion_type() != MotionType::Static);
    let touches = Reader(&bytes).world(ids.iter().map(|id| (id.to_raw(), moves(*id))).collect()).ok_or_else(bad)?;
    let there: BTreeMap<u32, oxijolt::BodyId> = ids.into_iter().map(|id| (id.to_raw(), id)).collect();
    for ((a, b), parts) in touches {
        // One may have been removed after the last step. Jolt looks for it and finds nothing.
        let (Some(a), Some(b)) = (there.get(&a), there.get(&b)) else { continue };
        let known = |id, other, wanted: BTreeSet<u32>| known_parts(world, id, other, sizes, &wanted);
        let (of_a, of_b) = parts.into_iter().unzip();
        if !known(*a, *b, of_a)? || !known(*b, *a, of_b)? {
            return Ok(false);
        }
    }
    if characters.len() != state.characters.len() {
        return Err(bad());
    }
    let people = state.characters.iter().map(|text| {
        let bytes = unhex(text)?;
        Reader(&bytes).character()?;
        // SAFETY: `Reader` found it complete, and the version matches.
        unsafe { oxijolt::CharacterState::from_bytes(&bytes) }
    });
    let people: Vec<_> = people.collect::<Option<_>>().ok_or_else(bad)?;
    for (id, state) in characters.iter().zip(&people) {
        world.character_mut(*id).map_err(invalid)?.restore_state(state).map_err(invalid)?;
    }
    // SAFETY: `Reader` found it complete, with exactly the bodies of this world.
    if unsafe { world.import_state(&bytes) } { Ok(true) } else { Err(bad()) }
}

/// Whether a body has all these parts, and near the other one. Jolt would look up a part that isn't there somewhere
/// in memory.
fn known_parts(
    world: &PhysicsWorld,
    id: oxijolt::BodyId,
    other: oxijolt::BodyId,
    sizes: &dyn Fn(oxijolt::BodyId) -> (bool, f64),
    wanted: &BTreeSet<u32>,
) -> Result<bool, PhysicsError> {
    if sizes(id).0 {
        return Ok(wanted.iter().all(|part| *part == u32::MAX));
    }
    let (body, other_body) = (world.body(id).map_err(invalid)?, world.body(other).map_err(invalid)?);
    // They touched at some time in the last step, and have moved since.
    let speed = vec_out(body.linear_velocity()).length() + vec_out(other_body.linear_velocity()).length();
    let half = sizes(other).1 + 1.0 + 2.0 * speed * DT;
    let near = oxijolt::Shape::new_box(vec_in(DVec3::splat(half))).map_err(invalid)?;
    let middle = pose(&other_body).position;
    let query = CollideShape::new(&near, point_in(middle), oxijolt::Quat::IDENTITY).collide_with_back_faces(true);
    let only = |found: oxijolt::BodyId| found == id;
    let found = world.collide_shape(&query, &QueryFilter::new().body_filter(&only)).map_err(invalid)?;
    let found: HashSet<u32> = found.iter().map(|hit| hit.sub_shape_id.to_raw()).collect();
    Ok(wanted.iter().all(|part| found.contains(part)))
}

/// For each pair of bodies, the parts of both that touch.
type Touches = BTreeMap<(u32, u32), Vec<(u32, u32)>>;

/// Follows the layout of Jolt's `SaveState` functions. `None` for anything they wouldn't write.
struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (now, rest) = self.0.split_first_chunk()?;
        self.0 = rest;
        Some(*now)
    }

    fn word(&mut self) -> Option<u32> {
        self.take().map(u32::from_le_bytes)
    }

    fn words<const N: usize>(&mut self) -> Option<[u32; N]> {
        let mut words = [0; N];
        words.iter_mut().try_for_each(|word| self.word().map(|found| *word = found))?;
        Some(words)
    }

    fn at_most(&mut self, most: u8) -> Option<u8> {
        self.take().map(|[b]| b).filter(|b| *b <= most)
    }

    fn floats(&mut self, count: usize) -> Option<()> {
        (0..count).try_for_each(|_| f32::from_le_bytes(self.take()?).is_finite().then_some(()))
    }

    fn doubles(&mut self, count: usize) -> Option<()> {
        (0..count).try_for_each(|_| f64::from_le_bytes(self.take()?).is_finite().then_some(()))
    }

    fn unit(&mut self, count: usize) -> Option<()> {
        let parts = (0..count).map(|_| self.take().map(f32::from_le_bytes));
        let length: f32 = parts.map(|x| x.map(|x| x * x)).sum::<Option<f32>>()?;
        ((length - 1.0).abs() < 1e-2).then_some(())
    }

    /// `bodies` are the numbers of all bodies, and whether they can move.
    fn world(mut self, mut bodies: BTreeMap<u32, bool>) -> Option<Touches> {
        (self.take()? == [15u8]).then_some(())?;
        self.floats(4)?;
        for _ in 0..self.word()? {
            let moves = bodies.remove(&self.word()?)?;
            let awake = self.at_most(1)?;
            (moves || awake == 0).then_some(())?;
            self.doubles(3)?;
            self.unit(4)?;
            if moves {
                self.floats(12)?;
                self.doubles(3)?;
                self.floats(13)?;
                self.at_most(1)?;
            }
        }
        bodies.is_empty().then_some(())?;
        let (mut pairs, mut manifolds) = (HashSet::new(), HashSet::<[u32; 4]>::new());
        for _ in 0..self.word()? {
            let pair: [u32; 2] = self.words()?;
            pairs.insert(pair).then_some(())?;
            self.floats(6)?;
            for _ in 0..self.word()? {
                let key: [u32; 4] = self.words()?;
                (key[0] == pair[0] && key[2] == pair[1] && manifolds.insert(key)).then_some(())?;
                let points = u16::from_le_bytes(self.take()?);
                (points <= 4).then_some(())?;
                self.floats(6 + 7 * usize::from(points))?;
            }
        }
        for _ in 0..self.word()? {
            manifolds.insert(self.words()?).then_some(())?;
        }
        (self.word()? == 0 && self.0.is_empty()).then_some(())?;
        let mut touches = Touches::new();
        for [a, part_of_a, b, part_of_b] in manifolds {
            touches.entry((a, b)).or_default().push((part_of_a, part_of_b));
        }
        Some(touches)
    }

    fn character(mut self) -> Option<()> {
        (self.word()? <= 3).then_some(())?;
        self.words::<2>()?;
        self.doubles(3)?;
        self.floats(6)?;
        self.doubles(3)?;
        self.unit(4)?;
        self.floats(4)?;
        self.at_most(1)?;
        for _ in 0..self.word()? {
            self.words::<3>()?;
            self.doubles(3)?;
            self.floats(11)?;
            self.at_most(2)?;
            (0..4).try_for_each(|_| self.at_most(1).map(drop))?;
        }
        self.unit(3)?;
        self.0.is_empty().then_some(())
    }
}
