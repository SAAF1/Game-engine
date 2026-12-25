//! Held-object weight, leverage, 1-hand vs. 2-hand grip physics, and dynamic lift/swing simulators.

use crate::error::{BiomechError, check_non_negative, check_positive};
use crate::muscle::MuscleRig;
use crate::skeleton::{BoneId, SkeletonSpec};
use serde::{Deserialize, Serialize};
use std::f64::consts::FRAC_PI_2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum HandSide {
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum GripMode {
    OneHand { side: HandSide },
    TwoHand,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HeldObject {
    pub name: String,
    pub mass_kg: f64,
    pub com_offset_m: f64,
    pub inertia_com_kg_m2: f64,
    pub grip_span_m: f64,
    pub impact_radius_m: f64,
}

impl HeldObject {
    fn preset(
        name: &str,
        mass_kg: f64,
        com_offset_m: f64,
        inertia_com_kg_m2: f64,
        grip_span_m: f64,
        impact_radius_m: f64,
    ) -> Self {
        Self { name: name.into(), mass_kg, com_offset_m, inertia_com_kg_m2, grip_span_m, impact_radius_m }
    }
    pub fn hatchet() -> Self {
        Self::preset("hatchet", 0.85, 0.24, 0.012, 0.16, 0.32)
    }
    pub fn felling_axe() -> Self {
        Self::preset("felling_axe", 3.0, 0.56, 0.095, 0.38, 0.72)
    }
    pub fn sledgehammer() -> Self {
        Self::preset("sledgehammer", 5.5, 0.66, 0.160, 0.42, 0.78)
    }
    pub fn iron_bar_15kg() -> Self {
        Self::preset("iron_bar_15kg", 15.0, 0.08, 0.45, 0.45, 0.50)
    }
    pub fn heavy_crate_40kg() -> Self {
        Self::preset("heavy_crate_40kg", 40.0, 0.12, 1.80, 0.50, 0.35)
    }
    pub fn from_ron(source: &str) -> Result<Self, BiomechError> {
        let obj: Self = ron::from_str(source)?;
        obj.validate()?;
        Ok(obj)
    }
    pub fn to_ron(&self) -> Result<String, BiomechError> {
        Ok(ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())?)
    }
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
        check_non_negative("held_object.impact_radius_m", self.impact_radius_m)
    }
}

#[inline]
fn pos_or_zero(v: f64) -> f64 {
    if v.is_finite() { v.max(0.0) } else { 0.0 }
}

fn grip_bones(grip: GripMode) -> (BoneId, BoneId, BoneId, f64) {
    match grip {
        GripMode::OneHand { side: HandSide::Left } => {
            (BoneId::LeftUpperArm, BoneId::LeftForearm, BoneId::LeftHand, 1.0)
        }
        GripMode::OneHand { side: HandSide::Right } => {
            (BoneId::RightUpperArm, BoneId::RightForearm, BoneId::RightHand, 1.0)
        }
        GripMode::TwoHand => (BoneId::RightUpperArm, BoneId::RightForearm, BoneId::RightHand, 2.0),
    }
}

/// Static gravitational lever-arm torque: `m * g * L * cos(theta)` (N·m).
#[inline]
pub fn static_lever_torque_nm(
    mass_kg: f64,
    lever_arm_m: f64,
    angle_from_horizontal_rad: f64,
    gravity_m_s2: f64,
) -> f64 {
    pos_or_zero(mass_kg) * pos_or_zero(gravity_m_s2) * pos_or_zero(lever_arm_m) * libm::cos(angle_from_horizontal_rad)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LiftAnalysis {
    pub wrist_torque_nm: f64,
    pub elbow_torque_nm: f64,
    pub shoulder_torque_nm: f64,
    pub object_shoulder_torque_nm: f64,
    pub lumbar_torque_nm: f64,
    pub wrist_load_ratio: f64,
    pub elbow_load_ratio: f64,
    pub shoulder_load_ratio: f64,
    pub lumbar_load_ratio: f64,
    pub spine_lean_rad: f64,
    pub can_hold_statically: bool,
}

/// Static gravitational torques across wrist, elbow, shoulder, and lumbar L5/S1.
pub fn analyze_static_load(
    spec: &SkeletonSpec,
    rig: &MuscleRig,
    object: &HeldObject,
    grip: GripMode,
    arm_elevation_rad: f64,
    elbow_flexion_rad: f64,
    gravity_m_s2: f64,
) -> LiftAnalysis {
    let (upper_bone, forearm_bone, hand_bone, arm_count) = grip_bones(grip);
    let (seg_u, seg_f, seg_h) = (spec.segment(upper_bone), spec.segment(forearm_bone), spec.segment(hand_bone));
    let (mass, com_off, grip_span, g) = (
        pos_or_zero(object.mass_kg),
        pos_or_zero(object.com_offset_m),
        pos_or_zero(object.grip_span_m),
        pos_or_zero(gravity_m_s2),
    );
    let (cos_u, cos_f) = (libm::cos(arm_elevation_rad), libm::cos(arm_elevation_rad + elbow_flexion_rad));

    let (grip_hand_len, obj_mass_per_arm) = (0.5 * seg_h.length_m, mass / arm_count);
    let x_wrist_obj = (grip_hand_len + com_off) * cos_f;
    let x_elbow_obj = (seg_f.length_m + grip_hand_len + com_off) * cos_f;
    let x_shld_obj = seg_u.length_m * cos_u + x_elbow_obj;

    let tau_w_arm = seg_h.mass_kg * g * (seg_h.com_ratio * seg_h.length_m) * cos_f;
    let tau_e_arm = seg_f.mass_kg * g * (seg_f.com_ratio * seg_f.length_m) * cos_f
        + seg_h.mass_kg * g * (seg_f.length_m + seg_h.com_ratio * seg_h.length_m) * cos_f;
    let tau_s_arm = seg_u.mass_kg * g * (seg_u.com_ratio * seg_u.length_m) * cos_u
        + seg_f.mass_kg * g * (seg_u.length_m * cos_u + seg_f.com_ratio * seg_f.length_m * cos_f)
        + seg_h.mass_kg * g * (seg_u.length_m * cos_u + (seg_f.length_m + seg_h.com_ratio * seg_h.length_m) * cos_f);

    let couple_relief = match grip {
        GripMode::OneHand { .. } => 1.0,
        GripMode::TwoHand => 0.08 / (0.08 + grip_span),
    };
    let wrist_torque_nm = libm::fabs(tau_w_arm + obj_mass_per_arm * g * x_wrist_obj * couple_relief);
    let elbow_torque_nm = libm::fabs(tau_e_arm + obj_mass_per_arm * g * x_elbow_obj);
    let object_shoulder_torque_nm = libm::fabs(obj_mass_per_arm * g * x_shld_obj);
    let shoulder_torque_nm = libm::fabs(tau_s_arm + obj_mass_per_arm * g * x_shld_obj);
    let lumbar_torque_nm =
        mass * g * (libm::fabs(x_shld_obj) + 0.03 * spec.height_m) + arm_count * libm::fabs(tau_s_arm);

    let max_l = rig.get(BoneId::Lumbar).max_torque_nm.max(1e-6);
    let wrist_load_ratio = wrist_torque_nm / rig.get(hand_bone).max_torque_nm.max(1e-6);
    let elbow_load_ratio = elbow_torque_nm / rig.get(forearm_bone).max_torque_nm.max(1e-6);
    let shoulder_load_ratio = shoulder_torque_nm / rig.get(upper_bone).max_torque_nm.max(1e-6);
    let lumbar_load_ratio = lumbar_torque_nm / max_l;
    let spine_lean_rad = compute_spine_sag(lumbar_torque_nm, max_l, spec.segment(BoneId::Lumbar).joint_limit.min_rad.x);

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
        can_hold_statically: wrist_load_ratio <= 1.0
            && elbow_load_ratio <= 1.0
            && shoulder_load_ratio <= 1.0
            && lumbar_load_ratio <= 1.0,
    }
}

fn compute_spine_sag(lumbar_torque_nm: f64, max_lumbar_nm: f64, max_flex_neg_rad: f64) -> f64 {
    let ratio = (lumbar_torque_nm / max_lumbar_nm.max(1e-6)).max(0.0);
    let overload = if ratio > 0.60 { 0.42 * (ratio - 0.60) * (ratio - 0.60) + 0.25 * (ratio - 0.60) } else { 0.0 };
    (0.14 * ratio + overload).min(libm::fabs(max_flex_neg_rad))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LiftSimulationResult {
    pub max_hand_height_m: f64,
    pub max_elevation_rad: f64,
    pub time_to_chest_s: Option<f64>,
    pub peak_shoulder_exertion: f64,
    pub mean_shoulder_exertion: f64,
    pub final_shoulder_fatigue: f64,
    pub peak_lumbar_torque_nm: f64,
    pub final_spine_lean_rad: f64,
    pub reached_overhead: bool,
}

/// Integrates a coupled shoulder + lumbar lift ODE at `240 Hz` (duration capped to `[0.1, 60.0] s`).
pub fn simulate_lift(
    spec: &SkeletonSpec,
    rig: &MuscleRig,
    object: &HeldObject,
    grip: GripMode,
    duration_s: f64,
    gravity_m_s2: f64,
) -> LiftSimulationResult {
    let dt = 1.0 / 240.0;
    let dur = if duration_s.is_finite() { duration_s.clamp(0.1, 60.0) } else { 0.1 };
    let steps = (dur / dt) as usize;
    let (mass, com_off, i_obj_com, g) = (
        pos_or_zero(object.mass_kg),
        pos_or_zero(object.com_offset_m),
        pos_or_zero(object.inertia_com_kg_m2),
        pos_or_zero(gravity_m_s2),
    );
    let (upper_bone, forearm_bone, hand_bone, arm_count) = grip_bones(grip);
    let (seg_u, seg_f, seg_h) = (spec.segment(upper_bone), spec.segment(forearm_bone), spec.segment(hand_bone));
    let (shld_act, elbow_act, wrist_act, lumbar_act) =
        (rig.get(upper_bone), rig.get(forearm_bone), rig.get(hand_bone), rig.get(BoneId::Lumbar));

    let (l_u, l_fg) = (seg_u.length_m, seg_f.length_m + 0.5 * seg_h.length_m);
    let reach_grip = libm::sqrt(l_u * l_u + l_fg * l_fg + 2.0 * l_u * l_fg * libm::cos(1.85));
    let reach_obj = reach_grip + com_off;

    let arm_mass = seg_u.mass_kg + seg_f.mass_kg + seg_h.mass_kg;
    let arm_com_d = (seg_u.mass_kg * seg_u.com_ratio * l_u
        + seg_f.mass_kg * (l_u + seg_f.com_ratio * seg_f.length_m) * 0.72
        + seg_h.mass_kg * reach_grip)
        / arm_mass;
    let i_arm = seg_u.inertia_principal.x
        + seg_f.inertia_principal.x
        + seg_h.inertia_principal.x
        + arm_mass * arm_com_d * arm_com_d;
    let i_total = (arm_count * i_arm + mass * reach_obj * reach_obj + i_obj_com).max(1e-5);

    let upper_mass = spec.segment(BoneId::Lumbar).mass_kg
        + spec.segment(BoneId::Thorax).mass_kg
        + spec.segment(BoneId::Neck).mass_kg
        + spec.segment(BoneId::Head).mass_kg
        + 2.0 * arm_mass;
    let l_torso = spec.segment(BoneId::Lumbar).length_m + spec.segment(BoneId::Thorax).length_m;
    let pelvis_top_y = spec.standing_pelvis_height_m + spec.segment(BoneId::Pelvis).length_m;
    let shoulder_base_y = pelvis_top_y + l_torso;
    let i_lumbar = (upper_mass * (0.55 * l_torso) * (0.55 * l_torso)
        + mass * (l_torso * l_torso + 0.25 * reach_obj * reach_obj)
        + 0.35)
        .max(1e-5);

    let wrist_ctrl = match grip {
        GripMode::OneHand { .. } => {
            let ratio = mass * g * (0.5 * seg_h.length_m + com_off) / wrist_act.max_torque_nm.max(1e-6);
            if ratio <= 1.2 { 1.0 } else { (1.2 / ratio).clamp(0.55, 1.0) }
        }
        GripMode::TwoHand => 1.0,
    };
    let synergy = 1.0 + 0.25 * (elbow_act.max_torque_nm / shld_act.max_torque_nm.max(1e-6));
    let (target_theta, ramp_time, max_lean) =
        (1.38, 1.25, libm::fabs(spec.segment(BoneId::Lumbar).joint_limit.min_rad.x));

    let (mut theta, mut omega, mut fatigue) = (-FRAC_PI_2, 0.0, 0.0);
    let (mut spine_lean, mut spine_omega) = (0.0, 0.0);
    let (mut max_elev, mut max_hand_y) = (theta, shoulder_base_y + reach_grip * libm::sin(theta));
    let (mut time_to_chest, mut peak_ex, mut ex_sum, mut peak_lumbar) = (None, 0.0_f64, 0.0_f64, 0.0_f64);

    for step_idx in 0..steps {
        let t = (step_idx as f64) * dt;
        let u = (t / ramp_time).clamp(0.0, 1.0);
        let theta_ref = -FRAC_PI_2 + (target_theta + FRAC_PI_2) * (u * u * (3.0 - 2.0 * u));
        let omega_ref = if u < 1.0 { (target_theta + FRAC_PI_2) * 6.0 * u * (1.0 - u) / ramp_time } else { 0.0 };

        let cos_w = libm::cos(theta - spine_lean);
        let tau_grav = (arm_count * arm_mass * arm_com_d + mass * reach_obj) * g * cos_w;
        let tau_des = arm_count * (shld_act.kp * (theta_ref - theta) + shld_act.kd * (omega_ref - omega)) + tau_grav;
        let omega_along = if tau_des >= 0.0 { omega } else { -omega };
        let tau_cap = arm_count * synergy * shld_act.available_torque_nm(omega_along, fatigue) * wrist_ctrl;
        let tau_app = tau_des.clamp(-tau_cap, tau_cap);

        let act = if tau_cap > 1e-9 { (libm::fabs(tau_app) / tau_cap).clamp(0.0, 1.0) } else { 0.0 };
        peak_ex = peak_ex.max(act);
        ex_sum += act;
        if act > 0.18 {
            let ex = (act - 0.18) / 0.82;
            fatigue = (1.0 - (1.0 - fatigue) * libm::exp(-shld_act.fatigue_rate * ex * ex * dt)).clamp(0.0, 1.0);
        }

        omega += ((tau_app - tau_grav - 1.2 * arm_count * omega) / i_total) * dt;
        theta += omega * dt;
        if theta < -FRAC_PI_2 {
            (theta, omega) = (-FRAC_PI_2, omega.max(0.0));
        } else if theta > FRAC_PI_2 {
            (theta, omega) = (FRAC_PI_2, omega.min(0.0));
        }

        let tau_l_load = mass * g * ((reach_obj * cos_w).max(0.0) + l_torso * libm::sin(spine_lean) + 0.05)
            + upper_mass * g * (0.50 * l_torso * libm::sin(spine_lean))
            + arm_count * arm_mass * g * (arm_com_d * cos_w).max(0.0);
        peak_lumbar = peak_lumbar.max(tau_l_load);
        let l_cap = lumbar_act.available_torque_nm(-spine_omega, 0.0);
        let l_ext = (lumbar_act.kp * spine_lean + lumbar_act.kd * spine_omega).clamp(-l_cap, l_cap);
        spine_omega += ((tau_l_load - l_ext - (85.0 * spine_lean + 18.0 * spine_omega)) / i_lumbar) * dt;
        spine_lean = (spine_lean + spine_omega * dt).clamp(0.0, max_lean);
        if (spine_lean <= 0.0 && spine_omega < 0.0) || (spine_lean >= max_lean && spine_omega > 0.0) {
            spine_omega = 0.0;
        }

        let hand_y = pelvis_top_y + l_torso * libm::cos(spine_lean) + reach_grip * libm::sin(theta - spine_lean);
        max_elev = max_elev.max(theta - spine_lean);
        max_hand_y = max_hand_y.max(hand_y);
        if time_to_chest.is_none() && hand_y >= shoulder_base_y - 0.12 {
            time_to_chest = Some(t);
        }
    }

    let static_sag = compute_spine_sag(peak_lumbar, lumbar_act.max_torque_nm, -max_lean);
    LiftSimulationResult {
        max_hand_height_m: max_hand_y,
        max_elevation_rad: max_elev,
        time_to_chest_s: time_to_chest,
        peak_shoulder_exertion: peak_ex,
        mean_shoulder_exertion: if steps > 0 { ex_sum / (steps as f64) } else { 0.0 },
        final_shoulder_fatigue: fatigue,
        peak_lumbar_torque_nm: peak_lumbar,
        final_spine_lean_rad: spine_lean.max(static_sag),
        reached_overhead: max_elev >= 1.05,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SwingSimulation {
    pub peak_angular_velocity_rad_s: f64,
    pub peak_toolhead_speed_m_s: f64,
    pub effective_mass_kg: f64,
    pub delivered_kinetic_energy_j: f64,
    pub peak_impulse_n_s: f64,
    pub swing_duration_s: f64,
    pub peak_exertion: f64,
}

/// Integrates a full downward strike (~129 deg arc) under rotational inertia and Hill speed limits.
pub fn simulate_swing(
    spec: &SkeletonSpec,
    rig: &MuscleRig,
    object: &HeldObject,
    grip: GripMode,
    gravity_m_s2: f64,
) -> SwingSimulation {
    let (dt, max_steps) = (1.0 / 240.0, 960usize);
    let (mass, com_off, i_obj_com, grip_span, impact_r, g) = (
        pos_or_zero(object.mass_kg),
        pos_or_zero(object.com_offset_m),
        pos_or_zero(object.inertia_com_kg_m2),
        pos_or_zero(object.grip_span_m),
        pos_or_zero(object.impact_radius_m),
        pos_or_zero(gravity_m_s2),
    );
    let (upper_bone, forearm_bone, hand_bone, arm_count) = grip_bones(grip);
    let (seg_u, seg_f, seg_h) = (spec.segment(upper_bone), spec.segment(forearm_bone), spec.segment(hand_bone));
    let (shld_act, elbow_act, wrist_act, lumbar_act) =
        (rig.get(upper_bone), rig.get(forearm_bone), rig.get(hand_bone), rig.get(BoneId::Lumbar));

    let arm_len = match grip {
        GripMode::OneHand { .. } => seg_u.length_m + 0.92 * seg_f.length_m + 0.5 * seg_h.length_m,
        GripMode::TwoHand => {
            (seg_u.length_m + 0.85 * seg_f.length_m + 0.45 * seg_h.length_m - 0.12 * grip_span).max(0.40)
        }
    };
    let (r_com, r_head) = (arm_len + com_off, arm_len + impact_r);
    let arm_mass = seg_u.mass_kg + seg_f.mass_kg + seg_h.mass_kg;
    let arm_com_r = 0.45 * arm_len;
    let i_arm = seg_u.inertia_principal.x
        + seg_f.inertia_principal.x
        + seg_h.inertia_principal.x
        + arm_mass * arm_com_r * arm_com_r;
    let i_swing = (arm_count * i_arm + mass * r_com * r_com + i_obj_com).max(1e-5);

    let (base_torque, max_omega, hill_c) = match grip {
        GripMode::OneHand { .. } => {
            let raw = shld_act.max_torque_nm + 0.45 * elbow_act.max_torque_nm + 0.15 * lumbar_act.max_torque_nm;
            let wr = (mass * g * com_off + 2.5 * i_obj_com) / wrist_act.max_torque_nm.max(1e-6);
            let scale = if wr <= 1.0 { 1.0 } else { (1.0 / libm::sqrt(wr)).clamp(0.45, 1.0) };
            (raw * scale, shld_act.max_omega_rad_s * 1.45, shld_act.hill_shape)
        }
        GripMode::TwoHand => {
            let couple = (1.0 + 0.35 * (grip_span / 0.40).min(1.5)).min(1.40);
            let raw = (2.0 * shld_act.max_torque_nm + 0.85 * elbow_act.max_torque_nm + 0.50 * lumbar_act.max_torque_nm)
                * couple;
            (raw, shld_act.max_omega_rad_s * 1.35, shld_act.hill_shape)
        }
    };

    let (mut s, mut omega, mut duration, mut peak_omega, mut peak_ex) = (0.0, 0.0, 0.0, 0.0_f64, 0.0_f64);
    for _ in 0..max_steps {
        let tau_grav = (mass * r_com + arm_count * arm_mass * arm_com_r) * g * libm::cos(1.90 - s);
        let v_rel = (omega / max_omega).max(0.0);
        let fv = if v_rel >= 1.0 { 0.0 } else { (1.0 - v_rel) / (1.0 + v_rel / hill_c) };
        if base_torque > 1e-9 && fv > 0.0 {
            peak_ex = 1.0;
        }
        let alpha = (base_torque * fv + tau_grav - (0.018 * omega * omega + 0.45 * omega)) / i_swing;
        omega = (omega + alpha * dt).max(0.0);
        s += omega * dt;
        duration += dt;
        peak_omega = peak_omega.max(omega);
        if s >= 2.25 {
            break;
        }
    }
    let toolhead_speed = omega * r_head;
    let effective_mass_kg = i_swing / (r_head * r_head).max(1e-9);
    SwingSimulation {
        peak_angular_velocity_rad_s: peak_omega,
        peak_toolhead_speed_m_s: toolhead_speed,
        effective_mass_kg,
        delivered_kinetic_energy_j: 0.5 * i_swing * omega * omega,
        peak_impulse_n_s: effective_mass_kg * toolhead_speed,
        swing_duration_s: duration,
        peak_exertion: peak_ex,
    }
}
