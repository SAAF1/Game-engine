//! General-purpose blade-element multi-panel fixed-wing, glider, and projectile aerodynamics.
//!
//! Coordinate convention (matching `eng-core`):
//! - Body space: `-Z` nose/forward, `+X` right wing, `+Y` up.
//! - Positive pitch-up = `+X` torque, positive yaw-left = `+Y` torque, positive roll-right = `-Z` torque.
//! - Each [`WingPanel`] can be subdivided into `sub_panels` spanwise blade elements so rotational
//!   rates (`omega x r`) naturally produce physically accurate roll, pitch, and yaw damping.

use std::f64::consts::{FRAC_PI_2, PI};

use eng_core::{DQuat, DVec3, ForceAt, GRAVITY, Motion, Pose};
use serde::{Deserialize, Serialize};

use crate::error::{AeroError, check_positive, check_range, check_vec_finite, check_vec_nonzero};
use crate::polar::{FoilPolar, PolarSample};
use crate::sail::{AIR_DENSITY_ISA, UniformWind, WindField};

/// Pilot / autopilot control surface channel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ControlChannel {
    Aileron,
    Elevator,
    Rudder,
    Flap,
}

/// Control surface mounted on a [`WingPanel`].
///
/// A positive effective deflection `(input * gain)` deflects the trailing edge toward `-normal_dir`
/// (flap down), shifting the panel's zero-lift angle more negative (`delta_alpha0 = -effectiveness * defl`)
/// and increasing lift while adding a nose-down pitching moment increment (`cm_effectiveness * defl`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ControlSurface {
    pub channel: ControlChannel,
    /// Flap lift effectiveness `tau = -d(alpha_0) / d(delta)` (typically `0.35..=0.65` for 20-35% chord flaps).
    pub effectiveness: f64,
    /// Pitching moment slope `dC_m0 / d(delta)` (typically `-0.25 * effectiveness`).
    pub cm_effectiveness: f64,
    /// Multiplier applied to the channel command (e.g. `+1.0` left aileron, `-1.0` right aileron, `-1.0` elevator).
    pub gain: f64,
    /// Maximum deflection magnitude, radians (`> 0`).
    pub max_deflection_rad: f64,
}

impl ControlSurface {
    /// Validates control surface gains and deflection limits.
    pub fn validate(&self, ctx: &str) -> Result<(), AeroError> {
        check_range(ctx, "effectiveness", self.effectiveness, 0.0, 1.5)?;
        check_range(ctx, "cm_effectiveness", self.cm_effectiveness, -2.0, 2.0)?;
        check_range(ctx, "gain", self.gain, -10.0, 10.0)?;
        check_positive(ctx, "max_deflection_rad", self.max_deflection_rad, FRAC_PI_2)?;
        Ok(())
    }
}

/// Pilot / autopilot aerodynamic control deflections, radians.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ControlInputs {
    /// Roll command in radians (positive = roll right when left aileron has `+1` gain and right has `-1`).
    pub aileron_rad: f64,
    /// Pitch command in radians (positive = pull back / nose up when elevator has `-1` gain).
    pub elevator_rad: f64,
    /// Yaw command in radians (positive = yaw left / nose toward `-X` when fin normal is `+X` and gain is `+1`).
    pub rudder_rad: f64,
    /// Symmetric high-lift flap deflection in radians (positive = trailing edge down).
    pub flap_rad: f64,
}

impl ControlInputs {
    /// Validates that all control deflections are finite.
    pub fn validate(&self) -> Result<(), AeroError> {
        check_range("control inputs: ", "aileron_rad", self.aileron_rad, -PI, PI)?;
        check_range("control inputs: ", "elevator_rad", self.elevator_rad, -PI, PI)?;
        check_range("control inputs: ", "rudder_rad", self.rudder_rad, -PI, PI)?;
        check_range("control inputs: ", "flap_rad", self.flap_rad, -PI, PI)?;
        Ok(())
    }

    #[inline]
    fn channel_value(&self, channel: ControlChannel) -> f64 {
        match channel {
            ControlChannel::Aileron => self.aileron_rad,
            ControlChannel::Elevator => self.elevator_rad,
            ControlChannel::Rudder => self.rudder_rad,
            ControlChannel::Flap => self.flap_rad,
        }
    }
}

/// One aerodynamic wing, stabilizer, fin, or fletching panel on an [`AirframeAero`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WingPanel {
    /// Descriptive name (e.g. `"Left Main Wing"`, `"Horizontal Stabilizer"`, `"Vertical Fin"`).
    pub name: String,
    /// Quarter-chord mid-span aerodynamic center in body coordinates, m.
    pub position_body: DVec3,
    /// Unit vector from leading edge to trailing edge in body coordinates (`+Z` for a level wing).
    pub chord_dir_body: DVec3,
    /// Unit vector pointing toward the positive-lift / suction side (`+Y` for wing/tail, `+X` for vertical fin).
    pub normal_dir_body: DVec3,
    /// Planform area of this panel, m^2.
    pub area_m2: f64,
    /// Span of this panel along `normal_dir x chord_dir`, m.
    pub span_m: f64,
    /// Mean aerodynamic chord, m (used for quarter-chord pitching moment `q * S * c * C_m`).
    pub chord_m: f64,
    /// Number of spanwise blade-element strips (`>= 1`) for rotational damping integration.
    #[serde(default = "default_sub_panels")]
    pub sub_panels: u32,
    /// Aerodynamic polar curve for this panel (already carries effective finite-wing aspect ratio and `e`).
    pub polar: FoilPolar,
    /// Optional trailing-edge control surface attached to this panel.
    #[serde(default)]
    pub control: Option<ControlSurface>,
}

fn default_sub_panels() -> u32 {
    1
}

impl WingPanel {
    /// Validates geometry, orthogonality of `chord_dir_body` and `normal_dir_body`, polar, and optional control surface.
    pub fn validate(&self) -> Result<(), AeroError> {
        let ctx = format!("wing panel {:?}: ", self.name);
        check_vec_finite(&ctx, "position_body", self.position_body)?;
        check_vec_nonzero(&ctx, "chord_dir_body", self.chord_dir_body)?;
        check_vec_nonzero(&ctx, "normal_dir_body", self.normal_dir_body)?;
        let c_hat = self.chord_dir_body.normalize();
        let n_hat = self.normal_dir_body.normalize();
        if libm::fabs(c_hat.dot(n_hat)) > 0.05 {
            return Err(AeroError::InvalidConfig(format!(
                "{ctx}chord_dir_body and normal_dir_body must be nearly perpendicular (dot = {})",
                c_hat.dot(n_hat)
            )));
        }
        check_positive(&ctx, "area_m2", self.area_m2, 10_000.0)?;
        check_positive(&ctx, "span_m", self.span_m, 200.0)?;
        check_positive(&ctx, "chord_m", self.chord_m, 50.0)?;
        if self.sub_panels == 0 || self.sub_panels > 64 {
            return Err(AeroError::InvalidConfig(format!(
                "{ctx}sub_panels must be in [1, 64], got {}",
                self.sub_panels
            )));
        }
        self.polar.validate()?;
        if let Some(ctrl) = &self.control {
            ctrl.validate(&ctx)?;
        }
        Ok(())
    }

    /// Computes an orthonormal `(chord_hat, normal_hat, span_hat)` basis for this panel.
    fn basis(&self) -> (DVec3, DVec3, DVec3) {
        let chord_hat = self.chord_dir_body.normalize();
        let span_hat = self.normal_dir_body.cross(chord_hat).normalize();
        let normal_hat = chord_hat.cross(span_hat).normalize();
        (chord_hat, normal_hat, span_hat)
    }
}

/// Complete multi-panel fixed-wing, glider, or finned-body aerodynamic assembly.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AirframeAero {
    /// Airframe identifier (e.g. `"Standard 15m Glider"`).
    pub name: String,
    /// Aerodynamic lifting/stabilizing panels.
    pub panels: Vec<WingPanel>,
    /// Equivalent parasitic flat-plate drag area `C_D0_fuse * S_ref` of non-lifting fuselage/gear, m^2 (`>= 0`).
    #[serde(default)]
    pub parasitic_drag_area_m2: f64,
}

/// Per-panel evaluation telemetry (aggregated over its spanwise blade-element strips).
#[derive(Clone, Debug, PartialEq)]
pub struct PanelBreakdown {
    pub name: String,
    /// Mean angle of attack across the panel's blade elements, radians.
    pub alpha_rad: f64,
    /// Maximum stall factor observed on any strip of this panel, in `[0.0, 1.0]`.
    pub max_stall_factor: f64,
    /// Effective control surface deflection applied to this panel, radians.
    pub deflection_rad: f64,
    /// Mean aerodynamic coefficients `(C_l, C_d, C_m, stall_factor)`.
    pub polar: PolarSample,
    /// Total aerodynamic force on this panel in body space, N.
    pub force_body_n: DVec3,
    /// Total aerodynamic force on this panel in world space, N.
    pub force_world_n: DVec3,
    /// Total aerodynamic torque about the airframe reference origin in body space, N*m.
    pub torque_body_nm: DVec3,
}

/// Aggregated forces, moments, and stall telemetry from evaluating [`AirframeAero`].
#[derive(Clone, Debug, PartialEq)]
pub struct AirframeForces {
    /// Total aerodynamic force in world space, N.
    pub force_world_n: DVec3,
    /// Total aerodynamic torque about reference origin in world space, N*m.
    pub torque_world_nm: DVec3,
    /// Total aerodynamic force in body space (`-Z` nose, `+X` right, `+Y` up), N.
    pub force_body_n: DVec3,
    /// Total aerodynamic torque about reference origin in body space, N*m.
    pub torque_body_nm: DVec3,
    /// Maximum stall factor across all panels (`> 0.0` indicates stall onset on at least one panel).
    pub max_stall_factor: f64,
    /// Per-panel detailed breakdown.
    pub panels: Vec<PanelBreakdown>,
}

impl AirframeForces {
    /// Converts per-panel aerodynamic forces into world-space [`ForceAt`] entries.
    /// Note: per-panel pure pitching moments (`C_m`) are included in `torque_world_nm`.
    pub fn to_forces_at(&self, pose: Pose, airframe: &AirframeAero) -> Vec<ForceAt> {
        self.panels
            .iter()
            .zip(airframe.panels.iter())
            .map(|(p, spec)| ForceAt { force: p.force_world_n, point: pose.point_to_world(spec.position_body) })
            .collect()
    }
}

/// Steady-state unpowered glide equilibrium solution.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlideSolution {
    /// Angle of attack relative to the body `-Z` axis, radians.
    pub alpha_rad: f64,
    /// Equilibrium airspeed along the glide path, m/s.
    pub airspeed_mps: f64,
    /// Downward glide path angle below horizontal (`atan2(D, L)`), radians.
    pub glide_angle_rad: f64,
    /// Vertical sink rate (`airspeed * sin(glide_angle)`), m/s.
    pub sink_rate_mps: f64,
    /// Lift-to-drag ratio `L / D`.
    pub glide_ratio: f64,
    /// Aerodynamic lift force at equilibrium, N.
    pub lift_n: f64,
    /// Aerodynamic drag force at equilibrium, N.
    pub drag_n: f64,
    /// Pitching moment about reference origin at equilibrium, N*m.
    pub pitching_moment_nm: f64,
}

impl AirframeAero {
    /// Reads and validates an `AirframeAero` from RON text.
    pub fn from_ron(text: &str) -> Result<Self, AeroError> {
        let airframe: Self = ron::from_str(text).map_err(|e| AeroError::RonParse(e.to_string()))?;
        airframe.validate()?;
        Ok(airframe)
    }

    /// Serializes this `AirframeAero` to pretty RON text.
    pub fn to_ron(&self) -> Result<String, AeroError> {
        self.validate()?;
        ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())
            .map_err(|e| AeroError::RonParse(e.to_string()))
    }

    /// Validates the airframe and all of its wing panels.
    pub fn validate(&self) -> Result<(), AeroError> {
        if self.panels.is_empty() {
            return Err(AeroError::InvalidConfig("airframe must contain at least one wing panel".into()));
        }
        check_range("airframe: ", "parasitic_drag_area_m2", self.parasitic_drag_area_m2, 0.0, 1_000.0)?;
        for panel in &self.panels {
            panel.validate()?;
        }
        Ok(())
    }

    /// Evaluates aerodynamic forces and torques across all wing panels and parasitic fuselage drag.
    pub fn evaluate(
        &self,
        pose: Pose,
        motion: Motion,
        wind: &dyn WindField,
        controls: ControlInputs,
    ) -> Result<AirframeForces, AeroError> {
        controls.validate()?;
        let rot_inv = pose.rotation.inverse();

        let mut total_force_body = DVec3::ZERO;
        let mut total_torque_body = DVec3::ZERO;
        let mut max_stall_overall: f64 = 0.0;
        let mut breakdowns = Vec::with_capacity(self.panels.len());

        for panel in &self.panels {
            let (chord_hat, normal_hat, span_hat) = panel.basis();
            let (deflection, delta_alpha0, delta_cm0) = match panel.control {
                Some(ctrl) => {
                    let raw = controls.channel_value(ctrl.channel) * ctrl.gain;
                    let defl = raw.clamp(-ctrl.max_deflection_rad, ctrl.max_deflection_rad);
                    (defl, -ctrl.effectiveness * defl, ctrl.cm_effectiveness * defl)
                }
                None => (0.0, 0.0, 0.0),
            };

            let n_strips = panel.sub_panels as usize;
            let strip_area = panel.area_m2 / (n_strips as f64);
            let strip_span = panel.span_m / (n_strips as f64);
            let size_m = strip_span.max(panel.chord_m);

            let mut panel_force_body = DVec3::ZERO;
            let mut panel_torque_body = DVec3::ZERO;
            let mut sum_alpha = 0.0;
            let mut sum_cl = 0.0;
            let mut sum_cd = 0.0;
            let mut sum_cm = 0.0;
            let mut max_panel_stall: f64 = 0.0;

            for k in 0..n_strips {
                // Midpoint of strip k in [-span/2, +span/2].
                let frac = ((k as f64) + 0.5) / (n_strips as f64) - 0.5;
                let strip_pos_body = panel.position_body + span_hat * (frac * panel.span_m);
                let strip_pos_world = pose.point_to_world(strip_pos_body);

                let wind_sample = wind.sample(strip_pos_world, size_m);
                let v_point_world = motion.at(strip_pos_world, pose.position);
                let v_app_world = wind_sample.velocity - v_point_world;
                let v_app_body = rot_inv * v_app_world;

                let v_chord = v_app_body.dot(chord_hat);
                let v_normal = v_app_body.dot(normal_hat);
                let v_plane_sq = v_chord * v_chord + v_normal * v_normal;

                if v_plane_sq <= 1e-12 {
                    continue;
                }

                let alpha = libm::atan2(v_normal, v_chord);
                let polar = panel.polar.evaluate_with_shift(alpha, delta_alpha0, delta_cm0);

                let inv_v = 1.0 / libm::sqrt(v_plane_sq);
                let v_plane = chord_hat * v_chord + normal_hat * v_normal;
                let drag_dir = v_plane * inv_v;
                // Lift direction perpendicular to drag_dir in (chord, normal) plane:
                // at alpha=0, drag_dir = +chord_hat (+Z), span_hat = +X -> drag_dir x span_hat = +Y (+normal_hat).
                let lift_dir = drag_dir.cross(span_hat);

                let q = 0.5 * wind_sample.density * v_plane_sq;
                let force_strip = lift_dir * (q * strip_area * polar.cl) + drag_dir * (q * strip_area * polar.cd);
                // Pure section pitching moment about quarter-chord + lever-arm moment r x F.
                let pitch_moment = span_hat * (q * strip_area * panel.chord_m * polar.cm);
                let torque_strip = strip_pos_body.cross(force_strip) + pitch_moment;

                panel_force_body += force_strip;
                panel_torque_body += torque_strip;
                sum_alpha += alpha;
                sum_cl += polar.cl;
                sum_cd += polar.cd;
                sum_cm += polar.cm;
                if polar.stall_factor > max_panel_stall {
                    max_panel_stall = polar.stall_factor;
                }
            }

            let inv_n = 1.0 / (n_strips as f64);
            let mean_polar = PolarSample {
                cl: sum_cl * inv_n,
                cd: sum_cd * inv_n,
                cm: sum_cm * inv_n,
                stall_factor: max_panel_stall,
            };

            total_force_body += panel_force_body;
            total_torque_body += panel_torque_body;
            if max_panel_stall > max_stall_overall {
                max_stall_overall = max_panel_stall;
            }

            breakdowns.push(PanelBreakdown {
                name: panel.name.clone(),
                alpha_rad: sum_alpha * inv_n,
                max_stall_factor: max_panel_stall,
                deflection_rad: deflection,
                polar: mean_polar,
                force_body_n: panel_force_body,
                force_world_n: pose.rotation * panel_force_body,
                torque_body_nm: panel_torque_body,
            });
        }

        // Optional fuselage / non-lifting parasitic drag acting at the reference origin.
        if self.parasitic_drag_area_m2 > 0.0 {
            let sample = wind.sample(pose.position, libm::sqrt(self.parasitic_drag_area_m2));
            let v_app_body = rot_inv * (sample.velocity - motion.linear);
            let v_sq = v_app_body.length_squared();
            if v_sq > 1e-12 {
                let v_mag = libm::sqrt(v_sq);
                let drag_body = v_app_body * (0.5 * sample.density * v_mag * self.parasitic_drag_area_m2);
                total_force_body += drag_body;
            }
        }

        Ok(AirframeForces {
            force_world_n: pose.rotation * total_force_body,
            torque_world_nm: pose.rotation * total_torque_body,
            force_body_n: total_force_body,
            torque_body_nm: total_torque_body,
            max_stall_factor: max_stall_overall,
            panels: breakdowns,
        })
    }

    /// Computes exact steady-state glide equilibrium (`airspeed`, `L/D`, `sink_rate`) at a specified
    /// angle of attack `alpha_rad` in still air of density `air_density`.
    pub fn steady_glide(
        &self,
        mass_kg: f64,
        alpha_rad: f64,
        air_density: f64,
        controls: ControlInputs,
    ) -> Result<GlideSolution, AeroError> {
        self.validate()?;
        check_positive("steady glide: ", "mass_kg", mass_kg, 1.0e7)?;
        check_positive("steady glide: ", "air_density", air_density, 20.0)?;
        check_range("steady glide: ", "alpha_rad", alpha_rad, -FRAC_PI_2, FRAC_PI_2)?;
        controls.validate()?;

        // Evaluate aerodynamic force at unit airspeed (V = 1 m/s) moving forward-and-down in body space
        // so that apparent wind arrives at angle `alpha_rad` below the nose (-Z).
        let (sin_a, cos_a) = libm::sincos(alpha_rad);
        let vel_unit_body = DVec3::new(0.0, -sin_a, -cos_a);
        let wind = UniformWind { velocity: DVec3::ZERO, density: air_density };
        let res =
            self.evaluate(Pose::IDENTITY, Motion { linear: vel_unit_body, angular: DVec3::ZERO }, &wind, controls)?;

        // Resolve total body force into lift (perpendicular to velocity, upward) and drag (opposing velocity).
        // Velocity direction: v_hat = (0, -sin_a, -cos_a).
        // Drag direction (along apparent wind = -v_hat): d_hat = (0, +sin_a, +cos_a).
        // Lift direction (upward perpendicular to v_hat): l_hat = (0, +cos_a, -sin_a).
        let d_hat = DVec3::new(0.0, sin_a, cos_a);
        let l_hat = DVec3::new(0.0, cos_a, -sin_a);

        let lift_unit = res.force_body_n.dot(l_hat);
        let drag_unit = res.force_body_n.dot(d_hat);
        if lift_unit <= 1e-12 || drag_unit <= 1e-12 {
            return Err(AeroError::ConvergenceFailed(format!(
                "no positive steady glide at alpha = {} deg (lift_unit={lift_unit}, drag_unit={drag_unit})",
                alpha_rad.to_degrees()
            )));
        }

        let total_unit = libm::sqrt(lift_unit * lift_unit + drag_unit * drag_unit);
        let weight_n = mass_kg * GRAVITY;
        let airspeed_mps = libm::sqrt(weight_n / total_unit);
        let v_sq = airspeed_mps * airspeed_mps;

        let lift_n = lift_unit * v_sq;
        let drag_n = drag_unit * v_sq;
        let glide_ratio = lift_n / drag_n;
        let glide_angle_rad = libm::atan2(drag_n, lift_n);
        let sink_rate_mps = airspeed_mps * libm::sin(glide_angle_rad);

        Ok(GlideSolution {
            alpha_rad,
            airspeed_mps,
            glide_angle_rad,
            sink_rate_mps,
            glide_ratio,
            lift_n,
            drag_n,
            pitching_moment_nm: res.torque_body_nm.x * v_sq,
        })
    }

    /// Searches across attached positive-lift angles of attack (`-4 deg..+14 deg`) for the maximum `L/D` glide point.
    pub fn best_glide(
        &self,
        mass_kg: f64,
        air_density: f64,
        controls: ControlInputs,
    ) -> Result<GlideSolution, AeroError> {
        let lo_deg = -4.0_f64;
        let hi_deg = 14.0_f64;
        const STEPS: usize = 36;
        let mut best: Option<GlideSolution> = None;

        for k in 0..=STEPS {
            let alpha = (lo_deg + (hi_deg - lo_deg) * (k as f64 / STEPS as f64)).to_radians();
            if let Ok(sol) = self.steady_glide(mass_kg, alpha, air_density, controls)
                && best.is_none_or(|b| sol.glide_ratio > b.glide_ratio)
            {
                best = Some(sol);
            }
        }

        let coarse =
            best.ok_or_else(|| AeroError::ConvergenceFailed("no valid positive-lift glide angle found".into()))?;
        let step = ((hi_deg - lo_deg) / STEPS as f64).to_radians();
        let mut a = coarse.alpha_rad - step;
        let mut b = coarse.alpha_rad + step;
        const PHI_INV: f64 = 0.618_033_988_749_894_9;

        for _ in 0..16 {
            let c = b - PHI_INV * (b - a);
            let d = a + PHI_INV * (b - a);
            let fc = self.steady_glide(mass_kg, c, air_density, controls).map(|s| s.glide_ratio).unwrap_or(0.0);
            let fd = self.steady_glide(mass_kg, d, air_density, controls).map(|s| s.glide_ratio).unwrap_or(0.0);
            if fc < fd {
                a = c;
            } else {
                b = d;
            }
        }

        self.steady_glide(mass_kg, 0.5 * (a + b), air_density, controls)
    }

    // ---- Built-in validated airframe presets ----

    /// Standard 15 m span sailplane / glider (`320 kg`, `AR = 14` main wing, `L/D_max ~ 28`, ailerons/elevator/rudder).
    pub fn standard_glider() -> Self {
        let wing_polar = FoilPolar::high_camber_wing();
        let mut tail_polar = FoilPolar::naca_0012();
        tail_polar.aspect_ratio = 4.5;
        let mut fin_polar = FoilPolar::naca_0012();
        fin_polar.aspect_ratio = 2.2;

        // Slight negative tail incidence (-1.5 deg) for natural longitudinal pitch stability.
        let tail_inc = -1.5_f64.to_radians();
        let (sin_ti, cos_ti) = libm::sincos(tail_inc);
        let tail_chord = DVec3::new(0.0, -sin_ti, cos_ti);
        let tail_normal = DVec3::new(0.0, cos_ti, sin_ti);

        Self {
            name: "Standard 15m Glider".into(),
            parasitic_drag_area_m2: 0.06,
            panels: vec![
                WingPanel {
                    name: "Left Main Wing".into(),
                    position_body: DVec3::new(-3.75, 0.1, 0.0),
                    chord_dir_body: DVec3::Z,
                    normal_dir_body: DVec3::Y,
                    area_m2: 5.25,
                    span_m: 7.5,
                    chord_m: 0.70,
                    sub_panels: 4,
                    polar: wing_polar.clone(),
                    control: Some(ControlSurface {
                        channel: ControlChannel::Aileron,
                        effectiveness: 0.45,
                        cm_effectiveness: -0.10,
                        gain: 1.0,
                        max_deflection_rad: 20.0_f64.to_radians(),
                    }),
                },
                WingPanel {
                    name: "Right Main Wing".into(),
                    position_body: DVec3::new(3.75, 0.1, 0.0),
                    chord_dir_body: DVec3::Z,
                    normal_dir_body: DVec3::Y,
                    area_m2: 5.25,
                    span_m: 7.5,
                    chord_m: 0.70,
                    sub_panels: 4,
                    polar: wing_polar,
                    control: Some(ControlSurface {
                        channel: ControlChannel::Aileron,
                        effectiveness: 0.45,
                        cm_effectiveness: -0.10,
                        gain: -1.0,
                        max_deflection_rad: 20.0_f64.to_radians(),
                    }),
                },
                WingPanel {
                    name: "Horizontal Stabilizer".into(),
                    position_body: DVec3::new(0.0, 0.9, 4.2),
                    chord_dir_body: tail_chord,
                    normal_dir_body: tail_normal,
                    area_m2: 1.15,
                    span_m: 2.3,
                    chord_m: 0.50,
                    sub_panels: 2,
                    polar: tail_polar,
                    control: Some(ControlSurface {
                        channel: ControlChannel::Elevator,
                        effectiveness: 0.50,
                        cm_effectiveness: -0.12,
                        gain: -1.0,
                        max_deflection_rad: 25.0_f64.to_radians(),
                    }),
                },
                WingPanel {
                    name: "Vertical Tail Fin".into(),
                    position_body: DVec3::new(0.0, 0.55, 4.1),
                    chord_dir_body: DVec3::Z,
                    normal_dir_body: DVec3::X,
                    area_m2: 0.95,
                    span_m: 1.45,
                    chord_m: 0.65,
                    sub_panels: 2,
                    polar: fin_polar,
                    control: Some(ControlSurface {
                        channel: ControlChannel::Rudder,
                        effectiveness: 0.50,
                        cm_effectiveness: -0.12,
                        gain: 1.0,
                        max_deflection_rad: 30.0_f64.to_radians(),
                    }),
                },
            ],
        }
    }

    /// Helper for creating a pure single-wing airframe (useful for analytical `L/D` and stall studies).
    pub fn pure_wing(polar: FoilPolar, area_m2: f64, span_m: f64, sub_panels: u32) -> Result<Self, AeroError> {
        let chord_m = area_m2 / span_m;
        let airframe = Self {
            name: format!("Pure Wing ({})", polar.name),
            parasitic_drag_area_m2: 0.0,
            panels: vec![
                WingPanel {
                    name: "Left Wing".into(),
                    position_body: DVec3::new(-0.25 * span_m, 0.0, 0.0),
                    chord_dir_body: DVec3::Z,
                    normal_dir_body: DVec3::Y,
                    area_m2: 0.5 * area_m2,
                    span_m: 0.5 * span_m,
                    chord_m,
                    sub_panels,
                    polar: polar.clone(),
                    control: None,
                },
                WingPanel {
                    name: "Right Wing".into(),
                    position_body: DVec3::new(0.25 * span_m, 0.0, 0.0),
                    chord_dir_body: DVec3::Z,
                    normal_dir_body: DVec3::Y,
                    area_m2: 0.5 * area_m2,
                    span_m: 0.5 * span_m,
                    chord_m,
                    sub_panels,
                    polar,
                    control: None,
                },
            ],
        };
        airframe.validate()?;
        Ok(airframe)
    }

    /// Convenience helper using ISA sea-level air density for [`AirframeAero::best_glide`].
    pub fn best_glide_isa(&self, mass_kg: f64) -> Result<GlideSolution, AeroError> {
        self.best_glide(mass_kg, AIR_DENSITY_ISA, ControlInputs::default())
    }
}

/// Evaluates an airframe gliding in world space along a verified equilibrium [`GlideSolution`],
/// returning the resulting world-space aerodynamic force (which balances gravity `m * g` in magnitude).
pub fn verify_glide_pose(
    airframe: &AirframeAero,
    sol: &GlideSolution,
    air_density: f64,
    controls: ControlInputs,
) -> Result<AirframeForces, AeroError> {
    // Nose pitch relative to horizontal is (alpha - glide_angle).
    let pitch = sol.alpha_rad - sol.glide_angle_rad;
    let pose = Pose { position: DVec3::ZERO, rotation: DQuat::from_rotation_x(pitch) };
    let (sin_g, cos_g) = libm::sincos(sol.glide_angle_rad);
    let vel_world = DVec3::new(0.0, -sol.airspeed_mps * sin_g, -sol.airspeed_mps * cos_g);
    let wind = UniformWind { velocity: DVec3::ZERO, density: air_density };
    airframe.evaluate(pose, Motion { linear: vel_world, angular: DVec3::ZERO }, &wind, controls)
}
