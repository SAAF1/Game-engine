//! What a blow does to a piece: how deep it goes, whether it sticks, bounces or gets through, and how fast it goes on.
//!
//! Nothing here knows a weapon or a material. Each kind of failing has a few numbers of its own, set once against real
//! trials: `docs/research/breaking/expected-blows.md`.

use eng_core::DVec3;
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

/// Real values, from a text file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Material {
    /// kg/m3.
    pub density: f64,
    /// What it bears before it gives way for good.
    pub strength: Strength,
    /// What it takes to tear it apart, J per m2 of new crack. Along the grain it only splits, across it fibres tear.
    pub toughness: Grain,
    /// How hard it is to bend or stretch along the grain, GPa: Young's modulus. No blow asks for it; what is bent by a load
    /// springs back with it.
    pub stiffness: f64,
    pub fails: Fails,
    pub inside: Inside,
}

/// Two numbers, as they can be far apart: stone bears ten times as much when it is crushed as when it is bent.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Strength {
    /// Pushed aside by a blow, deep inside and across the grain, MPa.
    pub crushing: f64,
    /// Bent, with the grain running from end to end, MPa. What is too limp to bend is pulled, and a heap holds nothing.
    /// No blow asks for it; what is bent by a load snaps at it.
    pub bending: f64,
}

/// What has no grain has the same twice.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Grain {
    pub along: f64,
    pub across: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Fails {
    /// In long pieces along its grain.
    Splits,
    /// All at once, into crumbs.
    Shatters,
    /// It is pushed aside and stays in one piece.
    Dents,
    /// It is soft, or thin, or loose, and gives nothing back.
    Tears,
}

/// What a fresh break looks like.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Inside {
    /// Red, green, blue, each from 0 to 1.
    pub color: [f32; 3],
    pub roughness: f32,
}

impl Material {
    /// Reads a material file, or says what is wrong with it.
    pub fn read(text: &str) -> Result<Self, String> {
        let material: Self = ron::from_str(text).map_err(|error| error.to_string())?;
        material.check()?;
        Ok(material)
    }

    fn check(&self) -> Result<(), String> {
        let Self { density, strength, toughness, stiffness, inside, .. } = self;
        // The most is far above anything real. It is there for a number in the wrong unit, such as Pa for MPa.
        for (what, number, least, most) in [
            ("density", *density, 0.01, 3e4),
            ("strength in crushing", strength.crushing, 1e-3, 1e5),
            ("strength in bending", strength.bending, 0.0, 1e5),
            ("toughness along the grain", toughness.along, 0.0, 1e7),
            ("toughness across the grain", toughness.across, 0.0, 1e7),
            ("stiffness", *stiffness, 1e-6, 2e3),
        ] {
            if !(least..=most).contains(&number) {
                return Err(format!("{what} is {number}, it has to be from {least} to {most}"));
            }
        }
        let [red, green, blue] = inside.color;
        match [red, green, blue, inside.roughness].iter().all(|part| (0.0..=1.0).contains(part)) {
            true => Ok(()),
            false => Err("each part of the color and the roughness go from 0 to 1".into()),
        }
    }
}

/// Something that strikes. Its energy is half its mass times its speed twice.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blow {
    /// m/s.
    pub velocity: DVec3,
    /// All that pushes behind it, kg.
    pub mass: f64,
    /// How long its edge is, m. For something round, how thick it is. Never more than the piece has there: what sticks out
    /// beside it meets nothing.
    pub wide: f64,
    /// How round its edge is: the radius, m. Half of `wide` is a ball, next to nothing is a blade.
    pub blunt: f64,
    /// Which way its edge lies. Only a ball may leave it at zero. One that lies along the flight doesn't cut with its
    /// edge, so it never splits.
    pub edge: DVec3,
}

/// The flat part of a piece that was struck.
#[derive(Clone, Copy, Debug)]
pub struct Struck<'a> {
    pub material: &'a Material,
    /// Square to its face, out or in.
    pub face: DVec3,
    /// How thick it still is there, m. Where it was struck before, only what is left counts.
    pub thick: f64,
    /// Which way its grain runs, and how far it is from end to end that way, m.
    pub grain: DVec3,
    pub long: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// It is off again, or drops down.
    Bounced,
    Stuck,
    Through,
}

/// What became of both.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outcome {
    pub end: End,
    /// How deep the tip got below the face, square to it, m. All of the thickness only if it got through. Otherwise
    /// something is left for the next blow.
    pub depth: f64,
    /// How wide the hole or the notch is in front, and behind if it got through, m.
    pub front: f64,
    pub back: f64,
    /// How far it split along the grain, m.
    pub split: f64,
    /// How the striker goes on, m/s.
    pub velocity: DVec3,
    /// The energy that is gone from it, J.
    pub taken: f64,
}

/// How a kind of failing answers. Set against the trials of 1834 for wood, walls and sand, and against two formulas for
/// iron plates, never per material.
struct Way {
    /// What a wide front has to push against, as so many times the strength.
    push: f64,
    /// How much of what lies in the way has to be thrown aside, as a part of its density.
    throw: f64,
    /// Something brittle bears less on a wide face, where a weak place is never far. At this width it is 0.7 times, m.
    flaws: Option<f64>,
    /// Closer to the far side than so many times its own thickness, a front meets less: the back bursts or bulges.
    burst: f64,
    /// How fast it springs back: so many times the speed to the power of 3/4.
    spring: f64,
    /// Deeper than so many times its width, or its bluntness, it is held.
    holds: (f64, f64),
    /// How much wider the hole is behind, in a piece of three times the width or more.
    spread: f64,
}

impl Fails {
    fn way(self) -> Way {
        let (push, throw, flaws, burst, spring, holds, spread) = match self {
            Self::Splits => (1.08, 0.55, None, 1.0, 0.3, (0.0, 1.0), 1.2),
            Self::Shatters => (1.0, 0.27, Some(0.05), 0.7, 0.4, (1.0, 0.0), 2.0),
            Self::Dents => (6.2, 0.12, None, 0.35, 0.6, (0.5, 0.0), 0.2),
            Self::Tears => (0.8, 0.53, None, 0.5, 0.0, (0.0, 1.0), 0.0),
        };
        Way { push, throw, flaws, burst, spring, holds, spread }
    }
}

/// Behind its tip, a blade gets thicker by so much for each metre.
const BEVEL: f64 = 0.25;
/// A blade that splits wood along the grain opens it before it, and only so much of the wood still presses on it.
const OPENED: f64 = 0.3;
/// So much of the energy that a piece takes goes into a split along its grain.
const INTO_SPLIT: f64 = 0.2;
/// What grazes loses so much of its speed along the face for its speed into it.
const RUBS: f64 = 0.3;
/// The last part of the thickness, which is gone only when the widest part of the striker is through.
const LAST: f64 = 0.1;

impl Blow {
    pub fn energy(&self) -> f64 {
        0.5 * self.mass * self.velocity.length_squared()
    }

    /// How thick it is so far behind its tip.
    fn thick(&self, behind: f64) -> f64 {
        let r = self.blunt;
        let round = if behind < r { 2.0 * (behind.max(0.0) * (2.0 * r - behind)).sqrt() } else { 2.0 * r };
        (round + (behind - 0.8 * r).max(0.0) * BEVEL).min(self.wide)
    }

    /// How much of it has come through a plane when its tip is so far beyond, m2.
    fn area(&self, behind: f64) -> f64 {
        let thick = self.thick(behind);
        let round = thick.min(2.0 * self.blunt);
        // The straight part, two half circles at its ends, and between those halves whatever is thicker than they are.
        (self.wide - 2.0 * self.blunt) * thick + PI / 4.0 * round * round + 2.0 * self.blunt * (thick - round)
    }

    fn check(&self) -> Result<(), String> {
        let Self { velocity, mass, wide, blunt, edge } = *self;
        if !(velocity.is_finite() && edge.is_finite() && mass.is_finite() && wide.is_finite()) {
            return Err("a blow isn't a number".into());
        }
        // Not a number is outside too.
        if mass < 0.0 || wide < 1e-4 || !(0.0..=wide / 2.0 * (1.0 + 1e-9)).contains(&blunt) {
            return Err("a blow has a mass, is at least 0.1 mm wide, and at most half as blunt as it is wide".into());
        }
        if edge.length_squared() < 1e-12 && 2.0 * blunt < wide * (1.0 - 1e-9) {
            return Err("only a ball strikes without saying which way its edge lies".into());
        }
        Ok(())
    }
}

impl Struck<'_> {
    fn check(&self) -> Result<(), String> {
        self.material.check()?;
        let way = |way: DVec3| way.is_finite() && way.length_squared() > 1e-12;
        let size = |size: f64| size.is_finite() && size > 0.0;
        match way(self.face) && way(self.grain) && size(self.thick) && size(self.long) {
            true => Ok(()),
            false => Err("a struck piece needs a face, a grain, a thickness and a length".into()),
        }
    }

    /// How far the tip gets on a way that meets so many times the thickness, and what energy is left behind the far side.
    /// `along` says how far this is a blade that splits along the grain.
    fn dig(&self, blow: &Blow, way: &Way, along: f64, energy: f64, longer: f64) -> (f64, Option<f64>) {
        let Material { density, strength, toughness, fails, .. } = self.material;
        let opened = if *fails == Fails::Splits { 1.0 - (1.0 - OPENED) * along } else { 1.0 };
        let push = strength.crushing * 1e6 * way.push * opened;
        let tear = (toughness.across + (toughness.along - toughness.across) * along) * blow.wide;
        let far = self.thick * longer;
        // Something round is through when its widest part is.
        let end = far + blow.blunt;
        let (mut tip, mut energy) = (0.0, energy);
        // What it meets with its tip there, N.
        let force = |tip: f64| {
            let thick = blow.thick(tip);
            let area = blow.area(tip) - blow.area(tip - far);
            // How much lies behind its front, on average.
            let behind = far - ((tip - blow.blunt).max(0.0) + tip.min(far)) / 2.0;
            let back = (behind.max(0.0) / (way.burst * thick)).min(1.0).sqrt();
            let flaws = way.flaws.map_or(1.0, |at| (1.0 + thick / at).sqrt());
            let tears = if tip < far { tear } else { 0.0 };
            (area, area * push * back / flaws + tears)
        };
        let coarse = blow.blunt.max(blow.wide * 1e-3);
        while tip < end {
            // Near its tip a ball gets wider quickly, so the first steps are small and grow.
            let mut step = (tip.max(coarse) / 16.0).min(tip / 3.0 + coarse * 1e-5);
            if tip < far {
                let burst = way.burst * blow.thick(tip + step);
                step = step.min((far - tip - burst).max(burst / 16.0).max(far / 64.0));
            }
            step = step.min(end - tip);
            let (area, middle) = force(tip + step / 2.0);
            let loss = middle * step;
            let thrown = area * way.throw * density * step / blow.mass;
            let left = (energy * (1.0 - thrown) - loss) / (1.0 + thrown);
            if left <= 0.0 {
                // It stops within this step. The force in it goes in a straight line from its start through its middle, and
                // what it throws aside falls away with its energy.
                let first = if middle > 0.0 { (force(tip).1 / middle).min(2.0) } else { 1.0 };
                let begins = loss * first + energy * thrown;
                let bends = 4.0 * loss * (1.0 - first) * energy;
                let part = 2.0 * energy / (begins + (begins * begins + bends).max(0.0).sqrt());
                let tip = tip + step * part.min(1.0);
                let most = (1.0 - LAST) * far;
                let last = (LAST * far * (tip - most) / (end - most)).min(0.99 * LAST * far);
                return ((if tip < most { tip } else { most + last }) / longer, None);
            }
            energy = left;
            tip += step;
        }
        (self.thick, Some(energy))
    }

    /// Strikes it once.
    pub fn strike(&self, blow: &Blow) -> Result<Outcome, String> {
        blow.check()?;
        self.check()?;
        let came = blow.energy();
        let speed = blow.velocity.length();
        let face = self.face.normalize();
        let into = blow.velocity.dot(face);
        let outcome = |end, depth, velocity: DVec3, split| {
            let thick = if depth > 0.0 { blow.thick(depth) } else { 0.0 };
            let front = if depth > 0.0 { blow.wide - 2.0 * blow.blunt + thick.min(2.0 * blow.blunt) } else { 0.0 };
            let wider = self.material.fails.way().spread * (self.thick / (3.0 * blow.wide)).min(1.0);
            let back = if end == End::Through { blow.wide * (1.0 + wider) } else { 0.0 };
            let taken = (came - 0.5 * blow.mass * velocity.length_squared()).max(0.0);
            Outcome { end, depth, front, back, split, velocity, taken }
        };
        // It only slides along, or it is nothing that could strike.
        if came <= 0.0 || into.abs() <= speed * 1e-9 {
            return Ok(outcome(End::Bounced, 0.0, blow.velocity, 0.0));
        }
        let way = self.material.fails.way();
        // Does the cut lie along the fibres, or through them? The less it moves square to its edge, the less it cuts at all.
        let cut = blow.edge.normalize_or_zero().cross(blow.velocity / speed);
        let through = cut.dot(self.grain.normalize());
        let along = (cut.length_squared() - through * through).max(0.0) * (1.0 - 2.0 * blow.blunt / blow.wide).max(0.0);
        let split = |taken: f64| match self.material.fails {
            Fails::Splits if along > 0.0 => {
                let per_metre = self.material.toughness.along.max(1.0) * blow.wide;
                (INTO_SPLIT * taken * along / per_metre).min(self.long)
            }
            _ => 0.0,
        };

        // With its speed into the face alone: if that doesn't bury it, it is off again.
        let square = into.abs();
        let (depth, left) = self.dig(blow, &way, along, 0.5 * blow.mass * square * square, 1.0);
        let held = way.holds.0 * blow.wide + way.holds.1 * blow.blunt;
        if left.is_none() && depth < held {
            let springs = (way.spring * square.sqrt() * square.sqrt().sqrt()).min(0.9 * square) * (1.0 - depth / held);
            let beside = blow.velocity - face * into;
            let rubbed = (RUBS * (square + springs)).min(beside.length());
            let velocity = beside - beside.normalize_or_zero() * rubbed - face * into.signum() * springs;
            let mut outcome = outcome(End::Bounced, depth, velocity, 0.0);
            outcome.split = split(outcome.taken);
            return Ok(outcome);
        }
        Ok(match self.dig(blow, &way, along, came, speed / square) {
            (depth, None) => outcome(End::Stuck, depth, DVec3::ZERO, split(came)),
            (depth, Some(left)) => {
                let velocity = blow.velocity * (left / came).sqrt().min(1.0);
                outcome(End::Through, depth, velocity, split(came - left))
            }
        })
    }
}

/// Strikes one piece after another, each with what the last one left. It ends where the striker doesn't get through.
pub fn strike_all(mut blow: Blow, pieces: &[Struck]) -> Result<Vec<Outcome>, String> {
    let mut outcomes = vec![];
    for piece in pieces {
        let outcome = piece.strike(&blow)?;
        outcomes.push(outcome);
        if outcome.end != End::Through {
            break;
        }
        blow.velocity = outcome.velocity;
    }
    Ok(outcomes)
}
