//! People, on Jolt's `CharacterVirtual`.
//!
//! Someone standing on a ship is planted: we keep the point they stand on in the ship's own space
//! and put them back on it after every step, wherever the ship went. Jolt then only has to work out
//! what they bump into, as seen from the ship. That takes three things away from its solver that
//! make people slide about on a deck: being one step late, gravity on a slope, and the round bottom
//! of the capsule rolling as the deck tilts (which alone is 8 cm at 15 degrees).

use crate::units::*;
use crate::*;
use oxijolt::{
    BodyVelocity, CharacterContact, CharacterContactListener, CharacterContactSettings, CharacterSettings,
    ExtendedUpdateSettings, GroundState, MotionType, PhysicsWorld, Quat, QueryFilter,
};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

/// Upward speed of a jump, m/s: about 0.45 m high.
const JUMP_SPEED: f64 = 3.0;
/// How far up a step can lift someone, and how far down they follow the ground, metres. The round
/// bottom of the capsule adds about 0.1 m to the way up.
const STEP: f64 = 0.3;
/// How far a step up brings someone forward at least, metres: enough for the round bottom of the
/// capsule to rest on top of the step instead of on its edge.
const STRIDE: f32 = 0.1;
/// The hardest push against a loose thing, newtons. Enough to slide one crate, not a stack.
const STRENGTH: f64 = 300.0;
/// Jolt keeps this much air around the capsule, metres. We make the capsule that much smaller.
const PADDING: f64 = 0.02;
/// Someone who stands still goes back to their spot after a nudge, unless it took them further than
/// this, metres. The leaning side of a ship nudges people by a few centimetres.
const GIVE: f64 = 0.1;
/// How fast they go back, m/s.
const RECOVERY: f64 = 0.5;

pub struct Character {
    jolt: oxijolt::CharacterId,
    radius: f64,
    pub input: CharacterInput,
    footing: Option<Footing>,
    velocity: DVec3,
    /// Velocity of the last ground, which carries someone who jumps off a moving ship along with it.
    carried: DVec3,
}

/// Where someone stands, in the space of the body under them.
struct Footing {
    body: oxijolt::BodyId,
    point: DVec3,
    normal: DVec3,
    /// The spot they chose to stand on.
    home: DVec3,
}

fn solid() -> [oxijolt::ObjectLayer; 3] {
    layers::SOLID.map(layers::object_layer)
}

fn pose(body: &oxijolt::BodyRef<'_>) -> Pose {
    Pose { position: point_out(body.position()), rotation: rotation_out(body.rotation()) }
}

impl Footing {
    /// A capsule on a slope touches it uphill of its lowest point, which hangs this far above the
    /// ground, measured along the normal.
    fn lift(normal: DVec3, radius: f64) -> DVec3 {
        normal * radius * (1.0 - normal.y)
    }

    fn feet(&self, ground: &Pose, radius: f64) -> DVec3 {
        ground.point_to_world(self.point) + Self::lift(ground.rotation * self.normal, radius)
    }
}

impl Character {
    pub fn new(world: &mut PhysicsWorld, desc: &CharacterDesc) -> Result<Self, PhysicsError> {
        let CharacterDesc { height, radius, mass, position } = *desc;
        if !(radius > PADDING && height > 2.0 * radius) {
            return Err(invalid(format!("a character can't be {height} m high with a radius of {radius} m")));
        }
        let settings = CharacterSettings::humanoid((height - 2.0 * PADDING) as f32, (radius - PADDING) as f32)
            .map_err(invalid)?
            // Jolt lifts the capsule by the padding once more.
            .shape_offset(vec_in(DVec3::Y * (height / 2.0 - PADDING)))
            .character_padding(PADDING as f32)
            .mass(mass_in(mass));
        let jolt = world.create_character(&settings, point_in(position), Quat::IDENTITY).map_err(invalid)?;
        world.refresh_character_contacts(jolt, &QueryFilter::new().object_layers(&solid())).map_err(invalid)?;
        let mut character = Self {
            jolt,
            radius,
            input: CharacterInput::default(),
            footing: None,
            velocity: DVec3::ZERO,
            carried: DVec3::ZERO,
        };
        character.footing = character.find_footing(world)?;
        Ok(character)
    }

    pub fn remove(self, world: &mut PhysicsWorld) -> Result<(), PhysicsError> {
        world.remove_character(self.jolt).map_err(invalid)
    }

    fn find_footing(&self, world: &PhysicsWorld) -> Result<Option<Footing>, PhysicsError> {
        let me = world.character(self.jolt).map_err(invalid)?;
        let ground = me.ground_body().and_then(|id| Some((id, world.body(id).ok()?)));
        let Some((id, body)) = ground.filter(|_| me.ground_state() == GroundState::OnGround) else {
            return Ok(None);
        };
        let ground = pose(&body);
        // Jolt's own ground normal is an average, which tilts when someone walks into a step or wall.
        let touching = me.active_contacts().into_iter().filter(|c| c.had_collision && c.body == Some(id));
        let normals = touching.map(|c| vec_out(c.surface_normal));
        let normal = normals.max_by(|a, b| a.y.total_cmp(&b.y)).unwrap_or(DVec3::Y);
        let point = point_out(me.position()) - Footing::lift(normal, self.radius);
        let point = ground.point_to_local(point);
        Ok(Some(Footing { body: id, point, normal: ground.rotation.inverse() * normal, home: point }))
    }

    pub fn step(&mut self, world: &mut PhysicsWorld, seen: &SeenFrom) -> Result<(), PhysicsError> {
        let before = point_out(world.character(self.jolt).map_err(invalid)?.position());
        let walk = DVec3::new(self.input.walk.x, 0.0, self.input.walk.z);
        let standing = self.footing.take().and_then(|f| Some((world.body(f.body).ok()?, f)));

        // Velocity to move with, and the ground it is relative to.
        let mut home = None;
        let mut back = DVec3::ZERO;
        let (start, velocity, on_ground) = if let Some((body, footing)) = standing {
            let ground = pose(&body);
            let motion = Motion { linear: vec_out(body.linear_velocity()), angular: vec_out(body.angular_velocity()) };
            let center = point_out(body.center_of_mass_position());
            let feet = footing.feet(&ground, self.radius);
            self.carried = motion.at(feet, center);
            seen.set_ground(Some((motion, center)));
            if self.input.jump {
                let jump = walk + DVec3::Y * JUMP_SPEED;
                self.velocity = self.carried + jump;
                (feet, jump, false)
            } else {
                // Along the slope, so nobody walks into it or off it.
                let normal = ground.rotation * footing.normal;
                let climb = DVec3::Y * -walk.dot(normal) / normal.y.max(0.1);
                if walk == DVec3::ZERO {
                    home = Some((footing.body, footing.home));
                    back = ground.rotation * (footing.home - footing.point).clamp_length_max(RECOVERY * DT) / DT;
                }
                (feet, walk + climb + back, true)
            }
        } else {
            let fall = self.velocity.y - GRAVITY * DT;
            self.velocity = DVec3::new(self.carried.x + walk.x, fall, self.carried.z + walk.z);
            (before, self.velocity, false)
        };

        let step = if on_ground { DVec3::Y * STEP } else { DVec3::ZERO };
        let settings = ExtendedUpdateSettings::default()
            .walk_stairs_step_up(vec_in(if home.is_none() { step } else { DVec3::ZERO }))
            .walk_stairs_min_step_forward(STRIDE)
            .stick_to_floor_step_down(vec_in(-step));
        world.character_mut(self.jolt).map_err(invalid)?.set_position(point_in(start)).map_err(invalid)?;
        self.glide(world, velocity, &settings)?;
        self.footing = self.find_footing(world)?;
        if on_ground && self.footing.is_none() {
            // Squeezed off the deck, by the side leaning over for example. Jolt doesn't follow the
            // floor down after a push upwards, so look for it ourselves.
            let above = world.character(self.jolt).map_err(invalid)?.position();
            let no_steps = settings.walk_stairs_step_up(vec_in(DVec3::ZERO));
            self.glide(world, -DVec3::Y * STEP / DT, &no_steps)?;
            self.footing = self.find_footing(world)?;
            // Jolt slides on along a slope after it lands, so go straight down to that slope instead.
            let above = point_out(above);
            let below = self.footing.as_mut().and_then(|footing| {
                let ground = pose(&world.body(footing.body).ok()?);
                let normal = ground.rotation * footing.normal;
                let on_slope = ground.point_to_world(footing.point);
                let point = above - Footing::lift(normal, self.radius);
                let point = point + DVec3::Y * (on_slope - point).dot(normal) / normal.y;
                footing.point = ground.point_to_local(point);
                footing.home = footing.point;
                Some(footing.feet(&ground, self.radius))
            });
            let feet = point_in(below.unwrap_or(above));
            world.character_mut(self.jolt).map_err(invalid)?.set_position(feet).map_err(invalid)?;
        }
        seen.set_ground(None);
        self.push(world, self.carried + walk + back)?;

        let after = point_out(world.character(self.jolt).map_err(invalid)?.position());
        if let (Some(footing), Some((body, home))) = (&mut self.footing, home)
            && footing.body == body
            && footing.point.distance(home) < GIVE
        {
            footing.home = home;
        }
        let moved = (after - before) / DT;
        if on_ground || self.footing.is_some() {
            self.velocity = moved;
            if self.footing.is_none() {
                // Walked off an edge: start to fall, whatever the last bump did.
                self.velocity.y = self.carried.y;
            }
        } else {
            // Something in the way takes speed off, but being pushed out of it never adds any.
            let y = self.velocity.y;
            self.velocity.y = moved.y.clamp(y.min(0.0), y.max(0.0));
        }
        Ok(())
    }

    /// Moves for one step and stops at whatever is in the way.
    fn glide(&self, world: &mut PhysicsWorld, by: DVec3, how: &ExtendedUpdateSettings) -> Result<(), PhysicsError> {
        world.character_mut(self.jolt).map_err(invalid)?.set_linear_velocity(vec_in(by)).map_err(invalid)?;
        let filter = solid();
        let filter = QueryFilter::new().object_layers(&filter);
        world.update_character(self.jolt, DT as f32, vec_in(-DVec3::Y * GRAVITY), how, &filter).map_err(invalid)
    }

    /// Shoves loose things out of the way. Jolt can do this too, but it pushes several times a step
    /// and at chest height, which tips crates over and sends them off faster than anyone walks.
    fn push(&self, world: &mut PhysicsWorld, wanted: DVec3) -> Result<(), PhysicsError> {
        let ground = self.footing.as_ref().map(|f| f.body);
        let contacts = world.character(self.jolt).map_err(invalid)?.active_contacts();
        let beside = |c: &CharacterContact| {
            let steep = vec_out(c.contact_normal).y.abs() < 0.7;
            c.had_collision && !c.is_sensor && steep && c.motion_type == MotionType::Dynamic && c.body != ground
        };
        for contact in contacts.iter().filter(|c| beside(c)) {
            let Some(mut body) = contact.body.and_then(|id| world.body_mut(id).ok()) else { continue };
            let away = (-vec_out(contact.contact_normal) * DVec3::new(1.0, 0.0, 1.0)).normalize_or_zero();
            let closing = (wanted - vec_out(body.linear_velocity())).dot(away);
            let mass = body.mass().map_or(0.0, impulse_out);
            let shove = (mass * closing).clamp(0.0, STRENGTH * DT);
            let point = DVec3 { y: point_out(body.center_of_mass_position()).y, ..point_out(contact.position) };
            body.add_impulse_at_point(force_in(away * shove), point_in(point)).map_err(invalid)?;
        }
        Ok(())
    }

    pub fn state(&self, world: &PhysicsWorld) -> Result<CharacterState, PhysicsError> {
        let ground = self.footing.as_ref().and_then(|f| world.body(f.body).ok());
        Ok(CharacterState {
            position: point_out(world.character(self.jolt).map_err(invalid)?.position()),
            velocity: self.velocity,
            ground: ground.map(|b| BodyId(b.user_data())),
            grounded: self.footing.is_some(),
        })
    }
}

/// Shows Jolt how fast things move as seen from the ground a character stands on. To someone on a
/// moving ship the deck, the rail and the lashed cargo all stand still.
#[derive(Default)]
pub struct SeenFrom(Mutex<Seen>);

#[derive(Default)]
struct Seen {
    centers: HashMap<oxijolt::BodyId, DVec3>,
    /// Motion and centre of mass.
    ground: Option<(Motion, DVec3)>,
}

impl SeenFrom {
    fn lock(&self) -> std::sync::MutexGuard<'_, Seen> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Call after every physics step.
    pub fn set_centers(&self, centers: impl Iterator<Item = (oxijolt::BodyId, DVec3)>) {
        let mut seen = self.lock();
        seen.centers.clear();
        seen.centers.extend(centers);
    }

    fn set_ground(&self, ground: Option<(Motion, DVec3)>) {
        self.lock().ground = ground;
    }

    pub fn listen(world: &mut PhysicsWorld) -> Arc<Self> {
        let seen = Arc::new(Self::default());
        world.set_character_contact_listener(Some(seen.clone()));
        seen
    }
}

impl CharacterContactListener for SeenFrom {
    fn contact_added(&self, _: oxijolt::CharacterId, _: &CharacterContact, settings: &mut CharacterContactSettings) {
        settings.can_receive_impulses = false; // see `Character::push`
    }

    fn contact_persisted(
        &self,
        _: oxijolt::CharacterId,
        _: &CharacterContact,
        settings: &mut CharacterContactSettings,
    ) {
        settings.can_receive_impulses = false;
    }

    fn adjust_body_velocity(
        &self,
        _: oxijolt::CharacterId,
        body: oxijolt::BodyId,
        _: u64,
        velocity: &mut BodyVelocity,
    ) {
        let seen = self.lock();
        let (Some((ground, center)), Some(at)) = (seen.ground, seen.centers.get(&body)) else { return };
        let linear = vec_out(velocity.linear_velocity()) - ground.at(*at, center);
        let angular = vec_out(velocity.angular_velocity()) - ground.angular;
        // Refused only beyond 500 m/s, for something far off the end of a spinning ship.
        let _ = velocity.set_linear_velocity(vec_in(linear));
        let _ = velocity.set_angular_velocity(vec_in(angular));
    }
}
