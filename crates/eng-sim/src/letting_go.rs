//! Whatever holds a load is stretched or bent like a spring, and letting go sets that free: rule 10 of
//! `docs/specs/BREAKING.md`. Plain sums for anything long that is pulled or bent. Nothing here asks what the thing is.

use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

/// What swings faster than this, times a second, simply goes straight.
pub const SWINGS: f64 = 15.0;
/// How much of its swing it loses, as a share of what would stop it at once.
const LOSS: f64 = 0.03;

/// How thick it is, m.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Section {
    Round(f64),
    /// It bends over the second.
    Flat(f64, f64),
    /// Of any other form, such as a tube, by what matters about it: its area, m², how much it resists being bent (its
    /// second moment of area, m⁴), and how far it is from its middle to where it is bent the most, m.
    Other {
        area: f64,
        stiff: f64,
        half: f64,
    },
}

impl Section {
    pub(crate) fn is_sound(self) -> bool {
        let fine = |number: f64| number > 0.0 && number.is_finite();
        match self {
            Self::Round(thick) => fine(thick),
            Self::Flat(wide, thick) => fine(wide) && fine(thick),
            Self::Other { area, stiff, half } => fine(area) && fine(stiff) && fine(half),
        }
    }

    /// From its middle to its outside, on average, m.
    pub fn radius(self) -> f64 {
        (self.area() / PI).sqrt()
    }

    /// m².
    pub fn area(self) -> f64 {
        match self {
            Self::Round(thick) => PI * thick * thick / 4.0,
            Self::Flat(wide, thick) => wide * thick,
            Self::Other { area, .. } => area,
        }
    }

    /// How much it resists being bent, m⁴.
    pub(crate) fn stiff(self) -> f64 {
        match self {
            Self::Round(thick) => PI * thick.powi(4) / 64.0,
            Self::Flat(wide, thick) => wide * thick.powi(3) / 12.0,
            Self::Other { stiff, .. } => stiff,
        }
    }

    /// From its middle to where it is bent the most, m.
    pub(crate) fn half(self) -> f64 {
        match self {
            Self::Round(thick) | Self::Flat(_, thick) => thick / 2.0,
            Self::Other { half, .. } => half,
        }
    }
}

/// How it is held and where its load is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Way {
    /// Along its length.
    #[default]
    Pulled,
    /// Bent: held at both ends, with the load in the middle.
    Middle,
    /// Bent: held at both ends, with the load all along it.
    Spread,
    /// Bent: held at one end, with the load at the other.
    End,
}

impl Way {
    pub(crate) fn is_pulled(&self) -> bool {
        *self == Self::Pulled
    }

    /// The bend is the load times the length times the first. Where it gives the most, that is load x length³ / (the second
    /// x stiffness).
    fn bends(self) -> Option<(f64, f64)> {
        match self {
            Self::Pulled => None,
            Self::Middle => Some((0.25, 48.0)),
            Self::Spread => Some((0.125, 76.8)),
            Self::End => Some((1.0, 3.0)),
        }
    }

    /// How far the load went on average, as a share of the most that it gave.
    fn mean(self) -> f64 {
        if self == Self::Spread { 0.64 } else { 1.0 }
    }

    /// How much of its weight moves with the place where the load is.
    fn moves(self) -> f64 {
        match self {
            Self::Pulled => 1.0 / 3.0,
            Self::Middle | Self::Spread => 0.5,
            Self::End => 0.25,
        }
    }
}

/// Something long that holds a load.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Member {
    pub section: Section,
    /// m.
    pub long: f64,
    pub way: Way,
    /// Pa.
    pub stiffness: f64,
    /// kg/m³.
    pub density: f64,
}

/// What a load has put into it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stored {
    /// J.
    pub energy: f64,
    /// How far it gave where it gave the most, m.
    pub gave: f64,
    /// How fast a torn end springs back, m/s. Only for what is drawn.
    pub speed: f64,
}

impl Stored {
    pub(crate) fn is_nothing(&self) -> bool {
        *self == Self::default()
    }

    /// What is left of it once tearing has taken so many J. Less than that, and nothing springs back.
    pub fn after(self, tearing: f64) -> Self {
        let left = (self.energy - tearing.max(0.0)).max(0.0);
        let share = if self.energy > 0.0 { left / self.energy } else { 0.0 };
        Self { energy: left, speed: self.speed * share.sqrt(), ..self }
    }
}

impl Member {
    /// Newtons for each metre that it gives.
    pub fn spring(&self) -> f64 {
        let Self { section, long, way, stiffness, .. } = *self;
        way.bends().map_or(stiffness * section.area() / long, |(_, by)| by * stiffness * section.stiff() / long.powi(3))
    }

    /// Under a load of this many N. Whoever asks caps it at the strength.
    pub fn under(&self, load: f64) -> Stored {
        let load = load.max(0.0);
        let gave = load / self.spring();
        let wave = (self.stiffness * self.density).sqrt();
        let (area, stiff) = (self.section.area(), self.section.stiff());
        let speed = match self.way.bends() {
            None => load / area / wave,
            Some((share, _)) => {
                let stress = load * self.long * share * self.section.half() / stiff;
                stress / wave * (stiff / area).sqrt() / self.section.half()
            }
        };
        Stored { energy: load * gave * self.way.mean() / 2.0, gave, speed }
    }

    /// The load, N, that bends it with so many N m. `None` if it is pulled.
    pub fn bent_by(&self, bend: f64) -> Option<f64> {
        self.way.bends().map(|(share, _)| bend / (share * self.long))
    }

    /// The load, N, at which the stress somewhere in it is this much, Pa.
    pub fn load_at(&self, stress: f64) -> f64 {
        let Self { section, long, way, .. } = *self;
        way.bends()
            .map_or(stress * section.area(), |(share, _)| stress * section.stiff() / (section.half() * long * share))
    }

    /// How often it would swing by itself, times a second, with so many kg more where the load is.
    pub fn swings(&self, carries: f64) -> f64 {
        let moves = self.way.moves() * self.density * self.section.area() * self.long + carries;
        (self.spring() / moves).sqrt() / (2.0 * PI)
    }
}

/// Where the loaded place is, as it goes from how far it gave to how far it gives now. One damped swing, as a formula, so
/// it needs no steps and looks the same after loading. Drawn only.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Swing {
    pub from: f64,
    pub to: f64,
    /// Times a second.
    pub swings: f64,
}

impl Swing {
    /// So many seconds after the load changed.
    pub fn at(&self, seconds: f64) -> f64 {
        if seconds <= 0.0 {
            return self.from;
        }
        if self.swings > SWINGS {
            return self.to;
        }
        let turned = 2.0 * PI * self.swings * seconds;
        self.to + (self.from - self.to) * libm::cos(turned) * libm::exp(-LOSS * turned)
    }

    /// Whether nobody can see it move any more.
    pub fn rests(&self, seconds: f64) -> bool {
        let turned = 2.0 * PI * self.swings * seconds;
        self.swings > SWINGS || (self.from - self.to).abs() * libm::exp(-LOSS * turned) < 1e-3
    }
}
