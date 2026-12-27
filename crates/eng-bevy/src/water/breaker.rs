//! Waves that curl over at a beach near the camera, in the picture only.
//!
//! The sea's mesh gets coarse too soon to show the edge of a falling wave. So near the camera, squares with a fine
//! mesh lie over the strip of water where waves break. `breaker.wesl` has the shape of the fall, and `water.wesl`
//! draws them with the same material as the sea, which leaves them room.
//!
//! What it costs: up to about 90,000 triangles while a beach with breaking waves is near and in view, and a few
//! more steps for each of their pixels. Nothing elsewhere, and nothing at `Quality::Low`.

use super::shore::Floor;
use crate::look::Quality;
use bevy::{
    camera::primitives::{Aabb, Frustum},
    prelude::*,
};

/// Metres along one side of a square. The same number is in the shader.
pub const SQUARE: f32 = 8.0;
/// Tags from here on belong to these squares. The same number is in the shader.
const FIRST_TAG: u32 = 1 << 20;
/// Bits of a tag for the place along each axis.
const BITS: u32 = 10;
/// No breaker is seen as a curl from further away than this, in metres.
const REACH: f32 = 26.0;

/// How far from the camera waves curl over, or 0 where they don't.
pub fn reach(quality: Quality) -> f32 {
    match quality {
        Quality::Low => 0.0,
        Quality::Medium => REACH,
    }
}

/// One square, counted from the corner of the [`Floor`].
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Square(UVec2);

impl Square {
    pub fn tag(self) -> u32 {
        FIRST_TAG | self.0.y << BITS | self.0.x
    }

    /// All squares where waves can break: where the ground lies no deeper than `deep` and no higher than `high`.
    pub fn all(floor: &Floor, deep: f32, high: f32) -> Vec<Self> {
        // Every square that such a cell touches, also at its border.
        let touched = |(from, to): (Vec2, Vec2)| {
            let (first, last) = ((from / SQUARE).as_uvec2(), (to / SQUARE).as_uvec2());
            (first.y..=last.y).flat_map(move |y| (first.x..=last.x).map(move |x| (y, x)))
        };
        let mut squares: Vec<_> =
            (floor.cells(-deep, high)).flat_map(touched).filter(|(y, x)| x.max(y) < &(1 << BITS)).collect();
        squares.sort_unstable();
        squares.dedup();
        squares.into_iter().map(|(y, x)| Self(UVec2::new(x, y))).collect()
    }

    /// `low` is the floor's corner and `level` the sea's, both in Bevy's space.
    pub fn in_view(self, low: Vec2, level: f32, eye: Vec3, reach: f32, frustum: &Frustum) -> bool {
        let middle = low + (self.0.as_vec2() + 0.5) * SQUARE;
        let away = ((middle - eye.xz()).abs() - 0.5 * SQUARE).max(Vec2::ZERO).length();
        // Waves lift and move the water out of its square.
        let half = Vec3::new(0.5 * SQUARE + 2.5, 3.0, 0.5 * SQUARE + 2.5);
        let space = Aabb { center: Vec3::new(middle.x, level, middle.y).into(), half_extents: half.into() };
        away < reach && frustum.intersects_obb_identity(&space)
    }
}

#[cfg(test)]
mod tests {
    /// Also promised above.
    const MOST_TRIANGLES: u32 = 100_000;

    use super::super::{grid::SQUARE_CELLS, shore};
    use super::*;
    use bevy::math::DVec3;
    use std::f32::consts::TAU;

    #[test]
    fn squares_have_their_own_tags_and_no_patch_shares_them() {
        let far = (1 << BITS) - 1;
        let tags = [(0, 0), (1, 0), (0, 1), (far, far)].map(|(x, y)| Square(UVec2::new(x, y)).tag());
        assert!(tags.iter().all(|tag| *tag > super::super::hulls::MAX_HULLS as u32));
        assert!((1..tags.len()).all(|i| !tags[..i].contains(&tags[i])));
    }

    /// Waves of 3 m, which break far out, on a beach that rises by 1 in 10.
    #[test]
    fn no_view_shows_more_triangles_than_promised() {
        let floor = shore::tests::beach();
        let low = floor.low.as_vec3().xz();
        let squares = Square::all(&floor, shore::parts(3.0).y, 0.6);
        let mut most = 0;
        for across in -7..=3 {
            for turn in 0..24 {
                let eye = Vec3::new(4.0 * across as f32, 2.2, 1.0);
                let look = Quat::from_rotation_y(turn as f32 * TAU / 24.0) * Quat::from_rotation_x(-0.1);
                let lens =
                    Projection::Perspective(PerspectiveProjection { fov: 0.9, aspect_ratio: 16.0 / 9.0, ..default() });
                let camera = Transform::from_translation(eye).with_rotation(look);
                let frustum = lens.compute_frustum(&camera.into());
                let shown = squares.iter().filter(|s| s.in_view(low, 0.0, eye, reach(Quality::Medium), &frustum));
                most = most.max(shown.count() as u32 * 2 * SQUARE_CELLS * SQUARE_CELLS);
            }
        }
        println!("{} squares in all, at most {most} triangles in view", squares.len());
        assert!((50_000..=MOST_TRIANGLES).contains(&most), "{most}");
    }

    /// The ground rises so steeply across a square's border that no node lies where waves break, only ground between them.
    #[test]
    fn steep_ground_between_nodes_gets_its_squares() {
        let across = |x: f64, high: f64| [DVec3::new(x, high, -20.0), DVec3::new(x, high, 20.0)];
        // The floor holds nothing above 4 m or below -9, and begins 2 m beside the slope: its nodes are at -2.9, -1.9, -0.9, 0.1.
        let rows = [across(-24.0, -9.0), across(-0.9, -9.0), across(-0.1, 3.0), across(20.0, 3.0)];
        let quads = rows.windows(2).flat_map(|r| [[r[0][0], r[0][1], r[1][0]], [r[1][0], r[0][1], r[1][1]]]);
        let floor = Floor::from_triangles(&quads.collect::<Vec<_>>()).unwrap();
        let within = |height: f32| (-1.0..=0.6).contains(&height);
        assert!(!floor.nodes.iter().any(|node| within(node.x)), "a node lies in it, so this shows nothing");
        let squares = Square::all(&floor, 1.0, 0.6);
        let at = -floor.low.x as f32 - 0.5;
        for z in [1.0, 20.0, 39.0] {
            let square = Square((Vec2::new(at, z) / SQUARE).as_uvec2());
            assert!(squares.contains(&square), "{square:?} is not in {squares:?}");
        }
    }

    #[test]
    fn nothing_is_drawn_at_low_quality() {
        assert_eq!(reach(Quality::Low), 0.0);
    }
}
