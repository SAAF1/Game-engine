//! Gusts: layers of noise that drift with the wind, each layer's strength taken from the published spectrum.

use crate::noise::{fade, noise3, seed_of, unit};
use crate::wind::gust_lengths;

pub const LAYERS: usize = 10;
const RATIO: f64 = 2.5;
/// Longest grid cell along the wind, metres.
const LARGEST_CELL: f64 = 1000.0;
/// A layer stands for the gusts about this many cells long.
const CELLS_PER_GUST: f64 = 5.0;
/// Cells are this much narrower than long. Fitted to the coherence in IEC 61400-1.
const WIDTH: f64 = 0.33;

/// Each pattern lasts this long before the next has replaced it, seconds.
const LIFE: f64 = 600.0;
const HANDOVER: f64 = 120.0;

/// Heights are stored evenly in z / (z + BEND), so that most entries are near the surface.
const ROWS: usize = 48;
const BEND: f64 = 20.0;

/// Layers felt less than this are skipped, which also makes large things cheaper to ask about. They fade out before.
const LEAST_FELT: f64 = 0.05;

type Strengths = [[f64; 3]; LAYERS];

/// Strength of each layer by height, worked out once.
#[derive(Clone, Debug)]
pub struct Table(Vec<Strengths>);

impl Table {
    pub fn new() -> Self {
        let row = |i: usize| {
            let share = i as f64 / ROWS as f64;
            let lengths = gust_lengths(if i < ROWS { BEND * share / (1.0 - share) } else { f64::MAX });
            std::array::from_fn(|layer| lengths.map(|length| strength(layer, length)))
        };
        Self((0..=ROWS).map(row).collect())
    }

    /// Smooth blend of the stored heights (Catmull-Rom).
    fn at(&self, height: f64) -> Strengths {
        let z = height.max(0.0);
        let at = z / (z + BEND) * ROWS as f64;
        let i = (at as usize).min(ROWS - 1);
        let t = at - i as f64;
        let (t2, t3) = (t * t, t * t * t);
        let w = [
            0.5 * (2.0 * t2 - t - t3),
            0.5 * (3.0 * t3 - 5.0 * t2 + 2.0),
            0.5 * (4.0 * t2 + t - 3.0 * t3),
            0.5 * (t3 - t2),
        ];
        let rows = [&self.0[i.saturating_sub(1)], &self.0[i], &self.0[i + 1], &self.0[(i + 2).min(ROWS)]];
        std::array::from_fn(|l| std::array::from_fn(|c| (0..4).map(|r| w[r] * rows[r][l][c]).sum()))
    }
}

/// Strength of one layer for gusts with a length scale of `length` metres, as a share of the whole.
///
/// Every layer also adds slow gusts, all of about the same power, as the published spectrum itself does. So a layer
/// only has to make up for the drop in that spectrum, S = 4 L / (1 + 6 n L)^(5/3), around its own frequency. The
/// slope of S gives the formula; the numbers are fitted, for S within 9 % along, across and up from 1 to 60 m.
fn strength(layer: usize, length: f64) -> f64 {
    let ratio = length / cell_length(layer);
    let root = libm::cbrt(1.0 + 2.6635 * ratio);
    let variance = 6.9716 * ratio * ratio / libm::pow(root, 8.0);
    // The last layer stands in for all smaller ones too.
    (if layer == LAYERS - 1 { 1.3792 * variance } else { variance }).sqrt()
}

fn four_thirds(x: f64) -> f64 {
    x * libm::cbrt(x)
}

fn cell_length(layer: usize) -> f64 {
    (0..layer).fold(LARGEST_CELL, |cell, _| cell / RATIO)
}

/// One pattern of gusts, drifting in a straight line at one speed.
#[derive(Clone, Copy, Debug)]
struct Pattern {
    weight: f64,
    /// Unit vector of the drift, world (x, z).
    along: [f64; 2],
    /// Metres drifted so far.
    drift: f64,
    seeds: [u64; LAYERS],
    /// Where each layer's grid starts, in cells.
    starts: [[f64; 3]; LAYERS],
}

/// The gusts at one moment.
#[derive(Clone, Debug)]
pub struct Gusts {
    patterns: [Option<Pattern>; 2],
    per_cell: [f64; LAYERS],
    /// (2 / gust length)^(4/3), see [`Gusts::felt`].
    per_size: [f64; LAYERS],
}

impl Gusts {
    /// `wind` gives the mean speed and unit direction, world (x, z), at a time.
    pub fn at(seed: u64, time: f64, wind: impl Fn(f64) -> (f64, [f64; 2])) -> Self {
        let life = libm::floor(time / LIFE);
        let into = time - life * LIFE;
        // Patterns change over at the end of each life. Squared weights add to 1, so gusts keep their strength.
        let turn = fade(((into - (LIFE - HANDOVER)) / HANDOVER).clamp(0.0, 1.0)) * std::f64::consts::FRAC_PI_2;
        let pattern = |number: f64, weight: f64| {
            let middle = (number + 0.5) * LIFE;
            let (speed, along) = wind(middle);
            let seeds = std::array::from_fn(|layer| seed_of(seed, number as i64, layer as i64));
            let starts = seeds.map(|s| [1, 2, 3].map(|n| unit(!s, n)));
            Pattern { weight, along, drift: speed * (time - middle), seeds, starts }
        };
        Self {
            patterns: [
                Some(pattern(life, libm::cos(turn))),
                (turn > 0.0).then(|| pattern(life + 1.0, libm::sin(turn))),
            ],
            per_cell: std::array::from_fn(|layer| 1.0 / cell_length(layer)),
            per_size: std::array::from_fn(|layer| four_thirds(2.0 / (CELLS_PER_GUST * cell_length(layer)))),
        }
    }

    /// Share of each layer that something `size` metres across feels. Small gusts cancel out over a large surface.
    /// B. J. Vickery (1965), "On the flow behind a coarse grid": 1 / (1 + (2 size / gust length)^(4/3)).
    fn felt(&self, size: f64) -> [f64; LAYERS] {
        let size = four_thirds(size.max(0.0));
        self.per_size.map(|per_size| {
            let felt = 1.0 / (1.0 + size * per_size);
            felt * fade(((felt - LEAST_FELT) / LEAST_FELT).clamp(0.0, 1.0))
        })
    }

    /// Gusts along the wind, across it and up, as a share of their full strength.
    pub fn sample(&self, table: &Table, x: f64, z: f64, height: f64, size: f64) -> [f64; 3] {
        let strengths = table.at(height);
        let felt = self.felt(size);
        let mut sum = [0.0; 3];
        for pattern in self.patterns.iter().flatten() {
            let along = x * pattern.along[0] + z * pattern.along[1] - pattern.drift;
            let across = z * pattern.along[0] - x * pattern.along[1];
            for (layer, strength) in strengths.iter().enumerate() {
                if felt[layer] == 0.0 {
                    break;
                }
                let (scale, start) = (self.per_cell[layer], pattern.starts[layer]);
                let narrow = scale / WIDTH;
                let at = [along * scale + start[0], across * narrow + start[1], height * narrow + start[2]];
                let value = noise3(pattern.seeds[layer], at);
                for c in 0..3 {
                    sum[c] += pattern.weight * felt[layer] * strength[c] * value[c];
                }
            }
        }
        sum
    }
}
