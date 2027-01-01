//! A thread of the cloth from edge to edge, pulled to its length as a whole.

use eng_core::DVec3;

/// Lets a thread give by this share where no movement of its points could make it fit, as when it is pulled straight
/// between two ties. Less is stiffer. Without it, a straight thread that has to get shorter would jump aside.
const YIELDS: f64 = 0.001;
/// How often, at most, a thread is asked anew which of its pieces are slack. It ends as soon as nothing changes.
const ASKED: usize = 6;

/// `count` points, each `next` numbers after the one before.
#[derive(Clone, Debug)]
pub(crate) struct Thread {
    pub first: usize,
    pub next: usize,
    pub count: usize,
    /// Metres between two points.
    pub length: f64,
}

/// From one point to the next.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Piece {
    way: DVec3,
    /// Metres too long.
    over: f64,
    /// How much shorter it gets by its own pull, and how much longer by the pull of the piece before.
    own: f64,
    before: f64,
    tight: bool,
    /// How much of the pull of the next piece adds to its own, and that pull without it.
    passed: f64,
    pull: f64,
}

impl Thread {
    /// Finds the pull in every piece at once, so that all get their length together. Going from piece to piece instead
    /// takes many rounds until one end feels the other. A piece that would have to push is slack and does nothing.
    /// `long` says how long each piece may be. `pieces` is only kept between calls to save time.
    pub fn pull_in(&self, long: impl Fn(usize) -> f64, places: &mut [DVec3], light: &[f64], pieces: &mut Vec<Piece>) {
        pieces.clear();
        let mut way_before = DVec3::ZERO;
        let mut any = false;
        for n in 0..self.count - 1 {
            let (a, b) = self.ends(n);
            let between = places[b] - places[a];
            let now = between.length();
            let way = if now > 0.0 { between / now } else { DVec3::ZERO };
            let over = now - long(n);
            any |= over > 0.0;
            let own = (light[a] + light[b]) * (1.0 + YIELDS);
            let before = light[a] * way.dot(way_before);
            pieces.push(Piece { way, over, own, before, tight: own > 0.0, passed: 0.0, pull: 0.0 });
            way_before = way;
        }
        if !any {
            return;
        }
        for _ in 0..ASKED {
            solve(pieces);
            if !ask(pieces) {
                break;
            }
        }
        for (n, piece) in pieces.iter().enumerate() {
            let (a, b) = self.ends(n);
            let pull = piece.way * piece.pull.max(0.0);
            places[a] += pull * light[a];
            places[b] -= pull * light[b];
        }
    }

    fn ends(&self, n: usize) -> (usize, usize) {
        let a = self.first + n * self.next;
        (a, a + self.next)
    }
}

/// The pulls that bring all tight pieces to their length. Each depends on those beside it: a row of equations with
/// three unknowns each, solved there and back.
fn solve(pieces: &mut [Piece]) {
    let (mut passed, mut pull) = (0.0, 0.0);
    for n in 0..pieces.len() {
        let next = pieces.get(n + 1).map_or(0.0, |next| next.before);
        let piece = &mut pieces[n];
        (passed, pull) = if piece.tight {
            let own = piece.own - piece.before * passed;
            (next / own, (piece.over + piece.before * pull) / own)
        } else {
            (0.0, 0.0)
        };
        (piece.passed, piece.pull) = (passed, pull);
    }
    let mut after = 0.0;
    for piece in pieces.iter_mut().rev() {
        piece.pull += piece.passed * after;
        after = piece.pull;
    }
}

/// Finds out which pieces are tight with these pulls. Returns whether any changed.
fn ask(pieces: &mut [Piece]) -> bool {
    let mut changed = false;
    for n in 0..pieces.len() {
        let before = if n > 0 { pieces[n].before * pieces[n - 1].pull } else { 0.0 };
        let after = pieces.get(n + 1).map_or(0.0, |next| next.before * next.pull);
        let piece = &mut pieces[n];
        let tight = piece.own > 0.0 && if piece.tight { piece.pull > 0.0 } else { piece.over + before + after > 0.0 };
        changed |= tight != piece.tight;
        piece.tight = tight;
    }
    changed
}
