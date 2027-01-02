//! What a blow does to a piece: how deep it goes, whether it sticks, bounces or gets through, and how fast it goes on.
//!
//! Nothing here knows a weapon or a material. Each kind of failing has a few numbers of its own, set once against real
//! trials: `docs/research/breaking/expected-blows.md`.

pub mod bits;

use crate::snapping::Fill;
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
    /// How hard it is to bend or stretch along the grain, GPa: Young's modulus. It says how much a held piece takes before a
    /// blow breaks it, and how fast it springs back.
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
    /// What is held snaps at it.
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
    #[serde(default)]
    pub face: Face,
}

/// How a torn face is uneven.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Face {
    /// Long ones along the grain, as in wood.
    #[default]
    Splinters,
    /// Low lumps with grains on them, as in stone.
    Crumbs,
    /// A few smooth slants with sharp corners, as in glass.
    Shards,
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
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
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
    #[serde(default)]
    pub edge: DVec3,
    /// How high its front is, square to its edge, m, if that is flat: the end of a beam, or a whole cart. Never more than
    /// `wide`. 0 is an edge or a ball.
    #[serde(default, skip_serializing_if = "is_edge")]
    pub high: f64,
}

fn is_edge(high: &f64) -> bool {
    *high == 0.0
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

/// How a struck piece is held, so that it can also be bent: see [`Struck::strike_held`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    /// How wide the piece is, square to its grain and its face, m.
    pub wide: f64,
    /// How far it is from the blow to what holds the piece, one way along the grain and the other, m. Infinite if nothing
    /// does on that side.
    pub arms: [f64; 2],
}

/// How a piece bends under a push at the place of the blow.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Bending {
    pub wide: f64,
    /// Where nothing has struck it yet, m.
    pub thick: f64,
    /// The moment there for each newton, m.
    pub lever: f64,
    /// How much of its length is bent, m.
    pub long: f64,
    /// How much it is weaker than an untouched one, at its weakest place and with the moment that this has: 1 is as strong.
    pub bears: f64,
    /// How much of a box as big as that it fills.
    pub fill: Fill,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum End {
    /// It is off again, or drops down.
    Bounced,
    Stuck,
    Through,
    /// It went along under the face and came out again on the same side.
    Ploughed,
}

/// What became of both.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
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
    /// The piece broke in two, across its grain. Only what is held is ever bent so far.
    #[serde(default)]
    pub snaps: bool,
}

/// How far a tip got.
struct Dug {
    /// Square to the face, m.
    depth: f64,
    /// What energy is left behind the far side, if it got there.
    left: Option<f64>,
    /// The most it was pushed back with, N.
    peak: f64,
}

/// How a kind of failing answers. Set against the trials of 1834 for wood, walls and sand, and against two formulas for
/// iron plates, never per material.
struct Way {
    /// What a wide front has to push against, as so many times the strength.
    push: f64,
    /// What is four times as strong pushes back only 4 to the power of this as much. 1 is in step with its strength.
    grows: f64,
    /// What is narrower than this meets more, and a tip far more, as what lies around it can't give way, m.
    narrow: f64,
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
        let (push, grows, narrow, throw, flaws, burst, spring, holds, spread) = match self {
            Self::Splits => (1.08, 1.0, 0.0, 0.55, None, 1.0, 0.3, (0.0, 1.0), 1.2),
            Self::Shatters => (1.0, 0.25, 0.03, 0.27, Some(0.05), 0.7, 0.4, (1.0, 0.0), 2.0),
            Self::Dents => (6.2, 1.0, 0.0, 0.12, None, 0.35, 0.6, (0.5, 0.0), 0.2),
            Self::Tears => (0.8, 1.0, 0.0, 0.53, None, 0.5, 0.0, (0.0, 1.0), 0.0),
        };
        Way { push, grows, narrow, throw, flaws, burst, spring, holds, spread }
    }
}

/// How strong the stone is that the numbers of what shatters are set for, MPa.
const STONE: f64 = 80.0;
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
/// kg/m3. Nobody says how long a striker is. It is at least as long as if it were of iron.
const HEAVY: f64 = 7850.0;
/// A shaft is at most so many times as long as it is wide, if it were of iron. An arrow comes to 8, a bullet to 3.
const SHAFT: f64 = 20.0;
/// The sides of a hole press on what follows the tip, and rub: by so many times the push that made the hole. Set so that an
/// arrow stays in a board of an inch.
const GRIPS: f64 = 0.12;
/// What is more slender than so many times its width turns over in something loose, and then meets it with its side. It has
/// begun to after the first number of widths, and lies across after both.
const SLENDER: f64 = 1.7;
const TURNS: (f64, f64) = (3.0, 5.0);
const ACROSS: f64 = 0.8;
/// So much of what something limp has stored goes back into what it threw back.
const GIVES_BACK: f64 = 0.5;
/// With less than this share of its section left, a piece snaps of nothing.
pub(crate) const LEAST: f64 = 0.12;

impl Blow {
    pub fn energy(&self) -> f64 {
        0.5 * self.mass * self.velocity.length_squared()
    }

    pub(crate) fn is_ball(&self) -> bool {
        self.high == 0.0 && 2.0 * self.blunt >= self.wide * (1.0 - 1e-9)
    }

    /// How thick it is so far behind its tip.
    pub(crate) fn thick(&self, behind: f64) -> f64 {
        if self.high > 0.0 {
            return if behind > 0.0 { self.high } else { 0.0 };
        }
        let r = self.blunt;
        let round = if behind < r { 2.0 * (behind.max(0.0) * (2.0 * r - behind)).sqrt() } else { 2.0 * r };
        (round + (behind - 0.8 * r).max(0.0) * BEVEL).min(self.wide)
    }

    /// How much of it has come through a plane when its tip is so far beyond, m2.
    fn area(&self, behind: f64) -> f64 {
        let thick = self.thick(behind);
        if self.high > 0.0 {
            return self.wide * thick;
        }
        let round = thick.min(2.0 * self.blunt);
        // The straight part, two half circles at its ends, and between those halves whatever is thicker than they are.
        (self.wide - 2.0 * self.blunt) * thick + PI / 4.0 * round * round + 2.0 * self.blunt * (thick - round)
    }

    /// How long it is at least, as so many times its width. Nothing flat is long by this, for its edge is as long as it is
    /// wide. `None` if it would be far too long: then most of its weight is no shaft, but something thick or an arm behind
    /// its tip.
    fn slender(&self) -> Option<f64> {
        Some(self.mass / (HEAVY * PI / 4.0 * self.wide.powi(3))).filter(|long| *long <= SHAFT)
    }

    pub(crate) fn check(&self) -> Result<(), String> {
        let Self { velocity, mass, wide, blunt, edge, high } = *self;
        if !(velocity.is_finite() && edge.is_finite() && mass.is_finite() && wide.is_finite()) {
            return Err("a blow isn't a number".into());
        }
        // Not a number is outside too.
        if mass < 0.0 || wide < 1e-4 || !(0.0..=wide / 2.0 * (1.0 + 1e-9)).contains(&blunt) {
            return Err("a blow has a mass, is at least 0.1 mm wide, and at most half as blunt as it is wide".into());
        }
        if !(0.0..=wide * (1.0 + 1e-9)).contains(&high) {
            return Err("the front of a blow is at most as high as it is wide".into());
        }
        if edge.length_squared() < 1e-12 && !self.is_ball() {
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

    /// How far the tip gets on a way that meets so many times the thickness. `along` says how far this is a blade that
    /// splits along the grain.
    fn dig(&self, blow: &Blow, all: &Blow, way: &Way, along: f64, energy: f64, longer: f64) -> Dug {
        let Material { density, strength, toughness, fails, .. } = self.material;
        let opened = if *fails == Fails::Splits { 1.0 - (1.0 - OPENED) * along } else { 1.0 };
        // Set for hard stone.
        let eases = (strength.crushing / STONE).powf(way.grows - 1.0);
        // Never so much that something narrower would go less deep.
        let narrow = (way.narrow / blow.wide).hypot(1.0);
        let push = strength.crushing * eases * 1e6 * way.push * opened * narrow;
        let tear = (toughness.across + (toughness.along - toughness.across) * along) * blow.wide;
        let far = self.thick * longer;
        // Something round is through when its widest part is.
        let end = far + blow.blunt;
        let (mut tip, mut energy, mut peak) = (0.0, energy, 0.0_f64);
        let tumbles =
            if *fails == Fails::Tears { ACROSS * (all.slender().unwrap_or(0.0) - SLENDER).max(0.0) } else { 0.0 };
        // What it meets with its tip there, N.
        let force = |tip: f64| {
            let thick = blow.thick(tip);
            let turned = ((tip / blow.wide - TURNS.0) / TURNS.1).clamp(0.0, 1.0);
            let area = (blow.area(tip) - blow.area(tip - far)) * (1.0 + tumbles * turned);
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
            peak = peak.max(middle + 2.0 * energy * thrown / step);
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
                return Dug { depth: (if tip < most { tip } else { most + last }) / longer, left: None, peak };
            }
            energy = left;
            tip += step;
        }
        // What is long still has to come through behind its tip, and the sides of the hole hold on to it.
        let behind = (all.slender().unwrap_or(0.0) - 1.0).max(0.0) * all.wide - far;
        let rubs = GRIPS * push * PI * blow.wide * far * behind.max(0.0);
        if rubs >= energy {
            return Dug { depth: (1.0 - 0.01 * LAST) * self.thick, left: None, peak };
        }
        Dug { depth: self.thick, left: Some(energy - rubs), peak }
    }

    /// Strikes it once. Nothing holds it, so nothing bends it.
    pub fn strike(&self, blow: &Blow) -> Result<Outcome, String> {
        Ok(self.crush(blow, blow)?.0)
    }

    /// The same for a piece that something holds. A blow can snap it, and one that is limp can give way and stay whole.
    pub fn strike_held(&self, blow: &Blow, span: &Span) -> Result<Outcome, String> {
        let [a, b] = span.arms;
        if !(a >= 0.0 && b >= 0.0 && span.wide.is_finite() && span.wide > 0.0) {
            return Err("a held piece needs a width and two arms".into());
        }
        let (lever, long) = match (a.is_finite(), b.is_finite()) {
            (true, true) => (if a + b > 0.0 { a * b / (a + b) } else { 0.0 }, a + b),
            (false, false) => (0.0, 0.0),
            _ => (a.min(b), a.min(b)),
        };
        let outcome = self.strike_bending(
            blow,
            blow,
            &Bending { wide: span.wide, thick: self.thick, lever, long, bears: 1.0, fill: Fill::BOX },
        )?;
        Ok(outcome.0)
    }

    /// What a push takes that breaks it there, and what is stored in it by then: N and J. `None` if it can't be bent.
    fn breaks(&self, bending: &Bending, reach: f64) -> Option<(f64, f64)> {
        let strength = self.material.strength.bending * 1e6;
        let stiff = self.material.stiffness * 1e9;
        let Bending { wide, thick, bears, fill, .. } = *bending;
        // A quick blow is over before the far ends know of it.
        let part = (reach / bending.long).min(1.0);
        let (lever, long) = (bending.lever * part, bending.long * part);
        if !(strength > 0.0 && lever > 0.0) {
            return None;
        }
        if self.material.fails == Fails::Tears {
            // Too limp to bend, so it is pulled.
            let push = 4.0 * strength * wide * thick * (strength / (2.0 * stiff)).sqrt() * fill.area;
            let stored = wide * thick * long * strength * strength / (2.0 * stiff) * fill.area;
            return Some((push * bears, stored * bears));
        }
        let push = strength * wide * thick * thick / 6.0 / lever * bears * (fill.stiff / fill.half);
        let moment = push * lever;
        Some((push, moment * moment * long / (6.0 * stiff * wide * thick.powi(3) / 12.0 * fill.stiff)))
    }

    /// `thick` is what is left at the place of the blow. Also whether it was only bent when it broke, and not cut through: then
    /// it broke at the weakest place.
    /// `all` is the whole striker, if only a part of it meets this.
    pub(crate) fn strike_bending(&self, blow: &Blow, all: &Blow, bending: &Bending) -> Result<(Outcome, bool), String> {
        let (mut outcome, peak) = self.crush(blow, all)?;
        let came = blow.energy();
        let speed = blow.velocity.length();
        if peak <= 0.0 {
            return Ok((outcome, false));
        }
        let into = self.face.normalize() * blow.velocity.dot(self.face.normalize());
        let through = outcome.end == End::Through;
        let hole = if through { (outcome.front / bending.wide).min(1.0) } else { 0.0 };
        let limp = self.material.fails == Fails::Tears;
        let (strength, stiff) = (self.material.strength.bending * 1e6, self.material.stiffness * 1e9);
        // How much of its length has moved by the time the blow is over.
        let takes = 2.0 * outcome.depth / (into.length() * (1.0 + outcome.velocity.length() / speed));
        let reach = if limp {
            // That of a sheet, when it has stretched as far as it can.
            let wave = (strength / self.material.density).sqrt();
            bending.long * 2.0 * wave * (strength / (2.0 * stiff)).sqrt() / into.length()
        } else {
            (1.8 * (stiff / self.material.density).sqrt()
                * bending.thick
                * (bending.fill.stiff / bending.fill.area).sqrt()
                * takes)
                .sqrt()
        };
        let on = |outcome: &mut Outcome, taken: f64| {
            outcome.velocity = blow.velocity * (1.0 - taken / came).max(0.0).sqrt();
            outcome.taken = taken.min(came);
        };
        // What tears the rest of the section apart.
        let tears = self.material.toughness.across * bending.wide * self.thick * (1.0 - hole) * bending.fill.area;
        let Some((push, stored)) = self.breaks(bending, reach) else {
            outcome.snaps = through && hole > 1.0 - LEAST;
            return Ok((outcome, false));
        };
        // Either all of it bends, or only as much as has moved by then. It has to be set moving, and a light striker can't give
        // much of its energy to something heavy. Until the push is as big as that, it crushes.
        let square = 0.5 * blow.mass * into.length_squared();
        let snaps = [f64::INFINITY, reach].into_iter().find_map(|reach| {
            let (push, stored) = self.breaks(bending, reach)?;
            let moves = 0.5
                * self.material.density
                * bending.wide
                * bending.thick
                * bending.long.min(reach)
                * bending.fill.area;
            let crushed = square * (push / peak).powi(2);
            let needs = crushed + stored * (1.0 + moves / blow.mass);
            (peak >= push && square >= needs).then_some((push, needs))
        });
        // A flat front presses on so much at once that what it strikes bends long before it is crushed right through.
        let sooner = blow.high > 0.0 && !limp && snaps.is_some_and(|(_, needs)| needs + tears < outcome.taken);
        if through && !sooner {
            // It gives way until the push is as big as it takes to get through. A limp sheet lies around what strikes it, so it
            // tears all around that.
            let needs = if limp { PI * blow.wide * self.thick * strength } else { peak };
            let part = (needs / push).min(1.0);
            let gives = stored * if limp { part.powf(4.0 / 3.0) } else { part * part };
            if came < outcome.taken + gives {
                outcome.back = 0.0;
                if limp {
                    let beside = blow.velocity - into;
                    (outcome.end, outcome.depth, outcome.front) = (End::Bounced, 0.0, 0.0);
                    outcome.velocity = beside - into * GIVES_BACK.sqrt();
                    outcome.taken = came - 0.5 * blow.mass * outcome.velocity.length_squared();
                } else {
                    (outcome.end, outcome.depth) = (End::Stuck, self.thick * (1.0 - 0.01 * LAST));
                    on(&mut outcome, came);
                }
                return Ok((outcome, false));
            }
            outcome.snaps = hole > 1.0 - LEAST || (!limp && peak >= push * (1.0 - hole));
            if outcome.snaps {
                let taken = outcome.taken + stored * (1.0 - hole) + tears;
                on(&mut outcome, taken.min(came));
            }
            return Ok((outcome, false));
        }
        if let Some((push, needs)) = snaps.filter(|_| !limp) {
            outcome.snaps = true;
            outcome.depth *= push / peak;
            let taken = needs + tears;
            if taken < came {
                (outcome.end, outcome.depth) = (End::Through, self.thick);
                outcome.back = outcome.front.max(blow.wide);
            } else {
                outcome.end = End::Stuck;
            }
            on(&mut outcome, taken);
        }
        Ok((outcome, outcome.snaps))
    }

    /// What a blow crushes or cuts, and the most it was pushed back with, N. `all` is the whole striker, if only a part of it
    /// meets this.
    fn crush(&self, blow: &Blow, all: &Blow) -> Result<(Outcome, f64), String> {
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
            Outcome { end, depth, front, back, split, velocity, taken, snaps: false }
        };
        // It only slides along, or it is nothing that could strike.
        if came <= 0.0 || into.abs() <= speed * 1e-9 {
            return Ok((outcome(End::Bounced, 0.0, blow.velocity, 0.0), 0.0));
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
        let Dug { depth, left, peak } = self.dig(blow, all, &way, along, 0.5 * blow.mass * square * square, 1.0);
        let held = way.holds.0 * blow.wide + way.holds.1 * blow.blunt;
        // On its way in and out it ploughs a furrow: with the front of the part that is below the face, half as big as what it
        // stands on when it is in up to its middle.
        let beside = blow.velocity - face * into;
        let ploughs = |springs: f64| {
            let rubbed = (RUBS * (square + springs)).min(beside.length());
            let front = (depth / blow.thick(depth).max(1e-9)).min(1.0);
            let ploughed = peak * front * 2.0 * depth * beside.length() / square;
            let on = (beside.length() - rubbed).powi(2) - 2.0 * ploughed / blow.mass;
            beside.normalize_or_zero() * on.max(0.0).sqrt()
        };
        if left.is_none() && depth < held {
            let springs = (way.spring * square.sqrt() * square.sqrt().sqrt()).min(0.9 * square) * (1.0 - depth / held);
            let velocity = ploughs(springs) - face * into.signum() * springs;
            let mut outcome = outcome(End::Bounced, depth, velocity, 0.0);
            outcome.split = split(outcome.taken);
            return Ok((outcome, peak));
        }
        let on = ploughs(0.0);
        if left.is_none() && on != DVec3::ZERO {
            let mut outcome = outcome(End::Ploughed, depth, on, 0.0);
            outcome.split = split(outcome.taken);
            return Ok((outcome, peak));
        }
        let Dug { depth, left, peak } = self.dig(blow, all, &way, along, came, speed / square);
        let outcome = match left {
            None => outcome(End::Stuck, depth, DVec3::ZERO, split(came)),
            Some(left) => {
                let velocity = blow.velocity * (left / came).sqrt().min(1.0);
                outcome(End::Through, depth, velocity, split(came - left))
            }
        };
        Ok((outcome, peak))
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
