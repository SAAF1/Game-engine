use crate::collider::Collider;
use crate::error::ClothError;
use crate::material::ClothMaterial;
use crate::rope::DEFAULT_GRAVITY;
use crate::wind::WindField;
use glam::DVec3;
use std::collections::BTreeMap;

/// Recorded when a cloth edge tears under excessive tension.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClothTearEvent {
    /// Vertex indices of the torn edge.
    pub edge: [usize; 2],
    /// Peak tension across the edge when it tore, Newtons.
    pub tension_n: f64,
    /// Midpoint world position of the tear.
    pub position: DVec3,
}

#[derive(Clone, Copy, Debug)]
struct EdgeConstraint {
    a: usize,
    b: usize,
    rest_length: f64,
    compliance: f64,
    breaking_load_n: Option<f64>,
    lambda: f64,
    tension_n: f64,
    torn: bool,
}

#[derive(Clone, Copy, Debug)]
struct DihedralConstraint {
    /// Shared edge vertices `(p0, p1)` and opposite vertices `(p2, p3)`.
    p0: usize,
    p1: usize,
    p2: usize,
    p3: usize,
    edge_idx: usize,
    rest_angle: f64,
    compliance: f64,
    lambda: f64,
}

#[derive(Clone, Copy, Debug)]
struct Triangle {
    verts: [usize; 3],
    edges: [usize; 3],
    torn: bool,
}

/// A 2D woven cloth, sail, flag, banner, tarp, or cape solved with deterministic XPBD.
///
/// Supports arbitrary triangle meshes as well as rectangular grids, aerodynamic lift and drag
/// driven by any [`WindField`] (including `eng-env`), wetness mass/damping coupling,
/// analytical collision avoidance, and tension-driven tearing.
#[derive(Clone, Debug)]
pub struct ClothBody {
    material: ClothMaterial,
    positions: Vec<DVec3>,
    prev_positions: Vec<DVec3>,
    velocities: Vec<DVec3>,
    dry_masses: Vec<f64>,
    pinned: Vec<bool>,
    wetness: f64,
    triangles: Vec<Triangle>,
    edges: Vec<EdgeConstraint>,
    dihedrals: Vec<DihedralConstraint>,
    gravity: DVec3,
    substeps: usize,
    last_aero_force_n: DVec3,
    tears: Vec<ClothTearEvent>,
}

impl ClothBody {
    /// Builds a rectangular cloth grid with `cols` x `rows` quads (`(cols + 1) * (rows + 1)` vertices).
    ///
    /// Vertex `(col, row)` is placed at `origin + right_dir * (u * width_m) + down_dir * (v * height_m)`.
    /// Vertex index is `row * (cols + 1) + col`.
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
        let right = right_dir.normalize_or_zero();
        let down = down_dir.normalize_or_zero();
        if right.length_squared() < 0.5 || down.length_squared() < 0.5 {
            return Err(ClothError::InvalidGeometry("grid axes must be non-zero"));
        }

        let stride = cols + 1;
        let mut positions = Vec::with_capacity(stride * (rows + 1));
        for r in 0..=rows {
            let v = (r as f64) / (rows as f64);
            for c in 0..=cols {
                let u = (c as f64) / (cols as f64);
                positions.push(origin + right * (u * width_m) + down * (v * height_m));
            }
        }

        let mut triangles = Vec::with_capacity(cols * rows * 2);
        for r in 0..rows {
            for c in 0..cols {
                let i00 = r * stride + c;
                let i10 = i00 + 1;
                let i01 = (r + 1) * stride + c;
                let i11 = i01 + 1;
                // Alternate diagonal orientation in a checkerboard to avoid directional bias.
                if (r + c) % 2 == 0 {
                    triangles.push([i00, i10, i11]);
                    triangles.push([i00, i11, i01]);
                } else {
                    triangles.push([i00, i10, i01]);
                    triangles.push([i10, i11, i01]);
                }
            }
        }

        Self::from_mesh(positions, triangles, material)
    }

    /// Builds a cloth body from an arbitrary triangle mesh.
    pub fn from_mesh(
        positions: Vec<DVec3>,
        raw_triangles: Vec<[usize; 3]>,
        material: ClothMaterial,
    ) -> Result<Self, ClothError> {
        material.validate()?;
        if positions.len() < 3 || raw_triangles.is_empty() {
            return Err(ClothError::InvalidGeometry("cloth mesh needs at least 3 vertices and 1 triangle"));
        }
        for &p in &positions {
            if !p.is_finite() {
                return Err(ClothError::InvalidGeometry("cloth vertex contains non-finite coordinate"));
            }
        }

        let n = positions.len();
        let mut dry_masses = vec![0.0; n];

        // Map canonical edge (min, max) -> (edge_index, list of (tri_idx, opposite_vertex)).
        // BTreeMap guarantees deterministic iteration order across platforms.
        type EdgeAdjacency = (usize, Vec<(usize, usize)>);
        let mut edge_map: BTreeMap<(usize, usize), EdgeAdjacency> = BTreeMap::new();
        let mut edge_pairs: Vec<(usize, usize)> = Vec::new();
        let mut tri_edges: Vec<[usize; 3]> = Vec::with_capacity(raw_triangles.len());
        let mut tri_areas: Vec<f64> = Vec::with_capacity(raw_triangles.len());

        for (tri_idx, &[i0, i1, i2]) in raw_triangles.iter().enumerate() {
            if i0 >= n || i1 >= n || i2 >= n || i0 == i1 || i1 == i2 || i2 == i0 {
                return Err(ClothError::InvalidGeometry("invalid or degenerate triangle vertex index"));
            }
            let area = 0.5 * (positions[i1] - positions[i0]).cross(positions[i2] - positions[i0]).length();
            if area <= 1e-12 {
                return Err(ClothError::InvalidGeometry("zero-area triangle in cloth mesh"));
            }
            tri_areas.push(area);
            let tri_mass = area * material.areal_density_kg_m2;
            dry_masses[i0] += tri_mass / 3.0;
            dry_masses[i1] += tri_mass / 3.0;
            dry_masses[i2] += tri_mass / 3.0;

            let tri_edge_specs = [(i0, i1, i2), (i1, i2, i0), (i2, i0, i1)];
            let mut e_ids = [0usize; 3];
            for (slot, (u, v, opp)) in tri_edge_specs.into_iter().enumerate() {
                let key = if u < v { (u, v) } else { (v, u) };
                let entry = edge_map.entry(key).or_insert_with(|| {
                    let id = edge_pairs.len();
                    edge_pairs.push(key);
                    (id, Vec::with_capacity(2))
                });
                entry.1.push((tri_idx, opp));
                e_ids[slot] = entry.0;
            }
            tri_edges.push(e_ids);
        }

        // Guard against orphan vertices.
        for &m in &dry_masses {
            if m <= 0.0 {
                return Err(ClothError::InvalidGeometry("cloth mesh contains unreferenced vertex"));
            }
        }

        // Build structural/shear edge constraints with tributary width derived from adjacent triangles.
        let mut edges = Vec::with_capacity(edge_pairs.len());
        let mut dihedrals = Vec::new();

        for (&(a, b), &(edge_idx, ref adj)) in &edge_map {
            let rest_length = (positions[b] - positions[a]).length();
            // Tributary width perpendicular to the edge: sum of (2 * area / L) / 2 = sum(area) / L.
            let adj_area: f64 = adj.iter().map(|&(t_idx, _)| tri_areas[t_idx]).sum();
            let tributary_width = (adj_area / rest_length).max(1e-4);
            // Physical membrane compliance: alpha = L / (E*t * width).
            let stiffness_n = material.stretch_stiffness_n_m * tributary_width;
            let compliance = rest_length / stiffness_n;
            let breaking_load_n = material.breaking_strength_n_m.map(|s| s * tributary_width);

            edges.push(EdgeConstraint {
                a,
                b,
                rest_length,
                compliance,
                breaking_load_n,
                lambda: 0.0,
                tension_n: 0.0,
                torn: false,
            });

            // Interior edge shared by two triangles -> dihedral bending constraint.
            if adj.len() == 2 && material.bend_compliance > 0.0 {
                let p2 = adj[0].1;
                let p3 = adj[1].1;
                if let Some(rest_angle) = dihedral_angle(positions[a], positions[b], positions[p2], positions[p3]) {
                    dihedrals.push(DihedralConstraint {
                        p0: a,
                        p1: b,
                        p2,
                        p3,
                        edge_idx,
                        rest_angle,
                        compliance: material.bend_compliance,
                        lambda: 0.0,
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
            prev_positions: positions.clone(),
            positions,
            velocities: vec![DVec3::ZERO; n],
            dry_masses,
            pinned: vec![false; n],
            wetness: 0.0,
            triangles,
            edges,
            dihedrals,
            gravity: DEFAULT_GRAVITY,
            substeps: 8,
            last_aero_force_n: DVec3::ZERO,
            tears: Vec::new(),
        })
    }

    /// Sets gravitational acceleration, m/s^2.
    pub fn set_gravity(&mut self, gravity: DVec3) {
        self.gravity = gravity;
    }

    /// Sets the number of XPBD substeps per [`Self::step`].
    pub fn set_substeps(&mut self, substeps: usize) -> Result<(), ClothError> {
        if substeps == 0 {
            return Err(ClothError::InvalidStep("substeps must be >= 1"));
        }
        self.substeps = substeps;
        Ok(())
    }

    /// Pins vertex `index` at `world_pos`.
    pub fn set_pin(&mut self, index: usize, world_pos: DVec3) {
        if index < self.positions.len() {
            self.pinned[index] = true;
            self.positions[index] = world_pos;
            self.prev_positions[index] = world_pos;
            self.velocities[index] = DVec3::ZERO;
        }
    }

    /// Releases a previously pinned vertex.
    pub fn unpin(&mut self, index: usize) {
        if index < self.positions.len() {
            self.pinned[index] = false;
        }
    }

    /// Sets wetness directly in `[0.0, 1.0]`.
    pub fn set_wetness(&mut self, wetness: f64) {
        self.wetness = wetness.clamp(0.0, 1.0);
    }

    /// Updates wetness from rainfall, drying rate (from `eng-env::Weather`), and optional spray rate, mm/h.
    pub fn update_wetness(&mut self, rain_mm_h: f64, drying_mm_h: f64, spray_mm_h: f64, dt_s: f64) {
        if dt_s <= 0.0 || !dt_s.is_finite() {
            return;
        }
        // Saturated woven canvas holds roughly 1.2 mm equivalent water film.
        let net_mm = (rain_mm_h.max(0.0) + spray_mm_h.max(0.0) - drying_mm_h.max(0.0)) * (dt_s / 3600.0);
        self.wetness = (self.wetness + net_mm / 1.2).clamp(0.0, 1.0);
    }

    /// Current wetness in `[0.0, 1.0]`.
    pub fn wetness(&self) -> f64 {
        self.wetness
    }

    /// Current world positions of all vertices.
    pub fn positions(&self) -> &[DVec3] {
        &self.positions
    }

    /// Current world velocities of all vertices, m/s.
    pub fn velocities(&self) -> &[DVec3] {
        &self.velocities
    }

    /// Active (non-torn) triangle vertex indices for rendering.
    pub fn active_triangles(&self) -> Vec<[usize; 3]> {
        self.triangles.iter().filter(|t| !t.torn).map(|t| t.verts).collect()
    }

    /// Total number of torn edges.
    pub fn torn_edge_count(&self) -> usize {
        self.edges.iter().filter(|e| e.torn).count()
    }

    /// Total number of vertices.
    pub fn vertex_count(&self) -> usize {
        self.positions.len()
    }

    /// Total cloth mass including absorbed water, kg.
    pub fn total_mass_kg(&self) -> f64 {
        let factor = 1.0 + self.wetness * self.material.max_water_absorption;
        self.dry_masses.iter().sum::<f64>() * factor
    }

    /// Total aerodynamic force exerted on the cloth during the last substep, Newtons.
    pub fn last_aero_force_n(&self) -> DVec3 {
        self.last_aero_force_n
    }

    /// Material configuration.
    pub fn material(&self) -> &ClothMaterial {
        &self.material
    }

    /// Tear events recorded since the last [`Self::take_tears`].
    pub fn tears(&self) -> &[ClothTearEvent] {
        &self.tears
    }

    /// Drains and returns recorded tear events.
    pub fn take_tears(&mut self) -> Vec<ClothTearEvent> {
        std::mem::take(&mut self.tears)
    }

    /// Minimum signed clearance from all unpinned vertices to all colliders (minus cloth half-thickness).
    pub fn min_collider_clearance(&self, colliders: &[Collider]) -> f64 {
        let mut min_c = f64::INFINITY;
        for (i, &pos) in self.positions.iter().enumerate() {
            if self.pinned[i] {
                continue;
            }
            for collider in colliders {
                let c = collider.query(pos).signed_distance - self.material.thickness_m;
                if c < min_c {
                    min_c = c;
                }
            }
        }
        min_c
    }

    /// Advances the cloth by `dt` seconds under `wind` and `colliders`.
    pub fn step(&mut self, dt: f64, wind: &dyn WindField, colliders: &[Collider]) -> Result<(), ClothError> {
        if !dt.is_finite() || dt <= 0.0 {
            return Err(ClothError::InvalidStep("dt must be finite and > 0"));
        }

        let n = self.positions.len();
        let dt_sub = dt / (self.substeps as f64);
        let inv_dt_sq = 1.0 / (dt_sub * dt_sub);
        let mass_scale = 1.0 + self.wetness * self.material.max_water_absorption;
        let damp_rate = self.material.effective_damping(self.wetness);
        let damp_factor = libm::exp(-damp_rate * dt_sub);
        let thickness = self.material.thickness_m;
        let rho = wind.air_density();

        let inv_masses: Vec<f64> =
            (0..n).map(|i| if self.pinned[i] { 0.0 } else { 1.0 / (self.dry_masses[i] * mass_scale) }).collect();

        // Sample the wind field once per vertex per step (eng-env::Moment is constant across the
        // frame, and eddies below ~1 m are unresolved). This cuts wind queries by >10x vs per-triangle per-substep.
        let elem_size = self.edges.first().map_or(0.25, |e| e.rest_length);
        let vertex_wind: Vec<DVec3> = self.positions.iter().map(|&p| wind.wind_at(p, elem_size)).collect();

        let mut forces = vec![DVec3::ZERO; n];

        for _ in 0..self.substeps {
            // 1. Gravity.
            for (i, force) in forces.iter_mut().enumerate() {
                *force = if self.pinned[i] { DVec3::ZERO } else { self.gravity * (self.dry_masses[i] * mass_scale) };
            }

            // 2. Per-triangle aerodynamic drag + thin-airfoil lift.
            let mut aero_total = DVec3::ZERO;
            for tri in &self.triangles {
                if tri.torn {
                    continue;
                }
                let [i0, i1, i2] = tri.verts;
                let p0 = self.positions[i0];
                let p1 = self.positions[i1];
                let p2 = self.positions[i2];
                let cross = (p1 - p0).cross(p2 - p0);
                let twice_area = cross.length();
                if twice_area <= 1e-12 {
                    continue;
                }
                let area = 0.5 * twice_area;
                let normal = cross / twice_area;
                let w_tri = (vertex_wind[i0] + vertex_wind[i1] + vertex_wind[i2]) / 3.0;
                let v_tri = (self.velocities[i0] + self.velocities[i1] + self.velocities[i2]) / 3.0;
                let v_rel = w_tri - v_tri;
                let speed_sq = v_rel.length_squared();
                if speed_sq <= 1e-18 {
                    continue;
                }
                let speed = libm::sqrt(speed_sq);
                let v_dir = v_rel / speed;

                // Orient normal into the wind side so double-sided cloth is symmetric.
                let cos_theta = v_dir.dot(normal);
                let oriented_n = if cos_theta >= 0.0 { normal } else { -normal };
                let sin_alpha = libm::fabs(cos_theta).clamp(0.0, 1.0); // alpha = angle between flow and surface plane
                let cos_alpha = libm::sqrt((1.0 - sin_alpha * sin_alpha).max(0.0));

                // Normal pressure drag: F_d = 0.5 * rho * A * C_d * |v|^2 * sin^2(alpha) * oriented_n
                // (equals 0.5 * rho * A * C_d * (v . n) |v . n| n, exact for normal flow where sin(alpha) = 1).
                let q = 0.5 * rho * area * speed_sq;
                let f_drag = oriented_n * (q * self.material.drag_coeff * sin_alpha * sin_alpha);

                // Thin-airfoil / flat-plate lift perpendicular to flow in the (v_dir, oriented_n) plane:
                // C_l(alpha) = lift_coeff * sin(2 * alpha) = lift_coeff * 2 * sin(alpha) * cos(alpha).
                let lift_axis = oriented_n - v_dir * oriented_n.dot(v_dir);
                let lift_axis_len = lift_axis.length();
                let f_lift = if lift_axis_len > 1e-12 {
                    let lift_dir = lift_axis / lift_axis_len;
                    lift_dir * (q * self.material.lift_coeff * 2.0 * sin_alpha * cos_alpha)
                } else {
                    DVec3::ZERO
                };

                let f_tri = f_drag + f_lift;
                aero_total += f_tri;
                let f_each = f_tri / 3.0;
                forces[i0] += f_each;
                forces[i1] += f_each;
                forces[i2] += f_each;
            }
            self.last_aero_force_n = aero_total;

            // 3. Symplectic Euler prediction.
            for i in 0..n {
                self.prev_positions[i] = self.positions[i];
                if !self.pinned[i] {
                    self.velocities[i] += forces[i] * (inv_masses[i] * dt_sub);
                    self.positions[i] += self.velocities[i] * dt_sub;
                }
            }

            // 4. Reset Lagrange multipliers.
            for edge in &mut self.edges {
                edge.lambda = 0.0;
            }
            for bend in &mut self.dihedrals {
                bend.lambda = 0.0;
            }

            // 5. Solve stretch/shear edge constraints (symmetric forward + backward sweep).
            for pass in 0..2 {
                let len = self.edges.len();
                for idx in 0..len {
                    let k = if pass == 0 { idx } else { len - 1 - idx };
                    let edge = &mut self.edges[k];
                    if edge.torn {
                        continue;
                    }
                    let w1 = inv_masses[edge.a];
                    let w2 = inv_masses[edge.b];
                    let w_sum = w1 + w2;
                    if w_sum <= 0.0 {
                        continue;
                    }
                    let diff = self.positions[edge.a] - self.positions[edge.b];
                    let dist = diff.length();
                    if dist <= 1e-12 {
                        continue;
                    }
                    let c = dist - edge.rest_length;
                    let alpha_tilde = edge.compliance * inv_dt_sq;
                    let d_lambda = (-c - alpha_tilde * edge.lambda) / (w_sum + alpha_tilde);
                    edge.lambda += d_lambda;
                    let corr = (diff / dist) * d_lambda;
                    if w1 > 0.0 {
                        self.positions[edge.a] += corr * w1;
                    }
                    if w2 > 0.0 {
                        self.positions[edge.b] -= corr * w2;
                    }
                }
            }

            // 6. Solve Bridson/Macklin isometric dihedral bending constraints.
            for bend in &mut self.dihedrals {
                if self.edges[bend.edge_idx].torn {
                    continue;
                }
                let w0 = inv_masses[bend.p0];
                let w1 = inv_masses[bend.p1];
                let w2 = inv_masses[bend.p2];
                let w3 = inv_masses[bend.p3];
                if w0 + w1 + w2 + w3 <= 0.0 {
                    continue;
                }
                let p0 = self.positions[bend.p0];
                let p1 = self.positions[bend.p1];
                let p2 = self.positions[bend.p2];
                let p3 = self.positions[bend.p3];

                let Some((phi, g0, g1, g2, g3)) = dihedral_angle_and_gradients(p0, p1, p2, p3) else {
                    continue;
                };
                let c = phi - bend.rest_angle;
                let denom = w0 * g0.length_squared()
                    + w1 * g1.length_squared()
                    + w2 * g2.length_squared()
                    + w3 * g3.length_squared();
                let alpha_tilde = bend.compliance * inv_dt_sq;
                if denom + alpha_tilde <= 1e-18 {
                    continue;
                }
                let d_lambda = (-c - alpha_tilde * bend.lambda) / (denom + alpha_tilde);
                bend.lambda += d_lambda;
                if w0 > 0.0 {
                    self.positions[bend.p0] += g0 * (w0 * d_lambda);
                }
                if w1 > 0.0 {
                    self.positions[bend.p1] += g1 * (w1 * d_lambda);
                }
                if w2 > 0.0 {
                    self.positions[bend.p2] += g2 * (w2 * d_lambda);
                }
                if w3 > 0.0 {
                    self.positions[bend.p3] += g3 * (w3 * d_lambda);
                }
            }

            // 7. Analytical collider projection with friction.
            for collider in colliders {
                for i in 0..n {
                    if !self.pinned[i] {
                        collider.project_particle(&mut self.positions[i], self.prev_positions[i], thickness);
                    }
                }
            }

            // 8. Derive velocities and apply viscous damping.
            let inv_dt = 1.0 / dt_sub;
            for i in 0..n {
                if !self.pinned[i] {
                    self.velocities[i] = (self.positions[i] - self.prev_positions[i]) * (inv_dt * damp_factor);
                } else {
                    self.velocities[i] = DVec3::ZERO;
                }
            }

            // 9. Edge tension readout and physical tearing.
            let mut any_new_tear = false;
            for edge in &mut self.edges {
                if edge.torn {
                    edge.tension_n = 0.0;
                    continue;
                }
                let tension = (-edge.lambda * inv_dt_sq).max(0.0);
                edge.tension_n = tension;
                if let Some(limit) = edge.breaking_load_n
                    && tension > limit
                {
                    edge.torn = true;
                    any_new_tear = true;
                    let mid = 0.5 * (self.positions[edge.a] + self.positions[edge.b]);
                    self.tears.push(ClothTearEvent { edge: [edge.a, edge.b], tension_n: tension, position: mid });
                }
            }
            if any_new_tear {
                for tri in &mut self.triangles {
                    if !tri.torn && tri.edges.iter().any(|&e| self.edges[e].torn) {
                        tri.torn = true;
                    }
                }
            }
        }

        Ok(())
    }
}

/// Signed dihedral angle between triangles `(p0, p1, p2)` and `(p0, p3, p1)`, radians in `(-pi, pi]`.
fn dihedral_angle(p0: DVec3, p1: DVec3, p2: DVec3, p3: DVec3) -> Option<f64> {
    let e = p1 - p0;
    let e_len = e.length();
    if e_len <= 1e-12 {
        return None;
    }
    let e_hat = e / e_len;
    let n1_raw = e.cross(p2 - p0);
    let n2_raw = (p3 - p0).cross(e);
    let l1 = n1_raw.length();
    let l2 = n2_raw.length();
    if l1 <= 1e-12 || l2 <= 1e-12 {
        return None;
    }
    let n1 = n1_raw / l1;
    let n2 = n2_raw / l2;
    let sin_phi = n1.cross(n2).dot(e_hat);
    let cos_phi = n1.dot(n2).clamp(-1.0, 1.0);
    Some(libm::atan2(sin_phi, cos_phi))
}

/// Singularity-free Bridson (2003) / Macklin (2016) signed dihedral angle and exact gradients.
fn dihedral_angle_and_gradients(
    p0: DVec3,
    p1: DVec3,
    p2: DVec3,
    p3: DVec3,
) -> Option<(f64, DVec3, DVec3, DVec3, DVec3)> {
    let e = p1 - p0;
    let e_len = e.length();
    if e_len <= 1e-12 {
        return None;
    }
    let e_hat = e / e_len;
    let n1_raw = e.cross(p2 - p0);
    let n2_raw = (p3 - p0).cross(e);
    let l1 = n1_raw.length();
    let l2 = n2_raw.length();
    if l1 <= 1e-12 || l2 <= 1e-12 {
        return None;
    }
    let n1 = n1_raw / l1;
    let n2 = n2_raw / l2;
    let sin_phi = n1.cross(n2).dot(e_hat);
    let cos_phi = n1.dot(n2).clamp(-1.0, 1.0);
    let phi = libm::atan2(sin_phi, cos_phi);

    // Exact analytical gradients: well-conditioned even at phi = 0 (flat cloth).
    let g2 = -n1 * (e_len / l1);
    let g3 = -n2 * (e_len / l2);

    let inv_e = 1.0 / e_len;
    let u20 = (p2 - p0).dot(e_hat) * inv_e;
    let u21 = (p1 - p2).dot(e_hat) * inv_e;
    let u30 = (p3 - p0).dot(e_hat) * inv_e;
    let u31 = (p1 - p3).dot(e_hat) * inv_e;

    let g0 = -(g2 * u21 + g3 * u31);
    let g1 = -(g2 * u20 + g3 * u30);
    Some((phi, g0, g1, g2, g3))
}
