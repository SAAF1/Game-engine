//! Moving-frame foot-locking, multi-point sole stair placement, running flight phase,
//! pelvis vertical drop, and real-time Gate 6 telemetry.
//!
//! Copied from `origin/gemini/hold-eng-ik` commit `84c5b29628f7efac1c30921011753b67bf3eba90`
//! (`crates/eng-ik/src/foot_lock.rs`) and adapted for standalone `eng-anim` (`AnimError`,
//! no `eng-core` dependency, `#[serde(deny_unknown_fields)]`, `validate()`, `reset_airborne()`,
//! and `-0.0` canonicalization).

use crate::error::{
    AnimError, check_finite, check_non_negative, check_positive, check_quat_valid, check_range, check_vec3_finite,
    check_vec3_nonzero,
};
use crate::math::{
    canonical_quat, canonical_vec3, canonical_zero, clamp, exp_smoothing_alpha, quat_from_axis_angle, quat_from_basis,
    quat_from_rotation_arc, quat_normalize, rotate_vec, smoothstep_quintic, swing_bell_c1, try_normalize, vec_len,
};
use crate::two_bone::{DEFAULT_SOFT_LIMIT_RATIO, TwoBoneChain, TwoBoneSolution, solve_two_bone_ik};
use glam::{DQuat, DVec3};
use serde::{Deserialize, Serialize};

const DEFAULT_SOLE_LENGTH_M: f64 = 0.24;
const RUN_FLIGHT_SPEED_MPS: f64 = 3.0;
const SOLE_STEP_TOL_M: f64 = 0.015;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MovingFrame {
    pub platform_id: u64,
    pub position: DVec3,
    pub rotation: DQuat,
}

impl MovingFrame {
    pub const WORLD: Self = Self { platform_id: 0, position: DVec3::ZERO, rotation: DQuat::IDENTITY };

    pub fn new(platform_id: u64, position: DVec3, rotation: DQuat) -> Self {
        Self { platform_id, position: canonical_vec3(position), rotation: canonical_quat(rotation) }
    }
    pub fn validate(&self) -> Result<(), AnimError> {
        check_vec3_finite("frame.position", self.position)?;
        check_quat_valid("frame.rotation", self.rotation)
    }
    #[inline]
    pub fn point_to_world(&self, p: DVec3) -> DVec3 {
        self.position + rotate_vec(self.rotation, p)
    }
    #[inline]
    pub fn point_to_local(&self, p: DVec3) -> DVec3 {
        rotate_vec(self.rotation.conjugate(), p - self.position)
    }
    #[inline]
    pub fn dir_to_world(&self, d: DVec3) -> DVec3 {
        rotate_vec(self.rotation, d)
    }
    #[inline]
    pub fn dir_to_local(&self, d: DVec3) -> DVec3 {
        rotate_vec(self.rotation.conjugate(), d)
    }
}

impl Default for MovingFrame {
    fn default() -> Self {
        Self::WORLD
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GroundHit {
    pub point: DVec3,
    pub normal: DVec3,
    pub platform_id: u64,
    pub valid: bool,
}

impl GroundHit {
    pub fn hit(point: DVec3, normal: DVec3, platform_id: u64) -> Self {
        Self { point, normal: try_normalize(normal).unwrap_or(DVec3::Y), platform_id, valid: true }
    }
    pub const fn miss() -> Self {
        Self { point: DVec3::ZERO, normal: DVec3::Y, platform_id: 0, valid: false }
    }
    pub fn validate(&self) -> Result<(), AnimError> {
        if self.valid {
            check_vec3_finite("ground_hit.point", self.point)?;
            check_vec3_nonzero("ground_hit.normal", self.normal)?;
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stance {
    Planted,
    Swing,
    Airborne,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct LocalContact {
    point: DVec3,
    normal: DVec3,
    forward: DVec3,
}

impl Default for LocalContact {
    fn default() -> Self {
        Self { point: DVec3::ZERO, normal: DVec3::Y, forward: DVec3::NEG_Z }
    }
}

impl LocalContact {
    fn from_hit(frame: &MovingFrame, hit: GroundHit, forward: DVec3) -> Self {
        Self {
            point: canonical_vec3(frame.point_to_local(hit.point)),
            normal: canonical_vec3(try_normalize(frame.dir_to_local(hit.normal)).unwrap_or(DVec3::Y)),
            forward: canonical_vec3(forward),
        }
    }
    fn to_hit(self, frame: &MovingFrame, fallback_up: DVec3) -> GroundHit {
        GroundHit {
            point: frame.point_to_world(self.point),
            normal: try_normalize(frame.dir_to_world(self.normal)).unwrap_or(fallback_up),
            platform_id: frame.platform_id,
            valid: true,
        }
    }
    fn validate(&self, prefix: &'static str) -> Result<(), AnimError> {
        check_vec3_finite(prefix, self.point)?;
        check_vec3_nonzero(prefix, self.normal)?;
        check_vec3_nonzero(prefix, self.forward)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FootState {
    stance: Stance,
    platform_id: u64,
    anchor: LocalContact,
    swing_start: LocalContact,
    swing_target: LocalContact,
    swing_phase: f64,
    swing_duration_s: f64,
    initialized: bool,
    prev_planted_local: Option<DVec3>,
}

impl Default for FootState {
    fn default() -> Self {
        Self {
            stance: Stance::Airborne,
            platform_id: 0,
            anchor: LocalContact::default(),
            swing_start: LocalContact::default(),
            swing_target: LocalContact::default(),
            swing_phase: 0.0,
            swing_duration_s: 0.24,
            initialized: false,
            prev_planted_local: None,
        }
    }
}

impl FootState {
    fn validate(&self) -> Result<(), AnimError> {
        self.anchor.validate("foot.anchor")?;
        self.swing_start.validate("foot.swing_start")?;
        self.swing_target.validate("foot.swing_target")?;
        check_range("foot.swing_phase", self.swing_phase, 0.0, 1.0)?;
        check_positive("foot.swing_duration_s", self.swing_duration_s)?;
        if let Some(prev) = self.prev_planted_local {
            check_vec3_finite("foot.prev_planted_local", prev)?;
        }
        Ok(())
    }
}

fn default_sole_length_m() -> f64 {
    DEFAULT_SOLE_LENGTH_M
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FootLockConfig {
    pub hip_half_width_m: f64,
    pub stance_half_width_m: f64,
    pub upper_leg_len_m: f64,
    pub lower_leg_len_m: f64,
    pub ankle_height_m: f64,
    #[serde(default = "default_sole_length_m")]
    pub sole_length_m: f64,
    pub soft_limit_ratio: f64,
    pub step_trigger_distance_m: f64,
    pub step_trigger_yaw_rad: f64,
    pub stride_lead_ratio: f64,
    pub step_clearance_m: f64,
    pub min_swing_duration_s: f64,
    pub max_swing_duration_s: f64,
    pub max_pelvis_drop_m: f64,
    pub pelvis_rise_tau_s: f64,
    pub pelvis_reach_margin_m: f64,
    pub max_ankle_pitch_rad: f64,
    pub max_ankle_roll_rad: f64,
}

impl Default for FootLockConfig {
    fn default() -> Self {
        Self {
            hip_half_width_m: 0.105,
            stance_half_width_m: 0.13,
            upper_leg_len_m: 0.44,
            lower_leg_len_m: 0.44,
            ankle_height_m: 0.08,
            sole_length_m: DEFAULT_SOLE_LENGTH_M,
            soft_limit_ratio: DEFAULT_SOFT_LIMIT_RATIO,
            step_trigger_distance_m: 0.24,
            step_trigger_yaw_rad: 0.55,
            stride_lead_ratio: 0.75,
            step_clearance_m: 0.11,
            min_swing_duration_s: 0.14,
            max_swing_duration_s: 0.28,
            max_pelvis_drop_m: 0.38,
            pelvis_rise_tau_s: 0.08,
            pelvis_reach_margin_m: 0.004,
            max_ankle_pitch_rad: 38.0_f64.to_radians(),
            max_ankle_roll_rad: 34.0_f64.to_radians(),
        }
    }
}

impl FootLockConfig {
    pub fn from_ron(src: &str) -> Result<Self, AnimError> {
        let cfg: Self = ron::from_str(src).map_err(|e| AnimError::RonParse(e.to_string()))?;
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), AnimError> {
        for (n, v) in [
            ("hip_half_width_m", self.hip_half_width_m),
            ("stance_half_width_m", self.stance_half_width_m),
            ("ankle_height_m", self.ankle_height_m),
            ("step_clearance_m", self.step_clearance_m),
            ("max_pelvis_drop_m", self.max_pelvis_drop_m),
            ("pelvis_rise_tau_s", self.pelvis_rise_tau_s),
        ] {
            check_non_negative(n, v)?;
        }
        for (n, v) in [
            ("upper_leg_len_m", self.upper_leg_len_m),
            ("lower_leg_len_m", self.lower_leg_len_m),
            ("step_trigger_distance_m", self.step_trigger_distance_m),
            ("min_swing_duration_s", self.min_swing_duration_s),
        ] {
            check_positive(n, v)?;
        }
        let soft = self.soft_limit_ratio * (self.upper_leg_len_m + self.lower_leg_len_m);
        for (n, v, lo, hi) in [
            ("sole_length_m", self.sole_length_m, 0.0, 0.60),
            ("soft_limit_ratio", self.soft_limit_ratio, 0.500_001, 1.0),
            ("step_trigger_yaw_rad", self.step_trigger_yaw_rad, 0.05, std::f64::consts::PI),
            ("stride_lead_ratio", self.stride_lead_ratio, 0.0, 1.5),
            ("max_swing_duration_s", self.max_swing_duration_s, self.min_swing_duration_s, 5.0),
            ("pelvis_reach_margin_m", self.pelvis_reach_margin_m, 0.0, 0.25 * soft),
            ("max_ankle_pitch_rad", self.max_ankle_pitch_rad, 0.0, 1.45),
            ("max_ankle_roll_rad", self.max_ankle_roll_rad, 0.0, 1.45),
        ] {
            check_range(n, v, lo, hi)?;
        }
        Ok(())
    }

    #[inline]
    pub fn pelvis_allowable_reach_m(&self) -> f64 {
        self.soft_limit_ratio * (self.upper_leg_len_m + self.lower_leg_len_m) - self.pelvis_reach_margin_m
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gate6Metrics {
    pub max_planted_slide_m: f64,
    pub max_planted_vertical_error_m: f64,
    pub planted_samples: u64,
    pub swing_steps_started: u64,
    pub swing_steps_landed: u64,
}

impl Gate6Metrics {
    pub const GATE_6_LIMIT_M: f64 = 0.02;

    #[inline]
    pub fn passes_gate_6(&self) -> bool {
        self.planted_samples > 0
            && self.max_planted_slide_m.is_finite()
            && self.max_planted_vertical_error_m.is_finite()
            && self.max_planted_slide_m <= Self::GATE_6_LIMIT_M
            && self.max_planted_vertical_error_m <= Self::GATE_6_LIMIT_M
    }

    pub fn validate(&self) -> Result<(), AnimError> {
        check_non_negative("metrics.max_planted_slide_m", self.max_planted_slide_m)?;
        check_non_negative("metrics.max_planted_vertical_error_m", self.max_planted_vertical_error_m)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CharacterMotion {
    pub pelvis_nominal_world: DVec3,
    pub character_rotation: DQuat,
    pub velocity_local: DVec3,
    pub grounded: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SolvedFoot {
    pub stance: Stance,
    pub sole_target_world: DVec3,
    pub solved_sole_world: DVec3,
    pub foot_rotation: DQuat,
    pub ankle_pitch_rad: f64,
    pub ankle_roll_rad: f64,
    pub leg_ik: TwoBoneSolution,
    pub planted_slide_m: f64,
    pub planted_vertical_error_m: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LowerBodySolution {
    pub pelvis_offset_y: f64,
    pub pelvis_world: DVec3,
    pub left: SolvedFoot,
    pub right: SolvedFoot,
    pub metrics: Gate6Metrics,
}

#[derive(Clone, Copy)]
struct StepCtx<'a> {
    frame: &'a MovingFrame,
    cfg: &'a FootLockConfig,
    up: DVec3,
    right: DVec3,
    fwd: DVec3,
    up_l: DVec3,
    fwd_l: DVec3,
    d_allow: f64,
}

impl<'a> StepCtx<'a> {
    fn new(frame: &'a MovingFrame, cfg: &'a FootLockConfig, rot: DQuat) -> Self {
        let q = quat_normalize(rot);
        let up = try_normalize(rotate_vec(q, DVec3::Y)).unwrap_or(DVec3::Y);
        let right = try_normalize(rotate_vec(q, DVec3::X)).unwrap_or(DVec3::X);
        let fwd = try_normalize(rotate_vec(q, DVec3::NEG_Z)).unwrap_or(DVec3::NEG_Z);
        Self {
            frame,
            cfg,
            up,
            right,
            fwd,
            up_l: try_normalize(frame.dir_to_local(up)).unwrap_or(DVec3::Y),
            fwd_l: try_normalize(frame.dir_to_local(fwd)).unwrap_or(DVec3::NEG_Z),
            d_allow: cfg.pelvis_allowable_reach_m(),
        }
    }

    fn min_dist(&self, hip_nom: DVec3, ankle: DVec3) -> f64 {
        let r = hip_nom - ankle;
        let v = r.dot(self.up);
        let h_sq = (r - self.up * v).length_squared();
        let v_best = v + clamp(if v > 0.0 { -v } else { 0.0 }, -self.cfg.max_pelvis_drop_m, 0.0);
        libm::sqrt(h_sq + v_best * v_best)
    }

    fn hit_reachable(&self, hip_nom: DVec3, hit: GroundHit) -> bool {
        if !hit.valid {
            return false;
        }
        let (rot, _, _) = align_foot_to_normal(
            self.fwd,
            self.up,
            hit.normal,
            self.cfg.max_ankle_pitch_rad,
            self.cfg.max_ankle_roll_rad,
        );
        let foot_up = try_normalize(rotate_vec(rot, DVec3::Y)).unwrap_or(self.up);
        self.min_dist(hip_nom, hit.point + foot_up * self.cfg.ankle_height_m) <= self.d_allow
    }

    fn drift(&self, f: &FootState, nom_w: DVec3) -> f64 {
        if f.stance != Stance::Planted {
            return 0.0;
        }
        let diff = nom_w - self.frame.point_to_world(f.anchor.point);
        let dist_r = vec_len(diff - self.up * diff.dot(self.up)) / self.cfg.step_trigger_distance_m;
        let fa = try_normalize(self.fwd - self.up * self.fwd.dot(self.up)).unwrap_or(DVec3::NEG_Z);
        let afw = self.frame.dir_to_world(f.anchor.forward);
        let fb = try_normalize(afw - self.up * afw.dot(self.up)).unwrap_or(DVec3::NEG_Z);
        dist_r.max(libm::acos(clamp(fa.dot(fb), -1.0, 1.0)) / self.cfg.step_trigger_yaw_rad)
    }

    fn eval_target(&self, f: &FootState, nom_col: DVec3) -> FootTarget {
        let (sole_w, normal_w, fwd_w) = match f.stance {
            Stance::Planted => (
                self.frame.point_to_world(f.anchor.point),
                try_normalize(self.frame.dir_to_world(f.anchor.normal)).unwrap_or(self.up),
                try_normalize(self.frame.dir_to_world(f.anchor.forward)).unwrap_or(self.fwd),
            ),
            Stance::Swing => {
                let u = clamp(f.swing_phase, 0.0, 1.0);
                let diff = f.swing_target.point - f.swing_start.point;
                let dy = diff.dot(self.up_l);
                let abs_dy = libm::fabs(dy);
                let sb = smoothstep_quintic((abs_dy - 0.02) / 0.04);
                let (u_h, u_v) = if dy > 0.0 {
                    (u + (clamp((u - 0.22) / 0.78, 0.0, 1.0) - u) * sb, u + (clamp(u / 0.42, 0.0, 1.0) - u) * sb)
                } else {
                    (u + (clamp(u / 0.78, 0.0, 1.0) - u) * sb, u + (clamp((u - 0.58) / 0.42, 0.0, 1.0) - u) * sb)
                };
                let s_rot = smoothstep_quintic(u);
                let lift = (self.cfg.step_clearance_m + 0.5 * abs_dy) * swing_bell_c1(u);
                let sole_l = f.swing_start.point
                    + (diff - self.up_l * dy) * smoothstep_quintic(u_h)
                    + self.up_l * (dy * smoothstep_quintic(u_v) + lift);
                let n = try_normalize(
                    self.frame.dir_to_world(f.swing_start.normal) * (1.0 - s_rot)
                        + self.frame.dir_to_world(f.swing_target.normal) * s_rot,
                )
                .unwrap_or(self.up);
                let fwd = try_normalize(
                    self.frame.dir_to_world(f.swing_start.forward) * (1.0 - s_rot)
                        + self.frame.dir_to_world(f.swing_target.forward) * s_rot,
                )
                .unwrap_or(self.fwd);
                (self.frame.point_to_world(sole_l), n, fwd)
            }
            Stance::Airborne => {
                (nom_col - self.up * (0.85 * (self.cfg.upper_leg_len_m + self.cfg.lower_leg_len_m)), self.up, self.fwd)
            }
        };
        let (foot_rot, pitch, roll) =
            align_foot_to_normal(fwd_w, self.up, normal_w, self.cfg.max_ankle_pitch_rad, self.cfg.max_ankle_roll_rad);
        let foot_up = try_normalize(rotate_vec(foot_rot, DVec3::Y)).unwrap_or(self.up);
        FootTarget { sole_w, ankle_w: sole_w + foot_up * self.cfg.ankle_height_m, foot_up, foot_rot, pitch, roll }
    }

    fn probe_sole_fit<F: FnMut(DVec3) -> GroundHit>(
        &self,
        center: DVec3,
        hip_nom: DVec3,
        probe_fn: &mut F,
    ) -> GroundHit {
        let pad = 0.5 * self.cfg.sole_length_m + 0.005;
        let mut check = |s: f64| -> (GroundHit, bool) {
            let p = center + self.fwd * s;
            let (hc, ht, hh) = (probe_fn(p), probe_fn(p + self.fwd * pad), probe_fn(p - self.fwd * pad));
            if !(hc.valid && ht.valid && hh.valid) {
                return (hc, false);
            }
            let n = try_normalize(hc.normal).unwrap_or(self.up);
            let flat = libm::fabs((ht.point - hc.point).dot(n)) <= SOLE_STEP_TOL_M
                && libm::fabs((hh.point - hc.point).dot(n)) <= SOLE_STEP_TOL_M;
            (hc, flat)
        };
        let (base_hit, base_flat) = check(0.0);
        if !base_hit.valid || base_flat {
            return base_hit;
        }
        let Some((s0, best)) = (1..=18).find_map(|k| {
            let d = 0.01 * (k as f64);
            [d, -d].into_iter().find_map(|s| {
                let (h, flat) = check(s);
                (flat && self.hit_reachable(hip_nom, h)).then_some((s, h))
            })
        }) else {
            return base_hit;
        };
        let (mut lo, mut hi) = (s0, s0);
        for k in 1..=3 {
            if check(s0 + 0.01 * (k as f64)).1 {
                hi = s0 + 0.01 * (k as f64);
            } else {
                break;
            }
        }
        for k in 1..=3 {
            if check(s0 - 0.01 * (k as f64)).1 {
                lo = s0 - 0.01 * (k as f64);
            } else {
                break;
            }
        }
        let (mid, mid_flat) = check(0.5 * (lo + hi));
        if mid_flat && self.hit_reachable(hip_nom, mid) { mid } else { best }
    }
}

#[derive(Clone, Copy)]
struct FootTarget {
    sole_w: DVec3,
    ankle_w: DVec3,
    foot_up: DVec3,
    foot_rot: DQuat,
    pitch: f64,
    roll: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FootSolver {
    config: FootLockConfig,
    feet: [FootState; 2],
    pelvis_offset_y: f64,
    last_swung: usize,
    metrics: Gate6Metrics,
}

impl FootSolver {
    pub fn new(config: FootLockConfig) -> Result<Self, AnimError> {
        config.validate()?;
        Ok(Self {
            config,
            feet: [FootState::default(), FootState::default()],
            pelvis_offset_y: 0.0,
            last_swung: 1,
            metrics: Gate6Metrics::default(),
        })
    }

    pub fn validate(&self) -> Result<(), AnimError> {
        self.config.validate()?;
        check_range("foot_solver.pelvis_offset_y", self.pelvis_offset_y, -self.config.max_pelvis_drop_m - 1e-9, 0.0)?;
        if self.last_swung >= 2 {
            return Err(AnimError::OutOfRange {
                field: "foot_solver.last_swung",
                value: self.last_swung as f64,
                min: 0.0,
                max: 1.0,
            });
        }
        self.feet[0].validate()?;
        self.feet[1].validate()?;
        self.metrics.validate()
    }

    pub fn config(&self) -> &FootLockConfig {
        &self.config
    }

    pub fn metrics(&self) -> Gate6Metrics {
        self.metrics
    }

    pub fn reset_metrics(&mut self) {
        self.metrics = Gate6Metrics::default();
    }

    /// Clears planted anchors when entering non-grounded states (e.g. climbing or falling).
    pub fn reset_airborne(&mut self) {
        for f in &mut self.feet {
            f.stance = Stance::Airborne;
            f.initialized = false;
            f.swing_phase = 0.0;
            f.prev_planted_local = None;
        }
        self.pelvis_offset_y = 0.0;
    }

    pub fn probe_points_world(
        &self,
        frame: &MovingFrame,
        pelvis_nominal_world: DVec3,
        character_rotation: DQuat,
        velocity_local: DVec3,
    ) -> (DVec3, DVec3) {
        let ctx = StepCtx::new(frame, &self.config, character_rotation);
        let vel_h = velocity_local - ctx.up_l * velocity_local.dot(ctx.up_l);
        let speed = vec_len(vel_h);
        let nom_drop = self.config.upper_leg_len_m + self.config.lower_leg_len_m;
        let side = |i: usize, sign: f64| {
            let nom_col = pelvis_nominal_world + ctx.right * (sign * self.config.stance_half_width_m);
            let nom_sole = nom_col - ctx.up * nom_drop;
            let f = &self.feet[i];
            if speed > 1e-3 && (f.stance != Stance::Planted || !f.initialized || ctx.drift(f, nom_col) >= 0.85) {
                let lead = clamp(
                    self.config.step_trigger_distance_m
                        * self.config.stride_lead_ratio
                        * clamp(speed / 1.2, 0.35, 1.65),
                    0.0,
                    0.34 * ctx.d_allow,
                );
                nom_sole + frame.dir_to_world(vel_h * (lead / speed))
            } else {
                nom_sole
            }
        };
        (side(0, -1.0), side(1, 1.0))
    }

    pub fn step_with_probe<F: FnMut(DVec3) -> GroundHit>(
        &mut self,
        dt: f64,
        frame: &MovingFrame,
        motion: &CharacterMotion,
        mut probe_fn: F,
    ) -> Result<LowerBodySolution, AnimError> {
        check_non_negative("dt", dt)?;
        frame.validate()?;
        check_vec3_finite("pelvis_nominal_world", motion.pelvis_nominal_world)?;
        check_quat_valid("character_rotation", motion.character_rotation)?;
        check_vec3_finite("velocity_local", motion.velocity_local)?;

        let (lp, rp) = self.probe_points_world(
            frame,
            motion.pelvis_nominal_world,
            motion.character_rotation,
            motion.velocity_local,
        );
        let ctx = StepCtx::new(frame, &self.config, motion.character_rotation);
        let probes = [lp, rp];
        let mut hits = [GroundHit::miss(); 2];
        for (i, sign) in [-1.0_f64, 1.0].into_iter().enumerate() {
            let hip_nom = motion.pelvis_nominal_world + ctx.right * (sign * self.config.hip_half_width_m);
            let nom_col = motion.pelvis_nominal_world + ctx.right * (sign * self.config.stance_half_width_m);
            let f = &self.feet[i];
            let fit = self.config.sole_length_m > 1e-4
                && (!f.initialized || f.stance != Stance::Planted || ctx.drift(f, nom_col) >= 0.50);
            hits[i] = if fit { ctx.probe_sole_fit(probes[i], hip_nom, &mut probe_fn) } else { probe_fn(probes[i]) };
        }
        self.step(dt, frame, motion, hits[0], hits[1])
    }

    pub fn step(
        &mut self,
        dt: f64,
        frame: &MovingFrame,
        motion: &CharacterMotion,
        left_ground: GroundHit,
        right_ground: GroundHit,
    ) -> Result<LowerBodySolution, AnimError> {
        check_non_negative("dt", dt)?;
        frame.validate()?;
        check_vec3_finite("pelvis_nominal_world", motion.pelvis_nominal_world)?;
        check_quat_valid("character_rotation", motion.character_rotation)?;
        check_vec3_finite("velocity_local", motion.velocity_local)?;
        left_ground.validate()?;
        right_ground.validate()?;

        let ctx = StepCtx::new(frame, &self.config, motion.character_rotation);
        let nom_cols = [
            motion.pelvis_nominal_world - ctx.right * self.config.stance_half_width_m,
            motion.pelvis_nominal_world + ctx.right * self.config.stance_half_width_m,
        ];
        let hips_nom = [
            motion.pelvis_nominal_world - ctx.right * self.config.hip_half_width_m,
            motion.pelvis_nominal_world + ctx.right * self.config.hip_half_width_m,
        ];
        let hits = [left_ground, right_ground];
        let vel_h = motion.velocity_local - ctx.up_l * motion.velocity_local.dot(ctx.up_l);
        let speed = vec_len(vel_h);
        let running = speed >= RUN_FLIGHT_SPEED_MPS;
        let swing_dur = clamp(
            if running {
                0.16 + 0.015 * (speed - RUN_FLIGHT_SPEED_MPS)
            } else {
                self.config.step_trigger_distance_m / speed.max(0.6)
            },
            self.config.min_swing_duration_s,
            self.config.max_swing_duration_s,
        );

        if !motion.grounded {
            for f in &mut self.feet {
                f.stance = Stance::Airborne;
                f.prev_planted_local = None;
            }
        } else {
            let hit_ok = [0, 1].map(|i| ctx.hit_reachable(hips_nom[i], hits[i]));
            for i in 0..2 {
                let f = &mut self.feet[i];
                if !f.initialized || f.stance == Stance::Airborne || f.platform_id != frame.platform_id {
                    if hit_ok[i] {
                        plant(f, frame, hits[i], ctx.fwd_l);
                    } else if f.platform_id != frame.platform_id {
                        f.stance = Stance::Airborne;
                        f.prev_planted_local = None;
                    }
                }
                if f.stance == Stance::Swing {
                    let cur_ok = ctx.hit_reachable(hips_nom[i], f.swing_target.to_hit(frame, ctx.up));
                    if hit_ok[i] && (f.swing_phase < 0.75 || !cur_ok) {
                        f.swing_target = LocalContact::from_hit(frame, hits[i], ctx.fwd_l);
                    }
                    f.swing_phase += dt / if f.swing_duration_s > 1e-6 { f.swing_duration_s } else { 0.2 };
                    if f.swing_phase >= 1.0 {
                        f.swing_phase = 0.0;
                        if ctx.hit_reachable(hips_nom[i], f.swing_target.to_hit(frame, ctx.up)) {
                            f.stance = Stance::Planted;
                            f.platform_id = frame.platform_id;
                            f.anchor = f.swing_target;
                            f.prev_planted_local = Some(f.anchor.point);
                            self.metrics.swing_steps_landed += 1;
                        } else {
                            f.stance = Stance::Airborne;
                            f.prev_planted_local = None;
                        }
                    }
                }
                if f.stance == Stance::Planted
                    && ctx.min_dist(hips_nom[i], ctx.eval_target(f, nom_cols[i]).ankle_w) > ctx.d_allow * 0.992
                {
                    if hit_ok[i] {
                        start_swing(f, frame, hits[i], ctx.fwd_l, swing_dur);
                        self.last_swung = i;
                        self.metrics.swing_steps_started += 1;
                    } else {
                        f.stance = Stance::Airborne;
                        f.prev_planted_local = None;
                    }
                }
            }

            let errs = [0, 1].map(|i| ctx.drift(&self.feet[i], nom_cols[i]));
            let both_p = self.feet[0].stance == Stance::Planted && self.feet[1].stance == Stance::Planted;
            let base_th = if speed > 0.25
                && both_p
                && libm::fabs((self.feet[0].anchor.point - self.feet[1].anchor.point).dot(vel_h * (1.0 / speed))) < 0.08
            {
                0.50
            } else {
                1.0
            };
            let can = [0, 1].map(|i| {
                let o = &self.feet[1 - i];
                let o_ok =
                    o.stance == Stance::Planted || (running && o.stance == Stance::Swing && o.swing_phase >= 0.25);
                let th = if running && o.stance == Stance::Swing { 0.90 } else { base_th };
                self.feet[i].stance == Stance::Planted && hit_ok[i] && o_ok && errs[i] >= th
            });
            let chosen = match (can[0], can[1]) {
                (true, false) => Some(0),
                (false, true) => Some(1),
                (true, true) => Some(if libm::fabs(errs[0] - errs[1]) < 0.15 {
                    1 - self.last_swung
                } else if errs[0] > errs[1] {
                    0
                } else {
                    1
                }),
                (false, false) => None,
            };
            if let Some(i) = chosen {
                start_swing(&mut self.feet[i], frame, hits[i], ctx.fwd_l, swing_dur);
                self.last_swung = i;
                self.metrics.swing_steps_started += 1;
            }
        }

        let mut targets = [0, 1].map(|i| ctx.eval_target(&self.feet[i], nom_cols[i]));
        let mut req_drop = 0.0_f64;
        for i in 0..2 {
            if self.feet[i].stance == Stance::Planted {
                req_drop =
                    req_drop.min(required_pelvis_drop_for_leg(hips_nom[i], targets[i].ankle_w, ctx.up, ctx.d_allow));
            } else if self.feet[i].stance == Stance::Swing && self.feet[i].swing_phase > 0.75 {
                let b = (self.feet[i].swing_phase - 0.75) / 0.25;
                req_drop = req_drop
                    .min(required_pelvis_drop_for_leg(hips_nom[i], targets[i].ankle_w, ctx.up, ctx.d_allow) * b);
            }
        }
        req_drop = clamp(req_drop, -self.config.max_pelvis_drop_m, 0.0);
        self.pelvis_offset_y = canonical_zero(if req_drop < self.pelvis_offset_y {
            req_drop
        } else {
            (self.pelvis_offset_y
                + (req_drop - self.pelvis_offset_y) * exp_smoothing_alpha(dt, self.config.pelvis_rise_tau_s))
            .min(0.0)
        });

        let pelvis_world = motion.pelvis_nominal_world + ctx.up * self.pelvis_offset_y;
        let hips = [
            pelvis_world - ctx.right * self.config.hip_half_width_m,
            pelvis_world + ctx.right * self.config.hip_half_width_m,
        ];
        for i in 0..2 {
            if self.feet[i].stance == Stance::Planted && vec_len(hips[i] - targets[i].ankle_w) > ctx.d_allow + 1e-4 {
                self.feet[i].stance = Stance::Airborne;
                self.feet[i].prev_planted_local = None;
                targets[i] = ctx.eval_target(&self.feet[i], nom_cols[i]);
            }
        }

        let poles = [
            try_normalize(ctx.fwd - ctx.right * 0.08).unwrap_or(ctx.fwd),
            try_normalize(ctx.fwd + ctx.right * 0.08).unwrap_or(ctx.fwd),
        ];
        let left = solve_foot(&mut self.feet[0], &ctx, hips[0], targets[0], poles[0], &mut self.metrics)?;
        let right = solve_foot(&mut self.feet[1], &ctx, hips[1], targets[1], poles[1], &mut self.metrics)?;
        Ok(LowerBodySolution {
            pelvis_offset_y: self.pelvis_offset_y,
            pelvis_world: canonical_vec3(pelvis_world),
            left,
            right,
            metrics: self.metrics,
        })
    }
}

fn plant(f: &mut FootState, frame: &MovingFrame, hit: GroundHit, fwd_l: DVec3) {
    f.stance = Stance::Planted;
    f.platform_id = frame.platform_id;
    f.anchor = LocalContact::from_hit(frame, hit, fwd_l);
    f.swing_phase = 0.0;
    f.initialized = true;
    f.prev_planted_local = Some(f.anchor.point);
}

fn start_swing(f: &mut FootState, frame: &MovingFrame, hit: GroundHit, fwd_l: DVec3, duration_s: f64) {
    f.stance = Stance::Swing;
    f.platform_id = frame.platform_id;
    f.swing_start = f.anchor;
    f.swing_target = LocalContact::from_hit(frame, hit, fwd_l);
    f.swing_phase = 0.0;
    f.swing_duration_s = duration_s;
    f.prev_planted_local = None;
}

fn solve_foot(
    f: &mut FootState,
    ctx: &StepCtx<'_>,
    hip_w: DVec3,
    t: FootTarget,
    pole: DVec3,
    m: &mut Gate6Metrics,
) -> Result<SolvedFoot, AnimError> {
    let leg_ik = solve_two_bone_ik(&TwoBoneChain::for_limb(
        hip_w,
        -ctx.up,
        t.ankle_w,
        pole,
        ctx.cfg.upper_leg_len_m,
        ctx.cfg.lower_leg_len_m,
        ctx.cfg.soft_limit_ratio,
    ))?;
    let solved_sole_world = canonical_vec3(leg_ik.end_pos - t.foot_up * ctx.cfg.ankle_height_m);
    let (mut slide, mut vert) = (0.0, 0.0);
    if f.stance == Stance::Planted {
        let solved_l = canonical_vec3(ctx.frame.point_to_local(solved_sole_world));
        let n = try_normalize(f.anchor.normal).unwrap_or(DVec3::Y);
        let da = solved_l - f.anchor.point;
        vert = libm::fabs(da.dot(n));
        let slide_s = f.prev_planted_local.map_or(0.0, |p| {
            let ds = solved_l - p;
            vec_len(ds - n * ds.dot(n))
        });
        f.prev_planted_local = Some(solved_l);
        slide = vec_len(da - n * da.dot(n)).max(slide_s);
        check_finite("planted_slide_m", slide)?;
        check_finite("planted_vertical_error_m", vert)?;
        m.max_planted_slide_m = canonical_zero(m.max_planted_slide_m.max(slide));
        m.max_planted_vertical_error_m = canonical_zero(m.max_planted_vertical_error_m.max(vert));
        m.planted_samples += 1;
    }
    Ok(SolvedFoot {
        stance: f.stance,
        sole_target_world: canonical_vec3(t.sole_w),
        solved_sole_world,
        foot_rotation: canonical_quat(t.foot_rot),
        ankle_pitch_rad: canonical_zero(t.pitch),
        ankle_roll_rad: canonical_zero(t.roll),
        leg_ik,
        planted_slide_m: canonical_zero(slide),
        planted_vertical_error_m: canonical_zero(vert),
    })
}

pub fn align_foot_to_normal(
    forward_dir: DVec3,
    char_up: DVec3,
    surface_normal: DVec3,
    max_pitch_rad: f64,
    max_roll_rad: f64,
) -> (DQuat, f64, f64) {
    let up0 = try_normalize(char_up).unwrap_or(DVec3::Y);
    let fwd0 = try_normalize(forward_dir - up0 * forward_dir.dot(up0)).unwrap_or(DVec3::NEG_Z);
    let right0 = try_normalize(fwd0.cross(up0)).unwrap_or(DVec3::X);
    let back0 = -fwd0;
    let q_upright = quat_from_basis(right0, up0, back0);
    let n = try_normalize(surface_normal).unwrap_or(up0);
    let (nx, ny, nz_fwd) = (n.dot(right0), n.dot(up0), n.dot(fwd0));
    let ny_safe = ny.max(1e-6);
    let (raw_p, raw_r) = (-libm::atan2(nz_fwd, ny_safe), -libm::atan2(nx, ny_safe));
    let (cp, cr) = (clamp(raw_p, -max_pitch_rad, max_pitch_rad), clamp(raw_r, -max_roll_rad, max_roll_rad));
    let clamped_n = if ny > 0.0 && libm::fabs(raw_p) <= max_pitch_rad + 1e-9 && libm::fabs(raw_r) <= max_roll_rad + 1e-9
    {
        n
    } else {
        try_normalize(rotate_vec(quat_from_axis_angle(right0, cp) * quat_from_axis_angle(back0, cr), up0))
            .unwrap_or(up0)
    };
    (quat_normalize(quat_from_rotation_arc(up0, clamped_n) * q_upright), cp, cr)
}

pub fn required_pelvis_drop_for_leg(hip_nom: DVec3, ankle_world: DVec3, char_up: DVec3, d_allow: f64) -> f64 {
    let r = hip_nom - ankle_world;
    let v = r.dot(char_up);
    let h_sq = (r - char_up * v).length_squared();
    let d_sq = d_allow * d_allow;
    if v * v + h_sq <= d_sq {
        0.0
    } else if h_sq >= d_sq {
        if v > 0.0 { -v } else { 0.0 }
    } else {
        let v_max = libm::sqrt(d_sq - h_sq);
        if v > v_max { v_max - v } else { 0.0 }
    }
}
