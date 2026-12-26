//! Deterministic trauma-based camera shake and damped impulse recoil (zero `std` transcendentals).

use serde::{Deserialize, Serialize};

use crate::error::CameraError;
use crate::math::{Quat, Vec3, smootherstep_c2};
use crate::spring::{SpringParams, Vec3Spring};

/// Configuration for quadratic trauma shake and directional impulse recoil.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShakeConfig {
    /// Linear trauma decay rate per second (`trauma` decays from `1.0` to `0.0` in `1 / decay_per_sec`).
    pub decay_per_sec: f64,
    /// Frequency of smooth 1D gradient noise in Hz.
    pub noise_freq_hz: f64,
    /// Maximum rotational shake `(pitch, yaw, roll)` in radians at `trauma = 1.0`.
    pub max_angle_rad: Vec3,
    /// Maximum translational shake `(x, y, z)` in metres at `trauma = 1.0`.
    pub max_offset_m: Vec3,
    /// Analytical spring governing translational and rotational impulse recoil.
    pub recoil_spring: SpringParams,
}

impl Default for ShakeConfig {
    fn default() -> Self {
        Self {
            decay_per_sec: 1.4,
            noise_freq_hz: 14.0,
            max_angle_rad: Vec3::new(0.045, 0.035, 0.06),
            max_offset_m: Vec3::new(0.08, 0.08, 0.05),
            recoil_spring: SpringParams::new(22.0, 0.72),
        }
    }
}

impl ShakeConfig {
    pub fn validate(&self, field: &str) -> Result<(), CameraError> {
        if !self.decay_per_sec.is_finite() || self.decay_per_sec < 0.0 {
            return Err(CameraError::out_of_range(format!("{field}.decay_per_sec"), "must be finite and >= 0"));
        }
        if !self.noise_freq_hz.is_finite() || self.noise_freq_hz <= 0.0 || self.noise_freq_hz > 200.0 {
            return Err(CameraError::out_of_range(format!("{field}.noise_freq_hz"), "must be in (0, 200] Hz"));
        }
        if !self.max_angle_rad.is_finite()
            || self.max_angle_rad.x < 0.0
            || self.max_angle_rad.y < 0.0
            || self.max_angle_rad.z < 0.0
        {
            return Err(CameraError::out_of_range(format!("{field}.max_angle_rad"), "components must be finite and >= 0"));
        }
        if !self.max_offset_m.is_finite()
            || self.max_offset_m.x < 0.0
            || self.max_offset_m.y < 0.0
            || self.max_offset_m.z < 0.0
        {
            return Err(CameraError::out_of_range(format!("{field}.max_offset_m"), "components must be finite and >= 0"));
        }
        self.recoil_spring.validate(&format!("{field}.recoil_spring"))?;
        Ok(())
    }
}

/// Evaluated local-space camera shake offset for one tick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ShakeOffset {
    pub local_position: Vec3,
    pub local_rotation: Quat,
}

/// Serializable, bit-exact trauma and recoil state.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShakeState {
    pub seed: u64,
    pub trauma: f64,
    pub time: f64,
    pub recoil_pos: Vec3Spring,
    pub recoil_rot: Vec3Spring,
}

impl ShakeState {
    pub const fn new(seed: u64) -> Self {
        Self {
            seed,
            trauma: 0.0,
            time: 0.0,
            recoil_pos: Vec3Spring::new(Vec3::ZERO),
            recoil_rot: Vec3Spring::new(Vec3::ZERO),
        }
    }

    pub fn validate(&self) -> Result<(), CameraError> {
        if !self.trauma.is_finite() || !(0.0..=1.0).contains(&self.trauma) {
            return Err(CameraError::out_of_range("shake.trauma", "must be in [0, 1]"));
        }
        if !self.time.is_finite() {
            return Err(CameraError::non_finite("shake.time"));
        }
        if !self.recoil_pos.value.is_finite()
            || !self.recoil_pos.velocity.is_finite()
            || !self.recoil_rot.value.is_finite()
            || !self.recoil_rot.velocity.is_finite()
        {
            return Err(CameraError::non_finite("shake.recoil"));
        }
        Ok(())
    }

    /// Adds trauma in `[0.0, 1.0]` (clamping accumulated trauma to `1.0`). Rejects out-of-range inputs.
    pub fn add_trauma(&mut self, amount: f64) -> Result<(), CameraError> {
        if !amount.is_finite() {
            return Err(CameraError::non_finite("trauma"));
        }
        if !(0.0..=1.0).contains(&amount) {
            return Err(CameraError::out_of_range("trauma", "must be in [0, 1]"));
        }
        self.trauma = (self.trauma + amount).min(1.0);
        Ok(())
    }

    /// Sets trauma directly to a value in `[0.0, 1.0]`.
    pub fn set_trauma(&mut self, value: f64) -> Result<(), CameraError> {
        if !value.is_finite() {
            return Err(CameraError::non_finite("trauma"));
        }
        if !(0.0..=1.0).contains(&value) {
            return Err(CameraError::out_of_range("trauma", "must be in [0, 1]"));
        }
        self.trauma = value;
        Ok(())
    }

    /// Injects a directional linear (`m/s`) and angular (`rad/s`) impulse kickback into the recoil springs.
    pub fn add_recoil(&mut self, linear_vel: Vec3, angular_vel: Vec3) -> Result<(), CameraError> {
        if !linear_vel.is_finite() {
            return Err(CameraError::non_finite("recoil.linear_vel"));
        }
        if !angular_vel.is_finite() {
            return Err(CameraError::non_finite("recoil.angular_vel"));
        }
        self.recoil_pos.velocity += linear_vel;
        self.recoil_rot.velocity += angular_vel;
        Ok(())
    }

    /// Advances trauma decay and recoil springs by `dt` seconds and evaluates the local camera shake offset.
    pub fn step(&mut self, cfg: &ShakeConfig, dt: f64) -> ShakeOffset {
        self.time += dt;

        // Fast path when completely quiescent (zero trauma and zero recoil energy).
        let recoil_active = self.recoil_pos.value.length_squared() > 1e-18
            || self.recoil_pos.velocity.length_squared() > 1e-18
            || self.recoil_rot.value.length_squared() > 1e-18
            || self.recoil_rot.velocity.length_squared() > 1e-18;

        if self.trauma <= 0.0 && !recoil_active {
            self.recoil_pos.snap(Vec3::ZERO);
            self.recoil_rot.snap(Vec3::ZERO);
            return ShakeOffset { local_position: Vec3::ZERO, local_rotation: Quat::IDENTITY };
        }

        let intensity = self.trauma * self.trauma;
        self.trauma = (self.trauma - cfg.decay_per_sec * dt).max(0.0);

        let (noise_pos, noise_rot) = if intensity > 0.0 {
            let phase = self.time * cfg.noise_freq_hz;
            let n0 = smooth_noise_1d(self.seed.wrapping_add(0x11), phase);
            let n1 = smooth_noise_1d(self.seed.wrapping_add(0x22), phase + 17.3);
            let n2 = smooth_noise_1d(self.seed.wrapping_add(0x33), phase + 31.7);
            let n3 = smooth_noise_1d(self.seed.wrapping_add(0x44), phase + 47.1);
            let n4 = smooth_noise_1d(self.seed.wrapping_add(0x55), phase + 61.9);
            let n5 = smooth_noise_1d(self.seed.wrapping_add(0x66), phase + 79.3);
            (
                Vec3::new(
                    cfg.max_offset_m.x * intensity * n0,
                    cfg.max_offset_m.y * intensity * n1,
                    cfg.max_offset_m.z * intensity * n2,
                ),
                Vec3::new(
                    cfg.max_angle_rad.x * intensity * n3,
                    cfg.max_angle_rad.y * intensity * n4,
                    cfg.max_angle_rad.z * intensity * n5,
                ),
            )
        } else {
            (Vec3::ZERO, Vec3::ZERO)
        };

        let (rec_pos, rec_rot) = if recoil_active {
            (
                self.recoil_pos.step(Vec3::ZERO, cfg.recoil_spring, dt),
                self.recoil_rot.step(Vec3::ZERO, cfg.recoil_spring, dt),
            )
        } else {
            (Vec3::ZERO, Vec3::ZERO)
        };

        let total_pos = noise_pos + rec_pos;
        let total_rot = noise_rot + rec_rot;
        let local_rotation = if total_rot.length_squared() > 1e-24 {
            Quat::from_yaw_pitch_roll(total_rot.y, total_rot.x, total_rot.z)
        } else {
            Quat::IDENTITY
        };

        ShakeOffset { local_position: total_pos, local_rotation }
    }
}

/// Deterministic 1D smooth quintic gradient noise in `[-1, 1]` using integer SplitMix64 hashing (zero trig).
#[inline]
pub fn smooth_noise_1d(seed: u64, x: f64) -> f64 {
    let xi = libm::floor(x);
    let i0 = xi as i64;
    let i1 = i0.wrapping_add(1);
    let t = x - xi;
    let f = smootherstep_c2(t);
    let g0 = grad_1d(seed, i0);
    let g1 = grad_1d(seed, i1);
    let v0 = g0 * t;
    let v1 = g1 * (t - 1.0);
    // Max magnitude of 1D gradient noise with |g| <= 1 is ~0.5; scale by 2.0 to span [-1, 1].
    (2.0 * (v0 + (v1 - v0) * f)).clamp(-1.0, 1.0)
}

#[inline]
fn grad_1d(seed: u64, index: i64) -> f64 {
    let mut z = seed.wrapping_add((index as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    // Map upper 53 bits to [-1.0, 1.0].
    let unit = ((z >> 11) as f64) * (1.0 / ((1u64 << 53) as f64));
    unit * 2.0 - 1.0
}
