//! What a rope, a cable, a chain or a vine is made of and how. Only these numbers tell them apart.

use crate::ClothError;
use serde::Deserialize;
use std::f64::consts::PI;

/// How a kind of line is made, from a `*.line.ron` file.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LineKind {
    /// What it is made of: a word of `assets/materials`. Whoever has the material's numbers gives them to
    /// [`LineKind::line`].
    pub of: String,
    /// Metres across.
    pub thick: f64,
    /// How much of a full round bar of this thickness it is, 1 for all of it. The links of a chain lie side by side and
    /// are more than one bar of their wire.
    pub filled: f64,
    /// Metres across of one strand. The strands slide on each other, so each bends by itself. 0 for links, which turn.
    pub strand: f64,
    /// How well it holds on to what it lies on: the pull along the floor that it bears, in parts of its weight.
    pub rub: f64,
}

/// A line by the metre.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    /// kg/m
    pub weight: f64,
    /// Metres across.
    pub thick: f64,
    /// How hard it is to bend, N m2: it needs this moment for a curve of 1 m radius.
    pub bend: f64,
    /// As in [`LineKind`].
    pub rub: f64,
}

impl LineKind {
    /// Reads a file, or says what is wrong with it.
    pub fn read(text: &str) -> Result<Self, ClothError> {
        let kind: Self = ron::from_str(text).map_err(|error| ClothError::Invalid(error.to_string()))?;
        let Self { of, thick, filled, strand, rub } = &kind;
        if of.is_empty() {
            return Err(ClothError::Invalid("a line has to say what it is made of".into()));
        }
        // The most is there for a number in the wrong unit, such as millimetres for metres.
        for (what, number, least, most) in [
            ("thick", *thick, 1e-4, 1.0),
            ("filled", *filled, 0.01, 4.0),
            ("strand", *strand, 0.0, *thick),
            ("rub", *rub, 0.0, 10.0),
        ] {
            if !(least..=most).contains(&number) {
                return Err(ClothError::Invalid(format!("`{what}` of a line is from {least} to {most}, not {number}")));
            }
        }
        Ok(kind)
    }

    /// By the metre, of a material with this density, kg/m3, and stiffness, GPa.
    pub fn line(&self, density: f64, stiffness: f64) -> Line {
        let full = self.filled * self.thick * self.thick;
        Line {
            weight: density * full * PI / 4.0,
            thick: self.thick,
            bend: stiffness * 1e9 * full * self.strand * self.strand * PI / 64.0,
            rub: self.rub,
        }
    }
}

impl Line {
    pub(crate) fn check(&self) -> Result<(), ClothError> {
        let Self { weight, thick, bend, rub } = *self;
        for (what, number, zero) in
            [("weight", weight, false), ("thickness", thick, false), ("bend", bend, true), ("rub", rub, true)]
        {
            if !(number.is_finite() && (number > 0.0 || zero && number == 0.0)) {
                return Err(ClothError::Invalid(format!("the {what} of a line can't be {number}")));
            }
        }
        Ok(())
    }
}
