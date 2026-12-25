# eng-cloth

Deterministic, Bevy-free XPBD cloth and rope solver (Milestone 4).

Works for any game — land or sea: ship sails, flags, standing/running rigging, mooring lines, capes, cloaks, banners, awnings, and tethers.

## Units and axes
- SI units throughout: metres (`m`), kilograms (`kg`), seconds (`s`), Newtons (`N`).
- Right-handed Y-up (`+Y` up, `-Z` north), `f64` / `glam::DVec3`, pure-Rust `libm` math for bit-exact determinism across x86_64 and Apple Silicon.

## Public API
- [`ClothMaterial`] / [`RopeMaterial`] — validated SI material profiles, RON-serializable, with built-in presets (`sail_canvas`, `wool_cape`, `silk_banner`, `hemp_rope`, `steel_cable`) and wetness absorption.
- [`ClothBody`] — 2D cloth from a rectangular grid (`ClothBody::grid`) or arbitrary triangle mesh (`ClothBody::from_mesh`), with stretch/shear constraints, singularity-free Bridson/Macklin dihedral bending, per-triangle aerodynamic drag + thin-airfoil lift, wetness updates, analytical collider avoidance, and physical tension-driven tearing.
- [`RopeBody`] — 1D rope/cable (`RopeBody::line`) with true axial rigidity `EA`, curvature bending, cross-flow wind drag, wetness, per-segment tension readout in Newtons, external point loads, and snapping.
- [`WindField`], [`UniformWind`], [`EnvWind`] — connects directly to `eng-env::Moment` (both `Surface::Sea` and `Surface::Land`) or any custom wind field.
- [`Collider`] — `Plane`, `Sphere`, `Capsule`, `Cylinder` with signed-distance projection and position-level Coulomb friction.

## Demo
```bash
cargo run --release -p eng-cloth --example demo
```

## Textbook checks
Verified automatically by `cargo test -p eng-cloth`:

| Check | Reference | Result |
|---|---|---|
| Hanging rope catenary sag (`L = 12 m`, `S = 10 m`) | Exact hyperbolic cosine `2a sinh(S/2a) = L` | Within 1.5% (and end tension `w(a + sag)` within 5%) |
| Elastic rope elongation under `1000 N` | Hooke's law `dL = F L / EA` | Within 1% (and segment tension within 2%) |
| Flat sail normal wind drag (`12 m^2`, `15 m/s`) | `F = 0.5 rho A C_d v^2` | Within `1e-6` |
| Angled sail lift + drag (`30 deg`, `10 m/s`) | Flat-plate `C_l = k sin(2 alpha)`, `C_d sin^2(alpha)` | Within `1e-4 N` |
| Gale sail against mast capsule (`22 m/s`, `eng-env`) | M4 non-penetration gate | `min_collider_clearance >= 0` |
| Wet vs. dry wool cape deflection | Absorbed water mass scaling | Wet mass `> 1.8x` dry, noticeably lower sag |
| Rope snapping & cloth tearing | Ultimate tensile load threshold | Holds below limit, cleanly severs above |
| Cross-run determinism | `to_bits()` vertex equality | Bit-identical |

## Cost
Measured on one Linux VM core (`cargo run --release -p eng-cloth --example demo`):
- 40-segment rope (`16` substeps, `4` Gauss-Seidel passes/substep): **~118 µs / step** (`0.7%` of a 60 Hz frame).
- 20×16 sail (`357` vertices, `640` triangles, `8` substeps, live `eng-env` gale + mast capsule): **~2.0 ms / step** (`12%` of a 60 Hz frame).
- For a full-rigged ship with 10+ sails simultaneously, use lower-resolution simulation grids (e.g. `10×8` ≈ `100` verts with `4` substeps) and/or parallel per-sail stepping across CPU cores.

## Limits
- No cloth-to-cloth self-collision yet (analytical colliders only: planes, spheres, capsules, cylinders).
- One-way coupling to rigid bodies so far: callers move pins (`set_pin`) and read `last_aero_force_n()` / `segment_tension_n()` to feed back into rigid-body physics (`eng-physics`).
- Thin-plate aerodynamics is local per triangle (no wake shadowing between multiple sails or vortex shedding).
- Tearing removes affected triangles cleanly without remeshing/splitting vertices into duplicate boundary seam vertices (visual seam duplication belongs in the rendering bridge).
