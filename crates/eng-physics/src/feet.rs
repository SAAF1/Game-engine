//! Where feet come down, stand and lift. Pictures work out legs from this, and a footfall is counted when a foot lands.

use crate::*;
use eng_core::{DMat3, DQuat};
use std::ops::{Deref, DerefMut};
use std::sync::Arc;

/// A foot stands for this many steps of two: from heel touch to toe lift.
const STANDS: f64 = 1.24;
/// And is in the air for the rest.
const SWINGS: f64 = 2.0 - STANDS;
/// Someone who gets along faster than this over the ground walks, whether they want to or are pushed, m/s.
const PUSHED: f64 = 0.3;
/// Within about this time, in seconds, steps follow a new speed.
const FOLLOWS: f64 = 0.1;
/// How long a foot takes to step beside someone who stands, seconds.
const CLOSES: f64 = 0.35;
/// Someone who stands moves a foot once they are this far from where they put it, metres.
const SHIFTS: f64 = 0.05;
/// A foot in the air doesn't change its aim after this part of its way.
const AIMED: f64 = 0.7;
/// It aims afresh when it would miss by this much, metres.
const MISSES: f64 = 0.02;
/// Parts of someone's height: a foot that is this far from under them lifts early, a step is over before the other foot
/// is the second of these away, and no foot stays further away than the third.
const REACH: [f64; 3] = [0.5, 0.55, 0.6];
/// The size of the man that the next two are for, metres.
const USUAL: f64 = 1.75;
/// From the middle of a sole to its heel or toe, and from the middle of someone to a foot beside them, metres.
const SOLE: f64 = 0.13;
const BESIDE: f64 = 0.09;
/// Heel and toe may be this far off the ground, and this much of them may hang over an edge, metres.
const UNEVEN: f64 = 0.008;
/// Where the ground is uneven, places this far apart along the foot are tried, metres, and this many each way.
const APART: f64 = 0.015;
const TRIES: i32 = 10;
/// What rises more for each metre is too steep to walk on.
const STEEPEST: f64 = 1.2;
/// Everybody here has a left foot and a right one.
const SIDES: [f64; 2] = [-1.0, 1.0];

/// Metres from one footfall to the next on a steady walk.
pub fn step_length(speed: f64, height: f64) -> f64 {
    let size = height / USUAL;
    // To the power 0.75, without the system's own function, which gives other bits on another processor.
    0.68 * (speed / 1.2).sqrt() * (size.sqrt() * size.sqrt().sqrt())
}

/// Where a foot stands, or will.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Footprint {
    /// What it stands on. `place` and `turn` are in that body's own space, so the print goes along with it.
    pub on: BodyId,
    /// The middle of the sole, on the ground.
    pub place: DVec3,
    /// -Z is where the toes point, +Y up out of the ground there.
    pub turn: DQuat,
}

/// A foot that will come down.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Coming {
    pub print: Footprint,
    /// How far on its way: 0 when it lifts, 1 when it comes down.
    pub done: f64,
}

/// One foot.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Foot {
    /// Where it stands, or stood last. What a foot in the air stood on may be gone by now.
    pub print: Footprint,
    /// `None` while it stands. Where it will come down, while it is in the air. That may still change, but not in the
    /// last 30 % of the way.
    pub next: Option<Coming>,
}

/// The left foot, then the right one, or nothing for someone who has no ground below them. Read it like a list. Copies
/// share one place in memory until a foot changes, as most people stand still and every frame has a copy.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "Vec<Foot>", into = "Vec<Foot>")]
pub struct Feet(Option<Arc<[Foot; 2]>>);

impl Deref for Feet {
    type Target = [Foot];

    fn deref(&self) -> &[Foot] {
        self.0.as_ref().map_or(&[], |feet| feet.as_slice())
    }
}

impl DerefMut for Feet {
    fn deref_mut(&mut self) -> &mut [Foot] {
        self.0.as_mut().map_or(&mut [], |feet| Arc::make_mut(feet).as_mut_slice())
    }
}

impl<'a> IntoIterator for &'a Feet {
    type Item = &'a Foot;
    type IntoIter = std::slice::Iter<'a, Foot>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl From<Feet> for Vec<Foot> {
    fn from(feet: Feet) -> Self {
        feet.to_vec()
    }
}

impl TryFrom<Vec<Foot>> for Feet {
    type Error = String;

    fn try_from(feet: Vec<Foot>) -> Result<Self, String> {
        match feet.as_slice() {
            [] => Ok(Self::default()),
            [left, right] => Ok(Self(Some(Arc::new([*left, *right])))),
            _ => Err(format!("someone has two feet or none, not {}", feet.len())),
        }
    }
}

/// What someone's feet have to know of them in a step. All of it is in the world.
pub struct Body {
    /// The point on the ground below them.
    pub place: DVec3,
    /// What they stand on.
    pub ground: BodyId,
    /// How fast they get along over that, and how fast they were told to, m/s.
    pub gets: DVec3,
    pub told: DVec3,
    pub walking: bool,
    /// Standing up straight, metres.
    pub height: f64,
}

/// What a ray finds: the body, the point and which way the ground faces there.
pub type Found = (BodyId, DVec3, DVec3);

/// What feet remember besides where they are.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Gait {
    /// They take steps one after another, and don't just stand.
    going: bool,
    /// Both feet stand where they can stay.
    done: bool,
    /// Their usual speed just now, and where they face. Both are level, as seen from this body.
    seen_from: Option<BodyId>,
    speed: DVec3,
    faces: DVec3,
    /// For each foot, where its owner was to be when it came down, in the space of what it stands on or will.
    aims: Vec<DVec3>,
}

fn level(v: DVec3) -> DVec3 {
    v.with_y(0.0)
}

/// Takes places and rays from the world.
struct Ground<'a, P, R> {
    pose: &'a P,
    ray: &'a R,
}

impl<P: Fn(BodyId) -> Option<Pose>, R: Fn(DVec3, DVec3) -> Option<Found>> Ground<'_, P, R> {
    /// The ground at a level place, no further up or down than someone gets on the way there from `from`.
    fn below(&self, from: DVec3, to: DVec3) -> Option<Found> {
        let reach = DVec3::Y * (character::STEP + 0.1 + STEEPEST * level(to - from).length());
        let to = to.with_y(from.y);
        // What begins above the top of the ray is a wall, not ground.
        (self.ray)(to + reach, to - reach).filter(|found| found.1.y < to.y + reach.y - 1e-3)
    }

    /// Whether the ground gets from one place to another without a step that nobody can take.
    fn leads(&self, from: DVec3, to: DVec3) -> bool {
        let most = character::STEP + 0.1;
        let rise = |a: DVec3, b: DVec3| (b.y - a.y).abs();
        if rise(from, to) <= most {
            return true;
        }
        self.below(from, (from + to) / 2.0)
            .is_some_and(|(_, middle, _)| rise(from, middle) <= most && rise(middle, to) <= most)
    }

    /// A sole at a place, and how far its heel or toe is off the ground.
    fn sole(&self, from: DVec3, at: DVec3, faces: DVec3, half: f64) -> Option<(Found, f64)> {
        let found = self.below(from, at)?;
        let (_, place, up) = found;
        let gap = |end: DVec3| self.below(from, place + end).map(|(_, p, _)| (p - place).dot(up).abs());
        let along = (faces - up * faces.dot(up)).normalize_or(faces) * half;
        Some((found, gap(along)?.max(gap(-along)?)))
    }

    /// Where a foot fits that should come down at `center` and `aside` of that.
    fn print(&self, man: &Body, center: DVec3, aside: DVec3, faces: DVec3) -> Footprint {
        let size = man.height / USUAL;
        for (on_the_way, beside) in [(1.0, 1.0), (1.0, 0.4), (0.7, 1.0), (0.4, 1.0), (0.0, 1.0), (0.0, 0.4), (0.0, 0.0)]
        {
            let at = man.place + level(center - man.place) * on_the_way + aside * beside;
            let mut best: Option<(Found, f64)> = None;
            // The place itself, then in turn a little further and a little less far.
            for i in (0..=TRIES).flat_map(|i| [i, -i]).skip(1) {
                let shifted = at + faces * (f64::from(i) * APART);
                let Some(sole) = self.sole(man.place, shifted, faces, SOLE * size - UNEVEN) else { continue };
                if best.is_none_or(|(_, gap)| sole.1 < gap - 1e-6) {
                    best = Some(sole);
                }
                if sole.1 <= UNEVEN {
                    break;
                }
            }
            let fits = best.filter(|(found, _)| self.leads(man.place, found.1));
            if let Some(print) = fits.and_then(|((on, place, up), _)| self.turned(on, place, up, faces)) {
                return print;
            }
        }
        // Nothing to put a foot on, such as on the top of a pole. They stand there all the same.
        let middle = self.turned(man.ground, man.place, DVec3::Y, faces);
        middle.unwrap_or(Footprint { on: man.ground, place: man.place, turn: DQuat::IDENTITY })
    }

    fn turned(&self, on: BodyId, place: DVec3, up: DVec3, faces: DVec3) -> Option<Footprint> {
        let pose = (self.pose)(on)?;
        let ahead = (faces - up * faces.dot(up)).try_normalize()?;
        let turn = DQuat::from_mat3(&DMat3::from_cols(ahead.cross(up), up, -ahead));
        Some(Footprint { on, place: pose.point_to_local(place), turn: (pose.rotation.inverse() * turn).normalize() })
    }

    fn place(&self, print: &Footprint) -> Option<DVec3> {
        Some((self.pose)(print.on)?.point_to_world(print.place))
    }
}

impl Gait {
    /// False for numbers that no walk leads to, such as in a damaged file.
    pub fn is_sound(&self, steps: f64, feet: &[Foot]) -> bool {
        let print = |p: &Footprint| p.place.is_finite() && p.turn.is_finite() && p.turn.is_normalized();
        let coming = |c: &Coming| print(&c.print) && (0.0..=1.0).contains(&c.done);
        let sound = |foot: &Foot| print(&foot.print) && foot.next.as_ref().is_none_or(coming);
        self.aims.len() == feet.len()
            && feet.iter().all(sound)
            && feet.iter().filter(|foot| foot.next.is_some()).count() < SIDES.len()
            && self.aims.iter().chain([&self.speed, &self.faces]).all(|v| v.is_finite())
            && (0.0..1e12).contains(&steps)
    }

    /// Someone is in the air or climbs.
    pub fn lift(&mut self, feet: &mut Feet) {
        *feet = Feet::default();
        self.aims.clear();
        (self.going, self.done) = (false, false);
    }

    /// Whether the feet have nothing left to do for someone who stands.
    pub fn is_done(&self) -> bool {
        self.done
    }

    /// What a foot stands on goes.
    pub fn look_again(&mut self) {
        self.done = false;
    }

    /// Call once for each step that someone stands or walks. `steps` counts the times a foot came down.
    pub fn step(
        &mut self,
        man: &Body,
        steps: &mut f64,
        feet: &mut Feet,
        pose: &impl Fn(BodyId) -> Option<Pose>,
        ray: &impl Fn(DVec3, DVec3) -> Option<Found>,
    ) {
        let ground = Ground { pose, ray };
        let Some(own) = pose(man.ground) else { return self.lift(feet) };
        self.look(man, own, pose);
        let faces = level(own.rotation * self.faces).normalize_or(DVec3::NEG_Z);
        let right = faces.cross(DVec3::Y) * (BESIDE * man.height / USUAL);
        let far = |place: Option<DVec3>| place.map_or(f64::INFINITY, |p| level(p - man.place).length() / man.height);
        // At first, and when what they stood on is gone or went off without them.
        if feet.len() != SIDES.len() || feet.iter().any(|f| f.next.is_none() && far(ground.place(&f.print)) > REACH[2])
        {
            self.stand(man, &ground, feet, faces, right);
        }
        let speed = level(own.rotation * self.speed);
        let pace = speed.length();
        let going = man.walking || pace > PUSHED;
        // Which foot comes down next, and when.
        let lands = steps.floor() + 1.0;
        let next = (lands as u64 % SIDES.len() as u64) as usize;
        let length = step_length(pace, man.height).min(REACH[0] * man.height / STANDS * 2.0).max(1e-3);
        if going && !self.going && feet[next].next.is_none() {
            // The first step is half of one. Not for everybody the same half, or they would march.
            let share = (*steps + man.place.x + man.place.z).abs().fract();
            *steps = steps.max(lands - 0.3 - 0.16 * share);
        }
        (self.going, self.done) = (going, false);

        let left = lands - *steps;
        // How much of a step they get along now, and how much of its rest has to be over.
        let goes = pace * DT / length;
        let other = feet.iter().enumerate().filter(|(i, _)| *i != next).find_map(|(_, f)| ground.place(&f.print));
        let least = other.map_or(1.0, |other| {
            let from = level(man.place - other);
            let leaves = level(man.gets).dot(from.normalize_or_zero()) * DT;
            (leaves / (REACH[1] * man.height - from.length()).max(1e-9)).max(0.0)
        });
        let Some(coming) = feet[next].next else {
            let own = ground.place(&feet[next].print);
            let lifts = if going {
                left <= SWINGS || far(own) > REACH[0] || least > goes / left
            } else {
                // Where they were to be when they put it there. Someone who stands firmly is still there.
                (0..SIDES.len()).any(|i| {
                    let aim = pose(feet[i].print.on).map(|on| on.point_to_world(self.aims[i]));
                    aim.is_none_or(|aim| level(aim - man.place).length() > SHIFTS)
                })
            };
            if lifts {
                let center = self.center(man, going, speed, length, left);
                let print = ground.print(man, center, right * SIDES[next], faces);
                self.aims[next] = pose(print.on).map_or(DVec3::ZERO, |on| on.point_to_local(center));
                feet[next].next = Some(Coming { print, done: 0.0 });
            }
            if going {
                *steps = (*steps + goes).min(lands - SWINGS / 2.0);
            }
            self.done = !going && !lifts;
            return;
        };

        // On its way. What is left of the step and of the way come to an end together.
        let part = if going { goes / left } else { DT / CLOSES / (1.0 - coming.done).max(1e-9) };
        let part = part.max(least).max(DT / CLOSES / 4.0);
        let done = coming.done + part * (1.0 - coming.done);
        if part >= 1.0 - 1e-9 || done >= 1.0 - 1e-6 {
            // What is over belongs to the next step.
            *steps = if going { lands + (goes - left).clamp(0.0, 0.2) } else { lands };
            feet[next] = Foot { print: coming.print, next: None };
            return;
        }
        *steps = (*steps + part * left).min(lands - 1e-9);
        let mut print = coming.print;
        if done < AIMED || pose(print.on).is_none() {
            let center = self.center(man, going, speed, length, lands - *steps);
            let aim = pose(print.on).map(|on| on.point_to_world(self.aims[next]));
            if aim.is_none_or(|aim| level(aim - center).length() > MISSES) {
                print = ground.print(man, center, right * SIDES[next], faces);
                self.aims[next] = pose(print.on).map_or(DVec3::ZERO, |on| on.point_to_local(center));
            }
        }
        feet[next].next = Some(Coming { print, done });
    }

    /// Gets used to the speed and way of this step.
    fn look(&mut self, man: &Body, own: Pose, pose: &impl Fn(BodyId) -> Option<Pose>) {
        if self.seen_from != Some(man.ground) {
            let before = self.seen_from.and_then(pose).map_or(DQuat::IDENTITY, |pose| pose.rotation);
            let over = own.rotation.inverse() * before;
            (self.speed, self.faces) = (over * self.speed, over * self.faces);
            self.seen_from = Some(man.ground);
        }
        let back = own.rotation.inverse();
        let gets = back * level(man.gets);
        self.speed = if self.going { self.speed + (gets - self.speed) * (DT / FOLLOWS) } else { gets };
        if let Some(way) = level(man.told).try_normalize().filter(|_| man.walking) {
            self.faces = back * way;
        }
    }

    /// Where someone will be in the middle of the time that a foot stands which comes down in `left` steps.
    fn center(&self, man: &Body, going: bool, speed: DVec3, length: f64, left: f64) -> DVec3 {
        let ahead = if going {
            speed.normalize_or_zero() * (length * (left + STANDS / 2.0))
        } else {
            speed * (CLOSES * left.min(1.0))
        };
        man.place + ahead
    }

    /// Puts both feet down where someone stands.
    fn stand(
        &mut self,
        man: &Body,
        ground: &Ground<'_, impl Fn(BodyId) -> Option<Pose>, impl Fn(DVec3, DVec3) -> Option<Found>>,
        feet: &mut Feet,
        faces: DVec3,
        right: DVec3,
    ) {
        self.aims.clear();
        self.going = false;
        let both = SIDES.map(|side| {
            let print = ground.print(man, man.place, right * side, faces);
            self.aims.push((ground.pose)(print.on).map_or(DVec3::ZERO, |on| on.point_to_local(man.place)));
            Foot { print, next: None }
        });
        *feet = Feet(Some(Arc::new(both)));
    }
}
