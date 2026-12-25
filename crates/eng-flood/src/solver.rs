//! Deterministic progressive flooding, Torricelli breach inflow, bulkhead cross-flooding,
//! bilge pumping, and carpenter patching ODE solver.
//!
//! Uses a bit-exact second-order Midpoint (RK2) integrator with automatic substepping for
//! large time steps, zero per-step heap allocations via reusable scratch buffers, and exact
//! symmetric volume transfers across internal bulkheads.

use std::collections::BTreeMap;

use eng_core::{DVec3, GRAVITY, Pose};
use glam::DVec2;
use serde::{Deserialize, Serialize};

use crate::compartment::{Breach, HullSpec, PatchJob};
use crate::error::{FloodError, check_finite, check_non_negative, check_positive, check_unit_closed};
use crate::hydrostatics::{
    StabilitySnapshot, VesselState, VesselStatus, evaluate_stability_with_loll_sign, hydrostatic_pose,
};

/// Default maximum internal ODE substep duration (seconds).
/// At 60 Hz (`dt = 1/60 s = 0.0167 s`), one substep is executed per frame.
pub const DEFAULT_MAX_SUBSTEP_S: f64 = 0.05;

/// External water surface elevation query for breach hydrostatics.
///
/// Any closure `Fn(DVec3) -> f64` implements `WaterlineQuery`, enabling a 1-line adapter to
/// `eng-ocean::WaterSurface`:
/// `|p: DVec3| ocean.sample(p.x, p.z, sim_time).height`.
pub trait WaterlineQuery {
    /// Returns external water surface elevation (world `+Y`, metres) at `world_pos`.
    fn waterline_y_at(&self, world_pos: DVec3) -> f64;
}

/// Flat horizontal calm water surface at constant world elevation `y_m` (default `0.0`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CalmWaterline {
    pub y_m: f64,
}

impl CalmWaterline {
    pub const fn new(y_m: f64) -> Self {
        Self { y_m }
    }
}

impl WaterlineQuery for CalmWaterline {
    #[inline]
    fn waterline_y_at(&self, _world_pos: DVec3) -> f64 {
        self.y_m
    }
}

impl<F> WaterlineQuery for F
where
    F: Fn(DVec3) -> f64,
{
    #[inline]
    fn waterline_y_at(&self, world_pos: DVec3) -> f64 {
        (self)(world_pos)
    }
}

/// Per-compartment telemetry snapshot.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CompartmentStatus {
    pub index: usize,
    pub name: String,
    pub volume_m3: f64,
    pub mass_kg: f64,
    pub fill_fraction: f64,
    pub water_depth_m: f64,
    pub water_surface_y_local_m: f64,
}

/// Per-step output metrics from [`FloodSim`], including rigid-body mass/CG/inertia deltas
/// ready to push into `eng-physics`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FloodMetrics {
    /// Cumulative simulation time, seconds.
    pub sim_time_s: f64,
    /// Total floodwater mass currently inside the hull (also equals added mass for `eng-physics`), kg.
    pub total_flood_mass_kg: f64,
    /// Total floodwater volume inside the hull, m^3.
    pub total_flood_volume_m3: f64,
    /// Combined displacement mass `lightship_mass + total_flood_mass`, kg.
    pub total_mass_kg: f64,
    /// Net volumetric rate of external water entering minus bilge pumps over this step, m^3/s.
    pub net_inflow_rate_m3_s: f64,
    /// Gross external breach volumetric flow rate over this step (positive = inflow), m^3/s.
    pub breach_inflow_rate_m3_s: f64,
    /// Volumetric bilge pump removal rate over this step (`>= 0`), m^3/s.
    pub pump_outflow_rate_m3_s: f64,
    /// Cumulative water volume pumped overboard since simulation start, m^3.
    pub total_pumped_volume_m3: f64,
    /// Shift of combined center of gravity relative to lightship CG in hull-local space, metres.
    pub local_cg_offset_m: DVec3,
    /// Shift of combined center of gravity rotated into world space, metres.
    pub world_cg_offset_m: DVec3,
    /// External added mass delta for `eng-physics` (`== total_flood_mass_kg`), kg.
    pub added_mass_kg: f64,
    /// Principal inertia tensor delta `(dIxx, dIyy, dIzz)` about combined CG for `eng-physics`, kg*m^2.
    pub added_inertia_kg_m2: DVec3,
    /// Combined principal inertia tensor `(Ixx, Iyy, Izz)` about combined CG, kg*m^2.
    pub combined_inertia_kg_m2: DVec3,
    /// Mean submerged draft, metres.
    pub draft_m: f64,
    /// Mean amidships freeboard, metres.
    pub freeboard_m: f64,
    /// Minimum weather-deck corner freeboard accounting for heel and trim, metres.
    pub min_freeboard_m: f64,
    /// Equilibrium heel angle (`+` starboard down, `-` port down), radians.
    pub heel_rad: f64,
    /// Equilibrium trim angle (`+` stern down, `-` bow down), radians.
    pub trim_rad: f64,
    /// Effective transverse metacentric height including FSE, metres.
    pub gm_t_eff_m: f64,
    /// Effective longitudinal metacentric height including FSE, metres.
    pub gm_l_eff_m: f64,
    /// Free-surface GM_T loss (`<= 0.0`), metres.
    pub delta_gm_t_fs_m: f64,
    /// Classified seaworthiness status.
    pub status: VesselStatus,
    /// Full hydrostatic stability snapshot.
    pub stability: StabilitySnapshot,
}

/// Reusable scratch buffers to keep per-step ODE integration allocation-free.
#[derive(Clone, Debug, Default)]
struct SolverScratch {
    v_mid: Vec<f64>,
    breach_rates: Vec<(usize, f64, f64, f64)>,
    opening_rates: Vec<(f64, f64)>,
    pump_rates: Vec<f64>,
    completed_patches: Vec<u64>,
}

/// Deterministic naval flooding, cross-flooding, pumping, and patching simulator.
#[derive(Clone, Debug)]
pub struct FloodSim {
    hull: HullSpec,
    volumes_m3: Vec<f64>,
    breaches: BTreeMap<u64, Breach>,
    patch_jobs: BTreeMap<u64, PatchJob>,
    next_breach_id: u64,
    world_xz: DVec2,
    yaw_rad: f64,
    pose: Pose,
    sim_time_s: f64,
    total_pumped_volume_m3: f64,
    max_substep_s: f64,
    last_loll_sign: f64,
    last_stability: StabilitySnapshot,
    scratch: SolverScratch,
}

impl FloodSim {
    /// Creates a new intact (dry) flooding simulation for `hull` floating on calm `y = 0`.
    pub fn new(hull: HullSpec) -> Result<Self, FloodError> {
        hull.validate()?;
        let n = hull.compartments.len();
        let volumes_m3 = vec![0.0; n];
        let stability = evaluate_stability_with_loll_sign(&hull, &volumes_m3, 1.0)?;
        let pose = hydrostatic_pose(&hull, &stability, 0.0, DVec2::ZERO, 0.0);
        let scratch = SolverScratch {
            v_mid: vec![0.0; n],
            breach_rates: Vec::with_capacity(8),
            opening_rates: Vec::with_capacity(hull.openings.len()),
            pump_rates: Vec::with_capacity(hull.pumps.len()),
            completed_patches: Vec::with_capacity(4),
        };
        Ok(Self {
            hull,
            volumes_m3,
            breaches: BTreeMap::new(),
            patch_jobs: BTreeMap::new(),
            next_breach_id: 1,
            world_xz: DVec2::ZERO,
            yaw_rad: 0.0,
            pose,
            sim_time_s: 0.0,
            total_pumped_volume_m3: 0.0,
            max_substep_s: DEFAULT_MAX_SUBSTEP_S,
            last_loll_sign: 1.0,
            last_stability: stability,
            scratch,
        })
    }

    /// Returns a reference to the underlying [`HullSpec`].
    pub fn hull(&self) -> &HullSpec {
        &self.hull
    }

    /// Returns current floodwater volumes (m^3) indexed by compartment.
    pub fn compartment_volumes_m3(&self) -> &[f64] {
        &self.volumes_m3
    }

    /// Returns detailed per-compartment flood status.
    pub fn compartment_statuses(&self) -> Vec<CompartmentStatus> {
        let rho = self.hull.water_density_kg_m3;
        self.hull
            .compartments
            .iter()
            .zip(self.volumes_m3.iter())
            .enumerate()
            .map(|(index, (c, &vol))| CompartmentStatus {
                index,
                name: c.name.clone(),
                volume_m3: vol,
                mass_kg: rho * vol,
                fill_fraction: c.fill_fraction(vol),
                water_depth_m: c.water_depth_m(vol),
                water_surface_y_local_m: c.water_surface_y_local(vol),
            })
            .collect()
    }

    /// Returns the map of active breaches ordered deterministically by breach ID.
    pub fn breaches(&self) -> &BTreeMap<u64, Breach> {
        &self.breaches
    }

    /// Returns the map of active patch jobs ordered deterministically by breach ID.
    pub fn patch_jobs(&self) -> &BTreeMap<u64, PatchJob> {
        &self.patch_jobs
    }

    /// Returns the vessel's current world-space pose.
    pub fn pose(&self) -> Pose {
        self.pose
    }

    /// Returns the most recent [`StabilitySnapshot`].
    pub fn stability(&self) -> StabilitySnapshot {
        self.last_stability
    }

    /// Captures the serializable [`VesselState`] snapshot.
    pub fn vessel_state(&self) -> VesselState {
        VesselState {
            compartment_volumes_m3: self.volumes_m3.clone(),
            pose: self.pose,
            sim_time_s: self.sim_time_s,
            total_pumped_volume_m3: self.total_pumped_volume_m3,
        }
    }

    /// Sets the vessel's horizontal world position `(x, z)` and heading `yaw_rad` for standalone
    /// hydrostatic stepping.
    pub fn set_world_placement(&mut self, world_xz: DVec2, yaw_rad: f64) -> Result<(), FloodError> {
        check_finite("world_xz.x", world_xz.x)?;
        check_finite("world_xz.y", world_xz.y)?;
        check_finite("yaw_rad", yaw_rad)?;
        self.world_xz = world_xz;
        self.yaw_rad = yaw_rad;
        self.pose = hydrostatic_pose(&self.hull, &self.last_stability, 0.0, world_xz, yaw_rad);
        Ok(())
    }

    /// Configures the maximum internal substep duration in seconds (default `0.05` s).
    pub fn set_max_substep_s(&mut self, max_substep_s: f64) -> Result<(), FloodError> {
        check_positive("max_substep_s", max_substep_s)?;
        self.max_substep_s = max_substep_s;
        Ok(())
    }

    /// Directly sets a compartment's floodwater volume (m^3), clamped to `[0, max_flood_volume_m3]`,
    /// and updates the stability snapshot and hydrostatic pose.
    pub fn set_compartment_volume_m3(
        &mut self,
        compartment: usize,
        volume_m3: f64,
    ) -> Result<StabilitySnapshot, FloodError> {
        let count = self.hull.compartments.len();
        if compartment >= count {
            return Err(FloodError::InvalidCompartment { index: compartment, count });
        }
        check_non_negative("volume_m3", volume_m3)?;
        let max_v = self.hull.compartments[compartment].max_flood_volume_m3();
        self.volumes_m3[compartment] = volume_m3.min(max_v);
        self.refresh_stability(0.0)?;
        Ok(self.last_stability)
    }

    /// Adds a hull breach and returns its unique monotonic breach ID.
    pub fn add_breach(&mut self, breach: Breach) -> Result<u64, FloodError> {
        breach.validate(self.hull.compartments.len())?;
        let id = self.next_breach_id;
        self.next_breach_id += 1;
        self.breaches.insert(id, breach);
        Ok(id)
    }

    /// Updates a breach's `plugged_fraction` directly in `[0, 1]`.
    pub fn set_breach_plugged(&mut self, breach_id: u64, plugged_fraction: f64) -> Result<(), FloodError> {
        check_unit_closed("plugged_fraction", plugged_fraction)?;
        let breach = self.breaches.get_mut(&breach_id).ok_or(FloodError::UnknownBreach(breach_id))?;
        breach.plugged_fraction = plugged_fraction;
        Ok(())
    }

    /// Removes a breach (and any associated patch job).
    pub fn remove_breach(&mut self, breach_id: u64) -> Result<Breach, FloodError> {
        self.patch_jobs.remove(&breach_id);
        self.breaches.remove(&breach_id).ok_or(FloodError::UnknownBreach(breach_id))
    }

    /// Starts or replaces a carpenter patch job targeting `job.breach_id`.
    pub fn start_patch_job(&mut self, job: PatchJob) -> Result<(), FloodError> {
        job.validate()?;
        if !self.breaches.contains_key(&job.breach_id) {
            return Err(FloodError::UnknownBreach(job.breach_id));
        }
        self.patch_jobs.insert(job.breach_id, job);
        Ok(())
    }

    /// Sets the `open_fraction` (`[0, 1]`) of an internal bulkhead opening/door.
    pub fn set_opening_open_fraction(&mut self, opening_index: usize, open_fraction: f64) -> Result<(), FloodError> {
        let count = self.hull.openings.len();
        if opening_index >= count {
            return Err(FloodError::InvalidOpening { index: opening_index, count });
        }
        check_unit_closed("open_fraction", open_fraction)?;
        self.hull.openings[opening_index].open_fraction = open_fraction;
        Ok(())
    }

    /// Sets a bilge pump's active flag and power fraction (`[0, 1]`).
    pub fn set_pump_state(&mut self, pump_index: usize, active: bool, power_fraction: f64) -> Result<(), FloodError> {
        let count = self.hull.pumps.len();
        if pump_index >= count {
            return Err(FloodError::InvalidPump { index: pump_index, count });
        }
        check_unit_closed("power_fraction", power_fraction)?;
        self.hull.pumps[pump_index].active = active;
        self.hull.pumps[pump_index].power_fraction = power_fraction;
        Ok(())
    }

    /// Advances the flooding simulation by `dt_s` seconds in standalone hydrostatic mode.
    ///
    /// In this mode, the vessel's draft, heel, and trim pose updates continuously from the
    /// instantaneous hydrostatic stability solution against `waterline`.
    pub fn step(&mut self, dt_s: f64, waterline: &impl WaterlineQuery) -> Result<FloodMetrics, FloodError> {
        check_non_negative("dt_s", dt_s)?;
        if dt_s == 0.0 {
            let water_ref = self.reference_water_y(waterline);
            self.refresh_stability(water_ref)?;
            return Ok(self.build_metrics(0.0, 0.0, 0.0));
        }

        let substeps = self.compute_substeps(dt_s);
        let h = dt_s / (substeps as f64);
        let mut total_breach_vol = 0.0;
        let mut total_pumped_vol = 0.0;

        let water_ref = self.reference_water_y(waterline);
        self.refresh_stability(water_ref)?;
        for _ in 0..substeps {
            let pose0 = self.pose;
            let (dv_breach, dv_pumped) = self.rk2_substep(h, pose0, Some(water_ref), waterline)?;
            total_breach_vol += dv_breach;
            total_pumped_vol += dv_pumped;
            self.sim_time_s += h;
            self.refresh_stability(water_ref)?;
        }

        Ok(self.build_metrics(
            (total_breach_vol - total_pumped_vol) / dt_s,
            total_breach_vol / dt_s,
            total_pumped_vol / dt_s,
        ))
    }

    /// Advances the flooding simulation by `dt_s` seconds using an externally supplied rigid-body
    /// `pose` (e.g., driven by `eng-physics` / Jolt or fixed in a grounded/pinned tank test).
    pub fn step_with_pose(
        &mut self,
        dt_s: f64,
        pose: Pose,
        waterline: &impl WaterlineQuery,
    ) -> Result<FloodMetrics, FloodError> {
        check_non_negative("dt_s", dt_s)?;
        self.pose = pose;
        if dt_s == 0.0 {
            self.last_stability =
                evaluate_stability_with_loll_sign(&self.hull, &self.volumes_m3, self.breach_loll_sign())?;
            return Ok(self.build_metrics(0.0, 0.0, 0.0));
        }

        let substeps = self.compute_substeps(dt_s);
        let h = dt_s / (substeps as f64);
        let mut total_breach_vol = 0.0;
        let mut total_pumped_vol = 0.0;

        for _ in 0..substeps {
            let (dv_breach, dv_pumped) = self.rk2_substep(h, pose, None, waterline)?;
            total_breach_vol += dv_breach;
            total_pumped_vol += dv_pumped;
            self.sim_time_s += h;
        }

        self.pose = pose;
        self.last_stability = evaluate_stability_with_loll_sign(&self.hull, &self.volumes_m3, self.breach_loll_sign())?;
        Ok(self.build_metrics(
            (total_breach_vol - total_pumped_vol) / dt_s,
            total_breach_vol / dt_s,
            total_pumped_vol / dt_s,
        ))
    }

    fn compute_substeps(&self, dt_s: f64) -> usize {
        let ratio = dt_s / self.max_substep_s;
        let n = libm::ceil(ratio) as usize;
        n.max(1)
    }

    fn reference_water_y(&self, waterline: &impl WaterlineQuery) -> f64 {
        waterline.waterline_y_at(DVec3::new(self.world_xz.x, 0.0, self.world_xz.y))
    }

    fn breach_loll_sign(&self) -> f64 {
        let mut weighted_x = 0.0;
        for b in self.breaches.values() {
            weighted_x += b.effective_area_m2() * b.local_pos.x;
        }
        if weighted_x < 0.0 {
            -1.0
        } else if weighted_x > 0.0 {
            1.0
        } else {
            self.last_loll_sign
        }
    }

    fn refresh_stability(&mut self, water_y_ref: f64) -> Result<(), FloodError> {
        let sign = self.breach_loll_sign();
        self.last_loll_sign = sign;
        self.last_stability = evaluate_stability_with_loll_sign(&self.hull, &self.volumes_m3, sign)?;
        self.pose = hydrostatic_pose(&self.hull, &self.last_stability, water_y_ref, self.world_xz, self.yaw_rad);
        Ok(())
    }

    /// Executes one second-order Midpoint (RK2) substep of duration `h` without heap allocation.
    /// Returns `(net_breach_volume_m3, pumped_volume_m3)`.
    fn rk2_substep(
        &mut self,
        h: f64,
        pose0: Pose,
        hydrostatic_water_ref: Option<f64>,
        waterline: &impl WaterlineQuery,
    ) -> Result<(f64, f64), FloodError> {
        let half_h = 0.5 * h;

        // 1. Evaluate stage-1 rates at (V_0, pose0, plugged_0) into reusable scratch buffers.
        eval_breach_rates(
            &self.hull,
            &self.breaches,
            &self.volumes_m3,
            pose0,
            waterline,
            &mut self.scratch.breach_rates,
        );
        eval_opening_rates(&self.hull, &self.volumes_m3, pose0, &mut self.scratch.opening_rates);
        eval_pump_rates(&self.hull, &self.volumes_m3, &mut self.scratch.pump_rates);

        // 2. Predict midpoint volumes V_mid at t + 0.5 * h.
        self.scratch.v_mid.copy_from_slice(&self.volumes_m3);
        apply_transfers(
            &self.hull,
            &mut self.scratch.v_mid,
            half_h,
            pose0,
            &self.scratch.breach_rates,
            &self.scratch.opening_rates,
            &self.scratch.pump_rates,
        );

        // Advance patch jobs by half_h so midpoint uses t + 0.5 * h plug state.
        self.advance_patch_jobs(half_h);

        // Compute midpoint pose if running in standalone hydrostatic mode.
        let pose_mid = if let Some(water_ref) = hydrostatic_water_ref {
            let sign = self.breach_loll_sign();
            let stab_mid = evaluate_stability_with_loll_sign(&self.hull, &self.scratch.v_mid, sign)?;
            hydrostatic_pose(&self.hull, &stab_mid, water_ref, self.world_xz, self.yaw_rad)
        } else {
            pose0
        };

        // 3. Evaluate stage-2 (midpoint) rates at (V_mid, pose_mid, plugged_mid).
        eval_breach_rates(
            &self.hull,
            &self.breaches,
            &self.scratch.v_mid,
            pose_mid,
            waterline,
            &mut self.scratch.breach_rates,
        );
        eval_opening_rates(&self.hull, &self.scratch.v_mid, pose_mid, &mut self.scratch.opening_rates);
        eval_pump_rates(&self.hull, &self.scratch.v_mid, &mut self.scratch.pump_rates);

        // 4. Advance patch jobs for the second half of the substep.
        self.advance_patch_jobs(half_h);

        // 5. Apply full-step transfers directly to self.volumes_m3 using midpoint rates.
        let (dv_breach, dv_pumped) = apply_transfers(
            &self.hull,
            &mut self.volumes_m3,
            h,
            pose_mid,
            &self.scratch.breach_rates,
            &self.scratch.opening_rates,
            &self.scratch.pump_rates,
        );
        self.total_pumped_volume_m3 += dv_pumped;
        Ok((dv_breach, dv_pumped))
    }

    fn advance_patch_jobs(&mut self, dt_s: f64) {
        if self.patch_jobs.is_empty() {
            return;
        }
        self.scratch.completed_patches.clear();
        for (&breach_id, job) in &self.patch_jobs {
            if let Some(breach) = self.breaches.get_mut(&breach_id) {
                if breach.plugged_fraction < job.target_plugged_fraction {
                    breach.plugged_fraction =
                        (breach.plugged_fraction + job.plug_rate_per_s * dt_s).min(job.target_plugged_fraction);
                }
                if breach.plugged_fraction >= job.target_plugged_fraction - 1e-12 {
                    breach.plugged_fraction = job.target_plugged_fraction;
                    self.scratch.completed_patches.push(breach_id);
                }
            } else {
                self.scratch.completed_patches.push(breach_id);
            }
        }
        for &id in &self.scratch.completed_patches {
            self.patch_jobs.remove(&id);
        }
    }

    fn build_metrics(
        &self,
        net_inflow_rate_m3_s: f64,
        breach_inflow_rate_m3_s: f64,
        pump_outflow_rate_m3_s: f64,
    ) -> FloodMetrics {
        let s = self.last_stability;
        let local_cg_offset_m = s.combined_cg_m - self.hull.lightship_cg_m;
        let world_cg_offset_m = self.pose.rotation * local_cg_offset_m;
        FloodMetrics {
            sim_time_s: self.sim_time_s,
            total_flood_mass_kg: s.total_flood_mass_kg,
            total_flood_volume_m3: s.total_flood_volume_m3,
            total_mass_kg: s.total_mass_kg,
            net_inflow_rate_m3_s,
            breach_inflow_rate_m3_s,
            pump_outflow_rate_m3_s,
            total_pumped_volume_m3: self.total_pumped_volume_m3,
            local_cg_offset_m,
            world_cg_offset_m,
            added_mass_kg: s.total_flood_mass_kg,
            added_inertia_kg_m2: s.added_inertia_kg_m2,
            combined_inertia_kg_m2: s.combined_inertia_kg_m2,
            draft_m: s.draft_m,
            freeboard_m: s.freeboard_m,
            min_freeboard_m: s.min_freeboard_m,
            heel_rad: s.heel_rad,
            trim_rad: s.trim_rad,
            gm_t_eff_m: s.gm_t_eff_m,
            gm_l_eff_m: s.gm_l_eff_m,
            delta_gm_t_fs_m: s.delta_gm_t_fs_m,
            status: s.status,
            stability: s,
        }
    }
}

#[inline]
fn compartment_water_world_y_and_area(
    comp: &crate::compartment::CompartmentSpec,
    volume_m3: f64,
    pose: Pose,
) -> (f64, f64) {
    comp.water_surface_world_y_and_area(volume_m3, pose)
}

/// Evaluates instantaneous Torricelli volumetric flow rate (m^3/s) for each breach in `BTreeMap` order.
fn eval_breach_rates(
    hull: &HullSpec,
    breaches: &BTreeMap<u64, Breach>,
    volumes: &[f64],
    pose: Pose,
    waterline: &impl WaterlineQuery,
    out: &mut Vec<(usize, f64, f64, f64)>,
) {
    out.clear();
    for breach in breaches.values() {
        let c = breach.compartment;
        let comp = &hull.compartments[c];
        let a_eff = breach.effective_area_m2();
        let breach_world = pose.point_to_world(breach.local_pos);
        let ext_y = waterline.waterline_y_at(breach_world);
        if a_eff <= 0.0 {
            out.push((c, 0.0, ext_y, breach_world.y));
            continue;
        }
        let (int_y, _) = compartment_water_world_y_and_area(comp, volumes[c], pose);

        let h_ext = (ext_y - breach_world.y).max(0.0);
        let h_int = if volumes[c] > 0.0 { (int_y - breach_world.y).max(0.0) } else { 0.0 };
        let delta_h = h_ext - h_int;
        let v_max = comp.max_flood_volume_m3();

        let q = if delta_h > 0.0 && volumes[c] < v_max {
            breach.discharge_coeff * a_eff * libm::sqrt(2.0 * GRAVITY * delta_h)
        } else if delta_h < 0.0 && volumes[c] > 0.0 {
            -breach.discharge_coeff * a_eff * libm::sqrt(2.0 * GRAVITY * (-delta_h))
        } else {
            0.0
        };
        out.push((c, q, ext_y, breach_world.y));
    }
}

/// Computes the shared boundary / overlap coordinate between two 1D intervals `[min_a, max_a]`
/// and `[min_b, max_b]`. Exact for touching faces, overlapping hatches, and separated intervals.
#[inline]
fn shared_boundary_coord(min_a: f64, max_a: f64, min_b: f64, max_b: f64) -> f64 {
    0.5 * (min_a.max(min_b) + max_a.min(max_b))
}

/// Evaluates instantaneous signed cross-flooding flow rate (m^3/s, positive `from -> to`)
/// for each bulkhead opening.
fn eval_opening_rates(hull: &HullSpec, volumes: &[f64], pose: Pose, out: &mut Vec<(f64, f64)>) {
    out.clear();
    for opening in &hull.openings {
        let comp_a = &hull.compartments[opening.from];
        let comp_b = &hull.compartments[opening.to];
        let sill_x = shared_boundary_coord(comp_a.min_m.x, comp_a.max_m.x, comp_b.min_m.x, comp_b.max_m.x);
        let sill_z = shared_boundary_coord(comp_a.min_m.z, comp_a.max_m.z, comp_b.min_m.z, comp_b.max_m.z);
        let sill_local = DVec3::new(sill_x, opening.sill_y_m, sill_z);
        let sill_world_y = pose.point_to_world(sill_local).y;

        let a_eff = opening.effective_area_m2();
        if a_eff <= 0.0 {
            out.push((0.0, sill_world_y));
            continue;
        }

        let (y_a, _) = compartment_water_world_y_and_area(comp_a, volumes[opening.from], pose);
        let (y_b, _) = compartment_water_world_y_and_area(comp_b, volumes[opening.to], pose);

        let h_a = if volumes[opening.from] > 0.0 { (y_a - sill_world_y).max(0.0) } else { 0.0 };
        let h_b = if volumes[opening.to] > 0.0 { (y_b - sill_world_y).max(0.0) } else { 0.0 };
        let delta_h = h_a - h_b;

        let q = if delta_h > 0.0 && volumes[opening.from] > 0.0 && volumes[opening.to] < comp_b.max_flood_volume_m3() {
            opening.discharge_coeff * a_eff * libm::sqrt(2.0 * GRAVITY * delta_h)
        } else if delta_h < 0.0 && volumes[opening.to] > 0.0 && volumes[opening.from] < comp_a.max_flood_volume_m3() {
            -opening.discharge_coeff * a_eff * libm::sqrt(2.0 * GRAVITY * (-delta_h))
        } else {
            0.0
        };
        out.push((q, sill_world_y));
    }
}

/// Evaluates instantaneous volumetric pump rate (m^3/s, `>= 0`) for each pump.
fn eval_pump_rates(hull: &HullSpec, volumes: &[f64], out: &mut Vec<f64>) {
    out.clear();
    for p in &hull.pumps {
        out.push(if volumes[p.compartment] > 0.0 { p.effective_rate_m3_s() } else { 0.0 });
    }
}

/// Applies breach, internal opening, and pump transfers over step `dt` with equilibrium and
/// physical capacity clamping, guaranteeing exact conservation of internal water mass.
fn apply_transfers(
    hull: &HullSpec,
    volumes: &mut [f64],
    dt: f64,
    pose: Pose,
    breach_rates: &[(usize, f64, f64, f64)],
    opening_rates: &[(f64, f64)],
    pump_rates: &[f64],
) -> (f64, f64) {
    let mut net_breach_vol = 0.0;
    let mut total_pumped_vol = 0.0;

    // 1. External hull breaches.
    for &(c, q, ext_y, breach_world_y) in breach_rates {
        if q == 0.0 {
            continue;
        }
        let comp = &hull.compartments[c];
        let (int_y, a_eff_c) = compartment_water_world_y_and_area(comp, volumes[c], pose);
        let v_max = comp.max_flood_volume_m3();

        let dv_raw = q * dt;
        let dv = if dv_raw > 0.0 {
            let space = (v_max - volumes[c]).max(0.0);
            let mut limited = dv_raw.min(space);
            if volumes[c] > 0.0 && int_y > breach_world_y {
                let eq_cap = (ext_y - int_y).max(0.0) * a_eff_c;
                limited = limited.min(eq_cap);
            }
            limited
        } else {
            let target_y = ext_y.max(breach_world_y);
            let eq_drain = (int_y - target_y).max(0.0) * a_eff_c;
            -((-dv_raw).min(volumes[c]).min(eq_drain))
        };
        volumes[c] = (volumes[c] + dv).clamp(0.0, v_max);
        net_breach_vol += dv;
    }

    // 2. Internal bulkhead openings (exact symmetric transfer: -dv on sender, +dv on receiver).
    for (opening, &(q, sill_world_y)) in hull.openings.iter().zip(opening_rates.iter()) {
        if q == 0.0 {
            continue;
        }
        let a = opening.from;
        let b = opening.to;
        let comp_a = &hull.compartments[a];
        let comp_b = &hull.compartments[b];
        let (y_a, a_eff_a) = compartment_water_world_y_and_area(comp_a, volumes[a], pose);
        let (y_b, a_eff_b) = compartment_water_world_y_and_area(comp_b, volumes[b], pose);
        let eq_factor = (a_eff_a * a_eff_b) / (a_eff_a + a_eff_b);

        if q > 0.0 {
            let avail_a = ((y_a - sill_world_y).max(0.0) * a_eff_a).min(volumes[a]);
            let space_b = (comp_b.max_flood_volume_m3() - volumes[b]).max(0.0);
            let mut dv = (q * dt).min(avail_a).min(space_b).max(0.0);
            if volumes[b] > 0.0 && y_b > sill_world_y {
                let eq_ab = (y_a - y_b).max(0.0) * eq_factor;
                dv = dv.min(eq_ab);
            }
            volumes[a] -= dv;
            volumes[b] += dv;
        } else {
            let avail_b = ((y_b - sill_world_y).max(0.0) * a_eff_b).min(volumes[b]);
            let space_a = (comp_a.max_flood_volume_m3() - volumes[a]).max(0.0);
            let mut dv = ((-q) * dt).min(avail_b).min(space_a).max(0.0);
            if volumes[a] > 0.0 && y_a > sill_world_y {
                let eq_ba = (y_b - y_a).max(0.0) * eq_factor;
                dv = dv.min(eq_ba);
            }
            volumes[b] -= dv;
            volumes[a] += dv;
        }
    }

    // 3. Bilge pumps.
    for (pump, &rate) in hull.pumps.iter().zip(pump_rates.iter()) {
        let eff_rate = rate.max(pump.effective_rate_m3_s());
        if eff_rate <= 0.0 || volumes[pump.compartment] <= 0.0 {
            continue;
        }
        let dv = (eff_rate * dt).min(volumes[pump.compartment]).max(0.0);
        volumes[pump.compartment] -= dv;
        total_pumped_vol += dv;
    }

    (net_breach_vol, total_pumped_vol)
}
