//! Chop: the wind's waves from 10 m down to about 2 m. They lift crates and lap at hulls, but there are thousands
//! of them, too many to add up one by one.
//!
//! Two square tiles hold them, each for its own range of lengths. A Fourier transform adds up a tile once for each
//! moment. The tiles repeat over the sea, turned against each other and with sizes that share no small multiple,
//! so together they don't visibly repeat. Between a tile's points the water is a smooth curve, a cubic B-spline,
//! and everything that needs the sea reads the same one.
//!
//! Only `+ - * /`, square roots and `libm`, so a seed gives the same bits everywhere.

use crate::{
    SHORTEST_FELT, WindSea,
    gerstner::Particle,
    many::{LANES, sin_cos},
    spectrum::{Random, SAFE_SQUEEZE},
};
use eng_core::GRAVITY;
use std::{
    f64::consts::TAU,
    sync::{Arc, RwLock},
};

/// Points along a side.
pub const CHOP_SIDE: usize = 128;
/// The shortest waves with a shape, in metres. Shorter ones only tilt the light.
pub const SHORTEST_CHOP: f64 = 2.2;
/// Side in metres, longest and shortest wave, and how far the tile is turned, in degrees.
const TILES: [(f64, f64, f64, f64); 2] = [(157.0, SHORTEST_FELT, 4.6, 0.0), (71.0, 4.6, SHORTEST_CHOP, 37.0)];

type Complex = [f32; 2];
/// A time and all tiles' points then.
type Moment = (f64, Arc<Vec<Vec<ChopPoint>>>);

/// Strengths of the curves through a tile's points: height, sideways along world x and z, then how fast each of
/// the three changes.
pub type ChopPoint = [f32; 6];

#[derive(Debug)]
pub struct Chop {
    pub tiles: Vec<ChopTile>,
    twiddles: Vec<Complex>,
    /// The last moment that was asked for, because everything at one moment asks for the same.
    last: RwLock<Option<Moment>>,
}

#[derive(Debug)]
pub struct ChopTile {
    pub metres: f64,
    /// Sine and cosine of its angle.
    pub turn: (f64, f64),
    /// Of a wave of middle length, radians per metre.
    k: f64,
    waves: Vec<TileWave>,
}

/// One wave that fits a tile a whole number of times.
#[derive(Clone, Copy, Debug, Default)]
struct TileWave {
    /// Where the transform wants it and its mirror image.
    at: [usize; 2],
    /// Along world x and z.
    direction: [f32; 2],
    k: f32,
    amplitude: f32,
    sideways: f32,
    omega: f64,
    /// In turns, like everything `sin_cos` takes.
    phase: f64,
    /// Raises the points so that the curve near them goes through the wave.
    raise: f32,
}

impl Chop {
    pub fn new(wind: &WindSea) -> Self {
        let mut random = Random::new(wind.seed, 9);
        let mut tiles: Vec<_> = TILES.iter().map(|tile| ChopTile::new(wind, *tile, &mut random)).collect();
        let twiddles = (0..CHOP_SIDE / 2)
            .map(|i| {
                let angle = TAU * i as f64 / CHOP_SIDE as f64;
                [libm::cos(angle) as f32, libm::sin(angle) as f32]
            })
            .collect();
        // In a strong wind the long waves leave little room before the sea folds. Then these are less sharp.
        let squeeze = |size: f64| size * size / 2.0;
        let taken = wind.waves().iter().map(|w| squeeze(w.wavenumber() * w.amplitude * w.steepness)).sum::<f64>();
        let wanted =
            tiles.iter().flat_map(|tile| &tile.waves).map(|w| squeeze(f64::from(w.k * w.sideways))).sum::<f64>();
        let sharp = ((SAFE_SQUEEZE - taken).max(0.0) / wanted.max(1e-12)).sqrt().min(1.0) as f32;
        tiles.iter_mut().flat_map(|tile| &mut tile.waves).for_each(|w| w.sideways *= sharp);
        Self { tiles, twiddles, last: RwLock::new(None) }
    }

    /// Variance of the height, of the slope, and of how much the water is squeezed together.
    pub fn variances(&self) -> [f64; 3] {
        let tiles = self.tiles.iter().map(ChopTile::variances);
        tiles.fold([0.0; 3], |sum, tile| std::array::from_fn(|i| sum[i] + tile[i]))
    }

    /// Furthest that both tiles together ever carry water sideways, except once in 10^11.
    pub(crate) fn reach(&self) -> f64 {
        let all = self.tiles.iter().flat_map(|tile| &tile.waves);
        7.0 * all.map(|w| f64::from(w.sideways).powi(2) / 2.0).sum::<f64>().sqrt()
    }

    /// All tiles at time `t`, row by row.
    pub fn points(&self, t: f64) -> Arc<Vec<Vec<ChopPoint>>> {
        let fits = |last: &Option<Moment>| {
            last.as_ref().filter(|(at, _)| at.to_bits() == t.to_bits()).map(|(_, points)| points.clone())
        };
        if let Some(points) = fits(&self.last.read().unwrap_or_else(|broken| broken.into_inner())) {
            return points;
        }
        let mut last = self.last.write().unwrap_or_else(|broken| broken.into_inner());
        // Another thread may have been quicker.
        if let Some(points) = fits(&last) {
            return points;
        }
        let points = Arc::new(self.tiles.iter().map(|tile| tile.points(t, &self.twiddles)).collect::<Vec<_>>());
        *last = Some((t, points.clone()));
        points
    }

    /// Adds what the chop does to the particle that rests at (x, z).
    pub(crate) fn add_to(&self, p: &mut Particle, points: &[Vec<ChopPoint>], x: f64, z: f64) {
        for (tile, points) in self.tiles.iter().zip(points) {
            tile.add_to(p, points, x, z);
        }
    }

    /// As [`Chop::add_to`], but the mean between two depths. Returns how fast the pressure grows upwards.
    ///
    /// A tile no longer knows its single waves, so all of them fade like one of its middle length.
    pub(crate) fn add_below(
        &self,
        p: &mut Particle,
        points: &[Vec<ChopPoint>],
        x: f64,
        z: f64,
        from: f64,
        to: f64,
    ) -> f64 {
        let mut rising = 0.0;
        for (tile, points) in self.tiles.iter().zip(points) {
            let mut here = Particle::default();
            tile.add_to(&mut here, points, x, z);
            let (top, stretch) = (libm::exp(-tile.k * from), tile.k * (to - from));
            let left = if stretch < 1e-5 { top } else { (top - libm::exp(-tile.k * to)) / stretch };
            p.height_dx += left * here.height_dx;
            p.height_dz += left * here.height_dz;
            p.squeeze_xx += left * here.squeeze_xx;
            p.squeeze_xz += left * here.squeeze_xz;
            p.squeeze_zz += left * here.squeeze_zz;
            p.velocity += left * here.velocity;
            rising += left * tile.k * here.height;
        }
        rising
    }
}

impl ChopTile {
    fn new(wind: &WindSea, (metres, longest, shortest, degrees): (f64, f64, f64, f64), random: &mut Random) -> Self {
        let turn = (libm::sin(degrees.to_radians()), libm::cos(degrees.to_radians()));
        let step = TAU / metres;
        let side = CHOP_SIDE as i32;
        let mut waves = Vec::new();
        for j in -side / 2 + 1..side / 2 {
            for i in -side / 2 + 1..side / 2 {
                let (u, v) = (f64::from(i) * step, f64::from(j) * step);
                let k = (u * u + v * v).sqrt();
                if !(TAU / longest..TAU / shortest).contains(&k) {
                    continue;
                }
                // Back from the tile's axes to the world's.
                let (x, z) = (turn.1 * u - turn.0 * v, turn.0 * u + turn.1 * v);
                let variance = wind.density([x, z]) * step * step;
                // Heights of a random sea follow the bell curve, so single waves follow Rayleigh's.
                let amplitude = (2.0 * variance * -libm::log(1.0 - random.next())).sqrt();
                let index = |i: i32, j: i32| (j.rem_euclid(side) * side + i.rem_euclid(side)) as usize;
                let lost = |i: i32| (2.0 + libm::cos(TAU * f64::from(i) / f64::from(side))) / 3.0;
                waves.push(TileWave {
                    at: [index(i, j), index(-i, -j)],
                    direction: [(x / k) as f32, (z / k) as f32],
                    k: k as f32,
                    amplitude: amplitude as f32,
                    sideways: (amplitude * wind.sharpness) as f32,
                    omega: (GRAVITY * k).sqrt(),
                    phase: random.next(),
                    raise: (1.0 / (lost(i) * lost(j))) as f32,
                });
            }
        }
        Self { metres, turn, k: TAU / (longest * shortest).sqrt(), waves }
    }

    /// As [`Chop::variances`].
    pub fn variances(&self) -> [f64; 3] {
        let sum = |size: fn(&TileWave) -> f32| self.waves.iter().map(|w| f64::from(size(w)).powi(2) / 2.0).sum();
        [sum(|w| w.amplitude), sum(|w| w.k * w.amplitude), sum(|w| w.k * w.sideways)]
    }

    fn points(&self, t: f64, twiddles: &[Complex]) -> Vec<ChopPoint> {
        // Two numbers to a transform, as its real and its imaginary part.
        let mut grids: [Vec<Complex>; 3] = std::array::from_fn(|_| vec![[0.0; 2]; CHOP_SIDE * CHOP_SIDE]);
        for sixteen in self.waves.chunks(LANES) {
            let turns = std::array::from_fn(|i| sixteen.get(i).map_or(0.0, |w| w.phase - w.omega * t / TAU));
            let (sines, cosines) = sin_cos(turns);
            for ((w, sin), cos) in sixteen.iter().zip(sines).zip(cosines) {
                let (s, c) = (0.5 * w.raise * sin as f32, 0.5 * w.raise * cos as f32);
                let ([dx, dz], omega) = (w.direction, w.omega as f32);
                // `a` times the wave's sine or cosine, and `b` times it as the imaginary part.
                let mut add = |grid: usize, a: f32, b: f32, of_sine: bool| {
                    // Half of the wave, and half of its mirror image.
                    let [re, im] = if of_sine { [s, -c] } else { [c, s] };
                    let one = &mut grids[grid][w.at[0]];
                    *one = [one[0] + a * re - b * im, one[1] + a * im + b * re];
                    let two = &mut grids[grid][w.at[1]];
                    *two = [two[0] + a * re + b * im, two[1] - a * im + b * re];
                };
                add(0, w.amplitude, 0.0, true);
                add(0, 0.0, -w.amplitude * omega, false);
                add(1, w.sideways * dx, w.sideways * dz, false);
                add(2, w.sideways * omega * dx, w.sideways * omega * dz, true);
            }
        }
        for grid in &mut grids {
            transform(grid, twiddles);
        }
        let [heights, places, speeds] = &grids;
        (heights.iter().zip(places).zip(speeds))
            .map(|(([height, rising], [x, z]), [vx, vz])| [*height, *x, *z, *vx, *rising, *vz])
            .collect()
    }

    fn add_to(&self, p: &mut Particle, points: &[ChopPoint], x: f64, z: f64) {
        let (sin, cos) = self.turn;
        let per_metre = CHOP_SIDE as f64 / self.metres;
        let (u, v) = ((cos * x + sin * z) * per_metre, (cos * z - sin * x) * per_metre);
        let (first_u, first_v) = (u.floor(), v.floor());
        let (along_u, along_v) = (weights(u - first_u), weights(v - first_v));
        let side = CHOP_SIDE as i64;
        let at = |first: f64, i: usize| (first as i64 + i as i64 - 1).rem_euclid(side) as usize;
        let (mut value, mut by_u, mut by_v) = ([0.0; 6], [0.0; 3], [0.0; 3]);
        for j in 0..4 {
            let row = &points[at(first_v, j) * CHOP_SIDE..][..CHOP_SIDE];
            for i in 0..4 {
                let point = &row[at(first_u, i)];
                let weight = along_u[i].0 * along_v[j].0;
                (0..6).for_each(|n| value[n] += weight * f64::from(point[n]));
                let (du, dv) = (along_u[i].1 * along_v[j].0, along_u[i].0 * along_v[j].1);
                (0..3).for_each(|n| by_u[n] += du * f64::from(point[n]));
                (0..3).for_each(|n| by_v[n] += dv * f64::from(point[n]));
            }
        }
        let by_x = |n: usize| (cos * by_u[n] - sin * by_v[n]) * per_metre;
        let by_z = |n: usize| (sin * by_u[n] + cos * by_v[n]) * per_metre;
        p.height += value[0];
        p.x += value[1];
        p.z += value[2];
        p.height_dx += by_x(0);
        p.height_dz += by_z(0);
        p.squeeze_xx -= by_x(1);
        // Both are the same, but for what the curves round off.
        p.squeeze_xz -= 0.5 * (by_z(1) + by_x(2));
        p.squeeze_zz -= by_z(2);
        p.velocity.x += value[3];
        p.velocity.y += value[4];
        p.velocity.z += value[5];
    }
}

/// How much each of the four nearest points counts at `f` between the middle two, and how that changes.
fn weights(f: f64) -> [(f64, f64); 4] {
    let g = 1.0 - f;
    [
        (g * g * g / 6.0, -0.5 * g * g),
        ((4.0 + f * f * (3.0 * f - 6.0)) / 6.0, f * (1.5 * f - 2.0)),
        ((4.0 + g * g * (3.0 * g - 6.0)) / 6.0, -g * (1.5 * g - 2.0)),
        (f * f * f / 6.0, 0.5 * f * f),
    ]
}

/// The fast Fourier transform of Cooley and Tukey 1965, without scaling: along the rows, then along the columns.
fn transform(grid: &mut [Complex], twiddles: &[Complex]) {
    for _ in 0..2 {
        transpose(grid);
        transform_columns(grid, twiddles);
    }
}

fn transpose(grid: &mut [Complex]) {
    // In small squares, which fit the processor's fastest memory.
    const PART: usize = 8;
    for i in (0..CHOP_SIDE).step_by(PART) {
        for j in (0..=i).step_by(PART) {
            for a in i..i + PART {
                for b in j..(j + PART).min(a) {
                    grid.swap(a * CHOP_SIDE + b, b * CHOP_SIDE + a);
                }
            }
        }
    }
}

/// All columns at once: every step is one simple sum along two whole rows, which processors do several at a time.
fn transform_columns(grid: &mut [Complex], twiddles: &[Complex]) {
    let bits = CHOP_SIDE.ilog2();
    for i in 0..CHOP_SIDE {
        let j = i.reverse_bits() >> (usize::BITS - bits);
        if i < j {
            let (low, high) = grid.split_at_mut(j * CHOP_SIDE);
            low[i * CHOP_SIDE..][..CHOP_SIDE].swap_with_slice(&mut high[..CHOP_SIDE]);
        }
    }
    let mut half = 1;
    while half < CHOP_SIDE {
        for block in grid.chunks_exact_mut(2 * half * CHOP_SIDE) {
            let (low, high) = block.split_at_mut(half * CHOP_SIDE);
            let rows = low.chunks_exact_mut(CHOP_SIDE).zip(high.chunks_exact_mut(CHOP_SIDE));
            for ((a, b), &[c, s]) in rows.zip(twiddles.iter().step_by(CHOP_SIDE / (2 * half))) {
                add_and_subtract(a.try_into().unwrap(), b.try_into().unwrap(), c, s);
            }
        }
        half *= 2;
    }
}

fn add_and_subtract(a: &mut [Complex; CHOP_SIDE], b: &mut [Complex; CHOP_SIDE], c: f32, s: f32) {
    for i in 0..CHOP_SIDE {
        let turned = [b[i][0] * c - b[i][1] * s, b[i][0] * s + b[i][1] * c];
        b[i] = [a[i][0] - turned[0], a[i][1] - turned[1]];
        a[i] = [a[i][0] + turned[0], a[i][1] + turned[1]];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wind() -> WindSea {
        crate::SeaState::from_ron(include_str!("../../../scenarios/m2.sea.ron")).unwrap().wind.unwrap()
    }

    /// The transform and the curves against every wave added up by hand.
    #[test]
    fn tiles_hold_the_waves_they_were_made_of() {
        let chop = Chop::new(&wind());
        let [height, slope, squeeze] = chop.variances().map(f64::sqrt);
        let count: usize = chop.tiles.iter().map(|tile| tile.waves.len()).sum();
        println!("{count} waves; standard deviations: height {height:.3} m, slope {slope:.3}, squeeze {squeeze:.3}");
        let t = 1234.5;
        let points = chop.points(t);
        let mut worst = [0f64; 4];
        for n in 0..200 {
            let (x, z) = (f64::from(n) * 7.31 - 500.0, f64::from(n * n % 97) * 11.7 + 1e5);
            let mut got = Particle::default();
            chop.add_to(&mut got, &points, x, z);
            let mut p = Particle::default();
            for (tile, w) in chop.tiles.iter().flat_map(|tile| tile.waves.iter().map(move |w| (tile, w))) {
                // Whole numbers of waves to a tile, worked out exactly, because `f32` is too coarse this far out.
                let [i, j] = [w.at[0] % CHOP_SIDE, w.at[0] / CHOP_SIDE]
                    .map(|i| if i > CHOP_SIDE / 2 { i as f64 - CHOP_SIDE as f64 } else { i as f64 });
                let (sin, cos) = tile.turn;
                let (u, v) = (cos * x + sin * z, cos * z - sin * x);
                let angle = TAU * ((i * u + j * v) / tile.metres + w.phase) - w.omega * t;
                let (s, c) = angle.sin_cos();
                let [k, a, sideways] = [w.k, w.amplitude, w.sideways].map(f64::from);
                let [dx, dz] = w.direction.map(f64::from);
                p.height += a * s;
                p.x += sideways * dx * c;
                p.height_dz += a * k * dz * c;
                p.velocity.y -= a * w.omega * c;
            }
            let errors =
                [got.height - p.height, got.x - p.x, got.height_dz - p.height_dz, got.velocity.y - p.velocity.y];
            worst = std::array::from_fn(|i| worst[i].max(errors[i].abs()));
        }
        println!(
            "worst errors: height {:.4} m, sideways {:.4} m, slope {:.4}, rising {:.4} m/s",
            worst[0], worst[1], worst[2], worst[3]
        );
        assert!(worst[0] < 0.01 && worst[1] < 0.01 && worst[2] < 0.05 && worst[3] < 0.03);
    }

    #[test]
    #[ignore = "measures time"]
    fn how_long_a_moment_takes() {
        let chop = Chop::new(&wind());
        let start = std::time::Instant::now();
        (0..500).for_each(|i| drop(chop.points(f64::from(i))));
        println!("{:.2} ms", start.elapsed().as_secs_f64() * 2.0);
    }
}
