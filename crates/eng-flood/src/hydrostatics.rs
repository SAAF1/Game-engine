//! Naval hydrostatics, Free-Surface Effect (FSE), large-angle wall-sided GZ stability,
//! equilibrium heel/trim, and vessel status classification (Rawson & Tupper, *Basic Ship Theory*).

use core::f64::consts::FRAC_PI_2;

use eng_core::{DQuat, DVec3, Pose};
use glam::DVec2;
use serde::{Deserialize, Serialize};

use crate::compartment::HullSpec;
use crate::error::{FloodError, check_finite, check_non_negative};

pub const FSE_FILL_MIN: f64 = 0.02;
pub const FSE_FILL_MAX: f64 = 0.98;
const MAX_WALL_SIDED_RAD: f64 = 1.45;
const POST_DECK_EDGE_VANISH_SPAN_RAD: f64 = 0.70;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum VesselStatus {
    Normal,
    Listing,
    CriticalStability,
    Capsizing,
    Sinking,
    Foundered,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VesselState {
    pub compartment_volumes_m3: Vec<f64>,
    pub pose: Pose,
    pub sim_time_s: f64,
    pub total_pumped_volume_m3: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct StabilitySnapshot {
    pub total_flood_volume_m3: f64,
    pub total_flood_mass_kg: f64,
    pub total_mass_kg: f64,
    pub displaced_volume_m3: f64,
    pub combined_cg_m: DVec3,
    pub tcg_m: f64,
    pub kg_m: f64,
    pub lcg_m: f64,
    pub lcg_shift_m: f64,
    pub draft_m: f64,
    pub draft_increase_m: f64,
    pub freeboard_m: f64,
    pub bow_freeboard_m: f64,
    pub stern_freeboard_m: f64,
    pub min_freeboard_m: f64,
    pub kb_m: f64,
    pub bm_t_m: f64,
    pub bm_l_m: f64,
    pub km_t_m: f64,
    pub km_l_m: f64,
    pub gm_t_solid_m: f64,
    pub delta_gm_t_fs_m: f64,
    pub gm_t_eff_m: f64,
    pub gm_l_solid_m: f64,
    pub delta_gm_l_fs_m: f64,
    pub gm_l_eff_m: f64,
    pub slack_compartment_count: usize,
    pub deck_edge_immersion_rad: f64,
    pub angle_of_loll_rad: f64,
    pub gz_max_m: f64,
    pub heel_rad: f64,
    pub small_angle_heel_rad: f64,
    pub trim_rad: f64,
    pub capsizing: bool,
    pub combined_inertia_kg_m2: DVec3,
    pub added_inertia_kg_m2: DVec3,
    pub status: VesselStatus,
}

impl StabilitySnapshot {
    /// Large-angle wall-sided righting arm `GZ(phi)` (m), capped at deck-edge immersion.
    pub fn righting_arm_gz(&self, heel_rad: f64) -> f64 {
        righting_arm_gz_raw(self.gm_t_eff_m, self.bm_t_m, self.deck_edge_immersion_rad, heel_rad)
    }
}

pub(crate) fn righting_arm_gz_raw(gm_t_eff: f64, bm_t: f64, deck_edge_rad: f64, heel_rad: f64) -> f64 {
    if heel_rad.is_nan() || heel_rad == 0.0 {
        return 0.0;
    }
    let sign = if heel_rad >= 0.0 { 1.0 } else { -1.0 };
    let a = if heel_rad.is_finite() { libm::fabs(heel_rad).min(FRAC_PI_2) } else { FRAC_PI_2 };
    let a_de = deck_edge_rad.clamp(0.0, MAX_WALL_SIDED_RAD);

    let gz_abs = if a_de <= 1e-12 {
        if gm_t_eff < 0.0 { gm_t_eff * libm::sin(a) } else { 0.0 }
    } else if a <= a_de {
        wall_sided_gz_abs(gm_t_eff, bm_t, a)
    } else {
        let gz_de = wall_sided_gz_abs(gm_t_eff, bm_t, a_de);
        if gz_de <= 0.0 {
            gz_de
        } else {
            let span = ((a_de + POST_DECK_EDGE_VANISH_SPAN_RAD).min(FRAC_PI_2) - a_de).max(1e-6);
            gz_de * libm::cos(((a - a_de) / span).clamp(0.0, 1.0) * FRAC_PI_2)
        }
    };
    sign * gz_abs
}

#[inline]
fn wall_sided_gz_abs(gm_t_eff: f64, bm_t: f64, angle_abs: f64) -> f64 {
    let (s, c) = libm::sincos(angle_abs);
    let t = s / c;
    s * (gm_t_eff + 0.5 * bm_t * t * t)
}

#[inline]
pub(crate) fn quat_from_rotation_x(rad: f64) -> DQuat {
    let (s, c) = libm::sincos(0.5 * rad);
    DQuat::from_xyzw(s, 0.0, 0.0, c)
}

#[inline]
pub(crate) fn quat_from_rotation_y(rad: f64) -> DQuat {
    let (s, c) = libm::sincos(0.5 * rad);
    DQuat::from_xyzw(0.0, s, 0.0, c)
}

#[inline]
pub(crate) fn quat_from_rotation_z(rad: f64) -> DQuat {
    let (s, c) = libm::sincos(0.5 * rad);
    DQuat::from_xyzw(0.0, 0.0, s, c)
}

/// Builds the equilibrium hydrostatic `Pose` pivoted about `(0, draft_m, lcf_z_m)` at `water_y_ref`.
pub fn hydrostatic_pose(
    hull: &HullSpec,
    snapshot: &StabilitySnapshot,
    water_y_ref: f64,
    world_xz: DVec2,
    yaw_rad: f64,
) -> Pose {
    let rotation = (quat_from_rotation_y(yaw_rad)
        * quat_from_rotation_x(snapshot.trim_rad)
        * quat_from_rotation_z(-snapshot.heel_rad))
    .normalize();
    let pivot_local = DVec3::new(0.0, snapshot.draft_m, hull.lcf_z_m);
    let position = DVec3::new(world_xz.x, water_y_ref, world_xz.y) - rotation * pivot_local;
    Pose { position, rotation }
}

pub fn evaluate_stability(hull: &HullSpec, compartment_volumes_m3: &[f64]) -> Result<StabilitySnapshot, FloodError> {
    evaluate_stability_with_loll_sign(hull, compartment_volumes_m3, 1.0)
}

pub fn evaluate_stability_with_loll_sign(
    hull: &HullSpec,
    compartment_volumes_m3: &[f64],
    loll_sign: f64,
) -> Result<StabilitySnapshot, FloodError> {
    hull.validate()?;
    check_finite("loll_sign", loll_sign)?;
    evaluate_stability_trusted(hull, compartment_volumes_m3, loll_sign)
}

/// Crate-internal zero-allocation stability evaluator for callers with an already-validated `HullSpec`.
pub(crate) fn evaluate_stability_trusted(
    hull: &HullSpec,
    compartment_volumes_m3: &[f64],
    loll_sign: f64,
) -> Result<StabilitySnapshot, FloodError> {
    let n = hull.compartments.len();
    if compartment_volumes_m3.len() != n {
        return Err(FloodError::VolumeCountMismatch { got: compartment_volumes_m3.len(), expected: n });
    }

    let rho = hull.water_density_kg_m3;
    let (mut total_vol, mut total_flood_mass, mut fse_t, mut fse_l, mut slack_count) = (0.0, 0.0, 0.0, 0.0, 0usize);
    let mut moment_sum = hull.dry_mass_kg * hull.dry_cg_m;

    for (i, (comp, &vol_raw)) in hull.compartments.iter().zip(compartment_volumes_m3).enumerate() {
        if !(vol_raw.is_finite() && vol_raw >= 0.0) {
            check_non_negative(format!("compartment_volumes_m3[{i}]"), vol_raw)?;
        }
        let vol = vol_raw.min(comp.max_flood_volume_m3());
        let mass = rho * vol;
        total_vol += vol;
        total_flood_mass += mass;
        if mass > 0.0 {
            moment_sum += mass * comp.water_cg_local(vol);
        }
        let fill = comp.fill_fraction(vol);
        if fill > FSE_FILL_MIN && fill < FSE_FILL_MAX {
            slack_count += 1;
            fse_t += rho * comp.permeability * comp.transverse_free_surface_inertia_m4();
            fse_l += rho * comp.permeability * comp.longitudinal_free_surface_inertia_m4();
        }
    }

    let total_mass = hull.dry_mass_kg + total_flood_mass;
    let displaced_vol = total_mass / rho;
    let combined_cg = moment_sum / total_mass;

    let (t0, v0, kb0) = (hull.intact_draft_m(), hull.intact_displaced_volume_m3(), hull.intact_kb_m());
    let delta_t = total_flood_mass / (rho * hull.waterplane_area_m2());
    let draft_m = t0 + delta_t;
    let freeboard_m = hull.depth_m - draft_m;
    let delta_v = total_flood_mass / rho;
    let kb_m = (v0 * kb0 + delta_v * (t0 + 0.5 * delta_t)) / displaced_vol;
    let lcb_m = (v0 * hull.dry_cg_m.z + delta_v * hull.lcf_z_m) / displaced_vol;
    let (tcg_m, kg_m, lcg_m) = (combined_cg.x, combined_cg.y, combined_cg.z);
    let lcg_shift_m = lcg_m - lcb_m;

    let bm_t_m = hull.transverse_waterplane_inertia_m4() / displaced_vol;
    let bm_l_m = hull.longitudinal_waterplane_inertia_m4() / displaced_vol;
    let (km_t_m, km_l_m) = (kb_m + bm_t_m, kb_m + bm_l_m);
    let (gm_t_solid_m, delta_gm_t_fs_m) = (km_t_m - kg_m, -fse_t / total_mass);
    let gm_t_eff_m = gm_t_solid_m + delta_gm_t_fs_m;
    let (gm_l_solid_m, delta_gm_l_fs_m) = (km_l_m - kg_m, -fse_l / total_mass);
    let gm_l_eff_m = gm_l_solid_m + delta_gm_l_fs_m;

    let deck_edge_immersion_rad =
        if freeboard_m > 0.0 { libm::atan2(2.0 * freeboard_m, hull.beam_m).min(MAX_WALL_SIDED_RAD) } else { 0.0 };
    let angle_of_loll_rad =
        if gm_t_eff_m < 0.0 && bm_t_m > 0.0 { libm::atan(libm::sqrt((-2.0 * gm_t_eff_m) / bm_t_m)) } else { 0.0 };
    let gz_max_m = if deck_edge_immersion_rad > 0.0 {
        wall_sided_gz_abs(gm_t_eff_m, bm_t_m, deck_edge_immersion_rad).max(0.0)
    } else {
        0.0
    };
    let small_angle_heel_rad = if gm_t_eff_m > 0.0 {
        libm::atan2(tcg_m, gm_t_eff_m)
    } else if tcg_m != 0.0 {
        if tcg_m > 0.0 { FRAC_PI_2 } else { -FRAC_PI_2 }
    } else {
        0.0
    };

    let (heel_rad, capsizing) = solve_equilibrium_heel(
        gm_t_eff_m,
        bm_t_m,
        tcg_m,
        deck_edge_immersion_rad,
        if loll_sign < 0.0 { -1.0 } else { 1.0 },
    );
    let trim_rad = if gm_l_eff_m > 0.0 {
        libm::atan2(lcg_shift_m, gm_l_eff_m).clamp(-MAX_WALL_SIDED_RAD, MAX_WALL_SIDED_RAD)
    } else if lcg_shift_m > 0.0 {
        MAX_WALL_SIDED_RAD
    } else if lcg_shift_m < 0.0 {
        -MAX_WALL_SIDED_RAD
    } else {
        0.0
    };

    let rot_trim = quat_from_rotation_x(trim_rad);
    let rot = (rot_trim * quat_from_rotation_z(-heel_rad)).normalize();
    let pivot = DVec3::new(0.0, draft_m, hull.lcf_z_m);
    let (half_l, half_b) = (0.5 * hull.length_m, 0.5 * hull.beam_m);
    let bow_freeboard_m = (rot_trim * (DVec3::new(0.0, hull.depth_m, -half_l) - pivot)).y;
    let stern_freeboard_m = (rot_trim * (DVec3::new(0.0, hull.depth_m, half_l) - pivot)).y;
    let mut min_freeboard_m = freeboard_m;
    for sx in [-half_b, half_b] {
        for sz in [-half_l, half_l] {
            min_freeboard_m = min_freeboard_m.min((rot * (DVec3::new(sx, hull.depth_m, sz) - pivot)).y);
        }
    }

    let shift_i =
        |m: f64, d: DVec3| m * DVec3::new(d.y * d.y + d.z * d.z, d.x * d.x + d.z * d.z, d.x * d.x + d.y * d.y);
    let mut combined_inertia = hull.dry_inertia_kg_m2 + shift_i(hull.dry_mass_kg, hull.dry_cg_m - combined_cg);
    for (comp, &vol_raw) in hull.compartments.iter().zip(compartment_volumes_m3) {
        let vol = vol_raw.min(comp.max_flood_volume_m3());
        let mass = rho * vol;
        if mass <= 0.0 {
            continue;
        }
        let (b, h, l) = (comp.width_x(), comp.water_depth_m(vol), comp.length_z());
        combined_inertia += (mass / 12.0) * DVec3::new(h * h + l * l, b * b + l * l, b * b + h * h)
            + shift_i(mass, comp.water_cg_local(vol) - combined_cg);
    }

    let status = classify_status(
        freeboard_m,
        min_freeboard_m,
        hull.intact_freeboard_m().max(1e-6),
        gm_t_eff_m,
        heel_rad,
        trim_rad,
        capsizing,
        total_flood_mass,
    );

    Ok(StabilitySnapshot {
        total_flood_volume_m3: total_vol,
        total_flood_mass_kg: total_flood_mass,
        total_mass_kg: total_mass,
        displaced_volume_m3: displaced_vol,
        combined_cg_m: combined_cg,
        tcg_m,
        kg_m,
        lcg_m,
        lcg_shift_m,
        draft_m,
        draft_increase_m: delta_t,
        freeboard_m,
        bow_freeboard_m,
        stern_freeboard_m,
        min_freeboard_m,
        kb_m,
        bm_t_m,
        bm_l_m,
        km_t_m,
        km_l_m,
        gm_t_solid_m,
        delta_gm_t_fs_m,
        gm_t_eff_m,
        gm_l_solid_m,
        delta_gm_l_fs_m,
        gm_l_eff_m,
        slack_compartment_count: slack_count,
        deck_edge_immersion_rad,
        angle_of_loll_rad,
        gz_max_m,
        heel_rad,
        small_angle_heel_rad,
        trim_rad,
        capsizing,
        combined_inertia_kg_m2: combined_inertia,
        added_inertia_kg_m2: combined_inertia - hull.dry_inertia_kg_m2,
        status,
    })
}

pub fn evaluate_vessel_stability(hull: &HullSpec, state: &VesselState) -> Result<StabilitySnapshot, FloodError> {
    evaluate_stability(hull, &state.compartment_volumes_m3)
}

fn solve_equilibrium_heel(gm_t_eff: f64, bm_t: f64, tcg: f64, deck_edge_rad: f64, loll_dir: f64) -> (f64, bool) {
    let h0 = libm::fabs(tcg);
    let sign = if tcg > 0.0 {
        1.0
    } else if tcg < 0.0 {
        -1.0
    } else {
        loll_dir
    };
    if deck_edge_rad <= 1e-12 {
        return if h0 > 1e-9 || gm_t_eff < 0.0 { (sign * FRAC_PI_2, true) } else { (0.0, false) };
    }
    let capsize = || (sign * (deck_edge_rad + POST_DECK_EDGE_VANISH_SPAN_RAD).min(FRAC_PI_2), true);
    let t_de = libm::tan(deck_edge_rad);
    let cubic = |t: f64| 0.5 * bm_t * t * t * t + gm_t_eff * t - h0;

    let mut lo = if gm_t_eff > 0.0 {
        if h0 == 0.0 {
            return (0.0, false);
        }
        0.0
    } else {
        if bm_t <= 0.0 {
            return capsize();
        }
        let t_min = libm::sqrt((-2.0 * gm_t_eff) / (3.0 * bm_t));
        if t_de <= t_min {
            return capsize();
        }
        if h0 == 0.0 && cubic(t_de) >= 0.0 {
            return (sign * libm::atan(libm::sqrt((-2.0 * gm_t_eff) / bm_t)), false);
        }
        t_min
    };
    if cubic(t_de) < 0.0 {
        return capsize();
    }
    let mut hi = t_de;
    for _ in 0..64 {
        let mid = 0.5 * (lo + hi);
        if cubic(mid) >= 0.0 {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    (sign * libm::atan(0.5 * (lo + hi)), false)
}

#[allow(clippy::too_many_arguments)]
fn classify_status(
    freeboard_m: f64,
    min_freeboard_m: f64,
    intact_freeboard_m: f64,
    gm_t_eff_m: f64,
    heel_rad: f64,
    trim_rad: f64,
    capsizing: bool,
    total_flood_mass_kg: f64,
) -> VesselStatus {
    let (abs_heel, abs_trim) = (libm::fabs(heel_rad), libm::fabs(trim_rad));
    if freeboard_m <= 0.0 || abs_heel >= 1.4835 {
        VesselStatus::Foundered
    } else if capsizing {
        VesselStatus::Capsizing
    } else if min_freeboard_m <= 0.0 || freeboard_m < 0.15 * intact_freeboard_m {
        VesselStatus::Sinking
    } else if gm_t_eff_m <= 0.15 || abs_heel >= 0.349_065_85 {
        VesselStatus::CriticalStability
    } else if abs_heel >= 0.034_906_585
        || abs_trim >= 0.034_906_585
        || (total_flood_mass_kg > 0.0 && freeboard_m < 0.85 * intact_freeboard_m)
    {
        VesselStatus::Listing
    } else {
        VesselStatus::Normal
    }
}
