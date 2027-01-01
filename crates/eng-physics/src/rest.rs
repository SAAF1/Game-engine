//! People who stand still cost next to nothing.
//!
//! Someone who has stood firmly on the same body for a while rests: they are carried along by the point they stand on,
//! without asking Jolt what is around them. That can't change while everything near them moves with the same body, so
//! before each step we only look for what doesn't. They wake at once when they are told to do something, are pushed,
//! lose their footing, or something comes close.

use crate::character::{Character, Footing, Ground, solid};
use crate::units::*;
use crate::world::Body;
use crate::*;
use oxijolt::{Activation, CollideShape, MotionType, PhysicsWorld, QueryFilter};
use std::collections::{BTreeMap, HashMap, HashSet};

/// Someone who stood firmly for this many steps rests: half a second.
const SETTLES: u32 = 30;
/// Someone who can't get back to their spot in this many steps is stuck, and rests where they are: two seconds. Where
/// there is less room than they need, walls would push them back and forth forever.
const STUCK: u32 = 120;
/// Feet that move less than this over the ground in a step stand firmly, metres.
const FIRM: f64 = 1e-4;
/// Nobody rests with a wall, ship or door this close that moves differently from their ground, metres.
const CLOSE: f64 = 0.1;
/// How far to look for those, metres. The gap that was found is good for as long as they need to cross it.
const CLEAR: f64 = 1.0;
/// Slower than this, seen from the ground, something moves along with it, m/s.
const SAME: f64 = 1e-5;
/// Something that doesn't move may be this deep in someone, metres: what they lean against.
const TOUCH: f64 = 0.005;
/// Loose things get someone's solid body into the world when they are this close, metres, or could be within a few steps.
const LOOSE: f64 = 0.05;
const STEPS_AHEAD: f64 = 4.0;
/// They have to be this much further off before it goes again, metres.
const LEAVES: f64 = 0.1;
/// A blow that changes the speed of someone's solid body by this much wakes them, m/s.
const NUDGE: f64 = 0.01;
/// How far someone's head may tilt as seen from the ground, radians.
const TILT: f64 = 1e-3;
/// Loose things are sorted into squares this wide, metres.
const SQUARE: f64 = 2.0;
/// Something that covers more squares than this isn't sorted.
const MOST_SQUARES: f64 = 1000.0;
/// From the first square to the last if there is none.
const NOWHERE: [(i32, i32); 2] = [(i32::MAX, i32::MAX), (i32::MIN, i32::MIN)];

/// How someone rests. Where they stand is in their [`Footing`].
pub struct Rest {
    pub ground: BodyId,
    /// Where the feet are in the world. Jolt's own character stays behind while the solid body is out of the world.
    pub position: DVec3,
    /// Which way the head points, in the space of the ground.
    pub up: DVec3,
    /// How far anything that isn't loose can still move before we have to look again, metres. Negative if we have to
    /// look in any case.
    pub free: f64,
    /// They came to rest between the walls as those are now, so it doesn't matter how deep in them any is.
    pub settled: bool,
    /// They are stuck. Loose things may still push them out of there.
    pub tight: bool,
    /// Whether the solid body is in the world, for loose things to bump into.
    pub braced: bool,
    /// The velocity it got for this step.
    pub told: DVec3,
}

/// What someone stood on before a step.
pub struct Stood {
    body: oxijolt::BodyId,
    point: DVec3,
    home: DVec3,
}

impl Stood {
    pub fn on(footing: &Footing) -> Self {
        let Footing { body, point, home, .. } = *footing;
        Self { body, point, home }
    }
}

/// Something that doesn't move with someone's ground.
struct Thing {
    /// The ground as seen from it.
    ground: Pose,
    low: DVec3,
    high: DVec3,
    /// No part of it moves faster over the ground, m/s.
    speed: f64,
}

impl Thing {
    fn of(body: &Body, at: &Ground, ground: &Ground) -> Self {
        let back = at.pose.rotation.inverse();
        let turning = (at.motion.angular - ground.motion.angular).length();
        let sliding = (at.motion.linear - ground.motion.at(at.center, ground.center)).length();
        let position = back * (ground.pose.position - at.pose.position);
        Self {
            ground: Pose { position, rotation: back * ground.pose.rotation },
            low: body.bounds.0,
            high: body.bounds.1,
            speed: sliding + turning * (2.0 * body.size.1 + CLEAR),
        }
    }

    /// Whether its box is this close to a line, given in the space of the ground.
    fn is_near(&self, [a, b]: [DVec3; 2], gap: f64) -> bool {
        let (a, b) = (self.ground.point_to_world(a), self.ground.point_to_world(b));
        (a.min(b) - gap).cmple(self.high).all() && (a.max(b) + gap).cmpge(self.low).all()
    }
}

/// What there is around one body that people rest on.
struct Around {
    ground: Ground,
    loose: Vec<Thing>,
    /// Which loose things are over each square of the ground.
    squares: HashMap<(i32, i32), Vec<usize>>,
    /// The lowest and highest of those squares. Most people are outside, and looking a square up takes longer.
    span: [(i32, i32); 2],
    /// Loose things that are over too many of them.
    wide: Vec<usize>,
    /// What isn't loose, unless it moves along with the ground.
    moving: HashMap<oxijolt::BodyId, Thing>,
    /// What people don't look out for: the ground, and loose things, which they feel when they are pushed.
    ignore: HashSet<oxijolt::BodyId>,
}

impl Around {
    /// `tallest` is how tall the people are at most.
    fn of(world: &PhysicsWorld, bodies: &BTreeMap<BodyId, Body>, id: oxijolt::BodyId, tallest: f64) -> Option<Self> {
        let ground = Ground::of(&world.body(id).ok()?);
        let (mut loose, mut moving, mut ignore) = (Vec::new(), HashMap::new(), HashSet::from([id]));
        for body in bodies.values().filter(|body| body.jolt != id) {
            let is_loose = match (body.desc.layer, body.desc.kind) {
                (Layer::Prop, BodyKind::Dynamic) => true,
                (Layer::Prop | Layer::World | Layer::Hull, _) => false,
                // People don't notice these.
                (Layer::Projectile | Layer::Debris | Layer::Sensor, _) => continue,
            };
            let Ok(now) = world.body(body.jolt) else { continue };
            let thing = Thing::of(body, &Ground::of(&now), &ground);
            if is_loose {
                loose.push(thing);
                ignore.insert(body.jolt);
            } else if thing.speed > SAME {
                moving.insert(body.jolt, thing);
            }
        }
        let mut around =
            Self { ground, loose, squares: HashMap::new(), span: NOWHERE, wide: Vec::new(), moving, ignore };
        around.sort(tallest);
        Some(around)
    }

    fn sort(&mut self, tallest: f64) {
        for (i, thing) in self.loose.iter().enumerate() {
            let turned = DMat3::from_quat(thing.ground.rotation.inverse());
            let middle = thing.ground.point_to_local((thing.low + thing.high) / 2.0);
            let half = (thing.high - thing.low) / 2.0;
            let half = turned.x_axis.abs() * half.x + turned.y_axis.abs() * half.y + turned.z_axis.abs() * half.z;
            let half = half + tallest + reach(thing, true);
            let (low, high) = (((middle - half) / SQUARE).floor(), ((middle + half) / SQUARE).floor());
            let count = high - low + 1.0;
            if count.x * count.z > MOST_SQUARES {
                self.wide.push(i);
                continue;
            }
            let (low, high) = ((low.x as i32, low.z as i32), (high.x as i32, high.z as i32));
            let [from, to] = self.span;
            self.span = [(from.0.min(low.0), from.1.min(low.1)), (to.0.max(high.0), to.1.max(high.1))];
            for x in low.0..=high.0 {
                for z in low.1..=high.1 {
                    self.squares.entry((x, z)).or_default().push(i);
                }
            }
        }
    }

    fn loose_near(&self, line: [DVec3; 2], radius: f64, braced: bool) -> bool {
        let square = (line[0] / SQUARE).floor();
        let (x, z) = (square.x as i32, square.z as i32);
        let [from, to] = self.span;
        let within = (from.0..=to.0).contains(&x) && (from.1..=to.1).contains(&z);
        let here = within.then(|| self.squares.get(&(x, z))).flatten();
        let mut things = here.into_iter().flatten().chain(&self.wide).map(|i| &self.loose[*i]);
        things.any(|thing| thing.is_near(line, radius + reach(thing, braced)))
    }
}

/// The box in which something new matters to someone who rests with their feet here. It is turned any way they lean.
pub fn surroundings(feet: DVec3, height: f64) -> (DVec3, DVec3) {
    let reach = DVec3::splat(height + CLEAR);
    (feet - reach, feet + reach)
}

/// How close a loose thing may come to someone whose solid body isn't in the world, metres.
fn reach(thing: &Thing, braced: bool) -> f64 {
    LOOSE + STEPS_AHEAD * DT * thing.speed + if braced { LEAVES } else { 0.0 }
}

/// Call before the physics step: finds out for everybody who rests whether something else than their ground is near.
pub fn look_around(
    world: &mut PhysicsWorld,
    bodies: &BTreeMap<BodyId, Body>,
    people: &mut BTreeMap<CharacterId, Character>,
) -> Result<(), PhysicsError> {
    let resting = people.values().filter(|who| who.rest.is_some());
    let tallest = resting.map(|who| who.height).fold(0.0, f64::max);
    let mut grounds = HashMap::new();
    for who in people.values_mut().filter(|who| who.rest.is_some()) {
        let Some(id) = who.footing.as_ref().map(|footing| footing.body) else { continue };
        let around = grounds.entry(id).or_insert_with(|| Around::of(world, bodies, id, tallest));
        match around {
            Some(around) => who.look(world, around)?,
            None => who.wake(world)?,
        }
    }
    Ok(())
}

/// The bodies that people rest on, each looked up once after a step.
#[derive(Default)]
pub struct Grounds(BTreeMap<oxijolt::BodyId, Option<Bearer>>);

struct Bearer {
    ground: Ground,
    /// What everybody who rests on it adds to its momentum in this step, straight down, and that times where they do.
    weight: f64,
    moment: DVec3,
}

impl Grounds {
    /// Call when everybody has made their step. People who rest weigh down on what they stand on like anyone else.
    pub fn press(self, world: &mut PhysicsWorld) {
        for (id, bearer) in self.0 {
            let Some(Bearer { weight, moment, .. }) = bearer.filter(|bearer| bearer.weight > 0.0) else { continue };
            let Ok(mut body) = world.body_mut(id) else { continue };
            if body.motion_type() == MotionType::Dynamic {
                // Jolt refuses a push that would spin something tiny too fast. That must not stop the world.
                let _ = body.add_impulse_at_point(force_in(-DVec3::Y * weight), point_in(moment / weight));
            }
        }
    }
}

impl Character {
    /// Nobody told them to do anything but stand.
    fn is_idle(&self) -> bool {
        let CharacterInput { walk, jump, climb, .. } = self.input;
        walk.x == 0.0
            && walk.z == 0.0
            && !jump
            && climb.is_none_or(|speed| !speed.is_finite())
            && (self.wanted_height() - self.height).abs() < 1e-6
    }

    /// Call after someone's step, with what they stood on before it.
    pub fn settle(&mut self, world: &PhysicsWorld, before: Option<Stood>) -> Result<(), PhysicsError> {
        let calm =
            self.is_idle() && self.strides.feet_are_done() && self.hold.is_none() && !self.skids && !self.slipping;
        let stood = self.footing.as_ref().filter(|_| calm).zip(before).filter(|(now, before)| now.body == before.body);
        let Some((footing, before)) = stood else {
            (self.still, self.stuck) = (0, 0);
            return Ok(());
        };
        let firm = footing.point.distance(before.point) < FIRM;
        self.still = if firm { (self.still + 1).min(SETTLES) } else { 0 };
        self.stuck = if !firm && footing.home == before.home { (self.stuck + 1).min(STUCK) } else { 0 };
        if self.still < SETTLES && self.stuck < STUCK {
            return Ok(());
        }
        let ground = world.body(footing.body).map_err(invalid)?;
        // Something loose under them could tip over, which is more than being carried along.
        if crate::character::gives_way(&ground) || ground.user_data() == 0 {
            return Ok(());
        }
        let me = world.character(self.jolt).map_err(invalid)?;
        self.rest = Some(Rest {
            ground: BodyId(ground.user_data()),
            position: point_out(me.position()),
            up: pose(&ground).rotation.inverse() * self.up(world),
            free: -1.0,
            settled: true,
            tight: self.stuck == STUCK,
            braced: true,
            told: DVec3::ZERO,
        });
        Ok(())
    }

    /// Someone who rests looks for what could touch them in the coming step.
    fn look(&mut self, world: &mut PhysicsWorld, around: &Around) -> Result<(), PhysicsError> {
        let (Some(footing), Some(rest)) = (&self.footing, &mut self.rest) else { return Ok(()) };
        let line = [self.radius, self.height - self.radius].map(|height| footing.point + rest.up * height);
        let near = |thing: &&Thing| thing.is_near(line, self.radius + CLEAR + thing.speed * DT);
        let fastest = around.moving.values().filter(near).map(|thing| thing.speed).reduce(f64::max);
        if let Some(speed) = fastest.filter(|_| rest.free >= 0.0) {
            rest.free = (rest.free - speed * DT).max(0.0);
        }
        if rest.free < 0.0 || (rest.free == 0.0 && fastest.is_some()) {
            let up = around.ground.pose.rotation * rest.up;
            let feet = footing.feet(&around.ground.pose, up, self.radius);
            let Some(gap) = self.gap(world, around, feet, up)? else { return self.wake(world) };
            if let Some(rest) = &mut self.rest {
                rest.free = (gap - CLOSE).max(0.0);
            }
        }
        let (braced, tight) = self.rest.as_ref().map_or((false, false), |rest| (rest.braced, rest.tight));
        match (braced, around.loose_near(line, self.radius, braced)) {
            (_, true) if tight => self.wake(world),
            (true, false) => self.unbrace(world),
            (false, true) => self.stand_in(world),
            _ => Ok(()),
        }
    }

    /// How far off the nearest thing is that isn't loose, metres. `None` if something is too close to rest.
    fn gap(&self, world: &PhysicsWorld, around: &Around, feet: DVec3, up: DVec3) -> Result<Option<f64>, PhysicsError> {
        let half = (self.height / 2.0 - self.radius).max(0.01);
        let body = oxijolt::Shape::new_capsule(half as f32, self.radius as f32).map_err(invalid)?;
        let turned = rotation_in(DQuat::from_rotation_arc(DVec3::Y, up))?;
        let place = point_in(feet + up * self.height / 2.0);
        let query = CollideShape::new(&body, place, turned).max_separation_distance(CLEAR as f32);
        let (layers, only) = (solid(), |id: oxijolt::BodyId| !around.ignore.contains(&id));
        let filter = QueryFilter::new().object_layers(&layers).body_filter(&only);
        let hits = world.collide_shape(&query, &filter).map_err(invalid)?;
        let deepest = if self.rest.as_ref().is_some_and(|rest| rest.settled) { f64::MIN } else { -TOUCH };
        let mut nearest = CLEAR;
        for hit in &hits {
            let gap = -f64::from(hit.penetration_depth);
            // Someone may lean against what moves along with their ground.
            if gap < if around.moving.contains_key(&hit.body) { CLOSE } else { deepest } {
                return Ok(None);
            }
            nearest = nearest.min(gap);
        }
        Ok(Some(nearest))
    }

    /// Carries someone who rests along. False if they woke up instead, and still have to make their step.
    pub fn stay(&mut self, world: &mut PhysicsWorld, grounds: &mut Grounds) -> Result<bool, PhysicsError> {
        if self.rest.is_none() {
            return Ok(false);
        }
        if self.is_idle() && self.carry(world, grounds)? {
            return Ok(true);
        }
        self.wake(world)?;
        Ok(false)
    }

    /// False if they can't stay as they are.
    fn carry(&mut self, world: &mut PhysicsWorld, grounds: &mut Grounds) -> Result<bool, PhysicsError> {
        let (Some(footing), Some(rest)) = (&self.footing, &self.rest) else { return Ok(false) };
        let bearer = |ground| Bearer { ground, weight: 0.0, moment: DVec3::ZERO };
        let look_up = || world.body(footing.body).ok().map(|body| bearer(Ground::of(&body)));
        let Some(bearer) = grounds.0.entry(footing.body).or_insert_with(look_up) else { return Ok(false) };
        let ground = &bearer.ground;
        if rest.braced {
            let now = vec_out(world.body(self.solid).map_err(invalid)?.linear_velocity());
            if now.distance(rest.told) > NUDGE {
                return Ok(false);
            }
        }
        let up = self.up(world);
        let steepest = self.steepest;
        let feet = footing.feet(&ground.pose, up, self.radius);
        let speed = ground.motion.at(feet, ground.center);
        let tilted = (ground.pose.rotation * rest.up).distance(up) > TILT;
        if tilted || (ground.pose.rotation * footing.normal).y < steepest || self.slips(speed) {
            return Ok(false);
        }
        let weight = self.mass * GRAVITY * DT * (ground.pose.rotation * footing.normal).y;
        bearer.weight += weight;
        bearer.moment += ground.pose.point_to_world(footing.point) * weight;
        let carried = self.carried.map_or(speed, |felt| self.follow(felt, speed));
        // As someone who stands and is awake would show it.
        let moved = (feet - rest.position) / DT;
        let level = DVec3::new(1.0, 0.0, 1.0);
        let most = (carried * level).length().max((speed * level).length());
        let sideways = (moved * level).clamp_length_max(most);
        self.velocity = DVec3 { y: moved.y.min(carried.y.max(0.0)), ..sideways };
        self.carried = Some(carried);
        let braced = rest.braced;
        if let Some(rest) = &mut self.rest {
            rest.position = feet;
        }
        if braced {
            self.catch_up(world)?;
        }
        Ok(true)
    }

    /// Brings Jolt's character and the solid body to where someone who rests is.
    fn catch_up(&self, world: &mut PhysicsWorld) -> Result<(), PhysicsError> {
        let Some(rest) = &self.rest else { return Ok(()) };
        self.stand_up(world)?;
        world.character_mut(self.jolt).map_err(invalid)?.set_position(point_in(rest.position)).map_err(invalid)?;
        self.pull_together(world)
    }

    /// Puts the solid body of someone who rests back into the world.
    fn stand_in(&mut self, world: &mut PhysicsWorld) -> Result<(), PhysicsError> {
        self.catch_up(world)?;
        let mut solid = world.body_mut(self.solid).map_err(invalid)?;
        solid.set_object_layer(layers::person(), Activation::Activate).map_err(invalid)?;
        if let Some(rest) = &mut self.rest {
            rest.braced = true;
        }
        Ok(())
    }

    /// Nothing loose can reach them, so the solid body needn't take part. It stays where it is and touches nothing.
    fn unbrace(&mut self, world: &mut PhysicsWorld) -> Result<(), PhysicsError> {
        let mut solid = world.body_mut(self.solid).map_err(invalid)?;
        solid.set_linear_velocity(oxijolt::Vec3::ZERO).map_err(invalid)?;
        solid.set_object_layer(layers::resting_person(), Activation::DontActivate).map_err(invalid)?;
        solid.deactivate().map_err(invalid)?;
        if let Some(rest) = &mut self.rest {
            rest.braced = false;
        }
        Ok(())
    }

    /// They stand on the same spot as before, but find out for themselves again what is around them.
    pub fn wake(&mut self, world: &mut PhysicsWorld) -> Result<(), PhysicsError> {
        (self.still, self.stuck) = (0, 0);
        let Some(rest) = &self.rest else { return Ok(()) };
        if !rest.braced {
            self.stand_in(world)?;
        }
        self.rest = None;
        self.refresh(world)
    }
}
