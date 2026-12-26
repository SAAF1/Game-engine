//! Turns Jolt's contact events into our list.

use crate::units::*;
use crate::*;
use oxijolt::{ContactEvent, ContactManifold, ContactSettings, PhysicsWorld, SubShapeIdPair};
use std::collections::HashSet;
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
/// The same for blows that go on through a row or a pile. A row of ten needs about this many.
const ROW_ROUNDS: u32 = 100;

/// How the bodies that can move were about to move before the step. Kept from step to step: the list is as long as the
/// highest place in use, and a coast can have thousands of rocks.
#[derive(Default)]
pub struct Before {
    moving: Vec<(oxijolt::BodyId, Approach)>,
    /// By the number of a body's place in Jolt: where it is in `moving`, plus one.
    places: Vec<u32>,
}

impl Before {
    pub fn insert(&mut self, id: oxijolt::BodyId, approach: Approach) {
        let place = id.index() as usize;
        if self.places.len() <= place {
            self.places.resize(place + 1, 0);
        }
        self.moving.push((id, approach));
        self.places[place] = self.moving.len() as u32;
    }

    /// Where a body that collisions can move is in `moving`.
    fn slot(&self, id: oxijolt::BodyId) -> Option<usize> {
        self.get(id)?.mass?;
        Some(self.places[id.index() as usize] as usize - 1)
    }

    pub fn clear(&mut self) {
        for (id, _) in self.moving.drain(..) {
            self.places[id.index() as usize] = 0;
        }
    }

    fn get(&self, id: oxijolt::BodyId) -> Option<&Approach> {
        let at = self.places.get(id.index() as usize)?.checked_sub(1)?;
        let (found, approach) = &self.moving[at as usize];
        (*found == id).then_some(approach)
    }

    /// Call after the step, once for all contacts: there can be four rounds with ten contacts of each body.
    pub fn look_after(&mut self, world: &PhysicsWorld) {
        for (id, approach) in &mut self.moving {
            let Ok(body) = world.body(*id) else { continue };
            approach.after = motion(&body);
            approach.hit_center = approach.center_at_the_hit(&body);
        }
    }
}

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
    /// How it moves after the step.
    pub after: Motion,
    /// Where its centre was when something hit it.
    pub hit_center: DVec3,
}

/// Quick, and the same in every run. The one of the standard library guards against people who choose the keys, and
/// takes a tenth of a step with 100 crates.
#[derive(Default)]
pub struct Mixer(u64);

impl Hasher for Mixer {
    fn write(&mut self, bytes: &[u8]) {
        bytes.iter().for_each(|byte| self.write_u64((*byte).into()));
    }

    fn write_u32(&mut self, word: u32) {
        self.write_u64(word.into());
    }

    fn write_u64(&mut self, word: u64) {
        self.0 = (self.0.rotate_left(5) ^ word).wrapping_mul(0x517c_c1b7_2722_0a95);
    }

    fn finish(&self) -> u64 {
        // The table looks at the highest and the lowest bits, and the lowest are hardly mixed.
        self.0 ^ (self.0 >> 32)
    }
}

/// Only looked up, never walked in an order that matters.
pub type Pairs = HashSet<Pair, BuildHasherDefault<Mixer>>;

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
    /// The speed it got in the step, apart from gravity.
    fn gain(&self) -> DVec3 {
        self.after.linear - self.motion.linear
    }

    fn is_kicked(&self) -> bool {
        self.gain().length() > HIT
    }

    /// A hit comes at any moment of the step, and until then the body went on as it was. Afterwards it moved
    /// as it does now, so the place where it ended up tells when that was.
    fn center_at_the_hit(&self, body: &oxijolt::BodyRef<'_>) -> DVec3 {
        let after = self.after.linear;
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

#[derive(Default)]
pub struct Contacts {
    pub list: Vec<Contact>,
    /// Pairs that touch, so a contact that starts again after a sleep isn't reported as new.
    pub touching: Pairs,
    /// The part of `touching` that Jolt stopped reporting because a body fell asleep.
    pub sleeping: Pairs,
}

impl Contacts {
    pub fn update(&mut self, world: &mut PhysicsWorld, before: &Before) {
        let mut found: Vec<Contact> = Vec::new();
        let mut seen: Vec<Pair> = Vec::new();
        let mut passing: Vec<(Pair, Contact)> = Vec::new();
        // Sorted by pair, so all of one pair come together: first what was added, then what went on, then what ended.
        let events = world.take_events().contacts;
        for events in events.chunk_by(|a, b| a.pair() == b.pair()) {
            let pair = Pair::from(events[0].pair());
            let touched_before = self.touching.contains(&pair);
            let mut touches = touched_before;
            // Where it is in `found`, and its gap there. A pair comes up once for every collision step.
            let mut place: Option<(usize, f64)> = None;
            // How often they came together, less how often they parted. Something quick can do both within a step, and
            // Jolt doesn't say in which order.
            let mut change = None;
            for event in events {
                let (manifold, settings) = match event {
                    ContactEvent::Added { manifold, settings, .. } => {
                        *change.get_or_insert(0) += 1;
                        (manifold, settings)
                    }
                    ContactEvent::Persisted { manifold, settings } => (manifold, settings),
                    ContactEvent::Removed(_) => {
                        *change.get_or_insert(0) -= 1;
                        continue;
                    }
                };
                // Jolt also reports bodies that are only near each other, up to 20 mm apart.
                let deep = depth(manifold);
                let gap = -deep;
                let point = middle(manifold);
                let (closing, stopped) = meeting(manifold, point, before);
                // How fast they came together is only known for the start of the step. If another corner hit first, this
                // one may have come faster, but then the step stopped it.
                let hit = stopped > HIT;
                let reaches =
                    gap <= 0.0 || (closing * ROUND >= gap && (gap < TOUCH_GAP || is_pushed(manifold, before)));
                if !reaches && !hit && !(touches && gap < TOUCH_GAP) {
                    touches &= place.is_some();
                    // A blow may have gone through here all the same: between two that got faster together, or where the
                    // hit was over before the end of the step. It counts if nothing else explains what they got.
                    let maybe = place.is_none()
                        && pair.bodies.iter().any(|id| before.get(*id).is_some_and(Approach::is_kicked));
                    if maybe && passing.last().is_none_or(|(last, _): &(Pair, Contact)| *last != pair) {
                        passing.extend(contact(world, manifold, 0.0, false).map(|contact| (pair, contact)));
                    }
                    continue;
                }
                // Something that rests on one corner may come down hard on another.
                let started = (!touches || (hit && closing > HIT)) && !self.goes_on(world, manifold, point, before);
                touches = true;
                // It hit when it was nearest. What is swept can be anywhere by then, so its first contact counts.
                let swept = pair.bodies.iter().any(|id| before.get(*id).is_some_and(|b| b.swept));
                let better = place
                    .is_none_or(|(i, last)| started && (!found[i].started || (!swept && last > 0.0 && gap < last)));
                if let Some((i, _)) = place {
                    // Where it first hit, but the deepest it got, so nothing within a step goes unseen.
                    found[i].depth = found[i].depth.max(deep);
                    if !better {
                        continue;
                    }
                }
                let blow = if started && !settings.is_sensor() { blow(world, manifold, settings, before) } else { 0.0 };
                let Some(new) = contact(world, manifold, blow, started) else { continue };
                match place {
                    None => {
                        place = Some((found.len(), gap));
                        found.push(new);
                    }
                    Some((i, _)) => {
                        place = Some((i, gap));
                        found[i] = Contact { depth: found[i].depth, ..new };
                    }
                }
            }
            if place.is_some() {
                seen.push(pair);
            }
            if let Some(change) = change.filter(|_| touches) {
                if is_asleep(world, &pair) {
                    self.sleeping.insert(pair);
                } else {
                    let near = world.were_bodies_in_contact(pair.bodies[0], pair.bodies[1]).unwrap_or(false);
                    touches = near && change >= 0 && (change != 0 || touched_before);
                }
            }
            if touches && !touched_before {
                self.touching.insert(pair);
            } else if touched_before && !touches {
                self.touching.remove(&pair);
            }
        }
        let sure = found.len();
        passing.retain(|(pair, _)| seen.binary_search_by_key(&order(pair), order).is_err());
        for (pair, contact) in passing {
            seen.push(pair);
            found.push(contact);
        }
        self.pass_on(world, &seen, &mut found, sure, before);
        for i in (sure..found.len()).rev() {
            if found[i].started {
                self.touching.insert(seen[i]);
            } else {
                found.remove(i);
            }
        }
        seen.truncate(sure);
        let seen = |pair: &Pair| seen.binary_search_by_key(&order(pair), order).is_ok();
        let touching = &mut self.touching;
        self.sleeping.retain(|pair| {
            let asleep = is_asleep(world, pair);
            if !asleep && !seen(pair) {
                touching.remove(pair);
            }
            asleep
        });
        // Jolt's order depends on its own ids, which it reuses. Ours are never reused. The sort is
        // stable, so contacts of one pair keep Jolt's order, which doesn't depend on threads.
        self.list = found;
        self.list.sort_by_key(|c| (c.a, c.b));
    }

    /// A blow goes on through things that touch, all in one step: the second crate of a row hits the third without ever
    /// moving towards it. `blow` is right for two bodies alone. Where a third is involved, the blows are shared out so
    /// that together they give each body the speed it got.
    ///
    /// `found[i]` is the contact of `pairs[i]`. Only the first `sure` of them are known to touch.
    fn pass_on(&self, world: &PhysicsWorld, pairs: &[Pair], found: &mut [Contact], sure: usize, before: &Before) {
        let kicked: Vec<bool> = before.moving.iter().map(|(_, one)| one.is_kicked()).collect();
        if !kicked.contains(&true) {
            return;
        }
        // Which movable bodies each contact is between.
        let sides: Vec<[Option<usize>; 2]> = pairs.iter().map(|pair| pair.bodies.map(|id| before.slot(id))).collect();
        let (mut partner, mut crowded) = (vec![None; kicked.len()], vec![false; kicked.len()]);
        for side in &sides {
            let &[Some(a), Some(b)] = side else { continue };
            for (one, other) in [(a, b), (b, a)] {
                let first = *partner[one].get_or_insert(other);
                crowded[one] |= first != other;
            }
        }
        // Something light in the middle passes a blow on without getting faster itself.
        let mut chain: Vec<bool> = crowded.iter().zip(&kicked).map(|(crowded, kicked)| *crowded && *kicked).collect();
        for side in &sides {
            let &[Some(a), Some(b)] = side else { continue };
            chain[a] |= crowded[a] && kicked[b];
            chain[b] |= crowded[b] && kicked[a];
        }
        // And someone hit by nothing that is known.
        let mut alone = kicked.clone();
        for (side, contact) in sides.iter().zip(found.iter()).take(sure) {
            side.iter().flatten().filter(|_| contact.started).for_each(|one| alone[*one] = false);
        }
        chain.iter_mut().zip(alone).for_each(|(chain, alone)| *chain |= alone);
        if !chain.contains(&true) {
            return;
        }
        // All that were kicked and hang together with one in the middle.
        loop {
            let mut more = false;
            for side in &sides {
                let &[Some(a), Some(b)] = side else { continue };
                for (one, other) in [(a, b), (b, a)] {
                    if chain[one] && kicked[other] && !chain[other] {
                        chain[other] = true;
                        more = true;
                    }
                }
            }
            if !more {
                break;
            }
        }
        struct Link {
            contact: usize,
            sides: [Option<usize>; 2],
            /// From the first to the second.
            normal: DVec3,
            blow: f64,
        }
        let mut links = Vec::new();
        for (i, side) in sides.into_iter().enumerate().filter(|(_, s)| s.iter().flatten().any(|one| chain[*one])) {
            let [Ok(first), Ok(second)] = pairs[i].bodies.map(|id| world.body(id)) else { continue };
            if first.is_sensor() || second.is_sensor() {
                continue;
            }
            let normal = if first.user_data() == found[i].a.0 { found[i].normal } else { -found[i].normal };
            links.push(Link { contact: i, sides: side, normal, blow: found[i].impulse });
        }
        let mass = |one: usize| before.moving[one].1.mass.unwrap_or(f64::INFINITY);
        // What each got that no blow explains yet, m/s.
        let mut rest: Vec<DVec3> = before.moving.iter().map(|(_, one)| one.gain()).collect();
        let give = |rest: &mut Vec<DVec3>, link: &Link, blow: f64| {
            for (one, way) in link.sides.iter().zip([1.0, -1.0]) {
                if let Some(one) = *one {
                    rest[one] += link.normal * (way * blow / mass(one));
                }
            }
        };
        for link in &links {
            give(&mut rest, link, link.blow);
        }
        for _ in 0..ROW_ROUNDS {
            let mut most = 0.0f64;
            for link in &mut links {
                let [first, second] = link.sides;
                let missing = second.map_or(DVec3::ZERO, |one| rest[one]) - first.map_or(DVec3::ZERO, |one| rest[one]);
                let ease: f64 = link.sides.iter().flatten().map(|one| 1.0 / mass(*one)).sum();
                let blow = (link.blow + missing.dot(link.normal) / ease).max(0.0);
                let change = blow - link.blow;
                give(&mut rest, link, change);
                link.blow = blow;
                most = most.max(change.abs() * ease);
            }
            if most < 1e-3 {
                break;
            }
        }
        for link in links {
            let hard = link.sides.iter().flatten().any(|one| chain[*one] && link.blow / mass(*one) > HIT);
            let contact = &mut found[link.contact];
            let first = self.list.partition_point(|last| (last.a, last.b) < (contact.a, contact.b));
            let mut last = self.list[first..].iter().take_while(|last| (last.a, last.b) == (contact.a, contact.b));
            // Hit through something it touches already, unless that is the rest of the last step's blow.
            contact.started |= hard && !last.any(|last| last.started);
            if contact.started {
                contact.impulse = link.blow;
            }
        }
    }

    /// Whether this is the rest of a hit from the last step: Jolt may first only slow things down until they just get
    /// there. Then the same place on one of the two is still hitting.
    fn goes_on(&self, world: &PhysicsWorld, manifold: &ContactManifold, point: DVec3, before: &Before) -> bool {
        let bodies = [manifold.pair.body1, manifold.pair.body2];
        let mut ids = bodies.map(|id| world.body(id).map_or(0, |b| b.user_data()));
        ids.sort_unstable();
        // The list is sorted by these.
        let of = |last: &Contact| [last.a.0, last.b.0];
        let first = self.list.partition_point(|last| of(last) < ids);
        let theirs = self.list[first..].iter().take_while(|last| of(last) == ids);
        theirs.filter(|last| last.started).any(|last| {
            let near = |b: &Approach| point.distance(last.point + b.motion.at(last.point, b.center) * DT) < SAME_PLACE;
            bodies.iter().any(|id| before.get(*id).is_some_and(near))
        })
    }
}

/// How Jolt's events are sorted.
fn order(Pair { bodies, parts }: &Pair) -> [u32; 4] {
    [bodies[0].to_raw(), parts[0], bodies[1].to_raw(), parts[1]]
}

/// Whether nothing in the pair is awake. False if either body is gone.
fn is_asleep(world: &PhysicsWorld, pair: &Pair) -> bool {
    pair.bodies.iter().all(|id| world.body(*id).is_ok_and(|b| !b.is_active()))
}

/// How deep the two are in each other, metres. Negative if there is still a gap.
///
/// Jolt's number is now and then far too large, up to a whole metre for a crate that lies flat on the floor. Then the
/// points where it pushes are right, so they count if Jolt claims over three times as much. Only where there are at
/// least three, as things lie flat then: of a round thing with 16 corners or more, Jolt leaves out every second one, and
/// what sinks in between two of them shows one or two points that hardly touch.
fn depth(manifold: &ContactManifold) -> f64 {
    let normal = vec_out(manifold.normal);
    let points = manifold.points.iter().map(|p| (point_out(p.point_on1) - point_out(p.point_on2)).dot(normal));
    let (deepest, claimed) = (points.fold(f64::MIN, f64::max), f64::from(manifold.penetration_depth));
    if claimed > 3.0 * deepest.max(TOUCH_GAP) && manifold.points.len() > 2 { deepest } else { claimed }
}

fn middle(manifold: &ContactManifold) -> DVec3 {
    let sum: DVec3 = manifold.points.iter().map(|p| point_out(p.point_on1) + point_out(p.point_on2)).sum();
    sum / (2 * manifold.points.len().max(1)) as f64
}

/// Whether the step changed the speed of either body by more than gravity and what holds it up can.
fn is_pushed(manifold: &ContactManifold, before: &Before) -> bool {
    [manifold.pair.body1, manifold.pair.body2]
        .iter()
        .any(|id| before.get(*id).is_some_and(|b| b.swept || b.after.linear.distance(b.start) > NO_HIT))
}

/// How fast the two bodies approached each other at the contact, and how much of that the step took away, m/s.
fn meeting(manifold: &ContactManifold, point: DVec3, before: &Before) -> (f64, f64) {
    let speeds = |id| {
        let Some(b) = before.get(id) else { return [DVec3::ZERO; 2] };
        // A swept body hits far from where it started, so only its own speed counts.
        if b.swept {
            return [b.motion.linear, b.after.linear];
        }
        [b.motion.at(point, b.hit_center), b.after.at(point, b.hit_center)]
    };
    let (one, other) = (speeds(manifold.pair.body1), speeds(manifold.pair.body2));
    let [closing, still] = [0, 1].map(|i| (one[i] - other[i]).dot(vec_out(manifold.normal)));
    (closing, closing - still)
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
        let (Some(approach), Ok(body)) = (before.get(id), world.body(id)) else { continue };
        let center = approach.hit_center;
        speed += side * approach.motion.at(point, center);
        let Some(mass) = approach.mass else { continue };
        if approach.swept {
            // Its place at the moment of the hit isn't known, but its change of momentum is.
            let change = approach.after.linear - approach.motion.linear;
            return (mass * change.dot(side * normal)).max(0.0);
        }
        let change = (approach.after.linear - approach.motion.linear).dot(side * normal);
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
    let gap = -depth(manifold);
    let rest = gap.max(0.0) / ROUND;
    push.min(most + heaviest * rest * (1.0 + bounce))
}

fn contact(world: &PhysicsWorld, manifold: &ContactManifold, impulse: f64, started: bool) -> Option<Contact> {
    let id = |body| world.body(body).ok().map(|b| BodyId(b.user_data())).filter(|id| id.0 != 0);
    let (a, b) = (id(manifold.pair.body1)?, id(manifold.pair.body2)?);
    let normal = vec_out(manifold.normal);
    let (a, b, normal) = if a < b { (a, b, normal) } else { (b, a, -normal) };
    Some(Contact { a, b, point: middle(manifold), normal, depth: depth(manifold), impulse, started })
}
