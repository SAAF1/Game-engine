# eng-world

Floating-origin coordinates, hybrid procedural + hand-authored terrain, 2:1-balanced multi-LOD chunk streaming, and chunk-boundary-safe biome scatter as pure Rust simulation math. Zero Bevy dependency; bit-exact across platforms via `libm` and `BTreeMap`/`BTreeSet`.

## Units & Axes

- **SI units throughout:** metres (`m`), seconds (`s`), `m/s`, radians (`rad`), double precision (`f64` / `glam::DVec2` / `glam::DVec3`).
- **Right-handed Y-up:** `+Y` up, `-Z` north, `+X` east.
- **Certified envelope (M6 "Decide First"):**
  - **World extent:** `±1,000 km` (`2,000 km × 2,000 km`, `MAX_WORLD_EXTENT_M = 1_000_000.0`).
  - **Viewer speeds:** `0 m/s` (walking) through `5–12 m/s` (sailing ships) up to `120 m/s` (high-speed aircraft/dragons; soaked at `80 m/s` over 10 km at 60 Hz).
  - **Authoring model:** **Hybrid** — deterministic procedural base (`fBm` + smooth ridged multifractal + domain warp) overlaid with ordered hand-authored `HeightStamp`s (`Add`, `Set`, `Flatten`, `Carve`) and `RoadSpline` corridors (polyline or centripetal Catmull-Rom).

## Public API

| Need | Use |
|---|---|
| Double-precision world coords & `f32` render rebase | [`WorldPos`], [`LocalPos`], [`FloatingOrigin`], [`RebaseEvent`] |
| Hierarchical LOD chunk coordinates | [`ChunkCoord`], [`chunk_size`] |
| Hybrid terrain config (RON + validation) | [`TerrainSpec::from_ron`], [`TerrainSpec::archipelago`], [`TerrainSpec::continental`], [`HeightStamp`], [`RoadSpline`] |
| Exact point & chunk heightmap queries | [`TerrainField::new`], [`TerrainField::sample`], [`TerrainField::elevation_at`], [`TerrainField::sample_chunk_grid`] |
| Multi-LOD streaming with velocity lookahead & budgets | [`StreamConfig::from_ron`], [`StreamManager::step`], [`StreamManager::step_viewers`], [`StreamManager::warmup`], [`StitchMask`] |
| Deterministic cross-seam biome/foliage scatter | [`ScatterConfig::from_ron`], [`ScatterRule`], [`generate_chunk_scatter`], [`ScatterInstance`] |

## Demo & Benchmark

```bash
cargo run --release -p eng-world --example demo
```

## Verification & Textbook Checks

All 16 tests in `src/lib.rs` run in `cargo test -p eng-world`:

| Property | Reference / Invariant | Measured |
|---|---|---|
| Floating-origin `f32` precision @ 500 km | IEEE 754 `f32` ULP at `512 m` (`61.0 µm`; max half-ULP `30.5 µm`) | `13.40 µm` round-trip error at `(500 km, 220 m, -490 km)`; `< 1e-4 m` across all tested offsets |
| Floating-origin hysteresis | Zero re-triggering under `±350 m` oscillation inside `512 m` threshold | `0` spurious rebases across 200 jiggle steps |
| Ridged multifractal + fBm normals | Central-difference gradient `∇h` vs independent finite difference (`eps = 0.02 m`) | `< 1e-3` vector error across 225 samples on mountains, coasts, stamps, and road embankments |
| Hand-authored harbor `Flatten` stamp | Exact target elevation `12.5 m` and vertical normal `+Y` inside `inner_radius_m` | `< 1e-10 m` height error, `< 1e-8` normal error |
| Roadbed cross-section & spline | Centripetal Catmull-Rom (`α = 0.5`, Barry & Goldman 1988) & polyline flat bed | `< 1e-12 m` elevation and distance-to-road error |
| Chunk seam continuity | Adjacent `33 × 33` chunk grids share boundary elevations & normals | Bit-exact identical (`to_bits()`) on both E–W and N–S seams |
| 2:1 quadtree balance & `StitchMask` | Lindstrom et al. 1996 / Ulrich 2002: `|Δlod| <= 1` across all 4 cardinal edges | 100% exact match on every edge of every resident chunk |
| High-speed flight soak (`80 m/s`, 10 km, 60 Hz) | Strict `loaded <= max_loaded_chunks` & zero missing LOD0/LOD1 ahead of camera | `0` missing ahead LOD0/LOD1 over 7,500 steps; peak `268/512` chunks |
| Cross-boundary Poisson scatter density | Matérn Type II hard-core process (Matérn 1960/1986; Chiu et al. 2013 §5.4): `N = A(1 - e^{-2π})/(πR²)` | `149` vs `144.6` theoretical (`3.0%` delta), `0` spacing violations across 4-chunk seams |
| Corridor & habitat exclusions | `water_depth_m == 0`, `distance_to_road_edge_m >= road_clearance_m` | `0` underwater or road-encroaching instances across 49 chunks |
| Cross-platform determinism | Pure `libm` + `BTreeMap`/`BTreeSet` + RON reload round-trip | Bit-exact (`to_bits()`) identical across rebuilds and RON reload |

## Cost

Measured via `cargo run --release -p eng-world --example demo` on one cloud Linux x86_64 vCPU:

| Operation | Measured `--release` cost | Notes |
|---|---|---|
| `TerrainField::sample` | `4.04 µs` / sample | 5-tap elevation + normal + road distance + biome |
| `TerrainField::sample_chunk_grid` (`33 × 33`) | `0.97 ms` / chunk | 1,089 verts + apron normals; async load work (~0.3 chunks/frame at 80 m/s) |
| `generate_chunk_scatter` (`64 m` LOD0, 3 rules) | `3.05 ms` / chunk | Global seam-safe Matérn Type II; async LOD0 load work (~0.17 chunks/frame at 80 m/s) |
| `StreamManager::step` (sailing, `8.5 m/s`) | `394 µs` avg (`382 µs` p50, `447 µs` p95) | Peak `222/320` chunks |
| `StreamManager::step` (flight, `80 m/s`) | `497 µs` avg (`457 µs` p50, `626 µs` p95) | Peak `268/512` chunks (< 3% of a 16.67 ms 60 Hz frame) |

## Honest Limits

- **Flat-Earth heightfield (no overhangs, caves, or planetary curvature):** `y = h(x, z)` is single-valued. Caves, arches, and cliffs with overhangs require modular meshes placed over the heightfield. Across a `±1,000 km` horizon, Earth curvature (`~7.8 cm` at 1 km, `~7.8 m` at 10 km) is ignored; if a future high-altitude game wants horizon drop, a shader-side curvature bend in `eng-bevy` is cleaner than curving physics coordinates.
- **No GPU meshing, skirts, or texture streaming inside this crate:** `eng-world` is simulation-only (no Bevy, no wgpu). It produces `ChunkHeightGrid`, `StitchMask`, and `ScatterInstance`; `eng-bevy` owns index-buffer stitching/skirts, virtual texture / clipmap streaming, and instanced foliage buffers.
- **Linear scan over authored stamps and roads per sample:** fast for tens of stamps and roads (`O(stamps + roads)` with per-feature radius/AABB early-out), but a world with thousands of hand-authored roads or stamps should add a static 2D BVH/grid acceleration structure inside `TerrainField::new`.
- **Matérn Type II packing density:** single-pass Matérn Type II saturates at `~1/(πR²)` (~50% of Bridson's RSA jamming limit) in exchange for strict `O(1)` 2-cell halo chunk independence and exact textbook statistics. Authors wanting denser groves simply lower `min_spacing_m` by `~25%`.
- **Road elevation intersections:** overlapping roads smooth-blend elevations by weight; grade-separated overpasses/bridges require separate structural meshes rather than heightfield splines.
- **No dynamic terrain deformation yet:** `TerrainField` is immutable after compilation for lock-free parallel chunk generation. Runtime craters/excavation can later be layered as a compact delta-stamp list.
