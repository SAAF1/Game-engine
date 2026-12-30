# Domain 01 — Large Worlds, Terrain, Cliffs, Caves & Floating-Origin Precision (`W001–W050`)

> **ID Range:** `W001–W050` · **Round 3 (`World & Pipeline 500`)**  
> **Baseline:** `eng-physics/src/ground.rs` (`REACH = 1950 m`), `eng-bevy/src/scene.rs:103` (`ORIGIN_STEP = 1000 m`), `vendor/oxijolt/src/world/rebase.rs:142` (5 rebase traps), Apple M1 Pro Apple7 TBDR (`200 GB/s`, `16 GiB` UMA, `17.5 ms` zero-headroom baseline).

---

## Domain Scorecard

| Pool / Verdict | Count | Notes |
|---|---:|---|
| **Promoted (`W001–W050`)** | **50** | **33 `SURVIVE`** + **17 `SALVAGE`** (all critic fixes merged cleanly below) |
| **Reserve** | **9** | Sound `SURVIVE` candidates (`D01-23`, `D01-35`, `D01-37`, `D01-40`, `D01-44`, `D01-47`, `D01-48`, `D01-60`, `D01-63`) — logged in [`../GRAVEYARD.md`](../GRAVEYARD.md) |
| **Killed** | **11** | Duplicates, Bevy defaults, geometric/ML dead ends, hallucinated `LATER.md` (`D01-10`, `D01-20`, `D01-29`, `D01-30`, `D01-49`, `D01-55`, `D01-57` absorbed into `W019`, `D01-58`, `D01-65`, `D01-66`, `D01-69`) — logged in [`../GRAVEYARD.md`](../GRAVEYARD.md) |
| **Total Audited** | **70** | `50 + 9 + 11 = 70` |

---

## Competing Technique Groups *(Likely Duplicative — Benchmark & Pick One)*

| Group ID | Group Name | Competing Peers (`W###`) | Benchmark Decision Axis |
|---|---|---|---|
| `CG-D01-A` | **Terrain LOD Geometry** | `W001`, `W002`, `W003`, `W004` | Apple7 TBDR vertex throughput, `300 m/s` Flight streaming stability, multi-observer VRAM scaling, and meshlet unification (`W005` is an orthogonal error metric usable by `W001`/`W003`/`W004`). |
| `CG-D01-B` | **Overhangs & Caves** | `W026`, `W027`, `W028`, `W029` | Static authored tunnels (`W027`) vs sharp-edge sparse voxels (`W026`) vs layered arches (`W028`) vs runtime volumetric excavation (`W029`), measured by RAM/brick and Jolt `Shape::Mesh` rebuild latency. |
| `CG-D01-C` | **Terrain Splatting & Cliff Strata** | `W039`, `W040`, `W041`, `W042` | M1 Pro `200 GB/s` UMA fragment bandwidth at `1707×960`, `256 MiB` UMA cap (`W046`), and Bevy `0.20.1` render-graph complexity. |

---

## Summary Index (`W001–W050`)

| ID | Title | Verdict | Provenance | Confidence | Evidence | Competing Group |
|---|---|---|---|---|---|---|
| `W001` | Observer-Agnostic CDLOD Quadtree with Continuous Vertex Morphing & `f64` Node Origins | `SALVAGE` | `[PRIOR-EVOLVED]` | `Proven / Safe` | `derived` + `guess` | `CG-D01-A` |
| `W002` | Toroidal GPU Geometry Clipmaps with Incremental L-Strip Updates & `16×16` Sub-Tile Hi-Z Culling | `SALVAGE` | `[NEW-LITERATURE]` | `Proven / Safe` | `derived` | `CG-D01-A` |
| `W003` | GPU Concurrent Binary Trees (CBT) Longest-Edge Bisection (LEB) Terrain | `SURVIVE` | `[NEW-LITERATURE]` | `Big Swing (Experimental)` | `guess` | `CG-D01-A` |
| `W004` | Sparse Virtual Heightfield Meshlets (`64`-Triangle Compute Clusters with Error-Metric LOD) | `SALVAGE` | `[NEW-ARCHITECTURE]` | `Strong Bet` | `derived` | `CG-D01-A` |
| `W005` | Anisotropic Screen-Space Error Metric (Curvature × Horizon Silhouette) for Terrain LOD | `SALVAGE` | `[NEW-LITERATURE]` | `Proven / Safe` | `derived` + `guess` | `None` |
| `W006` | Cartographic Visvalingam-Whyatt Horizon-Ridge Skeletal Pre-Extraction | `SALVAGE` | `[NEW-CROSS-DOMAIN]` | `Proven / Safe` | `derived` | `None` |
| `W007` | Remote-Sensing LERC / Integer Haar-Lifting Bounded-Error DEM Tile Compression | `SURVIVE` | `[NEW-CROSS-DOMAIN]` | `Proven / Safe` | `derived` | `None` |
| `W008` | Deterministic `256 m` Multi-Tile `HeightGround` Mosaic with Halo Border Sharing | `SALVAGE` | `[PRIOR-EVOLVED]` | `Proven / Safe` | `derived` + `guess` | `None` |
| `W009` | Dual-Resolution Physics/Render Heightfield Envelope (`±2 mm` Vertical Clamp) | `SURVIVE` | `[NEW-ARCHITECTURE]` | `Proven / Safe` | `derived` | `None` |
| `W010` | Unified `WorldFrame` Epoch & Translation-Only `eng-physics` Rebase Bridge | `SALVAGE` | `[NEW-ARCHITECTURE]` | `Proven / Safe` | `derived` | `None` |
| `W011` | Save-Safe Rebase-Invariant Snapshot Normalization | `SALVAGE` | `[NEW-ARCHITECTURE]` | `Proven / Safe` | `derived` | `None` |
| `W012` | Multi-Observer Sector-Anchor Rebase Policy (`ADR-010` Hysteresis) | `SURVIVE` | `[NEW-ARCHITECTURE]` | `Proven / Safe` | `derived` | `None` |
| `W013` | Camera-Relative `f64` Transform Extraction (`RTE`) for `5 cm`-to-`50 km` Jitter-Free Rendering | `SALVAGE` | `[NEW-LITERATURE]` | `Proven / Safe` | `derived` | `None` |
| `W014` | `i64` Light-Space Texel-Snapped Shadow Cascades Across `ORIGIN_STEP` Rebases | `SURVIVE` | `[NEW-ARCHITECTURE]` | `Proven / Safe` | `derived` | `None` |
| `W015` | Rebase-Synchronized `eng-audio` `f64` Listener/Source Delta & Raycast Frame Adapter | `SALVAGE` | `[NEW-ARCHITECTURE]` | `Proven / Safe` | `derived` | `None` |
| `W016` | Double-Single (`ds64`) & CPU Pre-Reduced World-Origin Shader Uniform for Drift-Free Procedural Strata & Noise | `SALVAGE` | `[NEW-CROSS-DOMAIN]` | `Proven / Safe` | `derived` | `None` |
| `W017` | Velocity-Aligned `HeightGround` Tile Prefetch & Sub-Step Seam Guard for High-Speed Bodies | `SURVIVE` | `[NEW-ARCHITECTURE]` | `Proven / Safe` | `derived` | `None` |
| `W018` | Multi-Distance `Shifted<S>` Precision Regression Gate (`0 m`, `1 km`, `50 km`, `5,000 km`) | `SURVIVE` | `[NEW-ARCHITECTURE]` | `Proven / Safe` | `derived` | `None` |
| `W019` | Parametric 3D Strata-Lattice, Geological Dip/Strike Field & 1D Strata-Palette LUT Across Terrain & Modular Cliffs | `SURVIVE` | `[PRIOR-EVOLVED]` | `Proven / Safe` | `derived` | `None` |
| `W020` | Geomechanical Mohr-Coulomb Talus & Scree Apron Equilibrium Baker | `SURVIVE` | `[NEW-CROSS-DOMAIN]` | `Proven / Safe` | `derived` | `None` |
| `W021` | Tectonic Uplift + Implicit $O(n)$ Stream-Power & Hillslope Diffusion Macro-Terrain Solver | `SURVIVE` | `[NEW-LITERATURE]` | `Proven / Safe` | `derived` | `None` |
| `W022` | Dendritic River-Network Primitive & Sketch-to-DEM Authoring Compiler | `SURVIVE` | `[NEW-LITERATURE]` | `Strong Bet` | `derived` | `None` |
| `W023` | Geomorphological Wave-Cut Notch, Sea-Arch & Sea-Stack Coastal Cliff Sculptor | `SURVIVE` | `[NEW-CROSS-DOMAIN]` | `Strong Bet` | `derived` | `None` |
| `W024` | Zero-Seam Cliff-to-Terrain Heightfield Skirt Welding & Macro-Normal Transfer | `SURVIVE` | `[NEW-ARCHITECTURE]` | `Proven / Safe` | `derived` | `None` |
| `W025` | Topographic Wetness Index (`TWI`), D-Infinity Flow & Solar Insolation Mask Baker | `SURVIVE` | `[NEW-CROSS-DOMAIN]` | `Proven / Safe` | `derived` | `None` |
| `W026` | Sparse Hermite Dual-Contouring Voxel Chunks (`16³` Bricks) for Arbitrary Overhangs & Caves | `SURVIVE` | `[NEW-LITERATURE]` | `Proven / Safe` | `derived` | `CG-D01-B` |
| `W027` | Heightfield Hole-Cut + Modular Analytical SDF CSG Tunnel & Cavern Shells | `SURVIVE` | `[NEW-ARCHITECTURE]` | `Proven / Safe` | `derived` | `CG-D01-B` |
| `W028` | Layered Depth-Map (`LDM` / Multi-Value Heightfield Stack) for Arches & Shallow Overhangs | `SURVIVE` | `[NEW-LITERATURE]` | `Strong Bet` | `derived` | `CG-D01-B` |
| `W029` | Sparse `8³` Quantized SDF Octree Brick-Map with Marching Tetrahedra Extraction | `SURVIVE` | `[NEW-LITERATURE]` | `Big Swing (Experimental)` | `guess` | `CG-D01-B` |
| `W030` | Exact `HeightGround` Hole-Mask Physics/Render Parity (`u64` Bitmask per `8×8` Vertex Block) | `SALVAGE` | `[NEW-ARCHITECTURE]` | `Proven / Safe` | `derived` | `None` |
| `W031` | Portal-Gated Subterranean Culling & Daylight-Falloff Transition Volumes | `SURVIVE` | `[NEW-ARCHITECTURE]` | `Proven / Safe` | `derived` | `None` |
| `W032` | Deterministic Append-Only Crater & Trench Deformation Stamp Ring (`32 m` Sub-Tile Rebuild) | `SALVAGE` | `[NEW-ARCHITECTURE]` | `Big Swing (Experimental)` | `guess` | `None` |
| `W033` | Civil-Engineering Clothoid (Euler Spiral) Horizontal & Parabolic Vertical Road Alignment | `SURVIVE` | `[NEW-CROSS-DOMAIN]` | `Proven / Safe` | `derived` | `None` |
| `W034` | Analytical Cut-and-Fill Terrain Grading with Batter-Slope Rock Cuttings & Retaining Walls | `SURVIVE` | `[NEW-ARCHITECTURE]` | `Proven / Safe` | `derived` | `None` |
| `W035` | Depth-Bias-Free Conformal Road-Ribbon & Curb Mesh with Exact Heightfield Stamping | `SURVIVE` | `[NEW-ARCHITECTURE]` | `Proven / Safe` | `derived` | `None` |
| `W036` | Automatic Bridge, Viaduct & Culvert Span Insertion at Spline-Over-Valley/River Crossings | `SURVIVE` | `[NEW-ARCHITECTURE]` | `Proven / Safe` | `derived` | `None` |
| `W037` | Authorable `SDF` Flat-Pad & Revetment Footprint Stamps (Forts, Runways, Towns & Quays) | `SURVIVE` | `[NEW-ARCHITECTURE]` | `Proven / Safe` | `derived` | `None` |
| `W038` | Compact Linear Spline-BVH for $O(\log N)$ CPU/GPU Road & River Distance Queries | `SURVIVE` | `[NEW-LITERATURE]` | `Proven / Safe` | `derived` | `None` |
| `W039` | Runtime-Baked Sparse Virtual Texture (`SVT`) Terrain Material Cache (`128×128` Physical Pages) | `SALVAGE` | `[NEW-LITERATURE]` | `Proven / Safe` | `derived` | `CG-D01-C` |
| `W040` | Dominant-Plane Stochastic Hex-Tiled Triplanar Shading (Zero 3-Axis Fetch Blowup) | `SALVAGE` | `[NEW-LITERATURE]` | `Proven / Safe` | `derived` | `CG-D01-C` |
| `W041` | Visibility-Buffer Deferred Terrain & Cliff Material Resolve Pass | `SALVAGE` | `[NEW-LITERATURE]` | `Big Swing (Experimental)` | `guess` | `CG-D01-C` |
| `W042` | Height-Modulated Top-2 Layer Splatting with Packed `RGBA8` Control Map | `SURVIVE` | `[NEW-LITERATURE]` | `Proven / Safe` | `derived` | `CG-D01-C` |
| `W043` | Atmospheric-Optics Toksvig Macro-Roughness & Distant Albedo Energy Conservation | `SURVIVE` | `[NEW-CROSS-DOMAIN]` | `Proven / Safe` | `derived` | `None` |
| `W044` | Distance-Gated 4-Step Secant Parallax Occlusion Mapping (`0–12 m`) for `5 cm` Ground Relief | `SURVIVE` | `[NEW-LITERATURE]` | `Proven / Safe` | `derived` | `None` |
| `W045` | Text-Authored Hierarchical World Recipe (`*.world.ron`) & Deterministic Tile-Pyramid Compiler | `SURVIVE` | `[NEW-ARCHITECTURE]` | `Proven / Safe` | `derived` | `None` |
| `W046` | Multi-Observer Ring-Buffer Tile Residency Manager (`256 MiB` UMA Hard Cap) | `SURVIVE` | `[NEW-ARCHITECTURE]` | `Proven / Safe` | `derived` | `None` |
| `W047` | Zero-Allocation 4-Way Direct-Mapped `HeightQueryCache` for `eng-physics` & `eng-env` | `SURVIVE` | `[NEW-ARCHITECTURE]` | `Proven / Safe` | `derived` | `None` |
| `W048` | Coarse CPU Horizon-Envelope Occlusion Buffer (`128×64` Conservative `min_y` Floor Boxes) | `SALVAGE` | `[NEW-CROSS-DOMAIN]` | `Proven / Safe` | `derived` | `None` |
| `W049` | Unified Deterministic `world_surface_at(DVec3) -> SurfaceMaterialId` Query Bus | `SURVIVE` | `[NEW-ARCHITECTURE]` | `Proven / Safe` | `derived` | `None` |
| `W050` | Automated `xtask terrain-verify` Continuity, Watertightness & Slope-Budget CI Gate | `SURVIVE` | `[NEW-ARCHITECTURE]` | `Proven / Safe` | `derived` | `None` |

---

## Canonical Blueprints (`W001–W050`)

### W001 — Observer-Agnostic CDLOD Quadtree with Continuous Vertex Morphing & `f64` Node Origins
- **Source Candidate:** `D01-01` · **Critic Verdict:** `SALVAGE` (merged: fixed `180` instance count typo; split evidence into `derived` for triangle/buffer math and `guess` with 1-day M1 Pro bench for vertex shader ms)
- **Provenance:** `[PRIOR-EVOLVED]` (evolves `F23` & `E284` with multi-observer selection, `f64` node-relative rebase, and Apple7 TBDR skirtless morphing) · **Confidence:** `Proven / Safe` · **Target Crates:** `eng-terrain` (new sim-agnostic quadtree), `eng-bevy/src/terrain/` · **Competing Group:** `CG-D01-A: Terrain LOD Geometry` (peers: `W002`, `W003`, `W004`)
- **Four-Customer Fit:** Siege (sharp `0.25 m` hill/fort crests), Flight (`50 km` continuous horizon), Road (smooth hillside grading), Sailing (multi-island archipelagos).
- **Mechanism:** Static `N×N` (`32×32` quad) unit grid instanced across visible quadtree nodes (`10` LODs from `8 m` to `4096 m` node width). Node selection takes `min_distance` over all registered `ObserverAnchor`s (and optionally `W005`'s anisotropic screen-space error metric). Each instance uploads `origin_rel = (node_origin_f64 - render_origin_f64).as_vec3()`, `scale`, and `morph_range`; WGSL vertex shader smoothly morphs odd vertices to parent midpoints over `[0.65, 1.0]` of the LOD transition radius, eliminating T-junction cracks without skirt overdraw.
- **Cost & Evidence:** `derived` + `guess` — `derived`: `~180` visible nodes × `32×32×2` tris = `368,640` tris (`180` instances in `1` indirect draw); instance buffer `180 × 32 B = 5.76 KB`; `0.00 ms` when terrain absent. `guess`: vertex shader `< 0.35 ms` on M1 Pro (16 cores). **1-day falsification test:** Benchmark `180` instanced `32×32`-quad height-displaced grids in a standalone `wgpu 30` vertex pass on M1 Pro and measure vertex/tiler ms.
- **ADR-010 & Guardrails:** Quadtree traversal is pure render-side read of immutable DEM; multi-observer via `ObserverAnchor` list; zero sim state; zero game words.

### W002 — Toroidal GPU Geometry Clipmaps with Incremental L-Strip Updates & `16×16` Sub-Tile Hi-Z Culling
- **Source Candidate:** `D01-02` · **Critic Verdict:** `SALVAGE` (merged: corrected L-strip texel count at `300 m/s` to `~5,120` at L0 / `~10,240` total; documented `N × 2.62 MB` multi-observer VRAM scaling)
- **Provenance:** `[NEW-LITERATURE]` (Losasso & Hoppe 2004; modernized with 2021–2024 compute L-strip upload and sub-block Hi-Z culling) · **Confidence:** `Proven / Safe` · **Target Crates:** `eng-bevy/src/terrain/` · **Competing Group:** `CG-D01-A: Terrain LOD Geometry` (peers: `W001`, `W003`, `W004`)
- **Four-Customer Fit:** Flight (`50 km` uniform screen-space density at high speed), Road (predictable fixed VRAM footprint), Siege & Sailing (zero quadtree traversal spikes).
- **Mechanism:** `10` concentric `255×255` vertex rings (`0.25 m` finest spacing → `65.5 km` extent) backed by toroidal `R16Unorm` height/normal texture arrays. When an observer moves by ≥1 grid cell at level `L`, a compute shader updates only the newly exposed L-shaped row/column strip from resident CPU/GPU DEM tiles. Each ring is partitioned into `16×16`-quad blocks frustum- and Hi-Z-culled into a single `multi_draw_indexed_indirect` buffer to prevent Apple7 TBDR vertex waste.
- **Cost & Evidence:** `derived` — `10` rings × `256×256` × (`2 B` height + `2 B` oct-normal) = `2.62 MB` VRAM per active viewport (`N` active `ObserverAnchor` viewports require `N × 2.62 MB`, bounded by `W046`); `~30%` blocks survive frustum/Hi-Z → `~380k` tris/frame; at `300 m/s` (`60 fps` = `5.0 m/frame` = `20` cells at L0 `0.25 m` spacing), L-strip update touches `20 × 256 = 5,120` texels at L0 (`~10,240` texels across all `10` rings, `< 0.05 ms` compute).
- **ADR-010 & Guardrails:** Render-only clipmap pyramid; supports multiple viewports by allocating one clipmap state per active `ObserverAnchor` within `W046`'s UMA budget; deterministic from DEM; zero game words.

### W003 — GPU Concurrent Binary Trees (CBT) Longest-Edge Bisection (LEB) Terrain
- **Source Candidate:** `D01-03` · **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (Dupuy 2020 *Concurrent Binary Trees*, HPG 2020; Dupuy & Benyoub 2023) · **Confidence:** `Big Swing (Experimental)` · **Target Crates:** `eng-bevy/src/terrain/` · **Competing Group:** `CG-D01-A: Terrain LOD Geometry` (peers: `W001`, `W002`, `W004`)
- **Four-Customer Fit:** Flight (arbitrary mountain-ridge concentration across `50 km`), Siege (ultra-dense cliff/fort silhouettes), Road & Sailing (crisp shorelines/cuttings).
- **Mechanism:** Encodes an adaptive right-triangulated irregular network as a compact GPU bitfield sum-tree (`CBT`) of depth `24` (`2²⁴` max implicit triangles, `4 MB` bitfield). A compute pass evaluates screen-space geometric error per active leaf triangle, splitting or merging via Longest-Edge Bisection (`LEB`) with guaranteed watertight compatibility (zero cracks, zero skirts). A second compute pass compacts active leaf indices into an indirect draw of `100%` screen-space-equal triangles.
- **Cost & Evidence:** `guess` — `4 MB` bitfield (`2²⁴` leaves + sum-tree); expected `0.4–0.9 ms` GPU total for `~200k` adaptive triangles on M1 Pro (paper reports `0.3 ms` on RTX 2080, but Apple7 TBDR atomic sum-reduction throughput differs). **1-day falsification test:** Implement depth-20 CBT sum-tree + LEB compute shader in a standalone `wgpu 30` bench on M1 Pro and measure split/merge + reduction ms.
- **ADR-010 & Guardrails:** Render-only mesh refinement; purely deterministic given `ObserverAnchor` poses and DEM; zero simulation coupling; zero game words.

### W004 — Sparse Virtual Heightfield Meshlets (`64`-Triangle Compute Clusters with Error-Metric LOD)
- **Source Candidate:** `D01-04` · **Critic Verdict:** `SALVAGE` (merged: fixed pyramid tile-resolution math to `512` resident `64×64`-quad pyramid tiles × `128` meshlets/tile = `65,536` descriptors)
- **Provenance:** `[NEW-ARCHITECTURE]` · **Confidence:** `Strong Bet` · **Target Crates:** `eng-terrain`, `eng-bevy/src/terrain/` · **Competing Group:** `CG-D01-A: Terrain LOD Geometry` (peers: `W001`, `W002`, `W003`)
- **Four-Customer Fit:** All four customers — unifies terrain triangles with the `E296` compute-meshlet pipeline used for cliffs, rocks, and buildings.
- **Mechanism:** Divides each pyramid tile (fixed `64×64` quads per tile at every LOD level = `8,192` tris/tile = `128` meshlets/tile) into a hierarchy of `64`-triangle (`8×4` quad) meshlets. Each meshlet stores `(center_local_f32, radius, min_y, max_y, geom_error, parent_error)` in `32 B`. A compute pass selects the exact cut where `projected_error(child) < 1.0 px <= projected_error(parent)`, performs frustum + cone + Hi-Z culling, and emits a front-to-back sorted indirect draw list for Apple7 HSR. Border edges snap to parent-level vertices via a 4-bit neighbor-LOD edge mask.
- **Cost & Evidence:** `derived` — `512` resident pyramid tiles across a `50 km` hierarchy × `128` meshlets/tile = `65,536` (`~65k`) candidate meshlet descriptors × `32 B` = `2.08 MB` SSBO; compute cull over `65,536` descriptors takes `~0.15 ms` on M1 Pro (`~450M` threads/s).
- **ADR-010 & Guardrails:** Immutable cooked meshlet hierarchy; deterministic cut per `ObserverAnchor`; `0.00 ms` when no terrain tiles loaded; zero game words.

### W005 — Anisotropic Screen-Space Error Metric (Curvature × Horizon Silhouette) for Terrain LOD
- **Source Candidate:** `D01-05` · **Critic Verdict:** `SALVAGE` (merged: fixed dimensional units of `e_s` to metres via `Δx²`; removed from `CG-D01-A` as an orthogonal metric; tagged `35–55%` triangle cut as `guess` with 1-day test)
- **Provenance:** `[NEW-LITERATURE]` (Lindstrom/Pascucci anisotropic error extensions; 2019–2023 silhouette-preserving terrain LOD) · **Confidence:** `Proven / Safe` · **Target Crates:** `eng-terrain`, `tools/cooker/` · **Competing Group:** `None` (orthogonal metric usable by `W001`, `W003`, `W004`)
- **Four-Customer Fit:** Flight & Sailing (`50 km` distant peaks and sea-cliffs stay razor-sharp without subdividing flat plains/seabeds), Siege (ridge-crest trenches), Road (steep embankments).
- **Mechanism:** During DEM pyramid cook, each node computes both vertical max-error `e_v` (in metres) and dimensionally consistent horizontal ridge/cliff silhouette error `e_s = Δx² · max(|∇²h| · ||∇h||)` (in metres, equivalent to max horizontal silhouette chord error). Runtime LOD selection evaluates `screen_err = (e_v * |cos(view_pitch)| + 4.0 * e_s * |sin(view_pitch)|) * proj_scale / dist` (vertical error `e_v` projects maximally when looking level at `pitch = 0`; horizontal silhouette error `e_s` dominates from steeper aerial views). Flat valley floors collapse to coarse quads while steep cliff crests and distant mountain skylines retain silhouette detail.
- **Cost & Evidence:** `derived` + `guess` — `derived`: adds `2 B` (`f16` `e_s`) per quadtree node (`32k × 2 B = 64 KB`) and `6` ALU ops per node during cull (`< 0.01 ms`). `guess`: cuts flat-terrain triangle count by `35–55%` at equal silhouette PSNR. **1-day falsification test:** Compare triangle counts and horizon-silhouette PSNR on a `50 km` mountain+plain DEM using `W005` anisotropic error vs isotropic `e_v`.
- **ADR-010 & Guardrails:** Deterministic offline error metric; pure render LOD heuristic; multi-observer via max `screen_err` across active `ObserverAnchor`s; zero game words.

### W006 — Cartographic Visvalingam-Whyatt Horizon-Ridge Skeletal Pre-Extraction
- **Source Candidate:** `D01-06` · **Critic Verdict:** `SALVAGE` (merged: fixed VRAM math to `448 KB`; replaced alpha depth-fade with opaque reversed-Z skirted handoff ring at `8 km` to preserve TBDR HSR)
- **Provenance:** `[NEW-CROSS-DOMAIN]` (cartography & topographic generalization — Visvalingam & Whyatt 1993, modern 3D skyline simplification) · **Confidence:** `Proven / Safe` · **Target Crates:** `tools/cooker/`, `eng-terrain` · **Competing Group:** `None`
- **Four-Customer Fit:** Flight (`50 km` mountain ranges never sink below horizon), Sailing (distant island silhouettes recognizable from `30 km`), Siege & Road (far backdrop ridges).
- **Mechanism:** At cook time, runs a 3D effective-area Visvalingam-Whyatt decimation on the `50 km × 50 km` macro DEM constrained to preserve all local prominence peaks (`prominence > 15 m`) and ridgeline drainage divides. Emits a single static `≤ 32k`-triangle `horizon_skeleton.mesh` rendered beyond the finest `8 km` terrain ring via an opaque reversed-Z skirted handoff ring at `8 km` (zero alpha transparency, preserving Apple7 TBDR HSR).
- **Cost & Evidence:** `derived` — `32k` tris ≈ `16k` vertices × `16 B` compact vertex (`E266`) (`256 KB`) + `96k` `u16` indices (`192 KB`) = `448 KB` VRAM, `1` opaque draw call, `< 0.05 ms` GPU on M1 Pro; eliminates `90%+` of distant terrain memory beyond `8 km`.
- **ADR-010 & Guardrails:** Static cooked asset; deterministic from `.world.ron`; zero transparency / HSR break; zero sim state; zero game words.

### W007 — Remote-Sensing LERC / Integer Haar-Lifting Bounded-Error DEM Tile Compression
- **Source Candidate:** `D01-07` · **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (remote sensing & GIS — Esri LERC2 + JPEG2000 5/3 integer lifting wavelet transform) · **Confidence:** `Proven / Safe` · **Target Crates:** `eng-terrain`, `tools/cooker/` · **Competing Group:** `None`
- **Four-Customer Fit:** All four customers — shrinks `50 km × 50 km` `1 m` DEMs (`5 GB` raw `u16`) to `< 1.1 GB` on disk and fast streaming over NVMe.
- **Mechanism:** Partitions each `256×256` height tile into `16×16` blocks. Applies reversible 2D 5/3 integer lifting (predict/update with bit-shifts, zero `f32` rounding drift) followed by bit-plane truncation bounded to `max_err = 0.01 m` (`CLOSEST` in `ground.rs:24`) and Zstd-free fast bit-packing. Decompresses directly into `Vec<f32>` for `HeightGround` or `R16Unorm` GPU staging buffers on worker threads.
- **Cost & Evidence:** `derived` — smooth terrain compresses `4–6×` (`2.5–4.0 bits/sample` vs `16 bits/sample`, shrinking `50 km × 50 km` `1 m` `u16` DEM from `5.0 GB` to `~0.8–1.25 GB`); `256×256` tile decode = `65,536 × 8` integer ops ≈ `0.12 ms` on 1 M1 P-core (`~4.5 Gops/s`).
- **ADR-010 & Guardrails:** Integer-only lifting guarantees bit-identical cross-platform decompression for deterministic physics `HeightGround`; zero game words.

### W008 — Deterministic `256 m` Multi-Tile `HeightGround` Mosaic with Halo Border Sharing
- **Source Candidate:** `D01-08` · **Critic Verdict:** `SALVAGE` (merged: corrected Jolt `HeightFieldShape` RAM to `~4.3 MB` and required dropping `6.6 MB` staging `Vec<f32>` post-build; tagged `~0.8 ms` Jolt build time as `guess` with 1-day bench)
- **Provenance:** `[PRIOR-EVOLVED]` (evolves `F26` & `E461` to directly remove `ground.rs:22` `REACH = 1950 m` `3.9 km` hard wall with exact seam physics) · **Confidence:** `Proven / Safe` · **Target Crates:** `eng-physics`, `eng-terrain` · **Competing Group:** `None`
- **Four-Customer Fit:** Road (`50 km` highways), Flight (runways & crash terrain anywhere in `50 km`), Siege (large valleys), Sailing (multi-island seas).
- **Mechanism:** Replaces single-body `HeightGround` with a `TerrainMosaic` managing `257×257` `1.0 m`-spacing tiles (`half = 128.0 m << REACH = 1950.0 m`). Adjacent tiles share identical border crossing heights (`tile(x,z).col(256) == tile(x+1,z).col(0)`) so Jolt's triangle diagonals (`ground.rs:6`) meet with `0.0 mm` cracks. Tiles are inserted/removed in deterministic `BTreeMap<(i32, i32), BodyId>` order around `ObserverAnchor`s. `eng-physics` drops the temporary `Vec<f32>` staging buffer (`6.6 MB` for 25 tiles) immediately after `HeightGround::build()` (retaining only a `u16` quantized copy for `W047`), and static tile shapes are omitted from `World::save` and re-supplied via the existing checksum callback (`save.rs:324-333`).
- **Cost & Evidence:** `derived` + `guess` — `derived`: `5×5` active physics mosaic (`1.28 km × 1.28 km`) = `25` tiles × `257² × 2 B` (`bits_per_sample(16)`) = `3.30 MB` raw samples → `~4.3 MB` RAM including Jolt block min/max + active-edge headers (after dropping `6.6 MB` staging `Vec<f32>`). `guess`: Jolt `HeightGround::build()` takes `~0.8 ms` off-thread per tile, body attach `< 0.05 ms` on sim tick. **1-day falsification test:** Benchmark `HeightGround::build()` on `257×257` tiles in `eng-physics` on M1 Pro and measure heap footprint + build ms.
- **ADR-010 & Guardrails:** Deterministic `BTreeMap` order; multi-observer union of `5×5` footprints; compatible with `World::save` checksum callback; zero game words.

### W009 — Dual-Resolution Physics/Render Heightfield Envelope (`±2 mm` Vertical Clamp)
- **Source Candidate:** `D01-09` · **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]` · **Confidence:** `Proven / Safe` · **Target Crates:** `eng-terrain`, `tools/cooker/` · **Competing Group:** `None`
- **Four-Customer Fit:** Road (tires never sink into or float above `0.125 m` visual gravel), Siege (boots & siege-wheels match ground), Flight (landing gear contact), Sailing (beached hulls).
- **Mechanism:** Physics `HeightGround` runs at `1.0 m` spacing (`0.25 m` on authored road/pad strips), while render heightfields run at `0.25 m` (plus `0.125 m` micro-detail). During cook, visual sub-cell heights are clamped to `±2 mm` of the physics bilinear triangle plane on navigable slopes (`< 35°`) and unconstrained on impassable cliffs (`> 55°`), guaranteeing visual/physical contact parity without quadrupling Jolt memory.
- **Cost & Evidence:** `derived` — avoids `16×` Jolt `HeightFieldShape` memory blowup (`~68 MB` vs `~4.3 MB` for `5×5` mosaic) with `0.00 ms` runtime cost (baked at cook time).
- **ADR-010 & Guardrails:** Pure cook-time constraint; deterministic; zero sim impact; zero game words.

### W010 — Unified `WorldFrame` Epoch & Translation-Only `eng-physics` Rebase Bridge
- **Source Candidate:** `D01-11` · **Critic Verdict:** `SALVAGE` (merged: added pre-rebase assertion of zero detached bodies per `rebase.rs:122-123` and shifting of `eng-physics` cached `targets` & `contacts` per `save.rs:313, 316`)
- **Provenance:** `[NEW-ARCHITECTURE]` · **Confidence:** `Proven / Safe` · **Target Crates:** `eng-physics`, `eng-sim` · **Competing Group:** `None`
- **Four-Customer Fit:** Flight (`50 km+` sorties without `f32` broadphase/shape drift), Sailing (open-sea voyages), Road (long highway drives), Siege (huge campaigns).
- **Mechanism:** Exposes `World::rebase_translation(&mut self, delta: DVec3)` in `eng-physics` wrapping `oxijolt::PhysicsWorld::rebase` (`rebase.rs:142`) with `Quat::IDENTITY`. Asserts zero detached bodies (`rebase.rs:122-123`), collects all `BodyId`s in canonical sorted key order (avoiding Trap #1), forbids rotation (eliminating Traps #2 `RestrictedDofs`, #4 unrotated forces, and #5 `refresh_character_contacts`), shifts `eng-physics`'s internal cached `targets` (kinematic poses, `save.rs:313`) and `contacts` world points (`save.rs:316`) by `delta`, increments `WorldFrame { origin: DVec3, epoch: u64 }`, and runs strictly between fixed steps before force application.
- **Cost & Evidence:** `derived` — for `2,000` bodies, collecting + sorting IDs + shifting `RVec3` positions, `targets`, and `contacts` takes `~0.18 ms` once every `1000 m` (`ORIGIN_STEP`) of travel (`< 0.0005 ms` amortized at `60 fps`).
- **ADR-010 & Guardrails:** Fixed-step boundary only; deterministic `BTreeMap` body ordering; zero woken sleeping bodies (`rebase.rs:132`); zero game words.

### W011 — Save-Safe Rebase-Invariant Snapshot Normalization
- **Source Candidate:** `D01-12` · **Critic Verdict:** `SALVAGE` (merged: fixed `World::load` bug so static shapes stay body-local without `-frame_origin` offsetting, preserving `save.rs:328` `ground_checksum`)
- **Provenance:** `[NEW-ARCHITECTURE]` · **Confidence:** `Proven / Safe` · **Target Crates:** `eng-physics/src/save.rs`, `eng-physics/src/exact.rs` · **Competing Group:** `None`
- **Four-Customer Fit:** All four customers — directly cures `vendor/oxijolt/src/world/rebase.rs:225-227` Trap #3 where `note_structure_change()` invalidates prior `save_state` snapshots.
- **Mechanism:** Extends `eng-physics`'s RON save header (`save.rs:477`) with `frame_origin: DVec3` and `rebase_epoch: u64`. During `World::save`, `SavedBody.desc.pose` values inside Jolt are saved as-is in the current local frame alongside `frame_origin` and `rebase_epoch`. During `World::load`, the world restores `world.frame_origin` and `world.rebase_epoch` directly, while the static-shape callback `ground(body.id)` (`save.rs:324-333`) continues returning **body-local** `Shape` instances untouched (never offset by `-frame_origin`, so `shape::ground_checksum(&body.desc) == Some(sum)` matches bit-for-bit with zero double-offset and zero post-load rebase).
- **Cost & Evidence:** `derived` — adds `32 B` (`DVec3` + `u64`) to RON save header; `0.00 ms` per-tick overhead; `0` extra `oxijolt` patches required.
- **ADR-010 & Guardrails:** Fully deterministic save/load & replay parity across arbitrary rebases; strict `ADR-012` zero-patch compliance; zero game words.

### W012 — Multi-Observer Sector-Anchor Rebase Policy (`ADR-010` Hysteresis)
- **Source Candidate:** `D01-13` · **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]` · **Confidence:** `Proven / Safe` · **Target Crates:** `eng-sim`, `eng-bevy/src/scene.rs` · **Competing Group:** `None`
- **Four-Customer Fit:** All four customers — replaces single-camera `Eye` origin snapping (`scene.rs:103`) with a multi-observer policy supporting split-screen, AI commanders, and headless replays.
- **Mechanism:** Computes the physics rebase anchor as the quantized centroid of active `ObserverAnchor`s snapped to `ORIGIN_STEP = 1000.0 m` with a `250.0 m` hysteresis deadband (only rebases when `|centroid - origin| > 1250.0 m`). Separately, each render viewport maintains its own `RenderOrigin(DVec3)` snapped to `1000.0 m` around its own camera, translating physics `DVec3` poses via `(body_local + physics_origin) - render_origin` in `f64` before casting to `Vec3`.
- **Cost & Evidence:** `derived` — `~20` `f64` ops/tick (`< 0.001 ms`); prevents rebase ping-pong when an observer orbits near a `1000 m` boundary.
- **ADR-010 & Guardrails:** Eliminates single-camera/single-player assumption (`ADR-010`); deterministic fixed-step rebase decision; zero game words.

### W013 — Camera-Relative `f64` Transform Extraction (`RTE`) for `5 cm`-to-`50 km` Jitter-Free Rendering
- **Source Candidate:** `D01-14` · **Critic Verdict:** `SALVAGE` (merged: added Bevy `0.20.1` `PreviousGlobalTransform` compensation for TAA/motion vectors + pairing with `W014`; fixed baseline jitter claim from `~3 mm` to `~60 µm`)
- **Provenance:** `[NEW-LITERATURE]` (Cozzi & Ring 2011 *3D Engine Design for Virtual Globes*; 2020–2024 RTE GPU pipelines) · **Confidence:** `Proven / Safe` · **Target Crates:** `eng-bevy/src/scene.rs` · **Competing Group:** `None`
- **Four-Customer Fit:** Flight (`5 cm` cockpit instruments at `50 km` altitude), Sailing (rigging ropes at `100 km` from port), Road (dashboard/mirrors), Siege (arrowheads).
- **Mechanism:** Existing `ORIGIN_STEP = 1000 m` (`scene.rs:105`) caps `f32` position ULP to `~60 µm`, but view-matrix subtraction `M_view * M_model` still introduces cancellation jitter on `5 cm` near-camera parts. Computes `translation_rel = (entity_world_f64 - eye_world_f64).as_vec3()` on CPU during `SceneSet::Draw` and sets the GPU camera translation to `Vec3::ZERO`. Because zeroing camera translation every frame shifts every entity's `Transform` by `-Δeye`, compensates `PreviousGlobalTransform` by `-Δeye` in Bevy `0.20.1` so TAA and motion vectors never streak, and pairs with `W014` for shadow stability. World-space shaders reconstruct periodic phases via `W016`.
- **Cost & Evidence:** `derived` — `3` `f64` subtractions per visible entity (`2,000` entities × `3` ops ≈ `0.005 ms` on M1 P-core); zero GPU overhead; reduces near-camera vertex jitter from `~60 µm` + view-matrix cancellation to `< 0.001 mm`.
- **ADR-010 & Guardrails:** Pure render extraction; per-camera `Eye` compatible with multi-viewport; deterministic; zero game words.

### W014 — `i64` Light-Space Texel-Snapped Shadow Cascades Across `ORIGIN_STEP` Rebases
- **Source Candidate:** `D01-15` · **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]` · **Confidence:** `Proven / Safe` · **Target Crates:** `eng-bevy/src/scene.rs`, `eng-bevy/src/lighting/` · **Competing Group:** `None`
- **Four-Customer Fit:** All four customers — eliminates the 1-frame shadow swimming/popping when `Origin` steps by `1000 m` during Flight, Road, or Sailing movement.
- **Mechanism:** Quantizes each CSM cascade's light-space center in canonical `f64` world space using `texel_idx = (light_proj_f64 / texel_world_size).floor() as i64`, then computes the snapped cascade center relative to `RenderOrigin` in `f64` before casting to `f32`. Because `ORIGIN_STEP` is subtracted *after* `i64` texel snapping, shadow texels remain locked to exact world coordinates across every `1000 m` rebase boundary.
- **Cost & Evidence:** `derived` — `4` cascades × `12` `f64` ops = `< 0.001 ms` CPU, `0.00 ms` GPU; zero increase over Job 101's `10.5 ms` shadow baseline.
- **ADR-010 & Guardrails:** Deterministic light-space quantization; per-viewport; zero game words.

### W015 — Rebase-Synchronized `eng-audio` `f64` Listener/Source Delta & Raycast Frame Adapter
- **Source Candidate:** `D01-16` · **Critic Verdict:** `SALVAGE` (merged: moved `WorldFrame.origin` subtraction inside `eng-physics::World::cast_ray` so `eng-audio::space::Physical` and all callers stay rebase-safe without leaking `WorldFrame`)
- **Provenance:** `[NEW-ARCHITECTURE]` · **Confidence:** `Proven / Safe` · **Target Crates:** `eng-audio/src/player.rs`, `eng-audio/src/space.rs`, `eng-physics` · **Competing Group:** `None`
- **Four-Customer Fit:** All four customers — keeps spatial audio panning, distance rolloff, and `Space::Physical` 5-ray occlusion exact across `50 km` worlds and physics rebases.
- **Mechanism:** Stores `Playing.position` (`player.rs:42`) and `Listener.position` in canonical `DVec3` world coordinates; panning/distance attenuation computes `delta = source_world - listener_world` directly in `f64` (immune to rebases). Inside `eng-physics::World::cast_ray`, subtracts `WorldFrame.origin` in `f64` so `PhysicsApi::cast_ray` always accepts canonical world `DVec3` endpoints — making `Space::Physical`'s 5 bypass + 5 roof rays (`space.rs:7-75`) and every future raycast caller automatically rebase-safe without leaking `WorldFrame` into `eng-audio`.
- **Cost & Evidence:** `derived` — `2` `DVec3` subtractions per active voice (`64` voices × `6` ops = `< 0.001 ms`); `0 B` extra memory per voice.
- **ADR-010 & Guardrails:** Fixed-step `60 Hz` audio tick; supports multiple `ListenerId`s (`ADR-010`); clean crate boundary; deterministic WAV output via `Player::record`; zero game words.

### W016 — Double-Single (`ds64`) & CPU Pre-Reduced World-Origin Shader Uniform for Drift-Free Procedural Strata & Noise
- **Source Candidate:** `D01-17` · **Critic Verdict:** `SALVAGE` (merged: fixed `f32` `origin_hi % P` precision loss on non-power-of-two periods at `> 100 km` by pre-reducing `origin_f64.rem_euclid(P)` on CPU in `f64` or using full Dekker `ds64`)
- **Provenance:** `[NEW-CROSS-DOMAIN]` (numerical analysis / astronomical ephemeris — Dekker/Knuth `TwoSum` emulated `f64` in `f32` shaders) · **Confidence:** `Proven / Safe` · **Target Crates:** `eng-bevy/src/terrain/`, `eng-bevy/src/surface/` · **Competing Group:** `None`
- **Four-Customer Fit:** Flight & Sailing (`50 km–500 km` worlds where procedural rock strata, ocean waves, and terrain detail UVs must never jump on origin rebase).
- **Mechanism:** Splits `RenderOrigin` (`DVec3`) into `origin_hi = origin.as_vec3()` and `origin_lo = (origin - origin_hi.as_dvec3()).as_vec3()` in a uniform buffer, and for known non-power-of-two periodic shader parameters `P` (such as the full `16`-band `P_lut = 17.6 m` strata-palette repeat in `W019`, NOT single-bed `1.1 m`, plus `2π/|k|` for folds) pre-reduces `origin_mod_p = origin_f64.rem_euclid(P) as f32` on CPU in `f64` (avoiding `f32` modulo precision loss in `origin_hi % P` beyond `100 km`). Shaders with arbitrary periods use full Dekker `TwoSum`/`ds64` modular reduction, eliminating `1000 m` rebase UV pops and noise pixelation.
- **Cost & Evidence:** `derived` — `24–48 B` uniform data, `~8` WGSL ALU ops per vertex/fragment (`< 0.01 ms` on M1 Pro); zero texture fetches.
- **ADR-010 & Guardrails:** Deterministic pure shader math; Naga `30.0.2` WGSL→MSL/HLSL safe (no `f64` shader extension needed); zero game words.

### W017 — Velocity-Aligned `HeightGround` Tile Prefetch & Sub-Step Seam Guard for High-Speed Bodies
- **Source Candidate:** `D01-18` · **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]` · **Confidence:** `Proven / Safe` · **Target Crates:** `eng-physics`, `eng-terrain` · **Competing Group:** `None`
- **Four-Customer Fit:** Flight (`300 m/s` aircraft crossing `256 m` terrain tiles at `5 m/tick`), Road (`80 m/s` vehicles), Siege (ballistic projectiles), Sailing (fast vessels).
- **Mechanism:** Computes each dynamic body's swept AABB over `1.0 s` (`60` ticks) of current velocity (`pos + vel * 1.0`) and registers it as a deterministic prefetch footprint on `TerrainMosaic` (`W008`). Guarantees all `HeightGround` tiles intersecting a body's next `1 s` trajectory are resident in Jolt before contact, preventing high-speed bodies from falling through unloaded tile borders.
- **Cost & Evidence:** `derived` — `300 m/s × 1 s = 300 m` → touches at most `2×2` extra `256 m` tiles (`~0.68 MB` Jolt RAM); prefetch check over `64` fast bodies takes `< 0.005 ms`/tick.
- **ADR-010 & Guardrails:** Fixed-step deterministic prefetch set; multi-observer/multi-body agnostic; saveable; zero game words.

### W018 — Multi-Distance `Shifted<S>` Precision Regression Gate (`0 m`, `1 km`, `50 km`, `5,000 km`)
- **Source Candidate:** `D01-19` · **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]` · **Confidence:** `Proven / Safe` · **Target Crates:** `xtask/`, `crates/eng-sim/` · **Competing Group:** `None`
- **Four-Customer Fit:** All four customers — proves `5 cm` to `50 km` precision stays bit-stable across physics, rendering, shadows, and audio.
- **Mechanism:** Extends `xtask shot --shift` into a CI-runnable invariance suite that runs identical fixed-step scenarios (rolling wheel, stacked blocks, cliff raycast, directional shadow edge, spatial audio recording) at world offsets `(0,0,0)`, `(1e3, 0, 1e3)`, `(5e4, 0, 5e4)`, and `(5e6, 0, 5e6)` (within `oxijolt` `MAX_POSITION = 1e7`). Asserts physics final pose drift `< 1e-6 m`, rendered image SSIM `> 0.999`, and audio WAV RMS diff `< -90 dBFS`.
- **Cost & Evidence:** `derived` — `4` short headless runs × `120` ticks ≈ `2.5 s` total CPU time in CI; `0.00 ms` runtime overhead.
- **ADR-010 & Guardrails:** Enforces `AGENTS.md` Rule 5 & 6 (automated evidence gate, never weakened); deterministic on Linux Lavapipe; zero game words.

### W019 — Parametric 3D Strata-Lattice, Geological Dip/Strike Field & 1D Strata-Palette LUT Across Terrain & Modular Cliffs
- **Source Candidate:** `D01-21` (absorbs `D01-57` 1D LUT detail per Critic C01) · **Critic Verdict:** `SURVIVE`
- **Provenance:** `[PRIOR-EVOLVED]` (evolves `F30` & PR #153 `cliffgen`'s flat `1.1 m` horizontal strata lattice into a spatially varying 3D folded bedding field with 1D geological palette LUT) · **Confidence:** `Proven / Safe` · **Target Crates:** `eng-terrain`, `eng-bevy/src/terrain/`, `tools/cooker/` · **Competing Group:** `None`
- **Four-Customer Fit:** Sailing (tilted coastal chalk/shale cliffs), Flight (folded mountain ranges visible from air), Siege (quarry/fort hill rock beds), Road (highway rock cuttings).
- **Mechanism:** Defines a compact `f64` analytical scalar field `strata_phase(x, y, z) = (y + fold_amp * sin(k · xz) + dip_vec · xz) / 1.1` parameterized in `.world.ron`. Both modular cliff assets (PR #153 `cliffgen` LODs) and steep terrain/road-cutting shaders evaluate this exact function (via CPU pre-reduced `W016` uniforms reduced modulo the full `17.6 m` LUT period so bands never jump on origin shifts) and index a `256×1` `RGBA8` geological strata-palette LUT (encoding band color, roughness, and ledge hardness per geological region) by `fract(strata_phase / 16.0)`, ensuring bedding ledges, color bands, and overhang steps flow continuously across modular cliff seams and heightfield transitions.
- **Cost & Evidence:** `derived` — `10` WGSL ALU ops + `1` L1-cached LUT fetch per cliff/terrain fragment (`< 0.025 ms` on M1 Pro); `64 B` uniform buffer + `16` geological regions × `256×1×4 B` = `16 KB` VRAM.
- **ADR-010 & Guardrails:** Pure deterministic function of world position + `.world.ron` seed/palette; zero game words.

### W020 — Geomechanical Mohr-Coulomb Talus & Scree Apron Equilibrium Baker
- **Source Candidate:** `D01-22` · **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (geomechanics / soil mechanics — Mohr-Coulomb angle of repose $\phi \in [32^\circ, 38^\circ]$) · **Confidence:** `Proven / Safe` · **Target Crates:** `tools/cooker/`, `eng-terrain` · **Competing Group:** `None`
- **Four-Customer Fit:** Siege (passable scree slopes below impassable fort cliffs), Road (natural rockfall aprons beside highway cuts), Sailing (boulder-strewn cliff bases), Flight (realistic mountain foothills).
- **Mechanism:** During DEM compilation, identifies cliff faces (`slope > 55°`) and runs a fast-sweeping Eikonal talus deposition solver (`|\nabla h| = \tan\phi`, with rock-type $\phi$ from `.world.ron`) downslope from every cliff base, accumulating scree thickness `talus_depth(x, z)`. Bakes `talus_depth` into the terrain material mask and raises heightfield aprons so modular cliffs sit organically embedded in debris cones rather than poking out of flat ground.
- **Cost & Evidence:** `derived` — 4-sweep fast-sweeping method on a `4096×4096` DEM (`16.7M` cells × `4` sweeps × `6` ops) = `~0.18 s` offline cook time; `0.00 ms` runtime cost.
- **ADR-010 & Guardrails:** Deterministic offline baker; outputs standard `HeightGround` + `RGBA8` mask; zero game words.

### W021 — Tectonic Uplift + Implicit $O(n)$ Stream-Power & Hillslope Diffusion Macro-Terrain Solver
- **Source Candidate:** `D01-24` · **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (Cordonnier et al. SIGGRAPH 2016 *Large Scale Terrain Generation from Tectonic Uplift and Fluvial Erosion*; Braun & Willett 2013) · **Confidence:** `Proven / Safe` · **Target Crates:** `tools/cooker/`, `eng-terrain` · **Competing Group:** `None`
- **Four-Customer Fit:** Flight (`50 km × 50 km` coherent river basins & mountain chains), Sailing (eroded volcanic/continental islands), Siege & Road (natural valleys & mountain passes).
- **Mechanism:** Extends PR #153's Braun-Willett $O(n)$ implicit stream-power solver from small `cliffgen` patches to full `50 km` worlds by coupling an authorable uplift map $U(x, z)$ (`.world.ron` fault lines/domes) with implicit fluvial incision ($\partial h/\partial t = U - K A^m |\nabla h|^n$) and nonlinear hillslope creep ($D \nabla^2 h$). Runs `80` implicit iterations in topological donor-receiver order without CFL timestep blowup.
- **Cost & Evidence:** `derived` — `2048×2048` (`25 m/px` over `50 km`) = `4.19M` nodes × `80` iters × `~25` ops ≈ `~2.2 s` on 1 M1 P-core (before upsampling to `1 m` detail tiles); `0.00 ms` runtime.
- **ADR-010 & Guardrails:** Deterministic topological sort with tie-breaking by Morton index; text `.world.ron` inputs; zero game words.

### W022 — Dendritic River-Network Primitive & Sketch-to-DEM Authoring Compiler
- **Source Candidate:** `D01-25` · **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (Génevaux et al. SIGGRAPH 2013; Schott et al. Eurographics 2023 *Large-Scale Terrain Authoring through Interactive Erosion Simulation*) · **Confidence:** `Strong Bet` · **Target Crates:** `tools/cooker/`, `eng-terrain` · **Competing Group:** `None`
- **Four-Customer Fit:** Road (bridges & valley highways along authored rivers), Siege (river crossings & strategic hills), Flight (recognizable landmark watersheds), Sailing (estuaries & river mouths).
- **Mechanism:** Lets designers author a `.world.ron` graph of river splines (elevation, width, meander amplitude) and ridge/plateau constraints. The cooker solves a Poisson/biharmonic elevation constraint from the river network outward, then runs `W021` erosion locked to the authored river channels (`U = 0` on riverbeds) so water always flows monotonically downhill into the ocean with zero accidental closed depressions.
- **Cost & Evidence:** `derived` — multigrid Poisson solve on `2048×2048` (`4.19M` cells, `6` V-cycles) ≈ `~0.9 s` offline cook time; `0.00 ms` runtime.
- **ADR-010 & Guardrails:** Pure `.world.ron` text source (`AGENTS.md` Rule 4); deterministic multigrid order; zero game words.

### W023 — Geomorphological Wave-Cut Notch, Sea-Arch & Sea-Stack Coastal Cliff Sculptor
- **Source Candidate:** `D01-26` · **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (coastal geomorphology — Sunamura 1992 wave-erosion notch mechanics & littoral cliff retreat) · **Confidence:** `Strong Bet` · **Target Crates:** `tools/cooker/` · **Competing Group:** `None`
- **Four-Customer Fit:** Sailing (overhanging sea-cliffs, navigable sea-arches, and offshore sea-stacks), Flight (dramatic coastlines), Siege (coastal fortresses), Road (cliffside coastal highways).
- **Mechanism:** Applies a wave-impact energy field `E_wave(x, z)` (derived from fetch exposure in `.world.ron`) inside a `±3.5 m` tidal band around `y = 0`. Carves concave wave-cut notches into coastal cliff SDFs along weaker bedding planes (`W019`), collapsing overhangs where notch depth exceeds tensile rock strength to isolate freestanding sea-stacks and hollow out sea-arches along vertical joint planes (optionally paired with `D01-23` joint-set cleavage).
- **Cost & Evidence:** `derived` — evaluated only on coastal tiles (`~5%` of `50 km` world = `~250` cliff SDF bricks of `32³` at cook time, `~1.8 s` total); runtime renders as standard static instanced/chunked meshes (`0.00 ms` when inland).
- **ADR-010 & Guardrails:** Deterministic offline cook; outputs static `Shape::Mesh` colliders + LOD meshes; zero game words.

### W024 — Zero-Seam Cliff-to-Terrain Heightfield Skirt Welding & Macro-Normal Transfer
- **Source Candidate:** `D01-27` · **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]` · **Confidence:** `Proven / Safe` · **Target Crates:** `tools/cooker/`, `eng-bevy/src/terrain/` · **Competing Group:** `None`
- **Four-Customer Fit:** All four customers — eliminates the hard polygon intersection line where modular `cliffgen` meshes meet heightfield terrain.
- **Mechanism:** During world assembly cook, every placed modular cliff instance queries the exact bilinear `HeightGround::height(x, z)` along its lower perimeter ring, snapping skirt vertices `2 cm` below the surface and encoding a `blend_weight ∈ [0, 1]` over the lowest `1.5 m` in vertex alpha. The cliff shader blends its normal and albedo toward the sampled terrain normal/material map by `blend_weight`, removing visual seams at zero extra draw calls.
- **Cost & Evidence:** `derived` — `1` extra `vec2` heightfield normal fetch only on pixels with `blend_weight > 0` (`< 4%` of cliff pixels → `< 0.03 ms` on M1 Pro); `0 B` extra vertex stride (reuses PR #153 vertex RGBA alpha).
- **ADR-010 & Guardrails:** Pure visual blending + cook-time vertex snap; physics collider unaffected; zero game words.

### W025 — Topographic Wetness Index (`TWI`), D-Infinity Flow & Solar Insolation Mask Baker
- **Source Candidate:** `D01-28` · **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (hydrology & remote sensing — Beven & Kirkby TWI $\ln(a / \tan\beta)$, Tarboton 1997 D-∞ flow routing) · **Confidence:** `Proven / Safe` · **Target Crates:** `tools/cooker/`, `eng-terrain` · **Competing Group:** `None`
- **Four-Customer Fit:** All four customers — drives wet dark rock streaks, cliff-lip runoff, moss/lichen on shaded north slopes, and muddy valley bottoms from one `RGBA8` map.
- **Mechanism:** Replaces PR #153's single `level.bin` drainage scalar with a packed `RGBA8` world-tile mask baked from the DEM: `R` = normalized `TWI` (valley wetness/mud), `G` = D-∞ channel flow accumulation (waterfall lips & streams), `B` = mean annual solar insolation (moss/snow persistence on shaded slopes), `A` = local mean curvature (convex exposed rock vs concave soil/debris).
- **Cost & Evidence:** `derived` — `4` channels packed into 1 ASTC `6×6` / BC7 tile (`~0.44 B/texel` → `256×256` tile = `28.8 KB` VRAM); `1` texture fetch shared across terrain shading, foliage placement (`D03`), and wetness (`eng-env`).
- **ADR-010 & Guardrails:** Deterministic offline baker; read-only tile data; zero game words.

### W026 — Sparse Hermite Dual-Contouring Voxel Chunks (`16³` Bricks) for Arbitrary Overhangs & Caves
- **Source Candidate:** `D01-31` · **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (Ju et al. 2002; Schaefer et al.; 2018–2024 GPU/SIMD Dual Contouring with QEF edge preservation) · **Confidence:** `Proven / Safe` · **Target Crates:** `eng-terrain`, `eng-physics`, `eng-bevy/src/terrain/` · **Competing Group:** `CG-D01-B: Overhangs & Caves` (peers: `W027`, `W028`, `W029`)
- **Four-Customer Fit:** Siege (sharp-edged mine tunnels & sapping galleries), Road (mountain rock tunnels), Sailing (sea-caves & overhanging coves), Flight (canyon arches).
- **Mechanism:** Stores volumetric caves/overhangs only in sparse `16³` Hermite bricks (`0.5 m` voxel size → `8 m` brick, allocated only where `cave_mask != 0`). Each active edge stores a quantized crossing + normal; a compact SVD/Givens QEF solver places one sharp-feature vertex per active cell. Outputs both watertight render meshes and deterministic Jolt `Shape::Mesh` colliders stitched to `HeightGround` hole perimeters (`W030`).
- **Cost & Evidence:** `derived` — `16³` brick = `4,096` cells × `2 B` density/material + sparse edge list (`~12 KB` active brick); `200` cave bricks = `2.4 MB` RAM; `0.00 ms` GPU/CPU on tiles without caves.
- **ADR-010 & Guardrails:** Deterministic integer-indexed QEF solve; brick edits saveable as compact CSG op log; zero game words.

### W027 — Heightfield Hole-Cut + Modular Analytical SDF CSG Tunnel & Cavern Shells
- **Source Candidate:** `D01-32` · **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]` · **Confidence:** `Proven / Safe` · **Target Crates:** `eng-terrain`, `eng-physics`, `tools/cooker/` · **Competing Group:** `CG-D01-B: Overhangs & Caves` (peers: `W026`, `W028`, `W029`)
- **Four-Customer Fit:** Road (long highway tunnels with uniform clearances), Siege (fortress dungeons/sally-ports), Sailing (smuggler sea-caves), Flight (valley underpasses).
- **Mechanism:** Represents caves and tunnels in `.world.ron` as spline-swept analytical SDF tubes and ellipsoid caverns (`CSG` union/smooth-min). At cook time, punches exact `f32::MAX` holes in `HeightGround` (`W030`) at portal intersections and meshes only the interior shell surface (`Shape::Mesh` + LOD0–2 render mesh) using the shared strata field (`W019`). Avoids any runtime voxel grid while guaranteeing crisp collision walls.
- **Cost & Evidence:** `derived` — a `500 m` tunnel shell at `1 m` ring spacing (`16` verts/ring) = `16k` tris (`256 KB` VRAM, `~400 KB` Jolt `MeshShape`); `0.00 ms` when outside portal (`W031`).
- **ADR-010 & Guardrails:** Pure `.world.ron` spline text source; deterministic static `Shape::Mesh`; zero runtime voxel allocation; zero game words.

### W028 — Layered Depth-Map (`LDM` / Multi-Value Heightfield Stack) for Arches & Shallow Overhangs
- **Source Candidate:** `D01-33` · **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (Peytavie et al. 2009 *Arches: a Framework for Modeling Complex Terrains*; 2019–2024 layered heightfield extensions) · **Confidence:** `Strong Bet` · **Target Crates:** `eng-terrain`, `eng-physics` · **Competing Group:** `CG-D01-B: Overhangs & Caves` (peers: `W026`, `W027`, `W029`)
- **Four-Customer Fit:** Sailing (coastal rock arches & wave-cut ledges), Road (short hillside tunnels & overpasses), Siege (fortress gatehouses/undercrofts).
- **Mechanism:** Augments `HeightGround` tiles that contain overhangs with a sparse `LDM` table storing up to `4` vertical solid intervals `[y_bot, y_top, mat_id]` per `(x, z)` cell. Single-layer cells use standard Jolt `HeightFieldShape`; multi-layer sub-patches (`16×16` cells) automatically promote to a compact `Shape::Mesh` extracted from the interval stack. Simplifies authoring and erosion compared to 3D voxels while supporting arbitrary bridges and arches.
- **Cost & Evidence:** `derived` — `16×16` multi-layer patch × `4` intervals × `6 B` (`f16` bot/top + `u16` mat) = `6.1 KB` per overhang patch; `0 B` and `0.00 ms` on single-layer terrain.
- **ADR-010 & Guardrails:** Deterministic interval-to-mesh extraction; cleanly saveable; multi-observer safe; zero game words.

### W029 — Sparse `8³` Quantized SDF Octree Brick-Map with Marching Tetrahedra Extraction
- **Source Candidate:** `D01-34` · **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (Museth 2021 *NanoVDB*; 2022–2025 sparse quantized SDF brick-maps for real-time terrain/caves) · **Confidence:** `Big Swing (Experimental)` · **Target Crates:** `eng-terrain`, `eng-physics`, `eng-bevy/src/terrain/` · **Competing Group:** `CG-D01-B: Overhangs & Caves` (peers: `W026`, `W027`, `W028`)
- **Four-Customer Fit:** All four customers — supports both deep branching caverns and runtime volumetric destruction/excavation (Siege sapping, landslide tunnels).
- **Mechanism:** Stores narrow-band signed distances (`±2.0 m` quantized to `i8`, `1.5 cm` precision) in `8³` leaf bricks (`512 B` each) indexed by a flat 3-level hash/octree. Meshing runs Marching Tetrahedra (unambiguous watertight topology, zero ambiguous saddle cases) per dirty brick in SIMD/compute, emitting indexed triangles directly to both GPU vertex buffers and Jolt `Shape::Mesh` tile bodies.
- **Cost & Evidence:** `guess` — `512 B/brick` allows `4,096` active narrow-band bricks in `2 MB` RAM; Marching Tetrahedra generates ~`1.8×` more triangles than Dual Contouring, requiring fast quadric edge collapse or meshlet decimation. **1-day falsification test:** Benchmark `8³` `i8` MT meshing + Jolt `Shape::new_mesh` rebuild time on `64` dirty bricks in Rust on M1 Pro (target `< 4 ms` total).
- **ADR-010 & Guardrails:** Deterministic `i8` SDF + fixed tetrahedron table; saveable via delta-brick RLE; zero game words.

### W030 — Exact `HeightGround` Hole-Mask Physics/Render Parity (`u64` Bitmask per `8×8` Vertex Block)
- **Source Candidate:** `D01-36` · **Critic Verdict:** `SALVAGE` (merged: corrected Jolt `f32::MAX` hole semantics to per-vertex-sample per `ground.rs:120-124`, requiring per-vertex bitmask, incident-triangle render omission, and cloning `self.heights` on square grids when `!holes.is_empty()`)
- **Provenance:** `[NEW-ARCHITECTURE]` · **Confidence:** `Proven / Safe` · **Target Crates:** `eng-physics/src/ground.rs`, `eng-terrain`, `eng-bevy/src/terrain/` · **Competing Group:** `None`
- **Four-Customer Fit:** All four customers — lifts `ground.rs:99-100`'s blanket rejection of heightfield holes so cave portals, basements, cellars, and bridge underpasses have exact physics/render parity.
- **Mechanism:** Adds `pub holes: Vec<u64>` (1 bit per `HeightGround` **vertex sample**, `0` when empty) to `HeightGround`, matching Jolt's native per-vertex-sample `f32::MAX` hole sentinel (`ground.rs:120-124`, where marking a vertex `f32::MAX` removes all triangles incident to that vertex). `HeightGround::check()` continues rejecting `NaN`/out-of-`REACH` heights, while `HeightGround::build()` clones `self.heights` on square grids whenever `!holes.is_empty()` and stamps `f32::MAX` at every set vertex bit. The terrain render index/compute pass skips any triangle touching a masked vertex (zero fragment `discard`, preserving Apple7 TBDR HSR).
- **Cost & Evidence:** `derived` — `257×257` vertex hole bitmask = `~8.3 KB` (`0 B` when `holes.is_empty()`); `0.00 ms` extra GPU cost (holes omitted at index/meshlet generation, no `discard`).
- **ADR-010 & Guardrails:** Deterministic bitmask; RON-serializable; zero `oxijolt` patch needed (uses native `f32::MAX` sentinel); zero game words.

### W031 — Portal-Gated Subterranean Culling & Daylight-Falloff Transition Volumes
- **Source Candidate:** `D01-38` · **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]` · **Confidence:** `Proven / Safe` · **Target Crates:** `eng-terrain`, `eng-bevy/src/terrain/`, `eng-audio` · **Competing Group:** `None`
- **Four-Customer Fit:** Siege (tunnels/fort vaults cost `0.00 ms` from outside), Road (highway tunnels with smooth daylight-to-tunnel eye adaptation), Sailing (dark sea-caves), Flight (zero subterranean draw cost from air).
- **Mechanism:** Every cave/tunnel opening registers a 2D `PortalQuad` and interior `ZoneId`. When an observer is outside and no `PortalQuad` passes frustum + Hi-Z screen-area test (`> 4 px`), all interior meshes and lights of that `ZoneId` are culled (`0.00 ms`). As an observer crosses the portal, signed portal distance drives smooth exposure adaptation, directional sun-shadow fadeout, and `eng-audio` reverberant transition (`M487`).
- **Cost & Evidence:** `derived` — `64` portal quads × `4` frustum dot-products = `< 0.002 ms` CPU; eliminates `100%` of subterranean draw calls and shadow-caster cost when unseen.
- **ADR-010 & Guardrails:** Per-`ObserverAnchor` portal visibility (`ADR-010`); deterministic zone graph; zero game words.

### W032 — Deterministic Append-Only Crater & Trench Deformation Stamp Ring (`32 m` Sub-Tile Rebuild)
- **Source Candidate:** `D01-39` · **Critic Verdict:** `SALVAGE` (merged: required `World::load` static-shape callback to replay saved `Vec<HeightStamp>` onto base DEM before `save.rs:328` `ground_checksum` check; required atomic constraint-free static-tile shape replacement API in `eng-physics`)
- **Provenance:** `[NEW-ARCHITECTURE]` · **Confidence:** `Big Swing (Experimental)` · **Target Crates:** `eng-physics`, `eng-terrain`, `eng-sim` · **Competing Group:** `None`
- **Four-Customer Fit:** Siege (artillery craters, mine collapses, sapping trenches), Road (landslides & bomb craters), Flight (bombing runs), Sailing (coastal bombardment).
- **Mechanism:** Stores all runtime terrain deformations as a compact append-only `Vec<HeightStamp>` (`{ tick: u64, center: DVec3, radius: f32, depth: f32, profile: u8 }`, `32 B` each) saved directly in RON state. Applying a stamp updates only the affected `32×32 m` `HeightGround` sub-tile (dirty queue capped at `2` sub-tiles/tick) via an atomic static-tile shape replacement method in `eng-physics` (removing and re-adding the constraint-free static tile body to avoid Round 2 Wall `W2` `UsedByConstraint`) and uploads the `32×32` `R16Unorm` delta patch to the GPU terrain tile, keeping base DEMs immutable. During `World::load`, the static-shape callback (`save.rs:328`) deterministically replays the saved `Vec<HeightStamp>` onto the base DEM before returning each sub-tile so `ground_checksum` matches bit-for-bit.
- **Cost & Evidence:** `guess` — `32×32` Jolt `HeightFieldShape` rebuild takes `~0.15 ms` estimated (`1,024` samples vs `65k` for `256 m` tile), plus `2 KB` GPU sub-texture upload. **1-day falsification test:** Benchmark `oxijolt::Shape::new_height_field(33, ...)` + atomic static-tile body replacement in `eng-physics` for `2` dirty tiles/tick and verify `World::save`/`load` bit-exact `ground_checksum` replay.
- **ADR-010 & Guardrails:** Fixed-step `tick`-ordered stamp log; 100% RON-saveable & replayable; `0.00 ms` when untouched; zero game words.

### W033 — Civil-Engineering Clothoid (Euler Spiral) Horizontal & Parabolic Vertical Road Alignment
- **Source Candidate:** `D01-41` · **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (highway civil engineering — AASHTO clothoid transition curves $\kappa(s) = s / A^2$ + parabolic vertical crests/sags) · **Confidence:** `Proven / Safe` · **Target Crates:** `eng-terrain`, `tools/cooker/` · **Competing Group:** `None`
- **Four-Customer Fit:** Road (`120 km/h` highways with smooth steering entry & banked superelevation), Siege (realistic mountain switchbacks), Flight (runways & taxiways), Sailing (coastal causeways).
- **Mechanism:** Authors road centerlines in `.world.ron` as tangent-clothoid-arc-clothoid segments with vertical parabolic grade curves and automatic superelevation banking `e = clamp(v²/(gR) - f, 0, 0.08)`. Evaluates exact `f64` Frenet frames `(pos, tangent, normal, bank_angle)` via Fresnel-integral polynomial approximation (`< 1e-7` error) for both terrain grading (`W034`) and D08 AI/traffic lanes.
- **Cost & Evidence:** `derived` — Fresnel polynomial takes `~25` `f64` ops (`< 20 ns`); `100 km` of road = `~2,000` clothoid segments × `64 B` = `128 KB` RAM.
- **ADR-010 & Guardrails:** Pure deterministic `f64` analytical curve; compact `.world.ron` text format; zero game words.

### W034 — Analytical Cut-and-Fill Terrain Grading with Batter-Slope Rock Cuttings & Retaining Walls
- **Source Candidate:** `D01-42` · **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]` · **Confidence:** `Proven / Safe` · **Target Crates:** `tools/cooker/`, `eng-terrain` · **Competing Group:** `None`
- **Four-Customer Fit:** Road (carved hillside highways & banked embankments), Flight (graded level runways on hilly islands), Siege (earthwork approaches & ramparts), Sailing (coastal harbour quays).
- **Mechanism:** During DEM tile compilation, evaluates signed distance `d` and target elevation `y_road` from road/pad splines (`W033`, `W037`). Within shoulder width `w_road`, sets `h = y_road`; outside `w_road`, blends to natural terrain along a rock-type-dependent cut batter slope (`1:0.5` in bedrock, `1:1.5` in soil) or fill embankment slope (`1:2.0`), automatically tagging steep cuts (`cut > 2 m`) with the strata cliff material (`W019`) and placing modular retaining walls where slope exceeds stability limits.
- **Cost & Evidence:** `derived` — evaluated once per DEM cook (`~0.3 s` for `100 km` of roads via spline BVH `W038`); `0.00 ms` runtime overhead (baked into `HeightGround` + material mask).
- **ADR-010 & Guardrails:** Deterministic cook-time grading; exact physics/render parity; zero game words.

### W035 — Depth-Bias-Free Conformal Road-Ribbon & Curb Mesh with Exact Heightfield Stamping
- **Source Candidate:** `D01-43` · **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]` · **Confidence:** `Proven / Safe` · **Target Crates:** `tools/cooker/`, `eng-bevy/src/terrain/` · **Competing Group:** `None`
- **Four-Customer Fit:** Road (crisp lane markings, curbs, and shoulders with zero z-fighting from `5 cm` to `10 km`), Siege (cobble roads), Flight (runway markings), Sailing (stone piers).
- **Mechanism:** Eliminates classic floating-ribbon z-fighting without fragile depth-bias hacks: on graded roads (`W034`), either stamps road-material UVs into the SVT/splat cache (`W039`) for flat rural tracks, or cuts heightfield vertices under high-detail curbed highways (`W030` hole bitmask) and stitches a conformal `Shape::Mesh` + LOD ribbon mesh directly to the terrain shoulder vertices.
- **Cost & Evidence:** `derived` — `10 km` of visible curbed highway at `2 m` longitudinal spacing (`10` verts/slice) = `50k` tris (`800 KB` VRAM), `1` batched draw per `256 m` tile (`< 0.15 ms` on M1 Pro); zero overdraw with underlying terrain (cut by hole mask).
- **ADR-010 & Guardrails:** Deterministic cook-time stitching; exact physics/render road surface; zero game words.

### W036 — Automatic Bridge, Viaduct & Culvert Span Insertion at Spline-Over-Valley/River Crossings
- **Source Candidate:** `D01-45` · **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]` · **Confidence:** `Proven / Safe` · **Target Crates:** `tools/cooker/`, `eng-terrain` · **Competing Group:** `None`
- **Four-Customer Fit:** Road (highway viaducts & river bridges with drivable decks and passable under-spans), Siege (fortified stone bridges), Sailing (navigable mast-clearance bridges over estuaries), Flight (iconic valley viaducts).
- **Mechanism:** Scans every road spline (`W033`) against the DEM: wherever `y_road - h_terrain > fill_max` (e.g., `6 m`) or `h_terrain < water_level`, suppresses terrain fill grading (`W034`), spawns abutment pads at entry/exit, places modular pier columns grounded to exact `HeightGround::height(x, z)`, and spans the gap with modular deck segments (`Shape::Mesh` + LODs) leaving full physical clearance underneath.
- **Cost & Evidence:** `derived` — offline cook pass (`< 0.05 s` per `100 km` of roads); runtime renders instanced piers/decks (`~20` instances per viaduct = `< 0.04 ms` GPU on M1 Pro).
- **ADR-010 & Guardrails:** Deterministic cook-time placement; exact Jolt colliders; zero game words.

### W037 — Authorable `SDF` Flat-Pad & Revetment Footprint Stamps (Forts, Runways, Towns & Quays)
- **Source Candidate:** `D01-46` · **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]` · **Confidence:** `Proven / Safe` · **Target Crates:** `tools/cooker/`, `eng-terrain` · **Competing Group:** `None`
- **Four-Customer Fit:** Siege (flat castle plateaus with sloped glacis), Flight (exact `0.0%`-grade `1.5 km` runways), Road (level town plazas & gas stations), Sailing (harbour seawalls & quays).
- **Mechanism:** Supports polygonal/capsule `PadStamp` primitives in `.world.ron` specifying `{ polygon_xz, elevation_m, blend_width_m, revetment_style }`. During DEM cook, stamps exact flat elevation inside the polygon (`±0.0 mm` tilt) and smoothly transitions or inserts vertical stone/concrete retaining walls around the perimeter so buildings never float or clip into hillsides.
- **Cost & Evidence:** `derived` — `100` pad stamps evaluated during DEM cook take `< 0.08 s`; `0.00 ms` runtime overhead (baked into `HeightGround` tiles).
- **ADR-010 & Guardrails:** Pure `.world.ron` text recipe; deterministic; zero game words.

### W038 — Compact Linear Spline-BVH for $O(\log N)$ CPU/GPU Road & River Distance Queries
- **Source Candidate:** `D01-50` · **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (2020–2024 GPU BVH distance fields & compact LBVH spline evaluation) · **Confidence:** `Proven / Safe` · **Target Crates:** `eng-terrain`, `eng-bevy/src/terrain/` · **Competing Group:** `None`
- **Four-Customer Fit:** Road (crisp road-shoulder wear & grass exclusion without giant `16K` mask textures), Siege (riverbank mud & trail wear), Flight (sharp `50 km` highways from air), Sailing (shoreline splines).
- **Mechanism:** Packs road, trail, and river polyline segments per `256 m` tile into a flat `32 B/node` Linear BVH (`LBVH`) buffer shared by CPU (`eng-terrain`) and GPU (WGSL storage buffer). Both CPU `world_surface_at()` (`W049`) and GPU SVT/splat shaders evaluate exact signed distance to the nearest spline in `~6–8` AABB tests, giving millimeter-crisp road/bank edges across `50 km` with zero mask-texture resolution limit.
- **Cost & Evidence:** `derived` — `128` segments per active `256 m` tile = `255` LBVH nodes × `32 B` = `8.16 KB/tile`; `8` AABB checks in WGSL SVT bake (`W039`) = `< 0.05 ms` amortized (baked only on tile load).
- **ADR-010 & Guardrails:** Immutable cooked LBVH; deterministic closest-segment tie-breaking by `segment_id`; zero game words.

### W039 — Runtime-Baked Sparse Virtual Texture (`SVT`) Terrain Material Cache (`128×128` Physical Pages)
- **Source Candidate:** `D01-51` · **Critic Verdict:** `SALVAGE` (merged: fixed `2×` VRAM math — `4096×4096` `RGBA8`+`RG8` is `96 MiB`, so sized default physical pool to `2048×4096` = `512` pages of `120+8` = `128²` for `48 MiB`, with `96 MiB` optional inside `W046`'s `256 MiB` UMA cap)
- **Provenance:** `[NEW-LITERATURE]` (Barrett 2008; Mittring / Unreal RVT 2019–2024 runtime virtual texturing for terrain splatting) · **Confidence:** `Proven / Safe` · **Target Crates:** `eng-bevy/src/terrain/` · **Competing Group:** `CG-D01-C: Terrain Splatting & Cliff Strata` (peers: `W040`, `W041`, `W042`)
- **Four-Customer Fit:** All four customers — collapses arbitrary 8-layer biome splats, roads (`W038`), wetness (`W025`), and decals (`D09`) into a **single** physical-atlas sample during the main pass on Apple7 TBDR.
- **Mechanism:** Maintains a `2048×4096` physical page cache (`512` pages of `120×120` usable + `4 px` gutter = `128×128` physical: `RGBA8` Albedo+Roughness = `32 MiB` + `RG8` Oct-Normal = `16 MiB` → `48 MiB` VRAM total; optionally expandable to `4096×4096` / `96 MiB` if budgeted inside `W046`'s `256 MiB` UMA cap) indexed by a `256×256` `RGBA8` indirection table. A feedback pass requests `≤ 4` newly visible pages/frame; a compute/render bake pass composites all material layers, road splines, and decals into the page once. Main terrain fragment shader performs `1` indirection lookup + `2` physical fetches regardless of layer complexity.
- **Cost & Evidence:** `derived` — `1707×960` (M1 Pro 44% render res) × `~55%` terrain coverage = `0.90M` pixels × `3` fetches (`12 B/px`) = `10.8 MB/frame` bandwidth (`0.054 ms` at `200 GB/s`), plus `4` page bakes (`4 × 128² = 65,536` px ≈ `0.12 ms`); `48 MiB` VRAM for `2048×4096` cache. Cuts terrain fragment bandwidth `4–6×` vs multi-layer splatting.
- **ADR-010 & Guardrails:** Pure render cache; supports multiple `ObserverAnchor` viewports sharing one physical page pool; zero sim state; zero game words.

### W040 — Dominant-Plane Stochastic Hex-Tiled Triplanar Shading (Zero 3-Axis Fetch Blowup)
- **Source Candidate:** `D01-52` · **Critic Verdict:** `SALVAGE` (merged: dropped FXAA IGN-dither claim that causes speckle smear; switched to deterministic top-2 plane blend strictly on `35°–55°` transitions and 1 dominant plane elsewhere)
- **Provenance:** `[NEW-LITERATURE]` (Deliot & Heitz 2019 *Procedural Stochastic Textures by Tiling and Blending*, JCGT; 2021–2024 low-fetch triplanar shading) · **Confidence:** `Proven / Safe` · **Target Crates:** `eng-bevy/src/terrain/`, `eng-bevy/src/surface/` · **Competing Group:** `CG-D01-C: Terrain Splatting & Cliff Strata` (peers: `W039`, `W041`, `W042`)
- **Four-Customer Fit:** Sailing (vertical sea-cliffs without UV stretch), Road (steep rock cuttings), Flight (`50 km` repeat-free plains), Siege (cliff-fort walls).
- **Mechanism:** Naive triplanar multiplies every texture fetch by `3×`, saturating M1 Pro's `200 GB/s` bus. Instead, selects a single dominant world projection axis (`|n.x|`, `|n.y|`, `|n.z|`) on flat (`< 35°`) and steep (`> 55°`) faces, and uses a deterministic top-2 plane blend strictly within `35°–55°` slope transitions (zero screen-space IGN dither, avoiding FXAA speckle smear and Lavapipe CI variance). Applies Deliot-Heitz 3-vertex hex-lattice stochastic offset to break up tiling, using pre-wrap `dpdx`/`dpdy` `textureSampleGrad` (`E272` + PR #154) to preserve mip levels.
- **Cost & Evidence:** `derived` — `1` dominant plane (`< 35°` or `> 55°`, `~85%` of pixels) × `2` hex taps (top-2 barycentric weights) = `2` albedo+normal fetches (`4` on `35°–55°` transitions) vs `3×3 = 9` for naive hex-triplanar (`~3.8–4.5×` bandwidth reduction); `~0.45–0.55 ms` on M1 Pro at `1707×960`.
- **ADR-010 & Guardrails:** Pure WGSL shader; zero temporal shimmer; Naga `30.0.2` compliant; zero sim coupling; zero game words.

### W041 — Visibility-Buffer Deferred Terrain & Cliff Material Resolve Pass
- **Source Candidate:** `D01-53` · **Critic Verdict:** `SALVAGE` (merged: clarified `wgpu 30.0.2` lacks Metal `imageblock` tile-local memory, so `R32Uint` VisBuffer round-trips through UMA at `13.1 MB` = `0.065 ms` at `200 GB/s`)
- **Provenance:** `[NEW-LITERATURE]` (Burns & Hunt 2013 *The Visibility Buffer*; 2021–2025 TBDR mobile/Apple-Silicon VisBuffer pipelines) · **Confidence:** `Big Swing (Experimental)` · **Target Crates:** `eng-bevy/src/terrain/` · **Competing Group:** `CG-D01-C: Terrain Splatting & Cliff Strata` (peers: `W039`, `W040`, `W042`)
- **Four-Customer Fit:** All four customers — eliminates `2×2` quad-helper overdraw waste on dense sub-pixel cliff facets and distant mountain ridges.
- **Mechanism:** Terrain and modular cliff geometry passes write only a compact `R32Uint` visibility ID (`tile_id: 14b | tri_id: 18b`) into a standard `R32Uint` render target (since `wgpu 30.0.2` does not expose Metal `imageblock` tile-local memory, the target round-trips through UMA). A fullscreen/compute resolve pass reconstructs vertex attributes and analytic screen-space derivatives `(ddx, ddy)` per visible pixel, shading every terrain/cliff pixel **exactly once** with zero helper-lane waste and zero multi-layer G-buffer memory traffic.
- **Cost & Evidence:** `guess` — `R32Uint` VisBuffer UMA round-trip is `1707×960 × 4 B × 2 = 13.1 MB` (`0.065 ms` at `200 GB/s`); eliminates `30–60%` helper-lane shading waste on dense cliff/meshlet geometry (`W004`), targeting `< 0.7 ms` total terrain+cliff shading at `1707×960` on M1 Pro, pending custom Bevy `0.20.1` render-graph integration. **1-day falsification test:** Prototype `R32Uint` VisBuffer + fullscreen material resolve on a `300k`-tri cliff+terrain scene in `eng-bevy` and compare GPU ms vs standard forward/prepass on M1 Pro.
- **ADR-010 & Guardrails:** Pure render pipeline; multi-viewport safe; zero sim coupling; zero game words.

### W042 — Height-Modulated Top-2 Layer Splatting with Packed `RGBA8` Control Map
- **Source Candidate:** `D01-54` · **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (2018–2023 Far Cry / Ghost Recon height-blend terrain splatting) · **Confidence:** `Proven / Safe` · **Target Crates:** `eng-bevy/src/terrain/` · **Competing Group:** `CG-D01-C: Terrain Splatting & Cliff Strata` (peers: `W039`, `W040`, `W041`)
- **Four-Customer Fit:** All four customers — crisp gravel-between-cobbles and grass-over-rock transitions without needing an SVT page cache (`W039`).
- **Mechanism:** Stores per-texel `{ mat_id_0: u8, mat_id_1: u8, blend_weight: u8, macro_tint: u8 }` in a single `RGBA8Uint` control map (`1` fetch) referencing a `Texture2DArray` of up to `256` materials. Blends the two layers using height-contrast modulation `w = saturate((blend + h1 - h0) / contrast)`, guaranteeing at most `2` active material samples per fragment regardless of how many biomes exist in the `50 km` world.
- **Cost & Evidence:** `derived` — `1` control fetch + `2` array layers × (`Albedo` + `Normal/Rough`) = `5` texture fetches/px (`~20 B/px` compressed ASTC `6×6` → `18 MB/frame` = `0.09 ms` memory bound at `200 GB/s`, `~0.55 ms` total ALU+TEX on M1 Pro).
- **ADR-010 & Guardrails:** Pure WGSL shader; zero sim state; zero game words.

### W043 — Atmospheric-Optics Toksvig Macro-Roughness & Distant Albedo Energy Conservation
- **Source Candidate:** `D01-56` · **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (atmospheric optics & remote sensing — Toksvig 2005 normal-variance to roughness mapping + distant albedo pre-integration) · **Confidence:** `Proven / Safe` · **Target Crates:** `tools/cooker/`, `eng-bevy/src/terrain/` · **Competing Group:** `None`
- **Four-Customer Fit:** Flight (`50 km` sunlit mountain ranges with zero specular fireflies), Sailing (distant sunlit chalk cliffs), Road & Siege (far hillsides).
- **Mechanism:** When downsampling terrain normal maps into `2 m → 16 m → 64 m` mip levels at cook time, computes the sub-pixel normal length `|N_avg| < 1` and bakes the exact Toksvig variance into the macro roughness channel `r_eff = sqrt(r² + (1 - |N_avg|) / |N_avg|)`. Beyond `400 m`, terrain shaders fade out micro-detail textures completely and sample only the energy-conserving `16 m/px` macro albedo + Toksvig roughness map (`1` fetch total).
- **Cost & Evidence:** `derived` — `50 km × 50 km` at `16 m/px` = `3125×3125` ASTC `6×6` (`~4.3–5.8 MB` VRAM for entire `50 km` world); cuts distant terrain shading cost to `< 0.08 ms` on M1 Pro.
- **ADR-010 & Guardrails:** Offline mip-cook + pure shader distance fade; zero sim state; zero game words.

### W044 — Distance-Gated 4-Step Secant Parallax Occlusion Mapping (`0–12 m`) for `5 cm` Ground Relief
- **Source Candidate:** `D01-59` · **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (Tatarchuk 2006; 2019–2024 mobile-budgeted distance-faded POM with secant refinement) · **Confidence:** `Proven / Safe` · **Target Crates:** `eng-bevy/src/terrain/`, `eng-bevy/src/surface/` · **Competing Group:** `None`
- **Four-Customer Fit:** Siege (deep `5 cm` cobbles, mud ruts, and loose scree under boots), Road (asphalt cracks & gravel shoulders), Sailing (pebble beaches), Flight (`0.00 ms` above `12 m` AGL).
- **Mechanism:** Executes a tightly bounded 4-step linear + 1-step secant raymarch against the `R8` height channel of the active ground material **strictly** for fragments within `dist < 12.0 m` (with branch-coherent tile skip beyond `12 m`), fading relief amplitude linearly to `0` over `[8 m, 12 m]`. Gives crisp `5 cm` ground depth up close without tessellating terrain below `0.25 m`.
- **Cost & Evidence:** `derived` — at `1.7 m` eye height, `< 12 m` ground occupies `~15%` of `1707×960` pixels (`~245k` px) × `5` `R8` height taps = `1.2M` cached taps (`~0.14 ms` on M1 Pro); `0.00 ms` whenever camera is `> 12 m` above ground (Flight/orbit).
- **ADR-010 & Guardrails:** Pure visual shader with zero `frag_depth` write (preserves Apple7 HSR); zero game words.

### W045 — Text-Authored Hierarchical World Recipe (`*.world.ron`) & Deterministic Tile-Pyramid Compiler
- **Source Candidate:** `D01-61` · **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]` · **Confidence:** `Proven / Safe` · **Target Crates:** `eng-terrain`, `eng-assets`, `tools/cooker/` · **Competing Group:** `None`
- **Four-Customer Fit:** All four customers — directly satisfies `AGENTS.md` Rule 4 ("All state is text") for `50 km` worlds without committing multi-gigabyte binary DEMs to git.
- **Mechanism:** Defines a schema-validated `*.world.ron` file containing: seed, world extent, tectonic uplift/island primitives (`W021`), river graphs (`W022`), strata/joint parameters (`W019`), road splines (`W033`), flat pads (`W037`), and cave splines (`W027`). `tools/cooker` compiles `*.world.ron` deterministically (content-hashed per tile via `F39`) into a local cache of `256 m` physics + render tiles, so git tracks `< 100 KB` of text while reproducing identical `50 km` worlds bit-for-bit.
- **Cost & Evidence:** `derived` — typical `50 km` `.world.ron` = `20–80 KB` text; incremental tile recook after editing one road spline touches only affected `256 m` tiles (`~15` tiles × `0.05 s` = `0.75 s`).
- **ADR-010 & Guardrails:** Pure text source of truth (`AGENTS.md` Rule 4 & 9); bit-deterministic cook; zero game words.

### W046 — Multi-Observer Ring-Buffer Tile Residency Manager (`256 MiB` UMA Hard Cap)
- **Source Candidate:** `D01-62` · **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]` · **Confidence:** `Proven / Safe` · **Target Crates:** `eng-terrain`, `eng-bevy/src/terrain/` · **Competing Group:** `None`
- **Four-Customer Fit:** All four customers — enforces strict memory discipline on M1 Pro's `16 GiB` shared UMA across `50 km` worlds and multiple `ObserverAnchor`s.
- **Mechanism:** Tracks desired tile rings per `ObserverAnchor` (physics `256 m` tiles within `640 m` + velocity prefetch `W017`; render mip tiles across `10` LOD rings) using hysteresis eviction (`load_r`, `evict_r = 1.25 * load_r`). Enforces a hard `256 MiB` UMA budget (LRU eviction of furthest non-physics render mips first) and commits physics tile attachments strictly at fixed-step boundaries in deterministic `(lod, x, z)` order.
- **Cost & Evidence:** `derived` — `25` physics tiles (`~4.3 MB`, `W008`) + `512` render height/normal/mask tiles (`~45 MB`) + SVT cache (`48 MiB`, `W039`) + cliff/cave meshes (`~80 MB`) = `~177 MiB < 256 MiB` cap; residency update takes `< 0.03 ms`/tick.
- **ADR-010 & Guardrails:** Multi-observer (`ObserverAnchor`); deterministic attachment order; `0.00 ms` when static; zero game words.

### W047 — Zero-Allocation 4-Way Direct-Mapped `HeightQueryCache` for `eng-physics` & `eng-env`
- **Source Candidate:** `D01-64` · **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]` · **Confidence:** `Proven / Safe` · **Target Crates:** `eng-terrain`, `eng-physics`, `eng-env` · **Competing Group:** `None`
- **Four-Customer Fit:** All four customers — accelerates `10k+` per-tick `height(x, z)` queries from crowds (`M206`), foliage (`D03`), wind (`eng-env`), and audio (`eng-audio`) without `BTreeMap` pointer chasing.
- **Mechanism:** Wraps `TerrainMosaic` (`W008`) with a stack-local or per-worker `4`-slot direct-mapped tile pointer cache keyed by `(tile_x, tile_z)`. Spatially coherent callers (e.g., crowd agents, foliage scatter, wheel rays) hit the L1-cached `HeightGround` slice in `~4` instructions (`height()` bilinear math at `ground.rs:59-78`) with zero heap allocation and zero Jolt broadphase lock contention.
- **Cost & Evidence:** `derived` — `10,000` coherent `height(x, z)` queries × `~15` ops = `150k` ops ≈ `0.03 ms` on 1 M1 P-core (`~10×` faster than `oxijolt` raycasts for ground-elevation lookups); `64 B` cache struct.
- **ADR-010 & Guardrails:** Pure read-only query cache over immutable resident tiles; bit-identical to `HeightGround::height()`; zero game words.

### W048 — Coarse CPU Horizon-Envelope Occlusion Buffer (`128×64` Conservative `min_y` Floor Boxes)
- **Source Candidate:** `D01-67` · **Critic Verdict:** `SALVAGE` (merged: critical false-occlusion fix — replaced `max_y` tile AABB tops with conservative `min_y` inner-hull / `32 m` sub-cell floor boxes so peaks never falsely cull visible valleys/armies)
- **Provenance:** `[NEW-CROSS-DOMAIN]` (computational geometry / radar line-of-sight horizon culling — Lloyd & Egbert / modern software depth occlusion) · **Confidence:** `Proven / Safe` · **Target Crates:** `eng-bevy/src/terrain/` · **Competing Group:** `None`
- **Four-Customer Fit:** Siege (culls entire enemy armies & castles behind a ridge before GPU submission), Road (culls towns behind hills), Sailing (culls ships behind islands), Flight (low-altitude canyon masking).
- **Mechanism:** Rasterizes conservative **`min_y` inner-hull / `32 m` sub-cell floor boxes** of coarse terrain tiles front-to-back into a tiny `128×64` (`8 KB` L1-resident) CPU depth/horizon buffer each frame using SIMD (never rasterizing `max_y` tile AABB tops, which would falsely cull objects behind a single narrow peak or cliff spire). Tests distant terrain chunks, cliff instances, and prop clusters against the `128×64` conservative min-depth pyramid before building GPU draw lists, cutting CPU draw-prep and Apple7 vertex/tiler load with zero GPU readback latency.
- **Cost & Evidence:** `derived` — rasterizing `~150–300` conservative `min_y` sub-cell floor quads into `128×64` (`8,192` pixels) + testing `2,000` cluster AABBs takes `< 0.08 ms` on 1 M1 P-core; `8 KB` RAM; zero GPU sync stall.
- **ADR-010 & Guardrails:** Strictly conservative `min_y` occluders (zero false occlusion); per-`ObserverAnchor` viewport; zero sim coupling; zero game words.

### W049 — Unified Deterministic `world_surface_at(DVec3) -> SurfaceMaterialId` Query Bus
- **Source Candidate:** `D01-68` · **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]` · **Confidence:** `Proven / Safe` · **Target Crates:** `eng-terrain`, `eng-physics`, `eng-audio` · **Competing Group:** `None`
- **Four-Customer Fit:** All four customers — single source of truth so D08 tire grip, D04 footsteps/impacts, D09 dust/mud trails, and terrain shaders never disagree on whether a point is rock, asphalt, mud, sand, or snow.
- **Mechanism:** Exposes `WorldSurface::sample(&self, pos: DVec3) -> SurfaceSample { material: SurfaceMaterialId, wetness: f32, roughness_m: f32, micro_height_m: f32 }` in `eng-terrain`. Checks active road LBVH (`W038`) first, then cave/cliff collider material tags, then the resident terrain tile control map (`W042`) + `TWI` wetness (`W025`) + optional micro-profile (`D01-48` Reserve). Shared by `eng-physics` friction callbacks, `eng-audio` foley, and `eng-bevy` trails.
- **Cost & Evidence:** `derived` — `1` LBVH query (`~6` ops) + `1` `HeightQueryCache` lookup (`W047`) = `< 40 ns` per query (`500` queries/tick = `0.02 ms` CPU); `0 B` duplicate material storage.
- **ADR-010 & Guardrails:** Pure deterministic read at fixed-step `DT = 1/60`; zero Bevy dependency in `eng-terrain`; zero game words.

### W050 — Automated `xtask terrain-verify` Continuity, Watertightness & Slope-Budget CI Gate
- **Source Candidate:** `D01-70` · **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]` · **Confidence:** `Proven / Safe` · **Target Crates:** `xtask/`, `eng-terrain`, `tools/cooker/` · **Competing Group:** `None`
- **Four-Customer Fit:** All four customers — catches silent terrain cracks, Jolt `REACH` violations, impossible road grades, and floating cliffs before any world change merges.
- **Mechanism:** Adds `cargo xtask terrain-verify <world.ron>` checking every cooked tile and feature: (1) `0.0 mm` inter-tile height delta along all `256 m` `HeightGround` borders (`W008`); (2) zero `NaN` or `|h| > 1950 m` values (`ground.rs:100`); (3) exact `1:1` parity between `HeightGround::holes` (`W030`) and cave/tunnel portal rims; (4) road grade/curvature bounds (`W033`) and tunnel LiDAR clearance (`D01-40` Reserve); (5) `Shifted<S>` precision parity (`W018`).
- **Cost & Evidence:** `derived` — verifying `1,000` cooked tiles (`256` border samples × `4` sides = `1,024,000` comparisons) takes `< 0.4 s` in Rust CI; `0.00 ms` runtime overhead.
- **ADR-010 & Guardrails:** Enforces `AGENTS.md` Rules 4, 5, 6; deterministic headless CI gate; zero game words.
