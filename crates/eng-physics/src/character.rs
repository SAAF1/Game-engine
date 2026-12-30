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

use crate::climbing::{Hold, Ladder};
use crate::rest::Rest;
use crate::save::Places;
use crate::units::*;
use crate::*;
use oxijolt::{
    AllowedDofs, BodySettings, BodyVelocity, CharacterContact, CharacterContactListener, CharacterContactSettings,
    CharacterSettings, ExtendedUpdateSettings, GroundState, MotionType, PhysicsWorld, Quat, QueryFilter, ShapeCast,
};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError};

/// Upward speed of a jump, m/s: about 0.45 m high.
const JUMP_SPEED: f64 = 3.0;
/// How far up a step can lift someone, and how far down they follow the ground, metres. The round
/// bottom of the capsule adds about 0.1 m to the way up.
pub const STEP: f64 = 0.3;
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
/// Someone who was squeezed comes back up on the ground by this much per step, metres.
const EASE: f64 = 0.05;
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
/// Something beside someone may be this deep in them when they stand up, metres.
const TIGHT: f32 = 0.005;
/// Someone who walks down stairs may get this deep into the edge of the step they leave, metres.
const EDGE: f32 = 0.03;
/// People only stand up if that leaves this much room above them, metres.
const HEADROOM: f32 = 0.01;
/// Friction of feet on ground that is too steep to stand on.
const SLIDE: f64 = 0.6;
/// Ground steeper than this is a wall: the cosine of 78 degrees.
const WALL: f64 = 0.2;
/// Feet that move over new ground slower than this have stopped sliding, m/s.
const SETTLED: f64 = 0.01;

pub struct Character {
    pub jolt: oxijolt::CharacterId,
    /// What loose things bump into. Put back on the person after every step.
    pub solid: oxijolt::BodyId,
    /// How tall they are, and how tall they can be.
    pub height: f64,
    pub full_height: f64,
    pub radius: f64,
    pub mass: f64,
    /// The least that a normal may point up for them to stand there. Kept here because asking Jolt is slow for a crowd.
    pub steepest: f64,
    pub input: CharacterInput,
    pub footing: Option<Footing>,
    pub hold: Option<Hold>,
    /// They lost a ladder, and don't try again until they are told to let go.
    pub gave_up: bool,
    /// Steep ground they slide over: the body and the normal in its space.
    pub slope: Option<(oxijolt::BodyId, DVec3)>,
    /// Level, away from walls that lean away from someone in the air who touches them.
    pub walls: Vec<DVec3>,
    /// What holds them up although it has no place to stand, such as two steep slopes that meet.
    pub wedge: Option<oxijolt::BodyId>,
    /// Their feet still have to get used to the speed of new ground.
    pub skids: bool,
    /// They touch ground that is too much faster than they are to stand on.
    pub slipping: bool,
    /// What they stood on last.
    pub last_ground: Option<oxijolt::BodyId>,
    pub velocity: DVec3,
    /// Velocity someone has from the ground, without their own walking. It follows the ground as fast
    /// as their feet can grip, and takes them along when they jump off a moving ship. `None` at first.
    pub carried: Option<DVec3>,
    /// The hull they are on, or were on last. They lean with it.
    pub hull: Option<oxijolt::BodyId>,
    pub strides: StrideCounter,
    /// For how many steps they have stood firmly.
    pub still: u32,
    /// For how many they tried to get back to their spot and couldn't.
    pub stuck: u32,
    pub rest: Option<Rest>,
}

/// Where someone stands, in the space of the body under them.
pub struct Footing {
    pub body: oxijolt::BodyId,
    pub point: DVec3,
    pub normal: DVec3,
    /// The spot they chose to stand on.
    pub home: DVec3,
}

/// Whether something is loose, so that people needn't. Doors and lifts that the game moves aren't.
pub fn gives_way(body: &oxijolt::BodyRef<'_>) -> bool {
    let fixed = [Layer::World, Layer::Hull].map(layers::object_layer);
    body.motion_type() == MotionType::Dynamic && !fixed.contains(&body.object_layer())
}

/// Jolt refuses speeds above 500 m/s, and one refusal would stop the world for everybody.
fn speed_in(v: DVec3) -> oxijolt::Vec3 {
    vec_in(v.clamp_length_max(499.0))
}

pub fn solid() -> [oxijolt::ObjectLayer; 3] {
    layers::SOLID.map(layers::object_layer)
}

/// The body under someone's feet, as it moves now.
pub struct Ground {
    pub pose: Pose,
    pub motion: Motion,
    pub center: DVec3,
}

impl Ground {
    pub fn of(body: &oxijolt::BodyRef<'_>) -> Self {
        Self { pose: pose(body), motion: motion(body), center: point_out(body.center_of_mass_position()) }
    }
}

/// The solid body: as big as the capsule and its padding, so things come to rest just where the
/// person feels them.
fn solid_shape(height: f64, radius: f64) -> Result<oxijolt::Shape, PhysicsError> {
    let length = (height / 2.0 - radius - ANKLE / 2.0).max(0.01);
    let shape = oxijolt::Shape::new_capsule(length as f32, radius as f32).map_err(invalid)?;
    let position = vec_in(DVec3::Y * ANKLE / 2.0);
    let child = oxijolt::CompoundChild { shape: &shape, position, rotation: Quat::IDENTITY, user_data: 0 };
    oxijolt::Shape::new_compound(&[child]).map_err(invalid)
}

/// What finds walls and floors. Jolt keeps the padding free around it.
pub fn capsule(height: f64, radius: f64) -> Result<oxijolt::Shape, PhysicsError> {
    let (height, radius) = ((height - 2.0 * PADDING) as f32, (radius - PADDING) as f32);
    oxijolt::Shape::new_capsule(height / 2.0 - radius, radius).map_err(invalid)
}

/// Jolt lifts the capsule by the padding once more.
fn shape_offset(height: f64) -> oxijolt::Vec3 {
    vec_in(DVec3::Y * (height / 2.0 - PADDING))
}

impl Footing {
    /// A capsule that isn't square to the ground touches it beside its lowest point, which hangs this
    /// far above the ground, measured along the normal.
    fn lift(normal: DVec3, up: DVec3, radius: f64) -> DVec3 {
        normal * radius * (1.0 - normal.dot(up))
    }

    pub fn feet(&self, ground: &Pose, up: DVec3, radius: f64) -> DVec3 {
        ground.point_to_world(self.point) + Self::lift(ground.rotation * self.normal, up, radius)
    }
}

impl Character {
    pub fn new(world: &mut PhysicsWorld, places: &mut Places, desc: &CharacterDesc) -> Result<Self, PhysicsError> {
        Self::check(desc, desc.height)?;
        let solid = Self::create_solid(world, desc, desc.height)?;
        // Also if they are refused below: Jolt counts how often it used a place.
        places.taken(solid);
        let mut character = match Self::create(world, solid, desc, desc.height, DVec3::Y) {
            Ok(character) => character,
            Err(error) => {
                places.left(solid);
                world.remove_body(solid).map_err(invalid)?;
                return Err(error);
            }
        };
        if let Err(error) = character.land(world) {
            places.left(solid);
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

    /// Whether anyone can have this shape, now `height` tall.
    pub fn check(desc: &CharacterDesc, height: f64) -> Result<(), PhysicsError> {
        let radius = desc.radius;
        if !(radius > PADDING && height > 2.0 * radius && height <= desc.height) {
            return Err(invalid(format!("a character can't be {height} m high with a radius of {radius} m")));
        }
        Ok(())
    }

    pub fn create_solid(
        world: &mut PhysicsWorld,
        desc: &CharacterDesc,
        height: f64,
    ) -> Result<oxijolt::BodyId, PhysicsError> {
        let settings = BodySettings::new_dynamic()
            .mass(mass_in(desc.mass))
            .allowed_dofs(AllowedDofs::TRANSLATION_X | AllowedDofs::TRANSLATION_Y | AllowedDofs::TRANSLATION_Z)
            .gravity_factor(0.0)
            .linear_damping(0.0)
            .object_layer(layers::person())
            .position(point_in(desc.position + DVec3::Y * height / 2.0));
        world.create_body(&solid_shape(height, desc.radius)?, &settings).map_err(crate::world::refused)
    }

    /// Someone who stands on nothing yet, with their head pointing `up`.
    pub fn create(
        world: &mut PhysicsWorld,
        solid: oxijolt::BodyId,
        desc: &CharacterDesc,
        height: f64,
        up: DVec3,
    ) -> Result<Self, PhysicsError> {
        let CharacterDesc { height: full_height, radius, mass, position } = *desc;
        let capsule = capsule(height, radius)?;
        let settings = CharacterSettings::new(&capsule)
            .shape_offset(shape_offset(height))
            .character_padding(PADDING as f32)
            .mass(mass_in(mass));
        let jolt = world.create_character(&settings, point_in(position), Quat::IDENTITY).map_err(invalid)?;
        let steepest = world.character(jolt).map_err(invalid)?.cos_max_slope_angle().into();
        let character = Self {
            jolt,
            solid,
            height,
            full_height,
            radius,
            mass,
            steepest,
            input: CharacterInput::default(),
            footing: None,
            hold: None,
            gave_up: false,
            slope: None,
            walls: Vec::new(),
            wedge: None,
            skids: false,
            slipping: false,
            last_ground: None,
            velocity: DVec3::ZERO,
            carried: None,
            hull: None,
            strides: StrideCounter::default(),
            still: 0,
            stuck: 0,
            rest: None,
        };
        if let Err(error) = character.point_head(world, up) {
            world.remove_character(jolt).map_err(invalid)?;
            return Err(error);
        }
        Ok(character)
    }

    pub fn refresh(&self, world: &mut PhysicsWorld) -> Result<(), PhysicsError> {
        world.refresh_character_contacts(self.jolt, &QueryFilter::new().object_layers(&solid())).map_err(invalid)
    }

    /// Remembers which ship someone is on. A crate on her deck doesn't change that.
    pub fn board(&mut self, world: &PhysicsWorld, ground: oxijolt::BodyId) {
        let layer = world.body(ground).map(|b| b.object_layer()).ok();
        if layer == Some(layers::object_layer(Layer::Hull)) {
            self.hull = Some(ground);
        } else if layer == Some(layers::object_layer(Layer::World)) {
            self.hull = None;
        }
    }

    /// Which way the head points.
    pub fn up(&self, world: &PhysicsWorld) -> DVec3 {
        let Some(hull) = self.hull.and_then(|id| world.body(id).ok()) else { return DVec3::Y };
        let mast = pose(&hull).rotation * DVec3::Y;
        let lean = mast.angle_between(DVec3::Y);
        if lean <= MAX_LEAN {
            return mast;
        }
        let axis = DVec3::Y.cross(mast).normalize_or(DVec3::X);
        // Not the system's own sine, which gives other bits on another processor.
        let (sin, cos) = libm::sincos(MAX_LEAN / 2.0);
        DQuat::from_xyzw(axis.x * sin, axis.y * sin, axis.z * sin, cos) * DVec3::Y
    }

    /// Turns the capsule to point `up`, and returns that.
    pub fn stand_up(&self, world: &mut PhysicsWorld) -> Result<DVec3, PhysicsError> {
        let up = self.up(world);
        self.point_head(world, up)?;
        Ok(up)
    }

    fn point_head(&self, world: &mut PhysicsWorld, up: DVec3) -> Result<(), PhysicsError> {
        let mut me = world.character_mut(self.jolt).map_err(invalid)?;
        me.set_up(vec_in(up)).map_err(invalid)?;
        me.set_rotation(rotation_in(DQuat::from_rotation_arc(DVec3::Y, up))?).map_err(invalid)
    }

    /// How tall they would be if there were room.
    pub fn wanted_height(&self) -> f64 {
        let least = 2.0 * self.radius + 0.02;
        let wanted = self.input.height.filter(|h| h.is_finite()).unwrap_or(self.full_height);
        wanted.max(least).min(self.full_height)
    }

    /// Whether they could go straight from one place for their feet to another, and be this tall there.
    pub fn fits(
        &self,
        world: &PhysicsWorld,
        from: DVec3,
        to: DVec3,
        up: DVec3,
        height: f64,
    ) -> Result<bool, PhysicsError> {
        let filter = solid();
        let filter = QueryFilter::new().object_layers(&filter);
        let turned = rotation_in(DQuat::from_rotation_arc(DVec3::Y, up))?;
        let (now, then) = (capsule(self.height, self.radius)?, capsule(height, self.radius)?);
        let start = point_in(from + up * self.height / 2.0);
        let way = oxijolt::ShapeCast::new(&now, start, turned, vec_in(to - from));
        let there = oxijolt::CollideShape::new(&then, point_in(to + up * height / 2.0), turned);
        let free = from.distance(to) < 1e-6 || world.cast_shape(&way, &filter).map_err(invalid)?.is_none();
        Ok(free && world.collide_shape(&there, &filter).map_err(invalid)?.is_empty())
    }

    /// Makes someone as tall as they want to be, the feet where they are. They only get taller if that
    /// touches nothing, so a ceiling keeps them down.
    pub fn change_height(&mut self, world: &mut PhysicsWorld, up: DVec3) -> Result<(), PhysicsError> {
        let wanted = self.wanted_height();
        if (wanted - self.height).abs() < 1e-6 {
            return Ok(());
        }
        let filter = solid();
        let filter = QueryFilter::new().object_layers(&filter);
        let taller = wanted > self.height;
        let old = capsule(self.height, self.radius)?;
        let mut me = world.character_mut(self.jolt).map_err(invalid)?;
        me.set_shape_offset(shape_offset(wanted)).map_err(invalid)?;
        let limit = if taller { TIGHT } else { f32::MAX };
        let mut fits = me.set_shape(&capsule(wanted, self.radius)?, limit, &filter).map_err(invalid)?;
        if fits && taller {
            let above = |c: &CharacterContact| vec_out(c.contact_normal).dot(up) < -0.1 && !c.is_sensor;
            let contacts = world.character(self.jolt).map_err(invalid)?.active_contacts();
            fits = !contacts.iter().any(|c| above(c) && c.distance < HEADROOM);
        }
        let mut me = world.character_mut(self.jolt).map_err(invalid)?;
        if !fits {
            me.set_shape(&old, f32::MAX, &filter).map_err(invalid)?;
            return me.set_shape_offset(shape_offset(self.height)).map_err(invalid);
        }
        self.height = wanted;
        let shape = solid_shape(wanted, self.radius)?;
        let mut solid = world.body_mut(self.solid).map_err(invalid)?;
        solid.set_shape(&shape, Some(mass_in(self.mass)), oxijolt::Activation::DontActivate).map_err(invalid)
    }

    /// What they stand on or climb.
    fn support(&self) -> Option<oxijolt::BodyId> {
        self.footing.as_ref().map(|f| f.body).or(self.hold.as_ref().map(|h| h.body))
    }

    /// Call before the physics step: the solid body moves along with the ground, so nothing that
    /// rests against it is dragged. It never moves by walking, which would push with any force.
    pub fn brace(&mut self, world: &mut PhysicsWorld) -> Result<(), PhysicsError> {
        if self.rest.as_ref().is_some_and(|rest| !rest.braced) {
            return Ok(());
        }
        let center = point_out(world.body(self.solid).map_err(invalid)?.center_of_mass_position());
        let ground = self.support().and_then(|id| world.body(id).ok());
        let velocity = ground
            .map_or(self.velocity, |ground| motion(&ground).at(center, point_out(ground.center_of_mass_position())));
        let mut solid = world.body_mut(self.solid).map_err(invalid)?;
        solid.set_linear_velocity(speed_in(velocity)).map_err(invalid)?;
        if let Some(rest) = &mut self.rest {
            rest.told = vec_out(solid.linear_velocity());
        }
        Ok(())
    }

    /// Call when someone has moved: brings their solid body along.
    pub fn pull_together(&self, world: &mut PhysicsWorld) -> Result<(), PhysicsError> {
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

    pub fn find_footing(&self, world: &PhysicsWorld) -> Result<Option<Footing>, PhysicsError> {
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

    pub fn step(
        &mut self,
        world: &mut PhysicsWorld,
        seen: &SeenFrom,
        ladders: &BTreeMap<LadderId, Ladder>,
    ) -> Result<(), PhysicsError> {
        let climb = self.input.climb.filter(|speed| speed.is_finite());
        self.gave_up &= climb.is_some();
        let mut leap = false;
        let held = self.hold.take();
        let holding = held.is_some();
        let hold = match climb {
            Some(speed) if !holding && !self.gave_up => {
                let up = self.up(world);
                self.take_hold(world, ladders, up, speed)
            }
            Some(_) => held,
            None => {
                leap = holding && self.input.jump;
                None
            }
        };
        if let Some(hold) = hold
            && self.climb(world, seen, ladders, hold, climb.unwrap_or_default())?
        {
            self.slipping = false;
            self.slope = None;
            self.wedge = None;
            self.walls.clear();
            self.skids = false;
            return Ok(());
        }
        if holding && self.footing.is_none() {
            self.velocity.y = self.carried.unwrap_or_default().y + if leap { JUMP_SPEED } else { 0.0 };
        }
        self.walk(world, seen)
    }

    fn walk(&mut self, world: &mut PhysicsWorld, seen: &SeenFrom) -> Result<(), PhysicsError> {
        let before = point_out(world.character(self.jolt).map_err(invalid)?.position());
        let up = self.stand_up(world)?;
        let walk = DVec3::new(self.input.walk.x, 0.0, self.input.walk.z);

        let lifted = self.footing.as_ref().and_then(|footing| {
            let ground = Ground::of(&world.body(footing.body).ok()?);
            let feet = footing.feet(&ground.pose, up, self.radius);
            Some((feet, ground.motion.at(feet, ground.center).dot(up) * DT, footing.body))
        });
        if let Some((feet, lift, by)) = lifted {
            let too_quick = (feet - before).dot(up) - lift - EASE;
            let held = self.held_down(world, before, feet, by, up)?;
            // Once there is room again, they don't jump back to where the ground is.
            let eased = (too_quick > 0.0).then(|| feet - up * too_quick);
            let lower = |a: DVec3, b: DVec3| if a.dot(up) < b.dot(up) { a } else { b };
            if let Some(feet) = held.map(|held| eased.map_or(held, |eased| lower(held, eased))).or(eased) {
                return self.stay_below(world, before, feet, up, walk);
            }
        }

        // Velocity to move with, and the ground it is relative to.
        let mut home = None;
        let mut back = DVec3::ZERO;
        let wedge = self.wedge.take().and_then(|id| Some(Ground::of(&world.body(id).ok()?)));
        let (start, velocity, on_ground) = if let Some((footing, ground)) = self.keep_footing(world, up) {
            let Ground { pose, motion, center } = ground;
            let feet = footing.feet(&pose, up, self.radius);
            let carried = motion.at(feet, center);
            let felt = self.carried.map_or(carried, |felt| self.follow(felt, carried));
            self.carried = Some(felt);
            // On new ground the feet slide until they are as fast as it is.
            let skid = (felt - carried) * DVec3::new(1.0, 0.0, 1.0);
            self.skids &= skid.length() > SETTLED;
            seen.set_ground(Some((motion, center)));
            if self.input.jump {
                let jump = walk + DVec3::Y * JUMP_SPEED;
                self.velocity = carried + jump;
                (feet, jump, false)
            } else {
                // Along the slope, so nobody walks into it or off it.
                let normal = pose.rotation * footing.normal;
                let walk = if self.skids { walk + skid } else { walk };
                let climb = DVec3::Y * -walk.dot(normal) / normal.y.max(0.1);
                if walk == DVec3::ZERO {
                    home = Some((footing.body, footing.home));
                    seen.set_planted(Some(footing.body));
                    back = pose.rotation * (footing.home - footing.point).clamp_length_max(RECOVERY * DT) / DT;
                }
                (feet, walk + climb + back, true)
            }
        } else {
            // Nobody walks up a wall that leans, or hangs on to it.
            let walk = self.walls.drain(..).fold(walk, |walk, away| walk - away * walk.dot(away).min(0.0));
            let slope = self.slope.and_then(|(id, normal)| {
                let ground = Ground::of(&world.body(id).ok()?);
                let normal = ground.pose.rotation * normal;
                // It may have turned into a wall or an overhang since.
                (normal.y > WALL).then_some((ground, normal))
            });
            if let Some(ground) = wedge {
                let ground = ground.motion.at(before, ground.center);
                let felt = self.carried.map_or(ground, |felt| self.follow(felt, ground));
                self.carried = Some(felt);
                let y = ground.y + if self.input.jump { JUMP_SPEED } else { -GRAVITY * DT };
                self.velocity = DVec3 { y, ..felt + walk };
            } else if let Some((ground, normal)) = slope {
                self.slide(&ground, normal, before, walk);
            } else {
                let carried = *self.carried.get_or_insert_default();
                // Air resists with the square of the speed. It hardly matters below 10 m/s, which takes a 5 m fall.
                let air = (self.velocity.y.min(0.0) / FALL).powi(2);
                let fall = self.velocity.y - GRAVITY * (1.0 - air) * DT;
                self.velocity = DVec3::new(carried.x + walk.x, fall, carried.z + walk.z);
            }
            (before, self.velocity, false)
        };

        let step = if on_ground { up * STEP } else { DVec3::ZERO };
        let settings = ExtendedUpdateSettings::default()
            .walk_stairs_step_up(vec_in(if home.is_none() { step } else { DVec3::ZERO }))
            .walk_stairs_min_step_forward(STRIDE)
            .stick_to_floor_step_down(vec_in(-step));
        world.character_mut(self.jolt).map_err(invalid)?.set_position(point_in(start)).map_err(invalid)?;
        self.change_height(world, up)?;
        self.glide(world, velocity, &settings)?;
        self.footing = self.find_footing(world)?;
        if on_ground && self.footing.is_none() {
            self.step_down(world, up, &settings)?;
        }
        // Jolt slides on along a slope after it lands, and stops a little too deep. A fall ends where it touches.
        // Crossing a crest, it can pull people into the ground for a step. Then they belong on top of it.
        let after = point_out(world.character(self.jolt).map_err(invalid)?.position());
        let touch = if on_ground || std::mem::take(&mut self.slipping) {
            let above = self.touchdown(world, after, -up * SUNK, up)?;
            above.filter(|touch| (*touch - after).dot(up) > SUNK)
        } else if velocity.dot(up) < 0.0 {
            self.touchdown(world, start, velocity * DT, up)?
        } else {
            None
        };
        if let Some(touch) = touch {
            let deep = self.sunk(world)?.max(TIGHT);
            let found = self.footing.take();
            self.put(world, touch)?;
            if self.footing.is_none() || self.sunk(world)? > deep {
                // The edge of something, where nobody can stand. Stopping there would leave them hanging. Or there is
                // no room for the rest of them.
                self.put(world, after)?;
                self.footing = found;
            }
        }
        if self.limit_shove(world, seen, (start, velocity * DT), up, walk != DVec3::ZERO)? {
            self.footing = self.find_footing(world)?;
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
        let mut moved = (after - before) / DT;
        if on_ground {
            moved = self.shown(world, moved, self.carried.unwrap_or_default() + velocity)?;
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
        let found = self.footing.is_some();
        self.grip(world, !on_ground);
        let slipped = found && self.footing.is_none();
        self.slipping = slipped;
        self.find_slope(world, up, slipped)?;
        if let Some(ground) = self.footing.as_ref().map(|f| f.body) {
            self.skids |= self.last_ground.replace(ground) != Some(ground);
        }
        if let Some(footing) = &self.footing {
            let body = footing.body;
            self.board(world, body);
        }
        Ok(())
    }

    /// Nobody is thrown aside, however deep something got into them. The rest follows next step. True
    /// if there was too much of it. They were at `start`, and `by` is where they wanted to go from there.
    ///
    /// What stops someone doesn't throw them, and walls and ships keep them out, as fast as those come. A wall that
    /// is suddenly deep in someone lets them out by at most `SHOVE` in a step.
    pub fn limit_shove(
        &self,
        world: &mut PhysicsWorld,
        seen: &SeenFrom,
        (start, by): (DVec3, DVec3),
        up: DVec3,
        moving: bool,
    ) -> Result<bool, PhysicsError> {
        let limit = match moving {
            _ if seen.lock().shoved => SHOVE,
            false => PUSH_OUT,
            true => STRIDE.into(),
        };
        let after = point_out(world.character(self.jolt).map_err(invalid)?.position());
        // Taking away what goes into a wall, whichever way it faces, ends on the sphere that has `by` as its diameter
        // (Thales). Less than all of it, or a second wall, ends inside.
        let half = by.reject_from(up) / 2.0;
        let moved = (after - start).reject_from(up);
        let stopped = half + (moved - half).clamp_length_max(half.length());
        let shoved = moved - stopped;
        if shoved.length() <= limit {
            return Ok(false);
        }
        // Not back into a wall, but still along it.
        self.refresh(world)?;
        let mut back = shoved.clamp_length_max(limit) - shoved;
        for _ in 0..3 {
            for (away, gap, _) in self.beside(world)? {
                back -= away * (back.dot(away) + gap.max(0.0)).min(0.0);
            }
        }
        world.character_mut(self.jolt).map_err(invalid)?.set_position(point_in(after + back)).map_err(invalid)?;
        self.refresh(world)?;
        let mut fastest = 0.0f64;
        for (away, gap, speed) in self.beside(world)? {
            back -= away * (gap + f64::from(TIGHT)).min(0.0);
            fastest = fastest.max(speed);
        }
        // Something that is suddenly deep in them doesn't throw them either. But what comes at them pushes them along.
        let less = after - shoved + (shoved + back).clamp_length_max(SHOVE + fastest * DT);
        world.character_mut(self.jolt).map_err(invalid)?.set_position(point_in(less)).map_err(invalid)?;
        self.refresh(world)?;
        Ok(true)
    }

    /// The ground, walls, ships and doors beside them, except what they can stand on: the way out across the deck, how far off it is
    /// (negative inside), and how fast it comes at them.
    fn beside(&self, world: &PhysicsWorld) -> Result<Vec<(DVec3, f64, f64)>, PhysicsError> {
        let me = world.character(self.jolt).map_err(invalid)?;
        let steepest = f64::from(me.cos_max_slope_angle());
        let carried = self.carried.unwrap_or_default();
        let up = vec_out(me.up());
        let contacts = me.active_contacts();
        let found = contacts.iter().filter_map(|c| {
            let body = world.body(c.body?).ok().filter(|body| !gives_way(body))?;
            let normal = vec_out(c.contact_normal);
            let level = normal.reject_from(up);
            if c.is_sensor || normal.y >= steepest || level.length() < 0.1 {
                return None;
            }
            let away = level.normalize();
            let speed = motion(&body).at(point_out(c.position), point_out(body.center_of_mass_position()));
            Some((away, f64::from(c.distance) / level.length(), (speed - carried).dot(away).max(0.0)))
        });
        Ok(found.collect())
    }

    /// The speed to show for someone who moved at `speed` and wanted to move at `own`. Being pushed out of something, or
    /// put onto a step, is no speed beyond that of the thing itself.
    pub fn shown(&self, world: &PhysicsWorld, speed: DVec3, own: DVec3) -> Result<DVec3, PhysicsError> {
        let level = DVec3::new(1.0, 0.0, 1.0);
        let (sideways, own) = (speed * level, (own * level).length());
        if sideways.length() <= own {
            return Ok(speed);
        }
        let contacts = world.character(self.jolt).map_err(invalid)?.active_contacts();
        let speeds = contacts.iter().filter_map(|c| {
            let body = world.body(c.body?).ok()?;
            let speed = motion(&body).at(point_out(c.position), point_out(body.center_of_mass_position()));
            Some((speed * level).length())
        });
        Ok(DVec3 { y: speed.y, ..sideways.clamp_length_max(speeds.fold(own, f64::max)) })
    }

    /// The speed of someone who slides down ground that is too steep to stand on. They can steer, but
    /// not climb.
    fn slide(&mut self, ground: &Ground, normal: DVec3, feet: DVec3, walk: DVec3) {
        let ground = ground.motion.at(feet, ground.center);
        let level = DVec3::new(1.0, 0.0, 1.0);
        let carried = self.carried.unwrap_or_default();
        let mut slide = DVec3 { y: self.velocity.y, ..carried } - ground - DVec3::Y * GRAVITY * DT;
        slide -= normal * slide.dot(normal).min(0.0);
        slide -= slide.clamp_length_max(SLIDE * GRAVITY * normal.y * DT);
        slide -= slide * (slide.length() / FALL).min(1.0) * GRAVITY / FALL * DT;
        let downhill = (normal * level).normalize_or_zero();
        let walk = walk - downhill * walk.dot(downhill).min(0.0);
        let speed = ground + slide;
        self.carried = Some(DVec3 { y: carried.y, ..speed });
        self.velocity = speed + walk;
        self.skids = true;
    }

    /// Remembers what someone in the air touches: steep ground to slide on, or a wedge that holds them.
    fn find_slope(&mut self, world: &PhysicsWorld, up: DVec3, slipped: bool) -> Result<(), PhysicsError> {
        self.slope = None;
        self.walls.clear();
        if self.footing.is_some() {
            return Ok(());
        }
        let me = world.character(self.jolt).map_err(invalid)?;
        let fixed = [Layer::World, Layer::Hull].map(layers::object_layer);
        let ground = me.ground_body().and_then(|id| world.body(id).ok());
        if me.ground_state() == GroundState::OnGround && !slipped {
            self.wedge = ground.filter(|body| fixed.contains(&body.object_layer())).map(|body| body.id());
        }
        let mut flattest = WALL;
        let touching = |c: &&CharacterContact| c.had_collision || f64::from(c.distance) < PADDING;
        for contact in me.active_contacts().iter().filter(touching) {
            let Some(body) = contact.body.and_then(|id| world.body(id).ok()) else { continue };
            if contact.is_sensor || !fixed.contains(&body.object_layer()) {
                continue;
            }
            // A wall that leans is no slope, so look from the ship and from the horizon.
            let normal = vec_out(contact.surface_normal);
            let rise = normal.y.min(normal.dot(up));
            if contact.had_collision && rise > flattest && !slipped {
                flattest = rise;
                self.slope = Some((body.id(), pose(&body).rotation.inverse() * normal));
            }
            let away = vec_out(contact.contact_normal);
            let leans = away.y > 0.02 && away.dot(up) < WALL;
            let away = (away * DVec3::new(1.0, 0.0, 1.0)).normalize_or_zero();
            if leans {
                self.walls.push(away);
            }
            if !contact.had_collision {
                continue;
            }
            // What they fly into takes their speed off, and takes them along if it moves.
            let carried = self.carried.unwrap_or_default();
            let closing = (vec_out(contact.linear_velocity) - carried).dot(away);
            self.carried = Some(carried + away * closing.max(0.0));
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
    /// Under a low ceiling there is no room to look from higher up with the whole body, so then only the feet look.
    fn touchdown(
        &self,
        world: &PhysicsWorld,
        start: DVec3,
        by: DVec3,
        up: DVec3,
    ) -> Result<Option<DVec3>, PhysicsError> {
        let back = -up * STEP;
        let (start, by) = (start - back, by + back);
        let rotation = rotation_in(DQuat::from_rotation_arc(DVec3::Y, up))?;
        let look = |shape: oxijolt::Shape, middle: f64| {
            let cast = ShapeCast::new(&shape, point_in(start + up * middle), rotation, vec_in(by));
            // In a fixed order, so that a tie ends the same after loading a save.
            let hits = world.cast_shape_all(&cast, &QueryFilter::new().object_layers(&solid())).map_err(invalid)?;
            Ok::<_, PhysicsError>(hits.into_iter().next())
        };
        let length = (self.height / 2.0 - self.radius).max(0.01);
        let body = oxijolt::Shape::new_capsule(length as f32, self.radius as f32).map_err(invalid)?;
        let mut hit = look(body, self.height / 2.0)?;
        if hit.as_ref().is_some_and(|hit| hit.fraction <= 0.0) {
            let feet = oxijolt::Shape::new_sphere(self.radius as f32).map_err(invalid)?;
            hit = look(feet, self.radius)?;
        }
        let steepest = f64::from(world.character(self.jolt).map_err(invalid)?.cos_max_slope_angle());
        let ground = hit.filter(|hit| hit.fraction > 0.0 && vec_out(hit.normal).y >= steepest);
        Ok(ground.map(|hit| start + by * f64::from(hit.fraction)))
    }

    /// Looks for the ground below after someone was squeezed off it. Jolt doesn't follow the floor
    /// down after a push upwards. If the edge of a step beside them is in the way, they come
    /// down along it step by step.
    pub fn step_down(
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
        let below = below.unwrap_or(above);
        world.character_mut(self.jolt).map_err(invalid)?.set_position(point_in(below)).map_err(invalid)?;
        if self.footing.is_none() || self.sunk(world)? <= EDGE {
            return Ok(());
        }
        // Go down only as far as they fit. They stand on the edge until they are past it.
        let (mut fits, mut sinks) = (0.0, 1.0);
        for _ in 0..5 {
            let share = (fits + sinks) / 2.0;
            let place = point_in(above.lerp(below, share));
            world.character_mut(self.jolt).map_err(invalid)?.set_position(place).map_err(invalid)?;
            if self.sunk(world)? <= EDGE { fits = share } else { sinks = share }
        }
        let feet = above.lerp(below, fits);
        world.character_mut(self.jolt).map_err(invalid)?.set_position(point_in(feet)).map_err(invalid)?;
        if let Some(footing) = &mut self.footing {
            let ground = pose(&world.body(footing.body).map_err(invalid)?);
            let point = feet - Footing::lift(ground.rotation * footing.normal, up, self.radius);
            footing.point = ground.point_to_local(point);
            footing.home = footing.point;
        }
        Ok(())
    }

    /// How deep they are inside the ground or a ship, metres. Finds out what they touch first.
    fn sunk(&self, world: &mut PhysicsWorld) -> Result<f32, PhysicsError> {
        self.refresh(world)?;
        let me = world.character(self.jolt).map_err(invalid)?;
        let fixed = [Layer::World, Layer::Hull].map(layers::object_layer);
        let contacts = me.active_contacts();
        let fixed = contacts.iter().filter(|c| me.contact_object_layer(c).is_some_and(|layer| fixed.contains(&layer)));
        Ok(fixed.map(|c| -c.distance).fold(0.0, f32::max))
    }

    /// Where the feet have to stay if a body lifts them to `feet`, against something that doesn't give way.
    pub fn held_down(
        &self,
        world: &PhysicsWorld,
        before: DVec3,
        feet: DVec3,
        by: oxijolt::BodyId,
        up: DVec3,
    ) -> Result<Option<DVec3>, PhysicsError> {
        let rise = (feet - before).dot(up);
        if rise < 1e-6 {
            return Ok(None);
        }
        // Jolt sees things coming from 0.1 m away. Without one overhead, only a quick lift needs a closer look.
        let contacts = world.character(self.jolt).map_err(invalid)?.active_contacts();
        if rise < 0.05 && !contacts.iter().any(|c| vec_out(c.contact_normal).dot(up) < -0.1) {
            return Ok(None);
        }
        let low = feet - up * rise;
        let way = rise + PADDING;
        let turned = rotation_in(DQuat::from_rotation_arc(DVec3::Y, up))?;
        let capsule = capsule(self.height, self.radius)?;
        let cast = ShapeCast::new(&capsule, point_in(low + up * self.height / 2.0), turned, vec_in(up * way));
        let hits = world.cast_shape_all(&cast, &QueryFilter::new().object_layers(&solid())).map_err(invalid)?;
        let overhead = hits.iter().find(|hit| {
            let firm = hit.body != by && world.body(hit.body).is_ok_and(|body| !gives_way(&body));
            firm && vec_out(hit.normal).dot(up) < -0.1
        });
        let room = overhead.map(|hit| f64::from(hit.fraction) * way - PADDING);
        Ok(room.filter(|room| *room < rise).map(|room| low + up * room))
    }

    /// One step of someone who is squeezed between what they stand on and something overhead that doesn't give way. The
    /// ground goes on through their feet and they stay below, as nothing else can give. They can still walk out.
    fn stay_below(
        &mut self,
        world: &mut PhysicsWorld,
        before: DVec3,
        feet: DVec3,
        up: DVec3,
        walk: DVec3,
    ) -> Result<(), PhysicsError> {
        let Some(mut footing) = self.footing.take() else { return Ok(()) };
        let ground = Ground::of(&world.body(footing.body).map_err(invalid)?);
        let floor = footing.feet(&ground.pose, up, self.radius);
        let carried = ground.motion.at(floor, ground.center);
        self.carried = Some(carried);
        world.character_mut(self.jolt).map_err(invalid)?.set_position(point_in(feet)).map_err(invalid)?;
        self.change_height(world, up)?;
        self.glide_through(world, walk.reject_from(up), footing.body)?;
        let after = point_out(world.character(self.jolt).map_err(invalid)?.position());
        // The ground may end where they went.
        let from = floor + (after - feet).reject_from(up) + up * STEP;
        let ray = oxijolt::RayCast::new(point_in(from), vec_in(-up * 2.0 * STEP));
        let only = |id: oxijolt::BodyId| id == footing.body;
        let hits = world.cast_ray_all(&ray, &QueryFilter::new().body_filter(&only)).map_err(invalid)?;
        if let Some(hit) = hits.first() {
            footing.point = ground.pose.point_to_local(from - up * 2.0 * STEP * f64::from(hit.fraction));
            footing.normal = ground.pose.rotation.inverse() * vec_out(hit.normal);
            footing.home = footing.point;
            self.footing = Some(footing);
        }
        let moved = (after - before) / DT;
        self.velocity = DVec3 { y: moved.y.clamp(carried.y.min(0.0), carried.y.max(0.0)), ..moved };
        self.slope = None;
        self.walls.clear();
        self.slipping = false;
        self.pull_together(world)
    }

    /// How far the ground is through the feet of someone who is squeezed, metres.
    fn squeezed(&self, world: &PhysicsWorld) -> Result<f64, PhysicsError> {
        let me = world.character(self.jolt).map_err(invalid)?;
        let ground = self.footing.as_ref().and_then(|f| Some((f, world.body(f.body).ok()?)));
        let up = vec_out(me.up());
        let deep = ground.map_or(0.0, |(footing, ground)| {
            (footing.feet(&pose(&ground), up, self.radius) - point_out(me.position())).dot(up)
        });
        Ok(if deep > SUNK { deep } else { 0.0 })
    }

    /// The footing from the last step, unless the ground has gone or has been torn away from under
    /// the feet.
    fn keep_footing(&mut self, world: &PhysicsWorld, up: DVec3) -> Option<(Footing, Ground)> {
        let footing = self.footing.take()?;
        let ground = Ground::of(&world.body(footing.body).ok()?);
        let feet = footing.feet(&ground.pose, up, self.radius);
        let slips = self.slips(ground.motion.at(feet, ground.center));
        (!slips).then_some((footing, ground))
    }

    /// Whether something that moves like this is torn away from someone.
    pub fn slips(&self, ground: DVec3) -> bool {
        self.slip(ground).length() >= SLIP
    }

    /// How much faster the ground is than what the feet have followed so far. Rising ground always
    /// takes people along.
    fn slip(&self, ground: DVec3) -> DVec3 {
        let Some(carried) = self.carried else { return DVec3::ZERO };
        let slip = ground - carried;
        DVec3 { y: slip.y.min(0.0), ..slip }
    }

    /// `felt` a step later, brought along by feet that grip `ground`.
    pub fn follow(&self, felt: DVec3, ground: DVec3) -> DVec3 {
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
        self.skids = true;
        self.carried = self.carried.map(|carried| carried + slip.clamp_length_max(GRIP * DT));
        self.velocity.y = self.velocity.y.max(speed.y);
        self.footing = None;
    }

    /// Moves for one step and stops at whatever is in the way.
    pub fn glide(&self, world: &mut PhysicsWorld, by: DVec3, how: &ExtendedUpdateSettings) -> Result<(), PhysicsError> {
        world.character_mut(self.jolt).map_err(invalid)?.set_linear_velocity(speed_in(by)).map_err(invalid)?;
        let filter = solid();
        let filter = QueryFilter::new().object_layers(&filter);
        world.update_character(self.jolt, DT as f32, vec_in(-DVec3::Y * GRAVITY), how, &filter).map_err(invalid)
    }

    /// The same on the level, and right through one body.
    fn glide_through(&self, world: &mut PhysicsWorld, by: DVec3, it: oxijolt::BodyId) -> Result<(), PhysicsError> {
        world.character_mut(self.jolt).map_err(invalid)?.set_linear_velocity(speed_in(by)).map_err(invalid)?;
        let (layers, others) = (solid(), |id: oxijolt::BodyId| id != it);
        let filter = QueryFilter::new().object_layers(&layers).body_filter(&others);
        let none = vec_in(DVec3::ZERO);
        let how = ExtendedUpdateSettings::default().walk_stairs_step_up(none).stick_to_floor_step_down(none);
        world.update_character(self.jolt, DT as f32, none, &how, &filter).map_err(invalid)
    }

    /// Shoves loose things out of the way. Jolt can do this too, but it pushes several times a step
    /// and at chest height, which tips crates over and sends them off faster than anyone walks.
    pub fn push(&self, world: &mut PhysicsWorld, wanted: DVec3) -> Result<(), PhysicsError> {
        let ground = self.support();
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
        let (position, ground) = match &self.rest {
            Some(rest) => (rest.position, Some(rest.ground)),
            None => {
                let ground = self.support().and_then(|id| world.body(id).ok());
                let position = point_out(world.character(self.jolt).map_err(invalid)?.position());
                (position, ground.map(|b| BodyId(b.user_data())))
            }
        };
        Ok(CharacterState {
            position,
            velocity: self.velocity,
            ground,
            grounded: self.footing.is_some(),
            ladder: self.hold.as_ref().map(|h| h.ladder),
            height: self.height,
            squeezed: self.squeezed(world)?,
            stride: self.strides.stride,
            resting: self.rest.is_some(),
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

    /// Call after every physics step, with whatever may have moved.
    pub fn set_bodies<'a>(&self, bodies: impl Iterator<Item = oxijolt::BodyRef<'a>>) {
        let mut seen = self.lock();
        for body in bodies {
            seen.centers.insert(body.id(), point_out(body.center_of_mass_position()));
            let prop = body.object_layer() == layers::object_layer(Layer::Prop);
            if prop && body.motion_type() == MotionType::Dynamic {
                seen.loose.insert(body.id());
            }
        }
    }

    /// For what is taken out of the world.
    pub fn forget(&self, body: oxijolt::BodyId) {
        let mut seen = self.lock();
        seen.centers.remove(&body);
        seen.loose.remove(&body);
    }

    #[cfg(test)]
    pub fn centers(&self) -> HashMap<oxijolt::BodyId, DVec3> {
        self.lock().centers.clone()
    }

    pub fn set_ground(&self, ground: Option<(Motion, DVec3)>) {
        self.lock().ground = ground;
    }

    /// Loose things can't move someone who stands still: they hit the solid body, which stops them.
    pub fn set_planted(&self, on: Option<oxijolt::BodyId>) {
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
        if !seen.loose.contains(&body) {
            // Ships and the person on their deck have moved already. Moving again would throw them ahead of a ship
            // that pushes them, and make them shake against a wall.
            let _ = velocity.set_linear_velocity(oxijolt::Vec3::ZERO);
            let _ = velocity.set_angular_velocity(oxijolt::Vec3::ZERO);
            return;
        }
        let linear = vec_out(velocity.linear_velocity()) - ground.at(*at, center);
        let angular = vec_out(velocity.angular_velocity()) - ground.angular;
        // Refused only beyond 500 m/s, for something far off the end of a spinning ship.
        let _ = velocity.set_linear_velocity(vec_in(linear));
        let _ = velocity.set_angular_velocity(vec_in(angular));
    }
}
