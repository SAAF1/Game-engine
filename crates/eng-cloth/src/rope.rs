use crate::collider::{Collider, Link, ParticleState, impl_particle_body, solve_links, update_link_tensions, vec_len};
use crate::error::ClothError;
use crate::material::RopeMaterial;
use crate::wind::WindField;
use glam::DVec3;

/// Standard gravitational acceleration, m/s^2.
pub const DEFAULT_GRAVITY: DVec3 = DVec3::new(0.0, -9.80665, 0.0);

/// Recorded when a rope segment snaps under excessive tension.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RopeSnapEvent {
    pub segment: usize,
    pub tension_n: f64,
    pub position: DVec3,
}

/// 1D physical rope, cable, stay, halyard, mooring line, or tether solved with deterministic XPBD.
#[derive(Clone, Debug)]
pub struct RopeBody {
    material: RopeMaterial,
    state: ParticleState,
    segments: Vec<Link>,
    bends: Vec<Link>,
    snaps: Vec<RopeSnapEvent>,
}

impl RopeBody {
    pub fn line(start: DVec3, end: DVec3, segments: usize, material: RopeMaterial) -> Result<Self, ClothError> {
        material.validate()?;
        if segments == 0 {
            return Err(ClothError::InvalidGeometry("rope must have at least 1 segment"));
        }
        let total_len = vec_len(end - start);
        if !start.is_finite() || !end.is_finite() || !total_len.is_finite() || total_len <= 1e-6 {
            return Err(ClothError::InvalidGeometry("rope endpoints must be distinct and finite"));
        }
        let seg_len = total_len / (segments as f64);
        let seg_mass = material.linear_density_kg_m * seg_len;
        let positions = (0..=segments).map(|i| start.lerp(end, (i as f64) / (segments as f64))).collect();
        let mut dry_masses = vec![0.0; segments + 1];
        let segs = (0..segments)
            .map(|i| {
                dry_masses[i] += 0.5 * seg_mass;
                dry_masses[i + 1] += 0.5 * seg_mass;
                Link::new(i, i + 1, seg_len, seg_len / material.axial_rigidity_n, material.breaking_load_n)
            })
            .collect();
        let bends = (0..segments.saturating_sub(1))
            .map(|i| Link::new(i, i + 2, 2.0 * seg_len, material.bend_compliance, None))
            .collect();
        Ok(Self {
            material,
            state: ParticleState::new(positions, dry_masses, 12),
            segments: segs,
            bends,
            snaps: Vec::new(),
        })
    }

    impl_particle_body!(2.5, |m: &RopeMaterial| 0.5 * m.diameter_m);

    pub fn material(&self) -> &RopeMaterial {
        &self.material
    }
    pub fn segment_tension_n(&self, index: usize) -> f64 {
        self.segments.get(index).map_or(0.0, |s| if s.broken { 0.0 } else { s.tension_n })
    }
    pub fn is_segment_broken(&self, index: usize) -> bool {
        self.segments.get(index).is_some_and(|s| s.broken)
    }
    pub fn current_length(&self) -> f64 {
        self.segments
            .iter()
            .filter(|s| !s.broken)
            .map(|s| vec_len(self.state.positions[s.b] - self.state.positions[s.a]))
            .sum()
    }
    pub fn rest_length(&self) -> f64 {
        self.segments.iter().filter(|s| !s.broken).map(|s| s.rest_length).sum()
    }
    pub fn snaps(&self) -> &[RopeSnapEvent] {
        &self.snaps
    }
    pub fn take_snaps(&mut self) -> Vec<RopeSnapEvent> {
        std::mem::take(&mut self.snaps)
    }

    pub fn step(
        &mut self,
        dt: f64,
        wind: &dyn WindField,
        colliders: &[Collider],
        external_forces: Option<&[DVec3]>,
    ) -> Result<(), ClothError> {
        if let Some(ext) = external_forces {
            if ext.len() != self.state.positions.len() {
                return Err(ClothError::InvalidStep("external_forces length must match node count"));
            }
            if ext.iter().any(|f| !f.is_finite()) {
                return Err(ClothError::InvalidStep("external_forces must contain finite vectors"));
            }
        }
        let elem_size = self.segments.first().map_or(0.25, |s| s.rest_length);
        let ctx = self.state.step_setup(dt, wind, self.material.max_water_absorption, elem_size)?;
        let (rho, dt_sub, inv_dt_sq, mass_scale, inv_masses, node_wind) =
            (ctx.rho, ctx.dt_sub, ctx.inv_dt_sq, ctx.mass_scale, ctx.inv_masses, ctx.wind);
        let inv_dt_damp = libm::exp(-self.material.damping * dt_sub) / dt_sub;
        let mut forces = vec![DVec3::ZERO; self.state.positions.len()];

        for _ in 0..self.state.substeps {
            self.state.init_forces(&mut forces, mass_scale, external_forces);

            let mut aero_total = DVec3::ZERO;
            for seg in &self.segments {
                let edge = self.state.positions[seg.b] - self.state.positions[seg.a];
                let len = vec_len(edge);
                if seg.broken || len <= 1e-12 {
                    continue;
                }
                let v_rel = 0.5 * (node_wind[seg.a] + node_wind[seg.b])
                    - 0.5 * (self.state.velocities[seg.a] + self.state.velocities[seg.b]);
                let dir = edge / len;
                let v_perp = v_rel - dir * v_rel.dot(dir);
                let speed = vec_len(v_perp);
                if speed > 1e-12 {
                    let f_mag = 0.5 * rho * (self.material.diameter_m * len) * self.material.drag_coeff * speed * speed;
                    let f_drag = v_perp * (f_mag / speed);
                    aero_total += f_drag;
                    let w_eff = 0.5 * inv_masses[seg.a].max(inv_masses[seg.b]);
                    let f_app = f_drag * (0.5 / (1.0 + w_eff * f_mag * dt_sub / speed));
                    forces[seg.a] += f_app;
                    forces[seg.b] += f_app;
                }
            }
            self.state.last_aero_force_n = aero_total;

            self.state.predict(&forces, &inv_masses, dt_sub);
            solve_links(&mut self.state.positions, &inv_masses, &mut self.segments, inv_dt_sq, 4);

            if self.material.bend_compliance > 0.0 {
                for (i, bend) in self.bends.iter_mut().enumerate() {
                    bend.lambda = 0.0;
                    if !self.segments[i].broken && !self.segments[i + 1].broken {
                        bend.solve(&mut self.state.positions, &inv_masses, inv_dt_sq, true);
                    }
                }
            }

            self.state.finish_substep(colliders, 0.5 * self.material.diameter_m, inv_dt_damp);

            let snaps = &mut self.snaps;
            update_link_tensions(&mut self.segments, &self.state.positions, inv_dt_sq, |segment, _, tension_n, pos| {
                snaps.push(RopeSnapEvent { segment, tension_n, position: pos });
            });
        }
        Ok(())
    }
}
