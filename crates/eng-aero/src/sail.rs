//! Multi-sail rig aerodynamics with 3D apparent wind, reefing, and upwind sail-on-sail blanketing.
//!
//! Right-handed Y-up (`+Y` up, `-Z` bow, `+X` starboard); wind vectors point where air moves *to*.

use std::f64::consts::{FRAC_PI_2, PI};

use eng_core::{DVec3, ForceAt, Motion, Pose};
use eng_env::Moment;
use serde::{Deserialize, Serialize};

use crate::error::{AeroError, check_pose_motion, check_positive, check_range, check_vec_finite};
use crate::polar::{FoilPolar, PolarSample};

/// ISA sea-level standard air density at 15 deg C and 101325 Pa, kg/m^3.
pub const AIR_DENSITY_ISA: f64 = 1.225;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindSample {
    pub velocity: DVec3,
    pub density: f64,
}

pub(crate) fn check_wind_sample(sample: WindSample) -> Result<(), AeroError> {
    check_vec_finite("wind: ", "velocity", sample.velocity)?;
    check_positive("wind: ", "density", sample.density, 20.0)
}

pub trait WindField {
    fn sample(&self, position: DVec3, size_m: f64) -> WindSample;
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UniformWind {
    pub velocity: DVec3,
    pub density: f64,
}

impl UniformWind {
    pub fn new(velocity: DVec3) -> Self {
        Self { velocity, density: AIR_DENSITY_ISA }
    }

    pub fn with_density(velocity: DVec3, density: f64) -> Result<Self, AeroError> {
        check_vec_finite("uniform wind: ", "velocity", velocity)?;
        check_positive("uniform wind: ", "density", density, 20.0)?;
        Ok(Self { velocity, density })
    }
}

impl WindField for UniformWind {
    #[inline]
    fn sample(&self, _position: DVec3, _size_m: f64) -> WindSample {
        WindSample { velocity: self.velocity, density: self.density }
    }
}

/// Adapter coupling `eng_env::Moment` to `eng-aero` with wind shear, gusts, and ISO 2533 air density.
#[derive(Clone, Copy, Debug)]
pub struct EnvWind<'a> {
    moment: &'a Moment<'a>,
    surface_y: f64,
    include_gusts: bool,
    fixed_density: Option<f64>,
}

impl<'a> EnvWind<'a> {
    pub fn new(moment: &'a Moment<'a>, surface_y: f64) -> Self {
        Self { moment, surface_y, include_gusts: true, fixed_density: None }
    }

    pub fn mean_only(mut self) -> Self {
        self.include_gusts = false;
        self
    }

    pub fn with_fixed_density(mut self, density: f64) -> Result<Self, AeroError> {
        check_positive("env wind: ", "density", density, 20.0)?;
        self.fixed_density = Some(density);
        Ok(self)
    }
}

/// ISO 2533 / USSA 1976 air density across troposphere (`0..11 km`) and isothermal stratosphere (`11..20+ km`).
pub(crate) fn isa_air_density(temperature_c: f64, height_m: f64) -> f64 {
    const R_EARTH: f64 = 6_356_766.0;
    const T0: f64 = 288.15;
    const LAPSE: f64 = 0.0065;
    const G0_OVER_R: f64 = 9.806_65 / 287.052_87;
    const H_TROP: f64 = 11_000.0;
    const EXP_TROP: f64 = G0_OVER_R / LAPSE;

    let z = if height_m.is_finite() { height_m.clamp(-2_000.0, 40_000.0) } else { 0.0 };
    let h = R_EARTH * z / (R_EARTH + z);
    let temp_k = if temperature_c.is_finite() { (temperature_c + 273.15).max(150.0) } else { T0 };

    let p_ratio = if h <= H_TROP {
        libm::pow((1.0 - LAPSE * h / T0).max(0.05), EXP_TROP)
    } else {
        let p_trop = libm::pow(1.0 - LAPSE * H_TROP / T0, EXP_TROP);
        p_trop * libm::exp(-G0_OVER_R * (h - H_TROP) / temp_k)
    };
    AIR_DENSITY_ISA * p_ratio * (T0 / temp_k)
}

impl WindField for EnvWind<'_> {
    fn sample(&self, position: DVec3, size_m: f64) -> WindSample {
        let height = position.y - self.surface_y;
        let velocity = if self.include_gusts {
            self.moment.wind(position, self.surface_y, size_m.max(0.0))
        } else {
            self.moment.mean_wind(height)
        };
        let density = self
            .fixed_density
            .unwrap_or_else(|| isa_air_density(self.moment.weather(position, self.surface_y).temperature_c, height));
        WindSample { velocity, density }
    }
}

impl WindField for Moment<'_> {
    fn sample(&self, position: DVec3, size_m: f64) -> WindSample {
        EnvWind::new(self, 0.0).sample(position, size_m)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SailSpec {
    pub name: String,
    pub area_m2: f64,
    pub hoist_m: f64,
    pub foot_position: DVec3,
    pub ce_height_fraction: f64,
    pub min_trim_rad: f64,
    pub max_trim_rad: f64,
    pub polar: FoilPolar,
}

impl SailSpec {
    pub fn validate(&self) -> Result<(), AeroError> {
        let ctx = format!("sail {:?}: ", self.name);
        check_positive(&ctx, "area_m2", self.area_m2, 10_000.0)?;
        check_positive(&ctx, "hoist_m", self.hoist_m, 200.0)?;
        check_vec_finite(&ctx, "foot_position", self.foot_position)?;
        check_range(&ctx, "ce_height_fraction", self.ce_height_fraction, 0.05, 0.95)?;
        check_range(&ctx, "min_trim_rad", self.min_trim_rad, 0.0, FRAC_PI_2)?;
        check_range(&ctx, "max_trim_rad", self.max_trim_rad, 0.0, FRAC_PI_2)?;
        if self.min_trim_rad > self.max_trim_rad {
            return Err(AeroError::InvalidConfig(format!(
                "{ctx}min_trim_rad ({}) must be <= max_trim_rad ({})",
                self.min_trim_rad, self.max_trim_rad
            )));
        }
        self.polar.validate()
    }

    #[inline]
    pub fn effective_area(&self, reef_factor: f64) -> f64 {
        self.area_m2 * reef_factor
    }

    #[inline]
    pub fn center_of_effort(&self, reef_factor: f64) -> DVec3 {
        DVec3::new(
            self.foot_position.x,
            self.foot_position.y + self.ce_height_fraction * self.hoist_m * reef_factor,
            self.foot_position.z,
        )
    }

    #[inline]
    pub fn characteristic_width(&self) -> f64 {
        self.area_m2 / self.hoist_m
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SailControl {
    pub trim_angle_rad: f64,
    pub reef_factor: f64,
}

impl Default for SailControl {
    fn default() -> Self {
        Self { trim_angle_rad: 0.0, reef_factor: 1.0 }
    }
}

impl SailControl {
    pub fn new(trim_angle_rad: f64, reef_factor: f64) -> Result<Self, AeroError> {
        let ctrl = Self { trim_angle_rad, reef_factor };
        ctrl.validate()?;
        Ok(ctrl)
    }

    pub fn validate(&self) -> Result<(), AeroError> {
        check_range("sail control: ", "trim_angle_rad", self.trim_angle_rad, -PI, PI)?;
        check_range("sail control: ", "reef_factor", self.reef_factor, 0.0, 1.0)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SailRig {
    pub name: String,
    pub sails: Vec<SailSpec>,
    pub blanketing_strength: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SailBreakdown {
    pub name: String,
    pub effective_area_m2: f64,
    pub center_of_effort_body: DVec3,
    pub apparent_wind_body: DVec3,
    pub alpha_rad: f64,
    pub polar: PolarSample,
    pub blanketing_factor: f64,
    pub force_body_n: DVec3,
    pub force_world_n: DVec3,
    pub torque_body_nm: DVec3,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RigForces {
    pub force_world_n: DVec3,
    pub torque_world_nm: DVec3,
    pub force_body_n: DVec3,
    pub torque_body_nm: DVec3,
    pub driving_force_n: f64,
    pub heeling_force_n: f64,
    pub heeling_moment_nm: f64,
    pub weather_helm_torque_nm: f64,
    pub sails: Vec<SailBreakdown>,
}

impl RigForces {
    pub fn to_forces_at(&self, pose: Pose) -> Vec<ForceAt> {
        self.sails
            .iter()
            .map(|s| ForceAt { force: s.force_world_n, point: pose.point_to_world(s.center_of_effort_body) })
            .collect()
    }
}

struct SailKinematics {
    eff_area: f64,
    ce_body: DVec3,
    ce_world: DVec3,
    v_app_world: DVec3,
    v_app_body: DVec3,
    air_density: f64,
    alpha_rad: f64,
    v_plane_sq: f64,
    drag_dir_body: DVec3,
    lift_dir_body: DVec3,
    polar: PolarSample,
}

impl SailRig {
    pub fn from_ron(text: &str) -> Result<Self, AeroError> {
        let rig: Self = ron::from_str(text).map_err(|e| AeroError::RonParse(e.to_string()))?;
        rig.validate()?;
        Ok(rig)
    }

    pub fn to_ron(&self) -> Result<String, AeroError> {
        self.validate()?;
        ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())
            .map_err(|e| AeroError::RonParse(e.to_string()))
    }

    pub fn validate(&self) -> Result<(), AeroError> {
        if self.sails.is_empty() {
            return Err(AeroError::InvalidConfig("sail rig must contain at least one sail".into()));
        }
        check_range("sail rig: ", "blanketing_strength", self.blanketing_strength, 0.0, 1.0)?;
        for sail in &self.sails {
            sail.validate()?;
        }
        Ok(())
    }

    pub fn total_area_m2(&self) -> f64 {
        self.sails.iter().map(|s| s.area_m2).sum()
    }

    pub fn evaluate(
        &self,
        pose: Pose,
        motion: Motion,
        wind: &dyn WindField,
        controls: &[SailControl],
    ) -> Result<RigForces, AeroError> {
        check_pose_motion(pose, motion)?;
        if controls.len() != self.sails.len() {
            return Err(AeroError::InvalidConfig(format!(
                "expected {} sail controls, got {}",
                self.sails.len(),
                controls.len()
            )));
        }
        for ctrl in controls {
            ctrl.validate()?;
        }

        let rot_inv = pose.rotation.inverse();
        let mut kin = Vec::with_capacity(self.sails.len());
        for (sail, ctrl) in self.sails.iter().zip(controls) {
            let eff_area = sail.effective_area(ctrl.reef_factor);
            let ce_body = sail.center_of_effort(ctrl.reef_factor);
            let ce_world = pose.point_to_world(ce_body);
            let sample = wind.sample(ce_world, sail.characteristic_width() * libm::sqrt(ctrl.reef_factor.max(0.05)));
            check_wind_sample(sample)?;

            let v_app_world = sample.velocity - motion.at(ce_world, pose.position);
            let v_app_body = rot_inv * v_app_world;
            let (alpha_rad, v_plane_sq, drag_dir_body, lift_dir_body, polar) =
                evaluate_sail_section(sail, ctrl.trim_angle_rad, v_app_body);

            kin.push(SailKinematics {
                eff_area,
                ce_body,
                ce_world,
                v_app_world,
                v_app_body,
                air_density: sample.density,
                alpha_rad,
                v_plane_sq,
                drag_dir_body,
                lift_dir_body,
                polar,
            });
        }

        let (mut total_f, mut total_t) = (DVec3::ZERO, DVec3::ZERO);
        let mut breakdown = Vec::with_capacity(self.sails.len());
        for (i, (sail, ki)) in self.sails.iter().zip(&kin).enumerate() {
            let blanketing = compute_blanketing_factor(i, &kin, self.blanketing_strength);
            let q = 0.5 * ki.air_density * ki.v_plane_sq * blanketing;
            let force_body = if ki.eff_area > 0.0 && ki.v_plane_sq > 1e-12 {
                ki.lift_dir_body * (q * ki.eff_area * ki.polar.cl) + ki.drag_dir_body * (q * ki.eff_area * ki.polar.cd)
            } else {
                DVec3::ZERO
            };
            let force_world = pose.rotation * force_body;
            let torque_body = ki.ce_body.cross(force_body);
            total_f += force_body;
            total_t += torque_body;
            breakdown.push(SailBreakdown {
                name: sail.name.clone(),
                effective_area_m2: ki.eff_area,
                center_of_effort_body: ki.ce_body,
                apparent_wind_body: ki.v_app_body,
                alpha_rad: ki.alpha_rad,
                polar: ki.polar,
                blanketing_factor: blanketing,
                force_body_n: force_body,
                force_world_n: force_world,
                torque_body_nm: torque_body,
            });
        }

        Ok(RigForces {
            force_world_n: pose.rotation * total_f,
            torque_world_nm: pose.rotation * total_t,
            force_body_n: total_f,
            torque_body_nm: total_t,
            driving_force_n: -total_f.z,
            heeling_force_n: total_f.x,
            heeling_moment_nm: -total_t.z,
            weather_helm_torque_nm: total_t.y,
            sails: breakdown,
        })
    }

    pub fn auto_trim(&self, v_app_body: DVec3, reef_factor: f64) -> Vec<SailControl> {
        let rf = if reef_factor.is_finite() { reef_factor.clamp(0.0, 1.0) } else { 0.0 };
        if !v_app_body.is_finite() {
            return self
                .sails
                .iter()
                .map(|s| SailControl { trim_angle_rad: s.min_trim_rad.clamp(-PI, PI), reef_factor: rf })
                .collect();
        }
        let sign = if v_app_body.x >= 0.0 { 1.0 } else { -1.0 };
        const STEPS: usize = 24;
        const PHI_INV: f64 = 0.618_033_988_749_894_9;

        self.sails
            .iter()
            .map(|sail| {
                let (lo, hi) = (sail.min_trim_rad, sail.max_trim_rad);
                let (mut best_mag, mut best_drive) = (lo, f64::NEG_INFINITY);
                for k in 0..=STEPS {
                    let mag = lo + (hi - lo) * (k as f64 / STEPS as f64);
                    let drive = sail_driving_coeff(sail, sign * mag, v_app_body);
                    if drive > best_drive {
                        best_drive = drive;
                        best_mag = mag;
                    }
                }
                let step = (hi - lo) / STEPS as f64;
                let (mut a, mut b) = ((best_mag - step).max(lo), (best_mag + step).min(hi));
                for _ in 0..10 {
                    let (c, d) = (b - PHI_INV * (b - a), a + PHI_INV * (b - a));
                    if sail_driving_coeff(sail, sign * c, v_app_body) < sail_driving_coeff(sail, sign * d, v_app_body) {
                        a = c;
                    } else {
                        b = d;
                    }
                }
                SailControl { trim_angle_rad: (sign * 0.5 * (a + b)).clamp(-PI, PI), reef_factor: rf }
            })
            .collect()
    }

    pub fn square_rigged_vessel() -> Self {
        let (sq, jib, gaff) = (FoilPolar::square_sail(), FoilPolar::fore_and_aft_jib(), FoilPolar::gaff_mainsail());
        Self {
            name: "Square-Rigged Vessel".into(),
            blanketing_strength: 0.65,
            sails: vec![
                mk_sail("Jib", 45.0, 12.0, DVec3::new(0.0, 4.5, -15.5), 0.36, 5.0, 75.0, jib),
                mk_sail("Fore Course", 75.0, 7.5, DVec3::new(0.0, 4.2, -7.5), 0.50, 35.0, 90.0, sq.clone()),
                mk_sail("Fore Topsail", 65.0, 8.0, DVec3::new(0.0, 12.2, -7.5), 0.50, 35.0, 90.0, sq.clone()),
                mk_sail("Main Course", 85.0, 8.0, DVec3::new(0.0, 4.4, 2.5), 0.50, 35.0, 90.0, sq.clone()),
                mk_sail("Main Topsail", 70.0, 8.5, DVec3::new(0.0, 13.0, 2.5), 0.50, 35.0, 90.0, sq),
                mk_sail("Gaff Spanker", 50.0, 9.0, DVec3::new(0.0, 4.0, 10.5), 0.44, 0.0, 82.0, gaff),
            ],
        }
    }

    pub fn fore_and_aft_sloop() -> Self {
        Self {
            name: "Fore-and-Aft Sloop".into(),
            blanketing_strength: 0.50,
            sails: vec![
                mk_sail(
                    "Headsail Jib",
                    35.0,
                    12.5,
                    DVec3::new(0.0, 1.5, -4.2),
                    0.35,
                    4.0,
                    80.0,
                    FoilPolar::fore_and_aft_jib(),
                ),
                mk_sail("Mainsail", 50.0, 13.5, DVec3::new(0.0, 1.8, 0.8), 0.42, 0.0, 85.0, FoilPolar::gaff_mainsail()),
            ],
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn mk_sail(
    name: &str,
    area_m2: f64,
    hoist_m: f64,
    foot_position: DVec3,
    ce_height_fraction: f64,
    min_deg: f64,
    max_deg: f64,
    polar: FoilPolar,
) -> SailSpec {
    SailSpec {
        name: name.into(),
        area_m2,
        hoist_m,
        foot_position,
        ce_height_fraction,
        min_trim_rad: min_deg.to_radians(),
        max_trim_rad: max_deg.to_radians(),
        polar,
    }
}

fn evaluate_sail_section(
    sail: &SailSpec,
    trim_angle_rad: f64,
    v_app_body: DVec3,
) -> (f64, f64, DVec3, DVec3, PolarSample) {
    let (sin_t, cos_t) = libm::sincos(trim_angle_rad);
    let v_chord = v_app_body.x * sin_t + v_app_body.z * cos_t;
    let v_normal = v_app_body.x * cos_t - v_app_body.z * sin_t;
    let v_plane_sq = v_chord * v_chord + v_normal * v_normal;
    if v_plane_sq <= 1e-12 {
        return (0.0, 0.0, DVec3::ZERO, DVec3::ZERO, PolarSample { cl: 0.0, cd: 0.0, cm: 0.0, stall_factor: 0.0 });
    }
    let alpha = libm::atan2(v_normal, v_chord);
    let inv_v = 1.0 / libm::sqrt(v_plane_sq);
    let drag_dir = DVec3::new(v_app_body.x * inv_v, 0.0, v_app_body.z * inv_v);
    let lift_dir = DVec3::new(drag_dir.z, 0.0, -drag_dir.x);
    (alpha, v_plane_sq, drag_dir, lift_dir, sail.polar.evaluate(alpha))
}

fn sail_driving_coeff(sail: &SailSpec, trim_angle_rad: f64, v_app_body: DVec3) -> f64 {
    let (_, v_plane_sq, drag_dir, lift_dir, polar) = evaluate_sail_section(sail, trim_angle_rad, v_app_body);
    if v_plane_sq <= 1e-12 { 0.0 } else { -(lift_dir.z * polar.cl + drag_dir.z * polar.cd) }
}

fn compute_blanketing_factor(target_idx: usize, kin: &[SailKinematics], blanketing_strength: f64) -> f64 {
    let target = &kin[target_idx];
    if blanketing_strength <= 0.0 || target.eff_area <= 0.0 {
        return 1.0;
    }
    let mut q_mult = 1.0;
    for (j, up) in kin.iter().enumerate() {
        let w_sq = up.v_app_world.length_squared();
        if j == target_idx || up.eff_area <= 0.0 || w_sq <= 1e-12 {
            continue;
        }
        let w_hat = up.v_app_world / libm::sqrt(w_sq);
        let disp = target.ce_world - up.ce_world;
        let x_down = disp.dot(w_hat);
        if x_down <= 0.0 {
            continue;
        }
        let r0 = libm::sqrt(up.eff_area / PI);
        let r_wake = r0 + 0.20 * x_down;
        let ratio_sq = (disp - w_hat * x_down).length_squared() / (r_wake * r_wake);
        if ratio_sq > 6.25 {
            continue;
        }
        let sin_a = libm::sin(up.alpha_rad);
        let deficit = (blanketing_strength * (0.35 + 0.65 * sin_a * sin_a) / (1.0 + x_down / (6.0 * r0))
            * libm::exp(-2.0 * ratio_sq))
        .clamp(0.0, 0.85);
        q_mult *= 1.0 - deficit;
    }
    q_mult.clamp(0.15, 1.0)
}
