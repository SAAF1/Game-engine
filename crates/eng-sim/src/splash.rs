//! Notices what falls into the sea. It only looks: nothing here pushes anything.

use crate::metrics::outline;
use crate::{Lost, Splash};
use eng_core::*;
use eng_ocean::{SeaState, WaterSurface};
use eng_physics::{BodyDesc, BodyKind, CharacterDesc, Shape};
use serde::{Deserialize, Serialize};

/// Slower than this is a dip, not a splash, m/s.
const SLOWEST: f64 = 0.5;
/// How much of a body as wide as a disc the water drags at: between a ball and a box.
const DRAG: f64 = 0.7;
/// How high ankles are, metres.
const ANKLE: f64 = 0.1;
/// Water that moves faster than this past the feet of someone can push them over, m/s.
const RUSH: f64 = 1.0;
/// Waves too short to be in the list of a wind's waves don't raise the surface faster than this, m/s.
const CHOP: f64 = 3.0;
/// What the water takes within this many radii shows above it.
const DEEP: f64 = 8.0;

/// No wave of this sea reaches higher, metres.
pub(crate) fn highest(sea: &SeaState) -> f64 {
    let wind = sea.wind.iter().flat_map(|wind| wind.waves());
    sea.waves.iter().copied().chain(wind).map(|wave| wave.amplitude.abs()).sum()
}

/// The surface never rises faster than this, m/s: as if all waves did it at once, and something for the short chop.
pub(crate) fn fastest(sea: &SeaState) -> f64 {
    let wind = sea.wind.iter().flat_map(|wind| wind.waves());
    let speed =
        |wave: eng_ocean::Wave| wave.amplitude.abs() * (GRAVITY * std::f64::consts::TAU / wave.wavelength).sqrt();
    CHOP + sea.waves.iter().copied().chain(wind).map(speed).sum::<f64>()
}

pub(crate) struct Water<'a, F: Fn(DVec3) -> bool> {
    pub ocean: &'a dyn WaterSurface,
    pub time: f64,
    pub highest: f64,
    pub fastest: f64,
    /// Whether a place is in a hull, where the sea isn't.
    pub dry: F,
}

/// How one thing meets the water.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Meeting {
    /// The box around it, in its own space.
    low: DVec3,
    high: DVec3,
    /// A ball looks the same from everywhere.
    round: bool,
    mass: f64,
    wet: bool,
    /// The water can't be there sooner than after moving this far, metres, seen from `asked`.
    clear: f64,
    asked: f64,
    /// Water stands above the ankles, or rushes past them.
    pub flooded: bool,
}

impl Meeting {
    /// `None` if it can't fall.
    pub fn of(body: &BodyDesc) -> Option<Self> {
        let (low, high) = outline(&body.shape).filter(|_| body.kind == BodyKind::Dynamic)?;
        Some(Self::new(low, high, matches!(body.shape, Shape::Sphere { .. }), body.mass))
    }

    pub fn of_ball(radius: f64, mass: f64) -> Self {
        let half = DVec3::splat(radius);
        Self::new(-half, half, true, mass)
    }

    pub fn of_person(person: &CharacterDesc) -> Self {
        let r = person.radius;
        let (low, high) = (DVec3::new(-r, 0.0, -r), DVec3::new(r, person.height, r));
        Self::new(low, high, false, person.mass)
    }

    /// The same thing somewhere else, where it hasn't been looked at yet.
    pub fn restart(&mut self) {
        (self.wet, self.clear, self.asked, self.flooded) = (false, 0.0, 0.0, false);
    }

    /// It has another body from now on, in the same place.
    pub fn reshape(&mut self, body: &BodyDesc) {
        if let Some(new) = Self::of(body) {
            *self = Self { wet: self.wet, flooded: self.flooded, ..new };
        }
    }

    fn new(low: DVec3, high: DVec3, round: bool, mass: f64) -> Self {
        Self { low, high, round, mass, wet: false, clear: 0.0, asked: 0.0, flooded: false }
    }

    /// Call once per step, or less often for what hardly moves.
    pub fn step(
        &mut self,
        water: &Water<impl Fn(DVec3) -> bool>,
        what: impl FnOnce() -> Lost,
        pose: &Pose,
        velocity: DVec3,
    ) -> Option<Splash> {
        let half = (self.high - self.low) / 2.0;
        let center = pose.point_to_world(self.low + half);
        // Half its height as it lies now.
        let turned = pose.rotation.inverse() * DVec3::Y;
        let tall = if self.round { half.y } else { turned.abs().dot(half) };
        let lowest = center.y - tall;
        self.flooded = false;
        // Most things are far from the water. Asking for its height takes time.
        if lowest > water.highest {
            self.wet = false;
            self.clear = 0.0;
            return None;
        }
        self.clear -= (water.fastest + velocity.length()) * (water.time - self.asked);
        self.asked = water.time;
        if self.clear > 0.0 {
            return None;
        }
        if self.wet && center.y + tall < -water.highest {
            return None;
        }
        let sea = water.ocean.sample(center.x, center.z, water.time);
        let clear = lowest - sea.height;
        if self.wet || clear >= 0.0 {
            // Only well out of the water is it out, so that nothing patters on a ripple.
            self.wet &= clear < 0.6 * tall;
            self.clear = if self.wet { 0.0 } else { clear };
            let deep = clear < -ANKLE || (clear < 0.0 && (sea.velocity - velocity).length() > RUSH);
            self.flooded = deep && !(water.dry)(center.with_y(sea.height));
            return None;
        }
        if (water.dry)(center.with_y(sea.height)) {
            return None;
        }
        self.flooded = true;
        self.wet = true;
        let velocity = velocity - sea.velocity;
        if velocity.dot(sea.normal) > -SLOWEST {
            return None;
        }
        // It crossed the surface since the step before.
        let since = (clear / velocity.y.min(-SLOWEST)).clamp(0.0, DT);
        let point = (center - velocity * since).with_y(sea.height);
        let area = if self.round {
            std::f64::consts::PI * half.y * half.y
        } else {
            let from = (pose.rotation.inverse() * velocity).normalize().abs();
            4.0 * (from.x * half.y * half.z + from.y * half.x * half.z + from.z * half.x * half.y)
        };
        let radius = (area / std::f64::consts::PI).sqrt();
        let kept = libm::exp(-WATER_DENSITY * DRAG * area * DEEP * radius / self.mass);
        let energy = 0.5 * self.mass * velocity.length_squared() * (1.0 - kept);
        Some(Splash { what: what(), point, velocity, water: sea.velocity, radius, energy })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eng_ocean::FlatWater;

    fn fall(mut thing: Meeting, dry: bool, height: impl Fn(f64) -> (f64, f64)) -> Vec<Splash> {
        let sea = FlatWater::default();
        let step = |i: u32| {
            let time = f64::from(i) * DT;
            let water = Water { ocean: &sea, time, highest: 0.0, fastest: CHOP, dry: |_| dry };
            let (y, speed) = height(time);
            let pose = Pose { position: DVec3::new(0.0, y, 0.0), ..Pose::IDENTITY };
            thing.step(&water, || Lost::Projectile(0), &pose, DVec3::Y * speed)
        };
        (0..600).filter_map(step).collect()
    }

    fn from_five_metres(t: f64) -> (f64, f64) {
        (5.0 - 0.5 * GRAVITY * t * t, -GRAVITY * t)
    }

    #[test]
    fn a_falling_ball_splashes_once_where_it_meets_the_water() {
        let splashes = fall(Meeting::of_ball(0.1, 30.0), false, from_five_metres);
        let [splash] = &splashes[..] else { panic!("{splashes:?}") };
        assert_eq!(splash.point.y, 0.0);
        assert!((splash.velocity.y + (2.0 * GRAVITY * 4.9).sqrt()).abs() < 0.2, "{splash:?}");
        assert!((splash.radius - 0.1).abs() < 1e-9);
        let all = 0.5 * 30.0 * splash.velocity.length_squared();
        assert!((0.1..0.8).contains(&(splash.energy / all)), "{splash:?}");
    }

    #[test]
    fn a_light_thing_leaves_all_it_has_and_a_dry_hold_has_no_splash() {
        let splashes = fall(Meeting::of_ball(0.5, 20.0), false, from_five_metres);
        let all = 10.0 * splashes[0].velocity.length_squared();
        assert!(splashes[0].energy > 0.99 * all);
        assert!(fall(Meeting::of_ball(0.5, 20.0), true, from_five_metres).is_empty());
    }

    #[test]
    fn what_floats_and_bobs_makes_no_splash() {
        let bob = |t: f64| (0.3 + 0.1 * (3.0 * t).sin(), 0.3 * (3.0 * t).cos());
        assert!(fall(Meeting::of_ball(0.4, 20.0), false, bob).is_empty());
        let leaps = |t: f64| (2.0 * (3.0 * t).sin(), 6.0 * (3.0 * t).cos());
        let count = fall(Meeting::of_ball(0.4, 20.0), false, leaps).len();
        assert!((4..=5).contains(&count), "{count} leaps in 10 s");
    }
}
