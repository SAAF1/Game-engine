//! Water that anyone puts on a ship: a wave that bursts over the rail, a bucket, a pump. `held.rs` carries it from there.

use super::aboard::DRY;
use bevy::{math::DVec2, platform::collections::HashMap, prelude::Resource};

/// Water that comes aboard, in the ship's own space, seen from above as (x, z). What comes over an edge lands on a narrow
/// place along it and goes on for a while. From there it spreads by itself, with a front.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pour {
    /// When the first of it lands, in seconds of the simulation.
    pub time: f64,
    /// Seconds for which more comes, most after a third of them.
    pub lasts: f64,
    /// Where the first of it lands.
    pub middle: DVec2,
    /// How that place moves meanwhile, m/s: what was thrown higher lands later and further in.
    pub moves: DVec2,
    /// Half its size, metres.
    pub half: DVec2,
    /// How deep it would stand in the middle if none ran off, metres.
    pub deep: f64,
    /// How fast it goes on over the deck, m/s.
    pub speed: DVec2,
    /// Makes its water uneven in its own way.
    pub seed: f64,
}

/// Where any source puts water on ships, whatever it is: by the name of the source, all of its water with the name of the
/// ship it lands on. A source replaces its own list. For the same moment to look the same however one got there, the
/// list has to hold everything that landed in the last [`Poured::LASTS`] seconds, also after a jump. What lies in the
/// future waits. Only what runs on deck comes from this, not the water on its way through the air.
#[derive(Resource, Clone, Debug, Default)]
pub struct Poured(pub HashMap<String, Vec<(String, Pour)>>);

impl Poured {
    /// Seconds for which water that came down still matters.
    pub const LASTS: f64 = DRY;

    /// What lands on this ship, and still matters at `now`.
    pub fn on(&self, ship: &str, now: f64) -> impl Iterator<Item = Pour> {
        let all = self.0.values().flatten().filter(move |(name, _)| name == ship).map(|(_, pour)| *pour);
        all.filter(move |pour| pour.time <= now && now < pour.time + Self::LASTS)
    }
}
