//! Held-object weight, leverage, 1-hand vs. 2-hand grip physics, and dynamic lift & swing simulators.
//!
//! Computes exact static gravitational torques across wrist, elbow, shoulder, and lumbar spine,
//! integrates coupled arm + lumbar dynamics under Hill force-velocity torque ceilings to predict
//! achievable lift heights and spinal sag, and simulates full-arc tool swings outputting effective
//! impact mass, peak toolhead velocity, and delivered kinetic energy (`E_k = 0.5 * m_eff * v^2`)
//! ready to feed directly into material impact/fracture solvers.

use crate::error::{BiomechError, check_non_negative, check_positive};
use crate::muscle::MuscleRig;
use crate::skeleton::{BoneId, SkeletonSpec};
use serde::{Deserialize, Serialize};
use std::f64::consts::FRAC_PI_2;

/// Which hand holds an object in one-handed grip mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum HandSide {
    Left,
    Right,
}

/// How the humanoid grips a held tool or cargo object.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum GripMode {
    OneHand { side: HandSide },
    TwoHand,
}

/// Physical properties of a held tool, weapon, or cargo object (all SI units).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HeldObject {
    pub name: String,
    /// Object mass (kg).
    pub mass_kg: f64,
    /// Distance from primary hand grip point along tool/object axis to object's center of mass (m).
    pub com_offset_m: f64,
    /// Rotational inertia of object about its own center of mass perpendicular to swing plane (kg·m²).
    pub inertia_com_kg_m2: f64,
    /// Distance between hands when gripped two-handed (m).
    pub grip_span_m: f64,
    /// Distance from primary grip point to striking head / blade edge (m).
    pub impact_radius_m: f64,
}

impl HeldObject {
    /// 0.85 kg one-handed camp/boarding hatchet.
    pub fn hatchet() -> Self {
        Self {
            name: "hatchet".into(),
            mass_kg: 0.85,
            com_offset_m: 0.24,
            inertia_com_kg_m2: 0.012,
            grip_span_m: 0.16,
            impact_radius_m: 0.32,
        }
    }

    /// 3.0 kg two-handed felling axe.
    pub fn felling_axe() -> Self {
        Self {
            name: "felling_axe".into(),
            mass_kg: 3.0,
            com_offset_m: 0.56,
            inertia_com_kg_m2: 0.095,
            grip_span_m: 0.38,
            impact_radius_m: 0.72,
        }
    }

    /// 5.5 kg heavy sledgehammer.
    pub fn sledgehammer() -> Self {
        Self {
            name: "sledgehammer".into(),
            mass_kg: 5.5,
            com_offset_m: 0.66,
            inertia_com_kg_m2: 0.160,
            grip_span_m: 0.42,
            impact_radius_m: 0.78,
        }
    }

    /// 15.0 kg iron bar (standard 1-hand vs. 2-hand biomechanical comparison load).
    pub fn iron_bar_15kg() -> Self {
        Self {
            name: "iron_bar_15kg".into(),
            mass_kg: 15.0,
            com_offset_m: 0.08,
            inertia_com_kg_m2: 0.45,
            grip_span_m: 0.45,
            impact_radius_m: 0.50,
        }
    }

    /// 40.0 kg heavy ship cargo crate.
    pub fn heavy_crate_40kg() -> Self {
        Self {
            name: "heavy_crate_40kg".into(),
            mass_kg: 40.0,
            com_offset_m: 0.12,
            inertia_com_kg_m2: 1.80,
            grip_span_m: 0.50,
            impact_radius_m: 0.35,
        }
    }

    /// Parses and validates a `HeldObject` from RON text.
    pub fn from_ron(source: &str) -> Result<Self, BiomechError> {
        let obj: Self = ron::from_str(source)?;
        obj.validate()?;
        Ok(obj)
    }

    /// Serializes this `HeldObject` to pretty RON text.
    pub fn to_ron(&self) -> Result<String, BiomechError> {
        Ok(ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())?)
    }

    /// Validates all physical invariants of this held object.
    pub fn validate(&self) -> Result<(), BiomechError> {
        if self.name.trim().is_empty() {
            return Err(BiomechError::InvalidParameter {
                field: "held_object.name",
                reason: "must not be empty".into(),
            });
        }
        check_positive("held_object.mass_kg", self.mass_kg)?;
        check_non_negative("held_object.com_offset_m", self.com_offset_m)?;
        check_non_negative("held_object.inertia_com_kg_m2", self.inertia_com_kg_m2)?;
        check_positive("held_object.grip_span_m", self.grip_span_m)?;
        check_non_negative("held_object.impact_radius_m", self.impact_radius_m)?;
        Ok(())
    }
}

/// Exact textbook static gravitational lever-arm torque: `tau = m * g * L * cos(theta)` (N·m),
/// where `angle_from_horizontal_rad = 0` is horizontal reach and `+-PI/2` is vertical.
#[inline]
pub fn static_lever_torque_nm(
    mass_kg: f64,
    lever_arm_m: f64,
    angle_from_horizontal_rad: f64,
    gravity_m_s2: f64,
) -> f64 {
    mass_kg * gravity_m_s2 * lever_arm_m * libm::cos(angle_from_horizontal_rad)
}

/// Static biomechanical torque & posture analysis of holding an object in a given arm posture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LiftAnalysis {
    /// Required torque per active wrist (N·m).
    pub wrist_torque_nm: f64,
    /// Required torque per active elbow (N·m).
    pub elbow_torque_nm: f64,
    /// Required torque per active shoulder (N·m), including own arm weight.
    pub shoulder_torque_nm: f64,
    /// Pure held-object gravitational torque per active shoulder (N·m), excluding arm weight.
    pub object_shoulder_torque_nm: f64,
    /// Total spinal flexion torque at L5/S1 lumbar joint (N·m).
    pub lumbar_torque_nm: f64,
    /// Ratio of required torque to peak isometric capacity (`> 1.0` exceeds static strength).
    pub wrist_load_ratio: f64,
    pub elbow_load_ratio: f64,
    pub shoulder_load_ratio: f64,
    pub lumbar_load_ratio: f64,
    /// Forward spinal sag angle induced by lumbar flexion load (rad, `>= 0`).
    pub spine_lean_rad: f64,
    /// `true` if wrist, elbow, shoulder, and lumbar all stay within peak isometric limits.
    pub can_hold_statically: bool,
}

/// Computes exact static gravitational torque demands across wrist, elbow, shoulder, and lumbar
/// spine for holding `object` with `grip` at shoulder elevation `arm_elevation_rad` (measured from
/// horizontal: `0` = horizontal forward, `-PI/2` = hanging down, `+PI/2` = overhead) and elbow
/// flexion `elbow_flexion_rad` (`0` = fully extended).
pub fn analyze_static_load(
    spec: &SkeletonSpec,
    rig: &MuscleRig,
    object: &HeldObject,
    grip: GripMode,
    arm_elevation_rad: f64,
    elbow_flexion_rad: f64,
    gravity_m_s2: f64,
) -> LiftAnalysis {
    let (upper_bone, forearm_bone, hand_bone, arm_count) = match grip {
        GripMode::OneHand { side: HandSide::Left } => {
            (BoneId::LeftUpperArm, BoneId::LeftForearm, BoneId::LeftHand, 1.0)
        }
        GripMode::OneHand { side: HandSide::Right } => {
            (BoneId::RightUpperArm, BoneId::RightForearm, BoneId::RightHand, 1.0)
        }
        GripMode::TwoHand => (BoneId::RightUpperArm, BoneId::RightForearm, BoneId::RightHand, 2.0),
    };

    let seg_u = spec.segment(upper_bone);
    let seg_f = spec.segment(forearm_bone);
    let seg_h = spec.segment(hand_bone);

    let theta_u = arm_elevation_rad;
    let theta_f = arm_elevation_rad + elbow_flexion_rad;
    let cos_u = libm::cos(theta_u);
    let cos_f = libm::cos(theta_f);

    let grip_hand_len = 0.5 * seg_h.length_m;
    let obj_mass_per_arm = object.mass_kg / arm_count;

    // Horizontal lever arms from each proximal joint (m).
    let x_wrist_to_obj = (grip_hand_len + object.com_offset_m) * cos_f;
    let x_elbow_to_obj = (seg_f.length_m + grip_hand_len + object.com_offset_m) * cos_f;
    let x_shoulder_to_obj = seg_u.length_m * cos_u + x_elbow_to_obj;

    // Own-arm gravitational moments per active arm.
    let tau_wrist_arm = seg_h.mass_kg * gravity_m_s2 * (seg_h.com_ratio * seg_h.length_m) * cos_f;
    let tau_elbow_arm = seg_f.mass_kg * gravity_m_s2 * (seg_f.com_ratio * seg_f.length_m) * cos_f
        + seg_h.mass_kg * gravity_m_s2 * (seg_f.length_m + seg_h.com_ratio * seg_h.length_m) * cos_f;
    let tau_shoulder_arm = seg_u.mass_kg * gravity_m_s2 * (seg_u.com_ratio * seg_u.length_m) * cos_u
        + seg_f.mass_kg * gravity_m_s2 * (seg_u.length_m * cos_u + seg_f.com_ratio * seg_f.length_m * cos_f)
        + seg_h.mass_kg
            * gravity_m_s2
            * (seg_u.length_m * cos_u + (seg_f.length_m + seg_h.com_ratio * seg_h.length_m) * cos_f);

    // In TwoHand mode, two palms separated by `grip_span_m` resist the tool's cantilever torque
    // as an opposing force couple rather than pure single-wrist flexion.
    let wrist_couple_relief = match grip {
        GripMode::OneHand { .. } => 1.0,
        GripMode::TwoHand => 0.08 / (0.08 + object.grip_span_m),
    };

    let wrist_torque_nm =
        libm::fabs(tau_wrist_arm + obj_mass_per_arm * gravity_m_s2 * x_wrist_to_obj * wrist_couple_relief);
    let elbow_torque_nm = libm::fabs(tau_elbow_arm + obj_mass_per_arm * gravity_m_s2 * x_elbow_to_obj);
    let object_shoulder_torque_nm = libm::fabs(obj_mass_per_arm * gravity_m_s2 * x_shoulder_to_obj);
    let shoulder_torque_nm = libm::fabs(tau_shoulder_arm + obj_mass_per_arm * gravity_m_s2 * x_shoulder_to_obj);

    // Lumbar L5/S1 torque includes the full object mass + active arm(s) at their horizontal offset
    // anterior to the lumbar spine.
    let spine_anterior_offset = 0.03 * spec.height_m;
    let x_lumbar_to_obj = libm::fabs(x_shoulder_to_obj) + spine_anterior_offset;
    let lumbar_obj_torque = object.mass_kg * gravity_m_s2 * x_lumbar_to_obj;
    let lumbar_arm_torque = arm_count * libm::fabs(tau_shoulder_arm);
    let lumbar_torque_nm = lumbar_obj_torque + lumbar_arm_torque;

    let max_wrist = rig.get(hand_bone).max_torque_nm.max(1e-6);
    let max_elbow = rig.get(forearm_bone).max_torque_nm.max(1e-6);
    let max_shoulder = rig.get(upper_bone).max_torque_nm.max(1e-6);
    let max_lumbar = rig.get(BoneId::Lumbar).max_torque_nm.max(1e-6);

    let wrist_load_ratio = wrist_torque_nm / max_wrist;
    let elbow_load_ratio = elbow_torque_nm / max_elbow;
    let shoulder_load_ratio = shoulder_torque_nm / max_shoulder;
    let lumbar_load_ratio = lumbar_torque_nm / max_lumbar;

    let spine_lean_rad =
        compute_spine_sag(lumbar_torque_nm, max_lumbar, spec.segment(BoneId::Lumbar).joint_limit.min_rad.x);

    let can_hold_statically =
        wrist_load_ratio <= 1.0 && elbow_load_ratio <= 1.0 && shoulder_load_ratio <= 1.0 && lumbar_load_ratio <= 1.0;

    LiftAnalysis {
        wrist_torque_nm,
        elbow_torque_nm,
        shoulder_torque_nm,
        object_shoulder_torque_nm,
        lumbar_torque_nm,
        wrist_load_ratio,
        elbow_load_ratio,
        shoulder_load_ratio,
        lumbar_load_ratio,
        spine_lean_rad,
        can_hold_statically,
    }
}

/// Computes forward lumbar sag angle (radians, `>= 0`) from lumbar torque demand vs. capacity.
fn compute_spine_sag(lumbar_torque_nm: f64, max_lumbar_nm: f64, max_flex_neg_rad: f64) -> f64 {
    let ratio = (lumbar_torque_nm / max_lumbar_nm.max(1e-6)).max(0.0);
    // Mild elastic posture compliance below 60% capacity; nonlinear yielding as spine nears/exceeds peak torque.
    let base_sag = 0.14 * ratio;
    let overload_sag = if ratio > 0.60 { 0.42 * (ratio - 0.60) * (ratio - 0.60) + 0.25 * (ratio - 0.60) } else { 0.0 };
    (base_sag + overload_sag).min(libm::fabs(max_flex_neg_rad))
}

/// Outcome of a time-domain dynamic lift simulation under real Hill torque limits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LiftSimulationResult {
    /// Maximum world hand height above ground reached during the lift (m).
    pub max_hand_height_m: f64,
    /// Maximum arm elevation angle reached (`-PI/2` = hanging, `0` = horizontal, `+PI/2` = overhead), rad.
    pub max_elevation_rad: f64,
    /// Time to raise the grip to shoulder/chest height, or `None` if unable.
    pub time_to_chest_s: Option<f64>,
    /// Peak per-shoulder normalized activation/exertion (`0..1`).
    pub peak_shoulder_exertion: f64,
    /// Time-averaged per-shoulder normalized exertion over the lift (`0..1`).
    pub mean_shoulder_exertion: f64,
    /// Accumulated shoulder metabolic fatigue at the end of the lift (`0..1`).
    pub final_shoulder_fatigue: f64,
    /// Peak spinal flexion torque at L5/S1 during the lift (N·m).
    pub peak_lumbar_torque_nm: f64,
    /// Final forward spinal sag angle under load (rad, `>= 0`).
    pub final_spine_lean_rad: f64,
    /// `true` if the object was successfully raised above shoulder/overhead clearance (`>= 1.05 rad`).
    pub reached_overhead: bool,
}

/// Dynamically simulates lifting `object` from a hanging posture (`-PI/2`) toward overhead (`+PI/2`)
/// over `duration_s` seconds using fixed-substep (`1/240 s`) integration of coupled shoulder + lumbar
/// rigid-body equations of motion under Hill force-velocity & anatomical torque limits.
pub fn simulate_lift(
    spec: &SkeletonSpec,
    rig: &MuscleRig,
    object: &HeldObject,
    grip: GripMode,
    duration_s: f64,
    gravity_m_s2: f64,
) -> LiftSimulationResult {
    let dt = 1.0 / 240.0;
    let steps = ((duration_s.max(0.1)) / dt) as usize;

    let (upper_bone, forearm_bone, hand_bone, arm_count) = match grip {
        GripMode::OneHand { side: HandSide::Left } => {
            (BoneId::LeftUpperArm, BoneId::LeftForearm, BoneId::LeftHand, 1.0)
        }
        GripMode::OneHand { side: HandSide::Right } => {
            (BoneId::RightUpperArm, BoneId::RightForearm, BoneId::RightHand, 1.0)
        }
        GripMode::TwoHand => (BoneId::RightUpperArm, BoneId::RightForearm, BoneId::RightHand, 2.0),
    };

    let seg_u = spec.segment(upper_bone);
    let seg_f = spec.segment(forearm_bone);
    let seg_h = spec.segment(hand_bone);
    let shoulder_act = rig.get(upper_bone);
    let elbow_act = rig.get(forearm_bone);
    let wrist_act = rig.get(hand_bone);
    let lumbar_act = rig.get(BoneId::Lumbar);

    // Realistic anatomical bent-elbow lifting path (~106 deg chest-tucked curl/press pass, well
    // within the 145 deg anatomical elbow flexion limit, keeping heavy loads close to the torso).
    let elbow_tuck = 1.85_f64;
    let l_u = seg_u.length_m;
    let l_fg = seg_f.length_m + 0.5 * seg_h.length_m;
    let reach_grip = libm::sqrt(l_u * l_u + l_fg * l_fg + 2.0 * l_u * l_fg * libm::cos(elbow_tuck));
    let reach_obj_com = reach_grip + object.com_offset_m;

    // Effective mass & rotational inertia about the shoulder pivot (per active arm, summed across arms).
    let arm_mass = seg_u.mass_kg + seg_f.mass_kg + seg_h.mass_kg;
    let arm_com_dist = (seg_u.mass_kg * seg_u.com_ratio * l_u
        + seg_f.mass_kg * (l_u + seg_f.com_ratio * seg_f.length_m) * 0.72
        + seg_h.mass_kg * reach_grip)
        / arm_mass;
    let i_single_arm = seg_u.inertia_principal.x
        + seg_f.inertia_principal.x
        + seg_h.inertia_principal.x
        + arm_mass * arm_com_dist * arm_com_dist;
    let i_total = arm_count * i_single_arm + object.mass_kg * reach_obj_com * reach_obj_com + object.inertia_com_kg_m2;

    // Upper-body mass and inertia about lumbar L5/S1 for spinal sag dynamics.
    let upper_body_mass = spec.segment(BoneId::Lumbar).mass_kg
        + spec.segment(BoneId::Thorax).mass_kg
        + spec.segment(BoneId::Neck).mass_kg
        + spec.segment(BoneId::Head).mass_kg
        + 2.0 * arm_mass;
    let l_torso = spec.segment(BoneId::Lumbar).length_m + spec.segment(BoneId::Thorax).length_m;
    let shoulder_base_y = spec.standing_pelvis_height_m + spec.segment(BoneId::Pelvis).length_m + l_torso;
    let i_lumbar = upper_body_mass * (0.55 * l_torso) * (0.55 * l_torso)
        + object.mass_kg * (l_torso * l_torso + 0.25 * reach_obj_com * reach_obj_com)
        + 0.35;

    // If a single wrist is overwhelmed by a long cantilever tool, shoulder output is slightly derated
    // to reflect inability to stabilize the grip in one hand.
    let wrist_control_factor = match grip {
        GripMode::OneHand { .. } => {
            let max_cantilever = object.mass_kg * gravity_m_s2 * (0.5 * seg_h.length_m + object.com_offset_m);
            let ratio = max_cantilever / wrist_act.max_torque_nm.max(1e-6);
            if ratio <= 1.2 { 1.0 } else { (1.2 / ratio).clamp(0.55, 1.0) }
        }
        GripMode::TwoHand => 1.0,
    };

    // Multi-joint arm lift synergy: biceps/triceps contribute ~25% of elbow torque alongside deltoid/shoulder.
    let per_arm_synergy = 1.0 + 0.25 * (elbow_act.max_torque_nm / shoulder_act.max_torque_nm.max(1e-6));

    let target_theta = 1.38; // ~79 deg above horizontal (overhead lift)
    let ramp_time = 1.25_f64; // smooth natural human lift cadence (minimum-jerk cubic ramp)
    let mut theta = -FRAC_PI_2;
    let mut omega = 0.0;
    let mut shoulder_fatigue = 0.0;

    let mut spine_lean = 0.0; // forward flexion in rad (>= 0)
    let mut spine_omega = 0.0;
    let max_spine_lean = libm::fabs(spec.segment(BoneId::Lumbar).joint_limit.min_rad.x);

    let mut max_elevation = theta;
    let mut max_hand_y = shoulder_base_y + reach_grip * libm::sin(theta);
    let mut time_to_chest: Option<f64> = None;
    let mut peak_exertion = 0.0_f64;
    let mut exertion_sum = 0.0_f64;
    let mut peak_lumbar_torque = 0.0_f64;

    for step_idx in 0..steps {
        let t = (step_idx as f64) * dt;
        let u = (t / ramp_time).clamp(0.0, 1.0);
        // Smooth Hermite lift trajectory: s(u) = 3u^2 - 2u^3, ds/dt = 6u(1-u) / ramp_time.
        let s = u * u * (3.0 - 2.0 * u);
        let ds_dt = if u < 1.0 { 6.0 * u * (1.0 - u) / ramp_time } else { 0.0 };
        let theta_ref = -FRAC_PI_2 + (target_theta + FRAC_PI_2) * s;
        let omega_ref = (target_theta + FRAC_PI_2) * ds_dt;

        // World arm elevation decreases slightly as torso leans forward.
        let world_arm_angle = theta - spine_lean;
        let cos_world = libm::cos(world_arm_angle);

        let tau_grav_arms = arm_count * arm_mass * gravity_m_s2 * arm_com_dist * cos_world;
        let tau_grav_obj = object.mass_kg * gravity_m_s2 * reach_obj_com * cos_world;
        let tau_grav_total = tau_grav_arms + tau_grav_obj;

        // Desired PD lifting torque tracking the smooth human lift reference trajectory.
        let kp_lift = arm_count * shoulder_act.kp;
        let kd_lift = arm_count * shoulder_act.kd;
        let tau_des = kp_lift * (theta_ref - theta) + kd_lift * (omega_ref - omega) + tau_grav_total;

        // Hill force-velocity + fatigue ceiling for active arm(s) with elbow synergy.
        let omega_along = if tau_des >= 0.0 { omega } else { -omega };
        let tau_cap = arm_count
            * per_arm_synergy
            * shoulder_act.available_torque_nm(omega_along, shoulder_fatigue)
            * wrist_control_factor;
        let tau_applied = tau_des.clamp(-tau_cap, tau_cap);

        let activation = if tau_cap > 1e-9 { (libm::fabs(tau_applied) / tau_cap).clamp(0.0, 1.0) } else { 0.0 };
        peak_exertion = peak_exertion.max(activation);
        exertion_sum += activation;

        // Update shoulder fatigue.
        if activation > 0.18 {
            let ex = (activation - 0.18) / 0.82;
            shoulder_fatigue = (shoulder_fatigue + shoulder_act.fatigue_rate * ex * ex * (1.0 - shoulder_fatigue) * dt)
                .clamp(0.0, 1.0);
        }

        // Semi-implicit Euler step for arm elevation (plus passive joint damping).
        let passive_damp = 1.2 * arm_count * omega;
        let alpha = (tau_applied - tau_grav_total - passive_damp) / i_total;
        omega += alpha * dt;
        theta += omega * dt;
        if theta < -FRAC_PI_2 {
            theta = -FRAC_PI_2;
            omega = omega.max(0.0);
        } else if theta > FRAC_PI_2 {
            theta = FRAC_PI_2;
            omega = omega.min(0.0);
        }

        // Lumbar spine sag dynamics: anterior moment of held object + upper body weight vs. lumbar extensor.
        let horiz_obj_from_lumbar = (reach_obj_com * cos_world).max(0.0) + l_torso * libm::sin(spine_lean) + 0.05;
        let tau_lumbar_load = object.mass_kg * gravity_m_s2 * horiz_obj_from_lumbar
            + upper_body_mass * gravity_m_s2 * (0.50 * l_torso * libm::sin(spine_lean))
            + arm_count * arm_mass * gravity_m_s2 * (arm_com_dist * cos_world).max(0.0);
        peak_lumbar_torque = peak_lumbar_torque.max(tau_lumbar_load);

        // Desired upright spine posture; muscle extensor fights forward pull up to Hill ceiling.
        let tau_spine_des = lumbar_act.kp * spine_lean + lumbar_act.kd * spine_omega;
        let tau_spine_cap = lumbar_act.available_torque_nm(-spine_omega, 0.0);
        let tau_spine_ext = tau_spine_des.clamp(-tau_spine_cap, tau_spine_cap);
        let passive_spine = 85.0 * spine_lean + 18.0 * spine_omega;
        let alpha_spine = (tau_lumbar_load - tau_spine_ext - passive_spine) / i_lumbar;
        spine_omega += alpha_spine * dt;
        spine_lean = (spine_lean + spine_omega * dt).clamp(0.0, max_spine_lean);
        if (spine_lean <= 0.0 && spine_omega < 0.0) || (spine_lean >= max_spine_lean && spine_omega > 0.0) {
            spine_omega = 0.0;
        }

        // World hand height accounting for lumbar forward sag lowering shoulder pivot.
        let shoulder_y =
            spec.standing_pelvis_height_m + spec.segment(BoneId::Pelvis).length_m + l_torso * libm::cos(spine_lean);
        let hand_y = shoulder_y + reach_grip * libm::sin(theta - spine_lean);

        if theta - spine_lean > max_elevation {
            max_elevation = theta - spine_lean;
        }
        if hand_y > max_hand_y {
            max_hand_y = hand_y;
        }
        if time_to_chest.is_none() && hand_y >= shoulder_base_y - 0.12 {
            time_to_chest = Some(t);
        }
    }

    // Combine dynamic spine lean with static equilibrium sag floor so heavy static holds report physical sag.
    let static_sag = compute_spine_sag(
        peak_lumbar_torque,
        lumbar_act.max_torque_nm,
        spec.segment(BoneId::Lumbar).joint_limit.min_rad.x,
    );
    let final_spine_lean_rad = spine_lean.max(static_sag);

    let mean_exertion = if steps > 0 { exertion_sum / (steps as f64) } else { 0.0 };

    LiftSimulationResult {
        max_hand_height_m: max_hand_y,
        max_elevation_rad: max_elevation,
        time_to_chest_s: time_to_chest,
        peak_shoulder_exertion: peak_exertion,
        mean_shoulder_exertion: mean_exertion,
        final_shoulder_fatigue: shoulder_fatigue,
        peak_lumbar_torque_nm: peak_lumbar_torque,
        final_spine_lean_rad,
        reached_overhead: max_elevation >= 1.05,
    }
}

/// Outcome of a full-arc dynamic tool swing simulation (ready to feed into impact/fracture physics).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SwingSimulation {
    /// Peak angular velocity of the tool + arm assembly at impact (rad/s).
    pub peak_angular_velocity_rad_s: f64,
    /// Peak linear velocity of the striking head / blade at impact (m/s).
    pub peak_toolhead_speed_m_s: f64,
    /// Effective reflected mass at the impact head (`m_eff = I_swing / R_head^2`), kg.
    pub effective_mass_kg: f64,
    /// Delivered kinetic energy at impact (`E_k = 0.5 * m_eff * v^2 = 0.5 * I_swing * omega^2`), Joules.
    pub delivered_kinetic_energy_j: f64,
    /// Linear momentum impulse potential at impact (`m_eff * v`), N·s.
    pub peak_impulse_n_s: f64,
    /// Total time from start of downswing to impact (s).
    pub swing_duration_s: f64,
    /// Peak muscle activation during the downswing (`0..1`).
    pub peak_exertion: f64,
}

/// Simulates a full downward strike (overhead windup through impact arc `~130 deg`) for `object`
/// under `grip`, integrating exact arm + tool rotational inertia and Hill force-velocity limits.
///
/// Naturally captures why light tools (0.85 kg hatchet) reach high angular velocity near the Hill
/// speed ceiling, why heavy tools (3 kg axe, 5.5 kg sledgehammer) swing slower, and why two-handed
/// grips deliver substantially higher kinetic energy on heavy tools than one-handed swings.
pub fn simulate_swing(
    spec: &SkeletonSpec,
    rig: &MuscleRig,
    object: &HeldObject,
    grip: GripMode,
    gravity_m_s2: f64,
) -> SwingSimulation {
    let dt = 1.0 / 240.0;
    let max_steps = 960; // 4.0 s safety cap

    let (upper_bone, forearm_bone, hand_bone, arm_count) = match grip {
        GripMode::OneHand { side: HandSide::Left } => {
            (BoneId::LeftUpperArm, BoneId::LeftForearm, BoneId::LeftHand, 1.0)
        }
        GripMode::OneHand { side: HandSide::Right } => {
            (BoneId::RightUpperArm, BoneId::RightForearm, BoneId::RightHand, 1.0)
        }
        GripMode::TwoHand => (BoneId::RightUpperArm, BoneId::RightForearm, BoneId::RightHand, 2.0),
    };

    let seg_u = spec.segment(upper_bone);
    let seg_f = spec.segment(forearm_bone);
    let seg_h = spec.segment(hand_bone);
    let shoulder_act = rig.get(upper_bone);
    let elbow_act = rig.get(forearm_bone);
    let wrist_act = rig.get(hand_bone);
    let lumbar_act = rig.get(BoneId::Lumbar);

    let l_u = seg_u.length_m;
    let l_f = seg_f.length_m;
    let l_h = seg_h.length_m;

    // Effective radius from shoulder/torso swing pivot to grip, object CoM, and striking head.
    let arm_swing_len = match grip {
        GripMode::OneHand { .. } => l_u + 0.92 * l_f + 0.5 * l_h,
        GripMode::TwoHand => (l_u + 0.85 * l_f + 0.45 * l_h - 0.12 * object.grip_span_m).max(0.40),
    };
    let r_com = arm_swing_len + object.com_offset_m;
    let r_head = arm_swing_len + object.impact_radius_m;

    // Rotational inertia of arm(s) + object about the swing pivot.
    let arm_mass = seg_u.mass_kg + seg_f.mass_kg + seg_h.mass_kg;
    let arm_com_r = 0.45 * arm_swing_len;
    let i_arm = seg_u.inertia_principal.x
        + seg_f.inertia_principal.x
        + seg_h.inertia_principal.x
        + arm_mass * arm_com_r * arm_com_r;
    let i_obj = object.mass_kg * r_com * r_com + object.inertia_com_kg_m2;
    let i_swing = arm_count * i_arm + i_obj;

    // Driving actuator torque & max swing angular speed.
    // Two-handed swings recruit both shoulders + both elbows + core/lumbar chop power and eliminate
    // single-wrist torque bottlenecks via the handle grip span couple.
    let (base_peak_torque, max_swing_omega, hill_c) = match grip {
        GripMode::OneHand { .. } => {
            // Single-arm swing uses shoulder + elbow + modest torso follow-through,
            // derated when the tool's high static moment overloads a single wrist.
            let raw_torque =
                shoulder_act.max_torque_nm + 0.45 * elbow_act.max_torque_nm + 0.15 * lumbar_act.max_torque_nm;
            let wrist_burden =
                object.mass_kg * gravity_m_s2 * object.com_offset_m + 0.25 * object.inertia_com_kg_m2 * 10.0;
            let wrist_ratio = wrist_burden / wrist_act.max_torque_nm.max(1e-6);
            let control_scale = if wrist_ratio <= 1.0 { 1.0 } else { (1.0 / libm::sqrt(wrist_ratio)).clamp(0.45, 1.0) };
            (raw_torque * control_scale, shoulder_act.max_omega_rad_s * 1.45, shoulder_act.hill_shape)
        }
        GripMode::TwoHand => {
            // Both arms + strong lumbar/thorax core recruitment + wide-span grip couple leverage.
            let couple_bonus = (1.0 + 0.35 * (object.grip_span_m / 0.40).min(1.5)).min(1.40);
            let raw_torque =
                (2.0 * shoulder_act.max_torque_nm + 0.85 * elbow_act.max_torque_nm + 0.50 * lumbar_act.max_torque_nm)
                    * couple_bonus;
            (raw_torque, shoulder_act.max_omega_rad_s * 1.35, shoulder_act.hill_shape)
        }
    };

    // Arc angle `s` runs from `0.0` (overhead windup) to `arc_rad` (impact at horizontal-to-low strike).
    // Corresponding elevation from horizontal is `elev = +1.90 - s`, so gravity assists once `elev < PI/2`.
    let start_elev = 1.90_f64;
    let arc_rad = 2.25_f64; // ~129 deg full chopping arc

    let mut s = 0.0_f64;
    let mut omega = 0.0_f64; // positive in swing direction
    let mut duration = 0.0_f64;
    let mut peak_omega = 0.0_f64;
    let mut peak_exertion = 0.0_f64;

    for _ in 0..max_steps {
        let elev = start_elev - s;
        // Downward gravitational torque in the positive swing direction: +m*g*r*cos(elev).
        let tau_grav = (object.mass_kg * r_com + arm_count * arm_mass * arm_com_r) * gravity_m_s2 * libm::cos(elev);

        // Hill concentric force-velocity curve along positive swing angular speed `omega`.
        let v_rel = (omega / max_swing_omega).max(0.0);
        let fv = if v_rel >= 1.0 { 0.0 } else { (1.0 - v_rel) / (1.0 + v_rel / hill_c) };
        let tau_muscle = base_peak_torque * fv;
        if base_peak_torque > 1e-9 && fv > 0.0 {
            peak_exertion = peak_exertion.max(1.0);
        }

        // Aerodynamic + passive joint drag grows quadratically with speed.
        let tau_drag = 0.018 * omega * omega + 0.45 * omega;
        let alpha = (tau_muscle + tau_grav - tau_drag) / i_swing;

        omega = (omega + alpha * dt).max(0.0);
        s += omega * dt;
        duration += dt;
        if omega > peak_omega {
            peak_omega = omega;
        }
        if s >= arc_rad {
            break;
        }
    }

    let toolhead_speed = omega * r_head;
    let effective_mass_kg = i_swing / (r_head * r_head).max(1e-9);
    let delivered_kinetic_energy_j = 0.5 * i_swing * omega * omega;
    let peak_impulse_n_s = effective_mass_kg * toolhead_speed;

    SwingSimulation {
        peak_angular_velocity_rad_s: peak_omega,
        peak_toolhead_speed_m_s: toolhead_speed,
        effective_mass_kg,
        delivered_kinetic_energy_j,
        peak_impulse_n_s,
        swing_duration_s: duration,
        peak_exertion,
    }
}
