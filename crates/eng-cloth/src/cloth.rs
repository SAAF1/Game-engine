use crate::collider::{
    Collider, Link, ParticleState, impl_particle_body, norm_or, solve_links, update_link_tensions, vec_len,
};
use crate::error::ClothError;
use crate::material::ClothMaterial;
use crate::wind::WindField;
use glam::DVec3;
use std::collections::BTreeMap;

/// Recorded when a cloth edge tears under excessive tension.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClothTearEvent {
    pub edge: [usize; 2],
    pub tension_n: f64,
    pub position: DVec3,
}

#[derive(Clone, Copy, Debug)]
struct Dihedral {
    p: [usize; 4],
    edge_idx: usize,
    tris: [usize; 2],
    rest_angle: f64,
    compliance: f64,
}

#[derive(Clone, Copy, Debug)]
struct Triangle {
    verts: [usize; 3],
    edges: [usize; 3],
    torn: bool,
}

/// 2D woven cloth, sail, flag, banner, tarp, or cape solved with deterministic XPBD.
#[derive(Clone, Debug)]
pub struct ClothBody {
    material: ClothMaterial,
    state: ParticleState,
    triangles: Vec<Triangle>,
    edges: Vec<Link>,
    dihedrals: Vec<Dihedral>,
    tears: Vec<ClothTearEvent>,
}

impl ClothBody {
    #[allow(clippy::too_many_arguments)]
    pub fn grid(
        width_m: f64,
        height_m: f64,
        cols: usize,
        rows: usize,
        origin: DVec3,
        right_dir: DVec3,
        down_dir: DVec3,
        material: ClothMaterial,
    ) -> Result<Self, ClothError> {
        if !width_m.is_finite() || width_m <= 0.0 || !height_m.is_finite() || height_m <= 0.0 {
            return Err(ClothError::InvalidGeometry("grid width and height must be finite and > 0"));
        }
        if cols == 0 || rows == 0 {
            return Err(ClothError::InvalidGeometry("grid cols and rows must be >= 1"));
        }
        let (right, down) = (norm_or(right_dir, DVec3::ZERO), norm_or(down_dir, DVec3::ZERO));
        if right.length_squared() < 0.5 || down.length_squared() < 0.5 {
            return Err(ClothError::InvalidGeometry("grid axes must be non-zero"));
        }
        let stride = cols + 1;
        let positions = (0..=rows)
            .flat_map(|r| {
                let v = (r as f64) / (rows as f64);
                (0..=cols).map(move |c| origin + right * ((c as f64) / (cols as f64) * width_m) + down * (v * height_m))
            })
            .collect();
        let mut triangles = Vec::with_capacity(cols * rows * 2);
        for r in 0..rows {
            for c in 0..cols {
                let (a, b, d, e) = (r * stride + c, r * stride + c + 1, (r + 1) * stride + c, (r + 1) * stride + c + 1);
                triangles.extend(if (r + c) % 2 == 0 { [[a, b, e], [a, e, d]] } else { [[a, b, d], [b, e, d]] });
            }
        }
        Self::from_mesh(positions, triangles, material)
    }

    pub fn from_mesh(
        positions: Vec<DVec3>,
        raw_triangles: Vec<[usize; 3]>,
        material: ClothMaterial,
    ) -> Result<Self, ClothError> {
        material.validate()?;
        if positions.len() < 3 || raw_triangles.is_empty() {
            return Err(ClothError::InvalidGeometry("cloth mesh needs at least 3 vertices and 1 triangle"));
        }
        if positions.iter().any(|p| !p.is_finite()) {
            return Err(ClothError::InvalidGeometry("cloth vertex contains non-finite coordinate"));
        }

        let n = positions.len();
        let mut dry_masses = vec![0.0; n];
        let mut edge_map: BTreeMap<[usize; 2], Vec<[usize; 3]>> = BTreeMap::new();
        let mut tri_edges = vec![[0usize; 3]; raw_triangles.len()];
        let mut tri_areas = Vec::with_capacity(raw_triangles.len());

        for (tri_idx, &[i0, i1, i2]) in raw_triangles.iter().enumerate() {
            if i0 >= n || i1 >= n || i2 >= n || i0 == i1 || i1 == i2 || i2 == i0 {
                return Err(ClothError::InvalidGeometry("invalid or degenerate triangle vertex index"));
            }
            let area = 0.5 * vec_len((positions[i1] - positions[i0]).cross(positions[i2] - positions[i0]));
            if area <= 1e-12 {
                return Err(ClothError::InvalidGeometry("zero-area triangle in cloth mesh"));
            }
            tri_areas.push(area);
            for v in [i0, i1, i2] {
                dry_masses[v] += area * material.areal_density_kg_m2 / 3.0;
            }
            for (slot, (u, v, opp)) in [(i0, i1, i2), (i1, i2, i0), (i2, i0, i1)].into_iter().enumerate() {
                edge_map.entry(if u < v { [u, v] } else { [v, u] }).or_default().push([tri_idx, slot, opp]);
            }
        }
        if dry_masses.iter().any(|&m| m <= 0.0) {
            return Err(ClothError::InvalidGeometry("cloth mesh contains unreferenced vertex"));
        }

        let mut edges = Vec::with_capacity(edge_map.len());
        let mut dihedrals = Vec::new();
        for (&[a, b], adj) in &edge_map {
            let edge_idx = edges.len();
            adj.iter().for_each(|&[t, slot, _]| tri_edges[t][slot] = edge_idx);
            let rest = vec_len(positions[b] - positions[a]);
            let width = (adj.iter().map(|&[t, _, _]| tri_areas[t]).sum::<f64>() / rest).max(1e-4);
            edges.push(Link::new(
                a,
                b,
                rest,
                rest / (material.stretch_stiffness_n_m * width),
                material.breaking_strength_n_m.map(|s| s * width),
            ));
            if adj.len() == 2 && material.bend_compliance > 0.0 {
                let ([tri_a, _, p2], [tri_b, _, p3]) = (adj[0], adj[1]);
                if let Some((rest_angle, _)) =
                    dihedral_angle_and_gradients(positions[a], positions[b], positions[p2], positions[p3])
                {
                    dihedrals.push(Dihedral {
                        p: [a, b, p2, p3],
                        edge_idx,
                        tris: [tri_a, tri_b],
                        rest_angle,
                        compliance: material.bend_compliance,
                    });
                }
            }
        }

        let triangles = raw_triangles
            .into_iter()
            .zip(tri_edges)
            .map(|(verts, edges)| Triangle { verts, edges, torn: false })
            .collect();
        Ok(Self {
            material,
            state: ParticleState::new(positions, dry_masses, 8),
            triangles,
            edges,
            dihedrals,
            tears: Vec::new(),
        })
    }

    impl_particle_body!(1.2, |m: &ClothMaterial| m.thickness_m);

    pub fn active_triangles(&self) -> Vec<[usize; 3]> {
        self.triangles.iter().filter(|t| !t.torn).map(|t| t.verts).collect()
    }
    pub fn torn_edge_count(&self) -> usize {
        self.edges.iter().filter(|e| e.broken).count()
    }
    pub fn vertex_count(&self) -> usize {
        self.state.positions.len()
    }
    pub fn material(&self) -> &ClothMaterial {
        &self.material
    }
    pub fn tears(&self) -> &[ClothTearEvent] {
        &self.tears
    }
    pub fn take_tears(&mut self) -> Vec<ClothTearEvent> {
        std::mem::take(&mut self.tears)
    }

    pub fn step(&mut self, dt: f64, wind: &dyn WindField, colliders: &[Collider]) -> Result<(), ClothError> {
        let elem_size = self.edges.first().map_or(0.25, |e| e.rest_length);
        let ctx = self.state.step_setup(dt, wind, self.material.max_water_absorption, elem_size)?;
        let (rho, dt_sub, inv_dt_sq, mass_scale, inv_masses, vertex_wind) =
            (ctx.rho, ctx.dt_sub, ctx.inv_dt_sq, ctx.mass_scale, ctx.inv_masses, ctx.wind);
        let inv_dt_damp = libm::exp(-self.material.effective_damping(self.state.wetness) * dt_sub) / dt_sub;
        let mut forces = vec![DVec3::ZERO; self.state.positions.len()];

        for _ in 0..self.state.substeps {
            self.state.init_forces(&mut forces, mass_scale, None);

            let mut aero_total = DVec3::ZERO;
            for tri in &self.triangles {
                if tri.torn {
                    continue;
                }
                let [i0, i1, i2] = tri.verts;
                let (p0, p1, p2) = (self.state.positions[i0], self.state.positions[i1], self.state.positions[i2]);
                let cross = (p1 - p0).cross(p2 - p0);
                let twice_area = vec_len(cross);
                let v_rel = (vertex_wind[i0] + vertex_wind[i1] + vertex_wind[i2]
                    - self.state.velocities[i0]
                    - self.state.velocities[i1]
                    - self.state.velocities[i2])
                    / 3.0;
                let speed_sq = v_rel.length_squared();
                if twice_area <= 1e-12 || speed_sq <= 1e-18 {
                    continue;
                }
                let (normal, speed) = (cross / twice_area, libm::sqrt(speed_sq));
                let v_dir = v_rel / speed;
                let cos_t = v_dir.dot(normal);
                let oriented_n = if cos_t >= 0.0 { normal } else { -normal };
                let sin_a = libm::fabs(cos_t).clamp(0.0, 1.0);
                let cos_a = libm::sqrt((1.0 - sin_a * sin_a).max(0.0));
                let q = 0.25 * rho * twice_area * speed_sq;
                let lift_axis = oriented_n - v_dir * oriented_n.dot(v_dir);
                let lift_len = vec_len(lift_axis);
                let f_tri = oriented_n * (q * self.material.drag_coeff * sin_a * sin_a)
                    + if lift_len > 1e-12 {
                        (lift_axis / lift_len) * (q * self.material.lift_coeff * 2.0 * sin_a * cos_a)
                    } else {
                        DVec3::ZERO
                    };
                aero_total += f_tri;

                // Semi-implicit Riccati stabilization prevents quadratic drag CFL blowup in hurricane gusts.
                let w_eff = inv_masses[i0].max(inv_masses[i1]).max(inv_masses[i2]) / 3.0;
                let f_each = f_tri * (1.0 / (3.0 * (1.0 + w_eff * vec_len(f_tri) * dt_sub / speed)));
                for v in [i0, i1, i2] {
                    forces[v] += f_each;
                }
            }
            self.state.last_aero_force_n = aero_total;

            self.state.predict(&forces, &inv_masses, dt_sub);
            solve_links(&mut self.state.positions, &inv_masses, &mut self.edges, inv_dt_sq, 8);

            for bend in &self.dihedrals {
                if self.edges[bend.edge_idx].broken
                    || self.triangles[bend.tris[0]].torn
                    || self.triangles[bend.tris[1]].torn
                {
                    continue;
                }
                let w = bend.p.map(|v| inv_masses[v]);
                let p = bend.p.map(|v| self.state.positions[v]);
                if w[0] + w[1] + w[2] + w[3] <= 0.0 {
                    continue;
                }
                let Some((phi, g)) = dihedral_angle_and_gradients(p[0], p[1], p[2], p[3]) else { continue };
                let denom = (0..4).map(|k| w[k] * g[k].length_squared()).sum::<f64>() + bend.compliance * inv_dt_sq;
                if denom > 1e-18 {
                    let d_lambda = -(phi - bend.rest_angle) / denom;
                    for k in 0..4 {
                        self.state.positions[bend.p[k]] += g[k] * (w[k] * d_lambda);
                    }
                }
            }

            self.state.finish_substep(colliders, self.material.thickness_m, inv_dt_damp);

            let tears = &mut self.tears;
            if update_link_tensions(&mut self.edges, &self.state.positions, inv_dt_sq, |_, edge, tension_n, pos| {
                tears.push(ClothTearEvent { edge: [edge.a, edge.b], tension_n, position: pos });
            }) {
                for tri in &mut self.triangles {
                    if !tri.torn && tri.edges.iter().any(|&e| self.edges[e].broken) {
                        tri.torn = true;
                    }
                }
            }
        }
        Ok(())
    }
}

/// Singularity-free Bridson (2003) / Macklin (2016) signed dihedral angle and exact gradients.
fn dihedral_angle_and_gradients(p0: DVec3, p1: DVec3, p2: DVec3, p3: DVec3) -> Option<(f64, [DVec3; 4])> {
    let e = p1 - p0;
    let e_len = vec_len(e);
    let (n1_raw, n2_raw) = (e.cross(p2 - p0), (p3 - p0).cross(e));
    let (l1, l2) = (vec_len(n1_raw), vec_len(n2_raw));
    if e_len <= 1e-12 || l1 <= 1e-12 || l2 <= 1e-12 {
        return None;
    }
    let (e_hat, n1, n2) = (e / e_len, n1_raw / l1, n2_raw / l2);
    let phi = libm::atan2(n1.cross(n2).dot(e_hat), n1.dot(n2).clamp(-1.0, 1.0));
    let (g2, g3, inv_e) = (-n1 * (e_len / l1), -n2 * (e_len / l2), 1.0 / e_len);
    let g0 = -(g2 * ((p1 - p2).dot(e_hat) * inv_e) + g3 * ((p1 - p3).dot(e_hat) * inv_e));
    let g1 = -(g2 * ((p2 - p0).dot(e_hat) * inv_e) + g3 * ((p3 - p0).dot(e_hat) * inv_e));
    Some((phi, [g0, g1, g2, g3]))
}
