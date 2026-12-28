use crate::character::{Character, Ground, SeenFrom};
use crate::climbing::Ladder;
use crate::contacts::{Approach, Before, COLLISION_STEPS, Contacts};
use crate::rest::{self, Grounds, Stood};
use crate::save::Places;
use crate::units::*;
use crate::*;
use oxijolt::{Activation, BodySettings, EventSettings, MotionQuality, PhysicsWorld, QueryFilter, RayCast};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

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
    pub(crate) characters: BTreeMap<CharacterId, Character>,
    pub(crate) ladders: BTreeMap<LadderId, Ladder>,
    seen_from: Arc<SeenFrom>,
    pub(crate) contacts: Contacts,
    /// Kinematic bodies given a target for the next step.
    pub(crate) moving: BTreeSet<BodyId>,
    /// Kinematic bodies that arrived in the last step and stop unless they get a new target.
    pub(crate) arrived: BTreeSet<BodyId>,
    /// The last target of each kinematic body that is being moved, and whether it still had to go there.
    pub(crate) targets: BTreeMap<BodyId, (Pose, bool)>,
}

pub struct Body {
    pub jolt: oxijolt::BodyId,
    /// As it was added. Only its pose and motion have changed since. Without the shape if that is big ground.
    pub desc: BodyDesc,
    /// The checksum of big ground.
    pub ground: Option<u64>,
    /// Whether it is in one piece, and how far it reaches from its origin, metres.
    pub size: (bool, f64),
    /// The corners of a box around it, in its own space.
    pub bounds: (DVec3, DVec3),
    swept: bool,
}

impl Body {
    pub fn new(jolt: oxijolt::BodyId, desc: &BodyDesc) -> Self {
        let ground = shape::ground_checksum(desc);
        let shape = if ground.is_some() { Shape::FromModel } else { desc.shape.clone() };
        let (size, bounds) = (shape::size(&desc.shape), shape::bounds(&desc.shape));
        // Not `desc.clone()`, which would copy a whole map.
        let desc = BodyDesc { shape, ..*desc };
        Self { jolt, swept: is_swept(&desc), desc, ground, size, bounds }
    }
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
            characters: BTreeMap::new(),
            ladders: BTreeMap::new(),
            contacts: Contacts::default(),
            moving: BTreeSet::new(),
            arrived: BTreeSet::new(),
            targets: BTreeMap::new(),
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
    fn next_id(&mut self) -> u64 {
        self.next += 1;
        self.next
    }

    fn get(&self, id: BodyId) -> Result<&Body, PhysicsError> {
        self.bodies.get(&id).ok_or(PhysicsError::NotFound)
    }

    fn get_mut(&mut self, id: BodyId) -> Result<oxijolt::BodyMut<'_>, PhysicsError> {
        let jolt = self.get(id)?.jolt;
        self.jolt.body_mut(jolt).map_err(invalid)
    }

    pub(crate) fn create(
        jolt: &mut PhysicsWorld,
        id: BodyId,
        desc: &BodyDesc,
        merge_contacts: bool,
    ) -> Result<oxijolt::BodyId, PhysicsError> {
        let shape = shape::build(desc)?;
        let mut settings = match desc.kind {
            BodyKind::Static => BodySettings::new_static(),
            BodyKind::Kinematic => BodySettings::new_kinematic(),
            BodyKind::Dynamic => BodySettings::new_dynamic(),
        };
        if desc.kind != BodyKind::Static {
            settings = settings
                .mass(mass_in(desc.mass))
                .linear_velocity(vec_in(desc.motion.linear))
                .angular_velocity(vec_in(desc.motion.angular));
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
            // Merged, things rock for ever where parts meet at an angle. The ground of a map does without the cure,
            // also with other parts beside it: it would cost several times as much there.
            .manifold_reduction(
                merge_contacts || !matches!(desc.shape, Shape::Compound { .. }) || desc.shape.has_ground(),
            )
            .linear_damping(0.0)
            .angular_damping(if desc.layer == Layer::Hull { 0.0 } else { LOOSE_SPIN_DAMPING })
            .user_data(id.0);
        jolt.create_body(&shape, &settings).map_err(invalid)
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
        for id in passengers {
            self.get_mut(id)?.activate();
        }
        Ok(())
    }

    /// Jolt leaves out a turn too small for it, but not the speed. A ship in a calm then says she turns when she
    /// doesn't, and everything on her creeps along with that speed. So she gets the turn of the coming step here,
    /// and so does a deck that is moved.
    fn turn_slowly(&mut self) -> Result<(), PhysicsError> {
        for body in self.bodies.values().filter(|b| b.desc.kind != BodyKind::Static) {
            let (id, moved) = (body.jolt, body.desc.kind == BodyKind::Kinematic);
            let body = self.jolt.body(id).map_err(invalid)?;
            let turn = vec_out(body.angular_velocity()) * DT;
            // A smaller one is only the rest of settling down, and whoever is moved can't fall asleep.
            let left_out = turn.length() > STILL && turn.length() / f64::from(COLLISION_STEPS) <= SMALLEST_TURN;
            let carries = moved || body.object_layer() == layers::object_layer(Layer::Hull);
            if !(left_out && carries && body.is_active()) {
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

    fn before_step(&self) -> Before {
        let approach = |b: &Body| {
            let body = self.jolt.body(b.jolt).ok().filter(|_| b.desc.kind != BodyKind::Static)?;
            let mut motion = motion(&body);
            let start = motion.linear;
            if b.desc.kind == BodyKind::Dynamic && body.is_active() {
                motion.linear -= DVec3::Y * GRAVITY * DT;
            }
            let mass = (b.desc.kind == BodyKind::Dynamic).then_some(b.desc.mass);
            Some((
                b.jolt,
                Approach { motion, start, center: point_out(body.center_of_mass_position()), mass, swept: b.swept },
            ))
        };
        self.bodies.values().filter_map(approach).collect()
    }
}

impl World {
    /// Something is suddenly somewhere else. Everybody who rests looks again how close it is.
    fn look_again(&mut self) {
        for rest in self.characters.values_mut().filter_map(|who| who.rest.as_mut()) {
            (rest.free, rest.settled) = (-1.0, false);
        }
    }
}

impl Default for World {
    fn default() -> Self {
        Self::new()
    }
}

impl PhysicsApi for World {
    fn add_body(&mut self, desc: &BodyDesc) -> Result<BodyId, PhysicsError> {
        let id = BodyId(self.next_id());
        let jolt = Self::create(&mut self.jolt, id, desc, self.merge_contacts)?;
        self.places.taken(jolt);
        self.bodies.insert(id, Body::new(jolt, desc));
        if matches!(desc.layer, Layer::World | Layer::Hull | Layer::Prop) {
            self.look_again();
        }
        Ok(id)
    }

    fn remove_body(&mut self, id: BodyId) -> Result<(), PhysicsError> {
        let jolt = self.get(id)?.jolt;
        for who in self.characters.values_mut().filter(|who| who.rest.as_ref().is_some_and(|rest| rest.ground == id)) {
            who.wake(&mut self.jolt)?;
        }
        self.jolt.remove_body(jolt).map_err(invalid)?;
        self.places.left(jolt);
        self.ladders.retain(|_, ladder| ladder.body != jolt);
        self.bodies.remove(&id);
        self.moving.remove(&id);
        self.arrived.remove(&id);
        self.targets.remove(&id);
        Ok(())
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
        self.look_again();
        self.get_mut(id)?
            .set_position_and_rotation(point_in(pose.position), rotation, Activation::Activate)
            .map_err(invalid)
    }

    fn set_motion(&mut self, id: BodyId, motion: Motion) -> Result<(), PhysicsError> {
        if self.get(id)?.desc.kind == BodyKind::Static {
            return Ok(());
        }
        let mut body = self.get_mut(id)?;
        body.set_linear_velocity(vec_in(motion.linear)).map_err(invalid)?;
        body.set_angular_velocity(vec_in(motion.angular)).map_err(invalid)?;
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
        let before = self.before_step();
        let report = self.jolt.step_with_collision_steps(DT as f32, COLLISION_STEPS).map_err(invalid)?;
        self.arrived = std::mem::take(&mut self.moving);
        self.contacts.update(&mut self.jolt, &before);
        self.keep_passengers_awake()?;
        if !report.is_complete() {
            return Err(invalid(format!("too many contacts, so some were ignored: {report:?}")));
        }
        if !self.characters.is_empty() {
            self.seen_from.set_bodies(self.bodies.values().filter_map(|b| self.jolt.body(b.jolt).ok()));
        }
        let mut grounds = Grounds::default();
        for character in self.characters.values_mut() {
            if character.stay(&mut self.jolt, &mut grounds)? {
                continue; // Their feet don't move, so there is no stride to count either.
            }
            let before = character.footing.as_ref().map(Stood::on);
            character.step(&mut self.jolt, &self.seen_from, &self.ladders)?;
            let state = character.state(&self.jolt)?;
            let pose = |id| Some(Ground::of(&self.jolt.body(self.bodies.get(&id)?.jolt).ok()?).pose);
            let ground = state.ground.filter(|_| state.grounded);
            character.strides.step(character.input.walk, state.position, ground, pose);
            character.settle(&self.jolt, before)?;
        }
        grounds.press(&mut self.jolt);
        Ok(())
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
