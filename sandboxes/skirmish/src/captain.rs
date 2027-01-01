//! Who decides where a ship goes and whom she fights. The rest of the crate does it, or refuses.

use eng_core::*;
use serde::{Deserialize, Serialize};

/// What everybody can see of a ship.
#[derive(Clone, Copy, Debug)]
pub struct Seen {
    pub side: usize,
    pub place: DVec3,
    /// Level, with length 1.
    pub ahead: DVec3,
    /// Level, m/s.
    pub velocity: DVec3,
    pub beaten: bool,
}

/// What a captain knows when they decide.
pub struct View<'a> {
    pub ships: &'a [Seen],
    /// Which of them is theirs.
    pub own: usize,
    /// The share of her guns that is ready, on the left and on the right.
    pub ready: [f64; 2],
    /// From how far she should fight.
    pub range: f64,
}

/// What a captain wants. It holds until they want something else.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Wish {
    /// Where to sail, level.
    pub way: DVec3,
    /// The share of her sails to set.
    pub sails: f64,
    /// Whom to fire at, as soon as a gun bears.
    pub target: Option<usize>,
}

/// A few rules, a model or a player: whatever answers this can command a ship. It is asked twice a second.
/// What it remembers is saved with the battle.
pub trait Captain: Send {
    fn decide(&mut self, view: &View) -> Wish;
}

/// Lays her side against the nearest enemy, at a good range, and stays clear of everybody.
#[derive(Default, Serialize, Deserialize)]
pub struct Plain {
    target: Option<usize>,
}

/// Ships closer than this are about to touch.
const CLEAR: f64 = 45.0;
/// Degrees that a ship turns for each metre she sails.
const BENDS: f64 = 0.7;

impl Captain for Plain {
    fn decide(&mut self, view: &View) -> Wish {
        let own = view.ships[view.own];
        let away = |ship: usize| (view.ships[ship].place - own.place).with_y(0.0);
        let enemies = (0..view.ships.len()).filter(|i| view.ships[*i].side != own.side && !view.ships[*i].beaten);
        // One in hand is worth more than one a little nearer.
        let far = |ship: usize| away(ship).length() * if self.target == Some(ship) { 0.7 } else { 1.0 };
        self.target = enemies.min_by(|a, b| far(*a).total_cmp(&far(*b)));

        let wanted = |way: DVec3| match self.target {
            Some(target) => {
                let (to, far) = (away(target).normalize_or(own.ahead), away(target).length());
                // Straight across at the right range, more and more towards them from further off, and away from too near.
                let across = (90.0 - (far / view.range - 1.0) * 60.0).clamp(25.0, 125.0);
                let off = (way.angle_between(to).to_degrees() - across).abs();
                let right = way.cross(DVec3::Y).dot(to) > 0.0;
                // Side by side they can fight for long. Past each other, only for a moment.
                let along = way.angle_between(view.ships[target].ahead).to_degrees();
                off + 40.0 * (1.0 - view.ready[usize::from(right)]) + 0.3 * along
            }
            None => 0.0,
        };
        let speed = own.velocity.length().max(2.0);
        let danger = |way: DVec3| {
            // Where she will be every three seconds: she turns slowly, and then goes straight on.
            let (mut ahead, mut place, mut near) = (own.ahead, DVec3::ZERO, f64::INFINITY);
            for step in 1..=16 {
                let most = (BENDS * speed * 3.0).to_radians();
                let left = ahead.angle_between(way);
                let turn = left.min(most) * ahead.cross(way).y.signum();
                ahead = DQuat::from_rotation_y(turn) * ahead;
                place += ahead * speed * 3.0;
                for other in (0..view.ships.len()).filter(|i| *i != view.own) {
                    let there = away(other) + view.ships[other].velocity * f64::from(step) * 3.0;
                    near = near.min((there - place).length());
                }
            }
            (CLEAR - near).max(0.0) * 8.0
        };
        let ways = (0..36).map(|i| DQuat::from_rotation_y(f64::from(i) * 10f64.to_radians()) * own.ahead);
        let cost = |way: DVec3| wanted(way) + danger(way) + 0.25 * way.angle_between(own.ahead).to_degrees();
        let way = ways.min_by(|a, b| cost(*a).total_cmp(&cost(*b))).unwrap_or(own.ahead);
        Wish { way, sails: 1.0, target: self.target }
    }
}
