//! Where the corners of the open sea's mesh lie when a wind's sea is worked out in [`super::view_grid`].
//!
//! They lie on the same spokes around the eye, and each takes its height from the curves between the points, small
//! waves included. So close by the triangles are the water that ships float on, without following a ray for each
//! pixel. Between corners the water is straight, so they need to be closer together than the points.
//!
//! Far away the drawn water may be further off, except around everything that floats. There rings and spokes lie
//! closer together, and the corners add up all waves themselves.

use super::{
    grid::View,
    hulls::Patch,
    view_grid::{EDGE, GridTerms},
};
use bevy::{math::DVec2, prelude::*, render::render_resource::ShaderType};
use eng_ocean::WaterSurface;
use std::f32::consts::{PI, TAU};

/// There is room for this many corners in a ring. A quarter as many vectors are in the shader.
const MOST_SPOKES: usize = 1024;
/// The rest of the room is for the water around ships.
const MOST_SPOKES_AT_SEA: f32 = 640.0;
/// More than this many corners aren't worth it.
const MOST_AT_SEA: f32 = 280_000.0;
/// Except through a spyglass, where the limits of gate 5 are small and count far away. A ray for each pixel took 300 ms
/// there in a storm on an M1 Pro, and its graphics card gave up once.
const MOST_IN_A_SPYGLASS: f32 = 3_600_000.0;
/// Ships may add this many rings, and this share of those at sea.
const RINGS_AROUND_SHIPS: (usize, f32) = (512, 0.2);
/// Close by and around ships, the straight edges may be off by this much more than the points, in metres. Together
/// they stay within what gate 5 allows, 0.05.
const NEAR_ERROR: f32 = 0.022;
/// By this many pixels where that is less, and from [`FAR`] on. Gate 5 allows 3 with that of the points.
const PIXELS: f32 = 1.5;
/// Where one changes into the other, in metres. Gate 5 has 50.
const FAR: [f32; 2] = [54.0, 80.0];
/// Closer to the eye than this, a finer mesh shows nothing more.
const SMALLEST: f32 = 0.004;

/// How far straight edges of each length miss one sea. Each is 1.25 times as long as the one before.
#[derive(Clone, Debug)]
pub struct Straight(Vec<(f32, f32)>);

impl Straight {
    /// Measured on the simulation's own sea, because crests are sharper than any sum of sines says.
    pub fn new(ocean: &dyn WaterSurface) -> Self {
        const PLACES: u32 = 300;
        let height = |at: DVec2| ocean.sample(at.x, at.y, 0.0).height;
        let mut worst = 0f32;
        Self(
            (0..36)
                .map(|i| {
                    let length = 0.1 * 1.25f64.powi(i);
                    let missed = (0..PLACES).map(|n| {
                        // Spread evenly, whatever their number.
                        let share = DVec2::new(0.754_877_666, 0.569_840_291) * f64::from(n);
                        let (at, half) = (share.fract() * 3000.0, DVec2::from_angle(f64::from(n)) * length / 2.0);
                        (height(at) - (height(at + half) + height(at - half)) / 2.0).powi(2)
                    });
                    // Hardly any place is further off than this many standard deviations.
                    let off = 5.0 * (missed.sum::<f64>() / f64::from(PLACES)).sqrt();
                    worst = worst.max(off as f32);
                    (length as f32, worst)
                })
                .collect(),
        )
    }

    fn error(&self, length: f32) -> f32 {
        let place = (length / self.0[0].0).max(1.0).log(1.25);
        let i = (place as usize).min(self.0.len() - 2);
        let (from, to) = (self.0[i].1, self.0[i + 1].1);
        from + (to - from) * (place - i as f32).min(1.0)
    }

    /// The longest edge that is off by at most this much.
    fn within(&self, error: f32) -> f32 {
        let fits = self.0.partition_point(|(_, e)| *e <= error).max(1);
        let (length, e) = self.0[fits - 1];
        match self.0.get(fits) {
            Some((next, more)) if *more > e => length + (next - length) * ((error - e) / (more - e)).clamp(0.0, 1.0),
            // Nothing is left to draw once whole waves are smaller than the error.
            _ => length * (error / e.max(1e-6)).max(1.0),
        }
    }
}

/// Where the corners are for one view.
#[derive(ShaderType, Clone, Copy, Debug)]
pub struct CornerTerms {
    /// Where the corners in each ring are, four to a vector, counted in spokes of points.
    turns: [Vec4; MOST_SPOKES / 4],
    pub rings: u32,
    /// Corners in each ring.
    pub spokes: u32,
    /// 1 if waves are added up also for corners past those.
    pub spare: u32,
    /// 1 if the depth pass draws triangles that the ground shows through, only to leave out each of their pixels.
    pub twice: u32,
    /// 1 if every corner looks for shallow water at all of its neighbours, however far away it is.
    pub searched: u32,
}

impl Default for CornerTerms {
    fn default() -> Self {
        Self { turns: [Vec4::ZERO; MOST_SPOKES / 4], rings: 0, spokes: 0, spare: 0, twice: 0, searched: 0 }
    }
}

impl CornerTerms {
    /// Also returns for each ring how far it is from the eye, and the last ring of points up to there.
    ///
    /// `floating` is where the shader adds up all waves.
    pub fn new(grid: &GridTerms, view: &View, straight: &Straight, floating: &[Patch]) -> (Self, Vec<Vec2>) {
        let radii: Vec<f32> = grid.radii().collect();
        let (Some(&first), Some(&last)) = (radii.first(), radii.last()) else { return default() };
        // Only the lens and the sea decide how far apart corners are. So they stay where they are while the camera
        // turns, and distant water doesn't twitch.
        let half = view.rays[0].angle_between(view.rays[4]) * 1.05;
        let most = if view.spyglass() { MOST_IN_A_SPYGLASS } else { MOST_AT_SEA };
        let mut layout = Layout::new(straight, view.pixel, grid.step(), 1.0);
        let too_many = |layout: &Layout| {
            let (rings, spokes) = (layout.counts[SAMPLES] + 2.0, 2.0 * half / (grid.step() * layout.step) + 16.0);
            spokes > MOST_SPOKES_AT_SEA || rings * spokes > most
        };
        while too_many(&layout) && layout.coarser < 1e4 {
            layout = Layout::new(straight, view.pixel, grid.step(), 1.1 * layout.coarser);
        }
        // Looking down or up takes more spokes, up to a full turn.
        let mut step = layout.step;
        let points = (grid.spokes() - 1) as f32;
        while points / step + 1.0 > MOST_SPOKES_AT_SEA {
            step *= 2.0;
        }
        let from = layout.count(first).floor();
        let rings = layout.count(last).ceil() - from;
        let rings: Vec<f32> = (0..=rings as u32).map(|n| layout.radius(from + n as f32).clamp(first, last)).collect();
        let spokes: Vec<f32> = (0..=(points / step).ceil() as u32).map(|n| (n as f32 * step).min(points)).collect();

        // Closer together around what floats.
        let ships: Vec<Around> = floating.iter().filter_map(|patch| Around::new(patch, grid)).collect();
        let mut gap = straight.within(NEAR_ERROR);
        let (more, share) = RINGS_AROUND_SHIPS;
        let most_rings = rings.len() + more + (share * rings.len() as f32) as usize;
        let (rings, spokes) = loop {
            let finer_rings = finer(&rings, |a, b| {
                let near = ships.iter().any(|ship| a < ship.away[1] && b > ship.away[0]);
                if near { (b - a) / gap } else { 1.0 }
            });
            let finer_spokes = finer(&spokes, |a, b| {
                let near = ships.iter().filter(|ship| a < ship.turn[1] && b > ship.turn[0]);
                near.map(|ship| (b - a) * grid.step() * ship.away[1] / gap).fold(1.0, f32::max)
            });
            if finer_rings.len() <= most_rings && finer_spokes.len() <= MOST_SPOKES {
                break (finer_rings, finer_spokes);
            }
            gap *= 1.2;
        };

        let mut terms = Self { rings: rings.len() as u32, spokes: spokes.len() as u32, ..default() };
        let mut ring = 0;
        let place = |r: f32| {
            while ring + 2 < radii.len() && radii[ring + 1] <= r {
                ring += 1;
            }
            Vec2::new(r, ring as f32)
        };
        let places = rings.into_iter().map(place).collect();
        for (n, turn) in spokes.into_iter().enumerate() {
            terms.turns[n / 4][n % 4] = turn;
        }
        (terms, places)
    }
}

/// Cuts each stretch between two places into as many parts as `parts` says.
fn finer(places: &[f32], parts: impl Fn(f32, f32) -> f32) -> Vec<f32> {
    let mut all = Vec::with_capacity(places.len());
    for pair in places.windows(2) {
        let parts = parts(pair[0], pair[1]).ceil().max(1.0);
        all.extend((0..parts as u32).map(|i| pair[0] + (pair[1] - pair[0]) * i as f32 / parts));
    }
    all.extend(places.last());
    all
}

/// What of the mesh a ship's patch covers: how far from the eye, and which spokes of points.
struct Around {
    away: [f32; 2],
    turn: [f32; 2],
}

impl Around {
    /// Nothing for a patch that lies where all water is exact.
    fn new(patch: &Patch, grid: &GridTerms) -> Option<Self> {
        let center = patch.center - grid.eye().xz();
        let across = Vec2::new(patch.astern.y, -patch.astern.x);
        let corners = [[-1.0, -1.0], [-1.0, 1.0], [1.0, -1.0], [1.0, 1.0]]
            .map(|[x, y]| center + x * patch.half_size.x * across + y * patch.half_size.y * patch.astern);
        let furthest = corners.iter().map(|c| c.length()).fold(0.0, f32::max);
        if furthest < FAR[0] {
            return None;
        }
        let eye = Vec2::new(center.dot(across), center.dot(patch.astern)).abs();
        let nearest = (eye - patch.half_size).max(Vec2::ZERO).length();
        let middle = center.to_angle();
        let [mut from, mut to] = [0f32; 2];
        for corner in corners {
            let turn = (corner.to_angle() - middle + PI).rem_euclid(TAU) - PI;
            (from, to) = (from.min(turn), to.max(turn));
        }
        // All around an eye that lies in it.
        let turn = if nearest > 0.0 { [middle + from, middle + to].map(|a| grid.turn(middle, a)) } else { [0.0, 1e9] };
        Some(Self { away: [nearest, furthest], turn })
    }
}

/// Distances at which [`Layout`] knows how many rings it takes to get there. They grow with the distance.
const SAMPLES: usize = 256;

fn distance(sample: usize) -> f32 {
    EDGE * ((9.0 * sample as f32 / SAMPLES as f32).exp() - 1.0) / (9f32.exp() - 1.0)
}

/// Where corners go for one lens and one sea, if they may be off by this much more than wanted.
struct Layout {
    coarser: f32,
    /// From one corner to the next in a ring, counted in spokes of points.
    step: f32,
    /// How many rings it takes to reach each distance.
    counts: [f32; SAMPLES + 1],
}

impl Layout {
    fn new(straight: &Straight, pixel: f32, turn: f32, coarser: f32) -> Self {
        let allowed = |r: f32| {
            let pixels = PIXELS * pixel * r;
            let far = ((r - FAR[0]) / (FAR[1] - FAR[0])).clamp(0.0, 1.0);
            // Water close by only gives way if nothing else helps, as in a window that is all width.
            let near = pixels.clamp(SMALLEST, NEAR_ERROR) * (coarser / 20.0).max(1.0);
            // Only through a spyglass are pixels that small beyond the 150 m where they start to count.
            let wanted = if r < 140.0 { pixels.max(NEAR_ERROR) } else { pixels };
            near + (coarser * wanted - near) * far
        };
        // Half of the error is for the gaps between spokes.
        let samples = (1..=SAMPLES).map(distance);
        let across = samples.map(|r| straight.within(0.5 * allowed(r)) / r).fold(1.0, f32::min);
        // The first spoke moves by whole sixteens when the camera turns, so with these steps corners only ever move
        // onto others.
        let step = 16.0 / (16.0 * turn / across).ceil();
        let gap = |r: f32| {
            let left = allowed(r) - straight.error(r * turn * step);
            straight.within(left.max(0.4 * allowed(r)))
        };
        let mut counts = [0f32; SAMPLES + 1];
        for i in 0..SAMPLES {
            let (from, to) = (distance(i), distance(i + 1));
            counts[i + 1] = counts[i] + (to - from) / gap((from + to) / 2.0);
        }
        Self { coarser, step, counts }
    }

    /// How many rings it takes to reach `r`.
    fn count(&self, r: f32) -> f32 {
        let i = (1..SAMPLES).find(|i| distance(*i) >= r).unwrap_or(SAMPLES);
        let share = ((r - distance(i - 1)) / (distance(i) - distance(i - 1))).clamp(0.0, 1.0);
        self.counts[i - 1] + (self.counts[i] - self.counts[i - 1]) * share
    }

    /// The other way round.
    fn radius(&self, ring: f32) -> f32 {
        let i = self.counts.partition_point(|count| *count < ring).clamp(1, SAMPLES);
        let share = ((ring - self.counts[i - 1]) / (self.counts[i] - self.counts[i - 1])).clamp(0.0, 1.0);
        distance(i - 1) + (distance(i) - distance(i - 1)) * share
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::water::{sea::Swell, view_grid::Spacings};
    use eng_ocean::{GerstnerOcean, SeaState};

    /// Prints how many corners there are, and checks that ships get theirs.
    #[test]
    fn there_is_room_for_every_view() {
        let seas = [
            ("m2", include_str!("../../../../scenarios/m2.sea.ron")),
            ("light wind", include_str!("../../../../scenarios/light_wind.sea.ron")),
            ("storm", include_str!("../../../../scenarios/storm.sea.ron")),
        ];
        for (name, file) in seas {
            let sea = SeaState::from_ron(file).unwrap();
            let (swell, ocean) = (Swell::new(&sea), GerstnerOcean::new(sea).unwrap());
            let (spacings, straight) = (Spacings::new(&swell), Straight::new(&ocean));
            for (fov, height, down) in [
                (60f32, 3.0, 0.1),
                (60.0, 6.0, 0.3),
                (40.0, 18.0, 0.3),
                (50.0, 3.0, 0.1),
                (50.0, 18.0, 0.1),
                (50.0, 70.0, 2.0),
                (35.0, 3.0, 0.1),
                (20.0, 18.0, 0.1),
                (5.0, 18.0, 0.02),
                (2.5, 3.0, 0.01),
                (2.5, 70.0, 0.01),
            ] {
                let lens = PerspectiveProjection { fov: fov.to_radians(), aspect_ratio: 16.0 / 9.0, ..default() };
                let place = Transform::from_xyz(5.0, height, 7.0).looking_to(Vec3::new(0.4, -down, -1.0), Vec3::Y);
                let view = View::new(&place, &Projection::Perspective(lens), 0.0);
                let grid = GridTerms::new(&view, &swell, &spacings, 1080.0);
                let ahead = Vec2::new(0.4, -1.0).normalize();
                let ship = |away: f32| Patch {
                    center: Vec2::new(5.0, 7.0) + away * ahead,
                    astern: Vec2::Y,
                    half_size: Vec2::new(11.0, 40.0),
                    spare: Vec2::ZERO,
                };
                let ships = [30.0, 120.0, 300.0, 900.0].map(ship);
                for ships in [&[][..], &ships[..]] {
                    let start = std::time::Instant::now();
                    let (c, places) = CornerTerms::new(&grid, &view, &straight, ships);
                    println!(
                        "{name}, lens {fov}, {height} m up, {} ships: {} rings x {} = {} k, in {:?}",
                        ships.len(),
                        c.rings,
                        c.spokes,
                        c.rings * c.spokes / 1000,
                        start.elapsed()
                    );
                    let radii: Vec<f32> = places.iter().map(|place| place.x).collect();
                    assert!(radii.is_sorted() && radii.len() > 50, "{radii:?}");
                    let turns: Vec<f32> = c.turns.iter().flat_map(|t| t.to_array()).take(c.spokes as usize).collect();
                    assert!(turns.is_sorted() && turns.len() > 20, "{turns:?}");
                }
            }
        }
    }

    /// However odd the window and however rough the sea, there is an end to making room.
    #[test]
    fn odd_windows_in_a_hurricane_get_a_mesh() {
        let sea = SeaState::from_ron(include_str!("../../../../scenarios/m2.sea.ron")).unwrap();
        let wind = eng_ocean::WindSea { wind_speed_10m: 30.0, fetch: 1500e3, ..sea.wind.unwrap() };
        let sea = SeaState { wind: Some(wind), ..default() };
        let (swell, ocean) = (Swell::new(&sea), GerstnerOcean::new(sea).unwrap());
        let (spacings, straight) = (Spacings::new(&swell), Straight::new(&ocean));
        for aspect_ratio in [0.05, 0.3, 1.0, 4.0, 30.0] {
            for fov in [2f32, 50.0, 120.0, 170.0] {
                for (height, down, pixels) in
                    [(0.3, 0.0, 2160.0), (3.0, 0.1, 90.0), (18.0, 0.3, 1440.0), (60.0, 5.0, 4320.0)]
                {
                    let lens = PerspectiveProjection { fov: fov.to_radians(), aspect_ratio, ..default() };
                    let place = Transform::from_xyz(5.0, height, 7.0).looking_to(Vec3::new(0.4, -down, -1.0), Vec3::Y);
                    let view = View::new(&place, &Projection::Perspective(lens), 0.0);
                    let grid = GridTerms::new(&view, &swell, &spacings, pixels);
                    let start = std::time::Instant::now();
                    let (c, places) = CornerTerms::new(&grid, &view, &straight, &[]);
                    let took = start.elapsed();
                    assert!(took.as_millis() < 200, "{took:?} for {aspect_ratio}, lens {fov}, {height} m up");
                    let radii: Vec<f32> = places.iter().map(|place| place.x).collect();
                    assert!(radii.is_sorted() && radii.iter().all(|r| r.is_finite()), "{radii:?}");
                    let turns = || c.turns.iter().flat_map(|t| t.to_array()).take(c.spokes as usize);
                    assert!(turns().is_sorted() && turns().all(f32::is_finite), "{aspect_ratio}, lens {fov}");
                }
            }
        }
    }
}
