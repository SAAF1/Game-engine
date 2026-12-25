//! Multi-sail ship rig aerodynamics with 3D apparent wind, reefing, and sail-on-sail blanketing.
//!
//! Coordinate convention (matching `eng-core`):
//! - Right-handed, `+Y` up, `-Z` forward (bow), `+X` starboard.
//! - Ship `Pose` transforms body space to world space; `Motion` gives linear and angular velocity in world space.
//! - Wind velocity vectors point in the direction the air moves *to* (matching `eng-env::Moment::wind`).

use std::f64::consts::{FRAC_PI_2, PI};

use eng_core::{DVec3, ForceAt, Motion, Pose};
use eng_env::Moment;
use serde::{Deserialize, Serialize};

use crate::error::{AeroError, check_positive, check_range, check_vec_finite};
use crate::polar::{FoilPolar, PolarSample};

/// ISA sea-level standard air density at 15 deg C and 101325 Pa, kg/m^3.
pub const AIR_DENSITY_ISA: f64 = 1.225;

/// Sampled local air velocity and density at a point in world space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindSample {
    /// Air velocity in world space (direction air moves *to*), m/s.
    pub velocity: DVec3,
    /// Local air density, kg/m^3.
    pub density: f64,
}

/// Source of atmospheric wind velocity and air density for aerodynamic evaluation.
pub trait WindField {
    /// Samples wind velocity and air density at world `position`, averaged over a surface of
    /// characteristic width `size_m` (used by `eng-env` to filter out sub-surface turbulence eddies).
    fn sample(&self, position: DVec3, size_m: f64) -> WindSample;
}

/// Spatially uniform, steady wind field for analytical verification, VPP polars, and controlled tests.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UniformWind {
    /// Air velocity in world space (direction air moves *to*), m/s.
    pub velocity: DVec3,
    /// Air density, kg/m^3.
    pub density: f64,
}

impl UniformWind {
    /// Creates a uniform wind with standard ISA sea-level air density (`1.225 kg/m^3`).
    pub fn new(velocity: DVec3) -> Self {
        Self { velocity, density: AIR_DENSITY_ISA }
    }

    /// Creates a uniform wind with explicit air density.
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

/// Adapter coupling `eng_env::Moment` directly to `eng-aero` solvers with height shear, gusts,
/// and ISA/temperature-adjusted air density.
#[derive(Clone, Copy, Debug)]
pub struct EnvWind<'a> {
    moment: &'a Moment<'a>,
    surface_y: f64,
    include_gusts: bool,
    fixed_density: Option<f64>,
}

impl<'a> EnvWind<'a> {
    /// Creates an atmospheric wind field over `surface_y` (calm sea height or local ground elevation, m)
    /// with turbulent gusts and temperature/altitude-adjusted ISA air density enabled.
    pub fn new(moment: &'a Moment<'a>, surface_y: f64) -> Self {
        Self { moment, surface_y, include_gusts: true, fixed_density: None }
    }

    /// Uses only the height-sheared mean wind profile (`Moment::mean_wind`), omitting turbulent gusts.
    pub fn mean_only(mut self) -> Self {
        self.include_gusts = false;
        self
    }

    /// Overrides the computed ISA air density with a constant value, kg/m^3.
    pub fn with_fixed_density(mut self, density: f64) -> Result<Self, AeroError> {
        check_positive("env wind: ", "density", density, 20.0)?;
        self.fixed_density = Some(density);
        Ok(self)
    }
}

/// Computes ISA tropospheric air density adjusted for local temperature (`temperature_c`) and height (`height_m`).
pub(crate) fn isa_air_density(temperature_c: f64, height_m: f64) -> f64 {
    let h = height_m.clamp(0.0, 11_000.0);
    let p_ratio = libm::pow((1.0 - 0.0065 * h / 288.15).max(0.1), 5.255_876);
    let temp_k = (temperature_c + 273.15).max(180.0);
    AIR_DENSITY_ISA * p_ratio * (288.15 / temp_k)
}

impl WindField for EnvWind<'_> {
    fn sample(&self, position: DVec3, size_m: f64) -> WindSample {
        let height = position.y - self.surface_y;
        let velocity = if self.include_gusts {
            self.moment.wind(position, self.surface_y, size_m.max(0.0))
        } else {
            self.moment.mean_wind(height)
        };
        let density = match self.fixed_density {
            Some(rho) => rho,
            None => {
                let weather = self.moment.weather(position, self.surface_y);
                isa_air_density(weather.temperature_c, height)
            }
        };
        WindSample { velocity, density }
    }
}

impl WindField for Moment<'_> {
    fn sample(&self, position: DVec3, size_m: f64) -> WindSample {
        EnvWind::new(self, 0.0).sample(position, size_m)
    }
}

/// Specification of one sail on a ship rig, in ship body coordinates (`-Z` bow, `+X` starboard, `+Y` up).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SailSpec {
    /// Human-readable sail name (e.g. `"Fore Topsail"`, `"Mainsail"`).
    pub name: String,
    /// Full unreefed sail area, m^2.
    pub area_m2: f64,
    /// Full unreefed vertical hoist height, m.
    pub hoist_m: f64,
    /// Body-space position of the sail's foot (bottom center), m.
    pub foot_position: DVec3,
    /// Vertical center-of-effort height as a fraction of effective hoist (`0.5` for rectangular, `~0.33` for triangular).
    pub ce_height_fraction: f64,
    /// Minimum trim angle magnitude from ship centerline, radians (`0.0` for fore-and-aft, `~0.61` (35 deg) for square sail).
    pub min_trim_rad: f64,
    /// Maximum trim angle magnitude from ship centerline, radians (`~1.48` (85 deg) for fore-and-aft, `pi/2` for square sail).
    pub max_trim_rad: f64,
    /// Aerodynamic foil polar curve for this sail.
    pub polar: FoilPolar,
}

impl SailSpec {
    /// Validates sail geometry, trim limits, and polar parameters.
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

    /// Effective sail area scaled by `reef_factor` (`1.0` = full sail, `0.0` = furled), m^2.
    #[inline]
    pub fn effective_area(&self, reef_factor: f64) -> f64 {
        self.area_m2 * reef_factor
    }

    /// Effective body-space center of effort for the given `reef_factor` (`1.0` = full, `0.0` = furled).
    /// Reefing lowers the vertical center of effort toward `foot_position.y`.
    #[inline]
    pub fn center_of_effort(&self, reef_factor: f64) -> DVec3 {
        DVec3::new(
            self.foot_position.x,
            self.foot_position.y + self.ce_height_fraction * self.hoist_m * reef_factor,
            self.foot_position.z,
        )
    }

    /// Characteristic width (mean chord) used for turbulent gust spatial averaging, m.
    #[inline]
    pub fn characteristic_width(&self) -> f64 {
        self.area_m2 / self.hoist_m
    }
}

/// Per-sail runtime control settings.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SailControl {
    /// Sail trim / yard brace angle in radians about body `+Y`.
    /// `0` = fore-and-aft along ship centerline (luff `-Z`, leech `+Z`);
    /// `+theta` swings the trailing edge to starboard (`+X`);
    /// `+/- pi/2` braces a square sail athwartships (square across the beam).
    pub trim_angle_rad: f64,
    /// Reefing / hoist factor in `[0.0, 1.0]`: `1.0` = full unreefed sail, `0.5` = half area & lowered CE, `0.0` = furled.
    pub reef_factor: f64,
}

impl Default for SailControl {
    fn default() -> Self {
        Self { trim_angle_rad: 0.0, reef_factor: 1.0 }
    }
}

impl SailControl {
    /// Creates a new `SailControl` and validates its range.
    pub fn new(trim_angle_rad: f64, reef_factor: f64) -> Result<Self, AeroError> {
        let ctrl = Self { trim_angle_rad, reef_factor };
        ctrl.validate()?;
        Ok(ctrl)
    }

    /// Validates that `trim_angle_rad` is finite in `[-pi, pi]` and `reef_factor` is in `[0.0, 1.0]`.
    pub fn validate(&self) -> Result<(), AeroError> {
        check_range("sail control: ", "trim_angle_rad", self.trim_angle_rad, -PI, PI)?;
        check_range("sail control: ", "reef_factor", self.reef_factor, 0.0, 1.0)?;
        Ok(())
    }
}

/// Complete multi-sail rig configuration for a ship.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SailRig {
    /// Rig identifier (e.g. `"18th-Century Brig"`).
    pub name: String,
    /// Sails mounted on this rig, evaluated deterministically in slice order.
    pub sails: Vec<SailSpec>,
    /// Aerodynamic blanketing / wind-shadow strength in `[0.0, 1.0]` (`0.0` disables sail-on-sail interference;
    /// `0.65` gives realistic multi-mast wake deficit on dead runs).
    pub blanketing_strength: f64,
}

/// Per-sail aerodynamic evaluation output.
#[derive(Clone, Debug, PartialEq)]
pub struct SailBreakdown {
    pub name: String,
    pub effective_area_m2: f64,
    pub center_of_effort_body: DVec3,
    pub apparent_wind_body: DVec3,
    pub alpha_rad: f64,
    pub polar: PolarSample,
    /// Dynamic pressure multiplier from upwind sail blanketing, in `(0.0, 1.0]` (`1.0` = clean undisturbed air).
    pub blanketing_factor: f64,
    /// Aerodynamic force in ship body coordinates, N.
    pub force_body_n: DVec3,
    /// Aerodynamic force in world coordinates, N.
    pub force_world_n: DVec3,
    /// Aerodynamic torque about ship reference origin in body coordinates, N*m.
    pub torque_body_nm: DVec3,
}

/// Aggregated forces, moments, and per-sail telemetry from evaluating a [`SailRig`].
#[derive(Clone, Debug, PartialEq)]
pub struct RigForces {
    /// Total aerodynamic force in world space, N.
    pub force_world_n: DVec3,
    /// Total aerodynamic torque about ship reference origin in world space, N*m.
    pub torque_world_nm: DVec3,
    /// Total aerodynamic force in ship body space (`-Z` bow, `+X` starboard, `+Y` up), N.
    pub force_body_n: DVec3,
    /// Total aerodynamic torque about ship reference origin in ship body space, N*m.
    pub torque_body_nm: DVec3,
    /// Forward driving thrust along ship bow (`-force_body_n.z`), N.
    pub driving_force_n: f64,
    /// Lateral force pushing toward starboard (`+force_body_n.x`), N.
    pub heeling_force_n: f64,
    /// Heeling moment about ship forward axis (`-torque_body_nm.z`), N*m (positive = heels starboard rail down).
    pub heeling_moment_nm: f64,
    /// Yawing torque about ship up axis (`torque_body_nm.y`), N*m (positive = turns bow toward port `-X`).
    pub weather_helm_torque_nm: f64,
    /// Per-sail detailed breakdown.
    pub sails: Vec<SailBreakdown>,
}

impl RigForces {
    /// Converts per-sail aerodynamic forces into world-space [`ForceAt`] entries for rigid-body application.
    pub fn to_forces_at(&self, pose: Pose) -> Vec<ForceAt> {
        self.sails
            .iter()
            .map(|s| ForceAt { force: s.force_world_n, point: pose.point_to_world(s.center_of_effort_body) })
            .collect()
    }
}

/// Internal per-sail kinematics snapshot computed in pass 1 before blanketing pass 2.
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
    /// Reads and validates a `SailRig` from RON text.
    pub fn from_ron(text: &str) -> Result<Self, AeroError> {
        let rig: Self = ron::from_str(text).map_err(|e| AeroError::RonParse(e.to_string()))?;
        rig.validate()?;
        Ok(rig)
    }

    /// Serializes this `SailRig` to pretty RON text.
    pub fn to_ron(&self) -> Result<String, AeroError> {
        self.validate()?;
        ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())
            .map_err(|e| AeroError::RonParse(e.to_string()))
    }

    /// Validates the rig and every sail in it.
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

    /// Total unreefed sail area across all sails, m^2.
    pub fn total_area_m2(&self) -> f64 {
        self.sails.iter().map(|s| s.area_m2).sum()
    }

    /// Evaluates aerodynamic forces and torques for every sail on the rig, including 3D apparent wind
    /// (`v_app = v_wind - (v_ship + omega x r_cp)`), reefing, and upwind sail-on-sail blanketing.
    pub fn evaluate(
        &self,
        pose: Pose,
        motion: Motion,
        wind: &dyn WindField,
        controls: &[SailControl],
    ) -> Result<RigForces, AeroError> {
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
        let n = self.sails.len();
        let mut kin = Vec::with_capacity(n);

        // Pass 1: per-sail apparent wind, angle of attack, and undisturbed foil polar sample.
        for (sail, ctrl) in self.sails.iter().zip(controls.iter()) {
            let eff_area = sail.effective_area(ctrl.reef_factor);
            let ce_body = sail.center_of_effort(ctrl.reef_factor);
            let ce_world = pose.point_to_world(ce_body);
            let size_m = sail.characteristic_width() * libm::sqrt(ctrl.reef_factor.max(0.05));
            let sample = wind.sample(ce_world, size_m);

            let v_point_world = motion.at(ce_world, pose.position);
            let v_app_world = sample.velocity - v_point_world;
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

        // Pass 2: sail-on-sail aerodynamic blanketing (upwind wake cone reduces downwind dynamic pressure)
        // and final force/torque aggregation.
        let mut total_force_body = DVec3::ZERO;
        let mut total_torque_body = DVec3::ZERO;
        let mut breakdown = Vec::with_capacity(n);

        for (i, (sail, ki)) in self.sails.iter().zip(kin.iter()).enumerate() {
            let blanketing = compute_blanketing_factor(i, &kin, self.blanketing_strength);
            let q = 0.5 * ki.air_density * ki.v_plane_sq * blanketing;
            let force_body = if ki.eff_area > 0.0 && ki.v_plane_sq > 1e-12 {
                let lift = ki.lift_dir_body * (q * ki.eff_area * ki.polar.cl);
                let drag = ki.drag_dir_body * (q * ki.eff_area * ki.polar.cd);
                lift + drag
            } else {
                DVec3::ZERO
            };
            let force_world = pose.rotation * force_body;
            let torque_body = ki.ce_body.cross(force_body);

            total_force_body += force_body;
            total_torque_body += torque_body;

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

        let force_world_n = pose.rotation * total_force_body;
        let torque_world_nm = pose.rotation * total_torque_body;

        Ok(RigForces {
            force_world_n,
            torque_world_nm,
            force_body_n: total_force_body,
            torque_body_nm: total_torque_body,
            driving_force_n: -total_force_body.z,
            heeling_force_n: total_force_body.x,
            heeling_moment_nm: -total_torque_body.z,
            weather_helm_torque_nm: total_torque_body.y,
            sails: breakdown,
        })
    }

    /// Computes optimal forward-driving trim angles for each sail given the current apparent wind in body space,
    /// respecting each sail's `[min_trim_rad, max_trim_rad]` mechanical brace/sheet limits.
    pub fn auto_trim(&self, v_app_body: DVec3, reef_factor: f64) -> Vec<SailControl> {
        let rf = reef_factor.clamp(0.0, 1.0);
        // Wind side: +1 if wind blows toward starboard (+X, coming from port), -1 if toward port.
        let sign = if v_app_body.x >= 0.0 { 1.0 } else { -1.0 };

        self.sails
            .iter()
            .map(|sail| {
                let lo = sail.min_trim_rad;
                let hi = sail.max_trim_rad;
                let mut best_mag = lo;
                let mut best_drive = f64::NEG_INFINITY;

                // Coarse deterministic grid search over the legal brace/sheet range.
                const STEPS: usize = 24;
                for k in 0..=STEPS {
                    let t = k as f64 / STEPS as f64;
                    let mag = lo + (hi - lo) * t;
                    let drive = sail_driving_coeff(sail, sign * mag, v_app_body);
                    if drive > best_drive {
                        best_drive = drive;
                        best_mag = mag;
                    }
                }

                // Local golden-section refinement around the best coarse grid point.
                let step = (hi - lo) / STEPS as f64;
                let mut a = (best_mag - step).max(lo);
                let mut b = (best_mag + step).min(hi);
                const PHI_INV: f64 = 0.618_033_988_749_894_9;
                for _ in 0..10 {
                    let c = b - PHI_INV * (b - a);
                    let d = a + PHI_INV * (b - a);
                    let fc = sail_driving_coeff(sail, sign * c, v_app_body);
                    let fd = sail_driving_coeff(sail, sign * d, v_app_body);
                    if fc < fd {
                        a = c;
                    } else {
                        b = d;
                    }
                }
                let optimal_mag = 0.5 * (a + b);
                SailControl { trim_angle_rad: sign * optimal_mag, reef_factor: rf }
            })
            .collect()
    }

    // ---- Built-in validated ship rig presets ----

    /// Classic two-masted 18th-century square-rigged brig (~390 m^2 working sail area, 28 m LWL).
    /// Includes jib, fore course, fore topsail, main course, main topsail, and gaff spanker.
    pub fn square_rigged_brig() -> Self {
        let sq = FoilPolar::square_sail();
        let jib = FoilPolar::fore_and_aft_jib();
        let gaff = FoilPolar::gaff_mainsail();

        Self {
            name: "18th-Century Square-Rigged Brig".into(),
            blanketing_strength: 0.65,
            sails: vec![
                SailSpec {
                    name: "Jib".into(),
                    area_m2: 45.0,
                    hoist_m: 12.0,
                    foot_position: DVec3::new(0.0, 4.5, -15.5),
                    ce_height_fraction: 0.36,
                    min_trim_rad: 5.0_f64.to_radians(),
                    max_trim_rad: 75.0_f64.to_radians(),
                    polar: jib,
                },
                SailSpec {
                    name: "Fore Course".into(),
                    area_m2: 75.0,
                    hoist_m: 7.5,
                    foot_position: DVec3::new(0.0, 4.2, -7.5),
                    ce_height_fraction: 0.50,
                    min_trim_rad: 35.0_f64.to_radians(),
                    max_trim_rad: FRAC_PI_2,
                    polar: sq.clone(),
                },
                SailSpec {
                    name: "Fore Topsail".into(),
                    area_m2: 65.0,
                    hoist_m: 8.0,
                    foot_position: DVec3::new(0.0, 12.2, -7.5),
                    ce_height_fraction: 0.50,
                    min_trim_rad: 35.0_f64.to_radians(),
                    max_trim_rad: FRAC_PI_2,
                    polar: sq.clone(),
                },
                SailSpec {
                    name: "Main Course".into(),
                    area_m2: 85.0,
                    hoist_m: 8.0,
                    foot_position: DVec3::new(0.0, 4.4, 2.5),
                    ce_height_fraction: 0.50,
                    min_trim_rad: 35.0_f64.to_radians(),
                    max_trim_rad: FRAC_PI_2,
                    polar: sq.clone(),
                },
                SailSpec {
                    name: "Main Topsail".into(),
                    area_m2: 70.0,
                    hoist_m: 8.5,
                    foot_position: DVec3::new(0.0, 13.0, 2.5),
                    ce_height_fraction: 0.50,
                    min_trim_rad: 35.0_f64.to_radians(),
                    max_trim_rad: FRAC_PI_2,
                    polar: sq,
                },
                SailSpec {
                    name: "Gaff Spanker".into(),
                    area_m2: 50.0,
                    hoist_m: 9.0,
                    foot_position: DVec3::new(0.0, 4.0, 10.5),
                    ce_height_fraction: 0.44,
                    min_trim_rad: 0.0,
                    max_trim_rad: 82.0_f64.to_radians(),
                    polar: gaff,
                },
            ],
        }
    }

    /// Modern fore-and-aft sloop rig (~85 m^2 sail area, 12 m LWL): jib + gaff/bermuda mainsail.
    pub fn fore_and_aft_sloop() -> Self {
        Self {
            name: "Fore-and-Aft Sloop".into(),
            blanketing_strength: 0.50,
            sails: vec![
                SailSpec {
                    name: "Headsail Jib".into(),
                    area_m2: 35.0,
                    hoist_m: 12.5,
                    foot_position: DVec3::new(0.0, 1.5, -4.2),
                    ce_height_fraction: 0.35,
                    min_trim_rad: 4.0_f64.to_radians(),
                    max_trim_rad: 80.0_f64.to_radians(),
                    polar: FoilPolar::fore_and_aft_jib(),
                },
                SailSpec {
                    name: "Mainsail".into(),
                    area_m2: 50.0,
                    hoist_m: 13.5,
                    foot_position: DVec3::new(0.0, 1.8, 0.8),
                    ce_height_fraction: 0.42,
                    min_trim_rad: 0.0,
                    max_trim_rad: 85.0_f64.to_radians(),
                    polar: FoilPolar::gaff_mainsail(),
                },
            ],
        }
    }
}

/// Evaluates a single sail's 2D airfoil section in the ship body horizontal plane (`+Y` span axis).
fn evaluate_sail_section(
    sail: &SailSpec,
    trim_angle_rad: f64,
    v_app_body: DVec3,
) -> (f64, f64, DVec3, DVec3, PolarSample) {
    let (sin_t, cos_t) = libm::sincos(trim_angle_rad);
    // Chord points from leading edge (luff) to trailing edge (leech): +Z at trim=0, +X at trim=+pi/2.
    let chord_dir = DVec3::new(sin_t, 0.0, cos_t);
    // Normal = up (+Y) x chord_dir = (cos_t, 0, -sin_t): points starboard (+X) at trim=0.
    let normal_dir = DVec3::new(cos_t, 0.0, -sin_t);

    let v_chord = v_app_body.dot(chord_dir);
    let v_normal = v_app_body.dot(normal_dir);
    let v_plane_sq = v_chord * v_chord + v_normal * v_normal;

    if v_plane_sq <= 1e-12 {
        let zero = PolarSample { cl: 0.0, cd: 0.0, cm: 0.0, stall_factor: 0.0 };
        return (0.0, 0.0, DVec3::ZERO, DVec3::ZERO, zero);
    }

    let alpha_rad = libm::atan2(v_normal, v_chord);
    let polar = sail.polar.evaluate(alpha_rad);

    let inv_v = 1.0 / libm::sqrt(v_plane_sq);
    // In-plane apparent wind direction (drag acts along this vector).
    let v_plane = DVec3::new(v_app_body.x, 0.0, v_app_body.z);
    let drag_dir = v_plane * inv_v;
    // Lift direction = span (+Y) x drag_dir = (drag_dir.z, 0, -drag_dir.x).
    // For wind from port-ahead (drag_dir = (+, 0, +)), positive Cl pushes starboard-forward (+, 0, -).
    let lift_dir = DVec3::new(drag_dir.z, 0.0, -drag_dir.x);

    (alpha_rad, v_plane_sq, drag_dir, lift_dir, polar)
}

/// Dimensionless driving force component (`-f_z / (q * A)`) for trim optimization.
fn sail_driving_coeff(sail: &SailSpec, trim_angle_rad: f64, v_app_body: DVec3) -> f64 {
    let (_, v_plane_sq, drag_dir, lift_dir, polar) = evaluate_sail_section(sail, trim_angle_rad, v_app_body);
    if v_plane_sq <= 1e-12 {
        return 0.0;
    }
    -(lift_dir.z * polar.cl + drag_dir.z * polar.cd)
}

/// Computes the dynamic-pressure multiplier in `[0.15, 1.0]` for sail `target_idx` caused by all
/// upwind sails whose turbulent wake cones intersect `target_idx`'s center of effort.
fn compute_blanketing_factor(target_idx: usize, kin: &[SailKinematics], blanketing_strength: f64) -> f64 {
    if blanketing_strength <= 0.0 {
        return 1.0;
    }
    let target = &kin[target_idx];
    if target.eff_area <= 0.0 {
        return 1.0;
    }

    let mut q_mult = 1.0;
    for (j, upwind) in kin.iter().enumerate() {
        if j == target_idx || upwind.eff_area <= 0.0 {
            continue;
        }
        let w_len_sq = upwind.v_app_world.length_squared();
        if w_len_sq <= 1e-12 {
            continue;
        }
        let w_hat = upwind.v_app_world / libm::sqrt(w_len_sq);
        let disp = target.ce_world - upwind.ce_world;
        let x_down = disp.dot(w_hat);
        if x_down <= 0.0 {
            continue;
        }

        let r_perp_vec = disp - w_hat * x_down;
        let r_perp_sq = r_perp_vec.length_squared();

        // Equivalent circular radius of the upwind sail and turbulent wake expansion cone (~11.3 deg half-angle).
        let r0 = libm::sqrt(upwind.eff_area / PI);
        let r_wake = r0 + 0.20 * x_down;
        let ratio_sq = r_perp_sq / (r_wake * r_wake);
        if ratio_sq > 6.25 {
            // Outside 2.5 wake radii: negligible interference.
            continue;
        }

        let sin_a = libm::sin(upwind.alpha_rad);
        let obstruction = 0.35 + 0.65 * sin_a * sin_a;
        let axial = 1.0 / (1.0 + x_down / (6.0 * r0));
        let radial = libm::exp(-2.0 * ratio_sq);
        let deficit = (blanketing_strength * obstruction * axial * radial).clamp(0.0, 0.85);
        q_mult *= 1.0 - deficit;
    }

    q_mult.clamp(0.15, 1.0)
}
