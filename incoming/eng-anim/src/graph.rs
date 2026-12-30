//! Deterministic 60 Hz animation graph controller, state machine, RON save/load, and sub-step blending.

use crate::error::{
    AnimError, check_finite, check_non_negative, check_positive, check_quat_valid, check_range, check_vec3_finite,
};
use crate::foot_lock::{CharacterMotion, FootLockConfig, FootSolver, Gate6Metrics, GroundHit, MovingFrame};
use crate::math::{
    canonical_vec3, canonical_zero, clamp, exp_smoothing_alpha, quat_normalize, rotate_vec, smoothstep_quintic,
    try_normalize, vec_len, wrap_unit_phase,
};
use crate::movement::{Movement, MovementSet, PhaseDriver};
use crate::pose::{
    BodyPose, SkeletonDims, apply_foot_lock, blend_movements_local, interpolate_poses, interpolate_poses_validated,
};
use glam::{DQuat, DVec3};
use serde::{Deserialize, Serialize};

/// Canonical fixed simulation step duration (60 Hz).
pub const FIXED_DT: f64 = 1.0 / 60.0;

/// Schema version embedded in serialized [`AnimState`] documents.
pub const STATE_SCHEMA_VERSION: u32 = 1;

const WEIGHT_SUM_TOL: f64 = 1e-6;

/// Validated animation graph tuning loaded from RON.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnimConfig {
    pub idle_to_walk_speed_mps: f64,
    pub walk_to_idle_speed_mps: f64,
    pub walk_to_run_speed_mps: f64,
    pub run_to_walk_speed_mps: f64,
    pub crouch_height_ratio: f64,
    pub crouch_hysteresis: f64,
    pub blend_duration_s: f64,
    pub ik_fade_duration_s: f64,
    pub crouch_smooth_tau_s: f64,
    pub turn_smooth_tau_s: f64,
    pub max_turn_rate_rad_s: f64,
    pub foot_lock: FootLockConfig,
}

impl Default for AnimConfig {
    fn default() -> Self {
        Self {
            idle_to_walk_speed_mps: 0.18,
            walk_to_idle_speed_mps: 0.10,
            walk_to_run_speed_mps: 3.0,
            run_to_walk_speed_mps: 2.5,
            crouch_height_ratio: 0.90,
            crouch_hysteresis: 0.03,
            blend_duration_s: 0.24,
            ik_fade_duration_s: 0.38,
            crouch_smooth_tau_s: 0.08,
            turn_smooth_tau_s: 0.06,
            max_turn_rate_rad_s: 6.0,
            foot_lock: FootLockConfig::default(),
        }
    }
}

const BUILTIN_CONFIG_RON: &str = include_str!("../data/config.ron");

impl AnimConfig {
    pub fn builtin() -> Result<Self, AnimError> {
        Self::from_ron(BUILTIN_CONFIG_RON)
    }

    pub fn from_ron(src: &str) -> Result<Self, AnimError> {
        let cfg: Self = ron::from_str(src).map_err(|e| AnimError::RonParse(e.to_string()))?;
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), AnimError> {
        check_positive("idle_to_walk_speed_mps", self.idle_to_walk_speed_mps)?;
        check_non_negative("walk_to_idle_speed_mps", self.walk_to_idle_speed_mps)?;
        if self.walk_to_idle_speed_mps >= self.idle_to_walk_speed_mps {
            return Err(AnimError::OutOfRange {
                field: "walk_to_idle_speed_mps",
                value: self.walk_to_idle_speed_mps,
                min: 0.0,
                max: self.idle_to_walk_speed_mps,
            });
        }
        check_positive("walk_to_run_speed_mps", self.walk_to_run_speed_mps)?;
        if self.walk_to_run_speed_mps <= self.idle_to_walk_speed_mps {
            return Err(AnimError::OutOfRange {
                field: "walk_to_run_speed_mps",
                value: self.walk_to_run_speed_mps,
                min: self.idle_to_walk_speed_mps,
                max: 50.0,
            });
        }
        check_range(
            "run_to_walk_speed_mps",
            self.run_to_walk_speed_mps,
            self.idle_to_walk_speed_mps,
            self.walk_to_run_speed_mps,
        )?;
        if self.run_to_walk_speed_mps >= self.walk_to_run_speed_mps {
            return Err(AnimError::OutOfRange {
                field: "run_to_walk_speed_mps",
                value: self.run_to_walk_speed_mps,
                min: self.idle_to_walk_speed_mps,
                max: self.walk_to_run_speed_mps,
            });
        }
        check_range("crouch_height_ratio", self.crouch_height_ratio, 0.25, 0.98)?;
        check_range("crouch_hysteresis", self.crouch_hysteresis, 0.0, 0.20)?;
        check_range("blend_duration_s", self.blend_duration_s, 0.01, 5.0)?;
        check_range("ik_fade_duration_s", self.ik_fade_duration_s, 0.01, 5.0)?;
        check_non_negative("crouch_smooth_tau_s", self.crouch_smooth_tau_s)?;
        check_non_negative("turn_smooth_tau_s", self.turn_smooth_tau_s)?;
        check_positive("max_turn_rate_rad_s", self.max_turn_rate_rad_s)?;
        self.foot_lock.validate()
    }
}

/// Physical motion input for one body per fixed 60 Hz step.
///
/// Mirrors `eng_physics::CharacterState` (position, velocity, ground, grounded, ladder, height)
/// plus facing rotation, full standing height, and turn rate relative to the surface stood on.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BodyInput {
    /// World position of the feet (lowest point of capsule).
    pub position: DVec3,
    /// World facing rotation of the body (Y-up, -Z forward).
    pub rotation: DQuat,
    /// Velocity relative to the ground or climb surface, in that surface's local frame (m/s).
    pub relative_velocity: DVec3,
    /// Yaw turn rate relative to the ground stood on (rad/s).
    pub turn_rate_rad_s: f64,
    /// Current capsule standing height (m).
    pub height: f64,
    /// Nominal full standing height (m).
    pub full_height: f64,
    /// True when standing on ground; false when airborne or climbing a ladder.
    pub grounded: bool,
    /// Active ladder/climb support id when climbing.
    pub ladder: Option<u64>,
    /// Active supporting body id (ground stood on or body climbed).
    pub ground: Option<u64>,
}

impl BodyInput {
    pub fn standing_idle() -> Self {
        Self {
            position: DVec3::ZERO,
            rotation: DQuat::IDENTITY,
            relative_velocity: DVec3::ZERO,
            turn_rate_rad_s: 0.0,
            height: 1.8,
            full_height: 1.8,
            grounded: true,
            ladder: None,
            ground: Some(0),
        }
    }

    pub fn validate(&self) -> Result<(), AnimError> {
        check_vec3_finite("input.position", self.position)?;
        check_quat_valid("input.rotation", self.rotation)?;
        check_vec3_finite("input.relative_velocity", self.relative_velocity)?;
        check_finite("input.turn_rate_rad_s", self.turn_rate_rad_s)?;
        check_positive("input.full_height", self.full_height)?;
        check_range("input.height", self.height, 0.05, self.full_height * 1.5)?;
        Ok(())
    }
}

/// Result produced by one 60 Hz animation step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AnimStepOutput {
    pub active_movement: Movement,
    pub weights: [f64; Movement::COUNT],
    pub phases: [f64; Movement::COUNT],
    pub distance_walked_m: f64,
    pub distance_climbed_m: f64,
    pub foot_down_hint: [bool; 2],
    pub pose: BodyPose,
    pub foot_metrics: Gate6Metrics,
}

/// Complete serializable state of one body's animation controller.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnimState {
    pub schema_version: u32,
    pub active: Movement,
    pub weights: [f64; Movement::COUNT],
    pub blend_start_weights: [f64; Movement::COUNT],
    pub blend_phase: f64,
    pub phases: [f64; Movement::COUNT],
    pub distance_walked_m: f64,
    pub distance_climbed_m: f64,
    pub crouched: bool,
    pub was_grounded: bool,
    pub was_climbing: bool,
    pub crouch_scale: f64,
    pub smoothed_turn_rate: f64,
    pub ik_fade_active: bool,
    pub ik_fade_phase: f64,
    pub ik_fade_from_local: BodyPose,
    pub prev_pose: BodyPose,
    pub curr_pose: BodyPose,
    pub has_pose: bool,
    pub foot_solver: FootSolver,
}

impl AnimState {
    pub fn new(foot_lock: FootLockConfig) -> Result<Self, AnimError> {
        let mut weights = [0.0; Movement::COUNT];
        weights[Movement::Idle.index()] = 1.0;
        let idle_pose = BodyPose::identity();
        Ok(Self {
            schema_version: STATE_SCHEMA_VERSION,
            active: Movement::Idle,
            weights,
            blend_start_weights: weights,
            blend_phase: 1.0,
            phases: [0.0; Movement::COUNT],
            distance_walked_m: 0.0,
            distance_climbed_m: 0.0,
            crouched: false,
            was_grounded: true,
            was_climbing: false,
            crouch_scale: 0.0,
            smoothed_turn_rate: 0.0,
            ik_fade_active: false,
            ik_fade_phase: 1.0,
            ik_fade_from_local: idle_pose,
            prev_pose: idle_pose,
            curr_pose: idle_pose,
            has_pose: false,
            foot_solver: FootSolver::new(foot_lock)?,
        })
    }

    pub fn validate(&self) -> Result<(), AnimError> {
        if self.schema_version != STATE_SCHEMA_VERSION {
            return Err(AnimError::UnsupportedStateVersion {
                expected: STATE_SCHEMA_VERSION,
                found: self.schema_version,
            });
        }
        validate_unit_weights("state.weights", &self.weights)?;
        validate_unit_weights("state.blend_start_weights", &self.blend_start_weights)?;
        check_range("state.blend_phase", self.blend_phase, 0.0, 1.0)?;
        for m in Movement::ALL {
            check_range("state.phase", self.phases[m.index()], 0.0, 1.0)?;
        }
        check_non_negative("state.distance_walked_m", self.distance_walked_m)?;
        check_non_negative("state.distance_climbed_m", self.distance_climbed_m)?;
        check_range("state.crouch_scale", self.crouch_scale, 0.0, 1.5)?;
        check_finite("state.smoothed_turn_rate", self.smoothed_turn_rate)?;
        check_range("state.ik_fade_phase", self.ik_fade_phase, 0.0, 1.0)?;
        self.ik_fade_from_local.validate()?;
        self.prev_pose.validate()?;
        self.curr_pose.validate()?;
        self.foot_solver.validate()
    }

    pub fn to_ron(&self) -> Result<String, AnimError> {
        self.validate()?;
        ron::to_string(self).map_err(|e| AnimError::RonEncode(e.to_string()))
    }

    pub fn from_ron(src: &str) -> Result<Self, AnimError> {
        let state: Self = ron::from_str(src).map_err(|e| AnimError::RonParse(e.to_string()))?;
        state.validate()?;
        Ok(state)
    }
}

fn validate_unit_weights(field: &'static str, w: &[f64; Movement::COUNT]) -> Result<(), AnimError> {
    let mut sum = 0.0;
    for &v in w {
        if !v.is_finite() {
            return Err(AnimError::NonFinite { field, value: v });
        }
        if !(-1e-9..=1.0 + 1e-9).contains(&v) {
            return Err(AnimError::InvalidWeights { sum: v });
        }
        sum += v;
    }
    if libm::fabs(sum - 1.0) > WEIGHT_SUM_TOL {
        return Err(AnimError::InvalidWeights { sum });
    }
    Ok(())
}

/// Stateless config + movement library paired with per-body mutable [`AnimState`].
#[derive(Clone, Debug)]
pub struct AnimController {
    config: AnimConfig,
    movements: MovementSet,
    dims: SkeletonDims,
    pub state: AnimState,
}

impl AnimController {
    pub fn builtin() -> Result<Self, AnimError> {
        Self::new(AnimConfig::builtin()?, MovementSet::builtin()?)
    }

    pub fn new(config: AnimConfig, movements: MovementSet) -> Result<Self, AnimError> {
        config.validate()?;
        let dims = SkeletonDims::from_foot_lock(&config.foot_lock);
        let state = AnimState::new(config.foot_lock.clone())?;
        Ok(Self { config, movements, dims, state })
    }

    pub fn config(&self) -> &AnimConfig {
        &self.config
    }

    pub fn movements(&self) -> &MovementSet {
        &self.movements
    }

    pub fn save_state_ron(&self) -> Result<String, AnimError> {
        self.state.to_ron()
    }

    pub fn load_state_ron(&mut self, src: &str) -> Result<(), AnimError> {
        let loaded = AnimState::from_ron(src)?;
        self.state = loaded;
        Ok(())
    }

    /// Blends cleanly between the previous step `N` pose and the current step `N+1` pose.
    pub fn sample_interpolated(&self, alpha: f64) -> Result<BodyPose, AnimError> {
        interpolate_poses(&self.state.prev_pose, &self.state.curr_pose, alpha)
    }

    /// Advances the body by one fixed step using a ground probe callback for multi-point sole fitting.
    pub fn step_with_probe<F: FnMut(DVec3) -> GroundHit>(
        &mut self,
        dt: f64,
        frame: &MovingFrame,
        input: &BodyInput,
        mut probe_fn: F,
    ) -> Result<AnimStepOutput, AnimError> {
        self.step_inner(dt, frame, input, |solver, motion| solver.step_with_probe(dt, frame, motion, &mut probe_fn))
    }

    /// Convenience wrapper using pre-computed left and right ground hits instead of a probe callback.
    pub fn step_with_hits(
        &mut self,
        dt: f64,
        frame: &MovingFrame,
        input: &BodyInput,
        left_ground: GroundHit,
        right_ground: GroundHit,
    ) -> Result<AnimStepOutput, AnimError> {
        left_ground.validate()?;
        right_ground.validate()?;
        self.step_inner(dt, frame, input, |solver, motion| solver.step(dt, frame, motion, left_ground, right_ground))
    }

    fn step_inner<S>(
        &mut self,
        dt: f64,
        frame: &MovingFrame,
        input: &BodyInput,
        mut solve_feet: S,
    ) -> Result<AnimStepOutput, AnimError>
    where
        S: FnMut(&mut FootSolver, &CharacterMotion) -> Result<crate::foot_lock::LowerBodySolution, AnimError>,
    {
        check_non_negative("dt", dt)?;
        frame.validate()?;
        input.validate()?;

        let root_rot = quat_normalize(input.rotation);
        let up_w = try_normalize(rotate_vec(root_rot, DVec3::Y)).unwrap_or(DVec3::Y);
        let up_l = try_normalize(frame.dir_to_local(up_w)).unwrap_or(DVec3::Y);
        let vel_v = input.relative_velocity.dot(up_l);
        let vel_h = input.relative_velocity - up_l * vel_v;
        let speed_h = vec_len(vel_h);
        let speed_climb = libm::fabs(input.relative_velocity.y).max(vec_len(input.relative_velocity));

        let next = self.choose_next_movement(input, speed_h);
        let prev_active = self.state.active;
        let climbing = input.ladder.is_some();
        let ik_now = input.grounded && !climbing;
        let ik_prev = self.state.was_grounded && !self.state.was_climbing;

        if next != prev_active {
            self.state.blend_start_weights = self.state.weights;
            self.state.blend_phase = 0.0;
            if next == Movement::Land {
                self.state.phases[Movement::Land.index()] = 0.0;
            }
            self.state.active = next;
        }

        // Snapshot pose before flipping IK on/off or entering/leaving climb to prevent single-step snaps.
        // Snap weights to the target movement here so only a single quintic fade acts on the pose (no s1*s2 steepening).
        if self.state.has_pose && (ik_now != ik_prev || (climbing != self.state.was_climbing)) {
            self.state.ik_fade_from_local = self.state.curr_pose.to_local(input.position, root_rot);
            self.state.ik_fade_phase = 0.0;
            self.state.ik_fade_active = true;
            self.state.weights = [0.0; Movement::COUNT];
            self.state.weights[self.state.active.index()] = 1.0;
            self.state.blend_start_weights = self.state.weights;
            self.state.blend_phase = 1.0;
            if !ik_now {
                self.state.foot_solver.reset_airborne();
            }
        }

        // Smooth movement weight crossfade with quintic easing (zero slope at endpoints).
        if self.state.blend_phase < 1.0 {
            self.state.blend_phase =
                canonical_zero((self.state.blend_phase + dt / self.config.blend_duration_s).min(1.0));
            let s = smoothstep_quintic(self.state.blend_phase);
            let inv = 1.0 - s;
            let active_idx = self.state.active.index();
            let mut sum = 0.0;
            for i in 0..Movement::COUNT {
                let target = if i == active_idx { 1.0 } else { 0.0 };
                let v = canonical_zero(self.state.blend_start_weights[i] * inv + target * s);
                self.state.weights[i] = v;
                sum += v;
            }
            if sum > 1e-12 {
                let inv_sum = 1.0 / sum;
                for v in &mut self.state.weights {
                    *v = canonical_zero(*v * inv_sum);
                }
            }
        }

        // Advance phase strictly according to each movement's configured driver (distance for walk/run).
        let dist_h = speed_h * dt;
        let dist_c = speed_climb * dt;
        if ik_now {
            self.state.distance_walked_m = canonical_zero(self.state.distance_walked_m + dist_h);
        }
        if climbing {
            self.state.distance_climbed_m = canonical_zero(self.state.distance_climbed_m + dist_c);
        }
        for m in Movement::ALL {
            let desc = self.movements.get(m);
            let idx = m.index();
            let p = self.state.phases[idx];
            let next_p = match desc.driver {
                PhaseDriver::Time => wrap_unit_phase(p + dt / desc.length_s),
                PhaseDriver::Distance => wrap_unit_phase(p + dist_h / desc.stride_m),
                PhaseDriver::ClimbDistance => wrap_unit_phase(p + dist_c / desc.stride_m),
                PhaseDriver::OneShot => clamp(p + dt / desc.length_s, 0.0, 1.0),
            };
            self.state.phases[idx] = canonical_zero(next_p);
        }

        // Smooth crouch scale and turn bank so instantaneous height/turn changes never snap.
        let target_crouch =
            if self.state.crouched { clamp((1.0 - input.height / input.full_height) / 0.20, 0.5, 1.25) } else { 0.0 };
        let crouch_alpha = exp_smoothing_alpha(dt, self.config.crouch_smooth_tau_s);
        self.state.crouch_scale =
            canonical_zero(self.state.crouch_scale + (target_crouch - self.state.crouch_scale) * crouch_alpha);

        let clamped_turn =
            clamp(input.turn_rate_rad_s, -self.config.max_turn_rate_rad_s, self.config.max_turn_rate_rad_s);
        let turn_alpha = exp_smoothing_alpha(dt, self.config.turn_smooth_tau_s);
        self.state.smoothed_turn_rate =
            canonical_zero(self.state.smoothed_turn_rate + (clamped_turn - self.state.smoothed_turn_rate) * turn_alpha);

        // Evaluate and blend all active movements in body-local space, skipping legs when FootSolver overwrites them.
        let local_pose = blend_movements_local(
            &self.movements,
            &self.state.phases,
            &self.state.weights,
            self.state.smoothed_turn_rate,
            self.state.crouch_scale,
            &self.dims,
            ik_now,
        );
        let mut world_pose = if ik_now {
            local_pose.world_upper(input.position, root_rot)
        } else {
            local_pose.to_world(input.position, root_rot)
        };

        // Run moving-frame foot-locking when standing on ground (not climbing or falling).
        if ik_now {
            let blended_pelvis_y = (local_pose.joints[0].position.y).max(0.25);
            let motion = CharacterMotion {
                pelvis_nominal_world: canonical_vec3(input.position + up_w * blended_pelvis_y),
                character_rotation: root_rot,
                velocity_local: input.relative_velocity,
                grounded: true,
            };
            let sol = solve_feet(&mut self.state.foot_solver, &motion)?;
            apply_foot_lock(&mut world_pose, &sol, root_rot);
        }

        // Crossfade across IK on/off or climb transitions using a single quintic ease.
        if self.state.ik_fade_active {
            self.state.ik_fade_phase =
                canonical_zero((self.state.ik_fade_phase + dt / self.config.ik_fade_duration_s).min(1.0));
            let s = smoothstep_quintic(self.state.ik_fade_phase);
            let from_w = self.state.ik_fade_from_local.to_world(input.position, root_rot);
            world_pose = interpolate_poses_validated(&from_w, &world_pose, s);
            if self.state.ik_fade_phase >= 1.0 {
                self.state.ik_fade_active = false;
            }
        }

        self.state.was_grounded = input.grounded;
        self.state.was_climbing = climbing;
        if self.state.has_pose {
            self.state.prev_pose = self.state.curr_pose;
        } else {
            self.state.prev_pose = world_pose;
            self.state.has_pose = true;
        }
        self.state.curr_pose = world_pose;

        let active_desc = self.movements.get(self.state.active);
        let active_phase = self.state.phases[self.state.active.index()];
        let foot_down_hint =
            [active_desc.is_left_foot_down(active_phase), active_desc.is_right_foot_down(active_phase)];

        Ok(AnimStepOutput {
            active_movement: self.state.active,
            weights: self.state.weights,
            phases: self.state.phases,
            distance_walked_m: self.state.distance_walked_m,
            distance_climbed_m: self.state.distance_climbed_m,
            foot_down_hint,
            pose: world_pose,
            foot_metrics: self.state.foot_solver.metrics(),
        })
    }

    fn choose_next_movement(&mut self, input: &BodyInput, speed_h: f64) -> Movement {
        if input.ladder.is_some() {
            self.state.crouched = false;
            return Movement::Climb;
        }
        if !input.grounded {
            return Movement::Fall;
        }

        let ratio = input.height / input.full_height;
        let enter_crouch = self.config.crouch_height_ratio - self.config.crouch_hysteresis;
        let exit_crouch = self.config.crouch_height_ratio + self.config.crouch_hysteresis;
        self.state.crouched = if self.state.crouched { ratio < exit_crouch } else { ratio < enter_crouch };

        // Landing one-shot triggers whenever coming from airborne (not from a ladder).
        if !self.state.was_grounded && !self.state.was_climbing {
            return Movement::Land;
        }
        if self.state.active == Movement::Land && self.state.phases[Movement::Land.index()] < 1.0 {
            return Movement::Land;
        }

        let moving = match self.state.active {
            Movement::Walk | Movement::Run | Movement::CrouchWalk => speed_h >= self.config.walk_to_idle_speed_mps,
            _ => speed_h >= self.config.idle_to_walk_speed_mps,
        };
        if self.state.crouched {
            return if moving { Movement::CrouchWalk } else { Movement::Crouch };
        }
        if !moving {
            return Movement::Idle;
        }

        let running = match self.state.active {
            Movement::Run => speed_h >= self.config.run_to_walk_speed_mps,
            _ => speed_h >= self.config.walk_to_run_speed_mps,
        };
        if running { Movement::Run } else { Movement::Walk }
    }
}
