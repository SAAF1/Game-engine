//! Data-driven movement descriptors loaded from RON text files.

use crate::error::{AnimError, check_positive, check_range};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// The eight locomotion and posture movements managed by the animation graph.
#[repr(usize)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Movement {
    Idle = 0,
    Walk = 1,
    Run = 2,
    Crouch = 3,
    CrouchWalk = 4,
    Climb = 5,
    Fall = 6,
    Land = 7,
}

impl Movement {
    pub const COUNT: usize = 8;

    pub const ALL: [Movement; Self::COUNT] =
        [Self::Idle, Self::Walk, Self::Run, Self::Crouch, Self::CrouchWalk, Self::Climb, Self::Fall, Self::Land];

    #[inline]
    pub const fn index(self) -> usize {
        self as usize
    }

    #[inline]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Walk => "walk",
            Self::Run => "run",
            Self::Crouch => "crouch",
            Self::CrouchWalk => "crouch_walk",
            Self::Climb => "climb",
            Self::Fall => "fall",
            Self::Land => "land",
        }
    }

    #[inline]
    pub const fn uses_foot_ik(self) -> bool {
        matches!(self, Self::Idle | Self::Walk | Self::Run | Self::Crouch | Self::CrouchWalk | Self::Land)
    }
}

/// How a movement's normalized cycle phase advances each fixed step.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PhaseDriver {
    /// Advances with elapsed time: `phase += dt / length_s`.
    Time,
    /// Advances with horizontal distance walked relative to the ground: `phase += dist_m / stride_m`.
    Distance,
    /// Advances with distance moved along a ladder/climb rail: `phase += dist_m / stride_m`.
    ClimbDistance,
    /// One-shot timer advancing with time and clamping at `1.0`.
    OneShot,
}

/// Normalized cycle interval `[start, end]` during which a foot is planted on the surface.
///
/// Supports wrap-around when `end < start` (e.g. `start = 0.50, end = 0.10`).
/// A full-cycle planted interval is written `start = 0.0, end = 1.0`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StanceInterval {
    pub start: f64,
    pub end: f64,
}

impl StanceInterval {
    pub fn contains(self, phase: f64) -> bool {
        if self.start == 0.0 && self.end == 1.0 {
            return true;
        }
        if self.start < self.end {
            phase >= self.start && phase <= self.end
        } else {
            phase >= self.start || phase <= self.end
        }
    }

    pub fn validate(self, movement: &'static str, foot: &'static str) -> Result<(), AnimError> {
        if !self.start.is_finite() || !self.end.is_finite() {
            return Err(AnimError::InvalidStanceInterval {
                movement,
                foot,
                start: self.start,
                end: self.end,
                reason: "endpoints must be finite",
            });
        }
        if self.start < 0.0 || self.start > 1.0 || self.end < 0.0 || self.end > 1.0 {
            return Err(AnimError::InvalidStanceInterval {
                movement,
                foot,
                start: self.start,
                end: self.end,
                reason: "endpoints must lie in [0.0, 1.0]",
            });
        }
        if self.start == 1.0 && self.end != 0.0 {
            return Err(AnimError::InvalidStanceInterval {
                movement,
                foot,
                start: self.start,
                end: self.end,
                reason: "start must be < 1.0",
            });
        }
        if self.start == self.end {
            return Err(AnimError::InvalidStanceInterval {
                movement,
                foot,
                start: self.start,
                end: self.end,
                reason: "interval cannot be empty (start == end)",
            });
        }
        Ok(())
    }

    fn overlaps(self, other: Self) -> bool {
        if (self.start == 0.0 && self.end == 1.0) || (other.start == 0.0 && other.end == 1.0) {
            return true;
        }
        let segs = |iv: Self| -> [(f64, f64); 2] {
            if iv.start < iv.end { [(iv.start, iv.end), (0.0, 0.0)] } else { [(iv.start, 1.0), (0.0, iv.end)] }
        };
        for (a0, a1) in segs(self) {
            if a1 <= a0 {
                continue;
            }
            for (b0, b1) in segs(other) {
                if b1 <= b0 {
                    continue;
                }
                if a0 < b1 && b0 < a1 {
                    return true;
                }
            }
        }
        false
    }
}

/// Complete text-authored description of one movement cycle.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MovementDesc {
    pub id: Movement,
    pub length_s: f64,
    pub stride_m: f64,
    pub looping: bool,
    pub driver: PhaseDriver,
    pub left_foot_down: Vec<StanceInterval>,
    pub right_foot_down: Vec<StanceInterval>,
    pub pelvis_height_offset_m: f64,
    pub torso_lean_rad: f64,
    pub leg_swing_rad: f64,
    pub arm_swing_rad: f64,
    pub pelvis_bob_m: f64,
    pub foot_lift_m: f64,
    pub knee_bend_rad: f64,
    pub elbow_bend_rad: f64,
}

impl MovementDesc {
    pub fn from_ron(src: &str) -> Result<Self, AnimError> {
        let desc: Self = ron::from_str(src).map_err(|e| AnimError::RonParse(e.to_string()))?;
        desc.validate()?;
        Ok(desc)
    }

    pub fn validate(&self) -> Result<(), AnimError> {
        let name = self.id.name();
        check_positive("length_s", self.length_s)?;
        if !self.stride_m.is_finite() || self.stride_m < 0.0 {
            return Err(AnimError::InvalidMovementConfig {
                movement: name,
                reason: "stride_m must be finite and >= 0",
            });
        }
        if matches!(self.driver, PhaseDriver::Distance | PhaseDriver::ClimbDistance) && self.stride_m <= 0.0 {
            return Err(AnimError::InvalidMovementConfig {
                movement: name,
                reason: "distance-driven movements must have stride_m > 0",
            });
        }
        if matches!(self.driver, PhaseDriver::OneShot) && self.looping {
            return Err(AnimError::InvalidMovementConfig {
                movement: name,
                reason: "one-shot movements must have looping = false",
            });
        }
        validate_intervals(name, "left", &self.left_foot_down)?;
        validate_intervals(name, "right", &self.right_foot_down)?;

        check_range("pelvis_height_offset_m", self.pelvis_height_offset_m, -0.60, 0.30)?;
        check_range("torso_lean_rad", self.torso_lean_rad, -1.2, 1.2)?;
        check_range("leg_swing_rad", self.leg_swing_rad, 0.0, 1.6)?;
        check_range("arm_swing_rad", self.arm_swing_rad, 0.0, 1.6)?;
        check_range("pelvis_bob_m", self.pelvis_bob_m, 0.0, 0.25)?;
        check_range("foot_lift_m", self.foot_lift_m, 0.0, 0.50)?;
        check_range("knee_bend_rad", self.knee_bend_rad, 0.0, 2.2)?;
        check_range("elbow_bend_rad", self.elbow_bend_rad, 0.0, 2.2)?;
        Ok(())
    }

    #[inline]
    pub fn is_left_foot_down(&self, phase: f64) -> bool {
        self.left_foot_down.iter().any(|iv| iv.contains(phase))
    }

    #[inline]
    pub fn is_right_foot_down(&self, phase: f64) -> bool {
        self.right_foot_down.iter().any(|iv| iv.contains(phase))
    }
}

fn validate_intervals(
    movement: &'static str,
    foot: &'static str,
    intervals: &[StanceInterval],
) -> Result<(), AnimError> {
    for (i, iv) in intervals.iter().enumerate() {
        iv.validate(movement, foot)?;
        for other in &intervals[i + 1..] {
            if iv.overlaps(*other) {
                return Err(AnimError::InvalidStanceInterval {
                    movement,
                    foot,
                    start: iv.start,
                    end: iv.end,
                    reason: "stance intervals overlap",
                });
            }
        }
    }
    Ok(())
}

/// Validated collection containing exactly one descriptor for every [`Movement`].
#[derive(Clone, Debug, PartialEq)]
pub struct MovementSet {
    entries: [MovementDesc; Movement::COUNT],
}

const BUILTIN_MOVEMENT_RONS: [&str; Movement::COUNT] = [
    include_str!("../data/movements/idle.ron"),
    include_str!("../data/movements/walk.ron"),
    include_str!("../data/movements/run.ron"),
    include_str!("../data/movements/crouch.ron"),
    include_str!("../data/movements/crouch_walk.ron"),
    include_str!("../data/movements/climb.ron"),
    include_str!("../data/movements/fall.ron"),
    include_str!("../data/movements/land.ron"),
];

impl MovementSet {
    /// Loads and validates the built-in movement RON files embedded from `data/movements/`.
    pub fn builtin() -> Result<Self, AnimError> {
        Self::from_ron_slice(&BUILTIN_MOVEMENT_RONS)
    }

    /// Parses and validates a list of movement RON documents, requiring each of the 8 movements exactly once.
    pub fn from_ron_slice(sources: &[&str]) -> Result<Self, AnimError> {
        let mut parsed = Vec::with_capacity(sources.len());
        for src in sources {
            parsed.push(MovementDesc::from_ron(src)?);
        }
        Self::from_vec(parsed)
    }

    /// Loads `<dir>/<movement>.ron` for each of the 8 movements and validates the resulting set.
    pub fn load_from_dir(dir: &Path) -> Result<Self, AnimError> {
        let mut parsed = Vec::with_capacity(Movement::COUNT);
        for m in Movement::ALL {
            let path = dir.join(format!("{}.ron", m.name()));
            let text = std::fs::read_to_string(&path)
                .map_err(|e| AnimError::Io { path: path.display().to_string(), reason: e.to_string() })?;
            let desc = MovementDesc::from_ron(&text)?;
            if desc.id != m {
                return Err(AnimError::MovementSetMismatch {
                    reason: format!("file `{}` defines movement `{}` instead", path.display(), desc.id.name()),
                });
            }
            parsed.push(desc);
        }
        Self::from_vec(parsed)
    }

    pub fn from_vec(descs: Vec<MovementDesc>) -> Result<Self, AnimError> {
        let mut slots: [Option<MovementDesc>; Movement::COUNT] = std::array::from_fn(|_| None);
        for desc in descs {
            desc.validate()?;
            let idx = desc.id.index();
            if slots[idx].is_some() {
                return Err(AnimError::MovementSetMismatch {
                    reason: format!("duplicate movement descriptor `{}`", desc.id.name()),
                });
            }
            slots[idx] = Some(desc);
        }
        let mut missing = Vec::new();
        for (i, slot) in slots.iter().enumerate() {
            if slot.is_none() {
                missing.push(Movement::ALL[i].name());
            }
        }
        if !missing.is_empty() {
            return Err(AnimError::MovementSetMismatch {
                reason: format!("missing movement descriptors: {}", missing.join(", ")),
            });
        }
        Ok(Self { entries: slots.map(|s| s.expect("validated non-empty")) })
    }

    #[inline]
    pub fn get(&self, m: Movement) -> &MovementDesc {
        &self.entries[m.index()]
    }

    pub fn all(&self) -> &[MovementDesc; Movement::COUNT] {
        &self.entries
    }
}
