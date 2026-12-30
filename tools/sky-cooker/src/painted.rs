//! Skies made from nothing: sunlight on its way through air, and clouds that stand in it as real volumes. Slow, so that a
//! picture costs nothing later. The moon's light goes the same ways, see `night.rs`.
//!
//! The air follows Hillaire, "A Scalable and Production Ready Sky and Atmosphere Rendering Technique", 2020. The clouds'
//! shape follows Schneider, "The real-time volumetric cloudscapes of Horizon Zero Dawn", 2015, and the light that wanders
//! through them Wrenninge, "Oz: the great and volumetric", 2013.

use crate::{Scan, lum, paint};
use glam::{IVec3, Vec2, Vec3};
use serde::Deserialize;
use std::f32::consts::PI;

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Painted {
    /// How much of the sky heaped clouds cover, from 0 to 0.55. A closed lid needs other rules.
    cover: f32,
    /// Metres across the larger ones.
    size: f32,
    /// Metres up to their feet, and from there to the highest tops.
    base: f32,
    tall: f32,
    /// How much they gather in crowds and leave gaps, from 0 to about 2.
    crowds: f32,
    /// How deep the small billows cut, from 0 to 1.
    billows: f32,
    /// How softly their feet end, as a share of their height.
    feet: f32,
    /// How many thin high clouds, from 0 to 1.
    wisps: f32,
    /// Dust and salt in the air, 1 being a clear day.
    dust: f32,
    /// Another number, other clouds.
    seed: u32,
    /// A thick cloud hangs before the sun or the moon, as in a storm. Else none does.
    #[serde(default)]
    hides_sun: bool,
}

/// Kilometres from the middle of the earth to the ground, and to the end of the air.
const GROUND: f32 = 6360.0;
const SPACE: f32 = 6460.0;
/// What a kilometre of clean air at sea level scatters, and what ozone swallows. A screen's red is orange light, which ozone
/// swallows most of all. That is what makes dusk blue: with the usual numbers, for a much deeper red, it gets violet.
const AIR: Vec3 = Vec3::new(5.802e-3, 13.558e-3, 33.1e-3);
const OZONE: Vec3 = Vec3::new(2.0e-3, 1.7e-3, 0.09e-3);
const DUST: f32 = 3.996e-3;
const DUST_SWALLOWS: f32 = 0.444e-3;
/// The share of the light that sea sends back up.
const SEA: Vec3 = Vec3::new(0.06, 0.07, 0.08);
/// What a metre in the middle of a cloud scatters.
const DENSE: f32 = 0.045;
/// Kilometres up to thin high clouds.
const WISPS_UP: f32 = 8.0;
/// Shortest step through a cloud, metres.
const STEP: f32 = 16.0;

fn mix(a: f32, b: f32, part: f32) -> f32 {
    a + (b - a) * part
}

fn smoothstep(low: f32, high: f32, x: f32) -> f32 {
    let x = ((x - low) / (high - low)).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Henyey and Greenstein: how much light goes on in a direction whose cosine to the old one is `c`.
fn ahead(c: f32, g: f32) -> f32 {
    let d = 1.0 + g * g - 2.0 * g * c;
    (1.0 - g * g) / (4.0 * PI * d * d.sqrt())
}

/// Fills `all` on every processor, `wide` at a time.
pub(crate) fn fill<T: Send>(all: &mut [T], wide: usize, one: impl Fn(usize) -> T + Sync) {
    let next = std::sync::Mutex::new(all.chunks_mut(wide).enumerate());
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get()) {
            scope.spawn(|| {
                loop {
                    let Some((row, part)) = next.lock().expect("no thread fails").next() else { break };
                    part.iter_mut().enumerate().for_each(|(i, it)| *it = one(row * wide + i));
                }
            });
        }
    });
}

/// Repeats after `n` cells.
fn random(at: IVec3, seed: u32, n: i32) -> f32 {
    let IVec3 { x, y, z } = at.rem_euclid(IVec3::splat(n));
    let mut h = (x as u32).wrapping_mul(0x8da6_b343)
        ^ (y as u32).wrapping_mul(0xd816_3841)
        ^ (z as u32).wrapping_mul(0xcb1a_b31f)
        ^ seed.wrapping_mul(0x9e37_79b9);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    h ^= h >> 15;
    (h >> 8) as f32 / 16_777_216.0
}

fn eased(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

/// Round cells: 1 in their middle, 0 far from any.
fn cells(at: Vec3, n: i32, seed: u32) -> f32 {
    let at = at * n as f32;
    let cell = at.floor().as_ivec3();
    let mut nearest = f32::MAX;
    for i in 0..27 {
        let there = cell + IVec3::new(i % 3, i / 3 % 3, i / 9) - 1;
        let spot = Vec3::new(random(there, seed, n), random(there, seed + 1, n), random(there, seed + 2, n));
        nearest = nearest.min((there.as_vec3() + spot).distance_squared(at));
    }
    1.0 - nearest.sqrt().min(1.0)
}

fn heaps(at: Vec3, n: i32, seed: u32) -> f32 {
    0.625 * cells(at, n, seed) + 0.25 * cells(at, 2 * n, seed + 10) + 0.125 * cells(at, 4 * n, seed + 20)
}

/// Perlin's noise, about -1 to 1.
fn waves(at: Vec3, n: i32, seed: u32) -> f32 {
    let at = at * n as f32;
    let cell = at.floor();
    let part = at - cell;
    let corner = |i: i32| {
        let there = IVec3::new(i & 1, i >> 1 & 1, i >> 2);
        let from = part - there.as_vec3();
        let there = cell.as_ivec3() + there;
        let (turn, y) = (random(there, seed, n) * 2.0 * PI, random(there, seed + 7, n) * 2.0 - 1.0);
        let flat = (1.0 - y * y).sqrt();
        from.dot(Vec3::new(turn.cos() * flat, y, turn.sin() * flat))
    };
    let (x, y, z) = (eased(part.x), eased(part.y), eased(part.z));
    let row = |i: i32| mix(corner(i), corner(i + 1), x);
    mix(mix(row(0), row(2), y), mix(row(4), row(6), y), z)
}

/// Noise that repeats, worked out once.
struct Block {
    side: usize,
    dots: Vec<f32>,
}

impl Block {
    fn new(side: usize, one: impl Fn(Vec3) -> f32 + Sync) -> Self {
        let mut dots = vec![0.0; side * side * side];
        fill(&mut dots, side * side, |i| {
            let at = Vec3::new((i % side) as f32, (i / side % side) as f32, (i / side / side) as f32);
            one((at + 0.5) / side as f32)
        });
        Self { side, dots }
    }

    /// `at` counts in whole blocks.
    fn at(&self, at: Vec3) -> f32 {
        let at = (at - at.floor()) * self.side as f32;
        let low = at.floor();
        let part = at - low;
        let (x, y, z) = (low.x as usize, low.y as usize, low.z as usize);
        let last = self.side - 1;
        let row = |j: usize, k: usize| {
            let start = (((z + k) & last) * self.side + ((y + j) & last)) * self.side;
            mix(self.dots[start + (x & last)], self.dots[start + ((x + 1) & last)], part.x)
        };
        mix(mix(row(0, 0), row(1, 0), part.y), mix(row(0, 1), row(1, 1), part.y), part.z)
    }
}

/// A picture of numbers, read between its dots.
#[derive(Clone)]
struct Table {
    wide: usize,
    high: usize,
    dots: Vec<Vec3>,
}

impl Table {
    fn new(wide: usize, high: usize, one: impl Fn(f32, f32) -> Vec3 + Sync) -> Self {
        let mut dots = vec![Vec3::ZERO; wide * high];
        fill(&mut dots, wide, |i| one((i % wide) as f32 / (wide - 1) as f32, (i / wide) as f32 / (high - 1) as f32));
        Self { wide, high, dots }
    }

    fn at(&self, x: f32, y: f32) -> Vec3 {
        let (x, y) = (x.clamp(0.0, 1.0) * (self.wide - 1) as f32, y.clamp(0.0, 1.0) * (self.high - 1) as f32);
        let (i, j) = ((x as usize).min(self.wide - 2), (y as usize).min(self.high - 2));
        let row = |j: usize| self.dots[j * self.wide + i].lerp(self.dots[j * self.wide + i + 1], x - i as f32);
        row(j).lerp(row(j + 1), y - j as f32)
    }
}

/// Way to the sphere of radius `end` around the middle of the earth, from inside it. `up` is the cosine to straight up.
fn way_out(from: f32, up: f32, end: f32) -> f32 {
    -from * up + (from * from * (up * up - 1.0) + end * end).max(0.0).sqrt()
}

fn hits_ground(from: f32, up: f32) -> bool {
    up < 0.0 && from * from * (up * up - 1.0) + GROUND * GROUND >= 0.0
}

/// The cosine toward the horizon.
fn horizon(from: f32) -> f32 {
    -(1.0 - GROUND * GROUND / (from * from)).max(0.0).sqrt()
}

#[derive(Clone)]
pub(crate) struct Air {
    dust: f32,
    /// Toward the sun.
    pub sun: Vec3,
    /// What is left of light that came from outside the air.
    left: Table,
    /// Light that was scattered more than once.
    wandered: Table,
}

impl Air {
    pub fn new(dust: f32, sun: Vec3) -> Self {
        let mut air =
            Self { dust, sun, left: Table::new(2, 2, |_, _| Vec3::ONE), wandered: Table::new(2, 2, |_, _| Vec3::ZERO) };
        air.left = Table::new(256, 64, |x, y| {
            let from = (GROUND + y * y * (SPACE - GROUND)).max(GROUND + 0.001);
            let up = mix(horizon(from), 1.0, x * x);
            let far = way_out(from, up, SPACE);
            let sum = (0..60).map(|i| {
                let along = (i as f32 + 0.5) / 60.0 * far;
                air.swallows((from * from + along * along + 2.0 * from * up * along).sqrt() - GROUND)
            });
            (-sum.sum::<Vec3>() * far / 60.0).exp()
        });
        air.wandered =
            Table::new(32, 32, |x, y| air.wander(2.0 * x - 1.0, GROUND + 0.01 + y * (SPACE - GROUND - 0.02)));
        air
    }

    /// Of clean air and dust, for each kilometre at `height`.
    fn scatters(&self, height: f32) -> (f32, f32) {
        let height = height.max(0.0);
        ((-height / 8.0).exp(), DUST * self.dust * (-height / 1.2).exp())
    }

    fn swallows(&self, height: f32) -> Vec3 {
        let (clean, dust) = self.scatters(height);
        let ozone = (1.0 - (height - 25.0).abs() / 15.0).max(0.0);
        AIR * clean + dust * (1.0 + DUST_SWALLOWS / DUST) + OZONE * ozone
    }

    /// The color of the sun as seen from there. `up` is its cosine to straight up.
    fn sun_at(&self, from: f32, up: f32) -> Vec3 {
        let low = horizon(from);
        let x = ((up - low) / (1.0 - low)).clamp(0.0, 1.0).sqrt();
        let y = ((from - GROUND) / (SPACE - GROUND)).clamp(0.0, 1.0).sqrt();
        self.left.at(x, y) * smoothstep(low - 0.0047, low + 0.0047, up)
    }

    /// What lights clouds: the sun as it is up there, the sky above, and what comes from the sides and below.
    pub(crate) fn on_clouds(&self, like: &Painted) -> (Vec3, Vec3, Vec3) {
        let there = GROUND + (like.base + 0.6 * like.tall) / 1000.0;
        let mut above = Vec3::ZERO;
        for i in 0..256 {
            let (turn, up) = (2.0 * PI * ((i / 16) as f32 + 0.5) / 16.0, ((i % 16) as f32 + 0.5) / 16.0);
            let flat = (1.0 - up * up).sqrt();
            let way = Vec3::new(turn.cos() * flat, up, turn.sin() * flat);
            above += self.between(Vec3::Y * there, way, f32::MAX, 16).0 * 2.0 * PI / 256.0;
        }
        let sea = self.sun_on_sea() * self.sun.y.max(0.0) + above;
        (self.sun_at(there, self.sun.y), above, sea * SEA + above * 0.35)
    }

    pub(crate) fn sun_on_sea(&self) -> Vec3 {
        self.sun_at(GROUND + 0.001, self.sun.y)
    }

    /// Where thin high clouds are.
    pub(crate) fn sun_on_wisps(&self) -> Vec3 {
        self.sun_at(GROUND + WISPS_UP, self.sun.y)
    }

    /// The same air under another sun.
    pub(crate) fn under(&self, sun: Vec3) -> Self {
        Self { sun, ..self.clone() }
    }

    fn wander(&self, sun_up: f32, from: f32) -> Vec3 {
        const SIDE: usize = 8;
        let sun = Vec3::new((1.0 - sun_up * sun_up).max(0.0).sqrt(), sun_up, 0.0);
        let (mut second, mut passed_on) = (Vec3::ZERO, Vec3::ZERO);
        for i in 0..SIDE * SIDE {
            let turn = 2.0 * PI * ((i / SIDE) as f32 + 0.5) / SIDE as f32;
            let up = 1.0 - 2.0 * ((i % SIDE) as f32 + 0.5) / SIDE as f32;
            let flat = (1.0 - up * up).sqrt();
            let way = Vec3::new(turn.cos() * flat, up, turn.sin() * flat);
            let ground = hits_ground(from, up);
            let far = if ground {
                -from * up - (from * from * (up * up - 1.0) + GROUND * GROUND).max(0.0).sqrt()
            } else {
                way_out(from, up, SPACE)
            };
            let (mut left, step) = (Vec3::ONE, far / 20.0);
            for k in 0..20 {
                let at = Vec3::Y * from + way * ((k as f32 + 0.3) * step);
                let high = at.length();
                let (clean, dust) = self.scatters(high - GROUND);
                let sends = AIR * clean + dust;
                let swallows = self.swallows(high - GROUND);
                let passes = (-swallows * step).exp();
                let here = left * sends * (Vec3::ONE - passes) / swallows;
                second += here * self.sun_at(high, at.dot(sun) / high) / (4.0 * PI);
                passed_on += here;
                left *= passes;
            }
            if ground {
                let up = (Vec3::Y * from + way * far).normalize().dot(sun);
                second += left * self.sun_at(GROUND + 0.001, up) * SEA * up.max(0.0) / PI;
            }
        }
        let all = (SIDE * SIDE) as f32;
        second / all / (Vec3::ONE - passed_on / all)
    }

    /// What the first `far` kilometres send to the eye, and what they leave of the light from behind. A 1 is the sun's
    /// light outside the air. `from` is where the eye is, seen from the middle of the earth.
    fn between(&self, from: Vec3, way: Vec3, far: f32, steps: usize) -> (Vec3, Vec3) {
        let (air, dust, left) = self.apart(from, way, far, steps);
        (air + dust * dust_ahead(way.dot(self.sun)), left)
    }

    /// The same, but what dust sends straight on comes second, and still has to be multiplied by [`dust_ahead`]. Without
    /// that glow around the sun, the light changes little from one direction to the next.
    pub(crate) fn apart(&self, from: Vec3, way: Vec3, far: f32, steps: usize) -> (Vec3, Vec3, Vec3) {
        let high = from.length();
        let far = far.min(way_out(high, from.dot(way) / high, SPACE));
        let c = way.dot(self.sun);
        let clean_ahead = 3.0 / (16.0 * PI) * (1.0 + c * c);
        let (mut light, mut glow, mut left, mut was) = (Vec3::ZERO, Vec3::ZERO, Vec3::ONE, 0.0);
        for i in 0..steps {
            // Shorter steps near the eye.
            let to = far * ((i + 1) as f32 / steps as f32).powi(2);
            let step = to - was;
            let at = from + way * (was + 0.4 * step);
            was = to;
            let high = at.length();
            let (clean, dust) = self.scatters(high - GROUND);
            let swallows = self.swallows(high - GROUND);
            let passes = (-swallows * step).exp();
            let up = at.dot(self.sun) / high;
            let wandered = self.wandered.at(0.5 + 0.5 * up, (high - GROUND) / (SPACE - GROUND));
            let sun = self.sun_at(high, up);
            let share = left * (Vec3::ONE - passes) / swallows;
            light += share * (sun * AIR * clean * clean_ahead + wandered * (AIR * clean + dust));
            glow += share * sun * dust;
            left *= passes;
        }
        (light, glow, left)
    }
}

/// How much of its light dust sends in a direction whose cosine to the old one is `c`.
pub(crate) fn dust_ahead(c: f32) -> f32 {
    mix(ahead(c, 0.8), ahead(c, 0.5), 0.25)
}

/// The same for the ice of thin high clouds, brightened by what gets through on a second try.
pub(crate) fn ice_ahead(c: f32) -> f32 {
    mix(ahead(c, 0.75), ahead(c, 0.0), 0.45) * 1.6
}

/// So much noise is exceeded in none of the area, a tenth of it, and so on, as in `crates/eng-env/src/clouds.rs`.
const THICKER: [f32; 11] = [0.949, 0.695, 0.635, 0.588, 0.546, 0.506, 0.466, 0.423, 0.374, 0.310, 0.040];

/// A sky that is ready to be looked at.
pub(crate) struct Painter {
    like: Painted,
    pub air: Air,
    shape: Block,
    detail: Block,
    thinnest: f32,
    /// How far the heaped clouds were moved along x and z, metres.
    shift: Vec2,
    /// What lights the clouds: the sun as it is up there, the sky above, and what comes from the sides and below.
    pub sunlight: Vec3,
    pub above: Vec3,
    pub beside: Vec3,
}

/// The most suns that can be asked for at once.
pub(crate) const SUNS: usize = 18;

/// Heaped clouds in one direction. Every number still has to be multiplied by the light it is a share of.
#[derive(Clone, Copy, Default)]
pub(crate) struct Heaped {
    /// What they send on of each sun's light.
    pub suns: [f32; SUNS],
    /// The same for the light from above, and from the sides and below.
    pub above: f32,
    pub beside: f32,
    /// The share of what lies behind that still shows.
    pub through: f32,
    /// Metres.
    pub far: f32,
}

/// What clouds do to one direction.
#[derive(Clone, Default)]
pub(crate) struct Seen {
    /// From them and from the air before them.
    pub light: Vec3,
    /// The share of what lies behind that still shows.
    pub through: f32,
}

impl Painter {
    /// No cloud hangs before anything in `bare`.
    pub fn new(like: &Painted, sun: Vec3, bare: &[Vec3]) -> Self {
        let air = Air::new(like.dust, sun);
        let shape = Block::new(128, |at| {
            let (mut sum, mut share, mut n) = (0.0, 1.0, 4);
            for i in 0..5 {
                sum += share * waves(at, n, i * 31);
                (share, n) = (share / 2.0, n * 2);
            }
            let soft = (sum / 1.9375 * 1.6 + 0.5).clamp(0.0, 1.0);
            let round = heaps(at, 4, 100);
            let both = mix(round + soft * (1.0 - round), round, 0.35);
            let fine = 0.625 * heaps(at, 8, 200) + 0.25 * heaps(at, 14, 300) + 0.125 * heaps(at, 16, 400);
            ((both - fine + 1.0) / (2.0 - fine)).clamp(0.0, 1.0)
        });
        let detail = Block::new(64, |at| heaps(at, 4, 500));

        let i = ((like.cover * 10.0) as usize).min(9);
        let thinnest = mix(THICKER[i], THICKER[i + 1], like.cover * 10.0 - i as f32);
        let (sunlight, above, beside) = air.on_clouds(like);
        let shift = Vec2::ZERO;
        let mut painter = Self { like: like.clone(), air, shape, detail, thinnest, shift, sunlight, above, beside };
        painter.place_clouds(bare);
        painter
    }

    /// Smooth noise in the plane, from 0 to 1.
    fn plane(&self, at: Vec2, layer: u32) -> f32 {
        let low = at.floor();
        let part = at - low;
        let corner = |x: i32, z: i32| {
            random(IVec3::new(low.x as i32 + x, low.y as i32 + z, (layer + self.like.seed * 5) as i32), 77, 64)
        };
        let x = eased(part.x);
        mix(mix(corner(0, 0), corner(1, 0), x), mix(corner(0, 1), corner(1, 1), x), eased(part.y))
    }

    fn layers(&self, mut at: Vec2, first: u32, count: u32) -> f32 {
        let (mut sum, mut share, mut all) = (0.0, 0.5, 0.0);
        for i in 0..count {
            sum += share * self.plane(at, first + i);
            all += share;
            share *= 0.55;
            at = Vec2::new(1.62 * at.x + 1.18 * at.y, 1.62 * at.y - 1.18 * at.x);
        }
        sum / all
    }

    /// How much cloud there is, from 0 to 1. `at` is in metres and `height` above the round earth. `fine` adds the small
    /// billows, which only take away.
    fn cloud(&self, at: Vec3, height: f32, fine: bool) -> f32 {
        let like = &self.like;
        let up = (height - like.base) / like.tall;
        if up <= 0.0 || up >= 1.0 {
            return 0.0;
        }
        let distance = Vec2::new(at.x, at.z).length();
        let at = at + Vec3::new(self.shift.x, 0.0, self.shift.y);
        let place = Vec2::new(at.x, at.z);
        let mut layer = place / like.size;
        let mut thick = like.crowds * 0.16 * (self.plane(layer / 4.3 + Vec2::new(7.0, 3.0), 60) - 0.5);
        for (i, share) in [0.55, 0.3, 0.15].into_iter().enumerate() {
            thick += share * self.plane(layer, i as u32);
            layer = Vec2::new(2.0 * layer.x + layer.y, 2.0 * layer.y - layer.x);
        }
        let much = (thick - self.thinnest) / 0.16;
        if much <= -0.5 {
            return 0.0;
        }
        // Thick places grow tall. The feet are not quite level.
        let top = mix(0.18, 1.0, (much * 0.8 + 0.1).clamp(0.0, 1.0));
        let uneven = self.detail.at(Vec3::new(at.x / 2600.0, 0.3, at.z / 2600.0));
        let up = (up - 0.1 * (uneven - 0.3) - 0.02).max(0.0);
        let part = up / top;
        if part >= 1.0 {
            return 0.0;
        }
        let full = smoothstep(0.0, like.feet, part) * (1.0 - part).sqrt() * (much * 0.9 + 0.45).clamp(0.0, 1.0);
        let shape = self.shape.at(at / 3000.0 + Vec3::X * (up * 0.05));
        let mut deep = ((shape - 0.6) / 0.28).clamp(0.0, 1.0) - 1.0 + full * 1.15;
        if deep <= 0.0 {
            return 0.0;
        }
        let thin_feet = mix(0.3, 1.0, (part * 2.2).min(1.0));
        if !fine {
            return smoothstep(0.0, 0.22, deep) * thin_feet;
        }
        // Wisps at the feet, billows higher up.
        let billow = |at: Vec3| {
            let billow = ((self.detail.at(at) - 0.25) / 0.45).clamp(0.0, 1.0);
            mix(billow, 1.0 - billow, (part * 5.0).min(1.0))
        };
        let spot = at / 700.0 + Vec3::Y * (up * 0.1);
        let mut billows = billow(spot);
        // Crumbs, only where they can be seen.
        let near = 1.0 - smoothstep(5000.0, 14000.0, distance);
        if near > 0.0 {
            billows += (billow(spot * 3.7 + Vec3::new(0.3 + 0.12 * billows, 0.1, 0.7)) - 0.5) * 0.55 * near;
        }
        deep -= billows * like.billows * (1.0 - 0.8 * smoothstep(0.25, 0.8, deep));
        if deep <= 0.0 {
            return 0.0;
        }
        let lumps = mix(0.12, 1.0, (billows * 1.2).clamp(0.0, 1.0));
        smoothstep(0.0, 0.16, deep) * mix(lumps, 1.0, ((deep - 0.15) * 1.4).clamp(0.0, 1.0)) * thin_feet
    }

    /// How much cloud lies between a place and a light.
    fn hidden(&self, at: Vec3, toward: Vec3) -> f32 {
        let (mut sum, mut along, mut step) = (0.0, 0.0, 18.0);
        for i in 0..7 {
            let at = at + toward * (along + 0.5 * step);
            sum += self.cloud(at, height(at), i < 5) * step;
            along += step;
            step *= 1.9;
        }
        sum * DENSE
    }

    /// The heaped clouds in one direction, lit by each of `suns`.
    pub fn heaped(&self, way: Vec3, jitter: f32, suns: &[Vec3]) -> Heaped {
        let like = &self.like;
        let eye = Vec3::Y * 5.0;
        let from = GROUND * 1000.0 + eye.y;
        let start = way_out(from, way.y, GROUND * 1000.0 + like.base);
        let end = way_out(from, way.y, GROUND * 1000.0 + like.base + like.tall).min(start + 26_000.0);
        let mut seen = Heaped { through: 1.0, ..Default::default() };
        if start > 90_000.0 {
            return seen;
        }
        let step = ((end - start) / 128.0).min(STEP + start * 0.004).max(STEP);
        let is_cloud = |along: f32| {
            let at = eye + way * along;
            self.cloud(at, height(at), false) > 0.0
        };
        let (mut along, mut inside, mut empty) = (start + step * jitter, false, 0);
        for _ in 0..400 {
            if along >= end {
                break;
            }
            if !inside {
                if !is_cloud(along) {
                    along += 3.0 * step;
                    continue;
                }
                // Back to where it begins.
                let (mut low, mut high) = ((along - 3.0 * step).max(start), along);
                for _ in 0..3 {
                    let middle = 0.5 * (low + high);
                    *(if is_cloud(middle) { &mut high } else { &mut low }) = middle;
                }
                (inside, empty, along) = (true, 0, low + step * jitter);
                continue;
            }
            let at = eye + way * along;
            let high = height(at);
            let cloud = self.cloud(at, high, true);
            if cloud <= 0.0 {
                empty = if self.cloud(at, high, false) > 0.0 { 0 } else { empty + 1 };
                inside = empty <= 4;
                along += step;
                continue;
            }
            empty = 0;
            let swallows = cloud * DENSE;
            // Creases where little has gathered are dark, and so is a belly with much cloud above it.
            let edge = 1.0 - (-swallows * 90.0).exp() * 0.55;
            let above = self.cloud(at + Vec3::Y * 120.0, high + 120.0, false);
            let open = ((-above * DENSE * 130.0).exp() * 0.55 + 0.45)
                * mix(0.3, 1.1, 1.0 / (1.0 + 0.07 * self.hidden(at, Vec3::Y)));
            let up = ((high - like.base) / like.tall).clamp(0.0, 1.0);
            let passes = (-swallows * step).exp();
            let here = seen.through * (1.0 - passes);
            for (sum, sun) in seen.suns.iter_mut().zip(suns) {
                *sum += here * edge * self.sent_on(at, way.dot(*sun), *sun);
            }
            let open = here * open * 1.5 / (4.0 * PI);
            seen.above += open * (0.35 + 0.65 * up);
            seen.beside += open * 0.5 * (1.0 - up);
            seen.far += here * along;
            seen.through *= passes;
            if seen.through < 0.01 {
                seen.through = 0.0;
                break;
            }
            along += step;
        }
        seen.far /= (1.0 - seen.through).max(1e-4);
        seen
    }

    /// The share of a sun's light that a place in a cloud sends to the eye. `c` is the cosine between the two ways.
    fn sent_on(&self, at: Vec3, c: f32, sun: Vec3) -> f32 {
        // Light that lost its way a few times still gets through: ever weaker, wider and deeper.
        let hidden = self.hidden(at, sun);
        let (mut sum, mut share, mut depth, mut narrow) = (0.0, 1.0, 1.0, 1.0);
        for _ in 0..5 {
            sum += share * mix(ahead(c, 0.82 * narrow), ahead(c, -0.25 * narrow), 0.32) * f32::exp(-hidden * depth);
            share *= 0.55;
            depth *= 0.36;
            narrow *= 0.55;
        }
        sum
    }

    /// Metres to thin high clouds in a direction.
    pub fn wisps_far(way: Vec3) -> f32 {
        1000.0 * WISPS_UP / (way.y + 0.02)
    }

    /// How thick they are there.
    pub fn wisps_at(&self, way: Vec3) -> f32 {
        if self.like.wisps == 0.0 {
            return 0.0;
        }
        self.wisps(Vec2::new(way.x, way.z) * Self::wisps_far(way)) * smoothstep(0.0, 0.12, way.y)
    }

    /// Thin high clouds, combed and bent by the wind.
    fn wisps(&self, at: Vec2) -> f32 {
        let (sin, cos) = 0.6f32.sin_cos();
        let mut at = Vec2::new(at.x * cos + at.y * sin, at.y * cos - at.x * sin) / 1000.0;
        let bend = Vec2::new(self.layers(at / 6.0, 20, 3), self.layers(at / 6.0 + Vec2::new(9.0, 4.0), 24, 3)) - 0.5;
        at += bend * Vec2::new(5.0, 2.6);
        let fibres = self.layers(at / Vec2::new(8.0, 1.1), 30, 7);
        let ripples = self.layers(at / Vec2::new(2.2, 1.1), 40, 5);
        let wide = self.layers(at / Vec2::new(26.0, 18.0) + Vec2::new(3.0, 5.0), 50, 3);
        let from = 0.62 - 0.4 * self.like.wisps;
        smoothstep(from, from + 0.33, wide)
            * ((fibres * 0.7 + ripples * 0.3 - 0.36) * 2.7).clamp(0.0, 1.0)
            * mix(0.35, 1.0, ripples)
    }

    /// All clouds in one direction. `jitter` is another number from 0 to 1 for each dot.
    pub fn clouds(&self, way: Vec3, jitter: f32) -> Seen {
        let eye = eye();
        let mut seen = Seen { light: Vec3::ZERO, through: 1.0 };
        let much = self.wisps_at(way);
        if much > 0.0 {
            seen.through = (-0.55 * much).exp();
            let (before, left) = self.air.between(eye, way, Self::wisps_far(way) / 1000.0, 16);
            let light = self.air.sun_on_wisps() * ice_ahead(way.dot(self.air.sun)) + self.above * 0.08;
            seen.light = (light * left + before) * (1.0 - seen.through);
        }
        let heaped = self.heaped(way, 0.25 + 0.5 * jitter, &[self.air.sun]);
        if heaped.through < 1.0 {
            let Heaped { through, far, .. } = heaped;
            let light = self.sunlight * heaped.suns[0] + self.above * heaped.above + self.beside * heaped.beside;
            let (before, left) = self.air.between(eye, way, far / 1000.0, 20);
            seen.light = seen.light * through + light * left + before * (1.0 - through);
            seen.through *= through;
        }
        seen
    }

    /// Moves the heaped clouds until none hides the sun, or whatever else is in `bare`: a light that shines on everything
    /// from behind one looks wrong. Or until one does, if asked.
    fn place_clouds(&mut self, bare: &[Vec3]) {
        let around = |sun: &Vec3| {
            [Vec2::ZERO, Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y].map(|side| {
                (*sun + (Vec3::X * side.x + Vec3::X.cross(*sun) * side.y) * 1.5f32.to_radians()).normalize()
            })
        };
        let around: Vec<Vec3> = bare.iter().flat_map(around).collect();
        let hides = self.like.hides_sun;
        let fits = |painter: &Self| {
            around
                .iter()
                .map(|way| painter.heaped(*way, 0.5, &[]).through)
                .all(|left| if hides { left < 0.02 } else { left > 0.9 })
        };
        let found = (0..4000).find(|i| {
            self.shift.x = *i as f32 * 0.25 * self.like.size;
            fits(self)
        });
        if found.is_none() {
            self.shift.x = 0.0;
        }
    }

    fn color(&self, way: Vec3, jitter: f32) -> Vec3 {
        let up = Vec3::new(way.x, way.y.max(0.002), way.z).normalize();
        let clouds = self.clouds(up, jitter);
        let clear = self.air.between(eye(), up, f32::MAX, 40).0;
        // Its strength comes from the recipe. It only has to outshine everything else, clouds before it or not.
        let sun = self.air.sun_at(GROUND + 0.001, self.air.sun.y);
        let disc = if way.dot(self.air.sun) > 0.0065f32.cos() { sun / lum(sun) * 400.0 } else { Vec3::ZERO };
        clear * clouds.through + clouds.light + disc
    }
}

/// Where an eye on the ground is, in kilometres from the middle of the earth.
pub(crate) fn eye() -> Vec3 {
    Vec3::Y * (GROUND + 0.005)
}

/// Metres above the round earth.
fn height(at: Vec3) -> f32 {
    // As exact as f32 allows: the squares alone would lose metres.
    let up = at.y + (at.x * at.x + at.z * at.z) / (2.0 * GROUND * 1000.0);
    up.max(0.0)
}

impl Painted {
    pub fn check(&self) -> Result<(), String> {
        let good = (0.0..=0.55).contains(&self.cover) && self.size > 0.0 && self.tall > 0.0 && self.feet > 0.0;
        good.then_some(()).ok_or_else(|| "clouds need a cover from 0 to 0.55, a size, a height and feet".into())
    }

    /// The whole sky, with the sun in the middle at `elevation` in radians.
    pub fn scan(&self, elevation: f32) -> Scan {
        let painter = Painter::new(self, crate::sun_way(elevation), &[crate::sun_way(elevation)]);
        const WIDTH: usize = 4096;
        let pixels = paint(WIDTH, |way, jitter| painter.color(way, jitter));
        Scan { width: WIDTH, height: WIDTH / 2, pixels }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sky(cover: f32) -> Painted {
        Painted {
            cover,
            size: 2200.0,
            base: 900.0,
            tall: 1500.0,
            crowds: 0.0,
            billows: 0.42,
            feet: 0.08,
            wisps: 0.0,
            dust: 1.0,
            seed: 5,
            hides_sun: false,
        }
    }

    /// The colors of the sun that everyone knows, and a blue sky.
    #[test]
    fn low_suns_are_red_and_the_sky_is_blue() {
        let sun = |degrees: f32| {
            let air = Air::new(1.0, crate::sun_way(degrees.to_radians()));
            (air.sun_at(GROUND + 0.001, air.sun.y), air.between(Vec3::Y * (GROUND + 0.005), Vec3::Y, f32::MAX, 40).0)
        };
        let ((noon, sky), (evening, _)) = (sun(63.0), sun(5.0));
        println!("noon {noon}, its sky {sky}, evening {evening}");
        assert!(noon.x / noon.z < 1.4 && evening.x / evening.z > 4.0);
        assert!(sky.z > 1.8 * sky.x);
        // Clear noon air lets about three quarters of the light through.
        assert!((0.65..0.9).contains(&noon.y));
    }

    #[test]
    fn no_cloud_hides_the_sun_unless_asked() {
        for degrees in [19.0f32, 63.0] {
            let sun = crate::sun_way(degrees.to_radians());
            let painter = Painter::new(&sky(0.35), sun, &[sun]);
            println!("moved by {}", painter.shift);
            assert!(painter.heaped(sun, 0.5, &[]).through > 0.9);
            let painter = Painter::new(&Painted { hides_sun: true, ..sky(0.35) }, sun, &[sun]);
            assert!(painter.heaped(sun, 0.5, &[]).through < 0.02);
        }
    }

    #[test]
    fn more_cover_hides_more_sky() {
        let hidden = |cover: f32| {
            let painter = Painter::new(&sky(cover), crate::sun_way(0.33), &[crate::sun_way(0.33)]);
            (0..400)
                .map(|i| {
                    let (up, turn) = (0.2 + 0.75 * (i as f32 + 0.5) / 400.0, i as f32 * 2.4);
                    let flat = (1.0 - up * up).sqrt();
                    1.0 - painter.clouds(Vec3::new(flat * turn.cos(), up, flat * turn.sin()), 0.5).through
                })
                .sum::<f32>()
                / 400.0
        };
        let (none, some, most) = (hidden(0.0), hidden(0.2), hidden(0.5));
        println!("{none} {some} {most}");
        assert!(none < 0.1 && some > none + 0.05 && most > some + 0.15);
    }
}
