use crate::collider::Collider;
use crate::error::ClothError;
use crate::material::RopeMaterial;
use crate::wind::WindField;
use glam::DVec3;

/// Standard gravitational acceleration, m/s^2.
pub const DEFAULT_GRAVITY: DVec3 = DVec3::new(0.0, -9.80665, 0.0);

/// Recorded when a rope segment snaps under excessive tension.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RopeSnapEvent {
    /// Segment index that snapped (`node segment` to `node segment + 1`).
    pub segment: usize,
    /// Peak tension measured in the segment when it snapped, Newtons.
    pub tension_n: f64,
    /// Midpoint world position of the snap.
    pub position: DVec3,
}

#[derive(Clone, Copy, Debug)]
struct Segment {
    a: usize,
    b: usize,
    rest_length: f64,
    compliance: f64,
    lambda: f64,
    tension_n: f64,
    broken: bool,
}

#[derive(Clone, Copy, Debug)]
struct BendConstraint {
    a: usize,
    b: usize,
    seg_left: usize,
    seg_right: usize,
    rest_length: f64,
    compliance: f64,
    lambda: f64,
}

/// A 1D physical rope, cable, stay, halyard, mooring line, or tether solved with XPBD.
///
/// Axial compliance is derived directly from `L_0 / axial_rigidity_n`, so Hooke's law
/// (`dL = F * L_0 / EA`) and catenary equilibrium hold quantitatively.
#[derive(Clone, Debug)]
pub struct RopeBody {
    material: RopeMaterial,
    positions: Vec<DVec3>,
    prev_positions: Vec<DVec3>,
    velocities: Vec<DVec3>,
    dry_masses: Vec<f64>,
    pinned: Vec<bool>,
    wetness: f64,
    segments: Vec<Segment>,
    bends: Vec<BendConstraint>,
    gravity: DVec3,
    substeps: usize,
    last_aero_force_n: DVec3,
    snaps: Vec<RopeSnapEvent>,
}

impl RopeBody {
    /// Creates a straight rope from `start` to `end` divided into `segments` equal links.
    pub fn line(start: DVec3, end: DVec3, segments: usize, material: RopeMaterial) -> Result<Self, ClothError> {
        material.validate()?;
        if segments == 0 {
            return Err(ClothError::InvalidGeometry("rope must have at least 1 segment"));
        }
        let total_len = (end - start).length();
        if !total_len.is_finite() || total_len <= 1e-6 {
            return Err(ClothError::InvalidGeometry("rope endpoints must be distinct and finite"));
        }

        let n = segments + 1;
        let seg_len = total_len / (segments as f64);
        let seg_mass = material.linear_density_kg_m * seg_len;
        let mut positions = Vec::with_capacity(n);
        let mut dry_masses = vec![0.0; n];
        for i in 0..n {
            let t = (i as f64) / (segments as f64);
            positions.push(start.lerp(end, t));
        }

        let stretch_compliance = seg_len / material.axial_rigidity_n;
        let mut segs = Vec::with_capacity(segments);
        for i in 0..segments {
            dry_masses[i] += 0.5 * seg_mass;
            dry_masses[i + 1] += 0.5 * seg_mass;
            segs.push(Segment {
                a: i,
                b: i + 1,
                rest_length: seg_len,
                compliance: stretch_compliance,
                lambda: 0.0,
                tension_n: 0.0,
                broken: false,
            });
        }

        let mut bends = Vec::with_capacity(segments.saturating_sub(1));
        for i in 0..segments.saturating_sub(1) {
            bends.push(BendConstraint {
                a: i,
                b: i + 2,
                seg_left: i,
                seg_right: i + 1,
                rest_length: 2.0 * seg_len,
                compliance: material.bend_compliance,
                lambda: 0.0,
            });
        }

        Ok(Self {
            material,
            prev_positions: positions.clone(),
            positions,
            velocities: vec![DVec3::ZERO; n],
            dry_masses,
            pinned: vec![false; n],
            wetness: 0.0,
            segments: segs,
            bends,
            gravity: DEFAULT_GRAVITY,
            substeps: 12,
            last_aero_force_n: DVec3::ZERO,
            snaps: Vec::new(),
        })
    }

    /// Sets gravitational acceleration, m/s^2.
    pub fn set_gravity(&mut self, gravity: DVec3) {
        self.gravity = gravity;
    }

    /// Sets the number of XPBD substeps per call to [`Self::step`].
    pub fn set_substeps(&mut self, substeps: usize) -> Result<(), ClothError> {
        if substeps == 0 {
            return Err(ClothError::InvalidStep("substeps must be >= 1"));
        }
        self.substeps = substeps;
        Ok(())
    }

    /// Pins node `index` at `world_pos` (infinite mass; zero velocity).
    pub fn set_pin(&mut self, index: usize, world_pos: DVec3) {
        if index < self.positions.len() {
            self.pinned[index] = true;
            self.positions[index] = world_pos;
            self.prev_positions[index] = world_pos;
            self.velocities[index] = DVec3::ZERO;
        }
    }

    /// Releases a previously pinned node so it moves dynamically.
    pub fn unpin(&mut self, index: usize) {
        if index < self.positions.len() {
            self.pinned[index] = false;
        }
    }

    /// Sets wetness directly in `[0.0, 1.0]`.
    pub fn set_wetness(&mut self, wetness: f64) {
        self.wetness = wetness.clamp(0.0, 1.0);
    }

    /// Updates wetness from rainfall, drying rate (from `eng-env::Weather`), and optional splash rate, mm/h.
    pub fn update_wetness(&mut self, rain_mm_h: f64, drying_mm_h: f64, splash_mm_h: f64, dt_s: f64) {
        if dt_s <= 0.0 || !dt_s.is_finite() {
            return;
        }
        // Nominal saturation water film thickness ~2.5 mm for a thick rope.
        let net_mm = (rain_mm_h.max(0.0) + splash_mm_h.max(0.0) - drying_mm_h.max(0.0)) * (dt_s / 3600.0);
        self.wetness = (self.wetness + net_mm / 2.5).clamp(0.0, 1.0);
    }

    /// Current wetness in `[0.0, 1.0]`.
    pub fn wetness(&self) -> f64 {
        self.wetness
    }

    /// Current world positions of all rope nodes.
    pub fn positions(&self) -> &[DVec3] {
        &self.positions
    }

    /// Current velocities of all rope nodes, m/s.
    pub fn velocities(&self) -> &[DVec3] {
        &self.velocities
    }

    /// Material configuration.
    pub fn material(&self) -> &RopeMaterial {
        &self.material
    }

    /// Current tension in segment `index`, Newtons (`0.0` if broken or out of range).
    pub fn segment_tension_n(&self, index: usize) -> f64 {
        self.segments.get(index).map_or(0.0, |s| if s.broken { 0.0 } else { s.tension_n })
    }

    /// True if segment `index` has snapped.
    pub fn is_segment_broken(&self, index: usize) -> bool {
        self.segments.get(index).is_some_and(|s| s.broken)
    }

    /// Total current length of all intact segments, metres.
    pub fn current_length(&self) -> f64 {
        self.segments.iter().filter(|s| !s.broken).map(|s| (self.positions[s.b] - self.positions[s.a]).length()).sum()
    }

    /// Rest length of all intact segments, metres.
    pub fn rest_length(&self) -> f64 {
        self.segments.iter().filter(|s| !s.broken).map(|s| s.rest_length).sum()
    }

    /// Total mass including absorbed water, kg.
    pub fn total_mass_kg(&self) -> f64 {
        let factor = 1.0 + self.wetness * self.material.max_water_absorption;
        self.dry_masses.iter().sum::<f64>() * factor
    }

    /// Total aerodynamic force exerted on the rope during the last substep, Newtons.
    pub fn last_aero_force_n(&self) -> DVec3 {
        self.last_aero_force_n
    }

    /// Snap events recorded since the last [`Self::take_snaps`].
    pub fn snaps(&self) -> &[RopeSnapEvent] {
        &self.snaps
    }

    /// Drains and returns recorded snap events.
    pub fn take_snaps(&mut self) -> Vec<RopeSnapEvent> {
        std::mem::take(&mut self.snaps)
    }

    /// Minimum signed clearance from all unpinned nodes to all colliders (minus rope radius).
    pub fn min_collider_clearance(&self, colliders: &[Collider]) -> f64 {
        let radius = 0.5 * self.material.diameter_m;
        let mut min_c = f64::INFINITY;
        for (i, &pos) in self.positions.iter().enumerate() {
            if self.pinned[i] {
                continue;
            }
            for collider in colliders {
                let c = collider.query(pos).signed_distance - radius;
                if c < min_c {
                    min_c = c;
                }
            }
        }
        min_c
    }

    /// Advances the rope by `dt` seconds using `wind`, `colliders`, and optional per-node `external_forces` (Newtons).
    pub fn step(
        &mut self,
        dt: f64,
        wind: &dyn WindField,
        colliders: &[Collider],
        external_forces: Option<&[DVec3]>,
    ) -> Result<(), ClothError> {
        if !dt.is_finite() || dt <= 0.0 {
            return Err(ClothError::InvalidStep("dt must be finite and > 0"));
        }
        if let Some(ext) = external_forces
            && ext.len() != self.positions.len()
        {
            return Err(ClothError::InvalidStep("external_forces length must match node count"));
        }

        let n = self.positions.len();
        let dt_sub = dt / (self.substeps as f64);
        let inv_dt_sq = 1.0 / (dt_sub * dt_sub);
        let mass_scale = 1.0 + self.wetness * self.material.max_water_absorption;
        let radius = 0.5 * self.material.diameter_m;
        let rho = wind.air_density();
        let damp_factor = libm::exp(-self.material.damping * dt_sub);

        let inv_masses: Vec<f64> =
            (0..n).map(|i| if self.pinned[i] { 0.0 } else { 1.0 / (self.dry_masses[i] * mass_scale) }).collect();

        let elem_size = self.segments.first().map_or(0.25, |s| s.rest_length);
        let node_wind: Vec<DVec3> = self.positions.iter().map(|&p| wind.wind_at(p, elem_size)).collect();

        let mut forces = vec![DVec3::ZERO; n];

        for _ in 0..self.substeps {
            // 1. External forces: gravity + optional loads + cross-flow cylindrical wind drag.
            for (i, force) in forces.iter_mut().enumerate() {
                *force = if self.pinned[i] {
                    DVec3::ZERO
                } else {
                    let mut f = self.gravity * (self.dry_masses[i] * mass_scale);
                    if let Some(ext) = external_forces {
                        f += ext[i];
                    }
                    f
                };
            }

            let mut aero_total = DVec3::ZERO;
            for seg in &self.segments {
                if seg.broken {
                    continue;
                }
                let w_seg = 0.5 * (node_wind[seg.a] + node_wind[seg.b]);
                let v_seg = 0.5 * (self.velocities[seg.a] + self.velocities[seg.b]);
                let v_rel = w_seg - v_seg;
                let edge = self.positions[seg.b] - self.positions[seg.a];
                let len = edge.length();
                if len > 1e-12 {
                    let dir = edge / len;
                    // Cross-flow component perpendicular to the rope axis.
                    let v_perp = v_rel - dir * v_rel.dot(dir);
                    let speed_perp = v_perp.length();
                    if speed_perp > 1e-12 {
                        let proj_area = self.material.diameter_m * len;
                        let f_drag = v_perp * (0.5 * rho * proj_area * self.material.drag_coeff * speed_perp);
                        aero_total += f_drag;
                        forces[seg.a] += 0.5 * f_drag;
                        forces[seg.b] += 0.5 * f_drag;
                    }
                }
            }
            self.last_aero_force_n = aero_total;

            // 2. Symplectic Euler prediction.
            for i in 0..n {
                self.prev_positions[i] = self.positions[i];
                if !self.pinned[i] {
                    self.velocities[i] += forces[i] * (inv_masses[i] * dt_sub);
                    self.positions[i] += self.velocities[i] * dt_sub;
                }
            }

            // 3. Reset XPBD Lagrange multipliers for this substep.
            for seg in &mut self.segments {
                seg.lambda = 0.0;
            }
            for bend in &mut self.bends {
                bend.lambda = 0.0;
            }

            // 4. Solve axial distance constraints (two symmetric forward + backward Gauss-Seidel sweeps).
            for pass in 0..4 {
                let len = self.segments.len();
                for idx in 0..len {
                    let k = if pass % 2 == 0 { idx } else { len - 1 - idx };
                    let seg = &mut self.segments[k];
                    if seg.broken {
                        continue;
                    }
                    let w1 = inv_masses[seg.a];
                    let w2 = inv_masses[seg.b];
                    let w_sum = w1 + w2;
                    if w_sum <= 0.0 {
                        continue;
                    }
                    let diff = self.positions[seg.a] - self.positions[seg.b];
                    let dist = diff.length();
                    if dist <= 1e-12 {
                        continue;
                    }
                    let c = dist - seg.rest_length;
                    let alpha_tilde = seg.compliance * inv_dt_sq;
                    let d_lambda = (-c - alpha_tilde * seg.lambda) / (w_sum + alpha_tilde);
                    seg.lambda += d_lambda;
                    let corr = (diff / dist) * d_lambda;
                    if w1 > 0.0 {
                        self.positions[seg.a] += corr * w1;
                    }
                    if w2 > 0.0 {
                        self.positions[seg.b] -= corr * w2;
                    }
                }
            }

            // 5. Solve bending constraints (next-nearest-neighbor curvature resistance).
            if self.material.bend_compliance > 0.0 {
                for bend in &mut self.bends {
                    if self.segments[bend.seg_left].broken || self.segments[bend.seg_right].broken {
                        continue;
                    }
                    let w1 = inv_masses[bend.a];
                    let w2 = inv_masses[bend.b];
                    let w_sum = w1 + w2;
                    if w_sum <= 0.0 {
                        continue;
                    }
                    let diff = self.positions[bend.a] - self.positions[bend.b];
                    let dist = diff.length();
                    if dist <= 1e-12 || dist >= bend.rest_length {
                        continue;
                    }
                    let c = dist - bend.rest_length;
                    let alpha_tilde = bend.compliance * inv_dt_sq;
                    let d_lambda = (-c - alpha_tilde * bend.lambda) / (w_sum + alpha_tilde);
                    bend.lambda += d_lambda;
                    let corr = (diff / dist) * d_lambda;
                    if w1 > 0.0 {
                        self.positions[bend.a] += corr * w1;
                    }
                    if w2 > 0.0 {
                        self.positions[bend.b] -= corr * w2;
                    }
                }
            }

            // 6. Analytical collider projection with friction.
            for collider in colliders {
                for i in 0..n {
                    if !self.pinned[i] {
                        collider.project_particle(&mut self.positions[i], self.prev_positions[i], radius);
                    }
                }
            }

            // 7. Velocity derivation & viscous damping.
            let inv_dt = 1.0 / dt_sub;
            for i in 0..n {
                if !self.pinned[i] {
                    self.velocities[i] = (self.positions[i] - self.prev_positions[i]) * (inv_dt * damp_factor);
                } else {
                    self.velocities[i] = DVec3::ZERO;
                }
            }

            // 8. Tension readout & physical breaking check.
            for (idx, seg) in self.segments.iter_mut().enumerate() {
                if seg.broken {
                    seg.tension_n = 0.0;
                    continue;
                }
                // Positive tension corresponds to stretching (c > 0 -> lambda < 0).
                let tension = (-seg.lambda * inv_dt_sq).max(0.0);
                seg.tension_n = tension;
                if let Some(limit) = self.material.breaking_load_n
                    && tension > limit
                {
                    seg.broken = true;
                    let mid = 0.5 * (self.positions[seg.a] + self.positions[seg.b]);
                    self.snaps.push(RopeSnapEvent { segment: idx, tension_n: tension, position: mid });
                }
            }
        }

        Ok(())
    }
}
