//! People, on Jolt's `CharacterVirtual`.
//!
//! Someone standing on a ship is planted: we keep the point they stand on in the ship's own space
//! and put them back on it after every step, wherever the ship went. Jolt then only has to work out
//! what they bump into, as seen from the ship. That takes away being one step late and gravity on a
//! slope, which make people slide about on a deck.
//!
//! The capsule tilts with the ship, up to a limit. An upright one rolls on its round bottom, and
//! gets squeezed by the ship's own side whenever that leans over. Drawing the person upright is up
//! to the renderer.

use crate::units::*;
use crate::*;
use oxijolt::{
    AllowedDofs, BodySettings, BodyVelocity, CharacterContact, CharacterContactListener, CharacterContactSettings,
    CharacterSettings, ExtendedUpdateSettings, GroundState, MotionType, PhysicsWorld, Quat, QueryFilter, ShapeCast,
};
use std::collections::{HashMap, HashSet};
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
/// Feet further inside the ground than this are put back on top, metres. Less than the air around the capsule.
const SUNK: f64 = 0.01;
/// Jolt keeps this much air around the capsule, metres. We make the capsule that much smaller.
const PADDING: f64 = 0.02;
/// Someone who stands still goes back to their spot after a nudge, unless it took them further than
/// this, metres.
const GIVE: f64 = 0.5;
/// How fast they go back, m/s.
const RECOVERY: f64 = 0.5;
/// The most that things in the way can push someone aside in one step, metres.
const PUSH_OUT: f64 = 0.02;
/// How fast feet can speed someone up along with the ground, m/s2.
const GRIP: f64 = 10.0;
/// Feet slip once the ground is this much faster than the person, m/s.
const SLIP: f64 = 1.5;
/// People lean with the ship up to this angle, radians. Beyond it she is going over.
const MAX_LEAN: f64 = 0.6;
/// Someone who stands still gives way to a loose thing once it is this deep in them, metres. A 20 kg
/// crate at 9 m/s gets to 3 cm before the solid body stops it, and must not move them.
const HOLD: f32 = 0.08;
/// The most that such a thing can shove them in one step, metres.
const SHOVE: f64 = 0.15;
/// Where air stops a fall from getting faster, m/s: about what a skydiver reaches lying flat, 53 to 56 m/s.
const FALL: f64 = 55.0;
/// The solid body ends this far above the feet, metres, so it doesn't press on what they stand on.
const ANKLE: f64 = 0.05;

pub struct Character {
    jolt: oxijolt::CharacterId,
    /// What loose things bump into. Put back on the person after every step.
    solid: oxijolt::BodyId,
    height: f64,
    radius: f64,
    pub input: CharacterInput,
    footing: Option<Footing>,
    velocity: DVec3,
    /// Velocity someone has from the ground, without their own walking. It follows the ground as fast
    /// as their feet can grip, and takes them along when they jump off a moving ship. `None` at first.
    carried: Option<DVec3>,
    /// The ship they are on, or were on last.
    ship: Option<oxijolt::BodyId>,
}

/// Where someone stands, in the space of the body under them.
struct Footing {
    body: oxijolt::BodyId,
    point: DVec3,
    normal: DVec3,
    /// The spot they chose to stand on.
    home: DVec3,
}

/// Jolt refuses speeds above 500 m/s, and one refusal would stop the world for everybody.
fn speed_in(v: DVec3) -> oxijolt::Vec3 {
    vec_in(v.clamp_length_max(499.0))
}

fn solid() -> [oxijolt::ObjectLayer; 3] {
    layers::SOLID.map(layers::object_layer)
}

/// The body under someone's feet, as it moves now.
struct Ground {
    pose: Pose,
    motion: Motion,
    center: DVec3,
}

impl Ground {
    fn of(body: &oxijolt::BodyRef<'_>) -> Self {
        Self { pose: pose(body), motion: motion(body), center: point_out(body.center_of_mass_position()) }
    }
}

impl Footing {
    /// A capsule that isn't square to the ground touches it beside its lowest point, which hangs this
    /// far above the ground, measured along the normal.
    fn lift(normal: DVec3, up: DVec3, radius: f64) -> DVec3 {
        normal * radius * (1.0 - normal.dot(up))
    }

    fn feet(&self, ground: &Pose, up: DVec3, radius: f64) -> DVec3 {
        ground.point_to_world(self.point) + Self::lift(ground.rotation * self.normal, up, radius)
    }
}

impl Character {
    pub fn new(world: &mut PhysicsWorld, desc: &CharacterDesc) -> Result<Self, PhysicsError> {
        let CharacterDesc { height, radius, mass, position } = *desc;
        if !(radius > PADDING && height > 2.0 * radius) {
            return Err(invalid(format!("a character can't be {height} m high with a radius of {radius} m")));
        }
        // As big as the capsule and its padding, so things come to rest just where the person feels them.
        let length = (height / 2.0 - radius - ANKLE / 2.0).max(0.01);
        let solid_body = oxijolt::Shape::new_capsule(length as f32, radius as f32).map_err(invalid)?;
        let up = vec_in(DVec3::Y * ANKLE / 2.0);
        let solid_body =
            oxijolt::CompoundChild { shape: &solid_body, position: up, rotation: Quat::IDENTITY, user_data: 0 };
        let solid_body = oxijolt::Shape::new_compound(&[solid_body]).map_err(invalid)?;
        let settings = CharacterSettings::humanoid((height - 2.0 * PADDING) as f32, (radius - PADDING) as f32)
            .map_err(invalid)?
            // Jolt lifts the capsule by the padding once more.
            .shape_offset(vec_in(DVec3::Y * (height / 2.0 - PADDING)))
            .character_padding(PADDING as f32)
            .mass(mass_in(mass));
        let jolt = world.create_character(&settings, point_in(position), Quat::IDENTITY).map_err(invalid)?;
        let solid = BodySettings::new_dynamic()
            .mass(mass_in(mass))
            .allowed_dofs(AllowedDofs::TRANSLATION_X | AllowedDofs::TRANSLATION_Y | AllowedDofs::TRANSLATION_Z)
            .gravity_factor(0.0)
            .linear_damping(0.0)
            .object_layer(layers::person())
            .position(point_in(position + DVec3::Y * height / 2.0));
        let solid = match world.create_body(&solid_body, &solid) {
            Ok(solid) => solid,
            Err(error) => {
                world.remove_character(jolt).map_err(invalid)?;
                return Err(invalid(error));
            }
        };
        let mut character = Self {
            jolt,
            solid,
            height,
            radius,
            input: CharacterInput::default(),
            footing: None,
            velocity: DVec3::ZERO,
            carried: None,
            ship: None,
        };
        if let Err(error) = character.land(world) {
            character.remove(world)?;
            return Err(error);
        }
        Ok(character)
    }

    /// Finds what someone new stands on.
    fn land(&mut self, world: &mut PhysicsWorld) -> Result<(), PhysicsError> {
        self.refresh(world)?;
        if let Some(found) = self.find_footing(world)? {
            self.board(world, found.body);
            self.stand_up(world)?;
            self.refresh(world)?;
            self.footing = self.find_footing(world)?;
        }
        Ok(())
    }

    fn refresh(&self, world: &mut PhysicsWorld) -> Result<(), PhysicsError> {
        world.refresh_character_contacts(self.jolt, &QueryFilter::new().object_layers(&solid())).map_err(invalid)
    }

    /// Remembers which ship someone is on. A crate on her deck doesn't change that.
    fn board(&mut self, world: &PhysicsWorld, ground: oxijolt::BodyId) {
        let layer = world.body(ground).map(|b| b.object_layer()).ok();
        if layer == Some(layers::object_layer(Layer::Hull)) {
            self.ship = Some(ground);
        } else if layer == Some(layers::object_layer(Layer::World)) {
            self.ship = None;
        }
    }

    /// Which way the head points.
    fn up(&self, world: &PhysicsWorld) -> DVec3 {
        let Some(ship) = self.ship.and_then(|id| world.body(id).ok()) else { return DVec3::Y };
        let mast = pose(&ship).rotation * DVec3::Y;
        let lean = mast.angle_between(DVec3::Y);
        if lean <= MAX_LEAN {
            return mast;
        }
        let axis = DVec3::Y.cross(mast).normalize_or(DVec3::X);
        DQuat::from_axis_angle(axis, MAX_LEAN) * DVec3::Y
    }

    /// Turns the capsule to point `up`, and returns that.
    fn stand_up(&self, world: &mut PhysicsWorld) -> Result<DVec3, PhysicsError> {
        let up = self.up(world);
        let mut me = world.character_mut(self.jolt).map_err(invalid)?;
        me.set_up(vec_in(up)).map_err(invalid)?;
        me.set_rotation(rotation_in(DQuat::from_rotation_arc(DVec3::Y, up))?).map_err(invalid)?;
        Ok(up)
    }

    /// Call before the physics step: the solid body moves along with the ground, so nothing that
    /// rests against it is dragged. It never moves by walking, which would push with any force.
    pub fn brace(&self, world: &mut PhysicsWorld) -> Result<(), PhysicsError> {
        let center = point_out(world.body(self.solid).map_err(invalid)?.center_of_mass_position());
        let ground = self.footing.as_ref().and_then(|f| world.body(f.body).ok());
        let velocity = ground
            .map_or(self.velocity, |ground| motion(&ground).at(center, point_out(ground.center_of_mass_position())));
        world.body_mut(self.solid).map_err(invalid)?.set_linear_velocity(speed_in(velocity)).map_err(invalid)
    }

    /// Call when someone has moved: brings their solid body along.
    fn pull_together(&self, world: &mut PhysicsWorld) -> Result<(), PhysicsError> {
        let me = world.character(self.jolt).map_err(invalid)?;
        let rotation = me.rotation();
        let middle = point_out(me.position()) + rotation_out(rotation) * DVec3::Y * self.height / 2.0;
        let mut solid = world.body_mut(self.solid).map_err(invalid)?;
        solid.set_position_and_rotation(point_in(middle), rotation, oxijolt::Activation::DontActivate).map_err(invalid)
    }

    pub fn remove(self, world: &mut PhysicsWorld) -> Result<(), PhysicsError> {
        world.remove_body(self.solid).map_err(invalid)?;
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
        if normal.y < me.cos_max_slope_angle().into() {
            return Ok(None); // Jolt measures slopes from the ship, not from the horizon.
        }
        let point = point_out(me.position()) - Footing::lift(normal, vec_out(me.up()), self.radius);
        let point = ground.point_to_local(point);
        Ok(Some(Footing { body: id, point, normal: ground.rotation.inverse() * normal, home: point }))
    }

    pub fn step(&mut self, world: &mut PhysicsWorld, seen: &SeenFrom) -> Result<(), PhysicsError> {
        let before = point_out(world.character(self.jolt).map_err(invalid)?.position());
        let up = self.stand_up(world)?;
        let walk = DVec3::new(self.input.walk.x, 0.0, self.input.walk.z);

        // Velocity to move with, and the ground it is relative to.
        let mut home = None;
        let mut back = DVec3::ZERO;
        let (start, velocity, on_ground) = if let Some((footing, ground)) = self.keep_footing(world, up) {
            let Ground { pose, motion, center } = ground;
            let feet = footing.feet(&pose, up, self.radius);
            let carried = motion.at(feet, center);
            self.carried = Some(self.carried.map_or(carried, |felt| self.follow(felt, carried)));
            seen.set_ground(Some((motion, center)));
            if self.input.jump {
                let jump = walk + DVec3::Y * JUMP_SPEED;
                self.velocity = carried + jump;
                (feet, jump, false)
            } else {
                // Along the slope, so nobody walks into it or off it.
                let normal = pose.rotation * footing.normal;
                let climb = DVec3::Y * -walk.dot(normal) / normal.y.max(0.1);
                if walk == DVec3::ZERO {
                    home = Some((footing.body, footing.home));
                    seen.set_planted(Some(footing.body));
                    back = pose.rotation * (footing.home - footing.point).clamp_length_max(RECOVERY * DT) / DT;
                }
                (feet, walk + climb + back, true)
            }
        } else {
            let carried = *self.carried.get_or_insert_default();
            // Air resists with the square of the speed. It hardly matters below 10 m/s, which takes a 5 m fall.
            let air = (self.velocity.y.min(0.0) / FALL).powi(2);
            let fall = self.velocity.y - GRAVITY * (1.0 - air) * DT;
            self.velocity = DVec3::new(carried.x + walk.x, fall, carried.z + walk.z);
            (before, self.velocity, false)
        };

        let step = if on_ground { up * STEP } else { DVec3::ZERO };
        let settings = ExtendedUpdateSettings::default()
            .walk_stairs_step_up(vec_in(if home.is_none() { step } else { DVec3::ZERO }))
            .walk_stairs_min_step_forward(STRIDE)
            .stick_to_floor_step_down(vec_in(-step));
        world.character_mut(self.jolt).map_err(invalid)?.set_position(point_in(start)).map_err(invalid)?;
        self.glide(world, velocity, &settings)?;
        self.footing = self.find_footing(world)?;
        if on_ground && self.footing.is_none() {
            self.step_down(world, up, &settings)?;
        }
        // Jolt slides on along a slope after it lands, and stops a little too deep. A fall ends where it touches.
        // Crossing a crest, it can pull people into the ground for a step. Then they belong on top of it.
        let after = point_out(world.character(self.jolt).map_err(invalid)?.position());
        let touch = if on_ground {
            let above = self.touchdown(world, after, -up * SUNK, up)?;
            above.filter(|touch| (*touch - after).dot(up) > SUNK)
        } else if velocity.dot(up) < 0.0 {
            self.touchdown(world, start, velocity * DT, up)?
        } else {
            None
        };
        if let Some(touch) = touch {
            let found = self.footing.take();
            self.put(world, touch)?;
            if self.footing.is_none() {
                // The edge of something, where nobody can stand. Stopping there would leave them hanging.
                self.put(world, after)?;
                self.footing = found;
            }
        }
        // Nobody is thrown aside, however deep something got into them. The rest follows next step.
        let limit = match walk {
            _ if seen.lock().shoved => SHOVE,
            DVec3::ZERO => PUSH_OUT,
            _ => STRIDE.into(),
        };
        let after = point_out(world.character(self.jolt).map_err(invalid)?.position());
        let shoved = (after - start - velocity * DT).reject_from(up);
        if shoved.length() > limit {
            let less = after - shoved + shoved.clamp_length_max(limit);
            self.put(world, less)?;
        }
        seen.set_ground(None);
        seen.set_planted(None);
        self.push(world, self.carried.unwrap_or_default() + walk + back)?;

        let after = point_out(world.character(self.jolt).map_err(invalid)?.position());
        if let (Some(footing), Some((body, home))) = (&mut self.footing, home)
            && footing.body == body
            && footing.point.distance(home) < GIVE
        {
            footing.home = home;
        }
        let moved = (after - before) / DT;
        if on_ground {
            // Being squeezed upwards, or lifted onto a step, isn't a speed to fly off with.
            let own = self.carried.unwrap_or_default().y + velocity.y;
            self.velocity = DVec3 { y: moved.y.min(own.max(0.0)), ..moved };
            if self.footing.is_none() {
                // Walked off an edge: start to fall, whatever the last bump did.
                self.velocity.y = self.carried.unwrap_or_default().y;
            }
        } else {
            // Something in the way takes speed off, but being pushed out of it never adds any.
            let y = self.velocity.y;
            self.velocity.y = moved.y.clamp(y.min(0.0), y.max(0.0));
        }
        self.pull_together(world)?;
        self.grip(world, !on_ground);
        if let Some(footing) = &self.footing {
            let body = footing.body;
            self.board(world, body);
        }
        Ok(())
    }

    /// Puts the feet somewhere and finds out what they stand on there.
    fn put(&mut self, world: &mut PhysicsWorld, feet: DVec3) -> Result<(), PhysicsError> {
        world.character_mut(self.jolt).map_err(invalid)?.set_position(point_in(feet)).map_err(invalid)?;
        self.refresh(world)?;
        self.footing = self.find_footing(world)?;
        Ok(())
    }

    /// Where the feet are when someone who falls `by` from `start` first touches ground they can stand on. `None` if
    /// something else comes first.
    ///
    /// Looks from a little higher up, because the ground can be there already: a deck that rises to meet them, or the
    /// last step ended a hair above it. Not from further back, where someone who walks off an edge has just been.
    fn touchdown(
        &self,
        world: &PhysicsWorld,
        start: DVec3,
        by: DVec3,
        up: DVec3,
    ) -> Result<Option<DVec3>, PhysicsError> {
        let back = -up * STEP;
        let (start, by) = (start - back, by + back);
        let length = (self.height / 2.0 - self.radius).max(0.01);
        let shape = oxijolt::Shape::new_capsule(length as f32, self.radius as f32).map_err(invalid)?;
        let rotation = rotation_in(DQuat::from_rotation_arc(DVec3::Y, up))?;
        let cast = ShapeCast::new(&shape, point_in(start + up * self.height / 2.0), rotation, vec_in(by));
        let hit = world.cast_shape(&cast, &QueryFilter::new().object_layers(&solid())).map_err(invalid)?;
        let steepest = f64::from(world.character(self.jolt).map_err(invalid)?.cos_max_slope_angle());
        let ground = hit.filter(|hit| hit.fraction > 0.0 && vec_out(hit.normal).y >= steepest);
        Ok(ground.map(|hit| start + by * f64::from(hit.fraction)))
    }

    /// Looks for the ground below after someone was squeezed off it. Jolt doesn't follow the floor
    /// down after a push upwards.
    fn step_down(
        &mut self,
        world: &mut PhysicsWorld,
        up: DVec3,
        settings: &ExtendedUpdateSettings,
    ) -> Result<(), PhysicsError> {
        let above = point_out(world.character(self.jolt).map_err(invalid)?.position());
        self.glide(world, -up * STEP / DT, &settings.walk_stairs_step_up(vec_in(DVec3::ZERO)))?;
        self.footing = self.find_footing(world)?;
        // Jolt slides on along a slope after it lands, so go straight down to that slope instead.
        let below = self.footing.as_mut().and_then(|footing| {
            let ground = pose(&world.body(footing.body).ok()?);
            let normal = ground.rotation * footing.normal;
            let on_slope = ground.point_to_world(footing.point);
            let point = above - Footing::lift(normal, up, self.radius);
            let point = point + up * (on_slope - point).dot(normal) / up.dot(normal);
            footing.point = ground.point_to_local(point);
            footing.home = footing.point;
            Some(footing.feet(&ground, up, self.radius))
        });
        let feet = point_in(below.unwrap_or(above));
        world.character_mut(self.jolt).map_err(invalid)?.set_position(feet).map_err(invalid)
    }

    /// The footing from the last step, unless the ground has gone or has been torn away from under
    /// the feet.
    fn keep_footing(&mut self, world: &PhysicsWorld, up: DVec3) -> Option<(Footing, Ground)> {
        let footing = self.footing.take()?;
        let ground = Ground::of(&world.body(footing.body).ok()?);
        let feet = footing.feet(&ground.pose, up, self.radius);
        let slip = self.slip(ground.motion.at(feet, ground.center));
        (slip.length() < SLIP).then_some((footing, ground))
    }

    /// How much faster the ground is than what the feet have followed so far. Rising ground always
    /// takes people along.
    fn slip(&self, ground: DVec3) -> DVec3 {
        let Some(carried) = self.carried else { return DVec3::ZERO };
        let slip = ground - carried;
        DVec3 { y: slip.y.min(0.0), ..slip }
    }

    /// `felt` a step later, brought along by feet that grip `ground`.
    fn follow(&self, felt: DVec3, ground: DVec3) -> DVec3 {
        let next = felt + self.slip(ground).clamp_length_max(GRIP * DT);
        DVec3 { y: next.y.max(ground.y), ..next }
    }

    /// Decides whether someone who touches the ground stands on it or still slides over it.
    fn grip(&mut self, world: &PhysicsWorld, landed: bool) {
        let Some(footing) = &self.footing else { return };
        let Ok(body) = world.body(footing.body) else { return };
        let ground = Ground::of(&body);
        let speed = ground.motion.at(ground.pose.point_to_world(footing.point), ground.center);
        if let Some(carried) = self.carried.as_mut().filter(|_| landed) {
            carried.y = speed.y; // The deck stops a fall at once. Only sideways can feet slip.
        }
        let slip = self.slip(speed) * DVec3::new(1.0, 0.0, 1.0);
        if slip.length() < SLIP {
            return;
        }
        self.carried = self.carried.map(|carried| carried + slip.clamp_length_max(GRIP * DT));
        self.velocity.y = self.velocity.y.max(speed.y);
        self.footing = None;
    }

    /// Moves for one step and stops at whatever is in the way.
    fn glide(&self, world: &mut PhysicsWorld, by: DVec3, how: &ExtendedUpdateSettings) -> Result<(), PhysicsError> {
        world.character_mut(self.jolt).map_err(invalid)?.set_linear_velocity(speed_in(by)).map_err(invalid)?;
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
            let mass = body.mass().map_or(0.0, mass_out);
            let shove = (mass * closing).clamp(0.0, STRENGTH * DT);
            let point = DVec3 { y: point_out(body.center_of_mass_position()).y, ..point_out(contact.position) };
            // Jolt refuses a push that would spin something tiny too fast. That must not stop the world.
            let _ = body.add_impulse_at_point(force_in(away * shove), point_in(point));
            // The feet push back on whatever they stand on.
            if let Some(mut ground) = ground.and_then(|id| world.body_mut(id).ok()) {
                let _ = ground.add_impulse_at_point(force_in(-away * shove), point_in(point));
            }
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
    /// Bodies that a planted person ignores.
    loose: HashSet<oxijolt::BodyId>,
    /// What someone who stands still stands on.
    planted_on: Option<oxijolt::BodyId>,
    /// Whether something was too deep to ignore.
    shoved: bool,
    /// Motion and centre of mass.
    ground: Option<(Motion, DVec3)>,
}

impl SeenFrom {
    fn lock(&self) -> std::sync::MutexGuard<'_, Seen> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Call after every physics step.
    pub fn set_bodies<'a>(&self, bodies: impl Iterator<Item = oxijolt::BodyRef<'a>>) {
        let mut seen = self.lock();
        seen.centers.clear();
        seen.loose.clear();
        for body in bodies {
            seen.centers.insert(body.id(), point_out(body.center_of_mass_position()));
            let prop = body.object_layer() == layers::object_layer(Layer::Prop);
            if prop && body.motion_type() == MotionType::Dynamic {
                seen.loose.insert(body.id());
            }
        }
    }

    fn set_ground(&self, ground: Option<(Motion, DVec3)>) {
        self.lock().ground = ground;
    }

    /// Loose things can't move someone who stands still: they hit the solid body, which stops them.
    fn set_planted(&self, on: Option<oxijolt::BodyId>) {
        let mut seen = self.lock();
        seen.planted_on = on;
        seen.shoved = false;
    }

    pub fn listen(world: &mut PhysicsWorld) -> Arc<Self> {
        let seen = Arc::new(Self::default());
        world.set_character_contact_listener(Some(seen.clone()));
        seen
    }
}

impl CharacterContactListener for SeenFrom {
    fn contact_validate(&self, _: oxijolt::CharacterId, contact: &CharacterContact) -> bool {
        let mut seen = self.lock();
        let (Some(ground), Some(body)) = (seen.planted_on, contact.body) else { return true };
        if body == ground || !seen.loose.contains(&body) {
            return true;
        }
        let shoved = contact.distance < -HOLD;
        seen.shoved |= shoved;
        shoved
    }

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
