use crate::error::MaterialError;
use crate::impact::{ContactShape, Impact};
use crate::profile::{EnvironmentState, MaterialClass, MaterialProfile};
use glam::DVec3;
use serde::{Deserialize, Serialize};

/// Boundary support condition for a [`StructuralBeam`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BeamSupport {
    /// Fixed at `x = 0`, free at `x = length_m` (e.g. a spar, tree branch, protruding railing post).
    Cantilever,
    /// Pinned at both ends `x = 0` and `x = length_m` (e.g. deck plank, handrail span, bridge joist).
    SimplySupported,
    /// Clamped rigidly at both ends (e.g. mortised ship frame, bolted steel girder).
    FixedFixed,
}

/// Cross-sectional geometry of a [`StructuralBeam`].
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum CrossSection {
    /// Rectangular beam of width `width_m` (perpendicular to bending plane) and depth `depth_m` (in bending plane).
    Rectangular { width_m: f64, depth_m: f64 },
    /// Solid circular beam (mast, spar, stanchion, tree trunk).
    Circular { diameter_m: f64 },
}

impl CrossSection {
    pub fn validate(&self) -> Result<(), MaterialError> {
        match *self {
            Self::Rectangular { width_m, depth_m } => {
                if !width_m.is_finite() || width_m <= 0.0 || !depth_m.is_finite() || depth_m <= 0.0 {
                    return Err(MaterialError::InvalidGeometry("rectangular width_m and depth_m must be > 0"));
                }
            }
            Self::Circular { diameter_m } => {
                if !diameter_m.is_finite() || diameter_m <= 0.0 {
                    return Err(MaterialError::InvalidGeometry("circular diameter_m must be > 0"));
                }
            }
        }
        Ok(())
    }

    /// Full undamaged depth in the bending plane, metres.
    pub fn depth_m(&self) -> f64 {
        match *self {
            Self::Rectangular { depth_m, .. } => depth_m,
            Self::Circular { diameter_m } => diameter_m,
        }
    }

    /// Effective width perpendicular to the bending plane, metres.
    pub fn width_m(&self) -> f64 {
        match *self {
            Self::Rectangular { width_m, .. } => width_m,
            Self::Circular { diameter_m } => diameter_m,
        }
    }

    /// Cross-sectional area `A` after removing a surface notch of `notch_depth_m`, m^2.
    pub fn effective_area(&self, notch_depth_m: f64) -> f64 {
        let d = self.depth_m();
        let rem = (d - notch_depth_m.max(0.0)).max(0.0);
        if rem <= 0.0 {
            return 0.0;
        }
        match *self {
            Self::Rectangular { width_m, .. } => width_m * rem,
            Self::Circular { diameter_m } => {
                // Exact circular segment remaining after removing chord cap of height `h = notch_depth_m`.
                let r = 0.5 * diameter_m;
                let h = notch_depth_m.clamp(0.0, diameter_m);
                let full = std::f64::consts::PI * r * r;
                if h <= 0.0 {
                    return full;
                }
                if h >= diameter_m {
                    return 0.0;
                }
                let cos_arg = ((r - h) / r).clamp(-1.0, 1.0);
                let cap = r * r * libm::acos(cos_arg) - (r - h) * libm::sqrt((2.0 * r * h - h * h).max(0.0));
                (full - cap).max(0.0)
            }
        }
    }

    /// Second moment of area `I` of the remaining un-notched cross-section, m^4.
    pub fn effective_inertia(&self, notch_depth_m: f64) -> f64 {
        let d = self.depth_m();
        let rem = (d - notch_depth_m.max(0.0)).max(0.0);
        if rem <= 1e-9 {
            return 0.0;
        }
        match *self {
            Self::Rectangular { width_m, .. } => width_m * rem * rem * rem / 12.0,
            Self::Circular { diameter_m } => {
                // Scale circular inertia `pi * d^4 / 64` by remaining-depth ratio cubed (conservative
                // match to notched cylinder bending resistance).
                let ratio = rem / diameter_m;
                let i_full = std::f64::consts::PI * diameter_m.powi(4) / 64.0;
                i_full * ratio * ratio * ratio
            }
        }
    }

    /// Section modulus `S = I / c` of the remaining cross-section, m^3 (`sigma_max = M / S`).
    pub fn effective_section_modulus(&self, notch_depth_m: f64) -> f64 {
        let rem = (self.depth_m() - notch_depth_m.max(0.0)).max(0.0);
        if rem <= 1e-9 {
            return 0.0;
        }
        self.effective_inertia(notch_depth_m) / (0.5 * rem)
    }

    /// Peterson-style notch stress concentration factor `K_t >= 1.0` for a sharp notch of depth `h`.
    pub fn notch_stress_concentration(&self, notch_depth_m: f64, notch_root_radius_m: f64) -> f64 {
        if notch_depth_m <= 1e-6 {
            return 1.0;
        }
        // Bounded Neuber/Peterson estimate capped at 2.8 for fibrous/ductile stress redistribution.
        let r = notch_root_radius_m.max(0.002);
        let ratio = (notch_depth_m / self.depth_m()).clamp(0.0, 0.9);
        let kt = 1.0 + 0.6 * libm::sqrt(notch_depth_m / r) * (1.0 - 0.5 * ratio);
        kt.clamp(1.0, 2.8)
    }
}

/// Localized notch / gouge cut into a beam at axial coordinate `axial_m`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BeamNotch {
    /// Distance from the `x = 0` end of the beam, metres.
    pub axial_m: f64,
    /// Cumulative cut depth into the cross-section, metres.
    pub depth_m: f64,
    /// Effective notch width along the beam axis, metres.
    pub width_m: f64,
    /// Root tip radius (controls stress concentration), metres.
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
///
/// Designed to spawn directly as a Jolt convex/box/cylinder shape (avoiding dynamic triangle-mesh
/// colliders, which Jolt forbids on moving bodies).
#[derive(Clone, Debug, PartialEq)]
pub struct ChildBeamPiece {
    /// Start coordinate along the original beam, metres.
    pub start_m: f64,
    /// End coordinate along the original beam, metres.
    pub end_m: f64,
    /// Piece mass, kg.
    pub mass_kg: f64,
    /// Original cross-section (for convex/compound physics collider sizing).
    pub section: CrossSection,
}

/// Outcome of applying an impact or static force to a [`StructuralBeam`].
#[derive(Clone, Debug, PartialEq)]
pub enum BeamOutcome {
    /// Stress stayed below yield and no notch was cut; pure elastic flex.
    ElasticFlex { peak_stress_pa: f64, max_deflection_m: f64 },
    /// Sharp-edge strike cut a localized notch (wood/metal/stone) and weakened the cross-section.
    Notched { axial_m: f64, added_depth_m: f64, total_depth_m: f64, remaining_strength_ratio: f64, chip: ChipDebris },
    /// Ductile beam yielded in bending and/or took a permanent plastic bend without snapping.
    PlasticBend { axial_m: f64, permanent_bend_rad: f64, peak_stress_pa: f64, dent_depth_m: f64 },
    /// Beam fractured dynamically at `break_axial_m` (either at the strike or a weakened notch).
    Snapped {
        break_axial_m: f64,
        peak_stress_pa: f64,
        /// `true` if shear parallel to grain triggered longitudinal splitting; `false` for flexural snap.
        grain_shear_split: bool,
        pieces: [ChildBeamPiece; 2],
        splinters: Vec<ChipDebris>,
    },
}

/// Stateful structural beam (plank, railing, mast, joist, iron bar, stone lintel) tracking
/// cumulative notches, plastic bends, and dynamic failure along its span.
#[derive(Clone, Debug)]
pub struct StructuralBeam {
    profile: MaterialProfile,
    section: CrossSection,
    length_m: f64,
    support: BeamSupport,
    grain_axis: DVec3,
    stations: Vec<BeamNotch>,
    plastic_bend_rad: f64,
    broken: bool,
}

impl StructuralBeam {
    /// Creates an undamaged structural beam discretized into `station_count` axial damage stations
    /// (minimum 5; defaults nicely around 16-32 for accurate localized notch tracking).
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
        let count = station_count.max(5);
        let stations = (0..count)
            .map(|i| {
                let axial_m = length_m * (i as f64) / ((count - 1) as f64);
                BeamNotch { axial_m, depth_m: 0.0, width_m: 0.0, root_radius_m: 0.005 }
            })
            .collect();

        Ok(Self {
            profile,
            section,
            length_m,
            support,
            grain_axis: DVec3::X,
            stations,
            plastic_bend_rad: 0.0,
            broken: false,
        })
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
        self.grain_axis
    }

    pub fn is_broken(&self) -> bool {
        self.broken
    }

    pub fn plastic_bend_rad(&self) -> f64 {
        self.plastic_bend_rad
    }

    /// Returns the cumulative notch depth at axial position `axial_m`, metres.
    pub fn notch_depth_at(&self, axial_m: f64) -> f64 {
        let idx = self.nearest_station(axial_m);
        self.stations[idx].depth_m
    }

    /// Fraction of original bending moment capacity remaining at `axial_m`, in `[0.0, 1.0]`.
    pub fn remaining_strength_ratio_at(&self, axial_m: f64) -> f64 {
        let idx = self.nearest_station(axial_m);
        let s_full = self.section.effective_section_modulus(0.0);
        let st = self.stations[idx];
        let s_eff = self.section.effective_section_modulus(st.depth_m);
        let kt = self.section.notch_stress_concentration(st.depth_m, st.root_radius_m);
        ((s_eff / s_full) / kt).clamp(0.0, 1.0)
    }

    /// Textbook Euler-Bernoulli static bending force at `load_axial_m` required to reach yield
    /// (`sigma_y`) on an undamaged beam, Newtons.
    pub fn undamaged_yield_force_n(&self, load_axial_m: f64, env: EnvironmentState) -> f64 {
        let eff = self.profile.effective(env);
        let s_full = self.section.effective_section_modulus(0.0);
        let m_per_n = self.max_moment_per_unit_force(load_axial_m);
        if m_per_n <= 1e-12 { f64::INFINITY } else { eff.yield_strength_pa * s_full / m_per_n }
    }

    /// Textbook Euler-Bernoulli static bending force at `load_axial_m` required to fracture
    /// (`ultimate_strength_pa`) on an undamaged beam, Newtons.
    pub fn undamaged_breaking_force_n(&self, load_axial_m: f64, env: EnvironmentState) -> f64 {
        let eff = self.profile.effective(env);
        let s_full = self.section.effective_section_modulus(0.0);
        let m_per_n = self.max_moment_per_unit_force(load_axial_m);
        if m_per_n <= 1e-12 { f64::INFINITY } else { eff.ultimate_strength_pa * s_full / m_per_n }
    }

    /// Applies a steady/quasi-static transverse force `force_n` at `load_axial_m` and evaluates
    /// elastic deflection, ductile bending, or fracture across every station (including notches).
    pub fn apply_static_force(
        &mut self,
        load_axial_m: f64,
        force_n: f64,
        env: EnvironmentState,
    ) -> Result<BeamOutcome, MaterialError> {
        if !load_axial_m.is_finite() || load_axial_m < 0.0 || load_axial_m > self.length_m {
            return Err(MaterialError::InvalidImpact("load_axial_m must lie within [0, length_m]"));
        }
        if !force_n.is_finite() || force_n < 0.0 {
            return Err(MaterialError::InvalidImpact("force_n must be finite and >= 0"));
        }
        if !env.wetness.is_finite() || !env.temperature_c.is_finite() {
            return Err(MaterialError::InvalidImpact("environment wetness and temperature_c must be finite"));
        }
        if self.broken {
            return Err(MaterialError::InvalidGeometry("beam is already broken"));
        }

        let eff = self.profile.effective(env);
        let (worst_idx, peak_bend_stress, peak_shear_stress) = self.evaluate_stresses(load_axial_m, force_n);
        let k_beam = self.bending_stiffness_at(load_axial_m, eff.youngs_modulus_pa);
        let max_deflection_m = if k_beam > 1e-12 { force_n / k_beam } else { 0.0 };

        let grain_shear_failed = peak_shear_stress >= eff.shear_strength_pa;
        let flex_failed = peak_bend_stress >= eff.ultimate_strength_pa;
        if flex_failed || grain_shear_failed {
            let break_x = self.stations[worst_idx].axial_m;
            return Ok(self.snap_at(
                break_x,
                peak_bend_stress.max(peak_shear_stress),
                grain_shear_failed,
                eff.density_kg_m3,
            ));
        }

        if self.profile.class == MaterialClass::Ductile && peak_bend_stress > eff.yield_strength_pa {
            let over = (peak_bend_stress - eff.yield_strength_pa) / eff.ultimate_strength_pa;
            let added_bend = (0.25 * over).clamp(0.005, 0.45);
            self.plastic_bend_rad += added_bend;
            return Ok(BeamOutcome::PlasticBend {
                axial_m: self.stations[worst_idx].axial_m,
                permanent_bend_rad: self.plastic_bend_rad,
                peak_stress_pa: peak_bend_stress,
                dent_depth_m: 0.0,
            });
        }

        Ok(BeamOutcome::ElasticFlex { peak_stress_pa: peak_bend_stress, max_deflection_m })
    }

    /// Applies a physical dynamic [`Impact`] at `strike_axial_m` along the beam.
    ///
    /// Sharp-edge strikes on wood/metals cut localized notches and weaken the cross-section
    /// cumulatively; blunt/broad strikes (or heavy strikes on weakened beams) bend or snap the beam
    /// via Euler-Bernoulli mechanics.
    pub fn apply_impact(
        &mut self,
        strike_axial_m: f64,
        impact: &Impact,
        env: EnvironmentState,
    ) -> Result<BeamOutcome, MaterialError> {
        impact.validate()?;
        if !strike_axial_m.is_finite() || strike_axial_m < 0.0 || strike_axial_m > self.length_m {
            return Err(MaterialError::InvalidImpact("strike_axial_m must lie within [0, length_m]"));
        }
        if !env.wetness.is_finite() || !env.temperature_c.is_finite() {
            return Err(MaterialError::InvalidImpact("environment wetness and temperature_c must be finite"));
        }
        if self.broken {
            return Err(MaterialError::InvalidGeometry("beam is already broken"));
        }

        let eff = self.profile.effective(env);
        let energy_j = impact.normal_kinetic_energy_j();
        if energy_j <= 1e-12 {
            return Ok(BeamOutcome::ElasticFlex { peak_stress_pa: 0.0, max_deflection_m: 0.0 });
        }

        // 1. Sharp-edge localized cutting/notching (e.g. hatchet/axe chopping a wooden railing or beam).
        if let ContactShape::SharpEdge { blade_length_m, wedge_half_angle_rad, edge_radius_m } = impact.shape {
            let effective_blade = blade_length_m.min(self.section.width_m());
            let tan_theta = libm::tan(wedge_half_angle_rad);
            // Cutting work balance: E_cut(h) = a*h^2 + b*h
            //   b = L * (G_c + 2 * r_edge * H)  (fiber severance + blunt tip crushing)
            //   a = L * H * tan(theta)           (lateral wedge displacement)
            let b_lin = effective_blade * (eff.fracture_energy_j_m2 + 2.0 * edge_radius_m * eff.hardness_pa);
            let a_quad = effective_blade * eff.hardness_pa * tan_theta;
            let disc = b_lin * b_lin + 4.0 * a_quad * energy_j;
            let added_depth = ((-b_lin + libm::sqrt(disc.max(0.0))) / (2.0 * a_quad)).max(0.0);

            let idx = self.nearest_station(strike_axial_m);
            let prev_depth = self.stations[idx].depth_m;
            let full_depth = self.section.depth_m();
            let new_depth = (prev_depth + added_depth).min(full_depth);
            self.stations[idx].depth_m = new_depth;
            self.stations[idx].width_m = self.stations[idx].width_m.max(2.0 * new_depth * tan_theta);
            self.stations[idx].root_radius_m = edge_radius_m.min(self.stations[idx].root_radius_m);

            // If the blade cut almost all the way through (>= 88% of cross-section), sever cleanly.
            if new_depth >= 0.88 * full_depth {
                return Ok(self.snap_at(
                    self.stations[idx].axial_m,
                    eff.ultimate_strength_pa,
                    false,
                    eff.density_kg_m3,
                ));
            }

            // Check whether the remaining beam also snaps from the residual bending shock
            // (a sharp blade absorbs ~95% of kinetic energy in local fiber cutting; ~5% excites global flex).
            let k_beam = self.bending_stiffness_at(strike_axial_m, eff.youngs_modulus_pa);
            let f_eq = libm::sqrt((2.0 * k_beam * 0.05 * energy_j).max(0.0));
            let (worst_idx, peak_bend, peak_shear) = self.evaluate_stresses(strike_axial_m, f_eq);
            if peak_bend >= eff.ultimate_strength_pa || peak_shear >= eff.shear_strength_pa {
                let break_x = self.stations[worst_idx].axial_m;
                return Ok(self.snap_at(
                    break_x,
                    peak_bend.max(peak_shear),
                    peak_shear >= eff.shear_strength_pa,
                    eff.density_kg_m3,
                ));
            }

            // Otherwise, record localized notch + ejected wood/metal chip.
            let chip_vol = effective_blade * added_depth * added_depth * tan_theta;
            let chip_mass = (chip_vol * eff.density_kg_m3).max(1e-5);
            let chip_speed = (0.35 * impact.normal_speed_m_s()).min(12.0);
            let chip = ChipDebris {
                axial_m: self.stations[idx].axial_m,
                volume_m3: chip_vol,
                mass_kg: chip_mass,
                length_along_grain_m: (3.0 * added_depth).max(0.01),
                ejection_speed_m_s: chip_speed,
            };
            return Ok(BeamOutcome::Notched {
                axial_m: self.stations[idx].axial_m,
                added_depth_m: new_depth - prev_depth,
                total_depth_m: new_depth,
                remaining_strength_ratio: self.remaining_strength_ratio_at(strike_axial_m),
                chip,
            });
        }

        // 2. Blunt or broad impact -> equivalent dynamic Euler-Bernoulli peak load `F_eq = sqrt(2 * k * E_k)`.
        let k_beam = self.bending_stiffness_at(strike_axial_m, eff.youngs_modulus_pa);
        let f_eq = libm::sqrt((2.0 * k_beam * energy_j).max(0.0));
        let (worst_idx, peak_bend, peak_shear) = self.evaluate_stresses(strike_axial_m, f_eq);
        let max_deflection_m = if k_beam > 1e-12 { f_eq / k_beam } else { 0.0 };

        if peak_bend >= eff.ultimate_strength_pa || peak_shear >= eff.shear_strength_pa {
            let break_x = self.stations[worst_idx].axial_m;
            return Ok(self.snap_at(
                break_x,
                peak_bend.max(peak_shear),
                peak_shear >= eff.shear_strength_pa,
                eff.density_kg_m3,
            ));
        }

        // Ductile metal beam: permanent plastic bend + local contact dent above yield.
        if self.profile.class == MaterialClass::Ductile && peak_bend > eff.yield_strength_pa {
            let over = (peak_bend - eff.yield_strength_pa) / eff.ultimate_strength_pa;
            let added_bend = (0.30 * over).clamp(0.005, 0.50);
            self.plastic_bend_rad += added_bend;
            let dent_depth_m = match impact.shape {
                ContactShape::BluntSphere { radius_m } => {
                    libm::sqrt((0.5 * energy_j) / (eff.hardness_pa * std::f64::consts::PI * radius_m))
                        .min(0.5 * self.section.depth_m())
                }
                ContactShape::FlatFace { area_m2 } => {
                    ((0.5 * energy_j) / (eff.hardness_pa * area_m2)).min(0.5 * self.section.depth_m())
                }
                ContactShape::SharpEdge { .. } => 0.0,
            };
            return Ok(BeamOutcome::PlasticBend {
                axial_m: self.stations[worst_idx].axial_m,
                permanent_bend_rad: self.plastic_bend_rad,
                peak_stress_pa: peak_bend,
                dent_depth_m,
            });
        }

        Ok(BeamOutcome::ElasticFlex { peak_stress_pa: peak_bend, max_deflection_m })
    }

    fn nearest_station(&self, axial_m: f64) -> usize {
        let frac = (axial_m / self.length_m).clamp(0.0, 1.0);
        let idx = libm::round(frac * ((self.stations.len() - 1) as f64)) as usize;
        idx.min(self.stations.len() - 1)
    }

    /// Bending moment `M(x)` and shear `V(x)` per Newton of transverse load applied at `a = load_axial_m`.
    fn moment_and_shear_per_unit_force(&self, load_axial_m: f64, x: f64) -> (f64, f64) {
        let l = self.length_m;
        let a = load_axial_m.clamp(0.0, l);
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
                // Textbook fixed-fixed beam reactions & end moments:
                // M_left = -a * b^2 / L^2, R_left = b^2 * (3a + b) / L^3.
                let r_left = b * b * (3.0 * a + b) / (l * l * l);
                let m_left = -a * b * b / (l * l);
                if x <= a {
                    (libm::fabs(m_left + r_left * x), libm::fabs(r_left))
                } else {
                    let r_right = 1.0 - r_left;
                    let m_right = -a * a * b / (l * l);
                    (libm::fabs(m_right + r_right * (l - x)), libm::fabs(r_right))
                }
            }
        }
    }

    fn max_moment_per_unit_force(&self, load_axial_m: f64) -> f64 {
        let l = self.length_m;
        let a = load_axial_m.clamp(0.0, l);
        let b = (l - a).max(0.0);
        match self.support {
            BeamSupport::Cantilever => a,
            BeamSupport::SimplySupported => a * b / l,
            BeamSupport::FixedFixed => {
                let m_left = a * b * b / (l * l);
                let m_right = a * a * b / (l * l);
                let m_load = 2.0 * a * a * b * b / (l * l * l);
                m_left.max(m_right).max(m_load)
            }
        }
    }

    /// Equivalent Euler-Bernoulli transverse spring stiffness `k = F / delta` at `load_axial_m`, N/m.
    fn bending_stiffness_at(&self, load_axial_m: f64, youngs_modulus_pa: f64) -> f64 {
        let l = self.length_m;
        let a = load_axial_m.clamp(0.05 * l, 0.95 * l);
        let b = (l - a).max(0.05 * l);
        // Average effective inertia weighted slightly toward the strike station.
        let i_avg = self.stations.iter().map(|s| self.section.effective_inertia(s.depth_m)).sum::<f64>()
            / (self.stations.len() as f64);
        let ei = youngs_modulus_pa * i_avg.max(1e-12);
        match self.support {
            BeamSupport::Cantilever => 3.0 * ei / (a * a * a),
            BeamSupport::SimplySupported => 3.0 * ei * l / (a * a * b * b),
            BeamSupport::FixedFixed => 3.0 * ei * l * l * l / (a * a * a * b * b * b),
        }
    }

    /// Evaluates bending stress (including notch stress concentration) and shear stress across all stations.
    fn evaluate_stresses(&self, load_axial_m: f64, force_n: f64) -> (usize, f64, f64) {
        let mut worst_idx = self.nearest_station(load_axial_m);
        let mut worst_ratio = 0.0;
        let mut peak_bend = 0.0;
        let mut peak_shear = 0.0;

        for (i, st) in self.stations.iter().enumerate() {
            let (m_unit, v_unit) = self.moment_and_shear_per_unit_force(load_axial_m, st.axial_m);
            let m = force_n * m_unit;
            let v = force_n * v_unit;
            let s_eff = self.section.effective_section_modulus(st.depth_m);
            let a_eff = self.section.effective_area(st.depth_m);
            let kt = self.section.notch_stress_concentration(st.depth_m, st.root_radius_m);

            let bend = if s_eff > 1e-12 { kt * m / s_eff } else { f64::INFINITY };
            let shear = if a_eff > 1e-12 { 1.5 * v / a_eff } else { f64::INFINITY };

            let score = (bend / self.profile.ultimate_strength_pa).max(shear / self.profile.shear_strength_pa);
            if score > worst_ratio {
                worst_ratio = score;
                worst_idx = i;
                peak_bend = bend;
                peak_shear = shear;
            }
        }
        (worst_idx, peak_bend, peak_shear)
    }

    fn snap_at(
        &mut self,
        break_axial_m: f64,
        peak_stress_pa: f64,
        grain_shear_split: bool,
        density_kg_m3: f64,
    ) -> BeamOutcome {
        self.broken = true;
        let x = break_axial_m.clamp(0.02 * self.length_m, 0.98 * self.length_m);
        let area = self.section.effective_area(0.0);
        let left = ChildBeamPiece { start_m: 0.0, end_m: x, mass_kg: area * x * density_kg_m3, section: self.section };
        let right = ChildBeamPiece {
            start_m: x,
            end_m: self.length_m,
            mass_kg: area * (self.length_m - x) * density_kg_m3,
            section: self.section,
        };

        // Anisotropic fibrous wood produces long grain-aligned splinters; metals/stone produce fewer blunt fragments.
        let splinters = if self.profile.class == MaterialClass::AnisotropicFibrous {
            let count = if grain_shear_split { 6 } else { 4 };
            let d = self.section.depth_m();
            (0..count)
                .map(|i| {
                    let frac = (i as f64 + 1.0) / (count as f64 + 1.0);
                    let len = (2.5 + 2.0 * frac) * d;
                    let vol = 0.015 * area * len;
                    ChipDebris {
                        axial_m: x,
                        volume_m3: vol,
                        mass_kg: vol * density_kg_m3,
                        length_along_grain_m: len,
                        ejection_speed_m_s: 2.0 + 3.0 * frac,
                    }
                })
                .collect()
        } else {
            Vec::new()
        };

        BeamOutcome::Snapped { break_axial_m: x, peak_stress_pa, grain_shear_split, pieces: [left, right], splinters }
    }
}
