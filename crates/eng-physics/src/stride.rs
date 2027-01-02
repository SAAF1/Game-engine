//! From feet and ground to steps: what pictures and the sound of footsteps both need.

use crate::feet::{Body, Found, Gait};
use crate::*;
use std::collections::BTreeSet;

/// Someone stands until they get along this fast, and walks until they are slower than the second, m/s.
const STARTS: f64 = 0.15;
const STOPS: f64 = 0.05;
/// People can't walk where it is steeper than 50 degrees, so anything that rises more is a step up or down.
const STEEPEST: f64 = 1.2;

/// Metres from one step to the next of the clip `walk`, which pictures still move by [`Stride::distance`]. The clip
/// decides this, because its feet must not slide: 1.1 s for two steps, at 1.15 m/s.
pub const STEP_LENGTH: f64 = 1.15 * 1.1 / 2.0;

/// Enough to choose and place a step without looking at earlier frames.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Stride {
    /// They want to walk, and get somewhere. Stays as it was in the air.
    pub walking: bool,
    /// Metres walked, along the ground and over what they stand on. Everybody begins with another part of two steps, so
    /// people who set off together don't march like soldiers. Compare it with an earlier value.
    pub distance: f64,
    /// Steps taken. Each time it passes a whole number, a foot comes down: an even one is the left foot.
    #[serde(default)]
    pub steps: f64,
    /// Left, then right. Empty in the air, on a ladder and before they first stood.
    #[serde(default)]
    pub feet: Vec<Foot>,
}

impl Stride {
    /// How many times a foot has come down. A jump and a landing aren't in here.
    pub fn footfalls(&self) -> u64 {
        self.steps as u64
    }
}

/// Counts someone's [`Stride`]. `World` has one for each person: read [`CharacterState::stride`]. This is for motion
/// that is made up without physics.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StrideCounter {
    pub stride: Stride,
    /// What their feet were on, and where in its own space.
    feet: Option<(BodyId, DVec3)>,
    #[serde(default)]
    gait: Gait,
}

impl StrideCounter {
    /// For the person with this number.
    pub fn new(id: u64) -> Self {
        // Multiples of the golden ratio spread evenly, however many people there are.
        let part = (id as f64 * 0.618_033_988_749_895).fract();
        let stride = Stride { distance: part * 2.0 * STEP_LENGTH, ..Stride::default() };
        Self { stride, ..Self::default() }
    }

    /// False for numbers that no walk leads to, such as in a damaged file.
    pub(crate) fn is_sound(&self) -> bool {
        self.stride.distance.is_finite()
            && self.stride.distance >= 0.0
            && self.feet.is_none_or(|(_, local)| local.is_finite())
            && self.gait.is_sound(self.stride.steps, &self.stride.feet)
    }

    /// `walk` is what they were told, `ground` what they stand on (`None` in the air) and `pose` where a body is now.
    /// Gives how far they got over the ground.
    pub fn step(
        &mut self,
        walk: DVec3,
        feet: DVec3,
        ground: Option<BodyId>,
        pose: impl Fn(BodyId) -> Option<Pose>,
    ) -> DVec3 {
        // As seen from what they stood on, so a step onto another plank or ship counts as well.
        let before = self.feet.and_then(|(id, local)| Some(pose(id)?.point_to_world(local)));
        // The length of a jump isn't walked.
        self.feet = ground.and_then(|id| Some((id, pose(id)?.point_to_local(feet))));
        let (Some(before), Some(_)) = (before, self.feet) else { return DVec3::ZERO };
        let moved = feet - before;
        let level = moved.with_y(0.0).length();
        let limit = if self.stride.walking { STOPS } else { STARTS };
        self.stride.walking = walk.with_y(0.0).length() > limit && level > limit * DT;
        if self.stride.walking {
            let up = moved.y.abs().min(level * STEEPEST);
            self.stride.distance += (level * level + up * up).sqrt();
        }
        moved
    }

    /// Call after [`Self::step`], with what that gave. `height` is how tall they are when they stand up straight.
    pub(crate) fn place_feet(
        &mut self,
        (walk, moved, height): (DVec3, DVec3, f64),
        place: DVec3,
        ground: Option<BodyId>,
        pose: impl Fn(BodyId) -> Option<Pose>,
        ray: impl Fn(DVec3, DVec3) -> Option<Found>,
    ) {
        let Stride { walking, steps, feet, .. } = &mut self.stride;
        let Some(ground) = ground else { return self.gait.lift(feet) };
        let man = Body { place, ground, gets: moved / DT, told: walk, walking: *walking, height };
        self.gait.step(&man, steps, feet, &pose, &ray);
    }

    /// These bodies go. Feet on one of them look for ground again, also those of someone who rests.
    pub(crate) fn lose(&mut self, going: &BTreeSet<BodyId>) {
        if self.stride.feet.iter().any(|foot| going.contains(&foot.print.on)) {
            self.gait.look_again();
        }
    }

    /// Whether both feet stand where they can stay.
    pub(crate) fn feet_are_done(&self) -> bool {
        self.gait.is_done()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DECK: BodyId = BodyId(1);

    /// Follows someone whose feet move `each` a step on ground that stays where it is.
    fn go(counter: &mut StrideCounter, from: DVec3, each: DVec3, steps: u32, ground: impl Fn(u32) -> Option<BodyId>) {
        for step in 0..=steps {
            counter.step(DVec3::X, from + each * f64::from(step), ground(step), |_| Some(Pose::IDENTITY));
        }
    }

    #[test]
    fn steps_are_counted_on_the_deck_not_over_the_sea() {
        let mut counter = StrideCounter::default();
        let mut run = |ticks: std::ops::Range<u32>, walk: f64, real: f64, from: f64| {
            for tick in ticks.clone() {
                // She sails 5 m/s to starboard and turns, he walks along her deck.
                let time = f64::from(tick) * DT;
                let ship = Pose { position: DVec3::X * 5.0 * time, rotation: DQuat::from_rotation_y(time * 0.1) };
                let feet = DVec3::new(3.0, 2.0, from - real * f64::from(tick - ticks.start) * DT);
                let told = ship.rotation * DVec3::NEG_Z * walk;
                counter.step(told, ship.point_to_world(feet), Some(DECK), |_| Some(ship));
            }
            counter.stride.clone()
        };
        let walked = run(0..601, 1.2, 1.2, 0.0);
        assert!(walked.walking && (walked.distance - 12.0).abs() < 1e-6, "{walked:?}");
        // He pushes against a wall, then stands, while she sails on.
        for wanted in [1.2, 0.0] {
            let still = run(601..700, wanted, 0.0, -12.0);
            assert!(!still.walking && (still.distance - 12.0).abs() < 1e-6, "{still:?}");
        }
    }

    #[test]
    fn no_step_is_lost_between_planks() {
        let mut counter = StrideCounter::default();
        go(&mut counter, DVec3::ZERO, DVec3::X * 0.02, 100, |step| Some(BodyId(u64::from(step / 3))));
        assert!((counter.stride.distance - 2.0).abs() < 1e-9, "{counter:?}");
    }

    #[test]
    fn a_jump_adds_nothing_and_does_not_end_the_walk() {
        let mut counter = StrideCounter::default();
        go(&mut counter, DVec3::ZERO, DVec3::X * 0.02, 50, |_| Some(DECK));
        go(&mut counter, DVec3::X, DVec3::X * 0.02, 50, |_| None);
        assert!(counter.stride.walking);
        go(&mut counter, DVec3::X * 2.0, DVec3::X * 0.02, 50, |_| Some(DECK));
        assert!((counter.stride.distance - 2.0).abs() < 1e-9, "{counter:?}");
    }

    #[test]
    fn a_slope_counts_in_full_but_a_kerb_does_not() {
        let mut counter = StrideCounter::default();
        go(&mut counter, DVec3::ZERO, DVec3::new(0.02, 0.02, 0.0), 100, |_| Some(DECK));
        assert!((counter.stride.distance - 2.0 * 2f64.sqrt()).abs() < 1e-9, "{counter:?}");
        let mut counter = StrideCounter::default();
        go(&mut counter, DVec3::ZERO, DVec3::new(0.02, 0.3, 0.0), 1, |_| Some(DECK));
        assert!(counter.stride.distance < 0.04, "{counter:?}");
    }

    #[test]
    fn ten_people_who_set_off_together_do_not_march() {
        let mut parts: Vec<f64> = (0..10).map(|id| StrideCounter::new(id).stride.distance / STEP_LENGTH).collect();
        parts.sort_by(f64::total_cmp);
        assert!(parts[0] >= 0.0 && parts[9] < 2.0 && parts.windows(2).all(|p| p[1] - p[0] > 0.1), "{parts:?}");
    }

    #[test]
    fn walking_does_not_flicker_at_the_limit() {
        let mut counter = StrideCounter::default();
        let mut x = 0.0;
        let mut at = |speed: f64| {
            x += speed * DT;
            counter.step(DVec3::X, DVec3::X * x, Some(DECK), |_| Some(Pose::IDENTITY));
            counter.stride.walking
        };
        assert_eq!([0.0, 0.1, 0.2, 0.1, 0.1, 0.02, 0.1].map(&mut at), [false, false, true, true, true, false, false]);
    }
}
