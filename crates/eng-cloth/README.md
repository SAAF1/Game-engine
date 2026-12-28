# eng-cloth

Deterministic, Bevy-free XPBD cloth and rope solver (Milestone 4).

Works for any game — land or sea: ship sails, jibs, flags, standing/running rigging, mooring lines, capes, cloaks, banners, awnings, and tethers. See [DESIGN.md](DESIGN.md) for architectural decisions, mathematical formulations, integration contracts, and M1/RTX performance analysis.

## Units and axes
- SI units throughout: metres (`m`), kilograms (`kg`), seconds (`s`), Newtons (`N`).
- Right-handed Y-up (`+Y` up, `-Z` north), `f64` / `glam::DVec3`, pure-Rust `libm` math for bit-exact determinism across x86_64 and Apple Silicon.

## Public API
- [`ClothMaterial`] / [`RopeMaterial`] — validated SI material profiles, RON-serializable (`from_ron`, `validate`), with built-in presets (`sail_canvas`, `wool_cape`, `silk_banner`, `hemp_rope`, `steel_cable`) and wetness absorption.
- [`ClothBody`] — 2D cloth from a rectangular grid (`ClothBody::grid`) or arbitrary triangle mesh (`ClothBody::from_mesh`), with stretch constraints, singularity-free Bridson/Macklin dihedral bending, per-triangle aerodynamic drag + thin-airfoil lift, wetness updates, analytical collider avoidance, and physical tension-driven tearing.
- [`RopeBody`] — 1D rope/cable (`RopeBody::line`) with true axial rigidity `EA`, curvature bending, cross-flow wind drag, wetness, per-segment tension readout in Newtons, external point loads, and snapping.
- [`WindField`], [`UniformWind`], [`EnvWind`] — connects directly to `eng-env::Moment` (both `Surface::Sea` and `Surface::Land`) and `eng-env::Weather`, or any custom wind field.
- [`Collider`] — `Plane`, `Sphere`, `Capsule`, `Cylinder` with exact signed-distance projection and position-level Coulomb friction.

## Demo
```bash
cargo run --release -p eng-cloth --example demo
```

## Textbook & verification checks
Verified automatically by `cargo test -p eng-cloth` (**18 tests**):

| Check | Reference / Gate | Result |
|---|---|---|
| Hanging rope catenary sag (`L = 12 m`, `S = 10 m`) | Exact `2a sinh(S/2a) = L`, `T_end = w(a + sag)` | Sag within 1.5%, end tension within 5% |
| Elastic rope elongation under `1000 N` | Hooke's law `dL = F L / EA` | Elongation within 1%, segment tension within 2% |
| Flat sail normal wind drag (`12 m^2`, `15 m/s`) | Hoerner `F = 0.5 rho A C_d v^2` | Within `1e-6` relative error |
| Angled sail lift + drag (`30 deg`, `10 m/s`) | Flat-plate `C_l = k sin(2 alpha)`, `C_d sin^2(alpha)` | Within `1e-4 N` |
| Arbitrary non-grid triangular jib (`from_mesh`) | 3-corner pinned staysail (`28` verts, `36` tris) | Billows `> 0.15 m`, forward (`-Z`) thrust `> 50 N`, zero NaNs |
| Dynamic moving-pin yard rotation (`30 deg` / `2 s`) | Live `eng-env` sea wind + vertical mast capsule | Smooth tracking, edges within `[0.80, 1.15] L_0`, zero penetration |
| Gale sail against mast capsule (`22 m/s`, `eng-env`) | M4 non-penetration gate | `min_collider_clearance >= 0` |
| Analytical colliders (`Plane`, `Sphere`, `Cylinder`) | Exact SDF + draping + Coulomb friction | Zero penetration; rough plane slides `> 5x` less than smooth |
| Rope draped over horizontal spar (`Cylinder` & `Capsule`) | Non-penetration + load transfer + Capstan friction | `clearance >= 0`, smooth spar transfers `250 N` within 20%, rough reduces hold tension `> 10%` |
| Wetness rain & drying from live `eng-env::Weather` | `rain_mm_h` / `drying_mm_h` coupling | Monotonic storm saturation (`> 0.99`) and clear-wind drying |
| Wet vs. dry wool cape deflection | Absorbed water mass scaling | Wet mass `> 1.8x` dry, lower equilibrium height |
| Rope snapping & cloth tearing | Ultimate tensile load threshold | Holds below limit, cleanly severs above with tear/snap events |
| Cross-run determinism | `to_bits()` vertex equality (`Land` + `Cylinder`) | Bit-identical |
| RON config & invalid input rejection | `from_ron`, `validate`, `InvalidGeometry`, `InvalidStep` | Clean `Err(ClothError::...)` on NaNs, infinities, degenerate meshes, bad `dt` |

## Cost
Measured on one Linux VM core (`cargo run --release -p eng-cloth --example demo`):

| Benchmark | Mesh / Substeps | Measured Step Time | % of 60 Hz Frame |
|---|---|---:|---:|
| Rope catenary | 40 segments, 16 substeps | **123.4 µs** | 0.74% |
| Triangular jib (`from_mesh`) | 28 verts, 36 tris, 6 substeps | **66.5 µs** | 0.40% |
| Hero square sail (`LOD0`, `eng-env` gale + mast) | 20×16 (`357` verts, `640` tris), 8 substeps | **2,085.4 µs** | 12.51% |
| Standard ship sail (`LOD1`, `eng-env` gale + mast) | 10×8 (`99` verts, `160` tris), 4 substeps | **331.3 µs** | 1.99% |
| Distant fleet sail (`LOD2`, `eng-env` gale + mast) | 6×5 (`42` verts, `60` tris), 3 substeps | **96.3 µs** | 0.58% |
| **12-sail ship rig (1 core, shared `Moment`)** | 12 × `10×8` @ 4 substeps | **3.70 ms** | 22.2% (~0.92 ms on 4 cores) |

`LOD1` (`10×8` @ `4` substeps) runs **6.3× faster** per sail than `LOD0` (`20×16` @ `8` substeps) with zero mast penetration.

## Limits
- No cloth-to-cloth self-collision yet (analytical colliders only: planes, spheres, capsules, cylinders).
- One-way coupling to rigid bodies so far: callers move pins (`set_pin`) and read `last_aero_force_n()` / `segment_tension_n()` to feed back into rigid-body physics (`eng-physics`).
- Thin-plate aerodynamics is local per triangle (no inter-sail wake shadowing or vortex shedding; those belong in an `eng-aero` `WindField` decorator).
- `ClothMaterial::shear_stiffness_n_m` is validated and stored, but `from_mesh` currently applies `stretch_stiffness_n_m` uniformly across all edges.
- Tearing removes affected triangles cleanly without remeshing/splitting vertices into duplicate boundary seam vertices (visual seam duplication belongs in `eng-bevy`).
