//! Moving-frame foot-locking, ground normal adaptation, swing-arc generation, pelvis vertical
//! drop solver, and real-time M3 Gate 6 slide/float telemetry.
//!
//! All planted foot anchors are stored in the supporting platform's local coordinate frame
//! (`MovingFrame`). When a platform translates, pitches, or rolls (e.g. a deck rolling +/-15 deg),
//! planted foot targets move rigidly with the surface, mathematically eliminating frame-lag slide
//! and satisfying M3 Gate 6 (`<= 2 cm` slide and `<= 2 cm` vertical sink/float).

use crate::error::{
    IkError, check_finite, check_non_negative, check_positive, check_quat_valid, check_range, check_vec3_finite,
    check_vec3_nonzero,
};
use crate::math::{
    clamp, exp_smoothing_alpha, quat_from_axis_angle, quat_from_basis, quat_from_rotation_arc, quat_normalize,
    quat_slerp, rotate_vec, smoothstep_quintic, swing_bell_c1, try_normalize, vec_len,
};
use crate::two_bone::{DEFAULT_SOFT_LIMIT_RATIO, TwoBoneChain, TwoBoneSolution, solve_two_bone_ik};
use eng_core::Pose;
use glam::{DQuat, DVec3};
use serde::{Deserialize, Serialize};

/// Coordinate frame of a supporting floor, stair assembly, slope, or moving platform.
///
/// Right-handed Y-up (`+Y` up, `-Z` forward), SI units (metres).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct MovingFrame {
    /// Unique identifier of the supporting surface/body (`0` for static world ground).
    pub platform_id: u64,
    /// World-space origin of the platform frame, metres.
    pub position: DVec3,
    /// World-space unit rotation of the platform frame.
    pub rotation: DQuat,
}

impl MovingFrame {
    /// Static world reference frame at origin with identity rotation (`platform_id = 0`).
    pub const WORLD: Self = Self { platform_id: 0, position: DVec3::ZERO, rotation: DQuat::IDENTITY };

    /// Creates a new moving frame with normalized rotation.
    pub fn new(platform_id: u64, position: DVec3, rotation: DQuat) -> Self {
        Self { platform_id, position, rotation: quat_normalize(rotation) }
    }

    /// Creates a `MovingFrame` from an `eng_core::Pose`.
    pub fn from_pose(platform_id: u64, pose: Pose) -> Self {
        Self::new(platform_id, pose.position, pose.rotation)
    }

    /// Converts this frame into an `eng_core::Pose`.
    pub fn to_pose(&self) -> Pose {
        Pose { position: self.position, rotation: self.rotation }
    }

    /// Validates that position and rotation are finite and non-degenerate.
    pub fn validate(&self) -> Result<(), IkError> {
        check_vec3_finite("frame.position", self.position)?;
        check_quat_valid("frame.rotation", self.rotation)?;
        Ok(())
    }

    /// Transforms a platform-local point into world space.
    #[inline]
    pub fn point_to_world(&self, local: DVec3) -> DVec3 {
        self.position + rotate_vec(self.rotation, local)
    }

    /// Transforms a world-space point into platform-local space.
    #[inline]
    pub fn point_to_local(&self, world: DVec3) -> DVec3 {
        rotate_vec(self.rotation.conjugate(), world - self.position)
    }

    /// Transforms a platform-local direction vector into world space.
    #[inline]
    pub fn dir_to_world(&self, local_dir: DVec3) -> DVec3 {
        rotate_vec(self.rotation, local_dir)
    }

    /// Transforms a world-space direction vector into platform-local space.
    #[inline]
    pub fn dir_to_local(&self, world_dir: DVec3) -> DVec3 {
        rotate_vec(self.rotation.conjugate(), world_dir)
    }

    /// Transforms a platform-local rotation into world space.
    #[inline]
    pub fn quat_to_world(&self, local_rot: DQuat) -> DQuat {
        quat_normalize(self.rotation * local_rot)
    }

    /// Transforms a world-space rotation into platform-local space.
    #[inline]
    pub fn quat_to_local(&self, world_rot: DQuat) -> DQuat {
        quat_normalize(self.rotation.conjugate() * world_rot)
    }
}

impl Default for MovingFrame {
    fn default() -> Self {
        Self::WORLD
    }
}

/// Result of a downward ground probe (raycast or foot-cast) in world space.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct GroundHit {
    /// World-space surface contact point beneath the foot probe, metres.
    pub point: DVec3,
    /// World-space outward unit surface normal at `point`.
    pub normal: DVec3,
    /// Supporting platform/body identifier (`0` for static ground).
    pub platform_id: u64,
    /// `true` if a walkable surface was hit within probe range.
    pub valid: bool,
}

impl GroundHit {
    /// Creates a valid ground hit on a surface.
    pub fn hit(point: DVec3, normal: DVec3, platform_id: u64) -> Self {
        Self { point, normal: try_normalize(normal).unwrap_or(DVec3::Y), platform_id, valid: true }
    }

    /// Creates a miss (no walkable ground within probe range).
    pub const fn miss() -> Self {
        Self { point: DVec3::ZERO, normal: DVec3::Y, platform_id: 0, valid: false }
    }

    /// Validates finiteness of hit fields when valid.
    pub fn validate(&self) -> Result<(), IkError> {
        if self.valid {
            check_vec3_finite("ground_hit.point", self.point)?;
            check_vec3_nonzero("ground_hit.normal", self.normal)?;
        }
        Ok(())
    }
}

/// Which side of the biped a foot belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FootSide {
    Left,
    Right,
}

impl FootSide {
    /// Lateral sign in character right-handed coordinates (`-1.0` for Left, `+1.0` for Right).
    #[inline]
    pub const fn lateral_sign(self) -> f64 {
        match self {
            Self::Left => -1.0,
            Self::Right => 1.0,
        }
    }
}

/// Stance state of a single foot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stance {
    /// Foot sole is locked to `anchor_local` in the supporting `MovingFrame`.
    Planted,
    /// Foot is lifting along a $C^1$-smooth clearance arc toward its landing point.
    Swing,
    /// Character is not grounded; foot tracks its nominal suspended offset.
    Airborne,
}

/// Persistent per-foot state maintained across simulation steps.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FootState {
    /// Current stance phase (`Planted`, `Swing`, or `Airborne`).
    pub stance: Stance,
    /// Platform ID whose local frame owns `anchor_local` and swing endpoints.
    pub platform_id: u64,
    /// Locked foot sole contact point in platform-local space, metres.
    pub anchor_local: DVec3,
    /// Locked surface normal at `anchor_local` in platform-local space.
    pub anchor_normal_local: DVec3,
    /// Locked foot heading vector in platform-local space.
    pub anchor_forward_local: DVec3,
    /// Swing lift-off sole point in platform-local space, metres.
    pub swing_start_local: DVec3,
    /// Swing lift-off surface normal in platform-local space.
    pub swing_start_normal_local: DVec3,
    /// Swing lift-off foot heading in platform-local space.
    pub swing_start_forward_local: DVec3,
    /// Swing landing sole target in platform-local space, metres.
    pub swing_target_local: DVec3,
    /// Swing landing surface normal in platform-local space.
    pub swing_target_normal_local: DVec3,
    /// Swing landing foot heading in platform-local space.
    pub swing_target_forward_local: DVec3,
    /// Normalized swing progress in `[0.0, 1.0]`.
    pub swing_phase: f64,
    /// Total duration of the current swing phase, seconds.
    pub swing_duration_s: f64,
    /// Whether this foot has been initialized onto a valid surface at least once.
    pub initialized: bool,
    /// Previous step's platform-local solved sole position while planted (for slide auditing).
    pub prev_planted_local: Option<DVec3>,
}

impl Default for FootState {
    fn default() -> Self {
        Self {
            stance: Stance::Airborne,
            platform_id: 0,
            anchor_local: DVec3::ZERO,
            anchor_normal_local: DVec3::Y,
            anchor_forward_local: DVec3::NEG_Z,
            swing_start_local: DVec3::ZERO,
            swing_start_normal_local: DVec3::Y,
            swing_start_forward_local: DVec3::NEG_Z,
            swing_target_local: DVec3::ZERO,
            swing_target_normal_local: DVec3::Y,
            swing_target_forward_local: DVec3::NEG_Z,
            swing_phase: 0.0,
            swing_duration_s: 0.24,
            initialized: false,
            prev_planted_local: None,
        }
    }
}

/// Validated, RON-serializable configuration for lower-body foot-locking and pelvis IK.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FootLockConfig {
    /// Lateral distance from pelvis center to each hip joint, metres (default `0.105 m`).
    pub hip_half_width_m: f64,
    /// Nominal lateral stance distance from pelvis center to each foot sole, metres (default `0.13 m`).
    pub stance_half_width_m: f64,
    /// Upper leg (femur) length hip -> knee, metres (default `0.44 m`).
    pub upper_leg_len_m: f64,
    /// Lower leg (tibia) length knee -> ankle, metres (default `0.44 m`).
    pub lower_leg_len_m: f64,
    /// Height of the ankle joint above the flat foot sole along foot up, metres (default `0.08 m`).
    pub ankle_height_m: f64,
    /// Soft-extension reach threshold ratio passed to the 2-bone IK solver (default `0.985`).
    pub soft_limit_ratio: f64,
    /// Horizontal drift (platform-local, m) between nominal foot and planted anchor that triggers a step.
    pub step_trigger_distance_m: f64,
    /// Heading yaw drift (rad) between character facing and planted foot that triggers a turn-in-place step.
    pub step_trigger_yaw_rad: f64,
    /// Stride lead factor ahead of nominal foot along travel direction, as a multiple of `step_trigger_distance_m`.
    pub stride_lead_ratio: f64,
    /// Extra vertical lift clearance above `max(start_y, end_y)` at mid-swing, metres (clears stair risers).
    pub step_clearance_m: f64,
    /// Minimum swing phase duration at brisk speeds, seconds.
    pub min_swing_duration_s: f64,
    /// Maximum swing phase duration at slow speeds, seconds.
    pub max_swing_duration_s: f64,
    /// Maximum downward vertical pelvis offset to keep the lowest grounded foot planted, metres.
    pub max_pelvis_drop_m: f64,
    /// Exponential time constant for smooth upward pelvis recovery, seconds.
    pub pelvis_rise_tau_s: f64,
    /// Safety margin inside `soft_reach` when computing pelvis drop, metres (guarantees exact `< 1e-9 m` IK).
    pub pelvis_reach_margin_m: f64,
    /// Maximum anatomical ankle pitch angle (toe up/down) when matching ground slope, radians.
    pub max_ankle_pitch_rad: f64,
    /// Maximum anatomical ankle roll angle (inversion/eversion) when matching cross-slope, radians.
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
            // 38 deg pitch & 34 deg roll: full alignment on 30 deg slopes while rejecting 90 deg stair risers.
            max_ankle_pitch_rad: 38.0_f64.to_radians(),
            max_ankle_roll_rad: 34.0_f64.to_radians(),
        }
    }
}

impl FootLockConfig {
    /// Parses and validates a `FootLockConfig` from a RON text string.
    pub fn from_ron(src: &str) -> Result<Self, IkError> {
        let cfg: Self = ron::from_str(src).map_err(|e| IkError::RonParse(e.to_string()))?;
        cfg.validate()?;
        Ok(cfg)
    }

    /// Validates all parameters for finiteness and valid physical ranges.
    pub fn validate(&self) -> Result<(), IkError> {
        check_non_negative("hip_half_width_m", self.hip_half_width_m)?;
        check_non_negative("stance_half_width_m", self.stance_half_width_m)?;
        check_positive("upper_leg_len_m", self.upper_leg_len_m)?;
        check_positive("lower_leg_len_m", self.lower_leg_len_m)?;
        check_non_negative("ankle_height_m", self.ankle_height_m)?;
        check_range("soft_limit_ratio", self.soft_limit_ratio, 0.500_001, 1.0)?;
        check_positive("step_trigger_distance_m", self.step_trigger_distance_m)?;
        check_range("step_trigger_yaw_rad", self.step_trigger_yaw_rad, 0.05, std::f64::consts::PI)?;
        check_range("stride_lead_ratio", self.stride_lead_ratio, 0.0, 1.5)?;
        check_non_negative("step_clearance_m", self.step_clearance_m)?;
        check_positive("min_swing_duration_s", self.min_swing_duration_s)?;
        check_range("max_swing_duration_s", self.max_swing_duration_s, self.min_swing_duration_s, 5.0)?;
        check_non_negative("max_pelvis_drop_m", self.max_pelvis_drop_m)?;
        check_non_negative("pelvis_rise_tau_s", self.pelvis_rise_tau_s)?;
        let soft_reach = self.soft_limit_ratio * (self.upper_leg_len_m + self.lower_leg_len_m);
        check_range("pelvis_reach_margin_m", self.pelvis_reach_margin_m, 0.0, 0.25 * soft_reach)?;
        check_range("max_ankle_pitch_rad", self.max_ankle_pitch_rad, 0.0, 1.45)?;
        check_range("max_ankle_roll_rad", self.max_ankle_roll_rad, 0.0, 1.45)?;
        Ok(())
    }

    /// Effective leg reach budget used by the pelvis drop solver (`soft_reach - margin`), metres.
    #[inline]
    pub fn pelvis_allowable_reach_m(&self) -> f64 {
        self.soft_limit_ratio * (self.upper_leg_len_m + self.lower_leg_len_m) - self.pelvis_reach_margin_m
    }
}

/// Real-time Gate 6 foot-locking audit telemetry.
///
/// M3 Gate 6 passes when `max_planted_slide_m <= 0.02` and `max_planted_vertical_error_m <= 0.02`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Gate6Metrics {
    /// Worst tangential drift of any planted foot sole in its supporting `MovingFrame`, metres.
    pub max_planted_slide_m: f64,
    /// Worst absolute surface-normal sink or float of any planted foot sole, metres.
    pub max_planted_vertical_error_m: f64,
    /// Total number of planted foot-steps audited.
    pub planted_samples: u64,
    /// Total number of swing steps initiated.
    pub swing_steps_started: u64,
    /// Total number of swing steps completed (landed).
    pub swing_steps_landed: u64,
}

impl Gate6Metrics {
    /// M3 Gate 6 maximum allowed planted foot slide, metres (`2 cm`).
    pub const GATE_6_LIMIT_M: f64 = 0.02;

    /// Returns `true` if both planted slide and planted vertical error satisfy M3 Gate 6 (`<= 2 cm`).
    #[inline]
    pub fn passes_gate_6(&self) -> bool {
        self.max_planted_slide_m <= Self::GATE_6_LIMIT_M && self.max_planted_vertical_error_m <= Self::GATE_6_LIMIT_M
    }
}

/// Character pelvis pose and velocity relative to the supporting [`MovingFrame`].
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CharacterMotion {
    /// Nominal un-dropped world-space pelvis position from character physics, metres.
    pub pelvis_nominal_world: DVec3,
    /// Character world orientation (typically upright facing direction; `-Z` forward, `+Y` up).
    pub character_rotation: DQuat,
    /// Character horizontal velocity relative to the supporting `MovingFrame`, m/s (in platform-local space).
    pub velocity_local: DVec3,
    /// Whether the character controller is currently grounded.
    pub grounded: bool,
}

/// Per-step character motion & ground probe inputs for `FootSolver::step`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LowerBodyInput {
    /// Nominal un-dropped world-space pelvis position from character physics, metres.
    pub pelvis_nominal_world: DVec3,
    /// Character world orientation (typically upright facing direction; `-Z` forward, `+Y` up).
    pub character_rotation: DQuat,
    /// Character horizontal velocity relative to the supporting `MovingFrame`, m/s (in platform-local space).
    pub velocity_local: DVec3,
    /// Whether the character controller is currently grounded.
    pub grounded: bool,
    /// Downward ground hit beneath the left foot probe point.
    pub left_ground: GroundHit,
    /// Downward ground hit beneath the right foot probe point.
    pub right_ground: GroundHit,
}

/// Solved output for one foot and its leg 2-bone IK chain.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SolvedFoot {
    /// Current stance (`Planted`, `Swing`, or `Airborne`).
    pub stance: Stance,
    /// Target foot sole contact position in world space, metres.
    pub sole_target_world: DVec3,
    /// Actual solved foot sole position reconstructed from post-IK ankle position, metres.
    pub solved_sole_world: DVec3,
    /// World-space foot orientation aligned to clamped surface normal.
    pub foot_rotation: DQuat,
    /// Clamped ankle pitch angle relative to character upright, radians (positive = toe up).
    pub ankle_pitch_rad: f64,
    /// Clamped ankle roll angle relative to character upright, radians.
    pub ankle_roll_rad: f64,
    /// Solved 2-bone IK chain for this leg (`root = hip`, `mid = knee`, `end = ankle`).
    pub leg_ik: TwoBoneSolution,
    /// Current step's planted slide error in platform-local tangent plane, metres (`0.0` when swinging).
    pub planted_slide_m: f64,
    /// Current step's planted vertical error along surface normal, metres (`0.0` when swinging).
    pub planted_vertical_error_m: f64,
}

/// Complete lower-body IK, pelvis drop, and foot-locking solution for one simulation step.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LowerBodySolution {
    /// Solved vertical pelvis offset along character up (`<= 0.0`), metres.
    pub pelvis_offset_y: f64,
    /// Final world-space pelvis position after applying `pelvis_offset_y`, metres.
    pub pelvis_world: DVec3,
    /// Solved left foot & leg IK.
    pub left: SolvedFoot,
    /// Solved right foot & leg IK.
    pub right: SolvedFoot,
    /// Cumulative Gate 6 audit telemetry up to and including this step.
    pub metrics: Gate6Metrics,
}

/// Stateful moving-frame foot-locking, swing-arc, and pelvis vertical drop solver.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FootSolver {
    config: FootLockConfig,
    left: FootState,
    right: FootState,
    pelvis_offset_y: f64,
    last_swung: FootSide,
    metrics: Gate6Metrics,
}

impl FootSolver {
    /// Creates a new `FootSolver` after validating `config`.
    pub fn new(config: FootLockConfig) -> Result<Self, IkError> {
        config.validate()?;
        Ok(Self {
            config,
            left: FootState::default(),
            right: FootState::default(),
            pelvis_offset_y: 0.0,
            last_swung: FootSide::Right,
            metrics: Gate6Metrics::default(),
        })
    }

    /// Returns the active configuration.
    pub fn config(&self) -> &FootLockConfig {
        &self.config
    }

    /// Returns persistent state for the requested foot.
    pub fn foot_state(&self, side: FootSide) -> &FootState {
        match side {
            FootSide::Left => &self.left,
            FootSide::Right => &self.right,
        }
    }

    /// Returns the current vertical pelvis offset (`<= 0.0`), metres.
    pub fn pelvis_offset_y(&self) -> f64 {
        self.pelvis_offset_y
    }

    /// Returns cumulative Gate 6 audit metrics.
    pub fn metrics(&self) -> Gate6Metrics {
        self.metrics
    }

    /// Resets cumulative Gate 6 audit counters without disturbing foot stance state.
    pub fn reset_metrics(&mut self) {
        self.metrics = Gate6Metrics::default();
    }

    /// Computes the world-space horizontal column points `(left_probe, right_probe)` where the
    /// caller should cast ground probes before invoking [`Self::step`].
    ///
    /// When a foot is swinging or about to step, the probe point projects ahead of the nominal
    /// hip column along `velocity_local` so stair risers and slope changes are sampled at the
    /// actual landing zone.
    pub fn probe_points_world(
        &self,
        frame: &MovingFrame,
        pelvis_nominal_world: DVec3,
        character_rotation: DQuat,
        velocity_local: DVec3,
    ) -> (DVec3, DVec3) {
        let left_p = self.probe_point_for_side(
            FootSide::Left,
            &self.left,
            frame,
            pelvis_nominal_world,
            character_rotation,
            velocity_local,
        );
        let right_p = self.probe_point_for_side(
            FootSide::Right,
            &self.right,
            frame,
            pelvis_nominal_world,
            character_rotation,
            velocity_local,
        );
        (left_p, right_p)
    }

    fn probe_point_for_side(
        &self,
        side: FootSide,
        state: &FootState,
        frame: &MovingFrame,
        pelvis_nominal_world: DVec3,
        character_rotation: DQuat,
        velocity_local: DVec3,
    ) -> DVec3 {
        let char_rot = quat_normalize(character_rotation);
        let char_up = try_normalize(rotate_vec(char_rot, DVec3::Y)).unwrap_or(DVec3::Y);
        let char_right = try_normalize(rotate_vec(char_rot, DVec3::X)).unwrap_or(DVec3::X);
        let nominal_col_world =
            pelvis_nominal_world + char_right * (side.lateral_sign() * self.config.stance_half_width_m);

        // Project probe down along -char_up to nominal sole height so tilted platforms never
        // introduce pelvis-height parallax into downward ground probes.
        let nominal_leg_drop = self.config.upper_leg_len_m + self.config.lower_leg_len_m;
        let nominal_sole_world = nominal_col_world - char_up * nominal_leg_drop;

        // Project stride lead in platform-local tangent plane when moving.
        let vel_horiz_local = DVec3::new(velocity_local.x, 0.0, velocity_local.z);
        let speed = vec_len(vel_horiz_local);
        let lead_world = if speed > 1e-3
            && (state.stance == Stance::Swing
                || !state.initialized
                || self.would_step(state, frame, nominal_col_world, char_rot))
        {
            let dir_local = vel_horiz_local * (1.0 / speed);
            let speed_scale = clamp(speed / 1.2, 0.35, 1.0);
            frame.dir_to_world(
                dir_local * (self.config.step_trigger_distance_m * self.config.stride_lead_ratio * speed_scale),
            )
        } else {
            DVec3::ZERO
        };

        nominal_sole_world + lead_world
    }

    fn would_step(
        &self,
        state: &FootState,
        frame: &MovingFrame,
        nominal_col_world: DVec3,
        character_rotation: DQuat,
    ) -> bool {
        if state.stance != Stance::Planted {
            return false;
        }
        let char_up = try_normalize(rotate_vec(character_rotation, DVec3::Y)).unwrap_or(DVec3::Y);
        let char_fwd = try_normalize(rotate_vec(character_rotation, DVec3::NEG_Z)).unwrap_or(DVec3::NEG_Z);
        foot_drift_metric(state, frame, nominal_col_world, char_up, char_fwd, &self.config) >= 1.0
    }

    /// Convenience wrapper that probes the ground at [`Self::probe_points_world`] via `probe_fn`
    /// and advances the solver by `dt` seconds.
    pub fn step_with_probe<F>(
        &mut self,
        dt: f64,
        frame: &MovingFrame,
        motion: &CharacterMotion,
        mut probe_fn: F,
    ) -> Result<LowerBodySolution, IkError>
    where
        F: FnMut(DVec3) -> GroundHit,
    {
        let (left_probe, right_probe) = self.probe_points_world(
            frame,
            motion.pelvis_nominal_world,
            motion.character_rotation,
            motion.velocity_local,
        );
        let left_ground = probe_fn(left_probe);
        let right_ground = probe_fn(right_probe);
        self.step(
            dt,
            frame,
            &LowerBodyInput {
                pelvis_nominal_world: motion.pelvis_nominal_world,
                character_rotation: motion.character_rotation,
                velocity_local: motion.velocity_local,
                grounded: motion.grounded,
                left_ground,
                right_ground,
            },
        )
    }

    /// Advances foot locking, swing arcs, pelvis vertical drop, and 2-bone leg IK by `dt` seconds.
    pub fn step(&mut self, dt: f64, frame: &MovingFrame, input: &LowerBodyInput) -> Result<LowerBodySolution, IkError> {
        check_non_negative("dt", dt)?;
        frame.validate()?;
        check_vec3_finite("pelvis_nominal_world", input.pelvis_nominal_world)?;
        check_quat_valid("character_rotation", input.character_rotation)?;
        check_vec3_finite("velocity_local", input.velocity_local)?;
        input.left_ground.validate()?;
        input.right_ground.validate()?;

        let char_rot = quat_normalize(input.character_rotation);
        let char_up = try_normalize(rotate_vec(char_rot, DVec3::Y)).unwrap_or(DVec3::Y);
        let char_right = try_normalize(rotate_vec(char_rot, DVec3::X)).unwrap_or(DVec3::X);
        let char_fwd = try_normalize(rotate_vec(char_rot, DVec3::NEG_Z)).unwrap_or(DVec3::NEG_Z);
        let char_fwd_local = try_normalize(frame.dir_to_local(char_fwd)).unwrap_or(DVec3::NEG_Z);

        let left_nom_world = input.pelvis_nominal_world + char_right * (-self.config.stance_half_width_m);
        let right_nom_world = input.pelvis_nominal_world + char_right * self.config.stance_half_width_m;

        let speed_horiz = libm::sqrt(
            input.velocity_local.x * input.velocity_local.x + input.velocity_local.z * input.velocity_local.z,
        );
        let swing_dur = clamp(
            self.config.step_trigger_distance_m / if speed_horiz > 0.6 { speed_horiz } else { 0.6 },
            self.config.min_swing_duration_s,
            self.config.max_swing_duration_s,
        );

        // Step 1: Handle airborne / initialization / stance updates.
        if !input.grounded {
            self.left.stance = Stance::Airborne;
            self.right.stance = Stance::Airborne;
            self.left.prev_planted_local = None;
            self.right.prev_planted_local = None;
        } else {
            // Initialize uninitialized or airborne feet onto ground hits cleanly.
            init_or_land_foot(&mut self.left, frame, input.left_ground, char_fwd_local);
            init_or_land_foot(&mut self.right, frame, input.right_ground, char_fwd_local);

            // Advance active swings first so a landing foot frees the opposite foot to lift.
            if advance_swing(&mut self.left, dt, frame, input.left_ground, char_fwd_local) {
                self.metrics.swing_steps_landed += 1;
            }
            if advance_swing(&mut self.right, dt, frame, input.right_ground, char_fwd_local) {
                self.metrics.swing_steps_landed += 1;
            }

            // Decide whether to trigger a new swing step (strict alternating bipedal support).
            let left_err = foot_drift_metric(&self.left, frame, left_nom_world, char_up, char_fwd, &self.config);
            let right_err = foot_drift_metric(&self.right, frame, right_nom_world, char_up, char_fwd, &self.config);

            // When starting to walk from a side-by-side stance, trigger the first step cleanly at
            // half threshold so the character steps out naturally without excessive initial lean.
            let trigger_threshold =
                if speed_horiz > 0.25 && self.left.stance == Stance::Planted && self.right.stance == Stance::Planted {
                    let travel_dir =
                        DVec3::new(input.velocity_local.x / speed_horiz, 0.0, input.velocity_local.z / speed_horiz);
                    let foot_stagger = libm::fabs((self.left.anchor_local - self.right.anchor_local).dot(travel_dir));
                    if foot_stagger < 0.08 { 0.50 } else { 1.0 }
                } else {
                    1.0
                };

            let left_can_step = self.left.stance == Stance::Planted
                && self.right.stance == Stance::Planted
                && input.left_ground.valid
                && left_err >= trigger_threshold;
            let right_can_step = self.right.stance == Stance::Planted
                && self.left.stance == Stance::Planted
                && input.right_ground.valid
                && right_err >= trigger_threshold;

            let chosen = match (left_can_step, right_can_step) {
                (true, false) => Some(FootSide::Left),
                (false, true) => Some(FootSide::Right),
                (true, true) => {
                    // Alternate feet when drift is similar; otherwise pick the larger drift.
                    if libm::fabs(left_err - right_err) < 0.15 {
                        Some(match self.last_swung {
                            FootSide::Left => FootSide::Right,
                            FootSide::Right => FootSide::Left,
                        })
                    } else if left_err > right_err {
                        Some(FootSide::Left)
                    } else {
                        Some(FootSide::Right)
                    }
                }
                (false, false) => None,
            };

            if let Some(side) = chosen {
                match side {
                    FootSide::Left => {
                        start_swing(&mut self.left, frame, input.left_ground, char_fwd_local, swing_dur);
                    }
                    FootSide::Right => {
                        start_swing(&mut self.right, frame, input.right_ground, char_fwd_local, swing_dur);
                    }
                }
                self.last_swung = side;
                self.metrics.swing_steps_started += 1;
            }
        }

        // Step 2: Evaluate desired world-space sole targets, surface normals, and ankle orientations.
        let left_target = evaluate_foot_target(&self.left, frame, left_nom_world, char_up, char_fwd, &self.config);
        let right_target = evaluate_foot_target(&self.right, frame, right_nom_world, char_up, char_fwd, &self.config);

        // Step 3: Solve exact quadratic pelvis vertical drop so every grounded foot stays inside
        // the exact-reach zone (`d_allow = soft_reach - margin`) and NEVER floats!
        let left_hip_nom = input.pelvis_nominal_world + char_right * (-self.config.hip_half_width_m);
        let right_hip_nom = input.pelvis_nominal_world + char_right * self.config.hip_half_width_m;
        let d_allow = self.config.pelvis_allowable_reach_m();

        let mut required_drop = 0.0_f64;
        if self.left.stance == Stance::Planted {
            required_drop = required_drop.min(required_pelvis_drop_for_leg(
                left_hip_nom,
                left_target.ankle_world,
                char_up,
                d_allow,
            ));
        }
        if self.right.stance == Stance::Planted {
            required_drop = required_drop.min(required_pelvis_drop_for_leg(
                right_hip_nom,
                right_target.ankle_world,
                char_up,
                d_allow,
            ));
        }
        // Also gently accommodate swinging foot if near touchdown (`swing_phase > 0.75`) so landing is seamless.
        if self.left.stance == Stance::Swing && self.left.swing_phase > 0.75 {
            let blend = (self.left.swing_phase - 0.75) / 0.25;
            let drop = required_pelvis_drop_for_leg(left_hip_nom, left_target.ankle_world, char_up, d_allow);
            required_drop = required_drop.min(drop * blend);
        }
        if self.right.stance == Stance::Swing && self.right.swing_phase > 0.75 {
            let blend = (self.right.swing_phase - 0.75) / 0.25;
            let drop = required_pelvis_drop_for_leg(right_hip_nom, right_target.ankle_world, char_up, d_allow);
            required_drop = required_drop.min(drop * blend);
        }

        required_drop = clamp(required_drop, -self.config.max_pelvis_drop_m, 0.0);

        // Immediate downward drop guarantees 0.0 mm float on the exact frame a step-down or roll
        // happens; upward recovery smooths exponentially for natural weight.
        if required_drop < self.pelvis_offset_y {
            self.pelvis_offset_y = required_drop;
        } else {
            let alpha = exp_smoothing_alpha(dt, self.config.pelvis_rise_tau_s);
            self.pelvis_offset_y += (required_drop - self.pelvis_offset_y) * alpha;
            if self.pelvis_offset_y > 0.0 {
                self.pelvis_offset_y = 0.0;
            }
        }

        let pelvis_world = input.pelvis_nominal_world + char_up * self.pelvis_offset_y;
        let left_hip = pelvis_world + char_right * (-self.config.hip_half_width_m);
        let right_hip = pelvis_world + char_right * self.config.hip_half_width_m;

        // Step 4: Solve analytical 2-bone IK for both legs.
        let left_pole = try_normalize(char_fwd + char_right * (-0.08)).unwrap_or(char_fwd);
        let right_pole = try_normalize(char_fwd + char_right * 0.08).unwrap_or(char_fwd);

        let left_solved = solve_and_audit_foot(
            &mut self.left,
            frame,
            left_hip,
            left_target,
            left_pole,
            char_up,
            &self.config,
            &mut self.metrics,
        )?;
        let right_solved = solve_and_audit_foot(
            &mut self.right,
            frame,
            right_hip,
            right_target,
            right_pole,
            char_up,
            &self.config,
            &mut self.metrics,
        )?;

        Ok(LowerBodySolution {
            pelvis_offset_y: self.pelvis_offset_y,
            pelvis_world,
            left: left_solved,
            right: right_solved,
            metrics: self.metrics,
        })
    }
}

struct EvaluatedFootTarget {
    sole_world: DVec3,
    ankle_world: DVec3,
    foot_up_world: DVec3,
    foot_rotation: DQuat,
    ankle_pitch_rad: f64,
    ankle_roll_rad: f64,
}

fn init_or_land_foot(foot: &mut FootState, frame: &MovingFrame, hit: GroundHit, char_fwd_local: DVec3) {
    if !foot.initialized || foot.stance == Stance::Airborne {
        if hit.valid {
            foot.stance = Stance::Planted;
            foot.platform_id = frame.platform_id;
            foot.anchor_local = frame.point_to_local(hit.point);
            foot.anchor_normal_local = try_normalize(frame.dir_to_local(hit.normal)).unwrap_or(DVec3::Y);
            foot.anchor_forward_local = char_fwd_local;
            foot.swing_phase = 0.0;
            foot.initialized = true;
            foot.prev_planted_local = Some(foot.anchor_local);
        }
    } else if foot.platform_id != frame.platform_id && hit.valid {
        // Re-anchor cleanly when transitioning onto a different platform frame.
        foot.platform_id = frame.platform_id;
        foot.anchor_local = frame.point_to_local(hit.point);
        foot.anchor_normal_local = try_normalize(frame.dir_to_local(hit.normal)).unwrap_or(DVec3::Y);
        foot.anchor_forward_local = char_fwd_local;
        foot.prev_planted_local = Some(foot.anchor_local);
    }
}

fn start_swing(foot: &mut FootState, frame: &MovingFrame, hit: GroundHit, char_fwd_local: DVec3, duration_s: f64) {
    foot.stance = Stance::Swing;
    foot.platform_id = frame.platform_id;
    foot.swing_start_local = foot.anchor_local;
    foot.swing_start_normal_local = foot.anchor_normal_local;
    foot.swing_start_forward_local = foot.anchor_forward_local;
    foot.swing_target_local = frame.point_to_local(hit.point);
    foot.swing_target_normal_local = try_normalize(frame.dir_to_local(hit.normal)).unwrap_or(DVec3::Y);
    foot.swing_target_forward_local = char_fwd_local;
    foot.swing_phase = 0.0;
    foot.swing_duration_s = duration_s;
    foot.prev_planted_local = None;
}

/// Advances an active swing; returns `true` if the foot landed this step.
fn advance_swing(foot: &mut FootState, dt: f64, frame: &MovingFrame, hit: GroundHit, char_fwd_local: DVec3) -> bool {
    if foot.stance != Stance::Swing {
        return false;
    }
    // Continuously refine landing point while swinging so steering or stairs stay exact.
    if hit.valid {
        foot.swing_target_local = frame.point_to_local(hit.point);
        foot.swing_target_normal_local = try_normalize(frame.dir_to_local(hit.normal)).unwrap_or(DVec3::Y);
        foot.swing_target_forward_local = char_fwd_local;
    }

    let dur = if foot.swing_duration_s > 1e-6 { foot.swing_duration_s } else { 0.2 };
    foot.swing_phase += dt / dur;

    if foot.swing_phase >= 1.0 {
        foot.stance = Stance::Planted;
        foot.swing_phase = 0.0;
        foot.platform_id = frame.platform_id;
        foot.anchor_local = foot.swing_target_local;
        foot.anchor_normal_local = foot.swing_target_normal_local;
        foot.anchor_forward_local = foot.swing_target_forward_local;
        foot.prev_planted_local = Some(foot.anchor_local);
        true
    } else {
        false
    }
}

fn foot_drift_metric(
    foot: &FootState,
    frame: &MovingFrame,
    nom_world: DVec3,
    char_up: DVec3,
    char_fwd: DVec3,
    cfg: &FootLockConfig,
) -> f64 {
    if foot.stance != Stance::Planted {
        return 0.0;
    }
    let anchor_world = frame.point_to_world(foot.anchor_local);
    let diff = nom_world - anchor_world;
    // Measure drift strictly perpendicular to char_up (eliminates height-parallax on rolling decks).
    let diff_horiz = diff - char_up * diff.dot(char_up);
    let horiz = vec_len(diff_horiz);
    let dist_ratio = horiz / cfg.step_trigger_distance_m;

    let fwd_a = try_normalize(char_fwd - char_up * char_fwd.dot(char_up)).unwrap_or(DVec3::NEG_Z);
    let anchor_fwd_w = frame.dir_to_world(foot.anchor_forward_local);
    let fwd_b = try_normalize(anchor_fwd_w - char_up * anchor_fwd_w.dot(char_up)).unwrap_or(DVec3::NEG_Z);
    let yaw_err = libm::acos(clamp(fwd_a.dot(fwd_b), -1.0, 1.0));
    let yaw_ratio = yaw_err / cfg.step_trigger_yaw_rad;

    if dist_ratio > yaw_ratio { dist_ratio } else { yaw_ratio }
}

fn evaluate_foot_target(
    foot: &FootState,
    frame: &MovingFrame,
    nominal_col_world: DVec3,
    char_up: DVec3,
    char_fwd: DVec3,
    cfg: &FootLockConfig,
) -> EvaluatedFootTarget {
    let (sole_world, normal_world, forward_world) = match foot.stance {
        Stance::Planted => {
            let s = frame.point_to_world(foot.anchor_local);
            let n = try_normalize(frame.dir_to_world(foot.anchor_normal_local)).unwrap_or(char_up);
            let f = try_normalize(frame.dir_to_world(foot.anchor_forward_local)).unwrap_or(char_fwd);
            (s, n, f)
        }
        Stance::Swing => {
            let u = clamp(foot.swing_phase, 0.0, 1.0);
            let s_curve = smoothstep_quintic(u);
            let bell = swing_bell_c1(u);

            // C^1-smooth horizontal + vertical chord plus riser-clearing lift:
            // At u = 0.5, y = max(start.y, end.y) + step_clearance_m, clearing stair risers cleanly!
            let base_local = foot.swing_start_local + (foot.swing_target_local - foot.swing_start_local) * s_curve;
            let height_diff = libm::fabs(foot.swing_target_local.y - foot.swing_start_local.y);
            let lift_local = (cfg.step_clearance_m + 0.5 * height_diff) * bell;
            let sole_local = DVec3::new(base_local.x, base_local.y + lift_local, base_local.z);

            let n_start = frame.dir_to_world(foot.swing_start_normal_local);
            let n_end = frame.dir_to_world(foot.swing_target_normal_local);
            let n = try_normalize(n_start * (1.0 - s_curve) + n_end * s_curve).unwrap_or(char_up);

            let f_start = frame.dir_to_world(foot.swing_start_forward_local);
            let f_end = frame.dir_to_world(foot.swing_target_forward_local);
            let f = try_normalize(f_start * (1.0 - s_curve) + f_end * s_curve).unwrap_or(char_fwd);

            (frame.point_to_world(sole_local), n, f)
        }
        Stance::Airborne => {
            let drop = 0.85 * (cfg.upper_leg_len_m + cfg.lower_leg_len_m);
            (nominal_col_world - char_up * drop, char_up, char_fwd)
        }
    };

    let (foot_rotation, ankle_pitch_rad, ankle_roll_rad) =
        align_foot_to_normal(forward_world, char_up, normal_world, cfg.max_ankle_pitch_rad, cfg.max_ankle_roll_rad);
    let foot_up_world = try_normalize(rotate_vec(foot_rotation, DVec3::Y)).unwrap_or(char_up);
    let ankle_world = sole_world + foot_up_world * cfg.ankle_height_m;

    EvaluatedFootTarget { sole_world, ankle_world, foot_up_world, foot_rotation, ankle_pitch_rad, ankle_roll_rad }
}

/// Aligns a foot's world orientation to `surface_normal` while clamping local pitch and roll to
/// anatomical ankle limits (`max_pitch_rad`, `max_roll_rad`).
///
/// Returns `(foot_world_rotation, clamped_pitch_rad, clamped_roll_rad)`.
pub fn align_foot_to_normal(
    forward_dir: DVec3,
    char_up: DVec3,
    surface_normal: DVec3,
    max_pitch_rad: f64,
    max_roll_rad: f64,
) -> (DQuat, f64, f64) {
    let up0 = try_normalize(char_up).unwrap_or(DVec3::Y);
    let fwd_proj = forward_dir - up0 * forward_dir.dot(up0);
    let fwd0 = try_normalize(fwd_proj).unwrap_or(DVec3::NEG_Z);
    let right0 = try_normalize(fwd0.cross(up0)).unwrap_or(DVec3::X);
    let back0 = -fwd0;
    let q_upright = quat_from_basis(right0, up0, back0);

    let n = try_normalize(surface_normal).unwrap_or(up0);
    let nx = n.dot(right0);
    let ny = n.dot(up0);
    let nz_fwd = n.dot(fwd0);

    // Avoid inverted normals; project onto upper hemisphere.
    let ny_safe = if ny > 1e-6 { ny } else { 1e-6 };
    let raw_pitch = -libm::atan2(nz_fwd, ny_safe);
    let raw_roll = -libm::atan2(nx, ny_safe);

    let clamped_pitch = clamp(raw_pitch, -max_pitch_rad, max_pitch_rad);
    let clamped_roll = clamp(raw_roll, -max_roll_rad, max_roll_rad);

    let within_rom =
        ny > 0.0 && libm::fabs(raw_pitch) <= max_pitch_rad + 1e-9 && libm::fabs(raw_roll) <= max_roll_rad + 1e-9;

    let clamped_normal = if within_rom {
        n
    } else {
        let q_clamp = quat_from_axis_angle(right0, clamped_pitch) * quat_from_axis_angle(back0, clamped_roll);
        try_normalize(rotate_vec(q_clamp, up0)).unwrap_or(up0)
    };

    let q_tilt = quat_from_rotation_arc(up0, clamped_normal);
    let q_foot = quat_normalize(q_tilt * q_upright);
    (q_foot, clamped_pitch, clamped_roll)
}

/// Computes the exact downward pelvis offset (`<= 0.0`) along `char_up` needed so `hip + dy * char_up`
/// is within distance `d_allow` of `ankle_world`.
pub fn required_pelvis_drop_for_leg(hip_nom: DVec3, ankle_world: DVec3, char_up: DVec3, d_allow: f64) -> f64 {
    let r = hip_nom - ankle_world;
    let v = r.dot(char_up);
    let h_vec = r - char_up * v;
    let h_sq = h_vec.length_squared();
    let d_sq = d_allow * d_allow;

    if v * v + h_sq <= d_sq {
        return 0.0;
    }
    if h_sq >= d_sq {
        // Horizontally beyond reach; drop pelvis toward ankle height (clamped by caller to max_pelvis_drop).
        return if v > 0.0 { -v } else { 0.0 };
    }
    let v_max = libm::sqrt(d_sq - h_sq);
    if v > v_max { v_max - v } else { 0.0 }
}

#[allow(clippy::too_many_arguments)]
fn solve_and_audit_foot(
    foot: &mut FootState,
    frame: &MovingFrame,
    hip_world: DVec3,
    target: EvaluatedFootTarget,
    knee_pole: DVec3,
    char_up: DVec3,
    cfg: &FootLockConfig,
    metrics: &mut Gate6Metrics,
) -> Result<SolvedFoot, IkError> {
    let mid_guess = hip_world - char_up * cfg.upper_leg_len_m + knee_pole * 0.05;
    let end_guess = hip_world - char_up * (cfg.upper_leg_len_m + cfg.lower_leg_len_m);
    let chain = TwoBoneChain {
        root: hip_world,
        mid: mid_guess,
        end: end_guess,
        target: target.ankle_world,
        pole_hint: knee_pole,
        upper_len: cfg.upper_leg_len_m,
        lower_len: cfg.lower_leg_len_m,
        soft_limit_ratio: cfg.soft_limit_ratio,
        local_bone_axis: DVec3::NEG_Y,
        local_pole_axis: DVec3::NEG_Z,
    };
    let leg_ik = solve_two_bone_ik(&chain)?;

    let solved_sole_world = leg_ik.end_pos - target.foot_up_world * cfg.ankle_height_m;
    let mut planted_slide_m = 0.0;
    let mut planted_vertical_error_m = 0.0;

    if foot.stance == Stance::Planted {
        let solved_local = frame.point_to_local(solved_sole_world);
        let anchor_n = try_normalize(foot.anchor_normal_local).unwrap_or(DVec3::Y);

        // Drift relative to locked anchor on the supporting platform.
        let delta_anchor = solved_local - foot.anchor_local;
        let normal_err = libm::fabs(delta_anchor.dot(anchor_n));
        let tangent_anchor = delta_anchor - anchor_n * delta_anchor.dot(anchor_n);
        let slide_anchor = vec_len(tangent_anchor);

        // Step-to-step tangential motion while planted.
        let slide_step = if let Some(prev) = foot.prev_planted_local {
            let d_step = solved_local - prev;
            let t_step = d_step - anchor_n * d_step.dot(anchor_n);
            vec_len(t_step)
        } else {
            0.0
        };
        foot.prev_planted_local = Some(solved_local);

        planted_slide_m = if slide_anchor > slide_step { slide_anchor } else { slide_step };
        planted_vertical_error_m = normal_err;

        check_finite("planted_slide_m", planted_slide_m)?;
        check_finite("planted_vertical_error_m", planted_vertical_error_m)?;

        if planted_slide_m > metrics.max_planted_slide_m {
            metrics.max_planted_slide_m = planted_slide_m;
        }
        if planted_vertical_error_m > metrics.max_planted_vertical_error_m {
            metrics.max_planted_vertical_error_m = planted_vertical_error_m;
        }
        metrics.planted_samples += 1;
    }

    Ok(SolvedFoot {
        stance: foot.stance,
        sole_target_world: target.sole_world,
        solved_sole_world,
        foot_rotation: target.foot_rotation,
        ankle_pitch_rad: target.ankle_pitch_rad,
        ankle_roll_rad: target.ankle_roll_rad,
        leg_ik,
        planted_slide_m,
        planted_vertical_error_m,
    })
}

/// Helper for smoothly blending two `DQuat` orientations deterministically (used in swing interpolation).
#[allow(dead_code)]
pub(crate) fn blend_foot_rot(a: DQuat, b: DQuat, t: f64) -> DQuat {
    quat_slerp(a, b, t)
}
