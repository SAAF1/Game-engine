//! Blade-element multi-panel fixed-wing, glider, and projectile aerodynamics (`-Z` nose, `+X` right, `+Y` up).

use std::f64::consts::{FRAC_PI_2, PI};

use eng_core::{DQuat, DVec3, ForceAt, GRAVITY, Motion, Pose};
use serde::{Deserialize, Serialize};

use crate::error::{AeroError, check_pose_motion, check_positive, check_range, check_vec_finite, check_vec_nonzero};
use crate::polar::{FoilPolar, PolarSample};
use crate::sail::{AIR_DENSITY_ISA, UniformWind, WindField, check_wind_sample};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ControlChannel {
    Aileron,
    Elevator,
    Rudder,
    Flap,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ControlSurface {
    pub channel: ControlChannel,
    pub effectiveness: f64,
    pub cm_effectiveness: f64,
    pub gain: f64,
    pub max_deflection_rad: f64,
}

impl ControlSurface {
    pub fn validate(&self, ctx: &str) -> Result<(), AeroError> {
        check_range(ctx, "effectiveness", self.effectiveness, 0.0, 1.5)?;
        check_range(ctx, "cm_effectiveness", self.cm_effectiveness, -2.0, 2.0)?;
        check_range(ctx, "gain", self.gain, -10.0, 10.0)?;
        check_positive(ctx, "max_deflection_rad", self.max_deflection_rad, FRAC_PI_2)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ControlInputs {
    pub aileron_rad: f64,
    pub elevator_rad: f64,
    pub rudder_rad: f64,
    pub flap_rad: f64,
}

impl ControlInputs {
    pub fn validate(&self) -> Result<(), AeroError> {
        for (n, v) in [
            ("aileron_rad", self.aileron_rad),
            ("elevator_rad", self.elevator_rad),
            ("rudder_rad", self.rudder_rad),
            ("flap_rad", self.flap_rad),
        ] {
            check_range("control inputs: ", n, v, -PI, PI)?;
        }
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

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WingPanel {
    pub name: String,
    pub position_body: DVec3,
    pub chord_dir_body: DVec3,
    pub normal_dir_body: DVec3,
    pub area_m2: f64,
    pub span_m: f64,
    pub chord_m: f64,
    #[serde(default = "default_sub_panels")]
    pub sub_panels: u32,
    pub polar: FoilPolar,
    #[serde(default)]
    pub control: Option<ControlSurface>,
}

fn default_sub_panels() -> u32 {
    1
}

impl WingPanel {
    pub fn validate(&self) -> Result<(), AeroError> {
        let ctx = format!("wing panel {:?}: ", self.name);
        check_vec_finite(&ctx, "position_body", self.position_body)?;
        check_vec_nonzero(&ctx, "chord_dir_body", self.chord_dir_body)?;
        check_vec_nonzero(&ctx, "normal_dir_body", self.normal_dir_body)?;
        let dot = self.chord_dir_body.normalize().dot(self.normal_dir_body.normalize());
        if libm::fabs(dot) > 0.05 {
            return Err(AeroError::InvalidConfig(format!(
                "{ctx}chord_dir_body and normal_dir_body must be nearly perpendicular (dot = {dot})"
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

    fn basis(&self) -> (DVec3, DVec3, DVec3) {
        let chord_hat = self.chord_dir_body.normalize();
        let span_hat = self.normal_dir_body.cross(chord_hat).normalize();
        (chord_hat, chord_hat.cross(span_hat).normalize(), span_hat)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AirframeAero {
    pub name: String,
    pub panels: Vec<WingPanel>,
    #[serde(default)]
    pub parasitic_drag_area_m2: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PanelBreakdown {
    pub name: String,
    pub alpha_rad: f64,
    pub max_stall_factor: f64,
    pub deflection_rad: f64,
    pub polar: PolarSample,
    pub force_body_n: DVec3,
    pub force_world_n: DVec3,
    pub torque_body_nm: DVec3,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AirframeForces {
    pub force_world_n: DVec3,
    pub torque_world_nm: DVec3,
    pub force_body_n: DVec3,
    pub torque_body_nm: DVec3,
    pub max_stall_factor: f64,
    pub panels: Vec<PanelBreakdown>,
    /// Body-space `(point_body, force_body)` entries for every blade-element strip plus parasitic fuselage drag.
    forces_body: Vec<(DVec3, DVec3)>,
}

impl AirframeForces {
    /// Converts per-strip and fuselage aerodynamic forces into world-space [`ForceAt`] entries,
    /// preserving total force and spanwise lever-arm torques (such as roll damping).
    pub fn to_forces_at(&self, pose: Pose, _airframe: &AirframeAero) -> Vec<ForceAt> {
        self.forces_body
            .iter()
            .map(|&(pt, f)| ForceAt { force: pose.rotation * f, point: pose.point_to_world(pt) })
            .collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlideSolution {
    pub alpha_rad: f64,
    pub airspeed_mps: f64,
    pub glide_angle_rad: f64,
    pub sink_rate_mps: f64,
    pub glide_ratio: f64,
    pub lift_n: f64,
    pub drag_n: f64,
    pub pitching_moment_nm: f64,
}

impl AirframeAero {
    pub fn from_ron(text: &str) -> Result<Self, AeroError> {
        let airframe: Self = ron::from_str(text).map_err(|e| AeroError::RonParse(e.to_string()))?;
        airframe.validate()?;
        Ok(airframe)
    }

    pub fn to_ron(&self) -> Result<String, AeroError> {
        self.validate()?;
        ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())
            .map_err(|e| AeroError::RonParse(e.to_string()))
    }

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

    pub fn evaluate(
        &self,
        pose: Pose,
        motion: Motion,
        wind: &dyn WindField,
        controls: ControlInputs,
    ) -> Result<AirframeForces, AeroError> {
        check_pose_motion(pose, motion)?;
        controls.validate()?;
        let rot_inv = pose.rotation.inverse();

        let (mut total_f, mut total_t, mut max_stall) = (DVec3::ZERO, DVec3::ZERO, 0.0_f64);
        let mut breakdowns = Vec::with_capacity(self.panels.len());
        let mut forces_body = Vec::with_capacity(self.panels.iter().map(|p| p.sub_panels as usize).sum::<usize>() + 1);

        for panel in &self.panels {
            if panel.sub_panels == 0 || panel.sub_panels > 64 {
                return Err(AeroError::InvalidConfig(format!(
                    "wing panel {:?}: sub_panels must be in [1, 64], got {}",
                    panel.name, panel.sub_panels
                )));
            }
            let (chord_hat, normal_hat, span_hat) = panel.basis();
            let (deflection, da0, dcm0) = panel.control.map_or((0.0, 0.0, 0.0), |c| {
                let d = (controls.channel_value(c.channel) * c.gain).clamp(-c.max_deflection_rad, c.max_deflection_rad);
                (d, -c.effectiveness * d, c.cm_effectiveness * d)
            });

            let n_strips = panel.sub_panels as usize;
            let strip_area = panel.area_m2 / n_strips as f64;
            let size_m = (panel.span_m / n_strips as f64).max(panel.chord_m);
            let (mut pf, mut pt, mut sa, mut scl, mut scd, mut scm, mut p_stall) =
                (DVec3::ZERO, DVec3::ZERO, 0.0, 0.0, 0.0, 0.0, 0.0_f64);

            for k in 0..n_strips {
                let frac = (k as f64 + 0.5) / n_strips as f64 - 0.5;
                let strip_pos = panel.position_body + span_hat * (frac * panel.span_m);
                let strip_world = pose.point_to_world(strip_pos);
                let sample = wind.sample(strip_world, size_m);
                check_wind_sample(sample)?;

                let v_app = rot_inv * (sample.velocity - motion.at(strip_world, pose.position));
                let (vc, vn) = (v_app.dot(chord_hat), v_app.dot(normal_hat));
                let v_sq = vc * vc + vn * vn;
                if v_sq <= 1e-12 {
                    continue;
                }
                let alpha = libm::atan2(vn, vc);
                let polar = panel.polar.evaluate_with_shift(alpha, da0, dcm0);
                let drag_dir = (chord_hat * vc + normal_hat * vn) / libm::sqrt(v_sq);
                let lift_dir = drag_dir.cross(span_hat);
                let q = 0.5 * sample.density * v_sq;
                let f_strip = lift_dir * (q * strip_area * polar.cl) + drag_dir * (q * strip_area * polar.cd);
                let t_strip = strip_pos.cross(f_strip) + span_hat * (q * strip_area * panel.chord_m * polar.cm);

                forces_body.push((strip_pos, f_strip));
                pf += f_strip;
                pt += t_strip;
                sa += alpha;
                scl += polar.cl;
                scd += polar.cd;
                scm += polar.cm;
                p_stall = p_stall.max(polar.stall_factor);
            }

            let inv_n = 1.0 / n_strips as f64;
            total_f += pf;
            total_t += pt;
            max_stall = max_stall.max(p_stall);
            breakdowns.push(PanelBreakdown {
                name: panel.name.clone(),
                alpha_rad: sa * inv_n,
                max_stall_factor: p_stall,
                deflection_rad: deflection,
                polar: PolarSample { cl: scl * inv_n, cd: scd * inv_n, cm: scm * inv_n, stall_factor: p_stall },
                force_body_n: pf,
                force_world_n: pose.rotation * pf,
                torque_body_nm: pt,
            });
        }

        if self.parasitic_drag_area_m2 > 0.0 {
            let sample = wind.sample(pose.position, libm::sqrt(self.parasitic_drag_area_m2));
            check_wind_sample(sample)?;
            let v_app = rot_inv * (sample.velocity - motion.linear);
            let v_sq = v_app.length_squared();
            if v_sq > 1e-12 {
                let drag = v_app * (0.5 * sample.density * libm::sqrt(v_sq) * self.parasitic_drag_area_m2);
                total_f += drag;
                forces_body.push((DVec3::ZERO, drag));
            }
        }

        Ok(AirframeForces {
            force_world_n: pose.rotation * total_f,
            torque_world_nm: pose.rotation * total_t,
            force_body_n: total_f,
            torque_body_nm: total_t,
            max_stall_factor: max_stall,
            panels: breakdowns,
            forces_body,
        })
    }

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

        let (sin_a, cos_a) = libm::sincos(alpha_rad);
        let res = self.evaluate(
            Pose::IDENTITY,
            Motion { linear: DVec3::new(0.0, -sin_a, -cos_a), angular: DVec3::ZERO },
            &UniformWind { velocity: DVec3::ZERO, density: air_density },
            controls,
        )?;
        let lift_u = res.force_body_n.dot(DVec3::new(0.0, cos_a, -sin_a));
        let drag_u = res.force_body_n.dot(DVec3::new(0.0, sin_a, cos_a));
        if lift_u <= 1e-12 || drag_u <= 1e-12 {
            return Err(AeroError::ConvergenceFailed(format!(
                "no positive steady glide at alpha = {} deg (lift_unit={lift_u}, drag_unit={drag_u})",
                alpha_rad.to_degrees()
            )));
        }

        let airspeed_mps = libm::sqrt(mass_kg * GRAVITY / libm::sqrt(lift_u * lift_u + drag_u * drag_u));
        let v_sq = airspeed_mps * airspeed_mps;
        let (lift_n, drag_n) = (lift_u * v_sq, drag_u * v_sq);
        let glide_angle_rad = libm::atan2(drag_n, lift_n);
        Ok(GlideSolution {
            alpha_rad,
            airspeed_mps,
            glide_angle_rad,
            sink_rate_mps: airspeed_mps * libm::sin(glide_angle_rad),
            glide_ratio: lift_n / drag_n,
            lift_n,
            drag_n,
            pitching_moment_nm: res.torque_body_nm.x * v_sq,
        })
    }

    /// Searches across body angles of attack (`-30..+30 deg`) for the maximum `L/D` glide point.
    pub fn best_glide(
        &self,
        mass_kg: f64,
        air_density: f64,
        controls: ControlInputs,
    ) -> Result<GlideSolution, AeroError> {
        const LO_DEG: f64 = -30.0;
        const HI_DEG: f64 = 30.0;
        const STEPS: usize = 120;
        const PHI_INV: f64 = 0.618_033_988_749_894_9;

        let mut best: Option<GlideSolution> = None;
        for k in 0..=STEPS {
            let alpha = (LO_DEG + (HI_DEG - LO_DEG) * (k as f64 / STEPS as f64)).to_radians();
            if let Ok(sol) = self.steady_glide(mass_kg, alpha, air_density, controls)
                && best.is_none_or(|b| sol.glide_ratio > b.glide_ratio)
            {
                best = Some(sol);
            }
        }
        let coarse =
            best.ok_or_else(|| AeroError::ConvergenceFailed("no valid positive-lift glide angle found".into()))?;
        let step = ((HI_DEG - LO_DEG) / STEPS as f64).to_radians();
        let (mut a, mut b) = ((coarse.alpha_rad - step).max(-FRAC_PI_2), (coarse.alpha_rad + step).min(FRAC_PI_2));
        for _ in 0..16 {
            let (c, d) = (b - PHI_INV * (b - a), a + PHI_INV * (b - a));
            let fc = self.steady_glide(mass_kg, c, air_density, controls).map_or(0.0, |s| s.glide_ratio);
            let fd = self.steady_glide(mass_kg, d, air_density, controls).map_or(0.0, |s| s.glide_ratio);
            if fc < fd {
                a = c;
            } else {
                b = d;
            }
        }
        self.steady_glide(mass_kg, 0.5 * (a + b), air_density, controls)
    }

    pub fn standard_glider() -> Self {
        let wing_polar = FoilPolar::high_camber_wing();
        let mut tail_polar = FoilPolar::naca_0012();
        tail_polar.aspect_ratio = 4.5;
        let mut fin_polar = FoilPolar::naca_0012();
        fin_polar.aspect_ratio = 2.2;
        let (sti, cti) = libm::sincos(-1.5_f64.to_radians());
        let ail = |gain| {
            Some(ControlSurface {
                channel: ControlChannel::Aileron,
                effectiveness: 0.45,
                cm_effectiveness: -0.10,
                gain,
                max_deflection_rad: 20.0_f64.to_radians(),
            })
        };
        Self {
            name: "Standard 15m Glider".into(),
            parasitic_drag_area_m2: 0.06,
            panels: vec![
                mk_panel(
                    "Left Main Wing",
                    DVec3::new(-3.75, 0.1, 0.0),
                    DVec3::Z,
                    DVec3::Y,
                    5.25,
                    7.5,
                    0.70,
                    4,
                    wing_polar.clone(),
                    ail(1.0),
                ),
                mk_panel(
                    "Right Main Wing",
                    DVec3::new(3.75, 0.1, 0.0),
                    DVec3::Z,
                    DVec3::Y,
                    5.25,
                    7.5,
                    0.70,
                    4,
                    wing_polar,
                    ail(-1.0),
                ),
                mk_panel(
                    "Horizontal Stabilizer",
                    DVec3::new(0.0, 0.9, 4.2),
                    DVec3::new(0.0, -sti, cti),
                    DVec3::new(0.0, cti, sti),
                    1.15,
                    2.3,
                    0.50,
                    2,
                    tail_polar,
                    Some(ControlSurface {
                        channel: ControlChannel::Elevator,
                        effectiveness: 0.50,
                        cm_effectiveness: -0.12,
                        gain: -1.0,
                        max_deflection_rad: 25.0_f64.to_radians(),
                    }),
                ),
                mk_panel(
                    "Vertical Tail Fin",
                    DVec3::new(0.0, 0.55, 4.1),
                    DVec3::Z,
                    DVec3::X,
                    0.95,
                    1.45,
                    0.65,
                    2,
                    fin_polar,
                    Some(ControlSurface {
                        channel: ControlChannel::Rudder,
                        effectiveness: 0.50,
                        cm_effectiveness: -0.12,
                        gain: 1.0,
                        max_deflection_rad: 30.0_f64.to_radians(),
                    }),
                ),
            ],
        }
    }

    pub fn pure_wing(polar: FoilPolar, area_m2: f64, span_m: f64, sub_panels: u32) -> Result<Self, AeroError> {
        let chord_m = area_m2 / span_m;
        let airframe = Self {
            name: format!("Pure Wing ({})", polar.name),
            parasitic_drag_area_m2: 0.0,
            panels: vec![
                mk_panel(
                    "Left Wing",
                    DVec3::new(-0.25 * span_m, 0.0, 0.0),
                    DVec3::Z,
                    DVec3::Y,
                    0.5 * area_m2,
                    0.5 * span_m,
                    chord_m,
                    sub_panels,
                    polar.clone(),
                    None,
                ),
                mk_panel(
                    "Right Wing",
                    DVec3::new(0.25 * span_m, 0.0, 0.0),
                    DVec3::Z,
                    DVec3::Y,
                    0.5 * area_m2,
                    0.5 * span_m,
                    chord_m,
                    sub_panels,
                    polar,
                    None,
                ),
            ],
        };
        airframe.validate()?;
        Ok(airframe)
    }

    pub fn best_glide_isa(&self, mass_kg: f64) -> Result<GlideSolution, AeroError> {
        self.best_glide(mass_kg, AIR_DENSITY_ISA, ControlInputs::default())
    }
}

#[allow(clippy::too_many_arguments)]
fn mk_panel(
    name: &str,
    position_body: DVec3,
    chord_dir_body: DVec3,
    normal_dir_body: DVec3,
    area_m2: f64,
    span_m: f64,
    chord_m: f64,
    sub_panels: u32,
    polar: FoilPolar,
    control: Option<ControlSurface>,
) -> WingPanel {
    WingPanel {
        name: name.into(),
        position_body,
        chord_dir_body,
        normal_dir_body,
        area_m2,
        span_m,
        chord_m,
        sub_panels,
        polar,
        control,
    }
}

pub fn verify_glide_pose(
    airframe: &AirframeAero,
    sol: &GlideSolution,
    air_density: f64,
    controls: ControlInputs,
) -> Result<AirframeForces, AeroError> {
    let pose = Pose { position: DVec3::ZERO, rotation: DQuat::from_rotation_x(sol.alpha_rad - sol.glide_angle_rad) };
    let (sin_g, cos_g) = libm::sincos(sol.glide_angle_rad);
    let vel = DVec3::new(0.0, -sol.airspeed_mps * sin_g, -sol.airspeed_mps * cos_g);
    airframe.evaluate(
        pose,
        Motion { linear: vel, angular: DVec3::ZERO },
        &UniformWind { velocity: DVec3::ZERO, density: air_density },
        controls,
    )
}
