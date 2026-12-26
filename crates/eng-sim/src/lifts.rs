//! Stairs without a jerk in the picture. Feet get from one stair to the next within a single step, and the body above
//! them follows softly. Only for pictures: it never changes how anyone moves, and isn't saved.

use crate::*;
use std::collections::VecDeque;

/// Slopes of up to 50 degrees are walked on without a hop, so only what rises or falls faster than this is one.
const STEEPEST: f64 = 1.2;
/// Less is rounding, or a deck that moves under somebody, metres.
const LOWEST: f64 = 0.002;
/// A stair is 0.3 m at most. Anything bigger isn't one: they were put somewhere else.
const HIGHEST: f64 = 0.35;
/// The body has caught up with the feet after so many steps, 0.25 s.
const STEPS: usize = 15;

/// The part of a step's move that is no walk along the ground, but a stair, metres. `moved` is as seen from what they
/// stand on, and `walk` is how far they wanted to go.
pub(crate) fn hop(moved: DVec3, walk: f64) -> DVec3 {
    let level = moved.with_y(0.0);
    let walked = level.clamp_length_max(walk);
    let up = walked.length() * STEEPEST;
    let hop = moved - walked - DVec3::Y * moved.y.clamp(-up, up);
    // Without going up or down it is no stair. Skidding over a deck, for example.
    if hop.y.abs() < LOWEST || hop.length() > HIGHEST { DVec3::ZERO } else { hop }
}

/// Turns the last few [`Frame::hops`] into [`Frame::lifts`]. They depend on nothing else, so a moment looks the same
/// however it was reached.
#[derive(Clone, Debug, Default)]
pub struct Lifts(VecDeque<Vec<DVec3>>);

impl Lifts {
    /// Call this with every frame of the simulation. It fills in `lifts`.
    pub fn record(&mut self, frame: &mut Frame) {
        self.0.push_front(frame.hops.clone());
        self.0.truncate(STEPS);
        let left = |age: usize| {
            let gone = age as f64 / STEPS as f64;
            1.0 - gone * gone * (3.0 - 2.0 * gone)
        };
        let lift = |who: usize| {
            let hops = self.0.iter().enumerate();
            -hops.filter_map(|(age, hops)| Some(hops.get(who)? * left(age))).sum::<DVec3>()
        };
        frame.lifts = (0..frame.characters.len()).map(lift).collect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_stairs_are_hops() {
        let hop = |x: f64, y: f64| hop(DVec3::new(x, y, 0.0), 0.02);
        assert_eq!(hop(0.02, -0.02), DVec3::ZERO, "a slope");
        assert_eq!(hop(0.08, 0.0), DVec3::ZERO, "skidding");
        assert_eq!(hop(0.0, -5.0), DVec3::ZERO, "put somewhere else");
        assert!(hop(0.02, -0.124).distance(DVec3::Y * -0.1) < 1e-12, "down");
        assert!(hop(0.11, 0.174).distance(DVec3::new(0.09, 0.15, 0.0)) < 1e-12, "up and forward");
    }

    #[test]
    fn the_body_follows_softly_and_gets_there() {
        let (mut lifts, mut last) = (Lifts::default(), 0.0);
        for step in 0..40 {
            // One stair down, in step 5.
            let hops = vec![if step == 5 { DVec3::Y * -0.2 } else { DVec3::ZERO }];
            let person = Named { name: "ann".into(), value: Pose::IDENTITY };
            let mut frame = Frame { characters: vec![person], hops, ..Frame::default() };
            lifts.record(&mut frame);
            let lift = frame.lifts[0].y;
            let body = lift - if step >= 5 { 0.2 } else { 0.0 };
            assert!((-0.022..=1e-12).contains(&(body - last)), "{} m in step {step}", body - last);
            assert!((5..20).contains(&step) || lift.abs() < 1e-12, "{lift} in step {step}");
            last = body;
        }
    }
}
