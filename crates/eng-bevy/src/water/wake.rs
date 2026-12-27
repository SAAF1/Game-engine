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
/// Cells along a wake and across it, for [`WakeTerm::sort`]. The same as in the shader.
const CELLS: UVec2 = UVec2::new(32, 12);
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
    /// Turns a place into a cell: the first is the corner, then what one metre is along the wake and across.
    corner: Vec2,
    along: Vec2,
    across: Vec2,
    /// Which pieces of the path matter in each cell: the first, and how many. 16 bits each, see [`Self::sort`].
    cells: [UVec4; (CELLS.x * CELLS.y / 8) as usize],
}

impl Default for WakeTerm {
    fn default() -> Self {
        Self {
            points: [Vec4::ZERO; POINTS],
            count: 0,
            half_length: 0.0,
            half_beam: 0.0,
            reach: 0.0,
            corner: Vec2::ZERO,
            along: Vec2::ZERO,
            across: Vec2::ZERO,
            cells: [UVec4::ZERO; (CELLS.x * CELLS.y / 8) as usize],
        }
    }
}

impl WakeTerm {
    /// A sphere around her that holds all of her wake.
    pub fn radius(&self) -> f32 {
        self.reach
    }

    /// Whether she has come from anywhere. Something at anchor has no wake.
    pub fn exists(&self) -> bool {
        self.count > 1 && (1..self.count as usize).any(|n| self.piece(n - 1).reach > 0.0)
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

    fn piece(&self, n: usize) -> Piece {
        let [a, b] = [self.points[n], self.points[n + 1]];
        let long = (b - a).xy().length();
        let speed = long / (b.z - a.z).max(0.05);
        // The path goes on ahead of the ship's middle, up to and past her bow.
        let from =
            if n == 0 && long > 1e-3 { a.xy() - (b - a).xy() / long * (self.half_length + 10.0) } else { a.xy() };
        // The shader draws nothing behind slower ships, and nothing that old.
        let seen = speed > 1.0 && a.z < 34.0;
        let from_bow = b.w + self.half_length;
        // Three things, each as far from the path as it can be seen: the churned band, the two arms of the V, and
        // what breaks at the bow and along the hull.
        let astern = (b.w - self.half_length).max(0.0);
        let band = 1.2 * self.half_beam * (0.55 + 0.22 * (astern / self.half_beam).sqrt());
        let band = band + 0.8 * (0.4 + 0.05 * astern).min(2.5);
        let arms = 0.354 * from_bow + 2.5 * (0.07 * from_bow + 0.4 * self.half_beam);
        let bow = 1.5 * self.half_beam + 6.0 * (0.3 + 0.22 * speed);
        let reach = if seen { band.max(1.1 * arms).max(bow) } else { -1.0 };
        Piece { from, to: b.xy(), reach }
    }

    /// Notes for each cell of a box around the wake which pieces of the path matter there. Then a pixel only looks at
    /// a few of them, and most at none.
    pub fn sort(&mut self) {
        let pieces: Vec<Piece> = (1..self.count as usize).map(|n| self.piece(n - 1)).collect();
        if pieces.iter().all(|piece| piece.reach < 0.0) {
            self.count = 0;
            return;
        }
        let (first, last) = (pieces[0], pieces[pieces.len() - 1]);
        let along = (last.to - first.from).normalize_or(Vec2::X);
        let across = along.perp();
        let mut low = Vec2::MAX;
        let mut high = Vec2::MIN;
        for piece in pieces.iter().filter(|piece| piece.reach > 0.0) {
            for end in [piece.from, piece.to] {
                let at = Vec2::new(end.dot(along), end.dot(across));
                (low, high) = (low.min(at - piece.reach), high.max(at + piece.reach));
            }
        }
        let cell = (high - low) / CELLS.as_vec2();
        (self.corner, self.along, self.across) = (low / cell, along / cell.x, across / cell.y);
        let around = cell.length() / 2.0;
        let mut distances = [0.0; POINTS];
        for i in 0..CELLS.x * CELLS.y {
            let at = low + (UVec2::new(i % CELLS.x, i / CELLS.x).as_vec2() + 0.5) * cell;
            let middle = along * at.x + across * at.y;
            let mut nearest = f32::MAX;
            let mut seen = false;
            for (piece, distance) in pieces.iter().zip(&mut distances) {
                *distance = piece.distance(middle);
                nearest = nearest.min(*distance + around);
                seen |= *distance - around < piece.reach;
            }
            if !seen {
                continue;
            }
            // The shader takes an average over the pieces about as near. The others weigh less than a thousandth.
            let squares = |distance: f32| 1.0 + (distance / self.half_beam).powi(2);
            let most = 1000f32.powf(1.0 / 8.0) * squares(nearest);
            let counts = |n: &usize| squares((distances[*n] - around).max(0.0)) < most;
            let first = (0..pieces.len()).find(counts).unwrap_or(0);
            let last = (0..pieces.len()).rfind(counts).unwrap_or(0);
            self.set(i as usize, first, last + 1 - first);
        }
    }

    fn set(&mut self, cell: usize, first: usize, count: usize) {
        let place = 16 * (cell % 2);
        let four = &mut self.cells[cell / 8][cell / 2 % 4];
        *four = *four & !(0xffff << place) | (first as u32 | (count as u32) << 8) << place;
    }

    /// Lets every pixel look at all pieces, only to measure what [`Self::sort`] saves.
    pub fn forget_order(&mut self) {
        for cell in 0..(CELLS.x * CELLS.y) as usize {
            self.set(cell, 0, (self.count as usize).saturating_sub(1));
        }
    }
}

/// A straight piece of a ship's path.
#[derive(Clone, Copy)]
struct Piece {
    from: Vec2,
    to: Vec2,
    /// Metres beside it within which something of the wake can be seen, or below zero for none.
    reach: f32,
}

impl Piece {
    fn distance(&self, place: Vec2) -> f32 {
        let path = self.to - self.from;
        let t = ((place - self.from).dot(path) / path.length_squared().max(1e-6)).clamp(0.0, 1.0);
        place.distance(self.from + path * t)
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

    /// What the shader works out in `wake` before it draws: the nearest distance, and the averages of the metres behind the ship,
    /// the seconds ago and the speed.
    fn average(term: &WakeTerm, pieces: std::ops::Range<usize>, place: Vec2) -> [f32; 4] {
        let (mut all, mut out) = (0.0, [f32::MAX, 0.0, 0.0, 0.0]);
        for n in pieces {
            let [a, b] = [term.points[n], term.points[n + 1]];
            let path = (b - a).xy();
            let long = path.length().max(1e-3);
            let least = if n == 0 { -(term.half_length + 10.0) / long } else { 0.0 };
            let t = ((place - a.xy()).dot(path) / (long * long)).clamp(least, 1.0);
            let away = place.distance(a.xy() + path * t);
            let counts = (1.0 / (1.0 + (away / term.half_beam).powi(2))).powi(8);
            all += counts;
            out[0] = out[0].min(away);
            out[1] += counts * (a.w + long * t);
            out[2] += counts * (a.z + (b.z - a.z) * t);
            out[3] += counts * long / (b.z - a.z).max(0.05);
        }
        [out[0], out[1] / all, out[2] / all, out[3] / all]
    }

    #[test]
    fn a_pixel_finds_every_piece_of_a_wake_that_it_can_see() {
        let (mut looked, mut places) = (0, 0);
        // Straight on, in a circle that crosses her old path, and slowing down until she stops.
        for (turning, slowing) in [(0.0, 0.0), (0.03, 0.0), (0.25, 0.0), (0.05, 0.12)] {
            let mut place = DVec3::ZERO;
            let trail = (0..=72).map(|i| {
                let time = i as f64 * TRAIL_STEP;
                let heading = time * turning;
                let speed = (5.0 - slowing * time).max(0.0);
                place += DVec3::new(heading.sin(), 0.0, -heading.cos()) * speed * TRAIL_STEP;
                TrailPoint { time, pose: Pose { position: place, ..Pose::IDENTITY }, sailed: 0.0 }
            });
            let trail: VecDeque<_> = trail.collect();
            let hull = [Vec3::new(-4.0, -2.0, -14.0), Vec3::new(4.0, 2.0, 14.0)];
            let now = trail[72].pose;
            let mut term = WakeTerm::new(hull, now, 36.0, &trail, &Origin::default());
            assert!(term.exists());
            term.sort();
            let whole = 0..term.count as usize - 1;
            for i in 0..40_000 {
                let spot = Vec2::new((i % 200) as f32, (i / 200) as f32) * 2.0 - 200.0;
                let spot = spot + to_render(now.position, &Origin::default()).xz();
                let at = Vec2::new(spot.dot(term.along), spot.dot(term.across)) - term.corner;
                let inside = at.cmpge(Vec2::ZERO).all() && at.cmplt(CELLS.as_vec2()).all();
                let cell = at.y as usize * CELLS.x as usize + at.x as usize;
                let number = if inside { term.cells[cell / 8][cell / 2 % 4] >> (16 * (cell % 2)) & 0xffff } else { 0 };
                let first = (number & 0xff) as usize;
                let few = first..first + (number >> 8) as usize;
                (looked, places) = (looked + few.len(), places + 1);
                let right = average(&term, whole.clone(), spot);
                if few.is_empty() {
                    // Then it is farther than anything reaches: the band, the arms, and what breaks at the hull.
                    let from_bow = right[1] + term.half_length;
                    let arms = 0.354 * from_bow + 2.0 * (0.07 * from_bow + 0.4 * term.half_beam);
                    assert!(right[0] > arms.max(8.0) || right[2] > 33.0 || right[3] < 1.0, "{spot}: {right:?}");
                    continue;
                }
                let found = average(&term, few, spot);
                assert!((right[0] - found[0]).abs() < 1e-3, "{spot}: {found:?}, not {right:?}");
                assert!((right[1] - found[1]).abs() < 0.3, "{spot}: {found:?}, not {right:?}");
                assert!((right[2] - found[2]).abs() < 0.1, "{spot}: {found:?}, not {right:?}");
                assert!((right[3] - found[3]).abs() < 0.05, "{spot}: {found:?}, not {right:?}");
            }
        }
        // Of 24 pieces, 4.3 when this was written, most of them where she circles.
        let each = looked as f32 / places as f32;
        assert!(each < 5.0, "{each} pieces for each place");
    }
}
