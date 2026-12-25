//! RON-serializable hull, compartment, bulkhead opening, breach, pump, and patch definitions.
//!
//! All coordinates are in the hull-local right-handed Y-up frame (metres):
//! - `+X` = starboard, `-X` = port
//! - `+Y` = up from keel baseline (`y = 0` at keel, `y = depth_m` at freeboard/weather deck)
//! - `-Z` = forward (bow), `+Z` = aft (stern)

use core::f64::consts::PI;

use eng_core::{DVec3, WATER_DENSITY};
use serde::{Deserialize, Serialize};

use crate::error::{
    FloodError, check_finite, check_non_negative, check_positive, check_unit_closed, check_unit_open_closed,
    check_vec3_finite,
};

/// Default sharp-edged orifice discharge coefficient (`C_d`) for timber/steel hull breaches
/// and bulkhead openings (Munson et al., *Fundamentals of Fluid Mechanics*).
pub const DEFAULT_DISCHARGE_COEFF: f64 = 0.62;

/// Prismatic floodable compartment inside a vessel's hull.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CompartmentSpec {
    pub name: String,
    /// Minimum local corner `(port_x, floor_y, bow_z)` in metres.
    pub min_m: DVec3,
    /// Maximum local corner `(stbd_x, ceiling_y, stern_z)` in metres.
    pub max_m: DVec3,
    /// Permeability `mu` in `(0, 1]`: fraction of gross volume available to floodwater
    /// (e.g., `0.95` empty hold, `0.85` gun deck, `0.80` cargo/berthing).
    pub permeability: f64,
}

impl CompartmentSpec {
    pub fn validate(&self, index: usize) -> Result<(), FloodError> {
        let prefix = format!("compartments[{index}]");
        check_vec3_finite(&format!("{prefix}.min_m"), self.min_m)?;
        check_vec3_finite(&format!("{prefix}.max_m"), self.max_m)?;
        if self.max_m.x <= self.min_m.x {
            return Err(FloodError::InvalidGeometry {
                field: format!("{prefix}.x"),
                reason: format!("max_m.x ({}) must be > min_m.x ({})", self.max_m.x, self.min_m.x),
            });
        }
        if self.max_m.y <= self.min_m.y {
            return Err(FloodError::InvalidGeometry {
                field: format!("{prefix}.y"),
                reason: format!("max_m.y ({}) must be > min_m.y ({})", self.max_m.y, self.min_m.y),
            });
        }
        if self.max_m.z <= self.min_m.z {
            return Err(FloodError::InvalidGeometry {
                field: format!("{prefix}.z"),
                reason: format!("max_m.z ({}) must be > min_m.z ({})", self.max_m.z, self.min_m.z),
            });
        }
        check_unit_open_closed(format!("{prefix}.permeability"), self.permeability)?;
        Ok(())
    }

    /// Transverse breadth `b` (X extent), metres.
    #[inline]
    pub fn width_x(&self) -> f64 {
        self.max_m.x - self.min_m.x
    }

    /// Vertical height `H` (Y extent), metres.
    #[inline]
    pub fn height_y(&self) -> f64 {
        self.max_m.y - self.min_m.y
    }

    /// Longitudinal length `l` (Z extent), metres.
    #[inline]
    pub fn length_z(&self) -> f64 {
        self.max_m.z - self.min_m.z
    }

    /// Compartment floor elevation above keel baseline, metres.
    #[inline]
    pub fn floor_y_m(&self) -> f64 {
        self.min_m.y
    }

    /// Compartment deckhead/ceiling elevation above keel baseline, metres.
    #[inline]
    pub fn ceiling_y_m(&self) -> f64 {
        self.max_m.y
    }

    /// Geometric center of the compartment in hull-local coordinates, metres.
    #[inline]
    pub fn center_m(&self) -> DVec3 {
        0.5 * (self.min_m + self.max_m)
    }

    /// Gross horizontal plan area `b * l`, square metres.
    #[inline]
    pub fn gross_plan_area_m2(&self) -> f64 {
        self.width_x() * self.length_z()
    }

    /// Net floodable horizontal plan area `mu * b * l`, square metres.
    #[inline]
    pub fn net_plan_area_m2(&self) -> f64 {
        self.permeability * self.gross_plan_area_m2()
    }

    /// Maximum floodwater volume `mu * b * H * l`, cubic metres.
    #[inline]
    pub fn max_flood_volume_m3(&self) -> f64 {
        self.net_plan_area_m2() * self.height_y()
    }

    /// Unweighted transverse second moment of area of the rectangular free surface `l * b^3 / 12`, m^4.
    #[inline]
    pub fn transverse_free_surface_inertia_m4(&self) -> f64 {
        let b = self.width_x();
        self.length_z() * b * b * b / 12.0
    }

    /// Unweighted longitudinal second moment of area of the rectangular free surface `b * l^3 / 12`, m^4.
    #[inline]
    pub fn longitudinal_free_surface_inertia_m4(&self) -> f64 {
        let l = self.length_z();
        self.width_x() * l * l * l / 12.0
    }

    /// Fill fraction in `[0, 1]` for a given water volume in cubic metres.
    #[inline]
    pub fn fill_fraction(&self, volume_m3: f64) -> f64 {
        let max_v = self.max_flood_volume_m3();
        if max_v <= 0.0 { 0.0 } else { (volume_m3 / max_v).clamp(0.0, 1.0) }
    }

    /// Upright water depth above `floor_y_m()` in metres for a given water volume.
    #[inline]
    pub fn water_depth_m(&self, volume_m3: f64) -> f64 {
        let a_net = self.net_plan_area_m2();
        if a_net <= 0.0 { 0.0 } else { (volume_m3 / a_net).clamp(0.0, self.height_y()) }
    }

    /// Local Y elevation of the upright water surface inside this compartment, metres.
    #[inline]
    pub fn water_surface_y_local(&self, volume_m3: f64) -> f64 {
        self.min_m.y + self.water_depth_m(volume_m3)
    }

    /// Center of gravity of the upright water slab inside this compartment, hull-local metres.
    #[inline]
    pub fn water_cg_local(&self, volume_m3: f64) -> DVec3 {
        let c = self.center_m();
        let depth = self.water_depth_m(volume_m3);
        DVec3::new(c.x, self.min_m.y + 0.5 * depth, c.z)
    }

    /// World-space elevation (`+Y`, metres) of the horizontal water surface inside this
    /// compartment at a given vessel `pose`, plus effective horizontal plan area `dV/dy` (`m^2`).
    ///
    /// Uses the exact box support function along world `+Y`: reduces identically to
    /// `floor_world_y + depth` when upright and stays smooth and singularity-free at any heel/trim.
    #[inline]
    pub fn water_surface_world_y_and_area(&self, volume_m3: f64, pose: eng_core::Pose) -> (f64, f64) {
        let center_y = pose.point_to_world(self.center_m()).y;
        let local_up = pose.rotation.inverse() * DVec3::Y;
        let half = 0.5 * (self.max_m - self.min_m);
        let half_span =
            half.x * libm::fabs(local_up.x) + half.y * libm::fabs(local_up.y) + half.z * libm::fabs(local_up.z);
        let span = (2.0 * half_span).max(1e-9);
        let y_min = center_y - half_span;
        let fill = self.fill_fraction(volume_m3);
        (y_min + fill * span, self.max_flood_volume_m3() / span)
    }

    /// World-space elevation (`+Y`, metres) of the horizontal water surface inside this compartment.
    #[inline]
    pub fn water_surface_world_y(&self, volume_m3: f64, pose: eng_core::Pose) -> f64 {
        self.water_surface_world_y_and_area(volume_m3, pose).0
    }
}

/// Internal doorway, hatch, limber hole, or scupper connecting two compartments.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BulkheadOpening {
    pub name: String,
    pub from: usize,
    pub to: usize,
    /// Elevation of the bottom sill of the opening above keel baseline, metres.
    pub sill_y_m: f64,
    /// Full open cross-sectional area, square metres.
    pub area_m2: f64,
    /// Orifice discharge coefficient `C_d` in `(0, 1]` (typically `0.62`).
    pub discharge_coeff: f64,
    /// Fraction open in `[0, 1]` (`0.0` = watertight closed, `1.0` = fully open).
    pub open_fraction: f64,
}

impl BulkheadOpening {
    pub fn validate(&self, index: usize, compartment_count: usize) -> Result<(), FloodError> {
        let prefix = format!("openings[{index}]");
        if self.from >= compartment_count {
            return Err(FloodError::InvalidCompartment { index: self.from, count: compartment_count });
        }
        if self.to >= compartment_count {
            return Err(FloodError::InvalidCompartment { index: self.to, count: compartment_count });
        }
        if self.from == self.to {
            return Err(FloodError::SelfConnection { name: self.name.clone(), index: self.from });
        }
        check_finite(format!("{prefix}.sill_y_m"), self.sill_y_m)?;
        check_positive(format!("{prefix}.area_m2"), self.area_m2)?;
        check_unit_open_closed(format!("{prefix}.discharge_coeff"), self.discharge_coeff)?;
        check_unit_closed(format!("{prefix}.open_fraction"), self.open_fraction)?;
        Ok(())
    }

    /// Effective open cross-sectional area `area_m2 * open_fraction`, square metres.
    #[inline]
    pub fn effective_area_m2(&self) -> f64 {
        self.area_m2 * self.open_fraction
    }
}

/// Dynamic hull breach opening a compartment to the external sea.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Breach {
    /// Target compartment index.
    pub compartment: usize,
    /// Breach center in hull-local coordinates, metres.
    pub local_pos: DVec3,
    /// Unpatched hole area, square metres.
    pub area_m2: f64,
    /// Orifice discharge coefficient `C_d` in `(0, 1]` (typically `0.62`).
    pub discharge_coeff: f64,
    /// Fraction plugged by carpenters in `[0, 1]` (`0.0` = wide open, `1.0` = sealed).
    pub plugged_fraction: f64,
}

impl Breach {
    /// Creates a circular breach from a perforation radius (e.g., `eng-material` cannon hole).
    pub fn from_hole_radius(
        compartment: usize,
        local_pos: DVec3,
        hole_radius_m: f64,
        discharge_coeff: f64,
    ) -> Result<Self, FloodError> {
        check_positive("breach.hole_radius_m", hole_radius_m)?;
        let breach = Self {
            compartment,
            local_pos,
            area_m2: PI * hole_radius_m * hole_radius_m,
            discharge_coeff,
            plugged_fraction: 0.0,
        };
        check_vec3_finite("breach.local_pos", breach.local_pos)?;
        check_unit_open_closed("breach.discharge_coeff", breach.discharge_coeff)?;
        Ok(breach)
    }

    pub fn validate(&self, compartment_count: usize) -> Result<(), FloodError> {
        if self.compartment >= compartment_count {
            return Err(FloodError::InvalidCompartment { index: self.compartment, count: compartment_count });
        }
        check_vec3_finite("breach.local_pos", self.local_pos)?;
        check_positive("breach.area_m2", self.area_m2)?;
        check_unit_open_closed("breach.discharge_coeff", self.discharge_coeff)?;
        check_unit_closed("breach.plugged_fraction", self.plugged_fraction)?;
        Ok(())
    }

    /// Remaining open hole area `area_m2 * (1 - plugged_fraction)`, square metres.
    #[inline]
    pub fn effective_area_m2(&self) -> f64 {
        self.area_m2 * (1.0 - self.plugged_fraction).max(0.0)
    }
}

/// Bilge pump installed inside a compartment.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PumpSpec {
    pub name: String,
    pub compartment: usize,
    /// Maximum volumetric pumping rate overboard, cubic metres per second.
    pub max_rate_m3_s: f64,
    /// Whether the pump is currently running.
    pub active: bool,
    /// Operating power/manning fraction in `[0, 1]`.
    pub power_fraction: f64,
}

impl PumpSpec {
    pub fn validate(&self, index: usize, compartment_count: usize) -> Result<(), FloodError> {
        let prefix = format!("pumps[{index}]");
        if self.compartment >= compartment_count {
            return Err(FloodError::InvalidCompartment { index: self.compartment, count: compartment_count });
        }
        check_non_negative(format!("{prefix}.max_rate_m3_s"), self.max_rate_m3_s)?;
        check_unit_closed(format!("{prefix}.power_fraction"), self.power_fraction)?;
        Ok(())
    }

    /// Current pumping rate in cubic metres per second (`0.0` if inactive).
    #[inline]
    pub fn effective_rate_m3_s(&self) -> f64 {
        if self.active { self.max_rate_m3_s * self.power_fraction } else { 0.0 }
    }
}

/// Ongoing carpenter repair job progressively plugging a hull breach.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PatchJob {
    /// Identifier of the breach being patched.
    pub breach_id: u64,
    /// Rate at which `plugged_fraction` increases, per second (`> 0`).
    pub plug_rate_per_s: f64,
    /// Target `plugged_fraction` in `(0, 1]` at which the patch job completes.
    pub target_plugged_fraction: f64,
}

impl PatchJob {
    pub fn validate(&self) -> Result<(), FloodError> {
        check_positive("patch_job.plug_rate_per_s", self.plug_rate_per_s)?;
        check_unit_open_closed("patch_job.target_plugged_fraction", self.target_plugged_fraction)?;
        Ok(())
    }
}

/// Complete hydrostatic and compartment specification of a vessel.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HullSpec {
    pub name: String,
    /// Dry/intact lightship mass (hull, rigging, guns, stores, ballast), kilograms.
    pub lightship_mass_kg: f64,
    /// Lightship center of gravity in hull-local coordinates `(TCG, KG, LCG)`, metres.
    pub lightship_cg_m: DVec3,
    /// Lightship principal moments of inertia `(Ixx pitch, Iyy yaw, Izz roll)` about lightship CG, kg*m^2.
    pub lightship_inertia_kg_m2: DVec3,
    /// Waterline length `L_wl`, metres.
    pub length_m: f64,
    /// Waterline beam `B_wl`, metres.
    pub beam_m: f64,
    /// Moulded depth `D` from keel (`y = 0`) to weather/freeboard deck, metres.
    pub depth_m: f64,
    /// Waterplane area coefficient `C_wp = A_wp / (L * B)` in `(0, 1]`.
    pub waterplane_coeff: f64,
    /// Block coefficient `C_b = V_0 / (L * B * T_0)` in `(0, 1]`.
    pub block_coeff: f64,
    /// Transverse waterplane inertia coefficient `C_IT = I_wp_T / (L * B^3 / 12)` in `(0, 1]`.
    pub transverse_inertia_coeff: f64,
    /// Longitudinal waterplane inertia coefficient `C_IL = I_wp_L / (B * L^3 / 12)` in `(0, 1]`.
    pub longitudinal_inertia_coeff: f64,
    /// Longitudinal center of flotation (LCF) Z coordinate in hull-local frame, metres (`0.0` amidships).
    pub lcf_z_m: f64,
    /// Water density `rho_w`, kg/m^3 (`1025.0` seawater, `1000.0` freshwater).
    pub water_density_kg_m3: f64,
    /// Internal floodable compartments.
    pub compartments: Vec<CompartmentSpec>,
    /// Internal bulkhead openings, hatches, doors, and limber holes.
    pub openings: Vec<BulkheadOpening>,
    /// Installed bilge pumps.
    pub pumps: Vec<PumpSpec>,
}

impl HullSpec {
    /// Parses and validates a `HullSpec` from a RON string.
    pub fn from_ron(text: &str) -> Result<Self, FloodError> {
        let spec: Self = ron::from_str(text)?;
        spec.validate()?;
        Ok(spec)
    }

    /// Serializes this `HullSpec` to pretty-printed RON.
    pub fn to_ron(&self) -> Result<String, FloodError> {
        let pretty = ron::ser::PrettyConfig::new().struct_names(true).separate_tuple_members(true);
        Ok(ron::ser::to_string_pretty(self, pretty)?)
    }

    /// Validates all fields, rejecting NaNs, infinities, out-of-range values, and bad indices.
    pub fn validate(&self) -> Result<(), FloodError> {
        check_positive("lightship_mass_kg", self.lightship_mass_kg)?;
        check_vec3_finite("lightship_cg_m", self.lightship_cg_m)?;
        check_non_negative("lightship_cg_m.y", self.lightship_cg_m.y)?;
        check_vec3_finite("lightship_inertia_kg_m2", self.lightship_inertia_kg_m2)?;
        check_positive("lightship_inertia_kg_m2.x", self.lightship_inertia_kg_m2.x)?;
        check_positive("lightship_inertia_kg_m2.y", self.lightship_inertia_kg_m2.y)?;
        check_positive("lightship_inertia_kg_m2.z", self.lightship_inertia_kg_m2.z)?;
        check_positive("length_m", self.length_m)?;
        check_positive("beam_m", self.beam_m)?;
        check_positive("depth_m", self.depth_m)?;
        check_unit_open_closed("waterplane_coeff", self.waterplane_coeff)?;
        check_unit_open_closed("block_coeff", self.block_coeff)?;
        check_unit_open_closed("transverse_inertia_coeff", self.transverse_inertia_coeff)?;
        check_unit_open_closed("longitudinal_inertia_coeff", self.longitudinal_inertia_coeff)?;
        check_finite("lcf_z_m", self.lcf_z_m)?;
        if libm::fabs(self.lcf_z_m) > 0.5 * self.length_m {
            return Err(FloodError::OutOfRange {
                field: "lcf_z_m".to_string(),
                value: self.lcf_z_m,
                expected: "within [-length_m / 2, length_m / 2]",
            });
        }
        check_positive("water_density_kg_m3", self.water_density_kg_m3)?;

        if self.compartments.is_empty() {
            return Err(FloodError::InvalidGeometry {
                field: "compartments".to_string(),
                reason: "hull must define at least one compartment".to_string(),
            });
        }
        for (i, c) in self.compartments.iter().enumerate() {
            c.validate(i)?;
        }
        let count = self.compartments.len();
        for (i, o) in self.openings.iter().enumerate() {
            o.validate(i, count)?;
        }
        for (i, p) in self.pumps.iter().enumerate() {
            p.validate(i, count)?;
        }
        Ok(())
    }

    /// Waterplane area `A_wp = C_wp * L * B`, square metres.
    #[inline]
    pub fn waterplane_area_m2(&self) -> f64 {
        self.waterplane_coeff * self.length_m * self.beam_m
    }

    /// Transverse waterplane second moment of area `I_wp_T = C_IT * L * B^3 / 12`, m^4.
    #[inline]
    pub fn transverse_waterplane_inertia_m4(&self) -> f64 {
        let b = self.beam_m;
        self.transverse_inertia_coeff * self.length_m * b * b * b / 12.0
    }

    /// Longitudinal waterplane second moment of area `I_wp_L = C_IL * B * L^3 / 12`, m^4.
    #[inline]
    pub fn longitudinal_waterplane_inertia_m4(&self) -> f64 {
        let l = self.length_m;
        self.longitudinal_inertia_coeff * self.beam_m * l * l * l / 12.0
    }

    /// Intact displaced volume `V_0 = lightship_mass_kg / water_density_kg_m3`, cubic metres.
    #[inline]
    pub fn intact_displaced_volume_m3(&self) -> f64 {
        self.lightship_mass_kg / self.water_density_kg_m3
    }

    /// Intact upright draft `T_0 = V_0 / (C_b * L * B)`, metres.
    #[inline]
    pub fn intact_draft_m(&self) -> f64 {
        self.intact_displaced_volume_m3() / (self.block_coeff * self.length_m * self.beam_m)
    }

    /// Intact upright freeboard `D - T_0`, metres.
    #[inline]
    pub fn intact_freeboard_m(&self) -> f64 {
        self.depth_m - self.intact_draft_m()
    }

    /// Intact center of buoyancy `KB_0` via Morrish's formula:
    /// `KB_0 = T_0 * (5/6 - C_b / (3 * C_wp))`.
    /// Exact for both rectangular box barges (`KB_0 = T_0 / 2`) and triangular prisms (`KB_0 = 2 T_0 / 3`).
    #[inline]
    pub fn intact_kb_m(&self) -> f64 {
        let t0 = self.intact_draft_m();
        t0 * (5.0 / 6.0 - self.block_coeff / (3.0 * self.waterplane_coeff))
    }

    /// Looks up a compartment index by name.
    pub fn compartment_index(&self, name: &str) -> Option<usize> {
        self.compartments.iter().position(|c| c.name == name)
    }
}

/// Rectangular 30 m x 10 m x 4 m three-compartment box barge for exact analytical textbook checks.
///
/// Key intact hydrostatics (`rho_w = 1025 kg/m^3`):
/// - `A_wp = 300.0 m^2`, `lightship_mass_kg = 461_250.0 kg` -> exact intact draft `T_0 = 1.500 m`
/// - `KB_0 = 0.750 m`, `BM_T_0 = B^2 / (12 T_0) = 5.5556 m`, `KG_0 = 1.800 m`, `GM_T_0 = 4.5056 m`
/// - Reserve buoyancy to deck immersion (`T = 4.0 m`): `768_750 kg` (`750 m^3`)
pub fn three_compartment_barge() -> HullSpec {
    let mass = 461_250.0;
    let l = 30.0;
    let b = 10.0;
    let d = 4.0;
    let inertia =
        DVec3::new(mass * (d * d + l * l) / 12.0, mass * (b * b + l * l) / 12.0, mass * (b * b + d * d) / 12.0);
    let spec = HullSpec {
        name: "three_compartment_barge".to_string(),
        lightship_mass_kg: mass,
        lightship_cg_m: DVec3::new(0.0, 1.8, 0.0),
        lightship_inertia_kg_m2: inertia,
        length_m: l,
        beam_m: b,
        depth_m: d,
        waterplane_coeff: 1.0,
        block_coeff: 1.0,
        transverse_inertia_coeff: 1.0,
        longitudinal_inertia_coeff: 1.0,
        lcf_z_m: 0.0,
        water_density_kg_m3: WATER_DENSITY,
        compartments: vec![
            CompartmentSpec {
                name: "bow".to_string(),
                min_m: DVec3::new(-5.0, 0.0, -15.0),
                max_m: DVec3::new(5.0, 4.0, -5.0),
                permeability: 1.0,
            },
            CompartmentSpec {
                name: "midship".to_string(),
                min_m: DVec3::new(-5.0, 0.0, -5.0),
                max_m: DVec3::new(5.0, 4.0, 5.0),
                permeability: 1.0,
            },
            CompartmentSpec {
                name: "stern".to_string(),
                min_m: DVec3::new(-5.0, 0.0, 5.0),
                max_m: DVec3::new(5.0, 4.0, 15.0),
                permeability: 1.0,
            },
        ],
        openings: vec![
            BulkheadOpening {
                name: "bow_to_mid".to_string(),
                from: 0,
                to: 1,
                sill_y_m: 0.5,
                area_m2: 1.5,
                discharge_coeff: DEFAULT_DISCHARGE_COEFF,
                open_fraction: 0.0,
            },
            BulkheadOpening {
                name: "mid_to_stern".to_string(),
                from: 1,
                to: 2,
                sill_y_m: 0.5,
                area_m2: 1.5,
                discharge_coeff: DEFAULT_DISCHARGE_COEFF,
                open_fraction: 0.0,
            },
        ],
        pumps: vec![PumpSpec {
            name: "midship_pump".to_string(),
            compartment: 1,
            max_rate_m3_s: 0.05,
            active: false,
            power_fraction: 1.0,
        }],
    };
    debug_assert!(spec.validate().is_ok());
    spec
}

/// Realistic 8-compartment multi-deck 38-gun wooden sailing frigate (~1,180 t displacement).
///
/// Compartments:
/// 0. `bilge` — lowest keel sump feeding the chain pumps
/// 1. `forepeak` — forward bow stores/cable tier
/// 2. `lower_hold` — forward lower hold
/// 3. `magazine` — powder magazine amidships-forward
/// 4. `mid_hold` — main central hold
/// 5. `aft_hold` — aft stores / breadroom
/// 6. `gun_deck_fwd` — forward main gun deck
/// 7. `gun_deck_aft` — aft main gun deck
pub fn frigate_hull_compartments() -> HullSpec {
    let mass = 1_180_000.0;
    let l = 46.0;
    let b = 12.2;
    let d = 7.4;
    // Approximate sailing-warship radii of gyration: k_xx ~ 0.26 L, k_yy ~ 0.27 L, k_zz ~ 0.36 B.
    let k_xx = 0.26 * l;
    let k_yy = 0.27 * l;
    let k_zz = 0.36 * b;
    let inertia = DVec3::new(mass * k_xx * k_xx, mass * k_yy * k_yy, mass * k_zz * k_zz);

    let spec = HullSpec {
        name: "frigate_38_gun".to_string(),
        lightship_mass_kg: mass,
        lightship_cg_m: DVec3::new(0.0, 4.75, 0.0),
        lightship_inertia_kg_m2: inertia,
        length_m: l,
        beam_m: b,
        depth_m: d,
        waterplane_coeff: 0.78,
        block_coeff: 0.52,
        transverse_inertia_coeff: 0.62,
        longitudinal_inertia_coeff: 0.60,
        lcf_z_m: 0.0,
        water_density_kg_m3: WATER_DENSITY,
        compartments: vec![
            CompartmentSpec {
                name: "bilge".to_string(),
                min_m: DVec3::new(-3.2, 0.0, -14.0),
                max_m: DVec3::new(3.2, 1.2, 14.0),
                permeability: 0.90,
            },
            CompartmentSpec {
                name: "forepeak".to_string(),
                min_m: DVec3::new(-3.8, 0.4, -22.0),
                max_m: DVec3::new(3.8, 4.6, -14.0),
                permeability: 0.85,
            },
            CompartmentSpec {
                name: "lower_hold".to_string(),
                min_m: DVec3::new(-4.8, 1.2, -14.0),
                max_m: DVec3::new(4.8, 4.6, -5.0),
                permeability: 0.80,
            },
            CompartmentSpec {
                name: "magazine".to_string(),
                min_m: DVec3::new(-3.6, 1.2, -5.0),
                max_m: DVec3::new(3.6, 4.0, 0.0),
                permeability: 0.78,
            },
            CompartmentSpec {
                name: "mid_hold".to_string(),
                min_m: DVec3::new(-5.2, 1.2, 0.0),
                max_m: DVec3::new(5.2, 4.6, 10.0),
                permeability: 0.82,
            },
            CompartmentSpec {
                name: "aft_hold".to_string(),
                min_m: DVec3::new(-4.4, 1.2, 10.0),
                max_m: DVec3::new(4.4, 4.6, 20.0),
                permeability: 0.80,
            },
            CompartmentSpec {
                name: "gun_deck_fwd".to_string(),
                min_m: DVec3::new(-5.6, 4.6, -20.0),
                max_m: DVec3::new(5.6, 7.4, 0.0),
                permeability: 0.88,
            },
            CompartmentSpec {
                name: "gun_deck_aft".to_string(),
                min_m: DVec3::new(-5.6, 4.6, 0.0),
                max_m: DVec3::new(5.6, 7.4, 20.0),
                permeability: 0.88,
            },
        ],
        openings: vec![
            // Limber holes draining holds into the keel bilge sump.
            BulkheadOpening {
                name: "forepeak_limber".to_string(),
                from: 1,
                to: 0,
                sill_y_m: 1.0,
                area_m2: 0.14,
                discharge_coeff: DEFAULT_DISCHARGE_COEFF,
                open_fraction: 1.0,
            },
            BulkheadOpening {
                name: "lower_hold_limber".to_string(),
                from: 2,
                to: 0,
                sill_y_m: 1.2,
                area_m2: 0.20,
                discharge_coeff: DEFAULT_DISCHARGE_COEFF,
                open_fraction: 1.0,
            },
            BulkheadOpening {
                name: "mid_hold_limber".to_string(),
                from: 4,
                to: 0,
                sill_y_m: 1.2,
                area_m2: 0.20,
                discharge_coeff: DEFAULT_DISCHARGE_COEFF,
                open_fraction: 1.0,
            },
            BulkheadOpening {
                name: "aft_hold_limber".to_string(),
                from: 5,
                to: 0,
                sill_y_m: 1.2,
                area_m2: 0.16,
                discharge_coeff: DEFAULT_DISCHARGE_COEFF,
                open_fraction: 1.0,
            },
            // Internal timber bulkheads & companionway doors along the lower deck.
            BulkheadOpening {
                name: "forepeak_to_lower_hold".to_string(),
                from: 1,
                to: 2,
                sill_y_m: 1.6,
                area_m2: 0.75,
                discharge_coeff: DEFAULT_DISCHARGE_COEFF,
                open_fraction: 0.65,
            },
            BulkheadOpening {
                name: "lower_hold_to_magazine".to_string(),
                from: 2,
                to: 3,
                sill_y_m: 1.8,
                area_m2: 0.45,
                discharge_coeff: DEFAULT_DISCHARGE_COEFF,
                open_fraction: 0.45,
            },
            BulkheadOpening {
                name: "magazine_to_mid_hold".to_string(),
                from: 3,
                to: 4,
                sill_y_m: 1.8,
                area_m2: 0.50,
                discharge_coeff: DEFAULT_DISCHARGE_COEFF,
                open_fraction: 0.50,
            },
            BulkheadOpening {
                name: "mid_hold_to_aft_hold".to_string(),
                from: 4,
                to: 5,
                sill_y_m: 1.6,
                area_m2: 0.70,
                discharge_coeff: DEFAULT_DISCHARGE_COEFF,
                open_fraction: 0.60,
            },
            // Main hatchways allowing rising water to spill onto the gun deck.
            BulkheadOpening {
                name: "forepeak_hatch_to_gun_deck".to_string(),
                from: 1,
                to: 6,
                sill_y_m: 4.35,
                area_m2: 1.4,
                discharge_coeff: DEFAULT_DISCHARGE_COEFF,
                open_fraction: 1.0,
            },
            BulkheadOpening {
                name: "fore_hatch_to_gun_deck".to_string(),
                from: 2,
                to: 6,
                sill_y_m: 4.6,
                area_m2: 2.6,
                discharge_coeff: DEFAULT_DISCHARGE_COEFF,
                open_fraction: 1.0,
            },
            BulkheadOpening {
                name: "main_hatch_to_gun_deck".to_string(),
                from: 4,
                to: 7,
                sill_y_m: 4.6,
                area_m2: 2.6,
                discharge_coeff: DEFAULT_DISCHARGE_COEFF,
                open_fraction: 1.0,
            },
            // Open continuous gun deck connecting forward and aft halves.
            BulkheadOpening {
                name: "gun_deck_passage".to_string(),
                from: 6,
                to: 7,
                sill_y_m: 4.65,
                area_m2: 6.0,
                discharge_coeff: DEFAULT_DISCHARGE_COEFF,
                open_fraction: 1.0,
            },
        ],
        pumps: vec![
            PumpSpec {
                name: "main_chain_pumps".to_string(),
                compartment: 0,
                max_rate_m3_s: 0.085,
                active: true,
                power_fraction: 1.0,
            },
            PumpSpec {
                name: "fore_hand_pump".to_string(),
                compartment: 1,
                max_rate_m3_s: 0.025,
                active: true,
                power_fraction: 1.0,
            },
        ],
    };
    debug_assert!(spec.validate().is_ok());
    spec
}
