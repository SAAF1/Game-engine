use crate::character::{Character, Ground, SeenFrom};
use crate::climbing::Ladder;
use crate::contacts::{Approach, Before, COLLISION_STEPS, Contacts};
use crate::joints::Joints;
use crate::parts::{Editor, least_moment};
use crate::rest::{self, Grounds, Stood};
use crate::save::Places;
use crate::units::*;
use crate::*;
use oxijolt::{Activation, BodySettings, EventSettings, MotionQuality, PhysicsWorld, QueryFilter, RayCast};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, OnceLock};

/// How far bodies may overlap at rest, metres. Jolt's own default of 20 mm is visible.
const PENETRATION_SLOP: f32 = 0.001;
/// Solver passes in each collision step. With Jolt's default of 10, stacks of five crates never stop
/// rocking on a floating hull, not even in calm water.
const VELOCITY_STEPS: u32 = 20;
/// A body this close to its target is there, metres and radians. Jolt keeps rotations in single precision.
const ARRIVED: f64 = 1e-5;
/// Radians in one collision step. Jolt leaves out anything smaller (`Body::AddRotationStep`).
const SMALLEST_TURN: f64 = 1e-6;
/// A ship that turns less than this in a step lies still, radians. It lets things creep by 0.02 mm in a minute, 5 m
/// from her middle.
const STILL: f64 = 1e-9;
/// Per second. Lets loose things that spin on the spot come to rest. Ships get none: water does that.
const LOOSE_SPIN_DAMPING: f32 = 0.05;

/// Jolt behind [`PhysicsApi`].
pub struct World {
    pub(crate) jolt: PhysicsWorld,
    pub(crate) next: u64,
    pub(crate) places: Places,
    /// Whether Jolt may merge the contacts with neighbouring parts of a body.
    pub(crate) merge_contacts: bool,
    pub(crate) bodies: BTreeMap<BodyId, Body>,
    /// Those that carry others: ships, and whatever is moved.
    pub(crate) carriers: BTreeSet<BodyId>,
    pub(crate) known: Known,
    pub(crate) characters: BTreeMap<CharacterId, Character>,
    /// A box around everyone who rests, and around where something new matters to them. `None` if nobody has looked.
    resting: Option<(DVec3, DVec3)>,
    pub(crate) ladders: BTreeMap<LadderId, Ladder>,
    seen_from: Arc<SeenFrom>,
    pub(crate) contacts: Contacts,
    /// Kinematic bodies given a target for the next step.
    pub(crate) moving: BTreeSet<BodyId>,
    /// Kinematic bodies that arrived in the last step and stop unless they get a new target.
    pub(crate) arrived: BTreeSet<BodyId>,
    /// The last target of each kinematic body that is being moved, and whether it still had to go there.
    pub(crate) targets: BTreeMap<BodyId, (Pose, bool)>,
    pub(crate) joints: Joints,
}

/// What was found out about each body, so that nobody has to ask again about those that lie still.
#[derive(Default)]
pub(crate) struct Known {
    before: Before,
    /// Who was awake before the last step.
    pub(crate) awake: Vec<BodyId>,
    /// Who was added, or moved by hand, since.
    touched: BTreeSet<BodyId>,
}

pub struct Body {
    pub jolt: oxijolt::BodyId,
    /// As it was added or last changed. Only its pose and motion are others by now. Without the shape if that is big ground.
    pub desc: BodyDesc,
    /// The checksum of big ground.
    pub ground: Option<u64>,
    /// Whether it is in one piece, and how far it reaches from its origin, metres.
    pub size: (bool, f64),
    /// The corners of a box around it, in its own space.
    pub bounds: (DVec3, DVec3),
    /// Its centre of mass as Jolt has it, in its own space.
    pub center: DVec3,
    /// How hard it is to turn about that.
    pub inertia: Inertia,
    /// Whether Jolt may merge its contacts with neighbouring parts. It can't be changed later.
    pub merges: bool,
    /// Whether it would for a new body of this shape.
    pub usual: bool,
    swept: bool,
    /// Of a flat list, how many parts it has. 0 for anything else.
    listed: u32,
    editor: Option<Editor>,
}

impl Body {
    pub fn new(jolt: oxijolt::BodyId, desc: &BodyDesc, built: &oxijolt::Shape, merges: bool) -> Self {
        let inertia = Inertia::Known(inertia_per_kg(desc.kind, built));
        Self::with_inertia(jolt, desc, merges, vec_out(built.center_of_mass()), inertia)
    }

    /// For whoever has its [`center`](Self::center) and its [`inertia`](Self::inertia) already.
    fn with_inertia(jolt: oxijolt::BodyId, desc: &BodyDesc, merges: bool, center: DVec3, inertia: Inertia) -> Self {
        let ground = shape::ground_checksum(desc);
        let shape = if ground.is_some() { Shape::FromModel } else { desc.shape.clone() };
        let (size, bounds) = (shape::size(&desc.shape), shape::bounds(&desc.shape));
        let listed = if let Shape::Compound { parts } = &desc.shape { parts.len() as u32 } else { 0 };
        // Not `desc.clone()`, which would copy a whole map.
        let desc = BodyDesc { shape, ..*desc };
        let (swept, editor) = (is_swept(&desc), None);
        Self { jolt, swept, desc, ground, size, bounds, center, inertia, merges, usual: merges, listed, editor }
    }

    /// Which of its parts a place in its shape is in, by [`Contact::parts`].
    pub fn part(&self, raw: u32) -> u32 {
        match &self.desc.shape {
            Shape::Parts(parts) => parts.part(raw),
            _ => parts::child(raw, self.listed).0,
        }
    }
}

/// How hard a body is to turn about its centre of mass, per kg, in its own space. Zero for what can't be pushed. Taken from
/// the shape and never from the body where it stands, whose last digits depend on how it is turned: a loaded world has to
/// agree.
pub enum Inertia {
    Known(DMat3),
    /// Jolt adds it up from every single part each time, and only a few joints ever ask. So a cut leaves it to them.
    Later(oxijolt::Shape, OnceLock<DMat3>),
}

impl Inertia {
    fn later(kind: BodyKind, built: oxijolt::Shape) -> Self {
        if kind == BodyKind::Dynamic { Self::Later(built, OnceLock::new()) } else { Self::Known(DMat3::ZERO) }
    }

    pub fn per_kg(&self) -> DMat3 {
        match self {
            Self::Known(inertia) => *inertia,
            Self::Later(built, inertia) => *inertia.get_or_init(|| inertia_per_kg(BodyKind::Dynamic, built)),
        }
    }
}

fn inertia_per_kg(kind: BodyKind, built: &oxijolt::Shape) -> DMat3 {
    if kind != BodyKind::Dynamic {
        return DMat3::ZERO;
    }
    let whole = built.mass_properties();
    let inertia = fattened(&whole, whole.mass).unwrap_or(whole.inertia);
    let [x, y, z] = inertia.map(|row| Vec3::from(row).as_dvec3() / f64::from(whole.mass));
    DMat3::from_cols(x, y, z)
}

/// Jolt takes nothing that turns about its length this much more easily than across it, as it can't work with numbers so far
/// apart.
const THINNEST: f64 = 6e-4;

/// The inertia of something so long and thin that Jolt would refuse it, such as a rail 40 times as long as it is thick: as if
/// it were just as thick as Jolt allows. `None` for all else.
fn fattened(own: &oxijolt::MassProperties, mass: f32) -> Option<[[f32; 3]; 3]> {
    let by = f64::from(mass) / f64::from(own.mass);
    let mut inertia = DMat3::from_cols_array_2d(&own.inertia.map(|row| row.map(|value| f64::from(value) * by)));
    let size = inertia.to_cols_array().map(|value| value * value).iter().sum::<f64>().sqrt();
    let is_straight = [inertia.x_axis.y, inertia.x_axis.z, inertia.y_axis.z] == [0.0; 3];
    if is_straight || !(size > 0.0 && size.is_finite()) {
        return None;
    }
    let least = least_moment(inertia);
    if least >= THINNEST * size {
        return None;
    }
    let more = (THINNEST * size - least).max(f64::from(oxijolt::limits::MIN_PROVIDED_INERTIA) * 2.0);
    inertia += DMat3::from_diagonal(DVec3::splat(more));
    Some(inertia.to_cols_array_2d().map(|row| row.map(|value| value as f32)))
}

/// That of a body that falls and turns.
fn fattened_in(desc: &BodyDesc, built: &oxijolt::Shape) -> Option<[[f32; 3]; 3]> {
    let is_stout = matches!(&desc.shape, Shape::Parts(parts) if parts.is_stout(THINNEST));
    let turns = desc.kind == BodyKind::Dynamic && !is_stout;
    turns.then(|| fattened(&built.mass_properties(), mass_in(desc.mass))).flatten()
}

/// Merged, things rock for ever where parts meet at an angle. The ground of a map does without the cure, also with other
/// parts beside it: it would cost several times as much there.
pub(crate) fn merges(shape: &Shape, merge_contacts: bool) -> bool {
    merge_contacts || !matches!(shape, Shape::Compound { .. } | Shape::Parts(_)) || shape.has_ground()
}

fn is_swept(desc: &BodyDesc) -> bool {
    desc.continuous && desc.kind == BodyKind::Dynamic && desc.layer != Layer::Sensor
}

impl World {
    /// # Panics
    /// If Jolt can't allocate its fixed buffers.
    pub fn new() -> Self {
        let settings = oxijolt::WorldSettings::default()
            .gravity(vec_in(-DVec3::Y * GRAVITY))
            .penetration_slop(PENETRATION_SLOP)
            .velocity_steps(VELOCITY_STEPS)
            // Results are the same with Jolt's thread pool, but for a ship and ten crates it takes
            // twice as long, and under load it prints warnings to standard output.
            .single_threaded()
            .layers(layers::table());
        let mut jolt = PhysicsWorld::new(settings).expect("Jolt accepts our fixed settings");
        jolt.set_event_settings(EventSettings::default().persisted_contacts(true));
        Self {
            seen_from: SeenFrom::listen(&mut jolt),
            jolt,
            next: 0,
            places: Places::default(),
            merge_contacts: false,
            bodies: BTreeMap::new(),
            carriers: BTreeSet::new(),
            known: Known::default(),
            characters: BTreeMap::new(),
            resting: None,
            ladders: BTreeMap::new(),
            contacts: Contacts::default(),
            moving: BTreeSet::new(),
            arrived: BTreeSet::new(),
            targets: BTreeMap::new(),
            joints: Joints::default(),
        }
    }

    /// For games with hundreds of loose things. They take less time where they lie across several
    /// parts of a body, but some never stop rocking there. See ADR-012.
    ///
    /// # Panics
    /// Like [`World::new`].
    pub fn with_merged_contacts() -> Self {
        Self { merge_contacts: true, ..Self::new() }
    }

    /// Never 0, which is what Jolt reports for bodies that aren't ours.
    pub(crate) fn next_id(&mut self) -> u64 {
        self.next += 1;
        self.next
    }

    fn get(&self, id: BodyId) -> Result<&Body, PhysicsError> {
        self.bodies.get(&id).ok_or(PhysicsError::NotFound)
    }

    pub(crate) fn get_mut(&mut self, id: BodyId) -> Result<oxijolt::BodyMut<'_>, PhysicsError> {
        let jolt = self.get(id)?.jolt;
        self.jolt.body_mut(jolt).map_err(invalid)
    }

    /// Also returns the shape that Jolt made of it.
    pub(crate) fn create(
        jolt: &mut PhysicsWorld,
        id: BodyId,
        desc: &BodyDesc,
        merges: bool,
    ) -> Result<(oxijolt::BodyId, oxijolt::Shape), PhysicsError> {
        let (shape, settings) = Self::settings(id, desc, merges)?;
        let body = jolt.create_body(&shape, &settings).map_err(refused)?;
        Ok((body, shape))
    }

    fn settings(id: BodyId, desc: &BodyDesc, merges: bool) -> Result<(oxijolt::Shape, BodySettings), PhysicsError> {
        let shape = shape::build(desc)?;
        let mut settings = match desc.kind {
            BodyKind::Static => BodySettings::new_static(),
            BodyKind::Kinematic => BodySettings::new_kinematic(),
            BodyKind::Dynamic => BodySettings::new_dynamic(),
        };
        if desc.kind != BodyKind::Static {
            let mass = mass_in(desc.mass);
            settings = match fattened_in(desc, &shape) {
                Some(inertia) => settings.mass_and_inertia(mass, oxijolt::Inertia::Tensor(inertia)),
                None => settings.mass(mass),
            };
            settings =
                settings.linear_velocity(vec_in(desc.motion.linear)).angular_velocity(vec_in(desc.motion.angular));
        }
        if is_swept(desc) {
            settings = settings.motion_quality(MotionQuality::LinearCast);
        }
        let settings = settings
            .position(point_in(desc.pose.position))
            .rotation(rotation_in(desc.pose.rotation)?)
            .object_layer(layers::object_layer(desc.layer))
            .sensor(desc.layer == Layer::Sensor)
            .friction(desc.friction)
            .restitution(desc.restitution)
            .manifold_reduction(merges)
            .linear_damping(0.0)
            .angular_damping(if desc.layer == Layer::Hull { 0.0 } else { LOOSE_SPIN_DAMPING })
            .user_data(id.0);
        Ok((shape, settings))
    }

    /// Takes note of a body that Jolt has now.
    pub(crate) fn list(&mut self, id: BodyId, mut body: Body) {
        body.editor = Editor::of(&body.desc.shape);
        if body.desc.kind == BodyKind::Kinematic
            || (body.desc.kind == BodyKind::Dynamic && body.desc.layer == Layer::Hull)
        {
            self.carriers.insert(id);
        }
        self.known.touched.insert(id);
        self.bodies.insert(id, body);
    }

    fn unlist(&mut self, id: BodyId, jolt: oxijolt::BodyId) {
        self.places.left(jolt);
        self.contacts.forget(jolt);
        self.bodies.remove(&id);
        self.carriers.remove(&id);
        self.known.before.remove(&jolt);
        self.known.touched.remove(&id);
        self.seen_from.forget(jolt);
        self.moving.remove(&id);
        self.arrived.remove(&id);
        self.targets.remove(&id);
    }

    /// One body of Jolt's takes the place of another. The contacts are left to the caller.
    fn replace(&mut self, old: oxijolt::BodyId, new: oxijolt::BodyId) -> Result<(), PhysicsError> {
        self.jolt.remove_body(old).map_err(invalid)?;
        self.places.left(old);
        self.places.taken(new);
        self.known.before.remove(&old);
        self.seen_from.forget(old);
        self.ladders.values_mut().filter(|ladder| ladder.body == old).for_each(|ladder| ladder.body = new);
        Ok(())
    }

    /// Jolt decides who sleeps by their speed in the world, so it would stop a crate for a step every
    /// now and then while the deck under it moves on slowly. A ship that floats needs no help: the
    /// forces of the water keep her awake, and whatever touches her too.
    fn keep_passengers_awake(&mut self) -> Result<(), PhysicsError> {
        let moves = |id: &&BodyId| self.targets.get(id).is_some_and(|(_, moves)| *moves);
        let carriers: BTreeSet<BodyId> = self.arrived.iter().filter(moves).copied().collect();
        if carriers.is_empty() {
            return Ok(());
        }
        let mut passengers = BTreeSet::new();
        for contact in &self.contacts.list {
            for (carrier, other) in [(contact.a, contact.b), (contact.b, contact.a)] {
                if carriers.contains(&carrier) {
                    passengers.insert(other);
                }
            }
        }
        // The same goes for whatever hangs on one.
        passengers.extend(carriers.iter().flat_map(|carrier| self.joined_to(*carrier)));
        for id in passengers {
            self.get_mut(id)?.activate();
        }
        Ok(())
    }

    /// Jolt leaves out a turn too small for it, but not the speed. A ship in a calm then says she turns when she
    /// doesn't, and everything on her creeps along with that speed. So she gets the turn of the coming step here,
    /// and so does a deck that is moved.
    fn turn_slowly(&mut self) -> Result<(), PhysicsError> {
        for body in self.carriers.iter().filter_map(|id| self.bodies.get(id)) {
            let id = body.jolt;
            let body = self.jolt.body(id).map_err(invalid)?;
            let turn = vec_out(body.angular_velocity()) * DT;
            // A smaller one is only the rest of settling down, and whoever is moved can't fall asleep.
            let left_out = turn.length() > STILL && turn.length() / f64::from(COLLISION_STEPS) <= SMALLEST_TURN;
            if !(left_out && body.is_active()) {
                continue;
            }
            let (pose, center) = (pose(&body), point_out(body.center_of_mass_position()));
            let turn = DQuat::from_scaled_axis(turn);
            let position = center + turn * (pose.position - center);
            let mut body = self.jolt.body_mut(id).map_err(invalid)?;
            let rotation = rotation_in(turn * pose.rotation)?;
            body.set_position_and_rotation(point_in(position), rotation, Activation::DontActivate).map_err(invalid)?;
        }
        Ok(())
    }

    /// Everybody awake, in our order.
    fn awake(&self) -> Vec<BodyId> {
        let ours = |body: &oxijolt::BodyPose| Some(BodyId(self.jolt.body(body.id).ok()?.user_data()));
        let mut awake: Vec<_> = self.jolt.active_body_poses().iter().filter_map(ours).collect();
        // Those of people are nobody.
        awake.retain(|id| id.0 != 0);
        awake.sort_unstable();
        awake
    }

    /// Whoever fell asleep in the last step hasn't moved since, so only they, those awake and those touched are looked at.
    fn before_step(&mut self, awake: Vec<BodyId>) {
        let look = self.known.awake.iter().chain(&awake).chain(&self.known.touched);
        let found: Vec<_> = look.filter_map(|id| self.approach(self.bodies.get(id)?)).collect();
        self.known.before.extend(found);
        self.known.awake = awake;
    }

    fn approach(&self, b: &Body) -> Option<(oxijolt::BodyId, Approach)> {
        let body = self.jolt.body(b.jolt).ok().filter(|_| b.desc.kind != BodyKind::Static)?;
        let mut motion = motion(&body);
        let start = motion.linear;
        if b.desc.kind == BodyKind::Dynamic && body.is_active() {
            motion.linear -= DVec3::Y * GRAVITY * DT;
        }
        let mass = (b.desc.kind == BodyKind::Dynamic).then_some(b.desc.mass);
        let center = point_out(body.center_of_mass_position());
        Some((b.jolt, Approach { motion, start, center, mass, swept: b.swept }))
    }

    /// Shows people where everything is now, as far as it isn't where it was.
    fn after_step(&mut self) {
        let touched = std::mem::take(&mut self.known.touched);
        let moved: Vec<_> = self.known.awake.iter().copied().chain(self.awake()).chain(touched).collect();
        self.note_moved(moved.iter().copied());
        let moved = moved.into_iter();
        let moved = moved.filter_map(|id| self.jolt.body(self.bodies.get(&id)?.jolt).ok());
        self.seen_from.set_bodies(moved);
    }
}

impl World {
    /// Something is suddenly in these places, given as the low and high corners of boxes. Whoever rests near one looks again
    /// how close it is.
    fn look_again(&mut self, mut boxes: Vec<(DVec3, DVec3)>) {
        if let Some((low, high)) = self.resting {
            boxes.retain(|(from, to)| from.cmple(high).all() && to.cmpge(low).all());
        }
        if boxes.is_empty() {
            return;
        }
        boxes.sort_by(|a, b| a.0.x.total_cmp(&b.0.x));
        let widest = boxes.iter().map(|(low, high)| high.x - low.x).fold(0.0, f64::max);
        for who in self.characters.values_mut() {
            let Some(rest) = &mut who.rest else { continue };
            let (low, high) = rest::surroundings(rest.position, who.height);
            let first = boxes.partition_point(|(at, _)| at.x < low.x - widest);
            let mut near = boxes[first..].iter().take_while(|(at, _)| at.x <= high.x);
            if near.any(|(from, to)| from.cmple(high).all() && to.cmpge(low).all()) {
                (rest.free, rest.settled) = (-1.0, false);
            }
        }
    }

    /// Where people have to look again for a body in this place, if they notice it at all.
    fn noticed(body: &Body, pose: &Pose) -> Option<(DVec3, DVec3)> {
        layers::SOLID.contains(&body.desc.layer).then(|| shape::placed(pose, body.bounds))
    }

    /// Whoever rests on this body near one of these places finds out what they stand on now.
    fn wake_those_near(&mut self, id: BodyId, places: &[(DVec3, DVec3)]) -> Result<(), PhysicsError> {
        for who in self.characters.values_mut() {
            let Some(rest) = who.rest.as_ref().filter(|rest| rest.ground == id) else { continue };
            let (low, high) = rest::surroundings(rest.position, who.height);
            if places.iter().any(|(from, to)| from.cmple(high).all() && to.cmpge(low).all()) {
                who.wake(&mut self.jolt)?;
            }
        }
        Ok(())
    }

    fn wake_those_on(&mut self, going: &BTreeSet<BodyId>) -> Result<(), PhysicsError> {
        for who in self.characters.values_mut() {
            if who.rest.as_ref().is_some_and(|rest| going.contains(&rest.ground)) {
                who.wake(&mut self.jolt)?;
            }
        }
        Ok(())
    }
}

impl World {
    /// Jolt sorts them into its trees together, which makes the next step several times as fast.
    pub(crate) fn add_all(&mut self, descs: &[&BodyDesc]) -> Vec<Result<BodyId, PhysicsError>> {
        let (mut new, mut places) = (Vec::new(), Vec::new());
        let mut create = |desc: &BodyDesc| {
            let id = BodyId(self.next_id());
            let merges = merges(&desc.shape, self.merge_contacts);
            let (shape, settings) = Self::settings(id, desc, merges)?;
            let jolt = self.jolt.create_body_detached(&shape, &settings).map_err(refused)?;
            self.places.taken(jolt);
            let body = Body::new(jolt, desc, &shape, merges);
            places.extend(Self::noticed(&body, &desc.pose));
            self.list(id, body);
            new.push(jolt);
            Ok(id)
        };
        let ids = descs.iter().map(|desc| create(desc)).collect();
        self.jolt.add_bodies(&new, Activation::Activate).expect("they were made just now and are in no world yet");
        self.look_again(places);
        ids
    }
}

/// Jolt takes only so many bodies.
pub(crate) fn refused(error: oxijolt::BodyError) -> PhysicsError {
    if matches!(error, oxijolt::BodyError::TooManyBodies) { PhysicsError::NoRoom } else { invalid(error) }
}

impl Default for World {
    fn default() -> Self {
        Self::new()
    }
}

impl PhysicsApi for World {
    fn add_body(&mut self, desc: &BodyDesc) -> Result<BodyId, PhysicsError> {
        let id = BodyId(self.next_id());
        let merges = merges(&desc.shape, self.merge_contacts);
        let (jolt, built) = Self::create(&mut self.jolt, id, desc, merges)?;
        self.places.taken(jolt);
        let body = Body::new(jolt, desc, &built, merges);
        self.look_again(Self::noticed(&body, &desc.pose).into_iter().collect());
        self.list(id, body);
        Ok(id)
    }

    fn add_bodies(&mut self, descs: &[BodyDesc]) -> Vec<Result<BodyId, PhysicsError>> {
        self.add_all(&descs.iter().collect::<Vec<_>>())
    }

    fn add_where_free(&mut self, descs: &[BodyDesc], within: &[Vec<BodyId>]) -> Vec<Result<BodyId, PhysicsError>> {
        self.add_free(descs, within)
    }

    fn change_body(&mut self, id: BodyId, new: &NewShape, pieces: &[BodyId]) -> Result<Changed, PhysicsError> {
        let known = self.get(id)?;
        let (jolt, merges) = (known.jolt, known.merges);
        let pieces = pieces.iter().map(|piece| Ok(self.get(*piece)?.jolt)).collect::<Result<Vec<_>, PhysicsError>>()?;
        let NewShape { shape, mass, center_of_mass } = new.clone();
        let desc = BodyDesc { shape, mass, center_of_mass, ..known.desc };
        let now = self.jolt.body(jolt).map_err(invalid)?;
        let (place, moving, center) = (pose(&now), motion(&now), point_out(now.center_of_mass_position()));
        // The shape of big ground isn't kept, so all of it counts as new.
        let parts = if known.ground.is_some() {
            vec![known.bounds, shape::bounds(&desc.shape)]
        } else {
            shape::changed(&known.desc.shape, &desc.shape)
        };
        let places: Vec<_> = parts.into_iter().map(|part| shape::placed(&place, part)).collect();
        let regions: Vec<_> = places.iter().map(|(low, high)| (point_in(*low), point_in(*high))).collect();
        let moves = desc.kind != BodyKind::Static;
        let wakes = if moves { Activation::Activate } else { Activation::DontActivate };
        let mass = moves.then_some(mass_in(desc.mass));
        let editor = &mut self.bodies.get_mut(&id).ok_or(PhysicsError::NotFound)?.editor;
        let built = shape::build_from(&desc, Some(editor))?;
        // Everything that can be refused is looked at before any joint is taken off.
        let farthest = places.iter().map(|(low, high)| low.abs().max(high.abs()).max_element()).fold(0.0, f64::max);
        if farthest.is_nan() || farthest > oxijolt::limits::MAX_POSITION {
            return Err(invalid("its new shape reaches out of the world"));
        }
        // With no joints, setting the shape comes first, and that looks at the same things. In a big body it takes long.
        let thin = fattened_in(&desc, &built).is_some();
        if !thin && !self.joints_on(id).is_empty() {
            self.jolt
                .body_mut(jolt)
                .map_err(invalid)?
                .check_shape_without_constraints(&built, mass)
                .map_err(invalid)?;
        }
        let built_center = vec_out(built.center_of_mass());
        let mut is = jolt;
        let lost_joints = self.without_joints(id, |world| {
            if thin {
                // Jolt takes the inertia of such a thing only for a new body.
                let linear = moving.at(place.point_to_world(built_center), center).clamp_length_max(499.0);
                let new = BodyDesc { pose: place, motion: Motion { linear, ..moving }, ..desc.clone() };
                is = Self::create(&mut world.jolt, id, &new, merges)?.0;
                world.replace(jolt, is)?;
            }
            let mut body = world.jolt.body_mut(is).map_err(invalid)?;
            if !thin {
                body.set_shape_waking_in(&built, mass, wakes, &regions).map_err(invalid)?;
            }
            // Jolt moves the centre by the difference of the two, but counts back from the new one, so its place comes out
            // a rounding error off.
            if body.position() != point_in(place.position) {
                body.set_position(point_in(place.position), Activation::DontActivate).map_err(invalid)?;
            }
            // Jolt counts its speed at the centre of mass, which may now be elsewhere.
            let new_center = point_out(world.jolt.body(is).map_err(invalid)?.center_of_mass_position());
            if moves && !thin && moving.angular != DVec3::ZERO && new_center != center {
                let speed = vec_in(moving.at(new_center, center).clamp_length_max(499.0));
                world.jolt.body_mut(jolt).map_err(invalid)?.set_linear_velocity(speed).map_err(invalid)?;
            }
            // Its joints are made again by these.
            let body = world.bodies.get_mut(&id).ok_or(PhysicsError::NotFound)?;
            (body.jolt, body.center, body.desc.mass) = (is, built_center, desc.mass);
            body.inertia = Inertia::later(desc.kind, built);
            Ok(())
        })?;
        if is == jolt {
            self.contacts.renew(jolt, &pieces);
        } else {
            self.contacts.renew(jolt, &pieces.iter().copied().chain([is]).collect::<Vec<_>>());
            self.contacts.forget(jolt);
        }
        let usual = self::merges(&desc.shape, self.merge_contacts);
        let old = self.bodies.get_mut(&id).ok_or(PhysicsError::NotFound)?;
        let (editor, inertia) = (old.editor.take(), std::mem::replace(&mut old.inertia, Inertia::Known(DMat3::ZERO)));
        let body = Body { merges, editor, ..Body::with_inertia(is, &desc, usual, built_center, inertia) };
        self.known.touched.insert(id);
        if Self::noticed(&body, &place).is_some() {
            self.wake_those_near(id, &places)?;
            self.look_again(places);
        }
        self.bodies.insert(id, body);
        Ok(Changed { center_of_mass: built_center, lost_joints })
    }

    fn remove_body(&mut self, id: BodyId) -> Result<Vec<JointId>, PhysicsError> {
        let jolt = self.get(id)?.jolt;
        self.wake_those_on(&BTreeSet::from([id]))?;
        let lost = self.let_go(&[id])?;
        self.jolt.remove_body(jolt).map_err(invalid)?;
        self.ladders.retain(|_, ladder| ladder.body != jolt);
        self.unlist(id, jolt);
        Ok(lost)
    }

    fn remove_bodies(&mut self, ids: &[BodyId]) -> Result<Vec<JointId>, PhysicsError> {
        if let [id] = ids {
            return self.remove_body(*id);
        }
        let jolt = ids.iter().map(|id| Ok(self.get(*id)?.jolt)).collect::<Result<Vec<_>, PhysicsError>>()?;
        let gone: BTreeSet<_> = jolt.iter().copied().collect();
        if gone.len() != ids.len() {
            return Err(invalid("a body can only be removed once"));
        }
        self.wake_those_on(&ids.iter().copied().collect())?;
        let lost = self.let_go(ids)?;
        self.jolt.remove_bodies(&jolt).map_err(invalid)?;
        self.ladders.retain(|_, ladder| !gone.contains(&ladder.body));
        ids.iter().zip(jolt).for_each(|(id, jolt)| self.unlist(*id, jolt));
        Ok(lost)
    }

    fn room(&self) -> usize {
        self.jolt.max_bodies().saturating_sub(self.jolt.body_count()) as usize
    }

    fn body(&self, id: BodyId) -> Result<BodyState, PhysicsError> {
        let known = self.get(id)?;
        let body = self.jolt.body(known.jolt).map_err(invalid)?;
        Ok(BodyState {
            pose: pose(&body),
            motion: motion(&body),
            center_of_mass: point_out(body.center_of_mass_position()),
            mass: (known.desc.kind == BodyKind::Dynamic).then_some(known.desc.mass),
            asleep: body.is_sleeping(),
        })
    }

    fn inverse_inertia(&self, id: BodyId) -> Result<DMat3, PhysicsError> {
        let body = self.jolt.body(self.get(id)?.jolt).map_err(invalid)?;
        let rows = body.inverse_inertia().unwrap_or_default().map(|row| Vec3::from(row).as_dvec3() / KG_PER_UNIT);
        // Rows or columns, it is symmetric.
        Ok(DMat3::from_cols(rows[0], rows[1], rows[2]))
    }

    fn set_pose(&mut self, id: BodyId, pose: Pose) -> Result<(), PhysicsError> {
        let rotation = rotation_in(pose.rotation)?;
        if self.moving.remove(&id) {
            // It was on its way somewhere, at a speed that made sense from its old place.
            self.set_motion(id, Motion::default())?;
        }
        self.look_again(Self::noticed(self.get(id)?, &pose).into_iter().collect());
        self.known.touched.insert(id);
        self.get_mut(id)?
            .set_position_and_rotation(point_in(pose.position), rotation, Activation::Activate)
            .map_err(invalid)?;
        self.wake_joined(id)
    }

    fn set_motion(&mut self, id: BodyId, motion: Motion) -> Result<(), PhysicsError> {
        if self.get(id)?.desc.kind == BodyKind::Static {
            return Ok(());
        }
        let mut body = self.get_mut(id)?;
        body.set_linear_velocity(vec_in(motion.linear)).map_err(invalid)?;
        body.set_angular_velocity(vec_in(motion.angular)).map_err(invalid)?;
        self.known.touched.insert(id);
        // A velocity set by hand lasts; one from `move_kinematic` doesn't.
        self.moving.remove(&id);
        self.arrived.remove(&id);
        self.targets.remove(&id);
        Ok(())
    }

    fn move_kinematic(&mut self, id: BodyId, target: Pose) -> Result<(), PhysicsError> {
        let rotation = rotation_in(target.rotation)?;
        let held = self.targets.get(&id).is_some_and(|(last, _)| *last == target) && {
            let now = self.body(id)?.pose;
            now.position.distance(target.position) < ARRIVED && now.rotation.angle_between(target.rotation) < ARRIVED
        };
        let mut body = self.get_mut(id)?;
        if held {
            // Rounding would leave it a tiny speed, which keeps it and all that lies on it awake.
            body.set_linear_velocity(oxijolt::Vec3::ZERO).map_err(invalid)?;
            body.set_angular_velocity(oxijolt::Vec3::ZERO).map_err(invalid)?;
        } else {
            body.move_kinematic(point_in(target.position), rotation, DT as f32).map_err(invalid)?;
            // Restarts the sleep timer. Jolt lets slow bodies sleep, which would stop this one for a step.
            body.activate();
        }
        self.targets.insert(id, (target, !held));
        self.moving.insert(id);
        Ok(())
    }

    fn add_force(&mut self, id: BodyId, force: ForceAt) -> Result<(), PhysicsError> {
        self.get_mut(id)?.add_force_at_point(force_in(force.force), point_in(force.point)).map_err(invalid)
    }

    fn add_impulse(&mut self, id: BodyId, impulse: ForceAt) -> Result<(), PhysicsError> {
        self.get_mut(id)?.add_impulse_at_point(force_in(impulse.force), point_in(impulse.point)).map_err(invalid)
    }

    fn cast_ray(&self, from: DVec3, to: DVec3, ignore: &[BodyId]) -> Option<RayHit> {
        let ignored: Vec<_> = ignore.iter().filter_map(|id| self.bodies.get(id)).map(|b| b.jolt).collect();
        let keep = |id: oxijolt::BodyId| {
            !ignored.contains(&id) && self.jolt.body(id).is_ok_and(|b| !b.is_sensor() && b.user_data() != 0)
        };
        let ray = RayCast::new(point_in(from), vec_in(to - from));
        // All hits, in a fixed order. Of several at the same distance, Jolt's own closest one can be another after
        // loading a save.
        let hits = self.jolt.cast_ray_all(&ray, &QueryFilter::new().body_filter(&keep)).ok()?;
        let hit = hits.first()?;
        let along = to - from;
        Some(RayHit {
            body: BodyId(self.jolt.body(hit.body).ok()?.user_data()),
            point: from + along * f64::from(hit.fraction),
            normal: vec_out(hit.normal),
            distance: along.length() * f64::from(hit.fraction),
        })
    }

    fn add_ladder(&mut self, body: BodyId, desc: &LadderDesc) -> Result<LadderId, PhysicsError> {
        ladder::check(desc)?;
        let body = self.get(body)?.jolt;
        let id = LadderId(self.next_id());
        self.ladders.insert(id, Ladder { body, desc: *desc });
        Ok(id)
    }

    fn remove_ladder(&mut self, id: LadderId) -> Result<(), PhysicsError> {
        self.ladders.remove(&id).map(|_| ()).ok_or(PhysicsError::NotFound)
    }

    fn move_ladder(&mut self, id: LadderId, to: BodyId) -> Result<(), PhysicsError> {
        let to = self.get(to)?.jolt;
        let ladder = self.ladders.get_mut(&id).ok_or(PhysicsError::NotFound)?;
        let [from, there] = [ladder.body, to].map(|body| self.jolt.body(body).map(|body| pose(&body)));
        let (from, there) = (from.map_err(invalid)?, there.map_err(invalid)?);
        let place = |point: DVec3| there.point_to_local(from.point_to_world(point));
        let LadderDesc { bottom, top, facing, width } = ladder.desc;
        let facing = there.rotation.inverse() * (from.rotation * facing);
        ladder.body = to;
        ladder.desc = LadderDesc { bottom: place(bottom), top: place(top), facing, width };
        for hold in self.characters.values_mut().filter_map(|who| who.hold.as_mut()).filter(|hold| hold.ladder == id) {
            (hold.body, hold.point) = (to, place(hold.point));
        }
        Ok(())
    }

    fn add_joint(&mut self, desc: &JointDesc) -> Result<JointId, PhysicsError> {
        self.join(desc)
    }

    fn remove_joint(&mut self, id: JointId) -> Result<(), PhysicsError> {
        self.drop_joint(id)
    }

    fn move_joint(&mut self, id: JointId, from: BodyId, to: BodyId) -> Result<(), PhysicsError> {
        self.hang_on(id, from, to)
    }

    fn work_joint(&mut self, id: JointId, work: &JointWork) -> Result<(), PhysicsError> {
        self.work(id, work)
    }

    fn joint(&self, id: JointId) -> Result<JointState, PhysicsError> {
        self.joint_now(id)
    }

    fn joints_moved(&self) -> &[JointId] {
        self.moved()
    }

    fn add_character_where_free(&mut self, desc: &CharacterDesc, velocity: DVec3) -> Result<CharacterId, PhysicsError> {
        if !self.is_free_for(desc)? {
            return Err(PhysicsError::NoRoom);
        }
        let id = self.add_character(desc)?;
        if velocity.is_finite() && velocity != DVec3::ZERO {
            let who = self.characters.get_mut(&id).expect("they were added just now");
            (who.velocity, who.carried) = (velocity, Some(velocity));
        }
        Ok(id)
    }

    fn add_character(&mut self, desc: &CharacterDesc) -> Result<CharacterId, PhysicsError> {
        let mut character = Character::new(&mut self.jolt, &mut self.places, desc)?;
        let id = CharacterId(self.next_id());
        character.strides = StrideCounter::new(id.0);
        self.characters.insert(id, character);
        Ok(id)
    }

    fn remove_character(&mut self, id: CharacterId) -> Result<(), PhysicsError> {
        let character = self.characters.remove(&id).ok_or(PhysicsError::NotFound)?;
        self.places.left(character.solid);
        self.contacts.forget(character.solid);
        character.remove(&mut self.jolt)
    }

    fn set_character_input(&mut self, id: CharacterId, input: CharacterInput) -> Result<(), PhysicsError> {
        let character = self.characters.get_mut(&id).ok_or(PhysicsError::NotFound)?;
        if !input.walk.is_finite() {
            return Err(invalid(format!("nobody can walk at {} m/s", input.walk)));
        }
        // Far beyond any runner. Much faster and a single step would leave the world that Jolt can count in.
        let climb = input.climb.map(|speed| speed.clamp(-100.0, 100.0));
        character.input = CharacterInput { walk: input.walk.clamp_length_max(100.0), climb, ..input };
        Ok(())
    }

    fn wake_character(&mut self, id: CharacterId) -> Result<(), PhysicsError> {
        self.characters.get_mut(&id).ok_or(PhysicsError::NotFound)?.wake(&mut self.jolt)
    }

    fn character(&self, id: CharacterId) -> Result<CharacterState, PhysicsError> {
        self.characters.get(&id).ok_or(PhysicsError::NotFound)?.state(&self.jolt)
    }

    fn step(&mut self) -> Result<(), PhysicsError> {
        self.step_in_parts(&mut |_| {})
    }

    fn step_in_parts(&mut self, done: &mut dyn FnMut(StepPart)) -> Result<(), PhysicsError> {
        // Jolt keeps the velocity it used to reach a target, so without this a deck would overshoot.
        for id in std::mem::take(&mut self.arrived) {
            if !self.moving.contains(&id) {
                self.set_motion(id, Motion::default())?;
            }
        }
        rest::look_around(&mut self.jolt, &self.bodies, &mut self.characters)?;
        for character in self.characters.values_mut() {
            character.brace(&mut self.jolt)?;
        }
        self.turn_slowly()?;
        self.renew_groups()?;
        self.settle_together()?;
        let awake = self.wake_together(self.awake())?;
        self.before_step(awake);
        done(StepPart::Look);
        let report = self.step_jolt()?;
        self.arrived = std::mem::take(&mut self.moving);
        self.contacts.update(&mut self.jolt, &self.known.before, &self.bodies);
        self.keep_passengers_awake()?;
        if !report.is_complete() {
            return Err(invalid(format!("too many contacts, so some were ignored: {report:?}")));
        }
        self.after_step();
        done(StepPart::Solid);
        let mut grounds = Grounds::default();
        // Nobody comes to rest between two steps, so this holds until the next one. After an error it stays unknown.
        self.resting = None;
        let mut resting = (DVec3::INFINITY, DVec3::NEG_INFINITY);
        let mut rests = |who: &Character| {
            if let Some(rest) = &who.rest {
                let (low, high) = rest::surroundings(rest.position, who.height);
                resting = (resting.0.min(low), resting.1.max(high));
            }
        };
        for character in self.characters.values_mut() {
            if character.stay(&mut self.jolt, &mut grounds)? {
                rests(character);
                continue; // Their feet don't move, so there is no stride to count either.
            }
            let before = character.footing.as_ref().map(Stood::on);
            character.step(&mut self.jolt, &self.seen_from, &self.ladders)?;
            let state = character.state(&self.jolt)?;
            let pose = |id| Some(Ground::of(&self.jolt.body(self.bodies.get(&id)?.jolt).ok()?).pose);
            let ground = state.ground.filter(|_| state.grounded);
            character.strides.step(character.input.walk, state.position, ground, pose);
            character.settle(&self.jolt, before)?;
            rests(character);
        }
        self.resting = Some(resting);
        grounds.press(&mut self.jolt);
        done(StepPart::People);
        Ok(())
    }

    fn motion_before(&self, id: BodyId) -> Option<Motion> {
        self.known.before.get(&self.bodies.get(&id)?.jolt).map(|before| before.motion)
    }

    fn contacts(&self) -> &[Contact] {
        &self.contacts.list
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refused_person_leaves_nothing_behind() {
        let fine = CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position: DVec3::ZERO };
        let far = DVec3::Y * (oxijolt::limits::MAX_POSITION - 0.5);
        let mut world = World::new();
        for wish in [
            // Jolt accepts the first three as a character, but not as a body.
            CharacterDesc { mass: 0.0, ..fine },
            CharacterDesc { mass: 0.0001, ..fine },
            CharacterDesc { position: far, ..fine },
            CharacterDesc { mass: 1e12, ..fine },
            CharacterDesc { position: DVec3::NAN, ..fine },
            CharacterDesc { height: f64::NAN, ..fine },
            CharacterDesc { height: 0.600_000_000_01, ..fine },
        ] {
            assert!(world.add_character(&wish).is_err(), "{wish:?}");
            assert_eq!((world.jolt.character_count(), world.jolt.body_count()), (0, 0), "{wish:?}");
        }
        let someone = world.add_character(&fine).unwrap();
        assert_eq!((world.jolt.character_count(), world.jolt.body_count()), (1, 1));
        world.remove_character(someone).unwrap();
        assert_eq!((world.jolt.character_count(), world.jolt.body_count()), (0, 0));
    }

    fn small(position: DVec3, layer: Layer) -> BodyDesc {
        BodyDesc {
            kind: BodyKind::Dynamic,
            layer,
            shape: Shape::Box { half: Vec3::splat(0.4) },
            pose: Pose { position, ..Pose::IDENTITY },
            motion: Motion::default(),
            mass: 20.0,
            center_of_mass: None,
            friction: 0.5,
            restitution: 0.0,
            continuous: false,
        }
    }

    fn floor() -> BodyDesc {
        let slab = small(DVec3::NEG_Y, Layer::World);
        BodyDesc { kind: BodyKind::Static, shape: Shape::Box { half: Vec3::new(100.0, 1.0, 100.0) }, ..slab }
    }

    /// Only those that move are looked at each step. That has to come to the same as looking at everybody.
    #[test]
    fn what_is_known_of_each_body_is_how_it_is() {
        let mut world = World::new();
        world.add_body(&floor()).unwrap();
        // Scattered, but the same each time.
        let mut count = 0.0;
        let mut between = |low: f64, high: f64| {
            count += 1.0;
            low + (high - low) * (count * count * 0.618_034_f64).fract()
        };
        let mut crates = Vec::new();
        let slab = Shape::Box { half: Vec3::new(3.0, 0.2, 3.0) };
        let lift = BodyDesc { kind: BodyKind::Kinematic, shape: slab, ..small(DVec3::Y * 0.3, Layer::World) };
        let lift = world.add_body(&lift).unwrap();
        world.add_body(&BodyDesc { mass: 5000.0, ..small(DVec3::new(9.0, 3.0, 9.0), Layer::Hull) }).unwrap();
        for tick in 0..900 {
            // Up and down for a while, then it stands still for as long.
            if tick % 300 < 150 {
                let height = 0.3 + (f64::from(tick % 300) / 150.0 * std::f64::consts::PI).sin();
                world.move_kinematic(lift, Pose { position: DVec3::Y * height, ..Pose::IDENTITY }).unwrap();
            }
            // They get time to fall asleep.
            if tick % 150 < 30 {
                let place = DVec3::new(between(-20.0, 20.0), between(0.5, 2.0), between(-20.0, 20.0));
                crates.push(world.add_body(&small(place, Layer::Prop)).unwrap());
            }
            if tick % 150 == 140 {
                let mut any = || crates.swap_remove((between(0.0, 0.999) * crates.len() as f64) as usize);
                let (one, more, pushed, moved) = (any(), [any(), any(), any()], any(), any());
                world.remove_body(one).unwrap();
                world.remove_bodies(&more).unwrap();
                world.set_motion(pushed, Motion { linear: DVec3::X * 3.0, angular: DVec3::ZERO }).unwrap();
                world.set_pose(moved, Pose { position: DVec3::Y * 9.0, ..Pose::IDENTITY }).unwrap();
            }
            let awake = world.awake();
            world.before_step(awake);
            let all: Before = world.bodies.values().filter_map(|body| world.approach(body)).collect();
            assert!(world.known.before == all, "step {tick}");
            world.step().unwrap();
            let jolt = world.bodies.values().map(|body| world.jolt.body(body.jolt).unwrap());
            let centers = jolt.map(|body| (body.id(), point_out(body.center_of_mass_position()))).collect();
            assert_eq!(world.seen_from.centers(), centers, "step {tick}");
        }
        let asleep = crates.iter().filter(|id| world.body(**id).unwrap().asleep).count();
        assert!(asleep > 50, "only {asleep} fell asleep");
    }

    #[test]
    fn a_full_world_refuses_kindly() {
        let mut world = World::new();
        let ground = world.add_body(&floor()).unwrap();
        let place = |i: usize| DVec3::new((i % 100) as f64, 0.5 + (i / 10_000) as f64, (i / 100 % 100) as f64);
        let room = world.room();
        let descs: Vec<_> = (0..room + 5).map(|i| small(place(i), Layer::Debris)).collect();
        let answers = world.add_bodies(&descs);
        assert!(answers[..room].iter().all(Result::is_ok));
        assert!(answers[room..].iter().all(|answer| matches!(answer, Err(PhysicsError::NoRoom))));
        assert_eq!(world.room(), 0);
        let person = CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position: DVec3::X * -9.0 };
        assert!(matches!(world.add_character(&person), Err(PhysicsError::NoRoom)));
        assert!(matches!(world.add_body(&descs[0]), Err(PhysicsError::NoRoom)));
        let ids: Vec<_> = answers.into_iter().flatten().collect();
        world.remove_bodies(&ids).unwrap();
        assert_eq!((world.room(), world.bodies.len()), (room, 1));
        assert!(world.known.before.is_empty() && world.known.touched.iter().eq([&ground]));
        world.add_character(&person).unwrap();
        world.step().unwrap();
    }

    /// The same bodies, together or one by one, are the same world.
    #[test]
    fn together_is_the_same_as_one_by_one() {
        let descs: Vec<_> = (0..100)
            .map(|i| {
                small(DVec3::new(f64::from(i % 10) * 2.0, 0.5 + f64::from(i / 50), f64::from(i / 10 % 5)), Layer::Prop)
            })
            .collect();
        let ends = [false, true].map(|together| {
            let mut world = World::new();
            world.add_body(&floor()).unwrap();
            let ids: Vec<_> = if together {
                world.add_bodies(&descs).into_iter().map(Result::unwrap).collect()
            } else {
                descs.iter().map(|desc| world.add_body(desc).unwrap()).collect()
            };
            (0..120).for_each(|_| world.step().unwrap());
            ids.into_iter().map(|id| (id, world.body(id).unwrap().pose)).collect::<Vec<_>>()
        });
        assert_eq!(ends[0], ends[1]);
    }

    /// Whoever rests looks again only for what comes near them.
    #[test]
    fn something_far_away_leaves_people_resting() {
        let mut world = World::new();
        world.add_body(&floor()).unwrap();
        let person = CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position: DVec3::ZERO };
        let id = world.add_character(&person).unwrap();
        (0..120).for_each(|_| world.step().unwrap());
        let settled = |world: &World| world.characters[&id].rest.as_ref().is_some_and(|rest| rest.free >= 0.0);
        assert!(settled(&world));
        world.add_bodies(&[
            small(DVec3::new(5.0, 0.4, 0.0), Layer::Prop),
            small(DVec3::new(-5.0, 0.4, 0.0), Layer::Prop),
        ]);
        assert!(settled(&world));
        world.add_bodies(&[
            small(DVec3::new(5.0, 3.0, 0.0), Layer::Prop),
            small(DVec3::new(-1.0, 0.4, 0.0), Layer::Prop),
        ]);
        assert!(!settled(&world));
    }

    /// A 900 t block, light enough for Jolt without scaling, is thrown onto a floor and pushed.
    #[test]
    fn scaled_and_unscaled_runs_match() {
        const MASS: f64 = 900_000.0;
        let push = DVec3::new(2.0e6, 0.0, 1.0e6);
        let slab = BodyDesc {
            kind: BodyKind::Static,
            layer: Layer::World,
            shape: Shape::Box { half: Vec3::new(100.0, 1.0, 100.0) },
            pose: Pose { position: -DVec3::Y, ..Pose::IDENTITY },
            motion: Motion::default(),
            mass: 0.0,
            center_of_mass: None,
            friction: 0.5,
            restitution: 0.0,
            continuous: false,
        };
        let block = BodyDesc {
            kind: BodyKind::Dynamic,
            layer: Layer::Hull,
            shape: Shape::Box { half: Vec3::new(5.0, 3.0, 8.0) },
            pose: Pose { position: DVec3::Y * 6.0, rotation: DQuat::from_rotation_z(0.3) },
            motion: Motion { linear: DVec3::X, angular: DVec3::Y * 0.2 },
            mass: MASS,
            ..slab.clone()
        };

        let mut scaled = World::new();
        scaled.add_body(&slab).unwrap();
        let id = scaled.add_body(&block).unwrap();

        // The same scene in a second world, but with the block added straight to Jolt in kilograms.
        let mut plain = World::new();
        plain.add_body(&slab).unwrap();
        let settings = BodySettings::new_dynamic()
            .mass(MASS as f32)
            .position(point_in(block.pose.position))
            .rotation(rotation_in(block.pose.rotation).unwrap())
            .linear_velocity(vec_in(block.motion.linear))
            .angular_velocity(vec_in(block.motion.angular))
            .object_layer(layers::object_layer(Layer::Hull))
            .friction(block.friction)
            .linear_damping(0.0)
            .angular_damping(0.0);
        let raw = plain.jolt.create_body(&shape::build(&block).unwrap(), &settings).unwrap();

        for _ in 0..300 {
            let point = scaled.body(id).unwrap().center_of_mass + DVec3::Y;
            scaled.add_force(id, ForceAt { force: push, point }).unwrap();
            let mut body = plain.jolt.body_mut(raw).unwrap();
            let point = point_out(body.center_of_mass_position()) + DVec3::Y;
            body.add_force_at_point(vec_in(push), point_in(point)).unwrap();
            scaled.step().unwrap();
            plain.step().unwrap();
        }
        let (a, b) = (scaled.body(id).unwrap().pose, plain.jolt.body(raw).unwrap());
        assert!((a.position - block.pose.position).length() > 1.0, "nothing happened");
        let (gap, turn) =
            ((a.position - point_out(b.position())).length(), a.rotation.angle_between(rotation_out(b.rotation())));
        assert!(gap < 1e-3 && turn < 1e-3, "{gap} m and {turn} rad apart");
    }
}
