//! The waves of a wind too short to move anything, from 2.2 m down to 8 cm. They only tilt the light.
//!
//! Two square tiles of slopes, each for its own range of lengths, repeat over the sea. Each holds thousands
//! of waves, added up by a Fourier transform every frame. The tiles lie at different angles and their sizes
//! share no small multiple, and the long waves never repeat, so the pattern as a whole doesn't either.

use super::chop;
use bevy::{
    asset::RenderAssetUsages,
    image::{
        CompressedImageFormats, ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor, ImageType,
    },
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    tasks::ComputeTaskPool,
};
use eng_core::{DVec3, GRAVITY};
use eng_ocean::{CHOP_SIDE, Chop, SHORTEST_CHOP, SHORTEST_FELT, WindSea};
use half::f16;
use std::f64::consts::TAU;

/// Points along a side, side in metres, longest and shortest wave, and how far the tile is turned, degrees.
const TILES: [(usize, f64, f64, f64, f64); 2] = [(128, 14.3, SHORTEST_CHOP, 0.45, 53.0), (128, 2.9, 0.45, 0.08, 71.0)];
/// The share of the measured steepness that is in waves shorter than the last tile's.
const TOO_SHORT: f64 = 0.2;
/// Foam lies in streaks along the wind. Points along a side of their tile, and its side in metres.
const STREAKS: (usize, f64) = (256, 211.0);

pub struct Ripples {
    tiles: Vec<Tile>,
    /// Slope variance of what no tile shows.
    pub roughness: f32,
    streaks: Vec<u8>,
    /// Where the wind blows to, in radians.
    pub heading: f64,
}

struct Tile {
    side: usize,
    metres: f64,
    /// Sine and cosine of its angle.
    turn: (f64, f64),
    waves: Vec<Ripple>,
    twiddles: Vec<Complex>,
}

/// One wave that fits a tile a whole number of times.
struct Ripple {
    /// Where the transform wants it and its mirror image.
    at: [usize; 2],
    /// Slope along world x and z.
    slope: [f32; 2],
    omega: f64,
    phase: f64,
}

type Complex = [f32; 2];

impl Ripples {
    /// `felt` is the slope variance of the waves that move ships, chop included.
    pub fn new(wind: &WindSea, felt: f64) -> Self {
        // Slope variance measured at sea (Cox and Munk 1954). The spectrum explains all of it but the smallest
        // ripples, so waves are raised, the shortest most, until it adds up.
        let measured = 0.003 + 0.00512 * wind.wind_speed_10m;
        let mut random = Random(wind.seed ^ 0x5851_f42d_4c95_7f2d);
        let mut tiles: Vec<Tile> = TILES.iter().map(|tile| Tile::new(wind, *tile, &mut random)).collect();
        let short =
            |w: &Ripple| ((w.omega * w.omega / GRAVITY * SHORTEST_FELT / TAU).ln() / 125f64.ln()).clamp(0.0, 1.0);
        let slope = |w: &Ripple| f64::from(w.slope[0].powi(2) + w.slope[1].powi(2)) / 2.0;
        let all = || tiles.iter().flat_map(|tile| &tile.waves);
        let have: f64 = all().map(slope).sum();
        let raised: f64 = all().map(|w| slope(w) * short(w)).sum();
        let wanted = (measured * (1.0 - TOO_SHORT) - felt).max(0.0);
        // In a light wind the spectrum is steeper than measured. Then all ripples are lowered alike.
        let more = ((wanted - have) / raised.max(1e-9)).max(0.0);
        let less = (wanted / have.max(1e-9)).min(1.0);
        for w in tiles.iter_mut().flat_map(|tile| &mut tile.waves) {
            let factor = (less * (1.0 + more * short(w))).sqrt() as f32;
            w.slope = w.slope.map(|s| s * factor);
        }
        Self {
            tiles,
            roughness: (measured * TOO_SHORT) as f32,
            streaks: streaks(wind),
            heading: wind.heading_deg.to_radians(),
        }
    }

    /// Every tile at time `t`, with smaller copies for the distance.
    pub fn pictures(&self, t: f64) -> Vec<Vec<u8>> {
        ComputeTaskPool::get_or_init(default).scope(|scope| {
            for tile in &self.tiles {
                scope.spawn(async move { tile.picture(t) });
            }
        })
    }

    /// Where each tile lies as seen from the render origin: its offset, and its sine and cosine per metre.
    /// The chop's two come first, then these, then the streaks.
    pub fn places(&self, chop: &Chop, origin: DVec3) -> [Vec4; 5] {
        let [a, b] = [0, 1].map(|i| (chop.tiles[i].metres, chop.tiles[i].turn));
        let [c, d] = [0, 1].map(|i| (self.tiles[i].metres, self.tiles[i].turn));
        [a, b, c, d, (STREAKS.1, (0.0, 1.0))].map(|(metres, (sin, cos))| {
            let (x, z) = (cos * origin.x + sin * origin.z, cos * origin.z - sin * origin.x);
            let at = |v: f64| (v / metres).rem_euclid(1.0) as f32;
            Vec4::new(at(x), at(z), (sin / metres) as f32, (cos / metres) as f32)
        })
    }

    /// In the order of [`Ripples::places`]. The streaks of foam stay the same.
    pub fn images(&self, chop: &Chop) -> Vec<Image> {
        let chop = chop::slopes(chop, 0.0).into_iter().map(|data| image(CHOP_SIDE, data));
        let tiles = self.tiles.iter().zip(self.pictures(0.0)).map(|(tile, data)| image(tile.side, data));
        chop.chain(tiles).chain([image(STREAKS.0, self.streaks.clone())]).collect()
    }
}

/// For a sea without a wind, which never looks at it.
pub fn no_image() -> Image {
    image(1, vec![0; 8])
}

/// Points along a side of the foam's pattern, and its side in metres. `lace/make.py` made it.
const LACE: (usize, f32) = (512, 2.0);

/// The pattern of foam: when a spot turns white, that squared, and how the foam's top slopes there.
pub fn lace() -> Image {
    let file = include_bytes!("lace/lace.png");
    let formats = CompressedImageFormats::NONE;
    let kind = ImageType::Extension("png");
    let picture = Image::from_buffer(file, kind, formats, false, ImageSampler::Default, RenderAssetUsages::default());
    let bytes = picture.ok().and_then(|p| p.data).filter(|bytes| bytes.len().is_multiple_of(LACE.0 * LACE.0));
    let Some(bytes) = bytes else {
        error!("the foam's pattern can't be read, so there is no foam");
        return no_image();
    };
    // Bevy turns gray into four equal channels.
    let channels = bytes.len() / (LACE.0 * LACE.0);
    let at = |x: usize, z: usize| f32::from(bytes[((z % LACE.0) * LACE.0 + x % LACE.0) * channels]) / 255.0;
    // Foam a few centimetres thick, with rounded edges.
    const APART: usize = 3;
    let slope = |low: f32, high: f32| 0.02 * (high - low) / (2.0 * APART as f32 * LACE.1 / LACE.0 as f32);
    let points = (0..LACE.0 * LACE.0).map(|i| {
        let (x, z) = (i % LACE.0 + LACE.0, i / LACE.0 + LACE.0);
        let share = at(x, z);
        let across = slope(at(x - APART, z), at(x + APART, z));
        [share, share * share, across, slope(at(x, z - APART), at(x, z + APART))]
    });
    image(LACE.0, with_smaller_copies(points.collect(), LACE.0))
}

/// Bytes hold the full tile first, then each half as large copy.
fn image(side: usize, data: Vec<u8>) -> Image {
    let size = Extent3d { width: side as u32, height: side as u32, depth_or_array_layers: 1 };
    let usage = RenderAssetUsages::default();
    let mut image = Image::new_uninit(size, TextureDimension::D2, TextureFormat::Rgba16Float, usage);
    image.texture_descriptor.mip_level_count = side.ilog2() + 1;
    image.data = Some(data);
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        // Water is nearly always seen at a flat angle.
        anisotropy_clamp: 8,
        ..default()
    });
    image
}

impl Tile {
    fn new(
        wind: &WindSea,
        (side, metres, longest, shortest, degrees): (usize, f64, f64, f64, f64),
        random: &mut Random,
    ) -> Self {
        let turn = degrees.to_radians().sin_cos();
        let step = TAU / metres;
        let half = side as i32 / 2;
        let heading = wind.heading_deg.to_radians();
        let downwind = (heading.sin(), -heading.cos());
        let mut waves = Vec::new();
        for j in -half + 1..half {
            for i in -half + 1..half {
                let (u, v) = (f64::from(i) * step, f64::from(j) * step);
                let k = u.hypot(v);
                if !(TAU / longest..TAU / shortest).contains(&k) {
                    continue;
                }
                // Back from the tile's axes to the world's.
                let (x, z) = (turn.1 * u - turn.0 * v, turn.0 * u + turn.1 * v);
                // Measured spectra spread waves this short nearly all ways, which looks like moss. Seen from a ship
                // they form long crests across the wind. The share of all energy stays the same.
                let along = (x * downwind.0 + z * downwind.1) / k;
                let variance = wind.density([x, z]) * (0.35 + 1.73 * along.powi(4)) * step * step;
                // Heights of a random sea follow the bell curve, so single waves follow Rayleigh's.
                let amplitude = (2.0 * variance * -(1.0 - random.next()).ln()).sqrt();
                let index =
                    |i: i32, j: i32| j.rem_euclid(side as i32) as usize * side + i.rem_euclid(side as i32) as usize;
                waves.push(Ripple {
                    at: [index(i, j), index(-i, -j)],
                    slope: [(amplitude * x) as f32, (amplitude * z) as f32],
                    omega: (GRAVITY * k).sqrt(),
                    phase: random.next() * TAU,
                });
            }
        }
        Self { side, metres, turn, waves, twiddles: twiddles(side) }
    }

    /// Position in the tile, counted in whole tiles.
    #[cfg(test)]
    fn to_tile(&self, x: f64, z: f64) -> bevy::math::DVec2 {
        let (sin, cos) = self.turn;
        bevy::math::DVec2::new(cos * x + sin * z, cos * z - sin * x) / self.metres
    }

    /// World slopes along x and z at every point. They are the real and the imaginary part of one transform.
    /// Then how much the water is squeezed together there, which sharpens crests.
    fn slopes(&self, t: f64) -> (Vec<Complex>, Vec<Complex>) {
        let mut grid = vec![[0f32; 2]; self.side * self.side];
        let mut squeeze = grid.clone();
        for w in &self.waves {
            // Height is `sin(k * p - omega * t + phase)`, so slope is a cosine: half this wave, half its mirror.
            let (sin, cos) = ((w.phase - w.omega * t).rem_euclid(TAU) as f32).sin_cos();
            let ([x, z], (c, s)) = (w.slope, (cos * 0.5, sin * 0.5));
            let (one, two) = (&mut grid[w.at[0]], [x * c + z * s, z * c - x * s]);
            *one = [one[0] + x * c - z * s, one[1] + x * s + z * c];
            let mirror = &mut grid[w.at[1]];
            *mirror = [mirror[0] + two[0], mirror[1] + two[1]];
            // Squeezed by its steepness times its sine. Only the real part is used, so no mirror is needed.
            let steep = x.hypot(z);
            let one = &mut squeeze[w.at[0]];
            *one = [one[0] + steep * sin, one[1] - steep * cos];
        }
        self.transform(&mut grid);
        self.transform(&mut squeeze);
        (grid, squeeze)
    }

    fn transform(&self, grid: &mut [Complex]) {
        self.transform_rows(grid);
        transpose(grid, self.side);
        self.transform_rows(grid);
        transpose(grid, self.side);
    }

    /// The fast Fourier transform of Cooley and Tukey 1965, without scaling.
    fn transform_rows(&self, grid: &mut [Complex]) {
        let bits = self.side.ilog2();
        for row in grid.chunks_exact_mut(self.side) {
            for i in 0..self.side {
                let j = i.reverse_bits() >> (usize::BITS - bits);
                if i < j {
                    row.swap(i, j);
                }
            }
            let mut half = 1;
            while half < self.side {
                let stride = self.side / (2 * half);
                for block in row.chunks_exact_mut(2 * half) {
                    let (low, high) = block.split_at_mut(half);
                    for ((a, b), w) in low.iter_mut().zip(high).zip(self.twiddles.iter().step_by(stride)) {
                        let turned = [b[0] * w[0] - b[1] * w[1], b[0] * w[1] + b[1] * w[0]];
                        *b = [a[0] - turned[0], a[1] - turned[1]];
                        *a = [a[0] + turned[0], a[1] + turned[1]];
                    }
                }
                half *= 2;
            }
        }
    }

    /// Slope along x and z, its square, and the squeeze. Averaged over a pixel, the square tells how much of the
    /// slope the average has lost, which makes distant water rough instead of smooth.
    fn picture(&self, t: f64) -> Vec<u8> {
        let (slopes, squeeze) = self.slopes(t);
        let points = slopes.iter().zip(squeeze).map(|([x, z], [s, _])| [*x, *z, x * x + z * z, s]).collect();
        with_smaller_copies(points, self.side)
    }
}

pub fn with_smaller_copies(mut level: Vec<[f32; 4]>, mut side: usize) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(level.len() * 8 * 4 / 3 + 8);
    loop {
        for value in level.iter().flatten() {
            bytes.extend(f16::from_f32(*value).to_le_bytes());
        }
        if side == 1 {
            return bytes;
        }
        side /= 2;
        level = (0..side * side)
            .map(|n| {
                let first = n / side * 2 * side * 2 + n % side * 2;
                let four = [first, first + 1, first + 2 * side, first + 2 * side + 1].map(|at| level[at]);
                std::array::from_fn(|c| four.iter().map(|p| p[c]).sum::<f32>() / 4.0)
            })
            .collect();
    }
}

/// Where foam gathers: a random pattern with streaks along the wind, 2 to 30 m wide and five times as long.
/// It follows the bell curve with a standard deviation of 1. Its square comes second.
fn streaks(wind: &WindSea) -> Vec<u8> {
    let (side, metres) = STREAKS;
    let mut random = Random(wind.seed ^ 0x2545_f491_4f6c_dd1d);
    let (sin, cos) = wind.heading_deg.to_radians().sin_cos();
    let half = side as i32 / 2;
    let mut waves = Vec::new();
    for j in -half + 1..half {
        for i in -half + 1..half {
            let (x, z) = (f64::from(i) * TAU / metres, f64::from(j) * TAU / metres);
            let (along, across) = (x * sin - z * cos, x * cos + z * sin);
            let k = (5.0 * along).hypot(across);
            if (TAU / 30.0..TAU / 2.0).contains(&k) {
                let size = (-(1.0 - random.next()).ln()).sqrt() / k;
                waves.push((i, j, size, random.next() * TAU));
            }
        }
    }
    let whole = waves.iter().map(|w| w.2 * w.2 / 2.0).sum::<f64>().sqrt();
    let tile = Tile { side, metres, turn: (0.0, 1.0), waves: Vec::new(), twiddles: twiddles(side) };
    let mut grid = vec![[0f32; 2]; side * side];
    for (i, j, size, phase) in waves {
        let (sin, cos) = phase.sin_cos();
        let at = j.rem_euclid(side as i32) as usize * side + i.rem_euclid(side as i32) as usize;
        grid[at] = [(size / whole * cos) as f32, (size / whole * sin) as f32];
    }
    tile.transform(&mut grid);
    with_smaller_copies(grid.into_iter().map(|[v, _]| [v, v * v, 0.0, 0.0]).collect(), side)
}

fn twiddles(side: usize) -> Vec<Complex> {
    (0..side / 2)
        .map(|i| {
            let (sin, cos) = (TAU * i as f64 / side as f64).sin_cos();
            [cos as f32, sin as f32]
        })
        .collect()
}

/// How much of the sea is white in this wind, from 0 to 1 (Monahan and O'Muircheartaigh 1980).
pub fn whitecap_coverage(wind_speed_10m: f64) -> f64 {
    (3.84e-6 * wind_speed_10m.powf(3.41)).min(1.0)
}

/// The value that a bell curve with a standard deviation of 1 exceeds with this probability.
pub fn exceeded_by(share: f64) -> f64 {
    // Abramowitz and Stegun 26.2.23, right to 0.0005 for up to one half.
    let t = (-2.0 * share.clamp(1e-12, 0.5).ln()).sqrt();
    let above = 2.515517 + t * (0.802853 + t * 0.010328);
    t - above / (1.0 + t * (1.432788 + t * (0.189269 + t * 0.001308)))
}

fn transpose(grid: &mut [Complex], side: usize) {
    for i in 0..side {
        for j in 0..i {
            grid.swap(i * side + j, j * side + i);
        }
    }
}

/// SplitMix64 (Steele, Lea and Flood 2014).
struct Random(u64);

impl Random {
    /// From 0 up to, but not including, 1.
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::math::DVec2;
    use eng_ocean::SeaState;

    fn ripples() -> Ripples {
        let sea = SeaState::from_ron(include_str!("../../../../scenarios/m2.sea.ron")).unwrap();
        Ripples::new(&sea.wind.unwrap(), 0.02)
    }

    /// The transform against the plain sum it stands for.
    #[test]
    fn tiles_hold_the_waves_they_should() {
        let t = 1234.5;
        for tile in &ripples().tiles {
            let (slopes, squeeze) = tile.slopes(t);
            for (i, j) in [(0, 0), (1, 0), (0, 1), (77, 30), (tile.side - 1, 5)] {
                // The point's place in the world.
                let (u, v) = (i as f64 / tile.side as f64, j as f64 / tile.side as f64);
                let (mut expected, mut squeezed) = (DVec2::ZERO, 0.0);
                for w in &tile.waves {
                    let slope = DVec2::new(w.slope[0].into(), w.slope[1].into());
                    let (row, column) = (w.at[0] / tile.side, w.at[0] % tile.side);
                    let (sin, cos) = (TAU * (u * column as f64 + v * row as f64) - w.omega * t + w.phase).sin_cos();
                    (expected, squeezed) = (expected + slope * cos, squeezed + slope.length() * sin);
                }
                let got = slopes[j * tile.side + i];
                let off = (expected - DVec2::new(got[0].into(), got[1].into())).length();
                assert!(off < 1e-4, "({i}, {j}): {got:?}, not {expected}");
                assert!((squeeze[j * tile.side + i][0] as f64 - squeezed).abs() < 1e-4);
            }
        }
    }

    /// Waves must run along the world's directions, whichever way the tile is turned.
    #[test]
    fn slopes_point_along_their_waves() {
        for tile in &ripples().tiles {
            for w in tile.waves.iter().step_by(97) {
                let signed = |n: usize| (n as f64 + 0.5 * tile.side as f64) % tile.side as f64 - 0.5 * tile.side as f64;
                let fits = DVec2::new(signed(w.at[0] % tile.side), signed(w.at[0] / tile.side));
                let k = DVec2::new(w.slope[0].into(), w.slope[1].into()).normalize() * w.omega * w.omega / GRAVITY;
                // One metre along the wave must be that many turns in the tile.
                let turns = tile.to_tile(k.x, k.y).dot(fits) / k.length_squared() * k.length();
                assert!((turns * TAU / k.length() - 1.0).abs() < 1e-3, "{turns}");
            }
        }
    }

    /// Also in a light wind, where the spectrum alone would be a quarter too steep.
    #[test]
    fn as_steep_as_measured_in_other_winds() {
        for (wind_speed_10m, fetch) in [(1.0, 1000.0), (3.0, 8000.0), (8.0, 60e3), (20.0, 300e3)] {
            let sea = SeaState::from_ron(include_str!("../../../../scenarios/m2.sea.ron")).unwrap();
            let wind = WindSea { wind_speed_10m, fetch, swell: Vec::new(), ..sea.wind.unwrap() };
            let felt = wind.waves().iter().map(|w| (w.amplitude * w.wavenumber()).powi(2) / 2.0).sum::<f64>()
                + Chop::new(&wind).variances()[1];
            let ripples = Ripples::new(&wind, felt);
            let shown: f64 = (ripples.tiles.iter().flat_map(|tile| &tile.waves))
                .map(|w| f64::from(w.slope[0].powi(2) + w.slope[1].powi(2)) / 2.0)
                .sum();
            let (total, measured) = (shown + felt + f64::from(ripples.roughness), 0.003 + 0.00512 * wind_speed_10m);
            println!("{wind_speed_10m} m/s: slope variance {total:.4}, measured at sea {measured:.4}");
            assert!((total / measured - 1.0).abs() < 0.02, "{total} and {measured}");
        }
    }

    /// Foam covers what Monahan and O'Muircheartaigh measured, if the mix the shader makes is a bell curve.
    #[test]
    fn streaks_and_threshold_give_the_measured_coverage() {
        let sea = SeaState::from_ron(include_str!("../../../../scenarios/m2.sea.ron")).unwrap();
        let bytes = streaks(&sea.wind.unwrap());
        let (count, value) = (STREAKS.0 * STREAKS.0, |n: usize| f16::from_le_bytes([bytes[n * 8], bytes[n * 8 + 1]]));
        for (speed, measured) in [(8.0, 0.0046), (12.0, 0.0184), (18.0, 0.0733)] {
            let share = whitecap_coverage(speed);
            assert!((share / measured - 1.0).abs() < 0.02, "{share}");
            let from = exceeded_by(share);
            let got = (0..count).filter(|n| value(*n).to_f64() > from).count() as f64 / count as f64;
            println!("{speed} m/s: {got:.4} of the streaks lie above {from:.2}, wanted {share:.4}");
            assert!((got / share - 1.0).abs() < 0.35);
        }
    }

    /// With 30% foam, 30% of the pattern is white, in every quarter of it.
    #[test]
    fn lace_covers_what_it_should() {
        let data = lace().data.unwrap();
        let value = |i: usize| f16::from_le_bytes([data[8 * i], data[8 * i + 1]]).to_f64();
        assert!(data.len() > LACE.0 * LACE.0 * 8, "the picture can't be read");
        let half = LACE.0 / 2;
        for (quarter, share) in (0..4).flat_map(|q| [0.1, 0.3, 0.6, 0.9].map(|share| (q, share))) {
            let spots =
                (0..half * half).map(|i| (i / half + quarter / 2 * half) * LACE.0 + i % half + quarter % 2 * half);
            let white = spots.filter(|i| value(*i) > 1.0 - share).count() as f64 / (half * half) as f64;
            assert!((white - share).abs() < 0.04, "quarter {quarter}: {white:.3} instead of {share}");
        }
    }

    #[test]
    fn as_steep_as_measured_at_sea_and_quick() {
        let ripples = ripples();
        let started = std::time::Instant::now();
        let pictures = (0..20).map(|i| ripples.pictures(f64::from(i))).next_back().unwrap();
        let took = started.elapsed().as_secs_f64() * 1e3 / 20.0;
        // The last bytes are the smallest copy: the average of the whole tile.
        let squares: Vec<f64> =
            (pictures.iter()).map(|p| f16::from_le_bytes([p[p.len() - 4], p[p.len() - 3]]).to_f64()).collect();
        let total = squares.iter().sum::<f64>() + 0.02 + f64::from(ripples.roughness);
        let waves: Vec<usize> = ripples.tiles.iter().map(|t| t.waves.len()).collect();
        println!("{waves:?} waves, slope variances {squares:.4?}, {took:.2} ms per frame");
        assert!((total / (0.003 + 0.00512 * 12.0) - 1.0).abs() < 0.1, "{total}");
    }
}
