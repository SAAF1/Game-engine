//! Turns where a ship has been into what the shader needs to draw her bow wave, wake and foam.
//!
//! The path is recorded in the simulation's fixed steps, so the same run always leaves the same wake, however
//! many pictures are drawn. Only light and foam change. The surface keeps the simulation's height.

use crate::{
    play::{FASTEST, TRAIL_POINTS, TRAIL_STEP, TrailPoint},
    scene::{Origin, to_render},
};
use bevy::{prelude::*, render::render_resource::ShaderType};
use eng_core::Pose;
use std::collections::VecDeque;

/// A wake is smooth enough with every third recorded point.
const EVERY: u64 = 3;
/// The shader's array size: those points and the ship's place right now.
pub const POINTS: usize = TRAIL_POINTS / EVERY as usize + 1;

#[derive(ShaderType, Clone, Copy, Debug)]
pub struct WakeTerm {
    /// Newest first: (x, z) in Bevy's space, seconds ago, metres sailed since.
    points: [Vec4; POINTS],
    count: u32,
    half_length: f32,
    half_beam: f32,
    /// Nothing is drawn further than this from the ship.
    reach: f32,
}

impl Default for WakeTerm {
    fn default() -> Self {
        Self { points: [Vec4::ZERO; POINTS], count: 0, half_length: 0.0, half_beam: 0.0, reach: 0.0 }
    }
}

impl WakeTerm {
    /// A sphere around her that holds all of her wake.
    pub fn radius(&self) -> f32 {
        self.reach
    }

    /// `corners` hold the hull in its own space.
    pub fn new(corners: [Vec3; 2], now: Pose, time: f64, trail: &VecDeque<TrailPoint>, origin: &Origin) -> Self {
        let half = (corners[1] - corners[0]) / 2.0;
        let mut term = Self { half_length: half.z, half_beam: half.x, ..default() };
        let here = to_render(now.position, origin);
        let mut last = here;
        let mut sailed = 0.0;
        let mut add = |place: Vec3, ago: f64| {
            sailed += (place - last).xz().length();
            last = place;
            term.points[term.count as usize] = Vec4::new(place.x, place.z, ago as f32, sailed);
            term.count += 1;
            term.reach = term.reach.max((place - here).xz().length());
        };
        add(here, 0.0);
        // Always the same ones, so the path doesn't shift from picture to picture.
        let used = |p: &&TrailPoint| ((p.time / TRAIL_STEP).round() as u64).is_multiple_of(EVERY);
        // A point from this very moment has no direction to offer, and one from the future none at all.
        let mut after = (now.position, time);
        for point in trail.iter().rev().filter(|p| p.time < time - 0.05).filter(used).take(POINTS - 1) {
            // She jumped since then, and the next recorded point isn't there yet to say so.
            if point.pose.position.distance(after.0) > FASTEST * (after.1 - point.time) {
                break;
            }
            after = (point.pose.position, point.time);
            add(to_render(point.pose.position, origin), time - point.time);
        }
        term.reach = term.reach * 1.1 + 2.0 * half.z + 20.0;
        term
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eng_core::DVec3;

    #[test]
    fn a_trail_counts_back_from_now() {
        let at = |time: f64| TrailPoint {
            time,
            pose: Pose { position: DVec3::new(0.0, 0.0, -4.0 * time), ..Pose::IDENTITY },
            sailed: 4.0 * time,
        };
        let trail = VecDeque::from([at(0.0), at(0.5), at(1.0), at(1.5), at(3.0), at(4.5)]);
        let now = at(4.0).pose;
        let term = WakeTerm::new([Vec3::NEG_ONE, Vec3::ONE], now, 4.0, &trail, &Origin::default());
        // The point after now is left out.
        assert_eq!(term.count, 4);
        // Put 300 m away a moment ago, she has left nothing there yet.
        let away = Pose { position: DVec3::new(300.0, 0.0, 0.0), ..Pose::IDENTITY };
        assert_eq!(WakeTerm::new([Vec3::NEG_ONE, Vec3::ONE], away, 4.0, &trail, &Origin::default()).count, 1);
        let last = term.points[3];
        assert!((last - Vec4::new(0.0, 0.0, 4.0, 16.0)).length() < 1e-4, "{last}");
    }
}
