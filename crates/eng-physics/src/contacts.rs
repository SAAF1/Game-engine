//! Turns Jolt's contact events into our list.

use crate::units::*;
use crate::world::Body;
use crate::*;
use oxijolt::{ContactEvent, ContactManifold, ContactPoint, ContactSettings, PhysicsWorld, SubShapeIdPair};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};

/// Rounds of collision detection and solving in each `DT`. With one, a crate that falls over at 5 m/s
/// is 8 cm into the deck before Jolt notices.
pub const COLLISION_STEPS: u32 = 4;
/// How long one takes, seconds.
const ROUND: f64 = DT / COLLISION_STEPS as f64;
/// Bodies closer than this still touch, metres. Resting things hover by rounding, and a contact that
/// opens this little between two rolls of the ship isn't a new hit when it closes.
const TOUCH_GAP: f64 = 0.002;
/// Slowest hit that bounces, m/s. Jolt's default.
const MIN_BOUNCE_SPEED: f64 = 1.0;
/// A contact that stops things by more than this is a hit, m/s. Weight alone does it by 0.16 m/s in a step.
const HIT: f64 = 0.5;
/// Contacts this close to each other are in the same place, metres.
const SAME_PLACE: f64 = 0.05;
/// What gravity and whatever holds something up do to its speed in a step, m/s, with a little to spare. Forces aren't
/// known here, so a smaller change is no sign of a hit.
const NO_HIT: f64 = 1.05 * GRAVITY * DT;
/// After this many the number no longer changes much.
const BLOW_ROUNDS: u32 = 20;

/// If Jolt's depth of a contact is this much more than its points say, it is wrong, metres.
const SURE: f64 = 0.01;

/// For ids and numbers that come from here and not from outside, so nobody can choose them badly on purpose. A step looks up
/// tens of thousands when a wall falls, and the usual one takes most of that time.
#[derive(Default)]
pub struct Quick(u64);

impl Hasher for Quick {
    fn write(&mut self, bytes: &[u8]) {
        bytes.iter().for_each(|byte| self.write_u64(u64::from(*byte)));
    }

    fn write_u32(&mut self, number: u32) {
        self.write_u64(u64::from(number));
    }

    fn write_u64(&mut self, number: u64) {
        self.0 = (self.0.rotate_left(5) ^ number).wrapping_mul(0x517c_c1b7_2722_0a95);
    }

    /// The lists look at the lowest and at the highest bits, and only the highest are well mixed.
    fn finish(&self) -> u64 {
        self.0 ^ (self.0 >> 32)
    }
}

pub type Set<T> = HashSet<T, BuildHasherDefault<Quick>>;
pub type Map<K, T> = HashMap<K, T, BuildHasherDefault<Quick>>;

/// How the moving bodies were about to move before the step.
pub type Before = Map<oxijolt::BodyId, Approach>;

#[derive(Debug, PartialEq)]
pub struct Approach {
    /// Including the gravity of this step.
    pub motion: Motion,
    /// Without it, m/s.
    pub start: DVec3,
    pub center: DVec3,
    /// Kilograms. `None` if collisions can't move it.
    pub mass: Option<f64>,
    /// Checked along its whole path, so it may hit something far from where the step ends.
    pub swept: bool,
}

/// Two bodies, and which part of each touches the other.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Pair {
    pub bodies: [oxijolt::BodyId; 2],
    pub parts: [u32; 2],
}

impl From<SubShapeIdPair> for Pair {
    fn from(pair: SubShapeIdPair) -> Self {
        Self { bodies: [pair.body1, pair.body2], parts: [pair.sub_shape1.to_raw(), pair.sub_shape2.to_raw()] }
    }
}

impl Approach {
    /// A hit comes at any moment of the step, and until then the body went on as it was. Afterwards it moved
    /// as it does now, so the place where it ended up tells when that was.
    fn center_at_the_hit(&self, body: &oxijolt::BodyRef<'_>) -> DVec3 {
        let after = vec_out(body.linear_velocity());
        let change = self.motion.linear - after;
        let time = if after.distance(self.start) < NO_HIT {
            // Nothing has hit it, but something is near. That was seen in the last round, or it would have.
            DT - ROUND
        } else {
            let moved = point_out(body.center_of_mass_position()) - self.center;
            (moved - after * DT).dot(change) / change.length_squared()
        };
        self.center + self.motion.linear * time.clamp(0.0, DT)
    }
}

/// Something about two bodies.
pub trait OfTwo: Copy + Eq + std::hash::Hash {
    fn bodies(&self) -> [oxijolt::BodyId; 2];
}

impl OfTwo for Pair {
    fn bodies(&self) -> [oxijolt::BodyId; 2] {
        self.bodies
    }
}

impl OfTwo for [oxijolt::BodyId; 2] {
    fn bodies(&self) -> [oxijolt::BodyId; 2] {
        *self
    }
}

/// What is asleep, and which of it each body has. So a step only looks at bodies that are awake, however many sleep.
pub struct Asleep<P> {
    all: Set<P>,
    of: Map<oxijolt::BodyId, Set<P>>,
}

impl<P> Default for Asleep<P> {
    fn default() -> Self {
        Self { all: Set::default(), of: Map::default() }
    }
}

impl<P: OfTwo> Extend<P> for Asleep<P> {
    fn extend<T: IntoIterator<Item = P>>(&mut self, pairs: T) {
        pairs.into_iter().for_each(|pair| self.insert(pair));
    }
}

impl<P: OfTwo> FromIterator<P> for Asleep<P> {
    fn from_iter<T: IntoIterator<Item = P>>(pairs: T) -> Self {
        let mut all = Self::default();
        all.extend(pairs);
        all
    }
}

impl<P: OfTwo> Asleep<P> {
    /// In no order.
    pub fn iter(&self) -> impl Iterator<Item = &P> {
        self.all.iter()
    }

    fn contains(&self, pair: &P) -> bool {
        self.all.contains(pair)
    }

    fn insert(&mut self, pair: P) {
        if self.all.insert(pair) {
            for body in pair.bodies() {
                self.of.entry(body).or_default().insert(pair);
            }
        }
    }

    fn remove(&mut self, pair: &P) {
        self.all.remove(pair);
        for body in pair.bodies() {
            if let Some(of) = self.of.get_mut(&body) {
                of.remove(pair);
                if of.is_empty() {
                    self.of.remove(&body);
                }
            }
        }
    }

    fn having(&self, body: &oxijolt::BodyId) -> Vec<P> {
        self.of.get(body).into_iter().flatten().copied().collect()
    }

    /// Takes out what isn't asleep any more. Only `bodies` may have woken or gone.
    fn woken(&mut self, world: &PhysicsWorld, bodies: &Set<oxijolt::BodyId>) -> Vec<P> {
        if self.all.is_empty() {
            return Vec::new();
        }
        let mut woken: Vec<_> = bodies.iter().flat_map(|body| self.having(body)).collect();
        woken.retain(|pair| !is_asleep(world, &pair.bodies()));
        woken.iter().for_each(|pair| self.remove(pair));
        woken
    }
}

/// A body that got another shape since the last step, with what came off it, and whatever touched it. Any of the former
/// may now touch any of them all. That is a pair for every two, and nearly all are awake and forgotten a step later, so
/// they aren't written down one by one.
struct Fresh {
    ones: Set<oxijolt::BodyId>,
    others: Set<oxijolt::BodyId>,
}

impl Fresh {
    fn contains(&self, [a, b]: [oxijolt::BodyId; 2]) -> bool {
        let goes = |one, other| self.ones.contains(one) && (self.ones.contains(other) || self.others.contains(other));
        goes(&a, &b) || goes(&b, &a)
    }

    /// May name a pair twice.
    fn pairs(&self) -> impl Iterator<Item = [oxijolt::BodyId; 2]> {
        let all = move || self.ones.iter().chain(&self.others);
        self.ones
            .iter()
            .flat_map(move |one| all().filter(move |other| *other != one).map(|other| sorted([*one, *other])))
    }
}

#[derive(Default)]
pub struct Contacts {
    pub list: Vec<Contact>,
    /// Pairs that touch, so a contact that starts again after a sleep isn't reported as new.
    /// Only looked up, never walked in an order that matters.
    pub touching: Set<Pair>,
    /// The part of `touching` that Jolt stopped reporting because a body fell asleep.
    pub sleeping: Asleep<Pair>,
    /// Bodies that touched when one of them got another shape, the lower one first. Its parts have other numbers now, so
    /// until they are seen awake again, nobody knows which ones touch.
    pub renewed: Asleep<[oxijolt::BodyId; 2]>,
    /// The same, of what changed since the last step.
    fresh: Vec<Fresh>,
    /// Bodies that have gone since the last step, or may have.
    gone: Set<oxijolt::BodyId>,
}

fn sorted([a, b]: [oxijolt::BodyId; 2]) -> [oxijolt::BodyId; 2] {
    if a.to_raw() <= b.to_raw() { [a, b] } else { [b, a] }
}

impl Contacts {
    /// Jolt has this body no more.
    pub fn forget(&mut self, body: oxijolt::BodyId) {
        self.gone.insert(body);
    }

    /// A body got another shape, and these came off it. Whatever touched it still does, and may now touch them instead.
    pub fn renew(&mut self, body: oxijolt::BodyId, pieces: &[oxijolt::BodyId]) {
        let touched = self.touching.iter().map(|pair| pair.bodies).chain(self.renewed.iter().copied());
        let others = touched.filter(|pair| pair.contains(&body)).map(|[a, b]| if a == body { b } else { a });
        let mut others: Set<_> = others.collect();
        for fresh in &self.fresh {
            if fresh.ones.contains(&body) {
                others.extend(fresh.ones.iter().chain(&fresh.others).filter(|other| **other != body));
            } else if fresh.others.contains(&body) {
                others.extend(&fresh.ones);
            }
        }
        let ones = std::iter::once(&body).chain(pieces).copied().collect();
        self.fresh.push(Fresh { ones, others: others.clone() });
        self.gone.extend(others);
        self.touching.retain(|pair| !pair.bodies.contains(&body));
        self.sleeping.having(&body).iter().for_each(|pair| self.sleeping.remove(pair));
    }

    fn is_renewed(&self, pair: [oxijolt::BodyId; 2]) -> bool {
        self.renewed.contains(&sorted(pair)) || self.fresh.iter().any(|fresh| fresh.contains(pair))
    }

    /// Everything in `renewed`, in no order, also what came since the last step.
    pub fn all_renewed(&self) -> Set<[oxijolt::BodyId; 2]> {
        self.renewed.iter().copied().chain(self.fresh.iter().flat_map(Fresh::pairs)).collect()
    }

    pub fn update(&mut self, world: &mut PhysicsWorld, before: &Before, bodies: &BTreeMap<BodyId, Body>) {
        // Where each pair is in `found`, and its gap there. A pair comes up once for every collision step.
        let mut seen = Map::default();
        let mut found: Vec<Contact> = Vec::new();
        // Whether a pair touched before this step, if that has changed.
        let mut touched_before = Map::default();
        // How often each pair came together, less how often it parted. Something quick can do both
        // within a step, and Jolt doesn't say in which order.
        let mut changes: Map<Pair, i32> = Map::default();
        for event in world.take_events().contacts {
            let (manifold, settings, added) = match event {
                ContactEvent::Added { manifold, settings, .. } => (manifold, settings, true),
                ContactEvent::Persisted { manifold, settings } => (manifold, settings, false),
                ContactEvent::Removed(pair) => {
                    *changes.entry(pair.into()).or_default() -= 1;
                    continue;
                }
            };
            if added {
                *changes.entry(manifold.pair.into()).or_default() += 1;
            }
            let pair = Pair::from(manifold.pair);
            let known = self.touching.contains(&pair) || self.is_renewed(pair.bodies);
            // Jolt also reports bodies that are only near each other, up to 20 mm apart.
            let gap = -f64::from(manifold.penetration_depth);
            let (coming, closing, stopped) = meeting(world, &manifold, before);
            // How fast they came together is only known for the start of the step. If another corner hit first, this
            // one may have come faster, but then the step stopped it.
            let hit = stopped > HIT;
            let reaches =
                gap <= 0.0 || (closing * ROUND >= gap && (gap < TOUCH_GAP || is_pushed(world, &manifold, before)));
            if !reaches && !hit && !(known && gap < TOUCH_GAP) {
                if !seen.contains_key(&pair) && self.touching.remove(&pair) {
                    touched_before.entry(pair).or_insert(true);
                }
                continue;
            }
            if self.touching.insert(pair) {
                touched_before.entry(pair).or_insert(false);
            }
            // Something that rests on one corner may come down hard on another.
            let started = (!known || (hit && closing > HIT)) && !self.goes_on(world, &manifold, before);
            // It hit when it was nearest. What is swept can be anywhere by then, so its first contact counts.
            let swept = pair.bodies.iter().any(|id| before.get(id).is_some_and(|b| b.swept));
            let earlier: Option<(usize, f64)> = seen.get(&pair).copied();
            let better =
                earlier.is_none_or(|(i, last)| started && (!found[i].started || (!swept && last > 0.0 && gap < last)));
            let blow = if started && better && !settings.is_sensor() {
                blow(world, &manifold, &settings, before)
            } else {
                0.0
            };
            let speed = if started { coming } else { DVec3::ZERO };
            let Some(new) = contact(world, &manifold, bodies, blow, speed, started) else { continue };
            match earlier {
                None => {
                    seen.insert(pair, (found.len(), gap));
                    found.push(new);
                }
                // Where it first hit, but the deepest it got, so nothing within a step goes unseen.
                Some((i, _)) => {
                    let depth = found[i].depth.max(new.depth);
                    if better {
                        found[i] = new;
                        seen.insert(pair, (i, gap));
                    }
                    found[i].depth = depth;
                }
            }
        }
        for (pair, change) in changes {
            if !self.touching.contains(&pair) {
                continue;
            }
            if is_asleep(world, &pair.bodies) {
                self.sleeping.insert(pair);
                continue;
            }
            let near = world.were_bodies_in_contact(pair.bodies[0], pair.bodies[1]).unwrap_or(false);
            let before = touched_before.get(&pair) != Some(&false) || self.is_renewed(pair.bodies);
            if !near || change < 0 || (change == 0 && !before) {
                self.touching.remove(&pair);
            }
        }
        let mut look = std::mem::take(&mut self.gone);
        look.extend(world.active_body_poses().iter().map(|body| body.id));
        for pair in self.sleeping.woken(world, &look) {
            if !seen.contains_key(&pair) {
                self.touching.remove(&pair);
            }
        }
        self.renewed.woken(world, &look);
        for mut fresh in std::mem::take(&mut self.fresh) {
            fresh.ones.retain(|one| sleeps(world, one));
            fresh.others.retain(|one| sleeps(world, one));
            self.renewed.extend(fresh.pairs());
        }
        // Jolt's order depends on its own ids, which it reuses. Ours are never reused. The sort is
        // stable, so contacts of one pair keep Jolt's order, which doesn't depend on threads.
        self.list = found;
        self.list.sort_by_key(|c| (c.a, c.b));
    }

    /// Whether this is the rest of a hit from the last step: Jolt may first only slow things down until they just get
    /// there. Then the same place on one of the two is still hitting.
    fn goes_on(&self, world: &PhysicsWorld, manifold: &ContactManifold, before: &Before) -> bool {
        let point = middle(manifold);
        let bodies = [manifold.pair.body1, manifold.pair.body2];
        let mut ids = bodies.map(|id| world.body(id).map_or(0, |b| b.user_data()));
        ids.sort_unstable();
        // The list is sorted by these.
        let of = |last: &Contact| [last.a.0, last.b.0];
        let first = self.list.partition_point(|last| of(last) < ids);
        let theirs = self.list[first..].iter().take_while(|last| of(last) == ids);
        theirs.filter(|last| last.started).any(|last| {
            let near = |b: &Approach| point.distance(last.point + b.motion.at(last.point, b.center) * DT) < SAME_PLACE;
            bodies.iter().any(|id| before.get(id).is_some_and(near))
        })
    }
}

/// Whether neither of two bodies is awake. False if either is gone.
fn is_asleep(world: &PhysicsWorld, bodies: &[oxijolt::BodyId; 2]) -> bool {
    bodies.iter().all(|id| sleeps(world, id))
}

fn sleeps(world: &PhysicsWorld, body: &oxijolt::BodyId) -> bool {
    world.body(*body).is_ok_and(|body| !body.is_active())
}

fn middle(manifold: &ContactManifold) -> DVec3 {
    let sum: DVec3 = manifold.points.iter().map(|p| point_out(p.point_on1) + point_out(p.point_on2)).sum();
    sum / (2 * manifold.points.len().max(1)) as f64
}

/// Whether the step changed the speed of either body by more than gravity and what holds it up can.
fn is_pushed(world: &PhysicsWorld, manifold: &ContactManifold, before: &Before) -> bool {
    [manifold.pair.body1, manifold.pair.body2].iter().any(|id| {
        let (Some(b), Ok(body)) = (before.get(id), world.body(*id)) else { return false };
        b.swept || vec_out(body.linear_velocity()).distance(b.start) > NO_HIT
    })
}

/// How the second body came at the contact as seen from the first, how fast the two approached each other there, and how
/// much of that the step took away, m/s.
fn meeting(world: &PhysicsWorld, manifold: &ContactManifold, before: &Before) -> (DVec3, f64, f64) {
    let point = middle(manifold);
    let speeds = |id| {
        let (Some(b), Ok(body)) = (before.get(&id), world.body(id)) else { return [DVec3::ZERO; 2] };
        let after = motion(&body);
        // A swept body hits far from where it started, so only its own speed counts.
        if b.swept {
            return [b.motion.linear, after.linear];
        }
        let center = b.center_at_the_hit(&body);
        [b.motion.at(point, center), after.at(point, center)]
    };
    let (one, other) = (speeds(manifold.pair.body1), speeds(manifold.pair.body2));
    let [closing, still] = [0, 1].map(|i| (one[i] - other[i]).dot(vec_out(manifold.normal)));
    (other[0] - one[0], closing, closing - still)
}

/// The impulse of a new contact along its normal in newton-seconds, as if only these two bodies touched. Jolt
/// has an estimate too, but only in the step where bodies come near each other, which can be before they
/// touch, and it is up to 80 times too small for a cannonball.
fn blow(world: &PhysicsWorld, manifold: &ContactManifold, settings: &ContactSettings, before: &Before) -> f64 {
    let normal = vec_out(manifold.normal);
    let bodies = [(manifold.pair.body1, -1.0), (manifold.pair.body2, 1.0)];
    let point = middle(manifold);
    // The most it can have been, N s: what one of them got in the whole step.
    let (mut most, mut heaviest): (f64, f64) = (0.0, 0.0);
    // How the second body moves at the point as seen from the first, m/s.
    let mut speed = DVec3::ZERO;
    let mut movable = Vec::new();
    for (id, side) in bodies {
        let (Some(approach), Ok(body)) = (before.get(&id), world.body(id)) else { continue };
        let center = approach.center_at_the_hit(&body);
        speed += side * approach.motion.at(point, center);
        let Some(mass) = approach.mass else { continue };
        if approach.swept {
            // Its place at the moment of the hit isn't known, but its change of momentum is.
            let change = vec_out(body.linear_velocity()) - approach.motion.linear;
            return (mass * change.dot(side * normal)).max(0.0);
        }
        let change = (vec_out(body.linear_velocity()) - approach.motion.linear).dot(side * normal);
        most = most.max(mass * (change.max(0.0) + NO_HIT));
        heaviest = heaviest.max(mass);
        let lever = point - center;
        let rows = body.inverse_inertia().unwrap_or_default().map(|row| Vec3::from(row).as_dvec3() / KG_PER_UNIT);
        movable.push((mass, lever, rows));
    }
    if movable.is_empty() {
        return 0.0;
    }
    // What a push at the point changes about that speed.
    let give = |push: DVec3| {
        let one = |(mass, lever, rows): &(f64, DVec3, [DVec3; 3])| {
            let twist = lever.cross(push);
            push / *mass + DVec3::from(rows.map(|row| row.dot(twist))).cross(*lever)
        };
        movable.iter().map(one).sum::<DVec3>()
    };
    let closing = -speed.dot(normal);
    let bounce = if closing > MIN_BOUNCE_SPEED { f64::from(settings.combined_restitution()) } else { 0.0 };
    let friction = f64::from(settings.combined_friction());
    let (along, across) = normal.any_orthonormal_pair();
    // Friction and the push of the hit change each other, so they are worked out in turns, as Jolt does.
    let (mut push, mut drag) = (0.0, DVec3::ZERO);
    for _ in 0..BLOW_ROUNDS {
        for axis in [along, across] {
            let now = speed + give(normal * push + drag);
            drag -= axis * now.dot(axis) / axis.dot(give(axis));
        }
        drag = drag.clamp_length_max(friction * push);
        let now = speed + give(normal * push + drag);
        push = (push - (now.dot(normal) - bounce * closing) / normal.dot(give(normal))).max(0.0);
    }
    // Jolt may leave the rest of it for the next step: as much speed as just closes the gap in one round.
    let gap = -f64::from(manifold.penetration_depth);
    let rest = gap.max(0.0) / ROUND;
    push.min(most + heaviest * rest * (1.0 + bounce))
}

/// How deep they are in each other, metres. Of boxes that just touch, Jolt at times says how far they reach sideways, but
/// its points are right.
fn depth(manifold: &ContactManifold) -> f64 {
    let normal = vec_out(manifold.normal);
    let between = |p: &ContactPoint| (point_out(p.point_on1) - point_out(p.point_on2)).dot(normal);
    let (said, seen) =
        (manifold.penetration_depth.into(), manifold.points.iter().map(between).fold(f64::MIN, f64::max));
    if said > seen + SURE && !manifold.points.is_empty() { seen } else { said }
}

/// `speed` is that of the second body as seen from the first.
fn contact(
    world: &PhysicsWorld,
    manifold: &ContactManifold,
    bodies: &BTreeMap<BodyId, Body>,
    impulse: f64,
    speed: DVec3,
    started: bool,
) -> Option<Contact> {
    let id = |body| world.body(body).ok().map(|b| BodyId(b.user_data())).filter(|id| id.0 != 0);
    let (a, b) = (id(manifold.pair.body1)?, id(manifold.pair.body2)?);
    let normal = vec_out(manifold.normal);
    let part = |id, raw: oxijolt::SubShapeId| bodies.get(&id).map_or(0, |body: &Body| body.part(raw.to_raw()));
    let parts = [part(a, manifold.pair.sub_shape1), part(b, manifold.pair.sub_shape2)];
    let (point, depth) = (middle(manifold), depth(manifold));
    let patch = if started { patch(manifold, point, normal) } else { Default::default() };
    Some(if a < b {
        Contact { a, b, point, normal, depth, impulse, started, parts, speed, patch }
    } else {
        let parts = [parts[1], parts[0]];
        Contact { a: b, b: a, point, normal: -normal, depth, impulse, started, parts, speed: -speed, patch }
    })
}

/// How far the points of a contact reach around its middle, along their longest side and across.
fn patch(manifold: &ContactManifold, middle: DVec3, normal: DVec3) -> [DVec3; 2] {
    let points: Vec<DVec3> =
        manifold.points.iter().map(|p| (point_out(p.point_on1) + point_out(p.point_on2)) / 2.0).collect();
    let sides = (0..points.len()).map(|i| (points[(i + 1) % points.len()] - points[i]).reject_from_normalized(normal));
    let longest = sides.reduce(|a, b| if b.length() > a.length() * (1.0 + 1e-6) { b } else { a });
    let Some(along) = longest.and_then(DVec3::try_normalize) else { return Default::default() };
    [along, normal.cross(along)]
        .map(|way| way * points.iter().map(|point| (*point - middle).dot(way).abs()).fold(0.0, f64::max))
}

#[cfg(test)]
mod tests {
    use crate::*;

    /// Nothing else would tell: what is left behind only piles up.
    #[test]
    fn who_goes_or_wakes_is_no_longer_among_the_sleepers() {
        let mut world = World::new();
        let mut thing = |kind, layer, x, y, half: f32| {
            let desc = BodyDesc {
                kind,
                layer,
                shape: Shape::Box { half: Vec3::splat(half) },
                pose: Pose { position: DVec3::new(x, y, 0.0), rotation: DQuat::IDENTITY },
                motion: Motion::default(),
                mass: 10.0,
                center_of_mass: None,
                friction: 0.5,
                restitution: 0.0,
                continuous: false,
            };
            world.add_body(&desc).unwrap()
        };
        thing(BodyKind::Static, Layer::World, 0.0, -20.0, 20.0);
        let [goes, wakes] = [-2.0, 2.0].map(|x| thing(BodyKind::Dynamic, Layer::Prop, x, 0.3, 0.3));
        for _ in 0..200 {
            world.step().unwrap();
        }
        assert_eq!(world.contacts.sleeping.iter().count(), 2);
        world.remove_body(goes).unwrap();
        world.step().unwrap();
        assert_eq!(world.contacts.sleeping.iter().count(), 1);
        world.set_motion(wakes, Motion { linear: DVec3::X, ..Default::default() }).unwrap();
        world.step().unwrap();
        assert_eq!(world.contacts.sleeping.iter().count(), 0);
    }
}
