//! Exact naval hydrostatics, Free-Surface Effect (FSE), large-angle wall-sided GZ stability,
//! equilibrium heel/trim, and vessel status classification.
//!
//! Published references:
//! - Rawson & Tupper, *Basic Ship Theory*, Vol. 1 (Chapters 3–5: Hydrostatics, Initial Stability,
//!   Free Surface Effect, Wall-Sided Formula, Angle of Loll).
//! - Lewis (ed.), *Principles of Naval Architecture*, Vol. I (SNAME).

use core::f64::consts::FRAC_PI_2;

use eng_core::{DQuat, DVec3, Pose};
use glam::DVec2;
use serde::{Deserialize, Serialize};

use crate::compartment::HullSpec;
use crate::error::{FloodError, check_non_negative};

/// Lower fill-fraction threshold above which a compartment develops a slack free surface.
pub const FSE_FILL_MIN: f64 = 0.02;
/// Upper fill-fraction threshold below which a compartment has a slack free surface
/// (above this the liquid is pressed up against the deckhead and cannot slosh freely).
pub const FSE_FILL_MAX: f64 = 0.98;

/// Maximum wall-sided angle (radians, ~83.1 deg) to avoid `tan(pi/2)` singularities.
const MAX_WALL_SIDED_RAD: f64 = 1.45;
/// Additional roll angle past deck-edge immersion where righting arm vanishes (radians, ~40 deg).
const POST_DECK_EDGE_VANISH_SPAN_RAD: f64 = 0.70;

/// Operational seaworthiness state derived from hydrostatic stability and reserve buoyancy.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum VesselStatus {
    /// Upright or minor contained flooding with healthy stability and freeboard.
    Normal,
    /// Noticeable heel or trim (`>= 2 deg`) or meaningful draft sinkage while still stable.
    Listing,
    /// Critically reduced metacentric height (`GM_T_eff <= 0.15 m`, or angle of loll) or severe heel (`>= 20 deg`).
    CriticalStability,
    /// Heeling moment exceeds maximum righting arm or angle of loll exceeds deck-edge immersion.
    Capsizing,
    /// Reserve buoyancy critically exhausted (deck edge/bow/stern immersed or freeboard < 15% of intact).
    Sinking,
    /// Complete loss of reserve buoyancy (`freeboard <= 0`) or capsized past 85 degrees.
    Foundered,
}

/// Instantaneous flooding & rigid-body pose state of a vessel.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VesselState {
    /// Floodwater volume inside each compartment, cubic metres.
    pub compartment_volumes_m3: Vec<f64>,
    /// Current vessel pose in world space (origin at hull keel amidships).
    pub pose: Pose,
    /// Cumulative elapsed simulation time, seconds.
    pub sim_time_s: f64,
    /// Cumulative volume removed overboard by bilge pumps, cubic metres.
    pub total_pumped_volume_m3: f64,
}

/// Full hydrostatic & stability snapshot for a given hull and floodwater distribution.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct StabilitySnapshot {
    /// Total floodwater volume across all compartments, m^3.
    pub total_flood_volume_m3: f64,
    /// Total floodwater mass `rho_w * V_flood`, kg.
    pub total_flood_mass_kg: f64,
    /// Combined displacement mass `lightship_mass + total_flood_mass`, kg.
    pub total_mass_kg: f64,
    /// Displaced water volume `total_mass / rho_w`, m^3.
    pub displaced_volume_m3: f64,
    /// Combined 3D center of gravity in hull-local coordinates `(TCG, KG, LCG)`, metres.
    pub combined_cg_m: DVec3,
    /// Transverse center of gravity offset (`+X` starboard, `-X` port), metres.
    pub tcg_m: f64,
    /// Vertical center of gravity height above keel baseline `KG`, metres.
    pub kg_m: f64,
    /// Longitudinal center of gravity coordinate (`-Z` bow, `+Z` stern), metres.
    pub lcg_m: f64,
    /// Longitudinal shift of CG relative to shifted center of buoyancy `LCG - LCB`, metres.
    pub lcg_shift_m: f64,
    /// Mean submerged draft `T = T_0 + delta_m / (rho_w * A_wp)`, metres.
    pub draft_m: f64,
    /// Draft increase above intact waterline `delta_T`, metres.
    pub draft_increase_m: f64,
    /// Mean amidships freeboard `depth_m - draft_m`, metres (negative once weather deck submerges).
    pub freeboard_m: f64,
    /// Bow weather-deck freeboard accounting for trim, metres.
    pub bow_freeboard_m: f64,
    /// Stern weather-deck freeboard accounting for trim, metres.
    pub stern_freeboard_m: f64,
    /// Minimum weather-deck corner freeboard accounting for both heel and trim, metres.
    pub min_freeboard_m: f64,
    /// Center of buoyancy height above keel `KB`, metres.
    pub kb_m: f64,
    /// Transverse metacentric radius `BM_T = I_wp_T / V_disp`, metres.
    pub bm_t_m: f64,
    /// Longitudinal metacentric radius `BM_L = I_wp_L / V_disp`, metres.
    pub bm_l_m: f64,
    /// Transverse metacenter height above keel `KM_T = KB + BM_T`, metres.
    pub km_t_m: f64,
    /// Longitudinal metacenter height above keel `KM_L = KB + BM_L`, metres.
    pub km_l_m: f64,
    /// Solid (pre-FSE) transverse metacentric height `KM_T - KG`, metres.
    pub gm_t_solid_m: f64,
    /// Free-surface virtual loss of transverse metacentric height (`<= 0.0`), metres.
    pub delta_gm_t_fs_m: f64,
    /// Effective transverse metacentric height `gm_t_solid_m + delta_gm_t_fs_m`, metres.
    pub gm_t_eff_m: f64,
    /// Solid (pre-FSE) longitudinal metacentric height `KM_L - KG`, metres.
    pub gm_l_solid_m: f64,
    /// Free-surface virtual loss of longitudinal metacentric height (`<= 0.0`), metres.
    pub delta_gm_l_fs_m: f64,
    /// Effective longitudinal metacentric height `gm_l_solid_m + delta_gm_l_fs_m`, metres.
    pub gm_l_eff_m: f64,
    /// Number of partially flooded slack compartments (`0.02 < fill < 0.98`) contributing FSE.
    pub slack_compartment_count: usize,
    /// Deck-edge immersion heel angle `atan2(2 * freeboard, beam)`, radians.
    pub deck_edge_immersion_rad: f64,
    /// Angle of loll `atan(sqrt(-2 * GM_T_eff / BM_T))` if `GM_T_eff < 0`, else `0.0`, radians.
    pub angle_of_loll_rad: f64,
    /// Maximum positive righting arm `GZ_max` up to deck-edge immersion, metres.
    pub gz_max_m: f64,
    /// Equilibrium heel angle (`+` starboard down, `-` port down), radians.
    pub heel_rad: f64,
    /// Small-angle linear approximation `atan2(TCG, GM_T_eff)` when `GM_T_eff > 0`, radians.
    pub small_angle_heel_rad: f64,
    /// Equilibrium trim angle (`+` stern down, `-` bow down), radians.
    pub trim_rad: f64,
    /// True if no stable equilibrium heel exists (capsizing condition).
    pub capsizing: bool,
    /// Combined principal moments of inertia `(Ixx, Iyy, Izz)` about `combined_cg_m`, kg*m^2.
    pub combined_inertia_kg_m2: DVec3,
    /// Added inertia delta `combined_inertia_kg_m2 - lightship_inertia_kg_m2`, kg*m^2.
    pub added_inertia_kg_m2: DVec3,
    /// Classified seaworthiness status.
    pub status: VesselStatus,
}

impl StabilitySnapshot {
    /// Evaluates the large-angle righting arm curve `GZ(phi)` (metres) using the wall-sided formula:
    ///
    /// `GZ(phi) = sin(phi) * (GM_T_eff + 0.5 * BM_T * tan^2(phi))`
    ///
    /// capped at deck-edge immersion (`deck_edge_immersion_rad`) and smoothly decaying to zero
    /// past deck-edge immersion as the weather deck submerges.
    pub fn righting_arm_gz(&self, heel_rad: f64) -> f64 {
        righting_arm_gz_raw(self.gm_t_eff_m, self.bm_t_m, self.deck_edge_immersion_rad, heel_rad)
    }
}

/// Bit-exact wall-sided righting arm `GZ(phi)` capped at deck-edge immersion.
pub(crate) fn righting_arm_gz_raw(gm_t_eff: f64, bm_t: f64, deck_edge_rad: f64, heel_rad: f64) -> f64 {
    if heel_rad == 0.0 {
        return 0.0;
    }
    let sign = if heel_rad >= 0.0 { 1.0 } else { -1.0 };
    let a = libm::fabs(heel_rad).min(FRAC_PI_2);
    let a_de = deck_edge_rad.clamp(0.0, MAX_WALL_SIDED_RAD);

    let gz_abs = if a_de <= 1e-12 {
        // Deck is already immersed upright; no positive righting arm remains.
        if gm_t_eff < 0.0 { gm_t_eff * libm::sin(a) } else { 0.0 }
    } else if a <= a_de {
        wall_sided_gz_abs(gm_t_eff, bm_t, a)
    } else {
        let gz_de = wall_sided_gz_abs(gm_t_eff, bm_t, a_de);
        if gz_de <= 0.0 {
            gz_de
        } else {
            let a_vanish = (a_de + POST_DECK_EDGE_VANISH_SPAN_RAD).min(FRAC_PI_2);
            let span = (a_vanish - a_de).max(1e-6);
            let u = ((a - a_de) / span).clamp(0.0, 1.0);
            gz_de * libm::cos(u * FRAC_PI_2)
        }
    };
    sign * gz_abs
}

#[inline]
fn wall_sided_gz_abs(gm_t_eff: f64, bm_t: f64, angle_abs: f64) -> f64 {
    let (sin_a, cos_a) = libm::sincos(angle_abs);
    let tan_a = sin_a / cos_a;
    sin_a * (gm_t_eff + 0.5 * bm_t * tan_a * tan_a)
}

/// Bit-exact quaternion around +X using `libm::sincos`.
#[inline]
pub(crate) fn quat_from_rotation_x(rad: f64) -> DQuat {
    let (s, c) = libm::sincos(0.5 * rad);
    DQuat::from_xyzw(s, 0.0, 0.0, c)
}

/// Bit-exact quaternion around +Y using `libm::sincos`.
#[inline]
pub(crate) fn quat_from_rotation_y(rad: f64) -> DQuat {
    let (s, c) = libm::sincos(0.5 * rad);
    DQuat::from_xyzw(0.0, s, 0.0, c)
}

/// Bit-exact quaternion around +Z using `libm::sincos`.
#[inline]
pub(crate) fn quat_from_rotation_z(rad: f64) -> DQuat {
    let (s, c) = libm::sincos(0.5 * rad);
    DQuat::from_xyzw(0.0, 0.0, s, c)
}

/// Builds the equilibrium hydrostatic `Pose` (hull keel origin in world space) for a vessel
/// floating on reference waterplane `water_y_ref`, located at horizontal world position `world_xz`
/// with heading `yaw_rad` around `+Y`.
///
/// The rotation pivots about the center of flotation `(0, draft_m, lcf_z_m)` so that heel and trim
/// preserve the mean waterline elevation `water_y_ref`.
pub fn hydrostatic_pose(
    hull: &HullSpec,
    snapshot: &StabilitySnapshot,
    water_y_ref: f64,
    world_xz: DVec2,
    yaw_rad: f64,
) -> Pose {
    let rot_yaw = quat_from_rotation_y(yaw_rad);
    let rot_trim = quat_from_rotation_x(snapshot.trim_rad);
    let rot_heel = quat_from_rotation_z(-snapshot.heel_rad);
    let rotation = (rot_yaw * rot_trim * rot_heel).normalize();

    let pivot_local = DVec3::new(0.0, snapshot.draft_m, hull.lcf_z_m);
    let pivot_world = DVec3::new(world_xz.x, water_y_ref, world_xz.y);
    let position = pivot_world - rotation * pivot_local;
    Pose { position, rotation }
}

/// Evaluates exact hydrostatics and stability for `hull` given floodwater volume (m^3) per compartment.
///
/// If `GM_T_eff < 0` and transverse CG shift is identically zero, the vessel lolls deterministically
/// to starboard (`+angle_of_loll_rad`). Use [`evaluate_stability_with_loll_sign`] to bias the loll
/// side (e.g., toward the breached side of the hull).
pub fn evaluate_stability(hull: &HullSpec, compartment_volumes_m3: &[f64]) -> Result<StabilitySnapshot, FloodError> {
    evaluate_stability_with_loll_sign(hull, compartment_volumes_m3, 1.0)
}

/// Same as [`evaluate_stability`], with an explicit `loll_sign` (`-1.0` port, `+1.0` starboard)
/// used only when `GM_T_eff < 0` and transverse CG offset is identically zero.
pub fn evaluate_stability_with_loll_sign(
    hull: &HullSpec,
    compartment_volumes_m3: &[f64],
    loll_sign: f64,
) -> Result<StabilitySnapshot, FloodError> {
    let n = hull.compartments.len();
    if compartment_volumes_m3.len() != n {
        return Err(FloodError::VolumeCountMismatch { got: compartment_volumes_m3.len(), expected: n });
    }

    let rho = hull.water_density_kg_m3;
    let mut total_flood_vol = 0.0;
    let mut total_flood_mass = 0.0;
    let mut moment_sum = hull.lightship_mass_kg * hull.lightship_cg_m;
    let mut fse_t_numer = 0.0;
    let mut fse_l_numer = 0.0;
    let mut slack_count = 0usize;

    for (i, (comp, &vol_raw)) in hull.compartments.iter().zip(compartment_volumes_m3.iter()).enumerate() {
        if !(vol_raw.is_finite() && vol_raw >= 0.0) {
            check_non_negative(format!("compartment_volumes_m3[{i}]"), vol_raw)?;
        }
        let vol = vol_raw.min(comp.max_flood_volume_m3());
        let mass = rho * vol;
        total_flood_vol += vol;
        total_flood_mass += mass;
        if mass > 0.0 {
            let cg = comp.water_cg_local(vol);
            moment_sum += mass * cg;
        }
        let fill = comp.fill_fraction(vol);
        if fill > FSE_FILL_MIN && fill < FSE_FILL_MAX {
            slack_count += 1;
            fse_t_numer += rho * comp.permeability * comp.transverse_free_surface_inertia_m4();
            fse_l_numer += rho * comp.permeability * comp.longitudinal_free_surface_inertia_m4();
        }
    }

    let total_mass = hull.lightship_mass_kg + total_flood_mass;
    let displaced_vol = total_mass / rho;
    let combined_cg = moment_sum / total_mass;

    // Added-weight draft sinkage: delta_T = delta_m / (rho_w * A_wp)
    let a_wp = hull.waterplane_area_m2();
    let t0 = hull.intact_draft_m();
    let v0 = hull.intact_displaced_volume_m3();
    let kb0 = hull.intact_kb_m();
    let delta_t = total_flood_mass / (rho * a_wp);
    let draft_m = t0 + delta_t;
    let freeboard_m = hull.depth_m - draft_m;

    // Exact combined center of buoyancy KB (intact volume at KB_0 + waterline slice at T_0 + delta_T/2).
    // Algebraically simplifies to exact `draft_m / 2` for a rectangular box barge.
    let delta_v = total_flood_mass / rho;
    let kb_m = (v0 * kb0 + delta_v * (t0 + 0.5 * delta_t)) / displaced_vol;

    // Shifted longitudinal center of buoyancy (intact LCB == lightship_cg.z, added layer at LCF).
    let lcb_0 = hull.lightship_cg_m.z;
    let lcb_m = (v0 * lcb_0 + delta_v * hull.lcf_z_m) / displaced_vol;
    let tcg_m = combined_cg.x;
    let kg_m = combined_cg.y;
    let lcg_m = combined_cg.z;
    let lcg_shift_m = lcg_m - lcb_m;

    // Metacentric radii and heights.
    let bm_t_m = hull.transverse_waterplane_inertia_m4() / displaced_vol;
    let bm_l_m = hull.longitudinal_waterplane_inertia_m4() / displaced_vol;
    let km_t_m = kb_m + bm_t_m;
    let km_l_m = kb_m + bm_l_m;

    let gm_t_solid_m = km_t_m - kg_m;
    let delta_gm_t_fs_m = -fse_t_numer / total_mass;
    let gm_t_eff_m = gm_t_solid_m + delta_gm_t_fs_m;

    let gm_l_solid_m = km_l_m - kg_m;
    let delta_gm_l_fs_m = -fse_l_numer / total_mass;
    let gm_l_eff_m = gm_l_solid_m + delta_gm_l_fs_m;

    // Deck-edge immersion angle: tan(phi_de) = 2 * F / B.
    let deck_edge_immersion_rad =
        if freeboard_m > 0.0 { libm::atan2(2.0 * freeboard_m, hull.beam_m).min(MAX_WALL_SIDED_RAD) } else { 0.0 };

    // Angle of loll when GM_T_eff < 0: tan(phi_loll) = sqrt(-2 * GM_T_eff / BM_T).
    let angle_of_loll_rad =
        if gm_t_eff_m < 0.0 && bm_t_m > 0.0 { libm::atan(libm::sqrt((-2.0 * gm_t_eff_m) / bm_t_m)) } else { 0.0 };

    // Maximum positive righting arm up to deck-edge immersion.
    let gz_max_m = if deck_edge_immersion_rad > 0.0 {
        wall_sided_gz_abs(gm_t_eff_m, bm_t_m, deck_edge_immersion_rad).max(0.0)
    } else {
        0.0
    };

    // Small-angle linear reference heel angle.
    let small_angle_heel_rad = if gm_t_eff_m > 0.0 {
        libm::atan2(tcg_m, gm_t_eff_m)
    } else if tcg_m != 0.0 {
        if tcg_m > 0.0 { FRAC_PI_2 } else { -FRAC_PI_2 }
    } else {
        0.0
    };

    // Solve exact wall-sided equilibrium: GZ(phi) = tcg_m * cos(phi)
    // Equivalent depressed cubic in t = tan(|phi|): 0.5 * BM_T * t^3 + GM_T_eff * t - |tcg_m| = 0.
    let loll_dir = if loll_sign < 0.0 { -1.0 } else { 1.0 };
    let (heel_rad, capsizing) = solve_equilibrium_heel(gm_t_eff_m, bm_t_m, tcg_m, deck_edge_immersion_rad, loll_dir);

    // Longitudinal equilibrium trim angle: tan(theta) = lcg_shift / GM_L_eff.
    let trim_rad = if gm_l_eff_m > 0.0 {
        libm::atan2(lcg_shift_m, gm_l_eff_m).clamp(-MAX_WALL_SIDED_RAD, MAX_WALL_SIDED_RAD)
    } else if lcg_shift_m > 0.0 {
        MAX_WALL_SIDED_RAD
    } else if lcg_shift_m < 0.0 {
        -MAX_WALL_SIDED_RAD
    } else {
        0.0
    };

    // Weather-deck freeboards at bow, stern, and worst corner using exact 3D rotated corners.
    let rot_trim = quat_from_rotation_x(trim_rad);
    let rot_heel = quat_from_rotation_z(-heel_rad);
    let rot = (rot_trim * rot_heel).normalize();
    let pivot = DVec3::new(0.0, draft_m, hull.lcf_z_m);

    let half_l = 0.5 * hull.length_m;
    let half_b = 0.5 * hull.beam_m;
    let bow_freeboard_m = (rot_trim * (DVec3::new(0.0, hull.depth_m, -half_l) - pivot)).y;
    let stern_freeboard_m = (rot_trim * (DVec3::new(0.0, hull.depth_m, half_l) - pivot)).y;
    let corners = [
        DVec3::new(-half_b, hull.depth_m, -half_l),
        DVec3::new(half_b, hull.depth_m, -half_l),
        DVec3::new(-half_b, hull.depth_m, half_l),
        DVec3::new(half_b, hull.depth_m, half_l),
    ];
    let mut min_freeboard_m = freeboard_m;
    for c in corners {
        let h = (rot * (c - pivot)).y;
        if h < min_freeboard_m {
            min_freeboard_m = h;
        }
    }

    // Combined principal inertia tensor about combined_cg via parallel-axis theorem.
    let d0 = hull.lightship_cg_m - combined_cg;
    let mut combined_inertia = hull.lightship_inertia_kg_m2
        + hull.lightship_mass_kg
            * DVec3::new(d0.y * d0.y + d0.z * d0.z, d0.x * d0.x + d0.z * d0.z, d0.x * d0.x + d0.y * d0.y);

    for (comp, &vol_raw) in hull.compartments.iter().zip(compartment_volumes_m3.iter()) {
        let vol = vol_raw.min(comp.max_flood_volume_m3());
        let mass = rho * vol;
        if mass <= 0.0 {
            continue;
        }
        let b = comp.width_x();
        let h = comp.water_depth_m(vol);
        let l = comp.length_z();
        let i_own = (mass / 12.0) * DVec3::new(h * h + l * l, b * b + l * l, b * b + h * h);
        let di = comp.water_cg_local(vol) - combined_cg;
        let i_shift =
            mass * DVec3::new(di.y * di.y + di.z * di.z, di.x * di.x + di.z * di.z, di.x * di.x + di.y * di.y);
        combined_inertia += i_own + i_shift;
    }
    let added_inertia_kg_m2 = combined_inertia - hull.lightship_inertia_kg_m2;

    let intact_freeboard = hull.intact_freeboard_m().max(1e-6);
    let status = classify_status(
        freeboard_m,
        min_freeboard_m,
        intact_freeboard,
        gm_t_eff_m,
        heel_rad,
        trim_rad,
        capsizing,
        total_flood_mass,
    );

    Ok(StabilitySnapshot {
        total_flood_volume_m3: total_flood_vol,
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
        added_inertia_kg_m2,
        status,
    })
}

/// Evaluates stability directly from a [`VesselState`].
pub fn evaluate_vessel_stability(hull: &HullSpec, state: &VesselState) -> Result<StabilitySnapshot, FloodError> {
    evaluate_stability(hull, &state.compartment_volumes_m3)
}

/// Solves `0.5 * bm_t * t^3 + gm_t_eff * t - |tcg| = 0` for `t = tan(|heel|) in [0, tan(a_de)]`.
/// Returns `(heel_rad, capsizing)`.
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
        // Weather deck already submerged.
        return if h0 > 1e-9 || gm_t_eff < 0.0 { (sign * FRAC_PI_2, true) } else { (0.0, false) };
    }

    let t_de = libm::tan(deck_edge_rad);
    let cubic = |t: f64| 0.5 * bm_t * t * t * t + gm_t_eff * t - h0;

    if gm_t_eff > 0.0 {
        if h0 == 0.0 {
            return (0.0, false);
        }
        if cubic(t_de) < 0.0 {
            // Heeling arm exceeds maximum righting arm at deck-edge immersion -> capsize.
            let capsize_angle = (deck_edge_rad + POST_DECK_EDGE_VANISH_SPAN_RAD).min(FRAC_PI_2);
            return (sign * capsize_angle, true);
        }
        // Strictly monotone on [0, t_de]: deterministic bisection to full f64 precision.
        let mut lo = 0.0;
        let mut hi = t_de;
        for _ in 0..64 {
            let mid = 0.5 * (lo + hi);
            if cubic(mid) >= 0.0 {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        let t_star = 0.5 * (lo + hi);
        (sign * libm::atan(t_star), false)
    } else {
        // Negative or zero initial GM: check for stable angle of loll before deck-edge immersion.
        if bm_t <= 0.0 {
            let capsize_angle = (deck_edge_rad + POST_DECK_EDGE_VANISH_SPAN_RAD).min(FRAC_PI_2);
            return (sign * capsize_angle, true);
        }
        // Minimum of cubic occurs at t_min = sqrt(-2 * GM / (3 * BM)).
        let t_min = libm::sqrt((-2.0 * gm_t_eff) / (3.0 * bm_t));
        if t_de <= t_min || cubic(t_de) < 0.0 {
            let capsize_angle = (deck_edge_rad + POST_DECK_EDGE_VANISH_SPAN_RAD).min(FRAC_PI_2);
            return (sign * capsize_angle, true);
        }
        // Strictly increasing on [t_min, t_de].
        if h0 == 0.0 {
            let t_loll = libm::sqrt((-2.0 * gm_t_eff) / bm_t);
            return (sign * libm::atan(t_loll), false);
        }
        let mut lo = t_min;
        let mut hi = t_de;
        for _ in 0..64 {
            let mid = 0.5 * (lo + hi);
            if cubic(mid) >= 0.0 {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        let t_star = 0.5 * (lo + hi);
        (sign * libm::atan(t_star), false)
    }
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
    let abs_heel = libm::fabs(heel_rad);
    let abs_trim = libm::fabs(trim_rad);

    // 1. Foundered: deck completely submerged (mean freeboard <= 0) or rolled past 85 deg.
    if freeboard_m <= 0.0 || abs_heel >= 1.4835 {
        return VesselStatus::Foundered;
    }
    // 2. Capsizing: lost equilibrium righting arm.
    if capsizing {
        return VesselStatus::Capsizing;
    }
    // 3. Sinking: critically low reserve buoyancy (deck corner submerged or < 15% freeboard left).
    if min_freeboard_m <= 0.0 || freeboard_m < 0.15 * intact_freeboard_m {
        return VesselStatus::Sinking;
    }
    // 4. CriticalStability: low/negative GM (including angle of loll) or severe heel >= 20 deg.
    if gm_t_eff_m <= 0.15 || abs_heel >= 0.349_065_85 {
        return VesselStatus::CriticalStability;
    }
    // 5. Listing: noticeable heel/trim >= 2 deg or > 15% loss of intact freeboard.
    if abs_heel >= 0.034_906_585
        || abs_trim >= 0.034_906_585
        || (total_flood_mass_kg > 0.0 && freeboard_m < 0.85 * intact_freeboard_m)
    {
        return VesselStatus::Listing;
    }
    VesselStatus::Normal
}
