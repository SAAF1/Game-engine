//! A thread of the cloth from edge to edge, pulled to its length as a whole.

use eng_core::DVec3;

/// Lets a thread give by this share where no movement of its points could make it fit, as when it is pulled straight
/// between two ties. Less is stiffer. Without it, a straight thread that has to get shorter would jump aside.
const YIELDS: f64 = 0.001;

/// `count` points, each `next` numbers after the one before.
#[derive(Clone, Debug)]
pub(crate) struct Thread {
    pub first: usize,
    pub next: usize,
    pub count: usize,
    /// Metres between two points.
    pub length: f64,
}

/// Kept between calls, only to save time.
#[derive(Clone, Debug, Default)]
pub(crate) struct Scratch {
    /// Of each piece: which way it goes, how much of its pull goes on to the next, and the pull itself.
    pieces: Vec<(DVec3, f64, f64)>,
}

impl Thread {
    /// Finds the pull in every piece at once, so that all get their length together. Going from piece to piece instead
    /// takes many rounds until one end feels the other.
    pub fn pull_in(&self, places: &mut [DVec3], light: &[f64], scratch: &mut Scratch) {
        let point = |n: usize| self.first + n * self.next;
        let pieces = &mut scratch.pieces;
        pieces.clear();
        // Each pull depends on those beside it: a row of equations with three unknowns each, solved there and back.
        let (mut way_before, mut on_before, mut pull_before) = (DVec3::ZERO, 0.0, 0.0);
        for n in 0..self.count - 1 {
            let (a, b) = (point(n), point(n + 1));
            let between = places[b] - places[a];
            let long = between.length();
            let way = if long > 0.0 { between / long } else { DVec3::ZERO };
            let shared = -light[a] * way.dot(way_before);
            let both = light[a] + light[b];
            let own = both * (1.0 + YIELDS) - shared * on_before;
            let (on, pull) = if both > 0.0 && own > 0.0 {
                let after = if n + 2 < self.count { (places[point(n + 2)] - places[b]).normalize_or_zero() } else { way };
                (-light[b] * way.dot(after) / own, (long - self.length - shared * pull_before) / own)
            } else {
                (0.0, 0.0)
            };
            pieces.push((way, on, pull));
            (way_before, on_before, pull_before) = (way, on, pull);
        }
        let mut after = 0.0;
        for n in (0..pieces.len()).rev() {
            let (way, on, pull) = pieces[n];
            after = pull - on * after;
            let (a, b) = (point(n), point(n + 1));
            places[a] += way * (after * light[a]);
            places[b] -= way * (after * light[b]);
        }
    }
}
