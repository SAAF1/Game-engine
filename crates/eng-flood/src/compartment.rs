//! RON-serializable hull, compartment, bulkhead opening, breach, pump, and patch definitions.
//! Hull-local right-handed Y-up frame: `+X` starboard, `+Y` up from keel baseline, `-Z` bow.

use core::f64::consts::PI;

use eng_core::{DVec3, Pose, WATER_DENSITY};
use serde::{Deserialize, Serialize};

use crate::error::{
    FloodError, check_finite, check_non_negative, check_positive, check_unit_closed, check_unit_open_closed,
    check_vec3_finite,
};

/// Default sharp-edged orifice discharge coefficient (`C_d`).
pub const DEFAULT_DISCHARGE_COEFF: f64 = 0.62;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CompartmentSpec {
    pub name: String,
    pub min_m: DVec3,
    pub max_m: DVec3,
    pub permeability: f64,
}

impl CompartmentSpec {
    pub fn validate(&self, index: usize) -> Result<(), FloodError> {
        let p = format!("compartments[{index}]");
        check_vec3_finite(&format!("{p}.min_m"), self.min_m)?;
        check_vec3_finite(&format!("{p}.max_m"), self.max_m)?;
        for (axis, lo, hi) in
            [("x", self.min_m.x, self.max_m.x), ("y", self.min_m.y, self.max_m.y), ("z", self.min_m.z, self.max_m.z)]
        {
            if hi <= lo {
                return Err(FloodError::InvalidGeometry {
                    field: format!("{p}.{axis}"),
                    reason: format!("max_m.{axis} ({hi}) must be > min_m.{axis} ({lo})"),
                });
            }
        }
        check_unit_open_closed(format!("{p}.permeability"), self.permeability)
    }

    #[inline]
    pub fn width_x(&self) -> f64 {
        self.max_m.x - self.min_m.x
    }
    #[inline]
    pub fn height_y(&self) -> f64 {
        self.max_m.y - self.min_m.y
    }
    #[inline]
    pub fn length_z(&self) -> f64 {
        self.max_m.z - self.min_m.z
    }
    #[inline]
    pub fn floor_y_m(&self) -> f64 {
        self.min_m.y
    }
    #[inline]
    pub fn ceiling_y_m(&self) -> f64 {
        self.max_m.y
    }
    #[inline]
    pub fn center_m(&self) -> DVec3 {
        0.5 * (self.min_m + self.max_m)
    }
    #[inline]
    pub fn gross_plan_area_m2(&self) -> f64 {
        self.width_x() * self.length_z()
    }
    #[inline]
    pub fn net_plan_area_m2(&self) -> f64 {
        self.permeability * self.gross_plan_area_m2()
    }
    #[inline]
    pub fn max_flood_volume_m3(&self) -> f64 {
        self.net_plan_area_m2() * self.height_y()
    }
    #[inline]
    pub fn transverse_free_surface_inertia_m4(&self) -> f64 {
        let b = self.width_x();
        self.length_z() * b * b * b / 12.0
    }
    #[inline]
    pub fn longitudinal_free_surface_inertia_m4(&self) -> f64 {
        let l = self.length_z();
        self.width_x() * l * l * l / 12.0
    }

    #[inline]
    pub fn fill_fraction(&self, volume_m3: f64) -> f64 {
        let max_v = self.max_flood_volume_m3();
        if max_v <= 0.0 || volume_m3.is_nan() || volume_m3 <= 0.0 {
            0.0
        } else if volume_m3 >= max_v {
            1.0
        } else {
            volume_m3 / max_v
        }
    }

    #[inline]
    pub fn water_depth_m(&self, volume_m3: f64) -> f64 {
        self.fill_fraction(volume_m3) * self.height_y()
    }

    #[inline]
    pub fn water_surface_y_local(&self, volume_m3: f64) -> f64 {
        self.min_m.y + self.water_depth_m(volume_m3)
    }

    #[inline]
    pub fn water_cg_local(&self, volume_m3: f64) -> DVec3 {
        let c = self.center_m();
        DVec3::new(c.x, self.min_m.y + 0.5 * self.water_depth_m(volume_m3), c.z)
    }

    /// Exact world-space horizontal water surface elevation (`+Y`, m) and horizontal cross-section
    /// area `dV/dy` (`m^2`) inside this prismatic box at arbitrary 3D heel and trim `pose`.
    ///
    /// Uses the exact box-halfspace volume CDF (exact linear slab upright, exact quadratic wedge
    /// under pure roll or pitch, and exact 8-vertex cubic inclusion-exclusion under compound 3D tilt).
    pub fn water_surface_world_y_and_area(&self, volume_m3: f64, pose: Pose) -> (f64, f64) {
        let fill = self.fill_fraction(volume_m3);
        let v_max = self.max_flood_volume_m3();
        let center_y = pose.point_to_world(self.center_m()).y;
        let u = pose.rotation.inverse() * DVec3::Y;

        let mut p =
            [libm::fabs(u.x) * self.width_x(), libm::fabs(u.y) * self.height_y(), libm::fabs(u.z) * self.length_z()];
        if p[0] < p[1] {
            p.swap(0, 1);
        }
        if p[1] < p[2] {
            p.swap(1, 2);
        }
        if p[0] < p[1] {
            p.swap(0, 1);
        }
        let (a, b, c) = (p[0], p[1], p[2]);
        let span = (a + b + c).max(1e-9);
        let y_min = center_y - 0.5 * span;
        let min_area = (v_max / span) * 1e-4;

        // Case 1: upright or axis-aligned (single projection).
        if b <= 1e-12 * span {
            return (y_min + fill * span, (v_max / span).max(min_area));
        }

        // Case 2: pure roll or pure pitch (exact analytical quadratic wedge / trapezoid).
        if c <= 1e-12 * span {
            let f_b = b / (2.0 * a);
            let (h, df_dh) = if fill <= f_b {
                let h = libm::sqrt((2.0 * a * b * fill).max(0.0));
                (h, h / (a * b))
            } else if fill >= 1.0 - f_b {
                let rem = libm::sqrt((2.0 * a * b * (1.0 - fill)).max(0.0));
                (a + b - rem, rem / (a * b))
            } else {
                (a * fill + 0.5 * b, 1.0 / a)
            };
            return (y_min + h, (v_max * df_dh).max(min_area));
        }

        // Case 3: compound 3D roll + pitch (exact 8-vertex cubic inclusion-exclusion CDF).
        let cdf = |h: f64| -> (f64, f64) {
            let p3 = |x: f64| if x > 0.0 { x * x * x } else { 0.0 };
            let p2 = |x: f64| if x > 0.0 { x * x } else { 0.0 };
            let inv6 = 1.0 / (6.0 * a * b * c);
            let inv2 = 1.0 / (2.0 * a * b * c);
            let f = (p3(h) - p3(h - a) - p3(h - b) - p3(h - c) + p3(h - a - b) + p3(h - a - c) + p3(h - b - c)
                - p3(h - span))
                * inv6;
            let df = (p2(h) - p2(h - a) - p2(h - b) - p2(h - c) + p2(h - a - b) + p2(h - a - c) + p2(h - b - c)
                - p2(h - span))
                * inv2;
            (f, df)
        };
        if fill <= 0.0 {
            return (y_min, min_area);
        }
        if fill >= 1.0 {
            return (y_min + span, min_area);
        }
        let (mut lo, mut hi) = (0.0, span);
        let mut h = fill * span;
        for _ in 0..24 {
            let (f, df) = cdf(h);
            let err = f - fill;
            if libm::fabs(err) <= 1e-12 {
                return (y_min + h, (v_max * df).max(min_area));
            }
            if err < 0.0 {
                lo = h;
            } else {
                hi = h;
            }
            let cand = if df > 1e-12 { h - err / df } else { 0.5 * (lo + hi) };
            h = if cand > lo && cand < hi { cand } else { 0.5 * (lo + hi) };
        }
        (y_min + h, (v_max * cdf(h).1).max(min_area))
    }

    #[inline]
    pub fn water_surface_world_y(&self, volume_m3: f64, pose: Pose) -> f64 {
        self.water_surface_world_y_and_area(volume_m3, pose).0
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BulkheadOpening {
    pub name: String,
    pub from: usize,
    pub to: usize,
    pub sill_y_m: f64,
    pub area_m2: f64,
    pub discharge_coeff: f64,
    pub open_fraction: f64,
}

impl BulkheadOpening {
    pub fn validate(&self, index: usize, compartment_count: usize) -> Result<(), FloodError> {
        let p = format!("openings[{index}]");
        if self.from >= compartment_count {
            return Err(FloodError::InvalidCompartment { index: self.from, count: compartment_count });
        }
        if self.to >= compartment_count {
            return Err(FloodError::InvalidCompartment { index: self.to, count: compartment_count });
        }
        if self.from == self.to {
            return Err(FloodError::SelfConnection { name: self.name.clone(), index: self.from });
        }
        check_finite(format!("{p}.sill_y_m"), self.sill_y_m)?;
        check_positive(format!("{p}.area_m2"), self.area_m2)?;
        check_unit_open_closed(format!("{p}.discharge_coeff"), self.discharge_coeff)?;
        check_unit_closed(format!("{p}.open_fraction"), self.open_fraction)
    }

    #[inline]
    pub fn effective_area_m2(&self) -> f64 {
        self.area_m2 * self.open_fraction
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Breach {
    pub compartment: usize,
    pub local_pos: DVec3,
    pub area_m2: f64,
    pub discharge_coeff: f64,
    pub plugged_fraction: f64,
}

impl Breach {
    pub fn from_hole_radius(
        compartment: usize,
        local_pos: DVec3,
        hole_radius_m: f64,
        discharge_coeff: f64,
    ) -> Result<Self, FloodError> {
        check_positive("breach.hole_radius_m", hole_radius_m)?;
        check_vec3_finite("breach.local_pos", local_pos)?;
        check_unit_open_closed("breach.discharge_coeff", discharge_coeff)?;
        Ok(Self {
            compartment,
            local_pos,
            area_m2: PI * hole_radius_m * hole_radius_m,
            discharge_coeff,
            plugged_fraction: 0.0,
        })
    }

    pub fn validate(&self, compartment_count: usize) -> Result<(), FloodError> {
        if self.compartment >= compartment_count {
            return Err(FloodError::InvalidCompartment { index: self.compartment, count: compartment_count });
        }
        check_vec3_finite("breach.local_pos", self.local_pos)?;
        check_positive("breach.area_m2", self.area_m2)?;
        check_unit_open_closed("breach.discharge_coeff", self.discharge_coeff)?;
        check_unit_closed("breach.plugged_fraction", self.plugged_fraction)
    }

    #[inline]
    pub fn effective_area_m2(&self) -> f64 {
        self.area_m2 * (1.0 - self.plugged_fraction).max(0.0)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PumpSpec {
    pub name: String,
    pub compartment: usize,
    pub max_rate_m3_s: f64,
    pub active: bool,
    pub power_fraction: f64,
}

impl PumpSpec {
    pub fn validate(&self, index: usize, compartment_count: usize) -> Result<(), FloodError> {
        let p = format!("pumps[{index}]");
        if self.compartment >= compartment_count {
            return Err(FloodError::InvalidCompartment { index: self.compartment, count: compartment_count });
        }
        check_non_negative(format!("{p}.max_rate_m3_s"), self.max_rate_m3_s)?;
        check_unit_closed(format!("{p}.power_fraction"), self.power_fraction)
    }

    #[inline]
    pub fn effective_rate_m3_s(&self) -> f64 {
        if self.active { self.max_rate_m3_s * self.power_fraction } else { 0.0 }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PatchJob {
    pub breach_id: u64,
    pub plug_rate_per_s: f64,
    pub target_plugged_fraction: f64,
}

impl PatchJob {
    pub fn validate(&self) -> Result<(), FloodError> {
        check_positive("patch_job.plug_rate_per_s", self.plug_rate_per_s)?;
        check_unit_open_closed("patch_job.target_plugged_fraction", self.target_plugged_fraction)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HullSpec {
    pub name: String,
    pub dry_mass_kg: f64,
    pub dry_cg_m: DVec3,
    pub dry_inertia_kg_m2: DVec3,
    pub length_m: f64,
    pub beam_m: f64,
    pub depth_m: f64,
    pub waterplane_coeff: f64,
    pub block_coeff: f64,
    pub transverse_inertia_coeff: f64,
    pub longitudinal_inertia_coeff: f64,
    pub lcf_z_m: f64,
    pub water_density_kg_m3: f64,
    pub compartments: Vec<CompartmentSpec>,
    pub openings: Vec<BulkheadOpening>,
    pub pumps: Vec<PumpSpec>,
}

impl HullSpec {
    pub fn from_ron(text: &str) -> Result<Self, FloodError> {
        let spec: Self = ron::from_str(text)?;
        spec.validate()?;
        Ok(spec)
    }

    pub fn to_ron(&self) -> Result<String, FloodError> {
        let pretty = ron::ser::PrettyConfig::new().struct_names(true).separate_tuple_members(true);
        Ok(ron::ser::to_string_pretty(self, pretty)?)
    }

    pub fn validate(&self) -> Result<(), FloodError> {
        for (n, v) in [
            ("dry_mass_kg", self.dry_mass_kg),
            ("dry_inertia_kg_m2.x", self.dry_inertia_kg_m2.x),
            ("dry_inertia_kg_m2.y", self.dry_inertia_kg_m2.y),
            ("dry_inertia_kg_m2.z", self.dry_inertia_kg_m2.z),
            ("length_m", self.length_m),
            ("beam_m", self.beam_m),
            ("depth_m", self.depth_m),
            ("water_density_kg_m3", self.water_density_kg_m3),
        ] {
            check_positive(n, v)?;
        }
        check_vec3_finite("dry_cg_m", self.dry_cg_m)?;
        check_non_negative("dry_cg_m.y", self.dry_cg_m.y)?;
        check_vec3_finite("dry_inertia_kg_m2", self.dry_inertia_kg_m2)?;
        for (n, v) in [
            ("waterplane_coeff", self.waterplane_coeff),
            ("block_coeff", self.block_coeff),
            ("transverse_inertia_coeff", self.transverse_inertia_coeff),
            ("longitudinal_inertia_coeff", self.longitudinal_inertia_coeff),
        ] {
            check_unit_open_closed(n, v)?;
        }
        check_finite("lcf_z_m", self.lcf_z_m)?;
        if libm::fabs(self.lcf_z_m) > 0.5 * self.length_m {
            return Err(FloodError::OutOfRange {
                field: "lcf_z_m".into(),
                value: self.lcf_z_m,
                expected: "within [-length_m / 2, length_m / 2]",
            });
        }
        if self.compartments.is_empty() {
            return Err(FloodError::InvalidGeometry {
                field: "compartments".into(),
                reason: "hull must define at least one compartment".into(),
            });
        }
        for (i, c) in self.compartments.iter().enumerate() {
            c.validate(i)?;
        }
        let n = self.compartments.len();
        for (i, o) in self.openings.iter().enumerate() {
            o.validate(i, n)?;
        }
        for (i, p) in self.pumps.iter().enumerate() {
            p.validate(i, n)?;
        }
        Ok(())
    }

    #[inline]
    pub fn waterplane_area_m2(&self) -> f64 {
        self.waterplane_coeff * self.length_m * self.beam_m
    }
    #[inline]
    pub fn transverse_waterplane_inertia_m4(&self) -> f64 {
        let b = self.beam_m;
        self.transverse_inertia_coeff * self.length_m * b * b * b / 12.0
    }
    #[inline]
    pub fn longitudinal_waterplane_inertia_m4(&self) -> f64 {
        let l = self.length_m;
        self.longitudinal_inertia_coeff * self.beam_m * l * l * l / 12.0
    }
    #[inline]
    pub fn intact_displaced_volume_m3(&self) -> f64 {
        self.dry_mass_kg / self.water_density_kg_m3
    }
    #[inline]
    pub fn intact_draft_m(&self) -> f64 {
        self.intact_displaced_volume_m3() / (self.block_coeff * self.length_m * self.beam_m)
    }
    #[inline]
    pub fn intact_freeboard_m(&self) -> f64 {
        self.depth_m - self.intact_draft_m()
    }
    #[inline]
    pub fn intact_kb_m(&self) -> f64 {
        self.intact_draft_m() * (5.0 / 6.0 - self.block_coeff / (3.0 * self.waterplane_coeff))
    }
    pub fn compartment_index(&self, name: &str) -> Option<usize> {
        self.compartments.iter().position(|c| c.name == name)
    }
}

fn comp(name: &str, min: [f64; 3], max: [f64; 3], permeability: f64) -> CompartmentSpec {
    CompartmentSpec { name: name.into(), min_m: DVec3::from_array(min), max_m: DVec3::from_array(max), permeability }
}

fn opening(name: &str, from: usize, to: usize, sill_y_m: f64, area_m2: f64, open_fraction: f64) -> BulkheadOpening {
    BulkheadOpening {
        name: name.into(),
        from,
        to,
        sill_y_m,
        area_m2,
        discharge_coeff: DEFAULT_DISCHARGE_COEFF,
        open_fraction,
    }
}

fn pump(name: &str, compartment: usize, max_rate_m3_s: f64, active: bool) -> PumpSpec {
    PumpSpec { name: name.into(), compartment, max_rate_m3_s, active, power_fraction: 1.0 }
}

/// Rectangular 30 m x 10 m x 4 m three-compartment box barge for analytical checks.
pub fn three_compartment_barge() -> HullSpec {
    let (mass, l, b, d) = (461_250.0, 30.0, 10.0, 4.0);
    let spec = HullSpec {
        name: "three_compartment_barge".into(),
        dry_mass_kg: mass,
        dry_cg_m: DVec3::new(0.0, 1.8, 0.0),
        dry_inertia_kg_m2: DVec3::new(
            mass * (d * d + l * l) / 12.0,
            mass * (b * b + l * l) / 12.0,
            mass * (b * b + d * d) / 12.0,
        ),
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
            comp("bow", [-5.0, 0.0, -15.0], [5.0, 4.0, -5.0], 1.0),
            comp("midship", [-5.0, 0.0, -5.0], [5.0, 4.0, 5.0], 1.0),
            comp("stern", [-5.0, 0.0, 5.0], [5.0, 4.0, 15.0], 1.0),
        ],
        openings: vec![opening("bow_to_mid", 0, 1, 0.5, 1.5, 0.0), opening("mid_to_stern", 1, 2, 0.5, 1.5, 0.0)],
        pumps: vec![pump("midship_pump", 1, 0.05, false)],
    };
    debug_assert!(spec.validate().is_ok());
    spec
}

/// 8-compartment multi-deck displacement hull (~1,180 t displacement).
pub fn multi_deck_hull_compartments() -> HullSpec {
    let (mass, l, b, d) = (1_180_000.0, 46.0, 12.2, 7.4);
    let (k_xx, k_yy, k_zz) = (0.26 * l, 0.27 * l, 0.36 * b);
    let spec = HullSpec {
        name: "multi_deck_hull".into(),
        dry_mass_kg: mass,
        dry_cg_m: DVec3::new(0.0, 4.75, 0.0),
        dry_inertia_kg_m2: DVec3::new(mass * k_xx * k_xx, mass * k_yy * k_yy, mass * k_zz * k_zz),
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
            comp("bilge", [-3.2, 0.0, -14.0], [3.2, 1.2, 14.0], 0.90),
            comp("forepeak", [-3.8, 0.4, -22.0], [3.8, 4.6, -14.0], 0.85),
            comp("lower_hold", [-4.8, 1.2, -14.0], [4.8, 4.6, -5.0], 0.80),
            comp("magazine", [-3.6, 1.2, -5.0], [3.6, 4.0, 0.0], 0.78),
            comp("mid_hold", [-5.2, 1.2, 0.0], [5.2, 4.6, 10.0], 0.82),
            comp("aft_hold", [-4.4, 1.2, 10.0], [4.4, 4.6, 20.0], 0.80),
            comp("gun_deck_fwd", [-5.6, 4.6, -20.0], [5.6, 7.4, 0.0], 0.88),
            comp("gun_deck_aft", [-5.6, 4.6, 0.0], [5.6, 7.4, 20.0], 0.88),
        ],
        openings: vec![
            opening("forepeak_limber", 1, 0, 1.0, 0.14, 1.0),
            opening("lower_hold_limber", 2, 0, 1.2, 0.20, 1.0),
            opening("mid_hold_limber", 4, 0, 1.2, 0.20, 1.0),
            opening("aft_hold_limber", 5, 0, 1.2, 0.16, 1.0),
            opening("forepeak_to_lower_hold", 1, 2, 1.6, 0.75, 0.65),
            opening("lower_hold_to_magazine", 2, 3, 1.8, 0.45, 0.45),
            opening("magazine_to_mid_hold", 3, 4, 1.8, 0.50, 0.50),
            opening("mid_hold_to_aft_hold", 4, 5, 1.6, 0.70, 0.60),
            opening("forepeak_hatch_to_gun_deck", 1, 6, 4.35, 1.4, 1.0),
            opening("fore_hatch_to_gun_deck", 2, 6, 4.6, 2.6, 1.0),
            opening("main_hatch_to_gun_deck", 4, 7, 4.6, 2.6, 1.0),
            opening("gun_deck_passage", 6, 7, 4.65, 6.0, 1.0),
        ],
        pumps: vec![pump("main_chain_pumps", 0, 0.085, true), pump("fore_hand_pump", 1, 0.025, true)],
    };
    debug_assert!(spec.validate().is_ok());
    spec
}
