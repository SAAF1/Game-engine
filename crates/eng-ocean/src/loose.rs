//! The loose layer: what lies on top of open water round one place, for pictures. Foam lives here.
//!
//! A grid over the sea at rest, so whatever lies on it moves with the water and a crest runs on under it. It holds
//! three things, each fading at its own pace: water that is missing or too much for a moment, thick froth, and the
//! thin foam that is left when the froth has fallen in. All of it comes from [`Change`]s. Nothing here makes foam.

use crate::breaking::Change;

/// Squares along each side.
pub const SIDE: usize = 256;
/// Metres along a square.
pub const SQUARE: f64 = 0.6;
/// The grid repeats after this many metres.
pub const WIDE: f64 = SIDE as f64 * SQUARE;
/// Seconds after which 1/e is left. Dents of open water fill from below, bubbles rise and burst, thin foam stays.
pub const DENT_LASTS: f64 = 1.5;
pub const FROTH_LASTS: f64 = 2.5;
pub const FOAM_LASTS: f64 = 9.0;
/// Share of a lump's air that stays as thin foam once the froth is gone.
const STAYS: f64 = 0.25;

/// At one square, in metres: water above (or below) the waves, air in froth, and air in thin foam.
pub type Loose = [f32; 3];

/// See above. Which square is which follows from the place alone, so nothing moves when the middle does.
#[derive(Clone, Debug)]
pub struct LooseLayer {
    squares: Vec<Loose>,
    /// Number of the first square along x and z.
    first: [i64; 2],
    time: f64,
}

/// A soft, uneven patch: half its length along `way`, half its width across.
struct Patch {
    middle: [f64; 2],
    way: [f64; 2],
    half: [f64; 2],
    seed: u32,
}

impl LooseLayer {
    pub fn new(middle: [f64; 2], time: f64) -> Self {
        Self { squares: vec![[0.0; 3]; SIDE * SIDE], first: Self::first(middle), time }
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

    /// Fades everything up to `time`.
    pub fn fade(&mut self, time: f64) {
        let passed = (time - self.time).max(0.0);
        self.time = time;
        let left = [DENT_LASTS, FROTH_LASTS, FOAM_LASTS].map(|lasts| libm::exp(-passed / lasts) as f32);
        for square in &mut self.squares {
            *square = std::array::from_fn(|i| square[i] * left[i]);
        }
    }

    /// Lays what happened onto it. `wind` is where the wind blows, m/s: it draws thin foam out into streaks.
    pub fn add(&mut self, change: &Change, wind: [f64; 2]) {
        match change {
            Change::Tore { rests, lump } => {
                let along = lump.reach.x.hypot(lump.reach.z).max(0.5);
                let way = [lump.reach.x / along, lump.reach.z / along];
                let patch = Patch { middle: *rests, way, half: [along + 0.8, 1.6], seed: lump.seed };
                self.lay(&patch, lump.born, [-lump.amount, 0.0, 0.0]);
            }
            Change::Landed { rests, landed, at } => {
                let speed = landed.speed.x.hypot(landed.speed.z).max(0.1);
                let way = [landed.speed.x / speed, landed.speed.z / speed];
                let seed = (rests[0] * 73.0) as i64 as u32 ^ ((rests[1] * 179.0) as i64 as u32).rotate_left(16);
                let size = libm::cbrt(landed.amount + landed.air);
                let patch = Patch { middle: *rests, way: [-way[1], way[0]], half: [2.6 * size, 1.7 * size], seed };
                self.lay(&patch, *at, [landed.amount, (1.0 - STAYS) * landed.air, 0.0]);
                let blows = wind[0].hypot(wind[1]);
                let way = if blows > 0.1 { [wind[0] / blows, wind[1] / blows] } else { way };
                // The top centimetres run at about 3 % of the wind, and the lines between eddies gather the foam.
                let half = [2.4 * size + 0.03 * blows * FOAM_LASTS, 2.0 * size];
                let back = 0.5 * (half[0] - half[1]).max(0.0);
                let middle = [rests[0] + back * way[0], rests[1] + back * way[1]];
                self.lay(&Patch { middle, way, half, seed: !seed }, *at, [0.0, 0.0, STAYS * landed.air]);
            }
        }
    }

    /// Spreads cubic metres over a patch. All of them arrive, unless a part of the patch lies outside.
    fn lay(&mut self, patch: &Patch, at: f64, amounts: [f64; 3]) {
        let reach = patch.half[0].max(patch.half[1]);
        let range =
            |middle: f64| (((middle - reach) / SQUARE).floor() as i64, ((middle + reach) / SQUARE).ceil() as i64);
        let ((x0, x1), (z0, z1)) = (range(patch.middle[0]), range(patch.middle[1]));
        let mut shares = Vec::with_capacity(((x1 - x0 + 1) * (z1 - z0 + 1)) as usize);
        for z in z0..=z1 {
            for x in x0..=x1 {
                let apart = [x, z].map(|n| (n as f64 + 0.5) * SQUARE);
                let apart = [apart[0] - patch.middle[0], apart[1] - patch.middle[1]];
                let along = (apart[0] * patch.way[0] + apart[1] * patch.way[1]) / patch.half[0];
                let across = (apart[1] * patch.way[0] - apart[0] * patch.way[1]) / patch.half[1];
                let inside = (1.0 - along * along - across * across).max(0.0);
                if inside > 0.0 {
                    shares.push(([x, z], inside * (0.25 + 1.5 * uneven([x, z], patch.seed))));
                }
            }
        }
        let whole: f64 = shares.iter().map(|(_, share)| share).sum();
        if whole <= 0.0 {
            return;
        }
        // It faded since, if it happened before the last call.
        let ago = self.time - at;
        let left = [DENT_LASTS, FROTH_LASTS, FOAM_LASTS].map(|lasts| libm::exp(-ago / lasts));
        for (square, share) in shares {
            let inside = |axis: usize| (0..SIDE as i64).contains(&(square[axis] - self.first[axis]));
            if inside(0) && inside(1) {
                let here = &mut self.squares[Self::index(square)];
                for i in 0..3 {
                    here[i] += (amounts[i] * left[i] * share / whole / (SQUARE * SQUARE)) as f32;
                }
            }
        }
    }

    /// Row by row along x, the square of the place 0, 0 first, whatever the middle is.
    pub fn squares(&self) -> &[Loose] {
        &self.squares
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

    /// What crests lose is missing here, what lands is added, and foam is the air that landed.
    #[test]
    fn foam_is_the_air_that_landed() {
        let sea = SeaState::from_ron(include_str!("../../../scenarios/seas_storm.sea.ron")).unwrap();
        let mut sea = BreakingSea::new(Crests::new(&sea, whitecap_coverage(20.0)).unwrap());
        let middle = [1000.0, -40.0];
        let mut layer = LooseLayer::new(middle, 0.0);
        let mut expected = [0f64; 3];
        let mut before = 0.0;
        for n in 0..600 {
            let time = f64::from(n) / 20.0;
            layer.fade(time);
            let fade = |t: f64| [DENT_LASTS, FROTH_LASTS, FOAM_LASTS].map(|lasts| (-t / lasts).exp());
            expected = std::array::from_fn(|i| expected[i] * fade(time - before)[i]);
            before = time;
            for change in sea.go_on(&[Watched { x: middle[0], z: middle[1], reach: 50.0 }], time) {
                layer.add(&change, [10.0, 3.0]);
                let (at, amounts) = match change {
                    Change::Tore { lump, .. } => (lump.born, [-lump.amount, 0.0, 0.0]),
                    Change::Landed { landed: l, at, .. } => (at, [l.amount, (1.0 - STAYS) * l.air, STAYS * l.air]),
                };
                expected = std::array::from_fn(|i| expected[i] + amounts[i] * fade(time - at)[i]);
            }
        }
        let got = layer.amounts();
        println!("{got:?} m³");
        assert!(got[1] > 10.0);
        for i in 0..3 {
            assert!((got[i] - expected[i]).abs() < 1e-3 * expected[1], "{got:?}, not {expected:?}");
        }
    }

    #[test]
    fn it_forgets_only_what_is_out_of_reach() {
        let mut layer = LooseLayer::new([0.0; 2], 0.0);
        let patch = |x: f64| Patch { middle: [x, 5.0], way: [1.0, 0.0], half: [2.0, 1.0], seed: 1 };
        layer.lay(&patch(-70.0), 0.0, [0.0, 1.0, 0.0]);
        layer.lay(&patch(60.0), 0.0, [0.0, 2.0, 0.0]);
        assert!((layer.amounts()[1] - 3.0).abs() < 1e-4);
        layer.follow([20.0, -13.0]);
        assert!((layer.amounts()[1] - 2.0).abs() < 1e-4);
        layer.follow([-5000.0, 0.0]);
        assert_eq!(layer.amounts()[1], 0.0);
    }
}
