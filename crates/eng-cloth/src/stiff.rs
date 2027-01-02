//! How a line holds itself straight, all its points at once.

use eng_core::DVec3;

/// What one small step needs to bend a line back, worked out once for all steps of the same length. Every point between
/// two others is pushed towards their middle, and they the other way. That is a row of equations with five unknowns
/// each, split into factors, so that a line of any number of points is as stiff as it should be after one go.
#[derive(Debug)]
pub(crate) struct Stiff {
    /// The push for a place that is off by 1, in units of a weight.
    push: f64,
    /// Of each point: its own share, and those of the next one and the one after.
    factors: Vec<[f64; 3]>,
    free: Vec<bool>,
}

impl Stiff {
    /// `bend` in N m2, `length` of a piece in metres, `time` of the small step in seconds. `light` is 1/kg, 0 if held.
    pub fn new(bend: f64, length: f64, time: f64, light: &[f64]) -> Self {
        let push = bend * time * time / length.powi(3);
        let free: Vec<bool> = light.iter().map(|light| *light > 0.0).collect();
        // The equations: own weight, and what each fold adds for its three points.
        let mut factors: Vec<[f64; 3]> =
            light.iter().map(|light| [if *light > 0.0 { 1.0 / light } else { 1.0 }, 0.0, 0.0]).collect();
        for first in 0..light.len().saturating_sub(2) {
            for (a, share) in FOLD.into_iter().enumerate().filter(|(a, _)| free[first + a]) {
                for (b, other) in FOLD.into_iter().enumerate().skip(a).filter(|(b, _)| free[first + b]) {
                    factors[first + a][b - a] += push * share * other;
                }
            }
        }
        for i in 0..factors.len() {
            let [own, next, after] = factors[i];
            factors[i] = [own, next / own, after / own];
            if let Some(one) = factors.get_mut(i + 1) {
                one[0] -= next * next / own;
                one[1] -= next * after / own;
            }
            if let Some(two) = factors.get_mut(i + 2) {
                two[0] -= after * after / own;
            }
        }
        Self { push, factors, free }
    }

    /// Moves the points to where the line is as straight as its stiffness and their weight make it in this time.
    /// `moves` is only kept between calls to save time.
    pub fn straighten(&self, places: &mut [DVec3], moves: &mut Vec<DVec3>) {
        moves.clear();
        moves.resize(places.len(), DVec3::ZERO);
        for (first, three) in places.windows(3).enumerate() {
            let fold = three[0] - three[1] * 2.0 + three[2];
            for (a, share) in FOLD.into_iter().enumerate().filter(|(a, _)| self.free[first + a]) {
                moves[first + a] -= fold * (self.push * share);
            }
        }
        let count = moves.len();
        for i in 0..count {
            let ([_, next, after], of) = (self.factors[i], moves[i]);
            if i + 1 < count {
                moves[i + 1] -= of * next;
            }
            if i + 2 < count {
                moves[i + 2] -= of * after;
            }
        }
        for i in (0..count).rev() {
            let [own, next, after] = self.factors[i];
            let mut of = moves[i] / own;
            if i + 1 < count {
                of -= moves[i + 1] * next;
            }
            if i + 2 < count {
                of -= moves[i + 2] * after;
            }
            moves[i] = of;
            places[i] += of;
        }
    }
}

/// How far the middle of three points is from between the others, twice: first - 2 x middle + last.
const FOLD: [f64; 3] = [1.0, -2.0, 1.0];
