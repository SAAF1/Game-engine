//! What a blow knocks loose: the struck pieces and all that stands right behind them go together, if the blow has the energy
//! to part them from what holds them.

use super::Whole;
use crate::blows::Fails;
use eng_core::{DVec3, GRAVITY};
use eng_physics::Parts;
use std::collections::BTreeSet;

/// What is pushed more straight than this is behind, as the cosine.
const BEHIND: f64 = 0.7;
/// Fastenings as far from the blow as each other let go together, m.
const AS_FAR: f64 = 1e-3;
/// So much of the energy that is left goes into parting what flies from each other.
const PARTS: f64 = 0.2;
/// How hard it is to slide something that only lies there, as a part of its weight.
const RUBS: f64 = 0.6;

/// How far two have to move before nothing holds them any more, m. A joint of mortar cracks at once. Nails have to be drawn.
fn gives(fails: Fails) -> f64 {
    match fails {
        Fails::Shatters => 2e-4,
        Fails::Dents => 5e-3,
        Fails::Splits => 1.5e-2,
        Fails::Tears => 2e-2,
    }
}

/// A push on some pieces, as seen from their thing.
pub(crate) struct Pushed {
    /// Which way, with length 1.
    pub way: DVec3,
    /// Of what strikes them, kg.
    pub mass: f64,
    /// Its speed that way before, and after if nothing moves, m/s.
    pub before: f64,
    pub after: f64,
}

#[derive(Debug, Default)]
pub(crate) struct Knocked {
    /// Fastenings that let go.
    pub lost: BTreeSet<u32>,
    /// What flies off, if the blow parted it from all else.
    pub flies: Option<Flies>,
}

#[derive(Debug)]
pub(crate) struct Flies {
    pub units: Vec<u32>,
    /// kg and m/s.
    pub mass: f64,
    pub speed: f64,
    /// How fast the striker goes on that way, m/s.
    pub striker: f64,
    /// What it left behind, and where it held it. `None` if that is the ground.
    pub left: Option<(u32, DVec3)>,
}

impl Whole {
    /// `lost` is what has let go before. `struck` is where each piece was struck.
    pub fn knock(
        &self,
        there: &Parts,
        fixed: bool,
        lost: &BTreeSet<u32>,
        struck: &[(u32, DVec3)],
        push: &Pushed,
    ) -> Knocked {
        let none = Knocked::default;
        let holds = |unit: u32| {
            self.holds(unit)
                .iter()
                .copied()
                .filter(|number| !lost.contains(number) && self.is_held(there, fixed, *number))
        };
        // Everything that the struck ones push on before them.
        let mut units: Vec<u32> = struck.iter().map(|(unit, _)| *unit).collect();
        let mut among: BTreeSet<u32> = units.iter().copied().collect();
        let mut next = 0;
        while let Some(unit) = units.get(next).copied() {
            next += 1;
            for number in holds(unit) {
                let (a, b) = self.ends(number);
                let toward = self.kit.list.fastenings[number as usize].toward * if a == unit { 1.0 } else { -1.0 };
                if toward.dot(push.way) <= BEHIND {
                    continue;
                }
                let Some(other) = (if a == unit { b } else { Some(a) }) else {
                    // Nothing pushes the ground away.
                    return none();
                };
                if among.insert(other) {
                    units.push(other);
                }
            }
        }
        // What parts them from all else, and what holds them together.
        let (mut around, mut inside) = (BTreeSet::new(), BTreeSet::new());
        for number in units.iter().flat_map(|unit| holds(*unit)) {
            let (a, b) = self.ends(number);
            let both = among.contains(&a) && b.is_some_and(|b| among.contains(&b));
            if both {
                inside.insert(number)
            } else {
                around.insert(number)
            };
        }
        if around.is_empty() {
            return none();
        }

        let mass: f64 = units.iter().map(|unit| self.weight(*unit).0).sum();
        let given = push.mass * (push.before - push.after);
        // Something that doesn't get through goes on together with what it pushes.
        let through = push.after > 0.0 && given <= mass * push.after;
        let moves = if through { mass } else { mass + push.mass };
        let speed = if through { given / mass } else { push.mass * push.before / moves };
        // What holds them goes along, unless it stands on the ground.
        let stays = if fixed {
            1.0
        } else {
            let weighs = |part| Some(self.parts.volume(part) * self.density_of(part)?);
            let rest = (there.numbers().filter_map(weighs).sum::<f64>() - mass).max(0.0);
            rest / (rest + moves)
        };
        let energy = 0.5 * moves * speed * speed * stays;

        let gives = |number: u32| {
            let (a, b) = self.ends(number);
            let of = |unit: u32| gives(self.kit.material(self.piece(unit)).fails);
            b.map_or(0.0, of).max(of(a))
        };
        // The work to part two, J.
        let takes = |number: &u32| {
            let fastening = &self.kit.list.fastenings[*number as usize];
            let out = fastening.toward.dot(push.way) * if among.contains(&self.ends(*number).0) { 1.0 } else { -1.0 };
            let (pulled, slid) = ((-out).max(0.0), (1.0 - out * out).max(0.0).sqrt());
            (fastening.pull * pulled + fastening.slide * slid) * gives(*number)
        };
        let far = |number: &u32| {
            let at = self.kit.list.fastenings[*number as usize].at;
            struck.iter().map(|(_, place)| place.distance(at)).fold(f64::INFINITY, f64::min)
        };
        let mut left = energy;
        let mut go = BTreeSet::new();
        // The nearest first, and those as far together.
        let mut part = |numbers: BTreeSet<u32>, left: &mut f64| {
            let mut by_far: Vec<_> = numbers.iter().map(|number| (far(number), *number)).collect();
            by_far.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            for together in by_far.chunk_by(|a, b| b.0 - a.0 <= AS_FAR) {
                let needs: f64 = together.iter().map(|(_, number)| takes(number)).sum();
                if needs > *left {
                    return false;
                }
                *left -= needs;
                go.extend(together.iter().map(|(_, number)| *number));
            }
            true
        };
        if !part(around.clone(), &mut left) {
            return Knocked { lost: go, flies: None };
        }
        // It has to slide all the way out from under what rests on it. If it can't, it lies there loose.
        left = (left - self.rubs(&units, mass, push.way, |unit| holds(unit).collect())).max(0.0);
        let mut shares = left * PARTS;
        let before = shares;
        part(inside, &mut shares);
        left -= before - shares;

        let speed = speed * (1.0 - (energy - left) / energy * stays).max(0.0).sqrt();
        let beside = |number: &u32| {
            let (a, b) = self.ends(*number);
            let other = if among.contains(&a) { b? } else { a };
            Some((other, self.kit.list.fastenings[*number as usize].at))
        };
        let left = around.iter().filter(|_| !fixed).find_map(beside);
        let striker = if through { push.after } else { speed };
        Knocked { lost: go, flies: Some(Flies { units, mass, speed, striker, left }) }
    }

    /// The work to slide some pieces out to where they are free, J. They rub below and above.
    fn rubs(&self, units: &[u32], mass: f64, way: DVec3, holds: impl Fn(u32) -> Vec<u32>) -> f64 {
        let reach = |way: DVec3| {
            let ends = units.iter().flat_map(|unit| self.corners_of(*unit).0).map(|corner| corner.dot(way));
            ends.fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), end| (low.min(end), high.max(end)))
        };
        let (from, to) = reach(way);
        let (x, z) = (reach(DVec3::X), reach(DVec3::Z));
        // What stands on them, straight above. That is less than it looks like, as a wall also carries itself beside a hole.
        let mut above: Vec<u32> = units.to_vec();
        let mut seen: BTreeSet<u32> = units.iter().copied().collect();
        let mut rests = 0.0;
        while let Some(unit) = above.pop() {
            for number in holds(unit) {
                let (a, b) = self.ends(number);
                let up = self.kit.list.fastenings[number as usize].toward.y;
                let other = if a == unit && up > BEHIND { b } else { Some(a).filter(|a| *a != unit && up < -BEHIND) };
                let Some(other) = other else { continue };
                let (mass, center) = self.weight(other);
                if (x.0..=x.1).contains(&center.x) && (z.0..=z.1).contains(&center.z) && seen.insert(other) {
                    rests += mass;
                    above.push(other);
                }
            }
        }
        RUBS * GRAVITY * (mass + 2.0 * rests) * (to - from)
    }

    fn density_of(&self, part: u32) -> Option<f64> {
        Some(self.kit.material(self.piece(self.unit_of(part)?)).density)
    }
}
