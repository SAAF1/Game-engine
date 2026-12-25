//! Deterministic progressive flooding, Torricelli breach inflow, pressurized up-flooding,
//! symmetric bulkhead cross-flooding, bilge pumping, and carpenter patching RK2 ODE solver.

use std::collections::BTreeMap;

use eng_core::{DVec3, GRAVITY, Pose};
use glam::DVec2;
use serde::{Deserialize, Serialize};

use crate::compartment::{Breach, HullSpec, PatchJob};
use crate::error::{FloodError, check_finite, check_non_negative, check_pose, check_positive, check_unit_closed};
use crate::hydrostatics::{StabilitySnapshot, VesselState, VesselStatus, evaluate_stability_trusted, hydrostatic_pose};

pub const DEFAULT_MAX_SUBSTEP_S: f64 = 0.05;
const MAX_SUBSTEPS_PER_CALL: usize = 200_000;

pub trait WaterlineQuery {
    fn waterline_y_at(&self, world_pos: DVec3) -> f64;
}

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

impl<F: Fn(DVec3) -> f64> WaterlineQuery for F {
    #[inline]
    fn waterline_y_at(&self, world_pos: DVec3) -> f64 {
        (self)(world_pos)
    }
}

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

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FloodMetrics {
    pub sim_time_s: f64,
    pub total_flood_mass_kg: f64,
    pub total_flood_volume_m3: f64,
    pub total_mass_kg: f64,
    pub net_inflow_rate_m3_s: f64,
    pub breach_inflow_rate_m3_s: f64,
    pub pump_outflow_rate_m3_s: f64,
    pub total_pumped_volume_m3: f64,
    pub local_cg_offset_m: DVec3,
    pub world_cg_offset_m: DVec3,
    pub added_mass_kg: f64,
    pub added_inertia_kg_m2: DVec3,
    pub combined_inertia_kg_m2: DVec3,
    pub draft_m: f64,
    pub freeboard_m: f64,
    pub min_freeboard_m: f64,
    pub heel_rad: f64,
    pub trim_rad: f64,
    pub gm_t_eff_m: f64,
    pub gm_l_eff_m: f64,
    pub delta_gm_t_fs_m: f64,
    pub status: VesselStatus,
    pub stability: StabilitySnapshot,
}

#[derive(Clone, Debug, Default)]
struct SolverScratch {
    v_mid: Vec<f64>,
    int_y: Vec<f64>,
    a_eff: Vec<f64>,
    head_y: Vec<f64>,
    pressurized: Vec<bool>,
    breach_rates: Vec<(usize, f64, f64, f64)>,
    opening_rates: Vec<(f64, f64)>,
    dv_open: Vec<f64>,
    comp_out: Vec<f64>,
    comp_in: Vec<f64>,
    breach_in: Vec<f64>,
    breach_out: Vec<f64>,
    pump_req: Vec<f64>,
    completed_patches: Vec<u64>,
}

impl SolverScratch {
    fn new(n_comp: usize, n_open: usize) -> Self {
        Self {
            v_mid: vec![0.0; n_comp],
            int_y: vec![0.0; n_comp],
            a_eff: vec![0.0; n_comp],
            head_y: vec![0.0; n_comp],
            pressurized: vec![false; n_comp],
            breach_rates: Vec::with_capacity(8),
            opening_rates: Vec::with_capacity(n_open),
            dv_open: vec![0.0; n_open],
            comp_out: vec![0.0; n_comp],
            comp_in: vec![0.0; n_comp],
            breach_in: vec![0.0; n_comp],
            breach_out: vec![0.0; n_comp],
            pump_req: vec![0.0; n_comp],
            completed_patches: Vec::with_capacity(4),
        }
    }
}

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
    pub fn new(hull: HullSpec) -> Result<Self, FloodError> {
        hull.validate()?;
        let n = hull.compartments.len();
        let volumes_m3 = vec![0.0; n];
        let stability = evaluate_stability_trusted(&hull, &volumes_m3, 1.0)?;
        let pose = hydrostatic_pose(&hull, &stability, 0.0, DVec2::ZERO, 0.0);
        let scratch = SolverScratch::new(n, hull.openings.len());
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

    pub fn hull(&self) -> &HullSpec {
        &self.hull
    }
    pub fn compartment_volumes_m3(&self) -> &[f64] {
        &self.volumes_m3
    }
    pub fn breaches(&self) -> &BTreeMap<u64, Breach> {
        &self.breaches
    }
    pub fn patch_jobs(&self) -> &BTreeMap<u64, PatchJob> {
        &self.patch_jobs
    }
    pub fn pose(&self) -> Pose {
        self.pose
    }
    pub fn stability(&self) -> StabilitySnapshot {
        self.last_stability
    }

    pub fn compartment_statuses(&self) -> Vec<CompartmentStatus> {
        let rho = self.hull.water_density_kg_m3;
        self.hull
            .compartments
            .iter()
            .zip(&self.volumes_m3)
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

    pub fn vessel_state(&self) -> VesselState {
        VesselState {
            compartment_volumes_m3: self.volumes_m3.clone(),
            pose: self.pose,
            sim_time_s: self.sim_time_s,
            total_pumped_volume_m3: self.total_pumped_volume_m3,
        }
    }

    pub fn set_world_placement(&mut self, world_xz: DVec2, yaw_rad: f64) -> Result<(), FloodError> {
        check_finite("world_xz.x", world_xz.x)?;
        check_finite("world_xz.y", world_xz.y)?;
        check_finite("yaw_rad", yaw_rad)?;
        self.world_xz = world_xz;
        self.yaw_rad = yaw_rad;
        self.pose = hydrostatic_pose(&self.hull, &self.last_stability, 0.0, world_xz, yaw_rad);
        Ok(())
    }

    pub fn set_max_substep_s(&mut self, max_substep_s: f64) -> Result<(), FloodError> {
        check_positive("max_substep_s", max_substep_s)?;
        self.max_substep_s = max_substep_s;
        Ok(())
    }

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
        self.volumes_m3[compartment] = volume_m3.min(self.hull.compartments[compartment].max_flood_volume_m3());
        self.refresh_stability(0.0)?;
        Ok(self.last_stability)
    }

    pub fn add_breach(&mut self, breach: Breach) -> Result<u64, FloodError> {
        breach.validate(self.hull.compartments.len())?;
        let id = self.next_breach_id;
        self.next_breach_id += 1;
        self.breaches.insert(id, breach);
        Ok(id)
    }

    pub fn set_breach_plugged(&mut self, breach_id: u64, plugged_fraction: f64) -> Result<(), FloodError> {
        check_unit_closed("plugged_fraction", plugged_fraction)?;
        self.breaches.get_mut(&breach_id).ok_or(FloodError::UnknownBreach(breach_id))?.plugged_fraction =
            plugged_fraction;
        Ok(())
    }

    pub fn remove_breach(&mut self, breach_id: u64) -> Result<Breach, FloodError> {
        self.patch_jobs.remove(&breach_id);
        self.breaches.remove(&breach_id).ok_or(FloodError::UnknownBreach(breach_id))
    }

    pub fn start_patch_job(&mut self, job: PatchJob) -> Result<(), FloodError> {
        job.validate()?;
        if !self.breaches.contains_key(&job.breach_id) {
            return Err(FloodError::UnknownBreach(job.breach_id));
        }
        self.patch_jobs.insert(job.breach_id, job);
        Ok(())
    }

    pub fn set_opening_open_fraction(&mut self, opening_index: usize, open_fraction: f64) -> Result<(), FloodError> {
        let count = self.hull.openings.len();
        if opening_index >= count {
            return Err(FloodError::InvalidOpening { index: opening_index, count });
        }
        check_unit_closed("open_fraction", open_fraction)?;
        self.hull.openings[opening_index].open_fraction = open_fraction;
        Ok(())
    }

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

    /// Advances flooding in standalone hydrostatic mode.
    pub fn step(&mut self, dt_s: f64, waterline: &impl WaterlineQuery) -> Result<FloodMetrics, FloodError> {
        let water_ref = waterline.waterline_y_at(DVec3::new(self.world_xz.x, 0.0, self.world_xz.y));
        check_finite("waterline_y", water_ref)?;
        self.step_inner(dt_s, None, Some(water_ref), waterline)
    }

    /// Advances flooding using an externally supplied rigid-body `pose`.
    pub fn step_with_pose(
        &mut self,
        dt_s: f64,
        pose: Pose,
        waterline: &impl WaterlineQuery,
    ) -> Result<FloodMetrics, FloodError> {
        check_pose(pose)?;
        let probe = waterline.waterline_y_at(pose.position);
        check_finite("waterline_y", probe)?;
        self.step_inner(dt_s, Some(pose), None, waterline)
    }

    fn step_inner(
        &mut self,
        dt_s: f64,
        fixed_pose: Option<Pose>,
        water_ref: Option<f64>,
        waterline: &impl WaterlineQuery,
    ) -> Result<FloodMetrics, FloodError> {
        check_non_negative("dt_s", dt_s)?;
        let substeps = self.compute_substeps(dt_s)?;

        if let Some(p) = fixed_pose {
            self.pose = p;
        } else if let Some(wr) = water_ref {
            self.refresh_stability(wr)?;
        }

        if dt_s == 0.0 {
            if fixed_pose.is_some() {
                self.last_stability =
                    evaluate_stability_trusted(&self.hull, &self.volumes_m3, self.breach_loll_sign())?;
            }
            return Ok(self.build_metrics(0.0, 0.0, 0.0));
        }

        let h = dt_s / (substeps as f64);
        let (mut total_breach_vol, mut total_pumped_vol) = (0.0, 0.0);
        for _ in 0..substeps {
            let pose0 = fixed_pose.unwrap_or(self.pose);
            let (dv_b, dv_p) = self.rk2_substep(h, pose0, water_ref, waterline)?;
            total_breach_vol += dv_b;
            total_pumped_vol += dv_p;
            self.sim_time_s += h;
            if let Some(wr) = water_ref {
                self.refresh_stability(wr)?;
            }
        }
        if let Some(p) = fixed_pose {
            self.pose = p;
            self.last_stability = evaluate_stability_trusted(&self.hull, &self.volumes_m3, self.breach_loll_sign())?;
        }
        Ok(self.build_metrics(
            (total_breach_vol - total_pumped_vol) / dt_s,
            total_breach_vol / dt_s,
            total_pumped_vol / dt_s,
        ))
    }

    fn compute_substeps(&self, dt_s: f64) -> Result<usize, FloodError> {
        if dt_s == 0.0 {
            return Ok(1);
        }
        let ratio = dt_s / self.max_substep_s;
        if !ratio.is_finite() || ratio > MAX_SUBSTEPS_PER_CALL as f64 {
            return Err(FloodError::OutOfRange {
                field: "dt_s".into(),
                value: dt_s,
                expected: "dt_s / max_substep_s <= 200_000",
            });
        }
        Ok((libm::ceil(ratio) as usize).max(1))
    }

    fn breach_loll_sign(&self) -> f64 {
        let weighted_x: f64 = self.breaches.values().map(|b| b.effective_area_m2() * b.local_pos.x).sum();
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
        self.last_stability = evaluate_stability_trusted(&self.hull, &self.volumes_m3, sign)?;
        self.pose = hydrostatic_pose(&self.hull, &self.last_stability, water_y_ref, self.world_xz, self.yaw_rad);
        Ok(())
    }

    fn rk2_substep(
        &mut self,
        h: f64,
        pose0: Pose,
        hydrostatic_water_ref: Option<f64>,
        waterline: &impl WaterlineQuery,
    ) -> Result<(f64, f64), FloodError> {
        let half_h = 0.5 * h;

        eval_rates(&self.hull, &self.breaches, &self.volumes_m3, pose0, waterline, &mut self.scratch)?;
        self.scratch.v_mid.copy_from_slice(&self.volumes_m3);
        let mut v_mid = core::mem::take(&mut self.scratch.v_mid);
        apply_transfers(&self.hull, &mut v_mid, half_h, pose0, &mut self.scratch);
        self.scratch.v_mid = v_mid;

        self.advance_patch_jobs(half_h);

        let pose_mid = if let Some(wr) = hydrostatic_water_ref {
            let stab_mid = evaluate_stability_trusted(&self.hull, &self.scratch.v_mid, self.breach_loll_sign())?;
            hydrostatic_pose(&self.hull, &stab_mid, wr, self.world_xz, self.yaw_rad)
        } else {
            pose0
        };

        let v_mid_ref = core::mem::take(&mut self.scratch.v_mid);
        let res = eval_rates(&self.hull, &self.breaches, &v_mid_ref, pose_mid, waterline, &mut self.scratch);
        self.scratch.v_mid = v_mid_ref;
        res?;

        self.advance_patch_jobs(half_h);
        let (dv_breach, dv_pumped) = apply_transfers(&self.hull, &mut self.volumes_m3, h, pose_mid, &mut self.scratch);
        self.total_pumped_volume_m3 += dv_pumped;
        Ok((dv_breach, dv_pumped))
    }

    fn advance_patch_jobs(&mut self, dt_s: f64) {
        if self.patch_jobs.is_empty() {
            return;
        }
        self.scratch.completed_patches.clear();
        for (&id, job) in &self.patch_jobs {
            if let Some(b) = self.breaches.get_mut(&id) {
                if b.plugged_fraction < job.target_plugged_fraction {
                    b.plugged_fraction =
                        (b.plugged_fraction + job.plug_rate_per_s * dt_s).min(job.target_plugged_fraction);
                }
                if b.plugged_fraction >= job.target_plugged_fraction - 1e-12 {
                    b.plugged_fraction = job.target_plugged_fraction;
                    self.scratch.completed_patches.push(id);
                }
            } else {
                self.scratch.completed_patches.push(id);
            }
        }
        for &id in &self.scratch.completed_patches {
            self.patch_jobs.remove(&id);
        }
    }

    fn build_metrics(&self, net_inflow: f64, breach_inflow: f64, pump_outflow: f64) -> FloodMetrics {
        let s = self.last_stability;
        let local_cg_offset_m = s.combined_cg_m - self.hull.dry_cg_m;
        FloodMetrics {
            sim_time_s: self.sim_time_s,
            total_flood_mass_kg: s.total_flood_mass_kg,
            total_flood_volume_m3: s.total_flood_volume_m3,
            total_mass_kg: s.total_mass_kg,
            net_inflow_rate_m3_s: net_inflow,
            breach_inflow_rate_m3_s: breach_inflow,
            pump_outflow_rate_m3_s: pump_outflow,
            total_pumped_volume_m3: self.total_pumped_volume_m3,
            local_cg_offset_m,
            world_cg_offset_m: self.pose.rotation * local_cg_offset_m,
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
fn shared_boundary_coord(min_a: f64, max_a: f64, min_b: f64, max_b: f64) -> f64 {
    0.5 * (min_a.max(min_b) + max_a.min(max_b))
}

/// Evaluates instantaneous breach rates, pressurized full-compartment piezometric heads,
/// and internal bulkhead opening flow rates.
fn eval_rates(
    hull: &HullSpec,
    breaches: &BTreeMap<u64, Breach>,
    volumes: &[f64],
    pose: Pose,
    waterline: &impl WaterlineQuery,
    scratch: &mut SolverScratch,
) -> Result<(), FloodError> {
    for (c, (comp, &vol)) in hull.compartments.iter().zip(volumes).enumerate() {
        let (y, a) = comp.water_surface_world_y_and_area(vol, pose);
        scratch.int_y[c] = y;
        scratch.a_eff[c] = a;
        scratch.head_y[c] = y;
        scratch.pressurized[c] = false;
    }

    // 1. External hull breaches + piezometric pressurization of full submerged compartments.
    scratch.breach_rates.clear();
    for breach in breaches.values() {
        let c = breach.compartment;
        let comp = &hull.compartments[c];
        let a_eff = breach.effective_area_m2();
        let bw = pose.point_to_world(breach.local_pos);
        let ext_y = waterline.waterline_y_at(bw);
        check_finite("waterline_y", ext_y)?;
        if a_eff <= 0.0 {
            scratch.breach_rates.push((c, 0.0, ext_y, bw.y));
            continue;
        }
        let int_y = scratch.int_y[c];
        let v_max = comp.max_flood_volume_m3();
        let h_ext = (ext_y - bw.y).max(0.0);
        let h_int = if volumes[c] > 0.0 { (int_y - bw.y).max(0.0) } else { 0.0 };
        let dh = h_ext - h_int;
        let q = if dh > 0.0 {
            breach.discharge_coeff * a_eff * libm::sqrt(2.0 * GRAVITY * dh)
        } else if dh < 0.0 && volumes[c] > 0.0 {
            -breach.discharge_coeff * a_eff * libm::sqrt(2.0 * GRAVITY * (-dh))
        } else {
            0.0
        };
        if volumes[c] >= v_max * (1.0 - 1e-5) && ext_y > scratch.head_y[c] {
            scratch.head_y[c] = ext_y;
            scratch.pressurized[c] = true;
        }
        scratch.breach_rates.push((c, q, ext_y, bw.y));
    }

    // Propagate piezometric head through chains of full connected compartments.
    for _ in 0..2 {
        for o in &hull.openings {
            if o.effective_area_m2() <= 0.0 {
                continue;
            }
            let (a, b) = (o.from, o.to);
            if scratch.pressurized[a]
                && volumes[b] >= hull.compartments[b].max_flood_volume_m3() * (1.0 - 1e-5)
                && scratch.head_y[a] > scratch.head_y[b]
            {
                scratch.head_y[b] = scratch.head_y[a];
                scratch.pressurized[b] = true;
            }
            if scratch.pressurized[b]
                && volumes[a] >= hull.compartments[a].max_flood_volume_m3() * (1.0 - 1e-5)
                && scratch.head_y[b] > scratch.head_y[a]
            {
                scratch.head_y[a] = scratch.head_y[b];
                scratch.pressurized[a] = true;
            }
        }
    }

    // 2. Internal bulkhead openings using piezometric head (enables ceiling-hatch up-flooding).
    scratch.opening_rates.clear();
    for o in &hull.openings {
        let (ca, cb) = (&hull.compartments[o.from], &hull.compartments[o.to]);
        let sill_local = DVec3::new(
            shared_boundary_coord(ca.min_m.x, ca.max_m.x, cb.min_m.x, cb.max_m.x),
            o.sill_y_m,
            shared_boundary_coord(ca.min_m.z, ca.max_m.z, cb.min_m.z, cb.max_m.z),
        );
        let sill_y = pose.point_to_world(sill_local).y;
        let a_eff = o.effective_area_m2();
        if a_eff <= 0.0 {
            scratch.opening_rates.push((0.0, sill_y));
            continue;
        }
        let h_a = if volumes[o.from] > 0.0 { (scratch.head_y[o.from] - sill_y).max(0.0) } else { 0.0 };
        let h_b = if volumes[o.to] > 0.0 { (scratch.head_y[o.to] - sill_y).max(0.0) } else { 0.0 };
        let dh = h_a - h_b;
        let q = if dh > 0.0 && volumes[o.from] > 0.0 && volumes[o.to] < cb.max_flood_volume_m3() {
            o.discharge_coeff * a_eff * libm::sqrt(2.0 * GRAVITY * dh)
        } else if dh < 0.0 && volumes[o.to] > 0.0 && volumes[o.from] < ca.max_flood_volume_m3() {
            -o.discharge_coeff * a_eff * libm::sqrt(2.0 * GRAVITY * (-dh))
        } else {
            0.0
        };
        scratch.opening_rates.push((q, sill_y));
    }
    Ok(())
}

/// Applies internal openings symmetrically and resolves external breaches + bilge pumps
/// simultaneously with equilibrium capping and exact internal mass conservation.
fn apply_transfers(
    hull: &HullSpec,
    volumes: &mut [f64],
    dt: f64,
    pose: Pose,
    scratch: &mut SolverScratch,
) -> (f64, f64) {
    for (c, (comp, &vol)) in hull.compartments.iter().zip(volumes.iter()).enumerate() {
        let (y, a) = comp.water_surface_world_y_and_area(vol, pose);
        scratch.int_y[c] = y;
        scratch.a_eff[c] = a;
    }
    scratch.comp_out.fill(0.0);
    scratch.comp_in.fill(0.0);
    scratch.breach_in.fill(0.0);
    scratch.breach_out.fill(0.0);
    scratch.pump_req.fill(0.0);

    // Desired external breach inflow/outflow per compartment with dry-and-wet equilibrium capping.
    for &(c, q, ext_y, bw_y) in &scratch.breach_rates {
        if q > 0.0 {
            let eq_cap = (ext_y - scratch.int_y[c]).max(0.0) * scratch.a_eff[c];
            scratch.breach_in[c] += (q * dt).min(eq_cap);
        } else if q < 0.0 {
            let drain_cap = (scratch.int_y[c] - ext_y.max(bw_y)).max(0.0) * scratch.a_eff[c];
            scratch.breach_out[c] += ((-q) * dt).min(drain_cap);
        }
    }
    for p in &hull.pumps {
        let r = p.effective_rate_m3_s();
        if r > 0.0 {
            scratch.pump_req[p.compartment] += r * dt;
        }
    }

    // 1. Compute desired internal opening transfers and scale symmetrically per compartment.
    scratch.dv_open.resize(hull.openings.len(), 0.0);
    for (k, (o, &(q, sill_y))) in hull.openings.iter().zip(&scratch.opening_rates).enumerate() {
        if q == 0.0 {
            scratch.dv_open[k] = 0.0;
            continue;
        }
        let (src, dst, sign) = if q > 0.0 { (o.from, o.to, 1.0) } else { (o.to, o.from, -1.0) };
        let (ys, a_s, yd, a_d) = (scratch.int_y[src], scratch.a_eff[src], scratch.int_y[dst], scratch.a_eff[dst]);
        let mut mag = libm::fabs(q) * dt;
        if scratch.pressurized[src] {
            mag = mag.min((scratch.head_y[src] - yd).max(0.0) * a_d).min(scratch.breach_in[src]);
        } else {
            mag = mag.min(((ys - sill_y).max(0.0) * a_s).min(volumes[src]));
            if volumes[dst] > 0.0 && yd > sill_y {
                mag = mag.min((ys - yd).max(0.0) * (a_s * a_d) / (a_s + a_d));
            }
        }
        mag = mag.max(0.0);
        scratch.dv_open[k] = sign * mag;
        scratch.comp_out[src] += mag;
        scratch.comp_in[dst] += mag;
    }

    // Symmetric scaling for sender availability and receiver capacity.
    for (k, o) in hull.openings.iter().enumerate() {
        let dv = scratch.dv_open[k];
        if dv == 0.0 {
            continue;
        }
        let (src, dst, mag) = if dv > 0.0 { (o.from, o.to, dv) } else { (o.to, o.from, -dv) };
        let src_avail = if scratch.pressurized[src] { scratch.breach_in[src] } else { volumes[src] };
        let dst_space = (hull.compartments[dst].max_flood_volume_m3() - volumes[dst]).max(0.0);
        let s_out = if scratch.comp_out[src] > src_avail && scratch.comp_out[src] > 0.0 {
            src_avail / scratch.comp_out[src]
        } else {
            1.0
        };
        let s_in = if scratch.comp_in[dst] > dst_space && scratch.comp_in[dst] > 0.0 {
            dst_space / scratch.comp_in[dst]
        } else {
            1.0
        };
        let actual = mag * s_out.min(s_in);
        volumes[src] -= actual;
        volumes[dst] += actual;
    }

    // 2. Apply external breaches and bilge pumps simultaneously so inflow offsets pumping on full compartments.
    let (mut net_breach_vol, mut total_pumped_vol) = (0.0, 0.0);
    for (c, (comp, vol)) in hull.compartments.iter().zip(volumes.iter_mut()).enumerate() {
        let v_max = comp.max_flood_volume_m3();
        let v0 = *vol;
        let b_net = scratch.breach_in[c] - scratch.breach_out[c];
        let pumped = scratch.pump_req[c].min((v0 + b_net.max(0.0)).max(0.0));
        let v_new = (v0 + b_net - pumped).clamp(0.0, v_max);
        *vol = v_new;
        net_breach_vol += v_new - v0 + pumped;
        total_pumped_vol += pumped;
    }

    (net_breach_vol, total_pumped_vol)
}
