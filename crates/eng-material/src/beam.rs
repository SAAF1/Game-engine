use crate::error::MaterialError;
use crate::impact::{ContactShape, Impact};
use crate::profile::{EffectiveProperties, EnvironmentState, MaterialClass, MaterialProfile};
use glam::DVec3;
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

fn clean_pos(v: f64) -> f64 {
    if v.is_finite() { v.max(0.0) } else { 0.0 }
}

/// Boundary support condition for a [`StructuralBeam`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BeamSupport {
    Cantilever,
    SimplySupported,
    FixedFixed,
}

/// Cross-sectional geometry of a [`StructuralBeam`].
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum CrossSection {
    Rectangular { width_m: f64, depth_m: f64 },
    Circular { diameter_m: f64 },
}

impl CrossSection {
    pub fn validate(&self) -> Result<(), MaterialError> {
        match *self {
            Self::Rectangular { width_m: w, depth_m: d }
                if !w.is_finite() || w <= 0.0 || !d.is_finite() || d <= 0.0 =>
            {
                Err(MaterialError::InvalidGeometry("rectangular width_m and depth_m must be > 0"))
            }
            Self::Circular { diameter_m: d } if !d.is_finite() || d <= 0.0 => {
                Err(MaterialError::InvalidGeometry("circular diameter_m must be > 0"))
            }
            _ => Ok(()),
        }
    }

    pub fn depth_m(&self) -> f64 {
        match *self {
            Self::Rectangular { depth_m, .. } => depth_m,
            Self::Circular { diameter_m } => diameter_m,
        }
    }

    pub fn width_m(&self) -> f64 {
        match *self {
            Self::Rectangular { width_m, .. } => width_m,
            Self::Circular { diameter_m } => diameter_m,
        }
    }

    fn shear_factor(&self) -> f64 {
        match *self {
            Self::Rectangular { .. } => 1.5,
            Self::Circular { .. } => 4.0 / 3.0,
        }
    }

    /// Cross-sectional area `A` after removing a surface notch of `notch_depth_m`, m^2.
    pub fn effective_area(&self, notch_depth_m: f64) -> f64 {
        let d = self.depth_m();
        let h = clean_pos(notch_depth_m).min(d);
        let rem = (d - h).max(0.0);
        if rem <= 0.0 {
            return 0.0;
        }
        match *self {
            Self::Rectangular { width_m, .. } => width_m * rem,
            Self::Circular { diameter_m } => {
                let r = 0.5 * diameter_m;
                let full = PI * r * r;
                if h <= 0.0 {
                    return full;
                }
                let cap = r * r * libm::acos(((r - h) / r).clamp(-1.0, 1.0))
                    - (r - h) * libm::sqrt((2.0 * r * h - h * h).max(0.0));
                (full - cap).max(0.0)
            }
        }
    }

    /// Second moment of area `I` of the remaining un-notched cross-section, m^4.
    pub fn effective_inertia(&self, notch_depth_m: f64) -> f64 {
        let d = self.depth_m();
        let rem = (d - clean_pos(notch_depth_m)).max(0.0);
        if rem <= 1e-9 {
            return 0.0;
        }
        match *self {
            Self::Rectangular { width_m, .. } => width_m * rem * rem * rem / 12.0,
            Self::Circular { diameter_m } => (PI * diameter_m.powi(4) / 64.0) * (rem / diameter_m).powi(3),
        }
    }

    /// Section modulus `S = I / c` of the remaining cross-section, m^3.
    pub fn effective_section_modulus(&self, notch_depth_m: f64) -> f64 {
        let rem = (self.depth_m() - clean_pos(notch_depth_m)).max(0.0);
        if rem <= 1e-9 { 0.0 } else { self.effective_inertia(notch_depth_m) / (0.5 * rem) }
    }

    /// Peterson-style notch stress concentration factor `K_t >= 1.0`.
    pub fn notch_stress_concentration(&self, notch_depth_m: f64, notch_root_radius_m: f64) -> f64 {
        let h = clean_pos(notch_depth_m);
        if h <= 1e-6 {
            return 1.0;
        }
        let r = clean_pos(notch_root_radius_m).max(0.002);
        let ratio = (h / self.depth_m()).clamp(0.0, 0.9);
        (1.0 + 0.6 * libm::sqrt(h / r) * (1.0 - 0.5 * ratio)).clamp(1.0, 2.8)
    }
}

/// Localized notch / gouge cut into a beam at axial coordinate `axial_m`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BeamNotch {
    pub axial_m: f64,
    pub depth_m: f64,
    pub width_m: f64,
    pub root_radius_m: f64,
}

/// Small chip or splinter ejected during a sharp-edge strike or fracture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChipDebris {
    pub axial_m: f64,
    pub volume_m3: f64,
    pub mass_kg: f64,
    pub length_along_grain_m: f64,
    pub ejection_speed_m_s: f64,
}

/// Convex child beam produced when a [`StructuralBeam`] snaps dynamically.
#[derive(Clone, Debug, PartialEq)]
pub struct ChildBeamPiece {
    pub start_m: f64,
    pub end_m: f64,
    pub mass_kg: f64,
    pub section: CrossSection,
}

/// Outcome of applying an impact or static force to a [`StructuralBeam`].
#[derive(Clone, Debug, PartialEq)]
pub enum BeamOutcome {
    ElasticFlex {
        peak_stress_pa: f64,
        max_deflection_m: f64,
    },
    Notched {
        axial_m: f64,
        added_depth_m: f64,
        total_depth_m: f64,
        remaining_strength_ratio: f64,
        chip: ChipDebris,
    },
    PlasticBend {
        axial_m: f64,
        permanent_bend_rad: f64,
        peak_stress_pa: f64,
        dent_depth_m: f64,
    },
    Snapped {
        break_axial_m: f64,
        peak_stress_pa: f64,
        grain_shear_split: bool,
        pieces: [ChildBeamPiece; 2],
        splinters: Vec<ChipDebris>,
    },
}

/// Stateful structural beam tracking cumulative notches, plastic bends, and dynamic failure.
#[derive(Clone, Debug)]
pub struct StructuralBeam {
    profile: MaterialProfile,
    section: CrossSection,
    length_m: f64,
    support: BeamSupport,
    stations: Vec<BeamNotch>,
    plastic_bend_rad: f64,
    broken: bool,
}

impl StructuralBeam {
    pub fn new(
        profile: MaterialProfile,
        section: CrossSection,
        length_m: f64,
        support: BeamSupport,
        station_count: usize,
    ) -> Result<Self, MaterialError> {
        profile.validate()?;
        section.validate()?;
        if !length_m.is_finite() || length_m <= 0.0 {
            return Err(MaterialError::InvalidGeometry("beam length_m must be finite and > 0"));
        }
        let n = station_count.max(5);
        let stations = (0..n)
            .map(|i| BeamNotch {
                axial_m: length_m * i as f64 / (n - 1) as f64,
                depth_m: 0.0,
                width_m: 0.0,
                root_radius_m: 0.005,
            })
            .collect();
        Ok(Self { profile, section, length_m, support, stations, plastic_bend_rad: 0.0, broken: false })
    }

    pub fn profile(&self) -> &MaterialProfile {
        &self.profile
    }
    pub fn section(&self) -> CrossSection {
        self.section
    }
    pub fn length_m(&self) -> f64 {
        self.length_m
    }
    pub fn grain_axis(&self) -> DVec3 {
        DVec3::X
    }
    pub fn is_broken(&self) -> bool {
        self.broken
    }
    pub fn plastic_bend_rad(&self) -> f64 {
        self.plastic_bend_rad
    }

    pub fn notch_depth_at(&self, axial_m: f64) -> f64 {
        self.stations[self.nearest_station(axial_m)].depth_m
    }

    pub fn remaining_strength_ratio_at(&self, axial_m: f64) -> f64 {
        if self.broken {
            return 0.0;
        }
        let st = self.stations[self.nearest_station(axial_m)];
        let s_eff = self.section.effective_section_modulus(st.depth_m);
        let s_full = self.section.effective_section_modulus(0.0);
        let kt = self.section.notch_stress_concentration(st.depth_m, st.root_radius_m);
        ((s_eff / s_full) / kt).clamp(0.0, 1.0)
    }

    pub fn undamaged_yield_force_n(&self, load_axial_m: f64, env: EnvironmentState) -> f64 {
        let m = self.max_moment_and_shear(load_axial_m).0;
        if m <= 1e-12 {
            f64::INFINITY
        } else {
            self.profile.effective(env).yield_strength_pa * self.section.effective_section_modulus(0.0) / m
        }
    }

    pub fn undamaged_breaking_force_n(&self, load_axial_m: f64, env: EnvironmentState) -> f64 {
        let eff = self.profile.effective(env);
        let (m, v) = self.max_moment_and_shear(load_axial_m);
        let f_bend = if m <= 1e-12 {
            f64::INFINITY
        } else {
            eff.ultimate_strength_pa * self.section.effective_section_modulus(0.0) / m
        };
        let f_shear = if v <= 1e-12 {
            f64::INFINITY
        } else {
            eff.shear_strength_pa * self.section.effective_area(0.0) / (self.section.shear_factor() * v)
        };
        f_bend.min(f_shear)
    }

    pub fn apply_static_force(
        &mut self,
        load_axial_m: f64,
        force_n: f64,
        env: EnvironmentState,
    ) -> Result<BeamOutcome, MaterialError> {
        self.check_args(load_axial_m, env)?;
        if !force_n.is_finite() || force_n < 0.0 {
            return Err(MaterialError::InvalidImpact("force_n must be finite and >= 0"));
        }
        Ok(self.resolve_load(load_axial_m, force_n, self.profile.effective(env), 0.0, 0.25, 0.45))
    }

    pub fn apply_impact(
        &mut self,
        strike_axial_m: f64,
        impact: &Impact,
        env: EnvironmentState,
    ) -> Result<BeamOutcome, MaterialError> {
        impact.validate()?;
        self.check_args(strike_axial_m, env)?;

        let eff = self.profile.effective(env);
        let e_in = impact.normal_kinetic_energy_j();
        if e_in <= 1e-12 {
            return Ok(BeamOutcome::ElasticFlex { peak_stress_pa: 0.0, max_deflection_m: 0.0 });
        }

        if let ContactShape::SharpEdge { blade_length_m, wedge_half_angle_rad, edge_radius_m } = impact.shape {
            let eff_blade = blade_length_m.min(self.section.width_m());
            let tan_t = libm::tan(wedge_half_angle_rad);
            let b_lin = eff_blade * (eff.fracture_energy_j_m2 + 2.0 * edge_radius_m * eff.hardness_pa);
            let a_quad = eff_blade * eff.hardness_pa * tan_t;
            let added =
                ((-b_lin + libm::sqrt((b_lin * b_lin + 4.0 * a_quad * e_in).max(0.0))) / (2.0 * a_quad)).max(0.0);

            let idx = self.nearest_station(strike_axial_m);
            let prev = self.stations[idx].depth_m;
            let full = self.section.depth_m();
            if added >= 5.0e-5 || prev + added >= 0.88 * full {
                let depth = (prev + added).min(full);
                self.stations[idx].depth_m = depth;
                self.stations[idx].width_m = self.stations[idx].width_m.max(2.0 * depth * tan_t);
                self.stations[idx].root_radius_m = edge_radius_m.min(self.stations[idx].root_radius_m);
                let ax = self.stations[idx].axial_m;

                if depth >= 0.88 * full {
                    return Ok(self.snap_at(ax, eff.ultimate_strength_pa, false, eff.density_kg_m3));
                }
                let f_eq =
                    libm::sqrt((2.0 * self.stiffness_at(strike_axial_m, eff.youngs_modulus_pa) * 0.05 * e_in).max(0.0));
                let (fi, _, bend, shear) = self.evaluate_stresses(strike_axial_m, f_eq, eff);
                if bend >= eff.ultimate_strength_pa || shear >= eff.shear_strength_pa {
                    return Ok(self.snap_at(
                        self.stations[fi].axial_m,
                        bend.max(shear),
                        shear >= eff.shear_strength_pa,
                        eff.density_kg_m3,
                    ));
                }
                let dh = depth - prev;
                let vol = eff_blade * dh * dh * tan_t;
                return Ok(BeamOutcome::Notched {
                    axial_m: ax,
                    added_depth_m: dh,
                    total_depth_m: depth,
                    remaining_strength_ratio: self.remaining_strength_ratio_at(strike_axial_m),
                    chip: ChipDebris {
                        axial_m: ax,
                        volume_m3: vol,
                        mass_kg: vol * eff.density_kg_m3,
                        length_along_grain_m: (3.0 * dh).min(self.length_m),
                        ejection_speed_m_s: (0.35 * impact.normal_speed_m_s()).min(12.0),
                    },
                });
            }
        }

        let f_eq = libm::sqrt((2.0 * self.stiffness_at(strike_axial_m, eff.youngs_modulus_pa) * e_in).max(0.0));
        let dent = match impact.shape {
            ContactShape::BluntSphere { radius_m: r } => {
                libm::sqrt((0.5 * e_in) / (eff.hardness_pa * PI * r)).min(0.5 * self.section.depth_m())
            }
            ContactShape::FlatFace { area_m2: a } => {
                ((0.5 * e_in) / (eff.hardness_pa * a)).min(0.5 * self.section.depth_m())
            }
            ContactShape::SharpEdge { .. } => 0.0,
        };
        Ok(self.resolve_load(strike_axial_m, f_eq, eff, dent, 0.30, 0.50))
    }

    fn check_args(&self, x: f64, env: EnvironmentState) -> Result<(), MaterialError> {
        if !x.is_finite() || x < 0.0 || x > self.length_m {
            return Err(MaterialError::InvalidImpact("axial position must lie within [0, length_m]"));
        }
        env.validate()?;
        if self.broken {
            return Err(MaterialError::InvalidGeometry("beam is already broken"));
        }
        Ok(())
    }

    fn resolve_load(
        &mut self,
        x: f64,
        force_n: f64,
        eff: EffectiveProperties,
        dent: f64,
        bend_k: f64,
        bend_cap: f64,
    ) -> BeamOutcome {
        let (fi, bi, bend, shear) = self.evaluate_stresses(x, force_n, eff);
        let shear_fail = shear >= eff.shear_strength_pa;
        if bend >= eff.ultimate_strength_pa || shear_fail {
            return self.snap_at(self.stations[fi].axial_m, bend.max(shear), shear_fail, eff.density_kg_m3);
        }
        if self.profile.class == MaterialClass::Ductile && bend > eff.yield_strength_pa {
            let db = (bend_k * (bend - eff.yield_strength_pa) / eff.ultimate_strength_pa).clamp(0.005, bend_cap);
            if self.plastic_bend_rad + db >= PI {
                return self.snap_at(self.stations[bi].axial_m, bend, false, eff.density_kg_m3);
            }
            self.plastic_bend_rad += db;
            return BeamOutcome::PlasticBend {
                axial_m: self.stations[bi].axial_m,
                permanent_bend_rad: self.plastic_bend_rad,
                peak_stress_pa: bend,
                dent_depth_m: dent,
            };
        }
        let k = self.stiffness_at(x, eff.youngs_modulus_pa);
        BeamOutcome::ElasticFlex { peak_stress_pa: bend, max_deflection_m: if k > 1e-12 { force_n / k } else { 0.0 } }
    }

    fn nearest_station(&self, axial_m: f64) -> usize {
        let f = if axial_m.is_finite() { (axial_m / self.length_m).clamp(0.0, 1.0) } else { 0.0 };
        (libm::round(f * (self.stations.len() - 1) as f64) as usize).min(self.stations.len() - 1)
    }

    fn moment_and_shear(&self, load_x: f64, x: f64) -> (f64, f64) {
        let l = self.length_m;
        let a = load_x.clamp(0.0, l);
        let b = (l - a).max(0.0);
        match self.support {
            BeamSupport::Cantilever => {
                if x <= a {
                    (a - x, 1.0)
                } else {
                    (0.0, 0.0)
                }
            }
            BeamSupport::SimplySupported => {
                if x <= a {
                    (b * x / l, b / l)
                } else {
                    (a * (l - x) / l, a / l)
                }
            }
            BeamSupport::FixedFixed => {
                let rl = b * b * (3.0 * a + b) / (l * l * l);
                let (m0, r, dx) =
                    if x <= a { (-a * b * b / (l * l), rl, x) } else { (-a * a * b / (l * l), 1.0 - rl, l - x) };
                (libm::fabs(m0 + r * dx), libm::fabs(r))
            }
        }
    }

    fn max_moment_and_shear(&self, load_x: f64) -> (f64, f64) {
        let l = self.length_m;
        let a = load_x.clamp(0.0, l);
        let b = (l - a).max(0.0);
        match self.support {
            BeamSupport::Cantilever => (a, 1.0),
            BeamSupport::SimplySupported => (a * b / l, (b / l).max(a / l)),
            BeamSupport::FixedFixed => {
                let rl = b * b * (3.0 * a + b) / (l * l * l);
                let m = (a * b * b / (l * l)).max(a * a * b / (l * l)).max(2.0 * a * a * b * b / (l * l * l));
                (m, libm::fabs(rl).max(libm::fabs(1.0 - rl)))
            }
        }
    }

    fn stiffness_at(&self, load_x: f64, e_pa: f64) -> f64 {
        let l = self.length_m;
        let i_avg = self.stations.iter().map(|s| self.section.effective_inertia(s.depth_m)).sum::<f64>()
            / self.stations.len() as f64;
        let ei = e_pa * i_avg.max(1e-12);
        match self.support {
            BeamSupport::Cantilever => 3.0 * ei / load_x.max(0.05 * l).powi(3),
            BeamSupport::SimplySupported => {
                let a = load_x.clamp(0.05 * l, 0.95 * l);
                3.0 * ei * l / (a * a * (l - a) * (l - a))
            }
            BeamSupport::FixedFixed => {
                let a = load_x.clamp(0.05 * l, 0.95 * l);
                3.0 * ei * l.powi(3) / (a.powi(3) * (l - a).powi(3))
            }
        }
    }

    fn evaluate_stresses(&self, load_x: f64, force_n: f64, eff: EffectiveProperties) -> (usize, usize, f64, f64) {
        let (mut fi, mut bi) = (self.nearest_station(load_x), self.nearest_station(load_x));
        let (mut max_b, mut max_s, mut worst) = (0.0, 0.0, 0.0);
        let sk = self.section.shear_factor();
        let stress_div = |num: f64, den: f64| {
            if num <= 0.0 {
                0.0
            } else if den > 1e-12 {
                num / den
            } else {
                f64::INFINITY
            }
        };

        for (i, st) in self.stations.iter().enumerate() {
            let (mu, vu) = self.moment_and_shear(load_x, st.axial_m);
            let kt = self.section.notch_stress_concentration(st.depth_m, st.root_radius_m);
            let bend = stress_div(kt * force_n * mu, self.section.effective_section_modulus(st.depth_m));
            let shear = stress_div(sk * force_n * vu, self.section.effective_area(st.depth_m));

            if bend > max_b {
                max_b = bend;
                bi = i;
            }
            if shear > max_s {
                max_s = shear;
            }
            let score = (bend / eff.ultimate_strength_pa).max(shear / eff.shear_strength_pa);
            if score > worst {
                worst = score;
                fi = i;
            }
        }
        (fi, bi, max_b, max_s)
    }

    fn snap_at(&mut self, break_x: f64, peak_stress_pa: f64, grain_shear_split: bool, rho: f64) -> BeamOutcome {
        self.broken = true;
        let x = break_x.clamp(0.02 * self.length_m, 0.98 * self.length_m);
        let area = self.section.effective_area(0.0);
        let pieces = [
            ChildBeamPiece { start_m: 0.0, end_m: x, mass_kg: area * x * rho, section: self.section },
            ChildBeamPiece {
                start_m: x,
                end_m: self.length_m,
                mass_kg: area * (self.length_m - x) * rho,
                section: self.section,
            },
        ];
        let splinters = if self.profile.class == MaterialClass::AnisotropicFibrous {
            let count = if grain_shear_split { 6 } else { 4 };
            let max_v = 0.20 * area * self.length_m / count as f64;
            (0..count)
                .map(|i| {
                    let frac = (i as f64 + 1.0) / (count as f64 + 1.0);
                    let len = ((2.5 + 2.0 * frac) * self.section.depth_m()).min(0.8 * self.length_m);
                    let vol = (0.015 * area * len).min(max_v);
                    ChipDebris {
                        axial_m: x,
                        volume_m3: vol,
                        mass_kg: vol * rho,
                        length_along_grain_m: len,
                        ejection_speed_m_s: 2.0 + 3.0 * frac,
                    }
                })
                .collect()
        } else {
            Vec::new()
        };
        BeamOutcome::Snapped { break_axial_m: x, peak_stress_pa, grain_shear_split, pieces, splinters }
    }
}
