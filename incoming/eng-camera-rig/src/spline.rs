//! Deterministic Catmull-Rom / cubic Hermite cinematic spline rail with safe time lookup.

use serde::{Deserialize, Serialize};

use crate::error::{CameraError, parse_ron, to_ron_pretty};
use crate::math::{Quat, Vec3, smootherstep_c2};

/// One keyframe along a cinematic [`SplineRail`].
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SplineKey {
    /// Timestamp in seconds (strictly increasing along the rail).
    pub time: f64,
    /// Camera world position in metres (`f64`).
    pub position: Vec3,
    /// World point the camera aims at in metres (`f64`).
    pub look_at: Vec3,
    /// Vertical field of view in degrees, strictly within `(1.0, 179.0)`.
    pub fov_deg: f64,
}

/// Evaluated camera state at a point on a [`SplineRail`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SplineSample {
    pub time: f64,
    pub position: Vec3,
    pub look_at: Vec3,
    pub rotation: Quat,
    pub fov_deg: f64,
}

/// Playback behavior when a spline rail reaches its end.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RailWrap {
    #[default]
    Clamp,
    Loop,
    PingPong,
}

/// Validated cubic Hermite / Catmull-Rom keyframe path.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SplineRail {
    pub keys: Vec<SplineKey>,
    #[serde(default)]
    pub wrap: RailWrap,
}

impl SplineRail {
    pub fn new(keys: Vec<SplineKey>, wrap: RailWrap) -> Result<Self, CameraError> {
        let rail = Self { keys, wrap };
        rail.validate()?;
        Ok(rail)
    }

    pub fn from_ron(text: &str) -> Result<Self, CameraError> {
        let rail: Self = parse_ron(text)?;
        rail.validate()?;
        Ok(rail)
    }

    pub fn to_ron(&self) -> Result<String, CameraError> {
        self.validate()?;
        to_ron_pretty(self)
    }

    pub fn validate(&self) -> Result<(), CameraError> {
        if self.keys.len() < 2 {
            return Err(CameraError::invalid_spline("spline rail requires at least 2 keyframes"));
        }
        for (i, k) in self.keys.iter().enumerate() {
            if !k.time.is_finite() {
                return Err(CameraError::non_finite(format!("spline.keys[{i}].time")));
            }
            if !k.position.is_finite() {
                return Err(CameraError::non_finite(format!("spline.keys[{i}].position")));
            }
            if !k.look_at.is_finite() {
                return Err(CameraError::non_finite(format!("spline.keys[{i}].look_at")));
            }
            if !k.fov_deg.is_finite() {
                return Err(CameraError::non_finite(format!("spline.keys[{i}].fov_deg")));
            }
            if k.fov_deg <= 1.0 || k.fov_deg >= 179.0 {
                return Err(CameraError::out_of_range(
                    format!("spline.keys[{i}].fov_deg"),
                    "must be strictly in (1, 179) degrees",
                ));
            }
            if k.position.distance(k.look_at) <= 1e-6 {
                return Err(CameraError::invalid_spline(format!(
                    "keyframe {i} has look_at coincident with position"
                )));
            }
            if i > 0 && k.time <= self.keys[i - 1].time {
                return Err(CameraError::invalid_spline(format!(
                    "keyframe {i} time ({}) must be strictly greater than previous ({})",
                    k.time,
                    self.keys[i - 1].time
                )));
            }
        }
        Ok(())
    }

    pub fn start_time(&self) -> f64 {
        self.keys.first().map_or(0.0, |k| k.time)
    }

    pub fn end_time(&self) -> f64 {
        self.keys.last().map_or(0.0, |k| k.time)
    }

    pub fn duration(&self) -> f64 {
        self.end_time() - self.start_time()
    }

    /// Evaluates the rail at `time` seconds. Rejects `NaN`/non-finite `time` cleanly with zero panics.
    pub fn sample(&self, time: f64) -> Result<SplineSample, CameraError> {
        if !time.is_finite() {
            return Err(CameraError::non_finite("spline.time"));
        }
        if self.keys.len() < 2 {
            return Err(CameraError::invalid_spline("spline rail requires at least 2 keyframes"));
        }
        let first = &self.keys[0];
        let last = &self.keys[self.keys.len() - 1];
        let span = last.time - first.time;
        if span <= 0.0 || !span.is_finite() {
            return Err(CameraError::invalid_spline("spline duration must be positive"));
        }

        let t = match self.wrap {
            RailWrap::Clamp => time.clamp(first.time, last.time),
            RailWrap::Loop => {
                let rel = time - first.time;
                let wrapped = rel - span * libm::floor(rel / span);
                first.time + wrapped.clamp(0.0, span)
            }
            RailWrap::PingPong => {
                let rel = time - first.time;
                let period = 2.0 * span;
                let m = rel - period * libm::floor(rel / period);
                let folded = if m <= span { m } else { period - m };
                first.time + folded.clamp(0.0, span)
            }
        };

        if t <= first.time {
            return Ok(SplineSample {
                time: first.time,
                position: first.position,
                look_at: first.look_at,
                rotation: Quat::look_rotation(first.look_at - first.position, Vec3::Y),
                fov_deg: first.fov_deg,
            });
        }
        if t >= last.time {
            return Ok(SplineSample {
                time: last.time,
                position: last.position,
                look_at: last.look_at,
                rotation: Quat::look_rotation(last.look_at - last.position, Vec3::Y),
                fov_deg: last.fov_deg,
            });
        }

        let next = self.keys.partition_point(|k| k.time <= t).clamp(1, self.keys.len() - 1);
        let i0 = next - 1;
        let i1 = next;
        let k0 = &self.keys[i0];
        let k1 = &self.keys[i1];
        let seg_dt = k1.time - k0.time;
        let u = ((t - k0.time) / seg_dt).clamp(0.0, 1.0);
        let u2 = u * u;
        let u3 = u2 * u;

        let h00 = 2.0 * u3 - 3.0 * u2 + 1.0;
        let h10 = u3 - 2.0 * u2 + u;
        let h01 = -2.0 * u3 + 3.0 * u2;
        let h11 = u3 - u2;

        let tangent = |idx: usize, field: fn(&SplineKey) -> Vec3| -> Vec3 {
            if idx == 0 || idx + 1 >= self.keys.len() {
                Vec3::ZERO
            } else {
                let prev = &self.keys[idx - 1];
                let next_k = &self.keys[idx + 1];
                (field(next_k) - field(prev)) / (next_k.time - prev.time)
            }
        };

        let eval = |field: fn(&SplineKey) -> Vec3| -> Vec3 {
            let p0 = field(k0);
            let p1 = field(k1);
            let m0 = tangent(i0, field) * seg_dt;
            let m1 = tangent(i1, field) * seg_dt;
            p0 * h00 + m0 * h10 + p1 * h01 + m1 * h11
        };

        let position = eval(|k| k.position);
        let look_at = eval(|k| k.look_at);
        let s = smootherstep_c2(u);
        let fov_deg = k0.fov_deg + (k1.fov_deg - k0.fov_deg) * s;
        let dir = (look_at - position).try_normalize().unwrap_or_else(|| (k1.look_at - k1.position).normalize_or(Vec3::NEG_Z));
        let rotation = Quat::look_rotation(dir, Vec3::Y);

        Ok(SplineSample { time: t, position, look_at, rotation, fov_deg })
    }
}
