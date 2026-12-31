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
    /// Bodies whose kept contacts the next step throws away.
    pub renewed: Vec<u32>,
    pub characters: Vec<String>,
}

fn made_by() -> String {
    let (system, processor) = (std::env::consts::OS, std::env::consts::ARCH);
    format!("oxijolt 2.0.1, Jolt 5.7.0, double precision, {system}, {processor}{}", maker())
}

/// Jolt's friction uses an instruction that is only roughly defined, and Intel and AMD answer it differently.
fn maker() -> String {
    #[cfg(target_arch = "x86_64")]
    {
        let id = std::arch::x86_64::__cpuid(0);
        let letters = [id.ebx, id.edx, id.ecx].into_iter().flat_map(u32::to_le_bytes).map(char::from);
        " by ".chars().chain(letters.filter(char::is_ascii_alphanumeric)).collect()
    }
    #[cfg(not(target_arch = "x86_64"))]
    String::new()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    let digit = |b: u8| char::from(b).to_digit(16).map(|d| d as u8);
    let pairs = text.as_bytes().chunks(2);
    pairs.map(|pair| Some(digit(pair[0])? << 4 | digit(*pair.get(1)?)?)).collect()
}

/// `None` if [`import`] would refuse it, as when joints that contradict each other pull beyond all sense. Then the world
/// can still be saved, only not exactly. `bodies` are all there are, `joints` are in the order of Jolt's own list.
pub fn export(
    world: &PhysicsWorld,
    bodies: &[oxijolt::BodyId],
    joints: &[JointKind],
    characters: &[oxijolt::CharacterId],
) -> Option<JoltState> {
    let characters = characters.iter().map(|id| {
        let who = world.character(*id).ok()?;
        let bytes = who.save_state().to_bytes();
        Reader(&bytes).character(point_out(who.position()))?;
        Some(hex(&bytes))
    });
    let characters = characters.collect::<Option<_>>()?;
    // SAFETY: this crate never makes a vehicle.
    let (bytes, renewed) = unsafe { world.export_state() };
    Reader(&bytes).world(vec_out(world.gravity()), known(world, bodies).ok()?, joints)?;
    Some(JoltState { made_by: made_by(), world: hex(&bytes), renewed, characters })
}

/// Of all bodies: whether they can move, and where their centres are.
fn known(world: &PhysicsWorld, ids: &[oxijolt::BodyId]) -> Result<BTreeMap<u32, (bool, DVec3)>, PhysicsError> {
    let about = |id: &oxijolt::BodyId| {
        let body = world.body(*id).map_err(invalid)?;
        let center = point_out(body.center_of_mass_position());
        Ok((id.to_raw(), (body.motion_type() != MotionType::Static, center)))
    };
    ids.iter().map(about).collect()
}

/// Whether the world took it. If not, nothing has changed. `sizes` tells about each body whether it is in one
/// piece, and how far it reaches from its origin, metres. `joints` are in the order of Jolt's own list.
pub fn import(
    world: &mut PhysicsWorld,
    sizes: &dyn Fn(oxijolt::BodyId) -> (bool, f64),
    joints: &[JointKind],
    characters: &[oxijolt::CharacterId],
    state: &JoltState,
) -> Result<bool, PhysicsError> {
    if state.made_by != made_by() {
        return Ok(false);
    }
    let bad = || invalid("can't load this save: what it kept of Jolt makes no sense");
    let bytes = unhex(&state.world).ok_or_else(bad)?;
    let ids: Vec<_> = world.body_ids().collect();
    let touches = Reader(&bytes).world(vec_out(world.gravity()), known(world, &ids)?, joints).ok_or_else(bad)?;
    let there: BTreeMap<u32, oxijolt::BodyId> = ids.into_iter().map(|id| (id.to_raw(), id)).collect();
    if !state.renewed.iter().all(|id| there.contains_key(id)) {
        return Err(bad());
    }
    for Touch { bodies: [a, b], place, turn, parts } in touches {
        // Their shapes may have changed since. Jolt won't look at their old parts: `import_state` sees to that.
        if [a, b].iter().any(|id| state.renewed.contains(id)) {
            continue;
        }
        // One may have been removed after the last step. Jolt looks for it and finds nothing.
        let (Some(a), Some(b)) = (there.get(&a), there.get(&b)) else { continue };
        let (of_a, of_b) = parts.into_iter().unzip();
        let back = -(turn.inverse() * place);
        if !known_parts(world, *a, *b, place, sizes, &of_a)? || !known_parts(world, *b, *a, back, sizes, &of_b)? {
            return Ok(false);
        }
    }
    if characters.len() != state.characters.len() {
        return Err(bad());
    }
    let people = characters.iter().zip(&state.characters).map(|(id, text)| {
        let bytes = unhex(text)?;
        Reader(&bytes).character(point_out(world.character(*id).ok()?.position()))?;
        // SAFETY: `Reader` found it complete, and the version matches.
        unsafe { oxijolt::CharacterState::from_bytes(&bytes) }
    });
    let people: Vec<_> = people.collect::<Option<_>>().ok_or_else(bad)?;
    for (id, state) in characters.iter().zip(&people) {
        world.character_mut(*id).map_err(invalid)?.restore_state(state).map_err(invalid)?;
    }
    // SAFETY: `Reader` found it complete, with exactly the bodies of this world.
    if unsafe { world.import_state(&bytes, &state.renewed) } { Ok(true) } else { Err(bad()) }
}

/// Whether a body has all these parts, near the place where the other one touched it. That is where its centre was
/// then, as seen from the centre of this one. Jolt would look up a part that isn't there somewhere in memory.
fn known_parts(
    world: &PhysicsWorld,
    id: oxijolt::BodyId,
    other: oxijolt::BodyId,
    place: DVec3,
    sizes: &dyn Fn(oxijolt::BodyId) -> (bool, f64),
    wanted: &BTreeSet<u32>,
) -> Result<bool, PhysicsError> {
    if sizes(id).0 {
        return Ok(wanted.iter().all(|part| *part == u32::MAX));
    }
    let (body, other) = (world.body(id).map_err(invalid)?, (sizes(other).1, world.body(other).map_err(invalid)?));
    let off_center = point_out(other.1.center_of_mass_position()).distance(point_out(other.1.position()));
    let near = (other.0 + off_center + 1.0, point_out(body.center_of_mass_position()) + pose(&body).rotation * place);
    // The ground can be wider than any box that Jolt makes. Then look around all of this body instead.
    let all = (sizes(id).1 + 1.0, point_out(body.position()));
    let (half, middle) = if all.0 < near.0 { all } else { near };
    let half = half.min(oxijolt::limits::MAX_SHAPE_EXTENT.into());
    let near = oxijolt::Shape::new_box(vec_in(DVec3::splat(half))).map_err(invalid)?;
    let only = |found: oxijolt::BodyId| found == id;
    let mut missing = wanted.clone();
    // Jolt overlooks a part whose middle is just that of the box, so look again from a little beside it.
    for aside in [DVec3::ZERO, DVec3::new(0.1, 0.2, 0.3)] {
        let query = CollideShape::new(&near, point_in(middle + aside), oxijolt::Quat::IDENTITY);
        let query = query.collide_with_back_faces(true);
        let found = world.collide_shape(&query, &QueryFilter::new().body_filter(&only)).map_err(invalid)?;
        let found: HashSet<u32> = found.iter().map(|hit| hit.sub_shape_id.to_raw()).collect();
        missing.retain(|part| !found.contains(part));
        if missing.is_empty() {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Two bodies that touched in the last step, and which parts of them.
struct Touch {
    bodies: [u32; 2],
    /// Where the centre of the second was and how it was turned, as seen from the first.
    place: DVec3,
    turn: DQuat,
    parts: Vec<(u32, u32)>,
}

/// As far as Jolt lets anything be, and then some for what falls in the next step.
const FARTHEST: f64 = oxijolt::limits::MAX_POSITION + 100.0;
/// Nothing is this far from where the rest of the file says it is, metres.
const SAME_PLACE: f64 = 10.0;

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

    /// Far more than any force or speed that a world can hold.
    fn floats(&mut self, count: usize) -> Option<()> {
        (0..count).try_for_each(|_| (f32::from_le_bytes(self.take()?).abs() < 1e12).then_some(()))
    }

    fn vector(&mut self) -> Option<DVec3> {
        let [x, y, z] = [self.take()?, self.take()?, self.take()?].map(|bytes| f64::from(f32::from_le_bytes(bytes)));
        Some(DVec3::new(x, y, z)).filter(|v| v.is_finite() && v.length() < 1e7)
    }

    /// A position in the world.
    fn point(&mut self) -> Option<DVec3> {
        let [x, y, z] = [self.take()?, self.take()?, self.take()?].map(f64::from_le_bytes);
        Some(DVec3::new(x, y, z)).filter(|p| p.abs().max_element() <= FARTHEST)
    }

    fn unit(&mut self, count: usize) -> Option<()> {
        let parts = (0..count).map(|_| self.take().map(f32::from_le_bytes));
        let length: f32 = parts.map(|x| x.map(|x| x * x)).sum::<Option<f32>>()?;
        ((length - 1.0).abs() < 1e-2).then_some(())
    }

    /// `bodies` are the numbers of all bodies, whether they can move, and where their centres are.
    fn world(
        mut self,
        gravity: DVec3,
        mut bodies: BTreeMap<u32, (bool, DVec3)>,
        joints: &[JointKind],
    ) -> Option<Vec<Touch>> {
        (self.take()? == [15u8]).then_some(())?;
        self.floats(1)?;
        (self.vector()? == gravity).then_some(())?;
        for _ in 0..self.word()? {
            let (moves, center) = bodies.remove(&self.word()?)?;
            let awake = self.at_most(1)?;
            (moves || awake == 0).then_some(())?;
            (self.point()?.distance(center) < SAME_PLACE).then_some(())?;
            self.unit(4)?;
            if moves {
                self.floats(12)?;
                self.point()?;
                self.floats(13)?;
                self.at_most(1)?;
            }
        }
        bodies.is_empty().then_some(())?;
        let (mut touches, mut pairs, mut keys) = (Vec::new(), HashSet::new(), HashSet::<[u32; 4]>::new());
        for _ in 0..self.word()? {
            let bodies: [u32; 2] = self.words()?;
            pairs.insert(bodies).then_some(())?;
            let place = self.vector()?;
            let turn = self.vector()?;
            let turn = DQuat::from_xyzw(turn.x, turn.y, turn.z, (1.0 - turn.length_squared()).max(0.0).sqrt());
            let turn = (turn.length() - 1.0).abs().le(&0.01).then(|| turn.normalize())?;
            let mut parts = Vec::new();
            for _ in 0..self.word()? {
                let key: [u32; 4] = self.words()?;
                (key[0] == bodies[0] && key[2] == bodies[1] && keys.insert(key)).then_some(())?;
                parts.push((key[1], key[3]));
                let points = u16::from_le_bytes(self.take()?);
                (1..=4).contains(&points).then_some(())?;
                self.floats(6 + 7 * usize::from(points))?;
            }
            touches.push(Touch { bodies, place, turn, parts });
        }
        // Contacts of swept bodies. Jolt only compares these.
        for _ in 0..self.word()? {
            keys.insert(self.words()?).then_some(())?;
        }
        (self.word()? as usize == joints.len()).then_some(())?;
        for (place, kind) in (0u32..).zip(joints) {
            // Jolt doesn't write which kind it is.
            (self.word()? == place).then_some(())?;
            self.at_most(1)?;
            match kind {
                JointKind::Hinge { .. } => {
                    self.floats(7)?;
                    (self.word()? <= 2).then_some(())?;
                    self.floats(2)?;
                }
                JointKind::Ball => self.floats(3)?,
                JointKind::Fixed => self.floats(6)?,
                JointKind::Rope { .. } => self.floats(4)?,
            }
        }
        self.0.is_empty().then_some(touches)
    }

    /// `feet` is where they are.
    fn character(mut self, feet: DVec3) -> Option<()> {
        (self.word()? <= 3).then_some(())?;
        self.words::<2>()?;
        self.point()?;
        self.floats(6)?;
        (self.point()?.distance(feet) < SAME_PLACE).then_some(())?;
        self.unit(4)?;
        self.floats(4)?;
        self.at_most(1)?;
        for _ in 0..self.word()? {
            self.words::<3>()?;
            self.point()?;
            self.floats(11)?;
            self.at_most(2)?;
            (0..4).try_for_each(|_| self.at_most(1).map(drop))?;
        }
        self.unit(3)?;
        self.0.is_empty().then_some(())
    }
}
