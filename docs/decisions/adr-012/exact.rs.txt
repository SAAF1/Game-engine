//! Jolt's own memory of the last step: what resting contacts and characters remember, sleep timers.
//! Only with that does a loaded world go on bit for bit.
//!
//! Jolt reads these bytes without checking them, so [`Reader`] does that first.

use crate::units::invalid;
use crate::*;
use oxijolt::{MotionType, PhysicsWorld};
use std::collections::{BTreeMap, HashSet};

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

/// Whether the world took it. If not, nothing has changed.
pub fn import(
    world: &mut PhysicsWorld,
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
    Reader(&bytes).world(ids.into_iter().map(|id| (id.to_raw(), moves(id))).collect()).ok_or_else(bad)?;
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
    fn world(mut self, mut bodies: BTreeMap<u32, bool>) -> Option<()> {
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
        // Contacts may still name a body that was removed after the last step. Jolt looks it up safely.
        let (mut pairs, mut manifolds) = (HashSet::new(), HashSet::new());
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
        (self.word()? == 0 && self.0.is_empty()).then_some(())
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
