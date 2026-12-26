//! Main deterministic `CameraRig` state machine with $C^2$ mode transitions, floating-origin `f64`
//! tracking, analytical springs, boom-arm obstacle clamping, and serializable save/restore.

use serde::{Deserialize, Serialize};

use crate::error::{CameraError, parse_ron, to_ron_pretty};
use crate::math::{Pose, Quat, Vec3, smootherstep_c2, wrap_angle_rad};
use crate::mode::{CameraMode, CameraRigConfig};
use crate::obstacle::{BoomArmState, CameraObstacleQuery};
use crate::shake::{ShakeState, smooth_noise_1d};
use crate::spring::{ScalarSpring, Vec3Spring};

/// Per-frame target state fed to [`CameraRig::step`].
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TargetState {
    /// Subject anchor position in `f64` world metres (e.g. character feet or vehicle origin).
    pub position: Vec3,
    /// Subject linear velocity in world `m/s`.
    pub velocity: Vec3,
    /// Subject orientation in world space (must be a finite unit quaternion).
    pub rotation: Quat,
    /// Optional moving/rolling platform pose (e.g. ship hull) for `DeckHorizonLock` / `Spyglass`.
    pub platform: Option<Pose>,
    /// User horizontal aim yaw in radians (about `+Y`, `0` = `-Z`).
    pub aim_yaw: f64,
    /// User vertical aim pitch in radians (about local `+X`, positive looks up).
    pub aim_pitch: f64,
    /// Normalized zoom control in `[0.0, 1.0]` (used by `Orbit` and `Spyglass`).
    pub zoom: f64,
}

impl Default for TargetState {
    fn default() -> Self {
        Self {
            position: Vec3::ZERO,
            velocity: Vec3::ZERO,
            rotation: Quat::IDENTITY,
            platform: None,
            aim_yaw: 0.0,
            aim_pitch: 0.0,
            zoom: 0.0,
        }
    }
}

impl TargetState {
    pub fn validate(&self) -> Result<(), CameraError> {
        if !self.position.is_finite() {
            return Err(CameraError::non_finite("target.position"));
        }
        if !self.velocity.is_finite() {
            return Err(CameraError::non_finite("target.velocity"));
        }
        if !self.rotation.is_unit(1e-3) {
            return Err(CameraError::not_unit_quat("target.rotation"));
        }
        if let Some(platform) = &self.platform {
            platform.validate("target.platform")?;
        }
        if !self.aim_yaw.is_finite() {
            return Err(CameraError::non_finite("target.aim_yaw"));
        }
        if !self.aim_pitch.is_finite() {
            return Err(CameraError::non_finite("target.aim_pitch"));
        }
        if !self.zoom.is_finite() || !(0.0..=1.0).contains(&self.zoom) {
            return Err(CameraError::out_of_range("target.zoom", "must be finite and in [0, 1]"));
        }
        Ok(())
    }
}

/// Single-precision render-relative pose derived from `f64` world coordinates without 100 km jitter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RenderPose {
    pub position: [f32; 3],
    pub rotation: [f32; 4],
    pub fov_deg: f32,
}

/// Output camera pose and lens state produced by [`CameraRig::step`].
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CameraOutput {
    pub position: Vec3,
    pub rotation: Quat,
    pub fov_deg: f64,
    pub obstructed: bool,
    pub blend_alpha: f64,
}

impl CameraOutput {
    /// Converts world `f64` coordinates into `f32` relative to a floating rendering origin (zero 100 km jitter).
    pub fn to_render_relative(self, floating_origin: Vec3) -> RenderPose {
        let rel = self.position - floating_origin;
        RenderPose {
            position: [rel.x as f32, rel.y as f32, rel.z as f32],
            rotation: [self.rotation.x as f32, self.rotation.y as f32, self.rotation.z as f32, self.rotation.w as f32],
            fov_deg: self.fov_deg as f32,
        }
    }
}

/// Active $C^2$ transition between a captured pose/FOV and the new active mode.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ModeTransition {
    from_pos: Vec3,
    from_rot: Quat,
    from_fov: f64,
    elapsed: f64,
    duration: f64,
}

/// Cached exponential smoothing factor `1 - exp(-omega * dt)` for constant-`dt` fast path.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct ExpCache {
    dt: f64,
    omega: f64,
    alpha: f64,
}

impl ExpCache {
    #[inline]
    fn alpha(&mut self, omega: f64, dt: f64) -> f64 {
        if self.dt == dt && self.omega == omega && self.dt > 0.0 {
            self.alpha
        } else {
            self.dt = dt;
            self.omega = omega;
            self.alpha = 1.0 - libm::exp(-omega * dt);
            self.alpha
        }
    }
}

/// Cached trig for `(yaw, pitch, roll) -> Quat` avoiding repeated `libm::sin`/`cos` when aim is steady.
#[derive(Clone, Copy, Debug, PartialEq)]
struct EulerCache {
    yaw: f64,
    pitch: f64,
    roll: f64,
    quat: Quat,
    valid: bool,
}

impl Default for EulerCache {
    fn default() -> Self {
        Self { yaw: 0.0, pitch: 0.0, roll: 0.0, quat: Quat::IDENTITY, valid: false }
    }
}

impl EulerCache {
    #[inline]
    fn quat(&mut self, yaw: f64, pitch: f64, roll: f64) -> Quat {
        if self.valid && self.yaw == yaw && self.pitch == pitch && self.roll == roll {
            self.quat
        } else {
            self.yaw = yaw;
            self.pitch = pitch;
            self.roll = roll;
            self.quat = Quat::from_yaw_pitch_roll(yaw, pitch, roll);
            self.valid = true;
            self.quat
        }
    }
}

/// Stateful, bit-exact deterministic camera rig supporting all 6 modes and RON save/restore.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CameraRig {
    config: CameraRigConfig,
    /// Relative spring offset from pivot/desired anchor (keeps full `f64` precision at 100 km+).
    pos_spring: Vec3Spring,
    /// Smoothed camera world orientation.
    rotation: Quat,
    /// Analytical FOV spring in degrees.
    fov_spring: ScalarSpring,
    /// Damped deck roll and pitch angles (radians) for `DeckHorizonLock`.
    horizon_roll: ScalarSpring,
    horizon_pitch: ScalarSpring,
    /// Current obstacle-clamped boom-arm state.
    boom: BoomArmState,
    /// Trauma shake and directional recoil state.
    shake: ShakeState,
    /// Active spline rail cursor (seconds).
    rail_time: f64,
    /// Total elapsed rig time (seconds) for deterministic spyglass sway.
    elapsed_time: f64,
    /// Optional active $C^2$ quintic transition from previous mode.
    transition: Option<ModeTransition>,
    /// Last emitted output (used as blend origin on mode switches).
    last_output: CameraOutput,
    /// Whether the rig has been snapped/initialized to its first target pose.
    initialized: bool,
    #[serde(skip)]
    rot_cache: ExpCache,
    #[serde(skip)]
    euler_cache: EulerCache,
}

impl CameraRig {
    /// Creates a new validated [`CameraRig`] with deterministic shake seed.
    pub fn new(config: CameraRigConfig, seed: u64) -> Result<Self, CameraError> {
        config.validate()?;
        let (init_fov, init_boom, init_rail_time) = initial_mode_values(&config.mode, &config.boom);
        Ok(Self {
            config,
            pos_spring: Vec3Spring::new(Vec3::ZERO),
            rotation: Quat::IDENTITY,
            fov_spring: ScalarSpring::new(init_fov),
            horizon_roll: ScalarSpring::new(0.0),
            horizon_pitch: ScalarSpring::new(0.0),
            boom: BoomArmState::new(init_boom),
            shake: ShakeState::new(seed),
            rail_time: init_rail_time,
            elapsed_time: 0.0,
            transition: None,
            last_output: CameraOutput {
                position: Vec3::ZERO,
                rotation: Quat::IDENTITY,
                fov_deg: init_fov,
                obstructed: false,
                blend_alpha: 1.0,
            },
            initialized: false,
            rot_cache: ExpCache::default(),
            euler_cache: EulerCache::default(),
        })
    }

    /// Serializes the entire rig state (including springs, trauma, transitions, and rail time) to RON.
    pub fn save_ron(&self) -> Result<String, CameraError> {
        self.validate()?;
        to_ron_pretty(self)
    }

    /// Restores and validates a saved rig from RON text for bit-exact continuation.
    pub fn load_ron(text: &str) -> Result<Self, CameraError> {
        let rig: Self = parse_ron(text)?;
        rig.validate()?;
        Ok(rig)
    }

    /// Validates all configuration parameters and internal state invariants.
    pub fn validate(&self) -> Result<(), CameraError> {
        self.config.validate()?;
        self.shake.validate()?;
        if !self.pos_spring.value.is_finite() || !self.pos_spring.velocity.is_finite() {
            return Err(CameraError::non_finite("rig.pos_spring"));
        }
        if !self.rotation.is_unit(1e-3) {
            return Err(CameraError::not_unit_quat("rig.rotation"));
        }
        if !self.fov_spring.value.is_finite()
            || !self.fov_spring.velocity.is_finite()
            || self.fov_spring.value <= 1.0
            || self.fov_spring.value >= 179.0
        {
            return Err(CameraError::out_of_range("rig.fov_spring", "must be finite and in (1, 179)"));
        }
        if !self.horizon_roll.value.is_finite()
            || !self.horizon_roll.velocity.is_finite()
            || !self.horizon_pitch.value.is_finite()
            || !self.horizon_pitch.velocity.is_finite()
        {
            return Err(CameraError::non_finite("rig.horizon_springs"));
        }
        if !self.boom.spring.value.is_finite() || !self.boom.spring.velocity.is_finite() || self.boom.spring.value < 0.0
        {
            return Err(CameraError::out_of_range("rig.boom", "must be finite and >= 0"));
        }
        if !self.rail_time.is_finite() || !self.elapsed_time.is_finite() {
            return Err(CameraError::non_finite("rig.time"));
        }
        if let Some(tr) = &self.transition {
            if !tr.from_pos.is_finite()
                || !tr.from_rot.is_unit(1e-3)
                || !tr.from_fov.is_finite()
                || !tr.elapsed.is_finite()
                || !tr.duration.is_finite()
                || tr.duration <= 0.0
                || tr.elapsed < 0.0
            {
                return Err(CameraError::out_of_range("rig.transition", "invalid transition state"));
            }
        }
        Ok(())
    }

    pub fn config(&self) -> &CameraRigConfig {
        &self.config
    }

    pub fn mode(&self) -> &CameraMode {
        &self.config.mode
    }

    pub fn shake(&self) -> &ShakeState {
        &self.shake
    }

    pub fn last_output(&self) -> CameraOutput {
        self.last_output
    }

    /// Adds trauma in `[0.0, 1.0]` for quadratic camera shake.
    pub fn add_trauma(&mut self, amount: f64) -> Result<(), CameraError> {
        self.shake.add_trauma(amount)
    }

    /// Adds directional linear (`m/s`) and angular (`rad/s`) impulse recoil.
    pub fn add_recoil(&mut self, linear_vel: Vec3, angular_vel: Vec3) -> Result<(), CameraError> {
        self.shake.add_recoil(linear_vel, angular_vel)
    }

    /// Switches to `new_mode` with a $C^2$ quintic blend over `blend_duration_s` seconds (`0.0` snaps immediately).
    pub fn set_mode(&mut self, new_mode: CameraMode, blend_duration_s: f64) -> Result<(), CameraError> {
        new_mode.validate()?;
        if !blend_duration_s.is_finite() || blend_duration_s < 0.0 {
            return Err(CameraError::out_of_range("blend_duration_s", "must be finite and >= 0"));
        }
        if let CameraMode::SplineRail(ref rail_cfg) = new_mode {
            self.rail_time = rail_cfg.start_time;
        }
        if blend_duration_s > 0.0 && self.initialized {
            self.transition = Some(ModeTransition {
                from_pos: self.last_output.position,
                from_rot: self.last_output.rotation,
                from_fov: self.last_output.fov_deg,
                elapsed: 0.0,
                duration: blend_duration_s,
            });
        } else {
            self.transition = None;
            self.initialized = false;
        }
        self.config.mode = new_mode;
        Ok(())
    }

    /// Applies a full validated preset config with an optional $C^2$ blend duration.
    pub fn apply_config(&mut self, new_cfg: CameraRigConfig, blend_duration_s: f64) -> Result<(), CameraError> {
        new_cfg.validate()?;
        self.set_mode(new_cfg.mode.clone(), blend_duration_s)?;
        self.config.boom = new_cfg.boom;
        self.config.fov_spring = new_cfg.fov_spring;
        self.config.shake = new_cfg.shake;
        Ok(())
    }

    /// Snaps the rig immediately to `target` without spring lag.
    pub fn snap_to(
        &mut self,
        target: &TargetState,
        obstacles: &dyn CameraObstacleQuery,
    ) -> Result<CameraOutput, CameraError> {
        target.validate()?;
        self.initialized = false;
        self.transition = None;
        self.step(1.0 / 60.0, target, obstacles)
    }

    /// Advances the camera rig by `dt > 0` seconds (atomic: rejects invalid `dt` or `target` without mutating state).
    pub fn step(
        &mut self,
        dt: f64,
        target: &TargetState,
        obstacles: &dyn CameraObstacleQuery,
    ) -> Result<CameraOutput, CameraError> {
        if !dt.is_finite() || dt <= 0.0 {
            return Err(CameraError::out_of_range("dt", "must be finite and > 0"));
        }
        target.validate()?;

        self.elapsed_time += dt;

        // Evaluate active mode's target pivot, desired offset (in local world-relative coords!), orientation, and FOV.
        let eval = self.evaluate_mode(dt, target)?;

        // Relative offset spring integration preserves full f64 accuracy even at 100+ km from world origin!
        let base_pos = if !self.initialized {
            self.pos_spring.snap(eval.desired_offset);
            self.rotation = eval.desired_rot;
            self.fov_spring.snap(eval.desired_fov);
            self.boom.snap(eval.desired_offset.length().clamp(self.config.boom.min_distance, self.config.boom.max_distance));
            self.initialized = true;
            eval.anchor + eval.desired_offset
        } else if eval.use_springs {
            let smoothed_offset = self.pos_spring.step(eval.desired_offset, eval.pos_spring, dt);
            let rot_alpha = self.rot_cache.alpha(eval.rot_omega, dt);
            let dot = libm::fabs(self.rotation.dot(eval.desired_rot));
            if dot < 1.0 - 1e-12 {
                self.rotation = self.rotation.slerp(eval.desired_rot, rot_alpha);
            } else {
                self.rotation = eval.desired_rot;
            }
            self.fov_spring.step(eval.desired_fov, self.config.fov_spring, dt);
            eval.anchor + smoothed_offset
        } else {
            self.pos_spring.snap(eval.desired_offset);
            self.rotation = eval.desired_rot;
            self.fov_spring.snap(eval.desired_fov);
            eval.anchor + eval.desired_offset
        };

        // Boom-arm obstacle whisker clamping (when mode uses a boom arm).
        let clamped_pos = if eval.use_boom {
            let right = self.rotation.right();
            let up = self.rotation.up();
            self.boom.resolve(eval.anchor, base_pos, right, up, &self.config.boom, obstacles, dt)
        } else {
            self.boom.obstructed = false;
            base_pos
        };

        let mut out_pos = clamped_pos;
        let mut out_rot = self.rotation;
        let mut out_fov = self.fov_spring.value.clamp(1.5, 178.5);
        let mut blend_alpha = 1.0_f64;

        // Apply C^2 quintic transition if blending from a previous mode.
        if let Some(mut tr) = self.transition {
            tr.elapsed += dt;
            if tr.elapsed >= tr.duration {
                self.transition = None;
            } else {
                let s = smootherstep_c2(tr.elapsed / tr.duration);
                out_pos = tr.from_pos.lerp(out_pos, s);
                out_rot = tr.from_rot.slerp(out_rot, s);
                out_fov = tr.from_fov + (out_fov - tr.from_fov) * s;
                blend_alpha = s;
                self.transition = Some(tr);
            }
        }

        // Apply deterministic trauma shake & recoil in camera-local space.
        let shake_off = self.shake.step(&self.config.shake, dt);
        if shake_off.local_position != Vec3::ZERO {
            out_pos += out_rot.mul_vec3(shake_off.local_position);
        }
        if shake_off.local_rotation != Quat::IDENTITY {
            out_rot = out_rot.mul_quat(shake_off.local_rotation).try_normalize().unwrap_or(out_rot);
        }

        let output = CameraOutput {
            position: out_pos,
            rotation: out_rot,
            fov_deg: out_fov,
            obstructed: self.boom.obstructed,
            blend_alpha,
        };
        self.last_output = output;
        Ok(output)
    }

    fn evaluate_mode(&mut self, dt: f64, target: &TargetState) -> Result<ModeEval, CameraError> {
        match self.config.mode.clone() {
            CameraMode::OverShoulder(cfg) => {
                let pitch = target.aim_pitch.clamp(cfg.min_pitch_rad, cfg.max_pitch_rad);
                let aim_rot = self.euler_cache.quat(target.aim_yaw, pitch, 0.0);
                let look_ahead = (target.velocity * cfg.look_ahead_time_s).clamp_length_max(cfg.max_look_ahead_m);
                let anchor = target.position + Vec3::new(0.0, cfg.pivot_height_m, 0.0) + look_ahead;
                let right = aim_rot.right();
                let forward = aim_rot.forward();
                let desired_offset = right * cfg.shoulder_right_m - forward * cfg.boom_distance_m;
                Ok(ModeEval {
                    anchor,
                    desired_offset,
                    desired_rot: aim_rot,
                    desired_fov: cfg.fov_deg,
                    pos_spring: cfg.position_spring,
                    rot_omega: cfg.rotation_omega,
                    use_springs: true,
                    use_boom: true,
                })
            }
            CameraMode::DeckHorizonLock(cfg) => {
                let (plat_yaw, plat_pitch, plat_roll) = match target.platform {
                    Some(plat) => plat.rotation.to_yaw_pitch_roll(),
                    None => (0.0, 0.0, 0.0),
                };
                let target_roll = wrap_angle_rad(plat_roll) * cfg.roll_follow;
                let target_pitch_bias = wrap_angle_rad(plat_pitch) * cfg.pitch_follow;
                let (damped_roll, damped_pitch_bias) = if !self.initialized {
                    self.horizon_roll.snap(target_roll);
                    self.horizon_pitch.snap(target_pitch_bias);
                    (target_roll, target_pitch_bias)
                } else {
                    (
                        self.horizon_roll.step(target_roll, cfg.horizon_spring, dt),
                        self.horizon_pitch.step(target_pitch_bias, cfg.horizon_spring, dt),
                    )
                };

                let yaw = target.aim_yaw + plat_yaw;
                let pitch = (target.aim_pitch + damped_pitch_bias).clamp(cfg.min_pitch_rad, cfg.max_pitch_rad);
                let cam_rot = self.euler_cache.quat(yaw, pitch, damped_roll);
                let anchor = target.position + Vec3::new(0.0, cfg.pivot_height_m, 0.0);
                let desired_offset = cam_rot.right() * cfg.shoulder_right_m - cam_rot.forward() * cfg.boom_distance_m;
                Ok(ModeEval {
                    anchor,
                    desired_offset,
                    desired_rot: cam_rot,
                    desired_fov: cfg.fov_deg,
                    pos_spring: cfg.position_spring,
                    rot_omega: cfg.rotation_omega,
                    use_springs: true,
                    use_boom: true,
                })
            }
            CameraMode::Orbit(cfg) => {
                let pitch = target.aim_pitch.clamp(cfg.min_pitch_rad, cfg.max_pitch_rad);
                let rot = self.euler_cache.quat(target.aim_yaw, pitch, 0.0);
                let dist = cfg.max_distance_m + (cfg.min_distance_m - cfg.max_distance_m) * target.zoom;
                let anchor = target.position + Vec3::new(0.0, cfg.pivot_height_m, 0.0);
                let desired_offset = -rot.forward() * dist;
                Ok(ModeEval {
                    anchor,
                    desired_offset,
                    desired_rot: rot,
                    desired_fov: cfg.fov_deg,
                    pos_spring: cfg.position_spring,
                    rot_omega: cfg.rotation_omega,
                    use_springs: true,
                    use_boom: true,
                })
            }
            CameraMode::Spyglass(cfg) => {
                let (_, _, plat_roll) = match target.platform {
                    Some(plat) => plat.rotation.to_yaw_pitch_roll(),
                    None => (0.0, 0.0, 0.0),
                };
                let sway_phase = self.elapsed_time * cfg.sway_freq_hz;
                let sway_yaw = if cfg.sway_amplitude_rad > 0.0 {
                    cfg.sway_amplitude_rad * smooth_noise_1d(self.shake.seed.wrapping_add(0xA1), sway_phase)
                } else {
                    0.0
                };
                let sway_pitch = if cfg.sway_amplitude_rad > 0.0 {
                    cfg.sway_amplitude_rad * smooth_noise_1d(self.shake.seed.wrapping_add(0xB2), sway_phase + 13.7)
                } else {
                    0.0
                };
                let pitch = (target.aim_pitch + sway_pitch).clamp(cfg.min_pitch_rad, cfg.max_pitch_rad);
                let yaw = target.aim_yaw + sway_yaw;
                let roll = wrap_angle_rad(plat_roll) * cfg.roll_follow;
                let rot = self.euler_cache.quat(yaw, pitch, roll);
                let anchor = target.position + Vec3::new(0.0, cfg.eye_height_m, 0.0);
                let desired_offset = rot.forward() * cfg.forward_offset_m;
                let fov = cfg.wide_fov_deg + (cfg.narrow_fov_deg - cfg.wide_fov_deg) * target.zoom;
                Ok(ModeEval {
                    anchor,
                    desired_offset,
                    desired_rot: rot,
                    desired_fov: fov,
                    pos_spring: cfg.position_spring,
                    rot_omega: cfg.rotation_omega,
                    use_springs: true,
                    use_boom: false,
                })
            }
            CameraMode::FlightChase(cfg) => {
                let speed = target.velocity.length();
                let fwd = if speed > 1.0 { target.velocity / speed } else { target.rotation.forward() };
                let (_, _, target_roll) = target.rotation.to_yaw_pitch_roll();
                let bank = (wrap_angle_rad(target_roll) * cfg.bank_factor).clamp(-cfg.max_bank_rad, cfg.max_bank_rad);

                let anchor = target.position;
                let desired_offset = -fwd * cfg.chase_distance_m + Vec3::new(0.0, cfg.height_offset_m, 0.0);
                let look_point = anchor + fwd * cfg.look_ahead_m;
                let cam_pos = anchor + desired_offset;
                let base_rot = Quat::look_rotation(look_point - cam_pos, Vec3::Y);
                let desired_rot =
                    if libm::fabs(bank) > 1e-6 { base_rot.mul_quat(Quat::from_rotation_z(bank)) } else { base_rot };

                let speed_t = ((speed - cfg.min_speed_mps) / (cfg.max_speed_mps - cfg.min_speed_mps)).clamp(0.0, 1.0);
                let desired_fov = cfg.base_fov_deg + (cfg.max_fov_deg - cfg.base_fov_deg) * smootherstep_c2(speed_t);

                Ok(ModeEval {
                    anchor,
                    desired_offset,
                    desired_rot,
                    desired_fov,
                    pos_spring: cfg.position_spring,
                    rot_omega: cfg.rotation_omega,
                    use_springs: true,
                    use_boom: true,
                })
            }
            CameraMode::SplineRail(cfg) => {
                if self.initialized {
                    self.rail_time += dt * cfg.playback_speed;
                }
                let sample = cfg.rail.sample(self.rail_time)?;
                Ok(ModeEval {
                    anchor: sample.position,
                    desired_offset: Vec3::ZERO,
                    desired_rot: sample.rotation,
                    desired_fov: sample.fov_deg,
                    pos_spring: self.config.fov_spring,
                    rot_omega: 1.0,
                    use_springs: false,
                    use_boom: false,
                })
            }
        }
    }
}

struct ModeEval {
    anchor: Vec3,
    desired_offset: Vec3,
    desired_rot: Quat,
    desired_fov: f64,
    pos_spring: crate::spring::SpringParams,
    rot_omega: f64,
    use_springs: bool,
    use_boom: bool,
}

fn initial_mode_values(mode: &CameraMode, boom: &crate::obstacle::BoomArmConfig) -> (f64, f64, f64) {
    match mode {
        CameraMode::OverShoulder(c) => (c.fov_deg, c.boom_distance_m.clamp(boom.min_distance, boom.max_distance), 0.0),
        CameraMode::DeckHorizonLock(c) => (c.fov_deg, c.boom_distance_m.clamp(boom.min_distance, boom.max_distance), 0.0),
        CameraMode::Orbit(c) => (c.fov_deg, c.max_distance_m.clamp(boom.min_distance, boom.max_distance), 0.0),
        CameraMode::Spyglass(c) => (c.wide_fov_deg, boom.min_distance, 0.0),
        CameraMode::FlightChase(c) => (c.base_fov_deg, c.chase_distance_m.clamp(boom.min_distance, boom.max_distance), 0.0),
        CameraMode::SplineRail(c) => (
            c.rail.keys.first().map_or(50.0, |k| k.fov_deg),
            boom.min_distance,
            c.start_time,
        ),
    }
}
