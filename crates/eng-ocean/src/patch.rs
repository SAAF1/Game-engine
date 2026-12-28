//! The patch: what a picture lays over the open sea round one place. How much the level is changed, and how thick the
//! foam lies.
//!
//! It is a grid over the sea at rest, so foam moves with the water and a crest runs on under it. All of it comes from
//! [`Change`]s. Nothing here makes foam.
//!
//! **The level** changes by [`Ring`]s. Water that is missing or too much rides on with its crest and widens into a
//! ring that always holds the same amount, so it gets lower by itself until nobody can see it (the idea is that of the
//! wave particles of Yuksel, House and Keyser 2007). It is never faded out.
//!
//! **Foam** is of two kinds, as measured on real whitecaps (Monahan's stages A and B): thick froth that rises and falls
//! in within seconds, and the thin raft that it leaves behind, which the wind draws out.

use crate::breaking::Change;

/// Squares along each side.
pub const SIDE: usize = 256;
/// Metres along a square.
pub const SQUARE: f64 = 0.6;
/// The grid repeats after this many metres.
pub const WIDE: f64 = SIDE as f64 * SQUARE;
/// Seconds after which 1/e is left.
pub const FROTH_LASTS: f64 = 2.5;
pub const FOAM_LASTS: f64 = 9.0;
/// Share of a lump's air that stays as thin foam once the froth is gone.
const STAYS: f64 = 0.25;
/// Half the width of a dent when it is torn, metres. Less than two squares would be ragged.
const NARROW: f64 = 1.6;
/// How fast rings widen, m/s: that of waves four times as long as a dent is wide. Long ones of them outrun short ones,
/// so the ring itself gets wider by a third of that.
const WIDENS: f64 = 2.8;
/// Metres. A ring lower than this is no longer drawn.
const TOO_LOW: f64 = 0.007;
/// Seconds that landed water takes to lose most of its lead over the water it fell into.
const MIXES: f64 = 0.5;

/// At one square, in metres: water above (or below) the waves, air in froth, and air in thin foam.
pub type Laid = [f32; 3];

/// Water that is missing (less than 0) or too much, on its way out.
#[derive(Clone, Copy, Debug)]
struct Ring {
    born: f64,
    middle: [f64; 2],
    /// From the middle to the end of the line that it began as.
    half: [f64; 2],
    /// How fast it moves over the water at rest, and for how many seconds, or without end.
    speed: [f64; 2],
    lasts: f64,
    amount: f64,
}

impl Ring {
    /// Where it is, how far from its line its highest part has got, and how wide it is to each side of that.
    fn at(&self, time: f64) -> ([f64; 2], f64, f64) {
        let age = (time - self.born).max(0.0);
        let rode = if self.lasts.is_finite() { self.lasts * (1.0 - libm::exp(-age / self.lasts)) } else { age };
        let middle = std::array::from_fn(|i| self.middle[i] + self.speed[i] * rode);
        (middle, WIDENS * age, NARROW + WIDENS / 3.0 * age)
    }

    /// About how high it is.
    fn height(&self, time: f64) -> f64 {
        let (_, far, wide) = self.at(time);
        let line = 4.0 * self.half[0].hypot(self.half[1]);
        // Before it opens in the middle it is a mound along a line.
        let area = (line * wide.min(far.max(0.5 * wide))) + std::f64::consts::TAU * far.max(0.4 * wide) * wide;
        self.amount.abs() / area
    }
}

/// See above. Which square is which follows from the place alone, so nothing moves when the middle does.
#[derive(Clone, Debug)]
pub struct Patch {
    squares: Vec<Laid>,
    rings: Vec<Ring>,
    highest: f32,
    /// Number of the first square along x and z.
    first: [i64; 2],
    time: f64,
}

/// Soft, uneven foam: half its length along `way`, half its width across.
struct Blot {
    middle: [f64; 2],
    way: [f64; 2],
    half: [f64; 2],
    seed: u32,
}

impl Patch {
    pub fn new(middle: [f64; 2], time: f64) -> Self {
        Self { squares: vec![[0.0; 3]; SIDE * SIDE], rings: Vec::new(), highest: 0.0, first: Self::first(middle), time }
    }

    fn first(middle: [f64; 2]) -> [i64; 2] {
        middle.map(|m| (m / SQUARE).floor() as i64 - SIDE as i64 / 2)
    }

    fn index(square: [i64; 2]) -> usize {
        let [x, z] = square.map(|n| n.rem_euclid(SIDE as i64) as usize);
        z * SIDE + x
    }

    /// Follows the eye. What comes into reach is empty.
    pub fn follow(&mut self, middle: [f64; 2]) {
        let (before, now) = (self.first, Self::first(middle));
        self.first = now;
        let side = SIDE as i64;
        for axis in [0, 1] {
            let gone = (now[axis] - before[axis]).clamp(-side, side);
            // Numbers of the rows that are new.
            let new = if gone > 0 { now[axis] + side - gone..now[axis] + side } else { now[axis]..now[axis] - gone };
            for n in new {
                for m in 0..side {
                    self.squares[Self::index(if axis == 0 { [n, m] } else { [m, n] })] = [0.0; 3];
                }
            }
        }
    }

    /// Goes on to `time`: foam gets thinner, rings wider.
    pub fn go_on(&mut self, time: f64) {
        let passed = (time - self.time).max(0.0);
        self.time = time;
        let left = [FROTH_LASTS, FOAM_LASTS].map(|lasts| libm::exp(-passed / lasts) as f32);
        for square in &mut self.squares {
            *square = [0.0, square[1] * left[0], square[2] * left[1]];
        }
        let mut rings = std::mem::take(&mut self.rings);
        rings.retain(|ring| ring.height(time) > TOO_LOW);
        for ring in &rings {
            self.raise(ring);
        }
        self.rings = rings;
        self.highest = self.squares.iter().map(|s| s[0].abs() + s[1] + s[2]).fold(0.0, f32::max);
    }

    /// Lays what happened onto it, before the next [`Self::go_on`]. `wind` is where the wind blows, m/s: it draws thin
    /// foam out into streaks.
    pub fn add(&mut self, change: &Change, wind: [f64; 2]) {
        match change {
            Change::Tore { rests, lump } => self.rings.push(Ring {
                born: lump.born,
                middle: *rests,
                half: [lump.reach.x, lump.reach.z],
                speed: [lump.speed.x, lump.speed.z],
                lasts: f64::INFINITY,
                amount: -lump.amount,
            }),
            Change::Landed { rests, landed, at } => {
                let speed = landed.speed.x.hypot(landed.speed.z).max(0.1);
                let way = [landed.speed.x / speed, landed.speed.z / speed];
                let seed = (rests[0] * 73.0) as i64 as u32 ^ ((rests[1] * 179.0) as i64 as u32).rotate_left(16);
                let size = libm::cbrt(landed.amount + landed.air);
                let half = [2.6 * size, 1.7 * size];
                self.rings.push(Ring {
                    born: *at,
                    middle: *rests,
                    half: [-0.6 * half[0] * way[1], 0.6 * half[0] * way[0]],
                    speed: [landed.speed.x, landed.speed.z],
                    lasts: MIXES,
                    amount: landed.amount,
                });
                let blot = Blot { middle: *rests, way: [-way[1], way[0]], half, seed };
                self.lay(&blot, *at, [(1.0 - STAYS) * landed.air, 0.0]);
                let blows = wind[0].hypot(wind[1]);
                let way = if blows > 0.1 { [wind[0] / blows, wind[1] / blows] } else { way };
                // The top centimetres run at about 3 % of the wind, and the lines between eddies gather the foam.
                let half = [2.4 * size + 0.03 * blows * FOAM_LASTS, 2.0 * size];
                let back = 0.5 * (half[0] - half[1]).max(0.0);
                let middle = [rests[0] + back * way[0], rests[1] + back * way[1]];
                self.lay(&Blot { middle, way, half, seed: !seed }, *at, [0.0, STAYS * landed.air]);
            }
        }
    }

    /// The squares round a place, and where their middles lie from there.
    fn around(middle: [f64; 2], reach: [f64; 2]) -> impl Iterator<Item = ([i64; 2], [f64; 2])> {
        let range = |i: usize| {
            ((middle[i] - reach[i]) / SQUARE).floor() as i64..=((middle[i] + reach[i]) / SQUARE).ceil() as i64
        };
        let (along, across) = (range(0), range(1));
        across.flat_map(move |z| {
            along
                .clone()
                .map(move |x| ([x, z], [(x as f64 + 0.5) * SQUARE - middle[0], (z as f64 + 0.5) * SQUARE - middle[1]]))
        })
    }

    fn held(&self, square: [i64; 2]) -> Option<usize> {
        let inside = |axis: usize| (0..SIDE as i64).contains(&(square[axis] - self.first[axis]));
        (inside(0) && inside(1)).then(|| Self::index(square))
    }

    /// Changes the level by one ring. All of its water is there, unless a part lies outside.
    fn raise(&mut self, ring: &Ring) {
        let (middle, far, wide) = ring.at(self.time);
        let [hx, hz] = ring.half;
        let long = (hx * hx + hz * hz).max(1e-9);
        let out = far + wide;
        let mut shares = Vec::new();
        for (square, [x, z]) in Self::around(middle, [hx.abs() + out, hz.abs() + out]) {
            let along = ((x * hx + z * hz) / long).clamp(-1.0, 1.0);
            let (x, z) = (x - along * hx, z - along * hz);
            let off = ((x * x + z * z).sqrt() - far) / wide;
            // Smooth at its edges, as cos² is.
            let inside = (1.0 - off * off).max(0.0);
            if inside > 0.0 {
                shares.push((square, inside * inside));
            }
        }
        let whole: f64 = shares.iter().map(|(_, share)| share).sum();
        for (square, share) in shares {
            if let Some(index) = self.held(square) {
                self.squares[index][0] += (ring.amount * share / whole / (SQUARE * SQUARE)) as f32;
            }
        }
    }

    /// Spreads cubic metres of froth and of thin foam. All of them arrive, unless a part of the blot lies outside.
    fn lay(&mut self, blot: &Blot, at: f64, amounts: [f64; 2]) {
        let reach = blot.half[0].max(blot.half[1]);
        let mut shares = Vec::new();
        for (square, [x, z]) in Self::around(blot.middle, [reach; 2]) {
            let along = (x * blot.way[0] + z * blot.way[1]) / blot.half[0];
            let across = (z * blot.way[0] - x * blot.way[1]) / blot.half[1];
            let inside = (1.0 - along * along - across * across).max(0.0);
            if inside > 0.0 {
                shares.push((square, inside * (0.25 + 1.5 * uneven(square, blot.seed))));
            }
        }
        let whole: f64 = shares.iter().map(|(_, share)| share).sum();
        // The next `go_on` takes all it lost since the last. It must not lose what it wasn't there for.
        let ago = self.time - at;
        let left = [FROTH_LASTS, FOAM_LASTS].map(|lasts| libm::exp(-ago / lasts));
        for (square, share) in shares {
            if let Some(index) = self.held(square) {
                for i in 0..2 {
                    self.squares[index][1 + i] += (amounts[i] * left[i] * share / whole / (SQUARE * SQUARE)) as f32;
                }
            }
        }
    }

    /// Row by row along x, the square of the place 0, 0 first, whatever the middle is.
    pub fn squares(&self) -> &[Laid] {
        &self.squares
    }

    /// Metres that the surface is at most above or below the waves.
    pub fn highest(&self) -> f32 {
        self.highest
    }

    /// Cubic metres of each on the whole grid.
    pub fn amounts(&self) -> [f64; 3] {
        std::array::from_fn(|i| self.squares.iter().map(|s| f64::from(s[i])).sum::<f64>() * SQUARE * SQUARE)
    }
}

/// Smooth noise from 0 to 1 with lumps of two sizes, three squares and one and a half.
fn uneven(square: [i64; 2], seed: u32) -> f64 {
    let noise = |apart: f64, seed: u32| {
        let at = square.map(|n| n as f64 / apart);
        let first = at.map(f64::floor);
        let f = [at[0] - first[0], at[1] - first[1]].map(|f| f * f * (3.0 - 2.0 * f));
        let corner = |x: i64, z: i64| {
            let mut n = (first[0] as i64 + x) as u32;
            n = n.wrapping_mul(0x9e37_79b1) ^ ((first[1] as i64 + z) as u32).wrapping_mul(0x85eb_ca77) ^ seed;
            n = (n ^ (n >> 15)).wrapping_mul(0x2c1b_3c6d);
            n = (n ^ (n >> 12)).wrapping_mul(0x297a_2d39);
            f64::from(n ^ (n >> 15)) / f64::from(u32::MAX)
        };
        let row = |z: i64| corner(0, z) * (1.0 - f[0]) + corner(1, z) * f[0];
        row(0) * (1.0 - f[1]) + row(1) * f[1]
    };
    0.6 * noise(3.0, seed) + 0.4 * noise(1.5, seed.rotate_left(7))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        SeaState,
        breaking::{BreakingSea, Crests, Watched, whitecap_coverage},
    };

    /// Everything that crests lose is missing here and everything that lands is added, for as long as it can be seen.
    /// Foam is the air that landed.
    #[test]
    fn nothing_is_made_up() {
        let sea = SeaState::from_ron(include_str!("../../../scenarios/seas_storm.sea.ron")).unwrap();
        let mut sea = BreakingSea::new(Crests::new(&sea, whitecap_coverage(20.0)).unwrap());
        let middle = [1000.0, -40.0];
        let mut patch = Patch::new(middle, 0.0);
        let mut expected = [0f64; 2];
        let mut before = 0.0;
        let (mut highest, mut most, mut whole) = (0f32, 0, 0);
        for n in 0..600 {
            let time = f64::from(n) / 20.0;
            let fade = |t: f64| [FROTH_LASTS, FOAM_LASTS].map(|lasts| (-t / lasts).exp());
            expected = std::array::from_fn(|i| expected[i] * fade(time - before)[i]);
            before = time;
            for change in sea.go_on(&[Watched { x: middle[0], z: middle[1], reach: 30.0 }], time) {
                patch.add(&change, [10.0, 3.0]);
                if let Change::Landed { landed: l, at, .. } = change {
                    let amounts = [(1.0 - STAYS) * l.air, STAYS * l.air];
                    expected = std::array::from_fn(|i| expected[i] + amounts[i] * fade(time - at)[i]);
                }
            }
            patch.go_on(time);
            let got = patch.amounts();
            let level: f64 = patch.rings.iter().map(|ring| ring.amount).sum();
            // Rings may run out of the grid. Those may be missing there, no others.
            let leaving = patch.rings.iter().filter(|ring| {
                let (at, far, wide) = ring.at(time);
                (0..2).any(|i| (at[i] - middle[i]).abs() + ring.half[i].abs() + far + wide > 0.5 * WIDE - SQUARE)
            });
            let may_miss: f64 = leaving.map(|ring| ring.amount.abs()).sum();
            whole += (may_miss == 0.0 && level != 0.0) as u32;
            assert!((got[0] - level).abs() < 1e-3 + may_miss, "{} m³, not {level}, {may_miss} may be gone", got[0]);
            for i in 0..2 {
                assert!((got[1 + i] - expected[i]).abs() < 1e-3 * expected[0].max(1.0), "{got:?}, not {expected:?}");
            }
            (highest, most) = (highest.max(patch.highest()), most.max(patch.rings.len()));
        }
        println!("{:?} m³, at most {highest} m, {most} rings", patch.amounts());
        assert!(expected[0] > 1.0 && highest < 1.0);
        assert!(whole > 100, "only {whole} pictures had all of their rings inside");
    }

    /// Nobody can see a ring go: it has got low by itself.
    #[test]
    fn a_ring_ends_low() {
        let ring = Ring {
            born: 0.0,
            middle: [0.0; 2],
            half: [2.0, 0.0],
            speed: [11.0, 0.0],
            lasts: f64::INFINITY,
            amount: -3.0,
        };
        let mut patch = Patch::new([0.0; 2], 0.0);
        patch.rings.push(ring);
        let mut heights = Vec::new();
        while !patch.rings.is_empty() {
            heights.push(patch.highest());
            patch.go_on(patch.time + 0.1);
        }
        println!("{} s: {heights:.3?}", heights.len() as f64 / 10.0);
        assert!(heights[1] > 0.1 && *heights.last().unwrap() < 0.008);
        // Never higher than before.
        assert!(heights[1..].windows(2).all(|two| two[1] <= two[0] * 1.02));
    }

    #[test]
    fn it_forgets_only_what_is_out_of_reach() {
        let mut patch = Patch::new([0.0; 2], 0.0);
        let blot = |x: f64| Blot { middle: [x, 5.0], way: [1.0, 0.0], half: [2.0, 1.0], seed: 1 };
        patch.lay(&blot(-70.0), 0.0, [1.0, 0.0]);
        patch.lay(&blot(60.0), 0.0, [2.0, 0.0]);
        assert!((patch.amounts()[1] - 3.0).abs() < 1e-4);
        patch.follow([20.0, -13.0]);
        assert!((patch.amounts()[1] - 2.0).abs() < 1e-4);
        patch.follow([-5000.0, 0.0]);
        assert_eq!(patch.amounts()[1], 0.0);
    }
}
