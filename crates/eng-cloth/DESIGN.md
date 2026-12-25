# eng-cloth — Design & Architecture

## 1. Purpose & Scope

`eng-cloth` is a standalone, pure-Rust, Bevy-free simulation crate providing deterministic Extended Position-Based Dynamics (XPBD) for 2D textiles (`ClothBody`: sails, jibs, flags, capes, banners, awnings) and 1D flexible lines (`RopeBody`: standing/running rigging, halyards, sheets, mooring lines, tethers).

All quantities use SI units (`m`, `kg`, `s`, `N`, `Pa`, `rad`), right-handed Y-up coordinates (`+Y` up, `-Z` north), `f64` precision (`glam::DVec3`), and pure-Rust `libm` transcendental functions so simulations are bit-for-bit identical across x86_64 Linux/Windows and Apple Silicon.

---

## 2. Architectural Choices & Tradeoffs

### 2.1 Why XPBD over Implicit FEM and Classical Verlet/PBD

| Criterion | Classical Verlet / PBD (Müller 2007) | Implicit FEM (Baraff & Witkin 1998) | **XPBD (Macklin et al. 2016)** |
|---|---|---|---|
| Material stiffness invariance | Stiffness depends nonlinearly on substep count & iteration count | Physically exact `E, nu` | **Physically exact compliance `alpha` independent of `dt` and substep count** |
| Real-time stability under gale gusts & moving pins | Stable but stretches/balloons under high loads | Requires linear solver (PCG) + line search; can stall on stiff contacts | **Unconditionally stable `O(N)` per substep; handles stiff contacts & moving yards cleanly** |
| Tension readout for tearing & snapping | Heuristic strain estimate only | Exact stress tensor | **Exact constraint force `T = -lambda / dt_sub^2` directly from XPBD Lagrange multipliers** |
| Determinism & code complexity | Simple, deterministic | Sparse matrix assembly + floating-point reduction order sensitivity | **Simple, zero external linear-algebra crate, trivially bit-deterministic** |

**Decision:** XPBD with substeps (default `8` for cloth, `12` for rope) and symmetric forward/backward Gauss-Seidel constraint sweeps (`2` passes/substep for cloth edges, `4` passes/substep for rope segments). Symmetric sweeps eliminate directional stretch bias along a chain or grid while converging rapidly to Hooke's law (`< 1%` error) and exact catenary equilibrium (`< 1.5%` sag error).

**Why not Implicit FEM?** A Newton-PCG implicit cloth solver is superior for extreme inextensible garments at coarse `1/60 s` steps without substepping, but adds ~2,000+ lines of sparse-matrix/CG machinery, complicates inequality contact/friction constraints, and makes per-step timing unpredictable when PCG iteration counts spike during a gale gust or sudden sail luffing. Substepped XPBD delivers predictable bounded frame cost (`~330 us` for a `10x8` sail) and exact physical compliance.

### 2.2 Why Singularity-Free Bridson/Macklin Dihedral Bending

Naive dihedral bending computes `phi = acos(n1 · n2)` and differentiates `acos`, which divides by `sin(phi)` and explodes (`0 / 0` or `NaN`) on flat rest cloth (`phi = 0`).

`eng-cloth` implements the exact signed dihedral formulation of Bridson et al. (2003) / Macklin et al. (2016) (`dihedral_angle_and_gradients` in `src/cloth.rs`):
- Computes the signed angle `phi = atan2((n1 x n2) · e_hat, n1 · n2)` via `libm::atan2`.
- Evaluates the exact analytical vertex gradients directly from triangle normals and edge projections (`g2 = -n1 * (|e| / |n1_raw|)`, `g3 = -n2 * (|e| / |n2_raw|)`), which remain smooth and well-conditioned through `phi = 0` and across full `(-pi, pi]` folds.
- Degenerate zero-area triangles or collapsed shared edges (`<= 1e-12`) are safely skipped rather than producing `NaN`.

### 2.3 Why Per-Vertex Once-Per-Step `eng-env` Wind Caching

Evaluating `eng_env::Moment::wind(pos, surface_y, size_m)` computes logarithmic boundary-layer height shear plus multi-octave coherent gust noise. Calling it naively inside the substep triangle loop on a `20x16` hero sail (`640` triangles × `8` substeps) would perform **`5,120` wind queries per 60 Hz frame**.

Because `eng_env::Moment` represents the frozen wind field at a single simulation timestamp and spatial eddies smaller than `elem_size` (~0.3–0.6 m) are already filtered out by `eng-env`, `ClothBody::step` samples `wind.wind_at(pos, elem_size)` **once per vertex per frame** (`357` queries instead of `5,120` — a **14.3× reduction** in wind queries) and averages the cached vertex wind onto each triangle during every substep (`w_tri = (w0 + w1 + w2) / 3`). Relative velocity `v_rel = w_tri - v_tri` is still recomputed every substep using live vertex velocities, preserving full aerodynamic damping and flutter physics while yielding a **~3.2× end-to-end step speedup** on `20x16` sails. `RopeBody::step` uses the same per-node once-per-step cache.

### 2.4 Why Analytical Colliders First (Before Cloth Self-Collision)

Maritime sails, rigging, and character capes spend 99% of their contact budget interacting with rigid structures: masts, yards, spars, decks, cannonballs, capstans, and character limbs. `Collider` provides exact Euclidean signed-distance queries (`Plane`, `Sphere`, `Capsule`, `Cylinder` with exact cap/side/rim Voronoi regions) and position-level Coulomb friction executed after constraint projection inside every substep.

This gives:
- `O(N * C)` predictable cost with zero BVH rebuild overhead per substep.
- Guaranteed zero-penetration clearance (`min_collider_clearance >= 0`) even in 22 m/s gales or 250 N rope loads over a spar.
- Authentic Capstan friction wrapping when ropes bend around rough cylindrical spars.

Cloth-to-cloth self-collision (spatial-hash triangle-vertex/edge-edge thickness constraints) is intentionally deferred to a later milestone because a square sail or billowing cape rarely self-intersects catastrophically under wind load, whereas self-collision typically doubles or triples per-substep cost and requires careful rest-state exclusion to avoid locking adjacent folds.

### 2.5 Determinism & Data-Structure Guarantees

- **Topology ordering:** `ClothBody::from_mesh` builds canonical edge adjacency with `std::collections::BTreeMap<(usize, usize), ...>` instead of `HashMap`, guaranteeing identical edge and dihedral constraint ordering on every platform and run.
- **Transcendental math:** All `sin`, `cos`, `sqrt`, `exp`, `atan2`, `fabs`, `sinh`, `cosh` calls route through pure-Rust `libm` rather than platform `libm`/MSVC runtime methods.
- **Validated text configs:** `ClothMaterial` and `RopeMaterial` derive `Serialize`/`Deserialize`, load from RON via `from_ron(&str)`, and enforce finite, physically valid ranges via `validate()`.

---

## 3. Mathematical Formulations & Published References

### 3.1 XPBD Constraint Projection & Tension Readout

For a scalar constraint `C(x) = 0` with inverse compliance `k = 1 / alpha` and substep size `dt_sub = dt / substeps` (Macklin et al. 2016, Eq. 18):

```text
alpha_tilde = alpha / dt_sub^2
d_lambda    = (-C(x) - alpha_tilde * lambda) / (sum_i(w_i * |grad_i C|^2) + alpha_tilde)
lambda     += d_lambda
x_i        += w_i * d_lambda * grad_i C
```

where `w_i = 1 / m_i` (`0` for pinned vertices). At the end of each substep, the physical tensile force carried by a distance constraint (`C = |x_a - x_b| - L_0`) is recovered directly from its accumulated Lagrange multiplier:

```text
T = max(0, -lambda / dt_sub^2)   [Newtons]
```

If `T > breaking_load_n`, the edge (or rope segment) is marked torn/broken and an event (`ClothTearEvent` / `RopeSnapEvent`) is emitted with peak tension and world midpoint.

### 3.2 Physical Compliance Calibration

- **1D Rope (`RopeBody`):** Axial rigidity `EA = E * A` (Newtons) gives segment compliance:
  ```text
  alpha_seg = L_0 / EA   [m / N]
  ```
  Under static axial load `F`, `sum(dL_i) = sum(F * L_0 / EA) = F * L / EA`, reproducing Hooke's law quantitatively. Under gravity `w = lambda_m * g` between level pins separated by span `S < L`, the rope settles to the hyperbolic-cosine catenary:
  ```text
  2 * a * sinh(S / (2 * a)) = L
  sag   = a * (cosh(S / (2 * a)) - 1)
  T_end = w * (a + sag)
  ```
- **2D Cloth (`ClothBody`):** Each mesh edge of rest length `L_0` with adjacent triangle area sum `A_adj` receives tributary width `w_trib = max(A_adj / L_0, 1e-4)` and membrane compliance:
  ```text
  alpha_edge = L_0 / (stretch_stiffness_n_m * w_trib)   [m / N]
  breaking_load_n = breaking_strength_n_m * w_trib      [N]
  ```
- **Dihedral Bending (`ClothBody`):** For interior edge `(p0, p1)` shared by triangles `(p0, p1, p2)` and `(p0, p3, p1)` with `e = p1 - p0`, `n1_raw = e x (p2 - p0)`, `n2_raw = (p3 - p0) x e`:
  ```text
  phi = atan2((n1 x n2) · e_hat, n1 · n2)
  g2  = -n1 * (|e| / |n1_raw|)
  g3  = -n2 * (|e| / |n2_raw|)
  g0  = -(g2 * u21 + g3 * u31)
  g1  = -(g2 * u20 + g3 * u30)
  ```
  where `u20 = (p2 - p0) · e_hat / |e|`, `u21 = (p1 - p2) · e_hat / |e|`, `u30 = (p3 - p0) · e_hat / |e|`, `u31 = (p1 - p3) · e_hat / |e|`. Notice `g0 + g1 + g2 + g3 = 0`, conserving linear momentum identically.

### 3.3 Aerodynamics (Hoerner Flat-Plate & Cross-Flow Cylinder)

For each intact cloth triangle of area `A`, unit normal `n` oriented into the wind (`cos(theta) = v_dir · n >= 0`), and relative air velocity `v_rel = w_tri - v_tri` (dynamic pressure `q = 0.5 * rho * A * |v_rel|^2`):
- Let `alpha` be the angle of attack between `v_rel` and the triangle plane (`sin(alpha) = |v_dir · n|`, `cos(alpha) = sqrt(1 - sin^2(alpha))`).
- **Normal pressure drag** (Hoerner 1965):
  ```text
  F_drag = q * C_d * sin^2(alpha) * n_oriented
  ```
  At normal incidence (`alpha = 90 deg`), this reduces exactly to `F = 0.5 * rho * A * C_d * |v_rel|^2`.
- **Thin-plate lift** perpendicular to `v_dir` in the `(v_dir, n_oriented)` plane:
  ```text
  l_hat  = normalize(n_oriented - v_dir * (n_oriented · v_dir))
  F_lift = q * C_l * sin(2 * alpha) * l_hat
  ```
  Peaking at `alpha = 45 deg` (thin flat plate post-stall approximation), allowing sheeted triangular jibs and angled square sails to generate realistic forward thrust (`-Z`) on a close or beam reach.

For each intact rope segment of length `L` and outer diameter `d`, only the cross-flow velocity component `v_perp = v_rel - (v_rel · dir) * dir` produces pressure drag:
```text
F_drag = 0.5 * rho * (d * L) * C_d * |v_perp| * v_perp
```

### 3.4 Wetness & Analytical Contact Friction

- **Wetness state `w in [0, 1]`:** Updated via `update_wetness(rain_mm_h, drying_mm_h, spray_mm_h, dt_s)` using nominal saturation water film depths (`1.2 mm` for woven cloth, `2.5 mm` for rope). Effective mass scales as `m_dry * (1 + w * max_water_absorption)` and cloth velocity damping scales as `damping * (1 + w * (wet_damping_scale - 1))`.
- **Collider projection & Coulomb friction:** When `penetration = thickness_m - signed_distance > 0`, the particle is projected to `x += n * penetration`, and its tangential displacement relative to `prev_pos` is damped by `min(1, mu * penetration / |disp_t|)`.

### 3.5 Published References

1. Macklin, M., Müller, M., & Chentanez, N. (2016). *XPBD: Position-Based Simulation of Compliant Constrained Dynamics*. MIG 2016, pp. 49–54.
2. Bridson, R., Marino, S., & Fedkiw, R. (2003). *Simulation of Clothing with Folds and Wrinkles*. SCA 2003, pp. 28–36.
3. Grinspun, E., Hirani, A. N., Desbrun, M., & Schröder, P. (2003). *Discrete Shells*. SCA 2003, pp. 62–67.
4. Müller, M., Heidelberger, B., Hennix, M., & Ratcliff, J. (2007). *Position Based Dynamics*. JVCIR 18(2), pp. 109–118.
5. Baraff, D., & Witkin, A. (1998). *Large Steps in Cloth Simulation*. SIGGRAPH 1998, pp. 43–54.
6. Hoerner, S. F. (1965). *Fluid-Dynamic Drag*. Hoerner Fluid Dynamics, Ch. 3 (Drag of Flat Plates and Circular Cylinders).

---

## 4. Integration Contracts

### 4.1 `eng-env` (Wind & Weather Input)

- Construct **one** `eng_env::Moment` per fixed 60 Hz simulation step (`let moment = env.at(sim_time_s);`) and wrap it in `EnvWind::new(&moment, surface_y)`.
- Because `eng_env::Environment` and `eng_env::Moment` are immutable (`Sync`), all cloth and rope bodies in a scene can share `&EnvWind` across threads simultaneously with zero locking.
- Periodically (e.g., at 1–5 Hz or every step) sample `let weather = wind.weather_at(body_center);` and feed `weather.rain_mm_h` and `weather.drying_mm_h` (plus optional wave-spray from `eng-ocean`) into `ClothBody::update_wetness` / `RopeBody::update_wetness`.

### 4.2 `eng-aero` (Apparent Wind & Wake Interference)

- `eng-cloth` models **local** per-triangle flat-plate drag and thin-airfoil lift against the velocity returned by `WindField::wind_at`.
- Multi-sail wake shadowing, sail-on-sail downwash, mast turbulence, and ship-velocity apparent wind belong outside `eng-cloth` (in `eng-aero` or `eng-sim`) by implementing `WindField` as a decorator over `EnvWind`:
  ```rust
  // Apparent wind + optional wake attenuation without modifying eng-cloth:
  impl WindField for ShipRigWind<'_> {
      fn wind_at(&self, pos: DVec3, size_m: f64) -> DVec3 {
          let free = self.env_wind.wind_at(pos, size_m);
          self.wake_model.attenuate(pos, free)
      }
  }
  ```
  Note that vertex velocities `self.velocities` are already subtracted internally (`v_rel = w_tri - v_tri`), so moving yards/ships automatically experience apparent wind once pins and cloth move at ship velocity.

### 4.3 `eng-physics` (Rigid-Body Coupling)

Currently one-way explicit force exchange per 60 Hz tick (no circular crate dependency between `eng-cloth` and `eng-physics`; orchestrated by `eng-sim`):
1. **Rigid body -> Cloth/Rope:** Read `BodyState::pose` from `eng_physics::PhysicsApi::body(ship_id)`. Transform yard/shackle/shoulder attachment offsets to world space and call `set_pin(idx, world_pos)`. Update `Collider` transforms for masts, yards, spars, decks, and character capsules.
2. **Step Cloth/Rope:** Advance `ClothBody::step` and `RopeBody::step` by `DT` (`1/60 s`).
3. **Cloth/Rope -> Rigid body:**
   - Apply sail aerodynamic drive force `ForceAt { force: sail.last_aero_force_n(), point: sail_center_of_effort }` via `PhysicsApi::add_force(ship_id, ...)`.
   - Apply taut rope end tension `t = rope.segment_tension_n(0)` directed along `normalize(pos[1] - pos[0])` at `pos[0]` via `PhysicsApi::add_force` (mooring lines, sheets, halyards).
   - Forward `take_tears()` and `take_snaps()` to gameplay/damage systems (e.g., releasing a parted sheet or flagging a shredded topsail).

### 4.4 `eng-bevy` (Read-Only Rendering Bridge)

Following `eng-bevy`'s strict read-only rule ("reads the simulation, never drives or changes it"):
- Extract `positions()` (converted `DVec3 -> Vec3` in camera-shifted coordinates via `eng-bevy::shifted`) and `active_triangles()` into dynamic Bevy `Mesh` buffers.
- Compute area-weighted smooth vertex normals on the render thread (double-sided material or duplicated backface normals for sails/flags).
- Map `wetness()` (`0..1`) to darkened albedo & reduced roughness in the cloth shader.
- Drain `take_tears()` and `take_snaps()` to trigger cloth-rip/rope-whip audio and particle bursts.

---

## 5. Performance, LOD Budgets & Hardware Notes (M1 vs. RTX)

### 5.1 Real Measured Release Timings (Single Linux VM Core)

Measured via `cargo run --release -p eng-cloth --example demo` (live `eng-env` 20 m/s gale + mast capsule):

| Workload | Geometry / Substeps | Measured Time / Step | % of 60 Hz (16.67 ms) |
|---|---|---:|---:|
| Rope catenary | 40 segments (41 nodes), 16 substeps | **123.4 µs** | 0.74% |
| Triangular jib (`from_mesh`) | 28 verts, 36 tris, 6 substeps | **66.5 µs** | 0.40% |
| Hero square sail (`LOD0`) | 20×16 (357 verts, 640 tris), 8 substeps | **2,085.4 µs** | 12.51% |
| Standard ship sail (`LOD1`) | 10×8 (99 verts, 160 tris), 4 substeps | **331.3 µs** | 1.99% |
| Distant fleet sail (`LOD2`) | 6×5 (42 verts, 60 tris), 3 substeps | **96.3 µs** | 0.58% |
| **12-sail ship rig (sequential, 1 core)** | 12 × `10×8` @ 4 substeps, shared `Moment` | **3.70 ms** | 22.2% |
| **12-sail ship rig (4 cores parallel est.)** | 12 independent sails across 4 workers | **~0.92 ms** | ~5.5% |

`LOD1` (`10×8 @ 4`) is **6.3× faster** than `LOD0` (`20×16 @ 8`) while maintaining `0.00000 m` mast penetration in a 20 m/s gale.

### 5.2 Multi-Sail LOD & Parallel Stepping Strategy

- **Hero / player ship (`< 50 m`):** Use `LOD1` (`10×8`, 99 verts, 4 substeps) for primary square sails, `28–45` verts for triangular jibs/staysails, and `LOD0` (`20×16`, 357 verts, 8 substeps) only if a single closeup sail fills the viewport (e.g., first-person deck view).
- **Mid-range vessels (`50–250 m`):** Drop to `LOD2` (`6×5`, 42 verts, 3 substeps — `< 100 µs` per sail, ~1.1 ms for a 12-sail frigate on 1 core).
- **Distant vessels (`> 250 m`):** Switch to analytical/baked sail camber animation (zero XPBD cost).
- **Parallelism:** Every `ClothBody` and `RopeBody` owns its own state and borrows `&dyn WindField` + `&[Collider]` immutably during `step()`. Stepping independent sails in parallel (`std::thread::scope` or Rayon) preserves **100% bit-exact determinism** as long as forces fed back to `eng-physics` are summed in deterministic `BodyId` order.

### 5.3 Apple Silicon (M1) vs. x86_64 + RTX Workstation

- **Apple M1 (4 P-cores + 4 E-cores, unified memory):** Single-thread FP64 throughput on M1 P-cores is typically 1.5–2× faster than a virtualized Linux x86_64 core, putting a 12-sail `LOD1` ship + 20 rigging lines at **~0.5–0.8 ms/frame** across the 4 P-cores while leaving the M1 GPU 100% free for ocean and PBR rendering. Keeping XPBD on CPU avoids CPU↔GPU readback stalls for `last_aero_force_n()` and `segment_tension_n()`.
- **Desktop x86_64 + RTX GPU:** CPU stepping across 6–8 cores easily simulates a 3–5 ship naval battle (~50 `LOD1`/`LOD2` sails + 100 ropes) in `< 2 ms/frame`. GPU compute XPBD on RTX would only become worthwhile if a scene requires 50,000+ simultaneous cloth vertices (e.g., hundreds of high-res character cloaks), at the cost of losing `f64` cross-platform bit-exact determinism and adding async readback latency for physics force feedback.

---

## 6. Honest Limits

1. **No cloth-to-cloth self-collision:** Only analytical primitives (`Plane`, `Sphere`, `Capsule`, `Cylinder`) are collided. Cloth folding sharply onto itself (e.g., furled sails bunched on a yard) can self-intersect visually.
2. **One-way rigid-body coupling:** Explicit per-frame force exchange (`last_aero_force_n()` / `segment_tension_n()`) works smoothly for sails and slack/taut rigging against heavy ship hulls, but an inextensible tether connecting two light dynamic rigid bodies can oscillate unless coupled implicitly or heavily damped.
3. **`shear_stiffness_n_m` stored but not yet differentiated in `from_mesh`:** Because `ClothBody::from_mesh` is topology-agnostic, every triangle edge currently derives compliance from `stretch_stiffness_n_m`. `ClothBody::grid` does not yet tag quad diagonals to use `shear_stiffness_n_m`.
4. **Mesh-resolution sensitivity of dihedral `bend_compliance`:** In `ClothBody::from_mesh`, `DihedralConstraint::compliance` uses `material.bend_compliance` directly without the Discrete Shells geometric factor `A_dual / L^2` (Grinspun et al. 2003), and unpinned free-streaming sails show noticeably different equilibrium angles across `6×5` vs. `20×16` grids (visible in `examples/demo.rs` aero force comparison).
5. **Tearing removes whole triangles without seam splitting:** When an edge exceeds `breaking_load_n`, adjacent triangles are marked `torn = true` and omitted from `active_triangles()`. Visual edge duplication / frayed seam vertices belong in the render bridge (`eng-bevy`).
6. **Kinematic pin jumps:** `set_pin` teleports a pinned vertex immediately to `world_pos` at the start of `step()` rather than linearly interpolating across the `N` substeps. Smooth motion (like a 30° yard rotation over 2 s) tracks cleanly, but extreme single-frame pin teleports can inject a transient strain impulse.
7. **Per-step temporary allocations:** `ClothBody::step` and `RopeBody::step` currently allocate `inv_masses`, `vertex_wind`, and `forces` `Vec`s once per 60 Hz step. Reusing scratch buffers inside the body struct would remove all steady-state heap allocations.

---

## 7. Open Questions for `@claude` (Opus)

1. **Discrete Shells area-weighted bending (`A_dual / L^2`):** Should we upgrade `DihedralConstraint` compliance in `from_mesh` to `material.bend_compliance * (adj_area / (rest_length * rest_length))` (Grinspun et al. 2003) and re-calibrate `sail_canvas` (`1.5e-2` vs. physically derived `~1–5 rad^2/(N*m)`) so `LOD0` (`20×16`), `LOD1` (`10×8`), and `LOD2` (`6×5`) sails produce matching equilibrium aero force across LOD transitions?
2. **Substep-interpolated kinematic pins (`set_pin_target`):** For fast-moving character shoulders or pitching ship yards in heavy seas, should we add `set_pin_target(index, target_pos)` that linearly interpolates pinned vertices from `prev_pin` to `target_pos` across the `substeps` loop (eliminating substep-0 strain spikes and giving exact pin velocities for aerodynamic `v_rel`)?
3. **Warp/weft vs. bias shear anisotropy in `ClothBody::grid`:** Should `ClothBody::grid` tag quad diagonals to use `material.shear_stiffness_n_m` (making woven canvas realistically stiffer along warp/weft than 45° bias), or should we remove `shear_stiffness_n_m` from `ClothMaterial` until full Saint Venant–Kirchhoff / triangle-strain XPBD is introduced?
4. **Zero-allocation scratch buffers:** Should we store reusable `scratch_inv_masses`, `scratch_wind`, and `scratch_forces` buffers on `ClothBody` and `RopeBody` now (zero per-frame allocations in `step()`), or keep the structs minimal until `eng-sim` profiles total allocator pressure?
5. **Force center-of-effort readout for `eng-physics`:** `ClothBody::last_aero_force_n()` currently returns the net force `DVec3` without torque/point-of-application. Should we add `last_aero_force_and_torque_about(pivot: DVec3) -> (DVec3, DVec3)` (or `last_aero_center_of_effort() -> DVec3`) so `eng-sim` can pass an exact heeling/yawing moment into `eng_physics::PhysicsApi::add_force` without duplicating triangle loops?
