# Domain 06 (`W251–W300`) — Automated `tools/cooker`, LODs, Impostors, Breakable Sub-Parts, Texture Compression & Asset Pipelines

> **Canonical Catalog:** World & Pipeline 500 — Domain D06 (`W251–W300`)  
> **Source & Audit:** Promoted from `scratch/raw/D06.md` (70 candidates) after Fresh Critic C06 audit (`scratch/critics/C06.md`) against live repository code (`tools/cooker/`, `tools/sky-cooker/`, `crates/eng-assets/`, `crates/eng-physics/`, `docs/research/efficiency-500-review.md`).  
> **Scope:** Zero-manual-drudgery automated asset cooking across `tools/cooker/` (Node `>= 22.15`), `tools/asset-cooker/` (Rust), `tools/sky-cooker/`, `crates/eng-assets/`, `crates/eng-physics/`, `crates/eng-bevy/`, and `xtask/`.  
> **Deduplication:** Advances beyond `E252`, `E265`, `E266`, `E281`/`E282`, `E292`, `E473`, `F32–F34`, `F37`, `F39`, `F40`, `M207`, `M251–M300`, `M355`, `M401–M408`, `M419`, `PR #153`, and `PR #154` without repeating them.

---

## 1. Domain Scorecard

| Metric | Count | Notes |
|---|---:|---|
| **Raw Candidates Audited (`D06-01`..`D06-70`)** | **70** | Audited against live `tools/cooker/` & `crates/eng-assets/` |
| **Promoted (`W251–W300`)** | **50** | Exact `Pool = PROMOTE` set in sequential order |
| **— `SURVIVE` (Promoted)** | **34** | Passed critic audit intact (`D06-58` folded into `W288`) |
| **— `SALVAGE` (Promoted, Fixes Merged)** | **16** | Every critic fix merged cleanly into mechanism, targets, & evidence |
| **Deferred to Reserve (`Pool = RESERVE`)** | **8** | `D06-13`, `D06-27`, `D06-28`, `D06-36`, `D06-39`, `D06-40`, `D06-48`, `D06-60` |
| **Killed (`Pool = GRAVEYARD`)** | **12** | `D06-02`, `D06-09`, `D06-10`, `D06-20`, `D06-44`, `D06-50`, `D06-54`, `D06-55`, `D06-58`, `D06-59`, `D06-69`, `D06-70` |
| **Confidence: `Proven / Safe`** | **45** | Normalized from `High` |
| **Confidence: `Strong Bet`** | **5** | Normalized from `Medium` (`W259`, `W263`, `W270`, `W279`, `W283`) |
| **Confidence: `Big Swing (Experimental)`** | **0** | Experimental D06 items (`D06-28`, `D06-40`, `D06-60`) sit in Reserve |
| **Evidence Tags (`PROMOTE`)** | **50** | `42` `derived`, `4` `measured`, `3` `derived / guess`, `1` `guess` |

---

## 2. Competing Technique Groups (*"Likely Duplicative — Benchmark & Pick One"*)

| Group ID | Problem Space | Promoted Contenders | Benchmark & Pick-One Guidance |
|---|---|---|---|
| `CG-D06-A` | Automated LOD, HLOD & Distant Impostor Generation | `W251`, `W252`, `W253`, `W258`, `W259` | Pick `W251` as the default LOD1/LOD2 decimator, pair with `W253` for thin struts/masts, and benchmark `W252` (watertight HLOD) vs `W258` (convex-trimmed hemi-octahedral card) vs `W259` (multi-plane billboard cloud) for LOD3/aerial views. |
| `CG-D06-B` | Automated Climb-Hold, Ledge & Affordance Extraction | `W274`, `W275`, `W276` | Benchmark `W276` (zero-voxel analytical dihedral creases, `< 8 ms`) against `W275` (`0.05 m` voxel capsule sweeps, `~65 ms`) for vault/cover markup; keep `W274` where rock/masonry micro-handholds are required. |
| `CG-D06-C` | Texture Compression & Normal Mip Filtering | `W281`, `W282`, `W283`, `W284` | Always enable `W282` (zero-cost vMF roughness baking) and `W284` (RDO before existing Zstd); benchmark `W281` (`astcenc` `5×5/6×6/8×8` RDO) against fixed blocks; opt into `W283` (LEAN/CLEAN) only for brushed/grooved hero materials. |
| `CG-D06-D` | Breakable Sub-Part Pre-Fracture & Collider Decomposition | `W266`, `W269`, `W270` | Pick `W266` (exact Laguerre/Voronoi) for clean manifold meshes and `W270` (`fTetWild` + METIS) only when input soups fail manifold healing; restrict `W269` (CoACD) strictly to non-walkable concave props/chassis (banned on walkable decks/ships). |

---

## 3. 50-Row Summary Table (`W251–W300`)

| ID | Source | Title | Verdict | Confidence | Evidence | Group |
|---|---|---|---|---|---|---|
| `W251` | `D06-01` | View-Sphere Silhouette-Weighted Attribute QEM Decimation | `SALVAGE` | `Proven / Safe` | `derived` | `CG-D06-A` |
| `W252` | `D06-03` | Volumetric Morphological-Closing HLOD Proxy Remesher | `SURVIVE` | `Proven / Safe` | `derived` | `CG-D06-A` |
| `W253` | `D06-04` | Curvature-Preserving Sloppy-QEM with Thin-Feature Inflation | `SALVAGE` | `Proven / Safe` | `derived` | `CG-D06-A` |
| `W254` | `D06-05` | Skinned-Mesh Bone-Influence-Preserving LOD Simplification | `SALVAGE` | `Proven / Safe` | `derived` | `None` |
| `W255` | `D06-06` | Per-LOD Material-Slot Merging & Draw-Call Collapse | `SALVAGE` | `Proven / Safe` | `derived` | `None` |
| `W256` | `D06-07` | Shadow-Only Caster Proxy Mesh Generation (Zero-UV, Single-Material) | `SALVAGE` | `Proven / Safe` | `derived` (BW/draws) / `guess` (ms) | `None` |
| `W257` | `D06-08` | Automated Smooth-Group & MikkTSpace Tangent-Space Welding with Hard-Edge Budget | `SURVIVE` | `Proven / Safe` | `derived` | `None` |
| `W258` | `D06-11` | Tight Convex-Cutout Polygon Trimming for Hemi-Octahedral Impostor Cards | `SURVIVE` | `Proven / Safe` | `derived` | `CG-D06-A` |
| `W259` | `D06-12` | Automated Multi-Plane Billboard-Cloud Baker with Greedy Plane-Cover Optimization | `SURVIVE` | `Strong Bet` | `derived` | `CG-D06-A` |
| `W260` | `D06-14` | Fast-Winding-Number Automatic `interior_mask` Extraction from Dirty Source Meshes | `SALVAGE` | `Proven / Safe` | `derived` | `None` |
| `W261` | `D06-15` | Automated `M419` 3D Solid Interior Cross-Section Material & Grain-Orientation Field Baker | `SURVIVE` | `Proven / Safe` | `derived` | `None` |
| `W262` | `D06-16` | Exact-Predicate Fracture-Cap UV Unwrapping & Seam-Locked Interior Face Tagging | `SURVIVE` | `Proven / Safe` | `derived` | `None` |
| `W263` | `D06-17` | Automated Opening/Portal (`AssetManifest::holes`) Flood-Fill Detector | `SURVIVE` | `Strong Bet` | `derived` | `None` |
| `W264` | `D06-18` | Automated 3-Depth Interior-Mapping Cubemap & Furniture-Card Baker (`PR #154` Pipeline) | `SALVAGE` | `Proven / Safe` | `derived` (VRAM) / `guess` (ms) | `None` |
| `W265` | `D06-19` | Cook-Time Ambient Occlusion, Cavity & Runoff-Streak Vertex/Texture Baker | `SALVAGE` | `Proven / Safe` | `derived` | `None` |
| `W266` | `D06-21` | Stress-Aligned Laguerre/Voronoi Pre-Fracture Slicer with Material Anisotropy | `SURVIVE` | `Proven / Safe` | `derived` | `CG-D06-D` |
| `W267` | `D06-22` | Automated Bond-Connectivity Graph Builder with Contact-Area & Shear-Strength Integration | `SURVIVE` | `Proven / Safe` | `derived` | `None` |
| `W268` | `D06-23` | Cook-Time Brick-4 Integrity Gate: Watertightness, Non-Floating & Contact-Gap Verification | `SURVIVE` | `Proven / Safe` | `derived` | `None` |
| `W269` | `D06-24` | CoACD Collision-Aware Convex Decomposition for Non-Walkable Concave Props | `SALVAGE` | `Proven / Safe` | `measured` | `CG-D06-D` |
| `W270` | `D06-25` | fTetWild Volumetric Tetrahedral Pre-Meshing for Dirty Artist Breakables | `SURVIVE` | `Strong Bet` | `measured` | `CG-D06-D` |
| `W271` | `D06-26` | Exact Mass, Center-of-Mass & Inertia-Tensor Integration per Sub-Part (Mirtich 1996) | `SURVIVE` | `Proven / Safe` | `derived` | `None` |
| `W272` | `D06-29` | Automated Static-to-Dynamic Collider Simplification & Chamfering (Anti-Snag Pass) | `SURVIVE` | `Proven / Safe` | `derived` | `None` |
| `W273` | `D06-30` | Automated Asymmetric Hull Buoyancy-Patch & Floodable-Compartment Decomposition (`HullFloat` Baker) | `SALVAGE` | `Proven / Safe` | `derived` | `None` |
| `W274` | `D06-31` | Robotics Friction-Cone & Force-Closure Climb-Hold / Handhold Extractor | `SURVIVE` | `Proven / Safe` | `derived` | `CG-D06-B` |
| `W275` | `D06-32` | Voxelized Humanoid Capsule-Sweep Vault-Ledge & Mantle-Clearance Graph | `SURVIVE` | `Proven / Safe` | `derived` | `CG-D06-B` |
| `W276` | `D06-33` | Analytical Dihedral-Crease & Convex-Edge Ledge/Cover Detector (Zero-Voxel) | `SURVIVE` | `Proven / Safe` | `derived` | `CG-D06-B` |
| `W277` | `D06-34` | Parametric Affordance Socket Schema & Naming-Convention Auto-Extractor | `SURVIVE` | `Proven / Safe` | `derived` | `None` |
| `W278` | `D06-35` | Automated Vehicle Wheel-Arch Clearance & SAE J1100 Suspension-Sweep Baker | `SURVIVE` | `Proven / Safe` | `derived` | `None` |
| `W279` | `D06-37` | Automated Aerodynamic Surface & Control-Surface Strip Extractor (`eng-aero` Baker) | `SURVIVE` | `Strong Bet` | `derived` | `None` |
| `W280` | `D06-38` | Automated Walkable-Deck & Carrier-Local NavMesh Sidecar Pre-Cooker | `SURVIVE` | `Proven / Safe` | `derived` | `None` |
| `W281` | `D06-41` | Per-Texture Rate-Distortion ASTC Block-Size Auto-Selector (`astcenc` `4×4`/`5×5`/`6×6`/`8×8`) | `SALVAGE` | `Proven / Safe` | `derived` | `CG-D06-C` |
| `W282` | `D06-42` | vMF / Toksvig Normal-Map Mip-Variance Baking into Roughness Mips | `SURVIVE` | `Proven / Safe` | `derived` | `CG-D06-C` |
| `W283` | `D06-43` | LEAN / CLEAN Anisotropic Normal-Covariance Mip Baking for Brushed/Grooved Materials | `SURVIVE` | `Strong Bet` | `derived` | `CG-D06-C` |
| `W284` | `D06-45` | Rate-Distortion Optimized (RDO) UASTC / BC7 Pre-Pass for Existing Zstd KTX2 Supercompression | `SALVAGE` | `Proven / Safe` | `measured` | `CG-D06-C` |
| `W285` | `D06-46` | Multi-Metric BC6H / ASTC-HDR Sky & Probe Baker with Fireflies/NaN Clamping | `SALVAGE` | `Proven / Safe` | `derived` | `None` |
| `W286` | `D06-47` | Visibility-Weighted OptCuts / `xatlas` Auto-Unwrapping & Gutter-Safe Atlas Packing | `SURVIVE` | `Proven / Safe` | `derived` | `None` |
| `W287` | `D06-49` | Offline Histogram-Preserving Stochastic Tile Pre-Cooker (Heitz & Neyret 2018) | `SALVAGE` | `Proven / Safe` | `derived` (cook/LUT) / `guess` (ms) | `None` |
| `W288` | `D06-51` | Fine-Grained Per-Stage Content-Addressed Merkle DAG (`blake3` Action Graph & Hermetic Tool Fingerprinting) | `SURVIVE` | `Proven / Safe` | `derived` | `None` |
| `W289` | `D06-52` | Hybrid Rust-Core (`tools/asset-cooker`) + Thin Node Orchestrator Bridge | `SURVIVE` | `Proven / Safe` | `derived` | `None` |
| `W290` | `D06-53` | Early-Cutoff Incremental Cook Rebuilds (Build Systems à la Carte) | `SURVIVE` | `Proven / Safe` | `derived` | `None` |
| `W291` | `D06-56` | Dual-Tier Cook Profiles (`--fast` Iteration vs `--ship` Exhaustive) with Strict Cache Namespacing | `SURVIVE` | `Proven / Safe` | `derived` | `None` |
| `W292` | `D06-57` | Declarative Cook Recipe Inheritance & Directory Glob Presets (`.cook.json` / `.cook.ron`) | `SALVAGE` | `Proven / Safe` | `derived` | `None` |
| `W293` | `D06-61` | Automated CAD/CAM Mesh-Health Diagnostic & Non-Destructive Auto-Healer Gate | `SURVIVE` | `Proven / Safe` | `derived` | `None` |
| `W294` | `D06-62` | Scale, Units, Pivot-Origin & Coordinate-Frame Sanity QA Gate | `SURVIVE` | `Proven / Safe` | `derived` | `None` |
| `W295` | `D06-63` | Exact 2D Sweep-Line UV Overlap, Inverted-Winding & Area-Stretch QA Gate | `SURVIVE` | `Proven / Safe` | `derived` | `None` |
| `W296` | `D06-64` | Texel-Density Uniformity & Per-Asset VRAM/Triangle Budget QA Gate | `SURVIVE` | `Proven / Safe` | `derived` | `None` |
| `W297` | `D06-65` | GD&T Asymmetric Collider-to-Visual Clearance & Penetration Envelope Gate | `SURVIVE` | `Proven / Safe` | `derived` | `None` |
| `W298` | `D06-66` | Exact Two-Sided Triangle-to-Triangle BVH Hausdorff Error Gate (`LOD0 ↔ LODk` & `Visual ↔ Collider`) | `SURVIVE` | `Proven / Safe` | `measured` | `None` |
| `W299` | `D06-67` | Automated Headless `load-check` + Turntable Contact-Sheet & Metric Gate | `SALVAGE` | `Proven / Safe` | `guess` | `None` |
| `W300` | `D06-68` | PBR Physical-Plausibility Albedo, Metallic & Normal-Length Histogram Gate | `SURVIVE` | `Proven / Safe` | `derived` | `None` |

---

## 4. Canonical Domain Entries (`W251–W300`)

### Section 4.1 — Silhouette-Preserving LODs, HLODs & Proxy Remeshing (`W251–W257`)

### W251 — View-Sphere Silhouette-Weighted Attribute QEM Decimation
- **Source Candidate:** `D06-01`
- **Critic Verdict:** `SALVAGE` (fixed inverted `min_screen_height` formula to satisfy `crates/eng-assets/src/check.rs:58`; noted `lods.mjs` currently only discovers pre-authored `_LOD*` nodes)
- **Provenance:** `[PRIOR-EVOLVED]` (advances `E265`/`F32` `meshoptimizer` basic simplification)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker/src/lods.mjs`, `crates/eng-assets/src/lib.rs` (`Lod`)
- **Competing Group:** `CG-D06-A`
- **Four-Customer Fit:** Preserves thin profiles across Siege crenellations/arrows, Flight airfoils/tailplanes, Road guardrails/antennas, and Sailing rigging/spars without manual vertex-weight painting.
- **Mechanism:** Live `tools/cooker/src/lods.mjs` currently only discovers pre-authored `_LOD*` node names and does not yet invoke geometry simplification. Extend it to call `meshoptimizer::simplifyWithAttributes` (`tools/cooker/package.json:21`): first rasterize the input mesh from 26 Fibonacci-sphere orthographic views (`256²` 1-bit silhouettes) in Node/WASM and mark vertices lying on external contour edges (`> 0` silhouette views) with `3.0×` position-quadric weight plus locked UV/material seams (`SimplifyLockBorder`). Compute per-LOD switch height directly from the Hausdorff geometric error $\varepsilon_{k+1}$ via $h_{\text{switch}, k+1} = \text{clamp}\left(\frac{\tau \cdot D_{\text{box}}}{\varepsilon_{k+1} \cdot H_{\text{ref}}}, 0.0, 20.0\right)$ for $\tau = 1.0\text{ px}$ at $H_{\text{ref}} = 960\text{ px}$, guaranteeing strictly decreasing `min_screen_height` in `[0.0, 20.0]` (`crates/eng-assets/src/check.rs:58`).
- **Cost & Evidence:** `derived` — 26 orthographic software silhouettes at `256²` on a 50k-tri mesh = $26 \times 50{,}000 \approx 1.3\text{M}$ triangle projections, taking $\sim 180\text{ ms}$ on 1 CPU core at cook time; runtime GPU cost `0.00 ms` (reduces LOD1/LOD2 triangle count by `60–80%` while keeping contour drift `< 1 px`).
- **ADR-010 & Guardrails:** Cook-time only; deterministic Fibonacci angles and sorted vertex-index tie-breaking guarantee byte-identical LOD buffers across runs; zero Bevy or game-specific vocabulary in `crates/`.

### W252 — Volumetric Morphological-Closing HLOD Proxy Remesher
- **Source Candidate:** `D06-03`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (computational geometry / mathematical morphology & medical iso-surface extraction)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker/src/lods.mjs`, `tools/cooker/src/cook.mjs`, `crates/eng-assets/src/lib.rs`
- **Competing Group:** `CG-D06-A`
- **Four-Customer Fit:** Merges multi-prop clusters into single-draw watertight HLODs for Siege encampments/gatehouses, Flight city blocks, Road strip-malls/interchanges, and Sailing harbours/ships-at-distance.
- **Mechanism:** Voxelize a group of source meshes onto a sparse signed-distance grid at cell size $h = 0.015 \cdot D_{\text{group}}$, apply morphological closing (dilate by $r = 1.5h$, erode by $r$) to seal sub-pixel slits/windows/railings that cause TBDR micro-triangle overdraw, extract a manifold surface via Dual Contouring with Hermite QEF normals, decimate to target budget (`500–2,000` tris), and ray-bake basecolor/normal/ORM from the source cluster into a single `512²` atlas.
- **Cost & Evidence:** `derived` — sparse $128^3$ grid with `~6%` active narrow-band voxels = `~125k` voxels $\times 16\text{ B} = 2.0\text{ MB}$ peak cook RAM; reduces a 40-draw-call harbour cluster to `1` draw call (`~0.18 ms → 0.01 ms` CPU submit on M1 Pro).
- **ADR-010 & Guardrails:** Cook-time HLOD sidecar; deterministic grid origin snapped to group AABB min; `0.00 ms` when cluster is close or culled; zero game-specific terms in `crates/`.

### W253 — Curvature-Preserving Sloppy-QEM with Thin-Feature Inflation
- **Source Candidate:** `D06-04`
- **Critic Verdict:** `SALVAGE` (replaced `ALPHA_MODE_BLEND` attenuation with hashed alpha / alpha-to-coverage `E276` or strictly `OPAQUE` `1.0 px` clamp to preserve Apple7 TBDR depth sorting)
- **Provenance:** `[NEW-LITERATURE]` (Kapoulkine `meshoptimizer` sloppy-simplifier + Lindstrom-Turk 2000 volume preservation)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker/src/lods.mjs`
- **Competing Group:** `CG-D06-A`
- **Four-Customer Fit:** Prevents thin struts, masts, wing tips, pikes, and light-poles from vanishing into sub-pixel aliasing at LOD2/LOD3 across Siege, Flight, Road, and Sailing.
- **Mechanism:** Detect thin cylindrical/planar features via principal-axis AABB aspect ratio (`min_extent / max_extent < 0.08`) or local medial-axis radius $r < 1.5\text{ px}$ at LOD switch distance. During LOD2/LOD3 cooking, replace vanishing thin tubes with width-clamped cross-quads or 3-sided prisms kept strictly `OPAQUE` at a clamped `1.0 px` minimum thickness at switch distance, or using hashed alpha / alpha-to-coverage (`E276`) scaled by $A_{\text{true}}/A_{\text{inflated}}$ — never `ALPHA_MODE_BLEND`, which breaks depth sorting and Apple7 TBDR opaque culling.
- **Cost & Evidence:** `derived` — 3-sided prism uses `6` triangles vs `24–48` for an 8-segment cylinder (`75–87%` triangle reduction) while eliminating 100% of silhouette dropout; cook overhead `< 15 ms` per asset.
- **ADR-010 & Guardrails:** Pure geometry cook pass; deterministic vertex placement; obeys `ADR-009` (no visual degradation at LOD0, graceful degradation at distance).

### W254 — Skinned-Mesh Bone-Influence-Preserving LOD Simplification
- **Source Candidate:** `D06-05`
- **Critic Verdict:** `SALVAGE` (removed bogus `tools/cooker/src/rig.mjs` target, which is ship spars/sails rigging; retargeted to `lods.mjs` + `poses.mjs`)
- **Provenance:** `[NEW-LITERATURE]` (Landreneau & Schaefer 2010; glTF `JOINTS_0`/`WEIGHTS_0` quadric coupling)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker/src/lods.mjs`, `tools/cooker/src/poses.mjs`
- **Competing Group:** `None`
- **Four-Customer Fit:** Auto-generates deformation-clean character, fauna, flag, crane, and articulated-vehicle LODs for Siege soldiers, Flight pilots/birds, Road pedestrians, and Sailing crew/sails.
- **Mechanism:** Extend the QEM attribute vector in `tools/cooker/src/lods.mjs` with top-4 normalized bone weights scaled by joint-rotation leverage ($\lambda_b = \|\mathbf{p} - \mathbf{j}_b\| \cdot \theta_{\max,b}$) so edge collapses across high-bend joints (knees, elbows, shoulders, articulated hitches) are penalized while rigid limb-midsection edges collapse freely. Re-normalize `WEIGHTS_0` to sum to `255` in `u8`, prune unused joints from the LOD skin inverse-bind matrix list, and verify deformed pose accuracy through existing `tools/cooker/src/poses.mjs` + `cooker-load-check`.
- **Cost & Evidence:** `derived` — 4 bone weights per vertex add 4 floats to the QEM error metric (`~1.4×` cook time vs unweighted QEM, `< 40 ms` for a 15k-tri character); runtime skinning vertex cost drops `70%` at LOD2 (`15k → 4.5k` verts).
- **ADR-010 & Guardrails:** Deterministic cook-time skinning LODs; zero simulation dependency; keeps `tools/cooker/src/poses.mjs` pose-check error `< 2 mm` across canonical test poses.

### W255 — Per-LOD Material-Slot Merging & Draw-Call Collapse
- **Source Candidate:** `D06-06`
- **Critic Verdict:** `SALVAGE` (replaced vertex-color roughness/metallic baking with `4×4` constant patches in the merged ORM atlas so standard Bevy `StandardMaterial` works with zero custom shader)
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker/src/lods.mjs`, `tools/cooker/src/textures.mjs`, `crates/eng-assets/src/lib.rs`
- **Competing Group:** `None`
- **Four-Customer Fit:** Cuts distant draw calls from `8–20` down to `1–2` across Siege siege-towers, Flight airframes, Road cars/trucks, and Sailing multi-material hulls.
- **Mechanism:** At LOD2+, automatically merge opaque primitives sharing the same PBR shader permutation (excluding double-sided foliage or transparent glass) into a single primitive by remapping UVs into a cooked per-LOD `512²` or `1024²` packed atlas. For sub-materials with texture variance `< 0.03`, bake their constant metallic/roughness scalars into `4×4` solid patches inside the merged ORM atlas (rather than vertex `COLOR_0`, which Bevy `StandardMaterial` multiplies only into `base_color`), keeping `100%` standard PBR with zero custom shader. Preserve separate draw calls only for alpha-blended or emissive sub-meshes.
- **Cost & Evidence:** `derived` — collapsing `12` opaque material slots to `1` at LOD2 saves `11` draw calls per instance; for `100` distant vehicles/ships/buildings, saves `1,100` draw calls (`~1.1 ms` CPU + state-change overhead on M1 Pro).
- **ADR-010 & Guardrails:** Deterministic atlas layout sorted by descending primitive area; `0.00 ms` at LOD0; zero game-specific material names in `crates/`.

### W256 — Shadow-Only Caster Proxy Mesh Generation (Zero-UV, Single-Material)
- **Source Candidate:** `D06-07`
- **Critic Verdict:** `SALVAGE` (accounted for `E077` `0 ms` sun-shadow measurement, retargeted to point-light 6-face shadow cubes `4.3 ms`, clamped inward offset to `min(2 mm, 0.25 * thickness)`, split `derived` BW/draws vs `guess` ms)
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker/src/lods.mjs`, `crates/eng-assets/src/lib.rs`, `crates/eng-bevy/src/scene.rs`
- **Competing Group:** `None`
- **Four-Customer Fit:** Directly targets Job 101's `4.3 ms` point-light 6-face shadow-cube bottleneck and high-draw-call multi-material scenes across Siege torches/battlements, Flight hangars, Road streetlights/cityscapes, and Sailing lanterns/hulls.
- **Mechanism:** Because `E077` (`docs/research/efficiency-500-review.md:105`) measured `0 ms` saved from sun-shadow culling alone, scope shadow proxies specifically to **point-light 6-face shadow cubes** (`4.3 ms` in Job 101) and multi-material caster collapse. Emit a dedicated `shadow_proxy` node in the glTF (referenced by `AssetManifest::shadow_proxy: Option<String>`): strip UVs, tangents, vertex colors, and sub-pixel trim, weld all opaque sub-meshes into `1` draw call, close open thin-shell backfaces so shadow bias never leaks light, and decimate aggressively to `15–25%` of LOD0 triangles with inward-biased QEM clamped to `min(2 mm, 0.25 × local_thickness)` so thin shells (`< 4 mm`) never invert.
- **Cost & Evidence:** `derived` (BW/draws) / `guess` (ms) — stripping attributes to position-only `12 B` verts and cutting shadow triangles by `75%` reduces shadow vertex-fetch bandwidth by `~85%` (`16 B → 12 B` × `0.25×` verts) and shadow draw calls by `~80%` (`derived`); GPU ms savings on M1 Pro point-light 6-face cubes are `guess` (**1-day falsification test:** benchmark `shadow_proxy` vs LOD0 casters in a 6-point-light `detailed_ship`/`boathouse` scene on M1 Pro).
- **ADR-010 & Guardrails:** Cook-time geometry; `0.00 ms` in simulation; deterministic clamped inward normal offset; never weakens visual fidelity at LOD0 (`ADR-009`).

### W257 — Automated Smooth-Group & MikkTSpace Tangent-Space Welding with Hard-Edge Budget
- **Source Candidate:** `D06-08`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (industrial CAD/CAM B-rep crease-angle reconstruction)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker/src/cook.mjs`, `tools/cooker/src/lods.mjs`
- **Competing Group:** `None`
- **Four-Customer Fit:** Eliminates bloated vertex counts (`3×` duplication from unindexed/flat-shaded CAD/AI-generated meshes) across Siege props, Flight cockpits, Road chassis, and Sailing fittings.
- **Mechanism:** Compute dihedral angles across shared topological edges, split normals only where $\theta > \theta_{\text{crease}}$ (default `42°`, or where UV island chirality flips), weld all other coincident vertices via spatial hash (`1e-5 m` tolerance), and run deterministic MikkTSpace tangent generation with `meshoptimizer::remapVertexBuffer` vertex-cache (ACMR `< 0.70`) and overdraw optimization.
- **Cost & Evidence:** `derived` — flat-shaded or AI-exported `.glb` meshes commonly carry `3.0×` vertex duplication; crease-welding reduces a 30k-tri mesh from `90,000` vertices (`1.44 MB`) to `~22,000` vertices (`352 KB`, `4.1×` reduction) in `< 35 ms` at cook time.
- **ADR-010 & Guardrails:** Pure cook-time vertex optimization; deterministic tie-breaking on vertex indices; verified by `< 1 mm` vertex drift check in `.report.json`.

---

### Section 4.2 — Impostors, Billboard Clouds, Cross-Section UV/Solid Masks (`M419`) & Interior Capping (`W258–W265`)

### W258 — Tight Convex-Cutout Polygon Trimming for Hemi-Octahedral Impostor Cards
- **Source Candidate:** `D06-11`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[PRIOR-EVOLVED]` (advances `E281`/`E282` hemi-octahedral impostors for Apple7 TBDR overdraw)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker/src/impostor.mjs` (new), `crates/eng-assets/src/lib.rs`
- **Competing Group:** `CG-D06-A`
- **Four-Customer Fit:** Eliminates transparent-quad TBDR overdraw for distant forests (Siege/Flight), roadside trees/poles (Road), and distant islands/ships (Sailing).
- **Mechanism:** After baking an $8\times 8$ or $12\times 12$ hemi-octahedral atlas (albedo+alpha, octahedral normal+roughness, normalized linear depth), union the alpha masks across all frames in UV space and compute a minimum-area 6-to-8-vertex convex cutout polygon (rotating calipers + edge-sliding area minimization) to replace the 2-triangle quad. Store the 8-vertex hull in the glTF impostor LOD so `discard` pixels drop by `40–65%` on Apple7 TBDR.
- **Cost & Evidence:** `derived` — a conical tree or ship silhouette fills `~42%` of its bounding square; an 8-vertex convex hull covers `~54%` vs `100%` for a quad, cutting alpha-test waste pixels by `46%` at the cost of only `+4` triangles (`6` tris vs `2`). Cook time `< 5 ms`.
- **ADR-010 & Guardrails:** Pure cook-time mesh + atlas metadata; deterministic rotating-calipers solver; zero runtime simulation dependency.

### W259 — Automated Multi-Plane Billboard-Cloud Baker with Greedy Plane-Cover Optimization
- **Source Candidate:** `D06-12`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (Décoret et al. 2003; modern 2021–2024 greedy alpha-card proxy baking for foliage & rigging)
- **Confidence:** `Strong Bet`
- **Target Crates:** `tools/cooker/src/impostor.mjs`, `crates/eng-assets/src/lib.rs`
- **Competing Group:** `CG-D06-A`
- **Four-Customer Fit:** Preserves 3D parallax and self-shadowing from top-down aerial angles (Flight) and oblique views (Siege trees, Road hedgerows, Sailing rigging/masts) where single-quad impostors flatten out.
- **Mechanism:** Sample candidate planes in Hough space (normal + offset) weighted by projected triangle area, greedily select `6–16` planes that cover `>= 92%` of source triangles within error threshold $\varepsilon$, project assigned triangles onto each plane's tight OBB, pack the resulting alpha-tested cards into a single `512²` BC7/ASTC atlas with `4 px` morphological dilation to prevent dark mip halos.
- **Cost & Evidence:** `derived` — `12` crossed billboard cards = `24` triangles (`1` draw call) vs `8,000` triangles for a hero tree (`99.7%` triangle reduction), with full 3D parallax from zenith (`90°`) to horizon (`0°`); cook time `~0.4 s` per asset.
- **ADR-010 & Guardrails:** Cook-time static mesh; deterministic Hough discretization; obeys `ADR-009` by triggering only at LOD3/impostor distance.

### W260 — Fast-Winding-Number Automatic `interior_mask` Extraction from Dirty Source Meshes
- **Source Candidate:** `D06-14`
- **Critic Verdict:** `SALVAGE` (corrected target from `holes.mjs` to `tools/cooker/src/mask.mjs` + `tools/asset-cooker/` Rust/WASM; noted `ship.mjs` currently builds `interior_mask`)
- **Provenance:** `[NEW-LITERATURE]` (Barill et al., SIGGRAPH 2018 *Fast Winding Numbers for Soups and Clouds*)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker/src/mask.mjs` (new), `tools/asset-cooker/` (Rust/WASM), `crates/eng-assets/src/lib.rs` (`MaskMesh`)
- **Competing Group:** `None`
- **Four-Customer Fit:** Generalizes `tools/cooker/src/ship.mjs`'s current ship-specific `interior_mask` builder to auto-generate watertight `MaskMesh` exclusion volumes (`eng-assets/src/lib.rs:50-78`) for Sailing hulls, Road tunnels/underpasses, Siege bunkers/cellars, and Flight hangars without hand-modeling a separate mask mesh.
- **Mechanism:** Evaluate the generalized dipole-accelerated winding number $w(\mathbf{x})$ over a sparse octree surrounding the source mesh inside `tools/asset-cooker/` (compiled Rust/WASM invoked by `tools/cooker/src/mask.mjs`, required for `~220 ms` `64³` Barnes-Hut throughput rather than plain V8 JS). Threshold at $w(\mathbf{x}) \ge 0.5$ after flood-filling from exterior infinity, extract the closed `MaskMesh` isosurface, and simplify to `< 400` triangles while verifying `MaskMesh::contains()` parity (`eng-assets/src/lib.rs:58`) against 4,096 interior/exterior test points.
- **Cost & Evidence:** `derived` — Barnes-Hut dipole tree in compiled Rust/WASM evaluates $w(\mathbf{x})$ in $O(\log N)$ per query; `64³` octree leaf evaluation on a 50k-tri mesh takes `~220 ms` at cook time; output `MaskMesh` (`300` tris $\approx 11\text{ KB}$ in RON) costs `0.00 ms` when outside its AABB.
- **ADR-010 & Guardrails:** Directly populates existing `AssetManifest::interior_mask`; deterministic octree traversal; verified by cook-time winding parity test.

### W261 — Automated `M419` 3D Solid Interior Cross-Section Material & Grain-Orientation Field Baker
- **Source Candidate:** `D06-15`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[PRIOR-EVOLVED]` (builds cook-time data for Round 2 `M419` 3D solid interior cross-section shading)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker/src/cook.mjs`, `crates/eng-assets/src/lib.rs`
- **Competing Group:** `None`
- **Four-Customer Fit:** Ensures broken timber beams (Sailing/Siege), shattered concrete/asphalt (Road/Siege), and torn composite/aluminum ribs (Flight) reveal authentic solid cross-sections instead of hollow paper shells.
- **Mechanism:** For each breakable sub-part, compute its principal inertial axis (PCA of volume inertia tensor) as the default anisotropic grain/rebar axis $\hat{\mathbf{g}}$, assign an `interior_material_id` from `.cook.json` material rules (e.g., `oak_heartwood`, `reinforced_concrete`, `layered_sandstone`), and bake a compact `16³` or `32³` 3D SDF/material-index brick (or analytical layered strata descriptor: outer bark/paint thickness $t_{\text{shell}}$, inner core material) into the cooked sidecar for `M419`'s triplanar cross-section shader.
- **Cost & Evidence:** `derived` — PCA inertia tensor over 2k triangles takes `< 1 ms`; analytical shell-thickness + grain-axis descriptor is `48 B` per sub-part (or `4 KB` for a `16³` `u8` material brick); runtime shader reads 1 uniform buffer with `0.00 ms` cost on unbroken parts.
- **ADR-010 & Guardrails:** Pure text/binary cook metadata; deterministic eigensolver with canonical sign convention; zero game-specific material names hardcoded in `crates/`.

### W262 — Exact-Predicate Fracture-Cap UV Unwrapping & Seam-Locked Interior Face Tagging
- **Source Candidate:** `D06-16`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (computational geometry — Shewchuk exact `orient3d` predicates + constrained 2D Delaunay triangulation)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker/src/fracture.mjs` (new), `crates/eng-assets/src/lib.rs`
- **Competing Group:** `None`
- **Four-Customer Fit:** Guarantees crack-free, distortion-free interior cap geometry on pre-fractured Siege stone walls, Road jersey barriers, Flight destructible hangars, and Sailing hull planks.
- **Mechanism:** When slicing a mesh along a fracture plane (or curved displacement surface), use exact floating-point predicates to clip intersected triangles, chain boundary half-edges into closed 2D planar loops (supporting holes/annuli via even-odd nesting), triangulate caps with constrained Delaunay triangulation, assign a dedicated `UV_1` planar projection scaled to exact world texel density (`px/m`) aligned with the part's grain axis, and tag cap triangles with vertex attribute `interior_flag = 1.0`.
- **Cost & Evidence:** `derived` — clipping and constrained Delaunay capping of a 50-vertex fracture loop takes `< 0.5 ms` per cut (`< 50 ms` for a 100-piece pre-fractured wall); `0` sliver triangles (`min_angle >= 20°`) and `0` T-junctions.
- **ADR-010 & Guardrails:** Deterministic exact predicates eliminate cross-platform floating-point split divergence; output is standard glTF geometry + RON manifest.

### W263 — Automated Opening/Portal (`AssetManifest::holes`) Flood-Fill Detector
- **Source Candidate:** `D06-17`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (computational topology — persistent homology / 3D tunnel-loop detection on voxel grids)
- **Confidence:** `Strong Bet`
- **Target Crates:** `tools/cooker/src/holes.mjs`, `crates/eng-assets/src/lib.rs` (`Hole`)
- **Competing Group:** `None`
- **Four-Customer Fit:** Generalizes ship-only `tools/cooker/src/holes.mjs` to auto-discover doors, windows, archways, gunports, and tunnel portals for Sailing water ingress (`eng-assets/src/lib.rs:36`), Siege breachable openings (`M452`), Road underpasses, and Flight hangar bays without manual box placement.
- **Mechanism:** Subtract the rasterized source mesh from its dilated `interior_mask` volume (`W260`), identify connected components of the boundary shell where exterior flood-fill penetrates into the interior cavity, fit minimal oriented/axis-aligned bounding boxes spanning inside-to-outside (`Hole { middle, half }`), and validate each with `Hole::check()` (`eng-assets/src/lib.rs:88`).
- **Cost & Evidence:** `derived` — BFS flood-fill on a `128³` 1-bit voxel grid (`256 KB`) visits `< 2.1M` voxels in `~18 ms` at cook time; produces exact `Hole` boxes with `0` manual authoring.
- **ADR-010 & Guardrails:** Emits existing `AssetManifest::holes` RON array; deterministic voxel ordering; zero runtime overhead beyond existing `Hole::contains()`.

### W264 — Automated 3-Depth Interior-Mapping Cubemap & Furniture-Card Baker (`PR #154` Pipeline)
- **Source Candidate:** `D06-18`
- **Critic Verdict:** `SALVAGE` (fixed `1024²` ASTC `6×6` VRAM math to `0.45 MB` base / `0.59 MB` mipmapped; split `derived` VRAM vs `guess` `0.08 ms` runtime)
- **Provenance:** `[PRIOR-EVOLVED]` (operationalizes `PR #154` GTA VI / Leonida 3-depth interior mapping inside `tools/cooker/`)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker/src/interiors.mjs` (new), `tools/sky-cooker/src/cube.rs`, `crates/eng-assets/src/lib.rs`
- **Competing Group:** `None`
- **Four-Customer Fit:** Turns simple 3D room templates into ultra-cheap window interiors for Road city blocks, Siege castle/town windows, Flight low-altitude cities, and Sailing stern galleries.
- **Mechanism:** Accept a lightweight `.glb` room kit (walls, floor, ceiling, 1 mid-depth furniture layer, 1 curtain/mullion layer) and offline-render (via headless `eng-shot` or software raytracer in `tools/cooker`) the 3 depth planes required by `PR #154`: depth `0.0` glass/curtain mask, depth `0.5` furniture card with dual-purpose opacity/HDR-emissive alpha, and depth `1.0` baked-lighting room cubemap, packing up to `4×4` room variants into a single `1024²` BC7/ASTC atlas + vertex-RGBA variety tags.
- **Cost & Evidence:** `derived` (VRAM) / `guess` (ms) — baking 16 room variants at `256²` each into a single `1024²` atlas = `1.0 MB` base (`1.33 MB` mipmapped) in BC7, or `ceil(1024/6)² × 16 B = 468 KB ≈ 0.45 MB` base (`0.59 MB` mipmapped) in ASTC `6×6` (`derived`); rendering a full city facade in `1` draw call at `~0.08 ms` on M1 Pro is `guess` (**1-day falsification test:** benchmark a 200-window city facade with `PR #154` shader on M1 Pro).
- **ADR-010 & Guardrails:** Cook-time atlas + RON metadata; deterministic camera rig; obeys `PR #154` pre-wrap `dpdx`/`dpdy` mip-seam invariance.

### W265 — Cook-Time Ambient Occlusion, Cavity & Runoff-Streak Vertex/Texture Baker
- **Source Candidate:** `D06-19`
- **Critic Verdict:** `SALVAGE` (packed AO/cavity/runoff/wind into custom glTF attribute `_WEATHERING` or `COLOR_1` instead of `COLOR_0`, so default Bevy `StandardMaterial` does not tint albedo green/blue)
- **Provenance:** `[PRIOR-EVOLVED]` (generalizes `PR #153` `cliffgen` vertex RGB AO/tone/runoff baking to all cooked assets)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker/src/cook.mjs`, `tools/cooker/src/surfaces.mjs`, `crates/eng-bevy/src/surface/`
- **Competing Group:** `None`
- **Four-Customer Fit:** Adds grounded weathering, crevice grime, and rain-runoff streaks to Siege masonry, Flight airframes, Road bridges/curbs, and Sailing hulls/decks without runtime SSAO cost.
- **Mechanism:** Cast 64 Halton-sequence hemisphere rays per vertex (or texel for lightmapped assets) against the asset's BVH to bake bent-normal AO, local mean curvature cavity, downward gravity-projected water-runoff streamlines from upward-facing ledges, and horizontal wind-exposure into a dedicated custom glTF vertex attribute (`_WEATHERING` or `COLOR_1`, `u8×4`) read exclusively by `eng-bevy/src/surface/` — never into `COLOR_0`, which would tint `base_color` green/blue under Bevy's default `StandardMaterial`.
- **Cost & Evidence:** `derived` — 64 rays × 20k vertices = `1.28M` BVH ray queries $\approx 160\text{ ms}$ on 4 CPU threads at cook time; `_WEATHERING` / `COLOR_1` packs into `4 B/vert` (`80 KB` for 20k verts) with `0.00 ms` runtime SSAO/weathering pass cost.
- **ADR-010 & Guardrails:** Deterministic Halton sequence; isolated custom glTF attribute preserves default `StandardMaterial` appearance; zero runtime simulation impact.

---

### Section 4.3 — Pre-Fractured Breakable Sub-Parts, Bond-Connectivity Graphs & Convex Colliders (`W266–W273`)

### W266 — Stress-Aligned Laguerre/Voronoi Pre-Fracture Slicer with Material Anisotropy
- **Source Candidate:** `D06-21`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (structural engineering FEA meshing & anisotropic brittle fracture mechanics)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker/src/fracture.mjs` (new), `crates/eng-assets/src/lib.rs`
- **Competing Group:** `CG-D06-D`
- **Four-Customer Fit:** Generates physically plausible breakable sub-parts from a single intact mesh — splintering wood planks (Sailing/Siege), brick-course masonry (Siege/Road), and sheet-metal/glass panels (Road/Flight) — with zero manual artist slicing.
- **Mechanism:** Scale the mesh temporarily by an anisotropic material tensor $\mathbf{S}$ (e.g. `(1, 1, 0.15)` for longitudinal wood grain, `(1, 2.5, 1)` for masonry courses (so inverse-scaling by `(1, 0.4, 1)` produces flat, `2.5:1` wide stone blocks rather than tall pillars)), seed sites via Poisson-disk + structural weak-plane bias (mortar joints, rib frames), clip the mesh against each cell's Laguerre Voronoi polyhedron using exact predicates (`W262`), and inverse-scale back to world space. Emit each piece as a named glTF node (`part_0001..N`) linked to `M401` `PartId`.
- **Cost & Evidence:** `derived` — 64-cell Voronoi clipping on a 4k-tri beam/wall = `64 × 12` half-space plane clips $\approx 120\text{ ms}$ at cook time; produces 64 watertight sub-parts ready for `0`-byte runtime untouched arena (`M408`).
- **ADR-010 & Guardrails:** Deterministic PRNG seed stored in `.cook.json`; exact-predicate clipping guarantees identical piece geometry across x86/ARM64; zero game-specific names in `crates/`.

### W267 — Automated Bond-Connectivity Graph Builder with Contact-Area & Shear-Strength Integration
- **Source Candidate:** `D06-22`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (structural engineering — discrete-element method / masonry limit-analysis bond graphs)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker/src/fracture.mjs`, `crates/eng-assets/src/lib.rs`
- **Competing Group:** `None`
- **Four-Customer Fit:** Populates `ENGINE-PLAN.md` Brick 4 bond graphs automatically for Siege walls/bridges, Sailing ship ribs/planks, Road guardrails/poles, and Flight destructible wings/hangars.
- **Mechanism:** For every pair of adjacent sub-parts $(i, j)$ whose AABBs overlap within tolerance $\delta = 2\text{ mm}$, compute the exact coplanar/near-coplanar contact polygon via 2D polygon clipping of opposing faces within normal angle $> 165^\circ$. Integrate contact area $A_{ij}$, centroid $\mathbf{c}_{ij}$, interface normal $\hat{\mathbf{n}}_{ij}$, and second moment of area $I_{ij}$ (bending resistance), then write `(part_a, part_b, area, centroid, normal, tensile_n, shear_n, bend_nm)` edges into `<name>.bonds.ron`.
- **Cost & Evidence:** `derived` — BVH broadphase on 128 sub-parts finds `~350` candidate pairs; exact face-pair polygon clipping takes `~45 ms` at cook time; `<name>.bonds.ron` is `~350 × 64 B ≈ 22 KB` text (`~14 KB` loaded in RAM), `0.00 ms` until a `Blow` hits.
- **ADR-010 & Guardrails:** Pure text RON sidecar (`AGENTS.md` Rule 4); sorted edge list `(min(a,b), max(a,b))` for deterministic simulation traversal (`ADR-010`).

### W268 — Cook-Time Brick-4 Integrity Gate: Watertightness, Non-Floating & Contact-Gap Verification
- **Source Candidate:** `D06-23`
- **Critic Verdict:** `SURVIVE` (reclassified `Competing Group` from `CG-D06-D` to `None`, since it is a verification gate rather than a fracturing/collider competitor)
- **Provenance:** `[NEW-CROSS-DOMAIN]` (manufacturing GD&T — assembly datum & clearance-stackup inspection)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker/src/qa.mjs` (new), `crates/eng-assets/src/check.rs`
- **Competing Group:** `None`
- **Four-Customer Fit:** Directly enforces `ENGINE-PLAN.md` Brick 4 ("checking watertightness, non-floating parts, contact gaps before breaking") across all breakable assets in Siege, Flight, Road, and Sailing.
- **Mechanism:** Run 4 hard cook-time assertions on every breakable assembly: (1) every sub-part has zero boundary edges (`edge_use_count == 2`) and positive signed volume (`> 1e-6 m³`); (2) BFS from anchor/ground-tagged parts (`is_anchor == true`) reaches `100%` of sub-parts (zero floating islands); (3) inter-part gap between bonded faces is `<= 1.5 mm` and interpenetration volume is `<= 0.5%` of smaller part; (4) static equilibrium check ensures every non-anchor component has a compressive/tensile load path to an anchor.
- **Cost & Evidence:** `derived` — half-edge topology check + BFS + pairwise gap audit on 200 sub-parts takes `< 90 ms` at cook time; prevents 100% of "exploding on spawn" or "floating brick" physics bugs before an asset ever reaches `eng-physics`.
- **ADR-010 & Guardrails:** Fails cook loudly with exact offending `PartId` and world coordinates in `.report.json`; deterministic; zero runtime cost.

### W269 — CoACD Collision-Aware Convex Decomposition for Non-Walkable Concave Props
- **Source Candidate:** `D06-24`
- **Critic Verdict:** `SALVAGE` (cited `tools/cooker/README.md:62` `85 s` / `19 cm` floor error on `test_ship`; banned CoACD on walkable decks/ships; scoped strictly to non-walkable concave props/chassis/archways with `<= 5k`-tri pre-decimation)
- **Provenance:** `[NEW-LITERATURE]` (Wei et al., SIGGRAPH 2022 *Approximate Convex Decomposition for 3D Meshes with Collision-Aware Concavity and Tree Search*)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker/src/colliders.mjs` (new), `tools/asset-cooker/`, `crates/eng-assets/src/lib.rs`, `crates/eng-physics/src/lib.rs`
- **Competing Group:** `CG-D06-D`
- **Four-Customer Fit:** Auto-generates tight, hollow-preserving convex-hull compounds for non-walkable concave props, Siege archways/gatehouses, Road vehicle frames/barriers, and Flight fuselage/wing pods (where single convex hulls seal openings).
- **Mechanism:** Live `tools/cooker/README.md:62` documents that CoACD on `test_ship` (threshold `0.05`) took `85 s`, produced `33` parts, and put walkable floors `19 cm` off (median), whereas analytical slabs take `0.2 s` within `2 cm`. Therefore, **ban CoACD on walkable decks and ships** (preserve `ship.mjs` analytical slabs). Scope CoACD strictly to non-walkable concave props, chassis, and archways: first pre-decimate the input proxy to `<= 5,000` triangles, run CoACD via `tools/asset-cooker` with $\tau \in [0.02, 0.08]$, a hard `<= 32` hull cap, and `< 3 s` cook cap, simplify each hull to `<= 32` vertices (Jolt optimal GJK/EPA hull size), verify `MAX_SHAPE_EXTENT = 2000.0 m` (`vendor/oxijolt/src/limits.rs:51`), and emit `Shape::Compound { parts: Vec<(Pose, Shape::Hull)> }` into `.model.ron`.
- **Cost & Evidence:** `measured` — Wei et al. SIGGRAPH 2022 Table 1 reports `~0.8–3.5 s` cook time for `<= 10k`-tri meshes at $\tau = 0.05$ with `3–5×` fewer hulls than V-HACD at equal Hausdorff accuracy (and `tools/cooker/README.md:62` confirms why `<= 5k`-tri pre-decimation and the walkable-deck ban are mandatory).
- **ADR-010 & Guardrails:** Emits existing `eng_physics::Shape::Compound` + `Shape::Hull`; deterministic cutting-plane search; respects `oxijolt` `MAX_EXPANDED_SUB_SHAPES = 1 << 20` (`limits.rs:61`).

### W270 — fTetWild Volumetric Tetrahedral Pre-Meshing for Dirty Artist Breakables
- **Source Candidate:** `D06-25`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (Hu et al., SIGGRAPH 2020 *Fast Tetrahedral Meshing in the Wild*)
- **Confidence:** `Strong Bet`
- **Target Crates:** `tools/cooker/src/fracture.mjs`, `tools/asset-cooker/`, `crates/eng-assets/src/lib.rs`
- **Competing Group:** `CG-D06-D`
- **Four-Customer Fit:** Turns non-manifold, self-intersecting, or AI-generated meshes into guaranteed-watertight breakable solids for Siege ruins, Flight destructible props, Road barriers, and Sailing wooden fittings.
- **Mechanism:** Wrap dirty input triangle soups in an envelope $\epsilon = 10^{-3} D_{\text{box}}$ via `fTetWild` (exact rational/floating-point hybrid insertion), extract the interior tetrahedra (`winding >= 0.5`), and partition the tet-mesh into breakable sub-parts via METIS k-way graph partitioning weighted by material weak planes. Extract boundary faces of each partition as guaranteed manifold, zero-gap sub-parts.
- **Cost & Evidence:** `measured` — Hu et al. SIGGRAPH 2020 benchmarks show `0.4–2.5 s` per 10k-tri dirty mesh on 4 cores with `100%` success rate on Thingi10K; runtime cost is identical to clean pre-fractured sub-parts (`0.00 ms` untouched).
- **ADR-010 & Guardrails:** Cook-time only; deterministic tet insertion order; guarantees Brick-4 watertightness by construction.

### W271 — Exact Mass, Center-of-Mass & Inertia-Tensor Integration per Sub-Part (Mirtich 1996)
- **Source Candidate:** `D06-26`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (computational mechanics — Mirtich exact polyhedral mass-property integration)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker/src/colliders.mjs`, `crates/eng-assets/src/lib.rs` (`center_of_mass`)
- **Competing Group:** `None`
- **Four-Customer Fit:** Eliminates hand-typed mass/CoM guesses and prevents wobbling or flipping debris/vehicles across Sailing hulls, Road cars, Flight airframes, and Siege masonry blocks.
- **Mechanism:** Integrate signed tetrahedral volumes and second-moment surface integrals (Mirtich's divergence-theorem algorithm in `f64`) over each closed sub-part multiplied by its `*.material.ron` density $\rho$ (`kg/m³`, converted via `KG_PER_UNIT = 10.0` in `eng-physics/src/units.rs:8`). Write exact `mass_kg`, `center_of_mass: DVec3`, and principal inertia diagonal + orientation quaternion into `.model.ron` / `.parts.ron`.
- **Cost & Evidence:** `derived` — single linear pass over $T$ triangles (`~30` FLOPs/tri); 50k triangles integrate in `< 2 ms` in `f64`; `0.00 ms` runtime cost while eliminating physics instability from wrong inertia ratios.
- **ADR-010 & Guardrails:** Pure `f64` deterministic summation (Neumaier compensated sum to eliminate order drift); populates existing `AssetManifest::center_of_mass`.

### W272 — Automated Static-to-Dynamic Collider Simplification & Chamfering (Anti-Snag Pass)
- **Source Candidate:** `D06-29`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (manufacturing CAD/CAM edge-chamfering & tolerance-guided de-featuring)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker/src/colliders.mjs`, `crates/eng-physics/src/lib.rs`
- **Competing Group:** `None`
- **Four-Customer Fit:** Prevents characters, tires, and sliding hulls from snagging on `2 mm` step-edges, door thresholds, or plank seams across Siege stairs, Road curbs/bridges, Flight runways, and Sailing decks.
- **Mechanism:** During collider cooking, detect upward-facing vertical steps of height $h \in [0.005, 0.08]\text{ m}$ on walkable/drivable surfaces and replace crisp $90^\circ$ lips with `35°` micro-ramps in the physics collider only (leaving the visual mesh crisp), weld coplanar faces within `0.5°`, and remove internal T-edges that cause Jolt active-edge ghost collisions (`EnhancedInternalEdgeRemoval` complement).
- **Cost & Evidence:** `derived` — coplanar face welding cuts static `MeshShape` triangle counts by `35–60%` (e.g., `12,000 → 5,400` tris) in `< 25 ms` cook time; eliminates wheel/capsule snagging with `0.00 ms` runtime cost.
- **ADR-010 & Guardrails:** Cook-time collider geometry only; deterministic welding tolerance; verified by Hausdorff QA gate (`W298`).

### W273 — Automated Asymmetric Hull Buoyancy-Patch & Floodable-Compartment Decomposition (`HullFloat` Baker)
- **Source Candidate:** `D06-30`
- **Critic Verdict:** `SALVAGE` (acknowledged `tools/cooker/src/ship.mjs:361-575` already computes single-hull `HullFloat` columns/slices and 20°-heel `GM`; narrowed scope to asymmetric hulls + bulkhead-partitioned floodable compartments)
- **Provenance:** `[NEW-CROSS-DOMAIN]` (naval architecture — Bonjean hydrostatic curves & compartment subdivision)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker/src/ship.mjs`, `tools/cooker/src/cook.mjs`, `crates/eng-assets/src/lib.rs` (`float: Option<HullFloat>`)
- **Competing Group:** `None`
- **Four-Customer Fit:** Extends `ship.mjs`'s existing single-hull buoyancy baker to arbitrary asymmetric buoyant bodies (Flight seaplane twin-floats, Road amphibious vehicles, Siege pontoons/barrels) and multi-compartment floodable Sailing hulls.
- **Mechanism:** Live `tools/cooker/src/ship.mjs:361-575` already computes symmetric single-hull `HullFloat` columns/slices, `centerOfMass`, `metacentricHeight`, and fails cooking if the 20°-heel righting arm `<= 0`. Generalize this baker to arbitrary asymmetric closed hulls (`W260`) by slicing along $N$ longitudinal stations and $M$ waterline drafts per watertight compartment (partitioned by internal bulkheads), integrating displaced volume $V_c(z)$, center of buoyancy $\mathbf{b}_c(z)$, and waterplane inertia $I_{xx,c}, I_{yy,c}$ per compartment, and emitting per-compartment floodable `HullFloat` patches + damaged-stability (`GM > 0`) report into `.model.ron`.
- **Cost & Evidence:** `derived` — 32 longitudinal × 16 draft slices on a 20k-tri hull = `~40 ms` at cook time; produces `32–64` compartment buoyancy patches (`~3 KB` RON) and catches unstable/capsizing hull designs at cook time before simulation.
- **ADR-010 & Guardrails:** Populates existing `AssetManifest::float` (`crates/eng-assets/src/lib.rs:31`); deterministic `f64` integration; zero game-specific ship classes in `crates/`.

---

### Section 4.4 — Automated Affordances: Climb Holds, Vault Ledges, Cover Edges & Vehicle/Aero Metadata (`W274–W280`)

### W274 — Robotics Friction-Cone & Force-Closure Climb-Hold / Handhold Extractor
- **Source Candidate:** `D06-31`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (robotics grasp planning — Coulomb friction-cone & antipodal/support grasp-wrench synthesis)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker/src/affordances.mjs` (new), `crates/eng-assets/src/lib.rs`
- **Competing Group:** `CG-D06-B`
- **Four-Customer Fit:** Auto-extracts climbable handholds and footholds on Siege castle walls/cliffs, Sailing hull strakes/shrouds/masts, Road concrete/rock embankments, and Flight rugged landing terrain (`LATER.md`) with zero manual markup.
- **Mechanism:** Sample surface edges and ridges at `0.10 m` spacing, evaluate local top-surface normal $\hat{\mathbf{n}}_t$ and vertical wall normal $\hat{\mathbf{n}}_w$, and test static friction-cone equilibrium for a downward body load ($\mu \ge 0.6$, ledge depth $d \ge 0.04\text{ m}$, upward slope $\le 25^\circ$, finger-clearance recess $\ge 0.03\text{ m}$). Merge collinear holds into directed `ClimbEdge { p0, p1, wall_normal, depth_m, grip_quality, part_id }` records in `<name>.affordances.ron` linked to `PartId` so holds vanish automatically when a brick breaks.
- **Cost & Evidence:** `derived` — scanning `10,000` surface edges + 4 local clearance rays per candidate = `40k` BVH queries (`~35 ms` at cook time); emits `~80–300` merged climb edges (`~12 KB` RON); `0.00 ms` runtime cost until a character enters climb-search radius.
- **ADR-010 & Guardrails:** Pure text RON sidecar; deterministic spatial-sort ID assignment; links to `PartId` for destruction consistency; zero game-specific climb verbs in `crates/`.

### W275 — Voxelized Humanoid Capsule-Sweep Vault-Ledge & Mantle-Clearance Graph
- **Source Candidate:** `D06-32`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (Ubisoft/Naughty Dog GDC 2016–2023 automated parkour/traversal markup via voxelized capsule-clearance sweeps)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker/src/affordances.mjs`, `crates/eng-assets/src/lib.rs`
- **Competing Group:** `CG-D06-B`
- **Four-Customer Fit:** Auto-detects vaultable walls/fences/gunwales and mantleable ledges across Siege parapets, Road jersey barriers/hoods, Sailing bulwarks/hatches, and Flight catwalks (`LATER.md`).
- **Mechanism:** Voxelize the asset's physics collider at `0.05 m` resolution, locate horizontal top strips at height $h \in [0.6, 2.4]\text{ m}$ above adjacent walkable surfaces, and run 3D morphological capsule-clearance tests (`r = 0.30 m`, `h = 1.75 m` standing, `0.95 m` crouch) on both entry and exit sides. Classify each strip as `Vault` (clear both sides, thickness $\le 0.8\text{ m}$), `Mantle` (clear top landing), or `Drop` and emit polyline affordances into `<name>.affordances.ron`.
- **Cost & Evidence:** `derived` — `0.05 m` voxel grid over a `16×8×16 m` structure = `320×160×320` 1-bit occupancy (`2.0 MB`), separable 3D Minkowski capsule erosion runs in `~65 ms` on 1 CPU core; `0.00 ms` runtime cost when unqueried.
- **ADR-010 & Guardrails:** Deterministic voxel coordinates; parametric capsule dimensions read from `.cook.json` (supports arbitrary actor sizes, not hardcoded to one character); zero Bevy in `eng-assets`.

### W276 — Analytical Dihedral-Crease & Convex-Edge Ledge/Cover Detector (Zero-Voxel)
- **Source Candidate:** `D06-33`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (computational geometry — half-edge dihedral-ridge & visibility-sector extraction)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker/src/affordances.mjs`, `crates/eng-assets/src/lib.rs`
- **Competing Group:** `CG-D06-B`
- **Four-Customer Fit:** Fast, exact-geometry extraction of low/high cover edges, lean-out corners, and firing slits for Siege battlements, Road vehicles/barriers, Sailing gunwales/capstans, and Flight bunkers (`LATER.md`).
- **Mechanism:** Traverse the physics collider's half-edge mesh directly: identify vertical convex silhouette edges (dihedral $\ge 75^\circ$, height $\ge 0.8\text{ m}$) for corner-peek cover and horizontal convex top edges (upper normal $n_y > 0.85$, side normal $|n_y| < 0.25$) for low cover (`0.8–1.3 m`) vs high cover (`> 1.5 m`). Verify 1-metre stand/crouch clearance via 6 BVH rays and merge collinear segments within `5°` into `CoverEdge` records.
- **Cost & Evidence:** `derived` — linear $O(E)$ pass over `5,000` collider edges + `~1,200` BVH rays takes `< 8 ms` at cook time (`8×` faster than voxel sweep, zero voxelization memory); emits `< 4 KB` RON per asset.
- **ADR-010 & Guardrails:** Deterministic edge-order traversal; zero voxel quantization artifacts on angled walls; `0.00 ms` runtime overhead when untouched.

### W277 — Parametric Affordance Socket Schema & Naming-Convention Auto-Extractor
- **Source Candidate:** `D06-34`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker/src/manifest.mjs`, `crates/eng-assets/src/lib.rs` (`Socket`)
- **Competing Group:** `None`
- **Four-Customer Fit:** Standardizes zero-code socket extraction from glTF empties/nodes across Sailing (`mount_*`, `rig_*`, `seat_*`), Road (`wheel_*`, `door_*`, `tow_*`), Flight (`pylon_*`, `gear_*`, `intake_*`), and Siege (`ladder_*`, `hinge_*`, `banner_*`).
- **Mechanism:** Extend `AssetManifest::sockets` (`crates/eng-assets/src/lib.rs:38, 99`) with typed `SocketKind` metadata parsed from glTF node extras/prefixes (e.g., `affordance: { kind, radius, axis_limits, attach_part_id }`), validate forward `-Z` / up `+Y` orthonormal basis and non-penetration into sibling colliders at cook time, and bind every socket to its parent `PartId` so detaching a door, wing, or mast automatically disables its child sockets.
- **Cost & Evidence:** `derived` — single glTF node-tree pass (`< 1 ms` cook time); `~80 B` per socket in RON; `0.00 ms` runtime overhead.
- **ADR-010 & Guardrails:** Pure data-driven RON schema; uses generic physical kinds (`Hinge`, `WheelHub`, `Grip`, `Seat`, `Hardpoint`, `Anchor`) with zero game-specific nouns in `crates/`.

### W278 — Automated Vehicle Wheel-Arch Clearance & SAE J1100 Suspension-Sweep Baker
- **Source Candidate:** `D06-35`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (automotive CAD/packaging — SAE J1100 jounce/rebound/steer tire-envelope sweeps)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker/src/vehicle.mjs` (new), `crates/eng-assets/src/lib.rs`
- **Competing Group:** `None`
- **Four-Customer Fit:** Auto-extracts exact wheel radius, width, hub pose, max steering lock, and jounce/rebound suspension travel for Road cars/trucks, Flight landing gear, and Siege wheeled carriages/cannons — feeding Round 2's save-safe `M355` vehicle rig directly.
- **Mechanism:** Detect wheel sub-meshes by node tag or cylindrical PCA fit (aspect ratio + radial symmetry), measure tire radius $R$ and width $W$, then sweep the wheel cylinder vertically and across steer angles $\delta \in [-45^\circ, +45^\circ]$ against the chassis collider BVH to compute exact collision-free `max_compression_m`, `max_droop_m`, and `max_steer_rad` without clipping fenders. Emit `<name>.vehicle.ron` ready for `M355` raycast/constraint wheels.
- **Cost & Evidence:** `derived` — 20 vertical × 9 steer-angle cylinder-vs-BVH overlap checks per wheel (`4 wheels × 180 = 720` queries) take `< 25 ms` at cook time; guarantees zero fender-clipping bugs on spawn and eliminates manual suspension-limit tuning.
- **ADR-010 & Guardrails:** Directly feeds save-safe `M355` (zero Jolt `Vehicle` UB trap `W7`); deterministic sweep sampling; zero game-specific vehicle brands/classes in `crates/`.

### W279 — Automated Aerodynamic Surface & Control-Surface Strip Extractor (`eng-aero` Baker)
- **Source Candidate:** `D06-37`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (aerospace conceptual design — Vortex Lattice / Blade-Element panel discretization)
- **Confidence:** `Strong Bet`
- **Target Crates:** `tools/cooker/src/aero.mjs` (new), `crates/eng-assets/src/lib.rs`
- **Competing Group:** `None`
- **Four-Customer Fit:** Auto-generates lifting/drag surface panels (`area`, `chord`, `span`, `normal`, `center_of_pressure`, `hinge_axis`) for Flight wings/ailerons/rotors, Sailing sails/rudders/keels, Road spoilers/underbodies, and Siege banners/windmills feeding `M251–M300` `eng-aero`.
- **Mechanism:** Identify thin planar/cambered sub-meshes (medial thickness $< 0.12 \times \text{chord}$), slice spanwise into `4–12` blade-element strips, compute each strip's projected area, local mean-camber normal, quarter-chord aerodynamic center, and (for hinged child nodes) control-surface deflection axis, writing `<name>.aero.ron`.
- **Cost & Evidence:** `derived` — spanwise slicing of 6 lifting surfaces (10k tris) takes `< 20 ms` at cook time; emits `~24–48` aero panels (`~4 KB` RON); runtime evaluation in `eng-aero` is `< 0.02 ms/vehicle`.
- **ADR-010 & Guardrails:** Pure text RON sidecar; deterministic `f64` strip integration; zero Bevy or game-specific aircraft/ship names in `crates/`.

### W280 — Automated Walkable-Deck & Carrier-Local NavMesh Sidecar Pre-Cooker
- **Source Candidate:** `D06-38`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[PRIOR-EVOLVED]` (pre-cooks static local NavMesh input for Round 2 `M207` carrier-local NavMesh)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker/src/nav.mjs` (new), `crates/eng-assets/src/lib.rs`
- **Competing Group:** `None`
- **Four-Customer Fit:** Pre-bakes local walkable polygons and off-mesh stair/ladder links directly inside movable or static models — Sailing ship decks/holds, Siege towers/gatehouses, Road multi-story buildings/ferries, and Flight carrier decks.
- **Mechanism:** Run a deterministic 2.5D heightfield contour-and-polygon extractor (Recast-equivalent in pure Rust/WASM) in the asset's **local model space** (`max_slope = 42°`, `step_height = 0.35 m`, `agent_radius = 0.32 m`, `headroom = 1.85 m`), tag each nav-polygon with its underlying `PartId` (so destroying a deck plank invalidates only affected polygons), and emit `<name>.nav.ron`.
- **Cost & Evidence:** `derived` — local `0.15 m` voxelization of a `40×12×12 m` ship or tower = `267×80×80 = 1.7M` cells, cooking in `~110 ms`; outputs `~150–400` convex nav-polys (`~18 KB` RON), eliminating `100%` of load-time NavMesh building.
- **ADR-010 & Guardrails:** Local-space RON sidecar; deterministic polygon winding; links directly to `M207` carrier-local navigation and `PartId` destruction (`ADR-010`).

---

### Section 4.5 — Channel-Tuned Texture Cooking (ASTC/BC7/BC6H), Normal Mip-Variance & Atlas Packing (`W281–W287`)

### W281 — Per-Texture Rate-Distortion ASTC Block-Size Auto-Selector (`astcenc` `4×4`/`5×5`/`6×6`/`8×8`)
- **Source Candidate:** `D06-41`
- **Critic Verdict:** `SALVAGE` (required adding native `astcenc` since live `encode-worker.mjs` UASTC only emits `4×4`; required updating `textures.mjs:100-103,137,159-162` hardcoded `4×4` DFD/padding; noted `ASTC 4×4 == BC7 == 1 B/px`; added coarse-to-fine early exit)
- **Provenance:** `[PRIOR-EVOLVED]` (advances `E252`/`F34` fixed block sizes via perceptual RDO selection)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker/src/textures.mjs`, `tools/cooker/src/encode-worker.mjs`, `tools/asset-cooker/`
- **Competing Group:** `CG-D06-C`
- **Four-Customer Fit:** Cuts UMA VRAM and memory bandwidth on Apple M1 Pro by `40–65%` across Siege, Flight, Road, and Sailing textures without manually picking ASTC block sizes per asset.
- **Mechanism:** Live `tools/cooker/src/encode-worker.mjs` uses `basis_encoder.js` UASTC, which transcodes ONLY to `ASTC 4×4` (`1.0 B/px` — `0%` bandwidth savings vs `BC7` per `efficiency-500-review.md:40`), and `tools/cooker/src/textures.mjs:100-103, 137, 159-162` hardcode `4×4` padding and `texelBlockDimension: [3, 3, 0, 0]`. Add native `astcenc` (invoked via `tools/asset-cooker/` or worker binary) and generalize `textures.mjs` KTX2 DFD block dimensions and non-4×4 padding. For each texture role (`albedo`, `normal`, `orm`, `emissive`, `mask`), evaluate coarse-to-fine (`8×8` = `2.0 bpp` → `6×6` = `3.56 bpp` → `5×5` = `5.12 bpp` → `4×4` = `8.0 bpp`) with perceptual channel weights (`-cw 1 1 1 0` for opaque albedo, `-normal` angular-error metric for normals) and **early-exit** on the first block size meeting the role's quality floor (`ΔE2000_p99 <= 1.8` for albedo, angular error `p99 <= 1.2°` for normals).
- **Cost & Evidence:** `derived` — a `1024²` mipmapped texture takes `1.33 MB` at `ASTC 4×4` (identical to `BC7`), `0.85 MB` at `5×5`, `0.59 MB` at `6×6`, and `0.33 MB` at `8×8`; coarse-to-fine auto-selection of `6×6`/`8×8` for low-frequency diffuse/ORM maps cuts total Apple7 texture VRAM by `~55%` and M1 Pro texture-cache misses proportionally. Cook time `~0.4–1.2 s` per texture (cached by content hash).
- **ADR-010 & Guardrails:** Writes standard KTX2 inside `.astc.glb` (`AssetManifest::gltf_path_astc`); deterministic `astcenc` flags; obeys `ADR-009` (no visible degradation at highest quality).

### W282 — vMF / Toksvig Normal-Map Mip-Variance Baking into Roughness Mips
- **Source Candidate:** `D06-42`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (Kaplanyan et al. 2016; Hill et al. 2020 *Specular AA via vMF Normal-Distribution Filtering*)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker/src/mips.mjs`, `tools/cooker/src/textures.mjs`
- **Competing Group:** `CG-D06-C`
- **Four-Customer Fit:** Eliminates shimmering specular aliasing on distant corrugated roofs/asphalt (Road), wet ship planks/brass (Sailing), armor/stonework (Siege), and riveted airframes (Flight) at `0.00 ms` runtime shader cost.
- **Mechanism:** Upgrade `tools/cooker/src/mips.mjs:82-84` so that instead of averaging normal maps independently from roughness maps, mip generation fits a von Mises-Fisher (vMF) lobe to the $2\times 2$ (or $4\times 4$ Kaiser) child normal distributions: compute mean resultant length $r = \|\frac{1}{N}\sum \hat{\mathbf{n}}_i\| \in (0, 1]$, derive normal variance $\kappa^{-1} = \frac{1-r}{r}$, and fold it into the corresponding mip level of the GGX roughness channel via $\alpha_{\text{new}}^2 = \min\left(1.0, \alpha_{\text{old}}^2 + \frac{2(1-r)}{r}\right)$ before ASTC/BC7 encoding.
- **Cost & Evidence:** `derived` — exact closed-form arithmetic per mip texel (`~12` FLOPs/texel); `1024²` mipchain filters in `< 15 ms` in Node/Rust; **runtime GPU cost is `0.00 ms`** (standard trilinear ORM fetch) while eliminating specular fireflies on Apple7 TBDR and RTX 4090.
- **ADR-010 & Guardrails:** Pure cook-time mip filter; deterministic float32 evaluation; zero runtime shader complexity added.

### W283 — LEAN / CLEAN Anisotropic Normal-Covariance Mip Baking for Brushed/Grooved Materials
- **Source Candidate:** `D06-43`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (Olano & Baker 2010 LEAN; Dupuy et al. 2013/2017 LEADR/CLEAN anisotropic normal-map filtering)
- **Confidence:** `Strong Bet`
- **Target Crates:** `tools/cooker/src/mips.mjs`, `tools/cooker/src/textures.mjs`, `crates/eng-bevy/src/surface/`
- **Competing Group:** `CG-D06-C`
- **Four-Customer Fit:** Preserves directional anisotropic sheen across grooved timber planks (Sailing), brushed metal fuselages (Flight), tire-grooved asphalt (Road), and woven fabric/chainmail (Siege) at grazing angles and distant mips.
- **Mechanism:** Convert tangent-space normals $\mathbf{n}=(n_x, n_y, n_z)$ to slopes $\mathbf{s}=(n_x/n_z, n_y/n_z)$ and filter the 5 linear moments $(s_x, s_y, s_x^2, s_y^2, s_x s_y)$ down the mip chain, packing the symmetric $2\times 2$ covariance matrix $(\sigma_{xx}, \sigma_{yy}, \sigma_{xy})$ into an optional BC7/ASTC-5×5 anisotropic-roughness map (`aniso_cov`) for materials tagged `anisotropic: true` in `.cook.json`.
- **Cost & Evidence:** `derived` — adds 1 `512²` BC7/ASTC-5×5 covariance map (`256 KB` / `164 KB`) only for opted-in anisotropic materials (`0.00 ms` and `0 B` for isotropic materials); mip-filtering takes `< 20 ms` at cook time.
- **ADR-010 & Guardrails:** Opt-in per material; deterministic slope-moment mip downsampling; zero simulation impact.

### W284 — Rate-Distortion Optimized (RDO) UASTC / BC7 Pre-Pass for Existing Zstd KTX2 Supercompression
- **Source Candidate:** `D06-45`
- **Critic Verdict:** `SALVAGE` (acknowledged `tools/cooker/src/textures.mjs:131-132` already applies `KHR_SUPERCOMPRESSION_ZSTD`; scoped strictly to enabling `basis_encoder` `setRDOUASTC` or `bc7enc_rdo` prior to existing Zstd)
- **Provenance:** `[NEW-LITERATURE]` (Geldreich 2020–2024 `bc7enc_rdo` / Basis Universal `setRDOUASTC`)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker/src/textures.mjs`, `tools/cooker/src/encode-worker.mjs`
- **Competing Group:** `CG-D06-C`
- **Four-Customer Fit:** Shrinks cooked asset bundle size and SSD-to-RAM streaming I/O by `40–60%` for massive Flight/Road/Sailing/Siege worlds while keeping GPU decode `100%` native hardware BC7/ASTC (`0.00 ms` transcoding).
- **Mechanism:** Live `tools/cooker/src/textures.mjs:131-132` already wraps KTX2 payloads in `KHR_SUPERCOMPRESSION_ZSTD` (`zlib.zstdCompressSync`), but encodes raw un-RDO blocks. Enable Lagrangian rate-distortion optimization ($\min D + \lambda R$, with $\lambda$ tuned per texture role so PSNR drop is `< 0.4 dB`) via `basis_encoder` `setRDOUASTC` (zero new dependency in `encode-worker.mjs`) or `bc7enc_rdo` prior to the existing Zstd pass to increase endpoint/index symbol repetition across adjacent blocks. On load, Zstd decompresses directly into DMA staging memory at `> 1.2 GB/s` on M1 Pro.
- **Cost & Evidence:** `measured` — published `bc7enc_rdo` benchmarks show `38–55%` smaller Zstd-compressed BC7 files (`8 bpp → 3.6–4.9 bpp` on disk) at `< 0.35 dB` PSNR loss; Zstd decode at `1.2 GB/s` unpacks a `1 MB` texture in `0.83 ms`.
- **ADR-010 & Guardrails:** Standard KTX2 + existing Zstd; deterministic encoder threads (fixed block-order submission); zero runtime GPU overhead.

### W285 — Multi-Metric BC6H / ASTC-HDR Sky & Probe Baker with Fireflies/NaN Clamping
- **Source Candidate:** `D06-46`
- **Critic Verdict:** `SALVAGE` (fixed `256²×6` `RGBA16F` mipchain size to `4.19 MB` from `2.67 MB`; noted `tools/sky-cooker/README.md:25` already runs `BC6H` on Macs)
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/sky-cooker/src/bc6h.rs`, `tools/sky-cooker/src/ktx2.rs`, `tools/cooker/src/textures.mjs`
- **Competing Group:** `None`
- **Four-Customer Fit:** Extends `tools/sky-cooker/src/bc6h.rs` (which already runs `BC6H` on Macs, Windows, and Linux per `tools/sky-cooker/README.md:25`) with paired Apple-native `ASTC_HDR_6x6` output and log-luminance error weighting for crisp sun-discs, night stars, and indoor HDR reflection probes across Flight, Sailing, Siege, and Road.
- **Mechanism:** Unify `tools/sky-cooker` HDR encoding to emit both `BC6H_UFLOAT16` (desktop) and `ASTC_HDR_6x6` (Apple7 UMA) from a single float16 cubemap/equirectangular source, clamping `NaN`/`Inf` and negative lobes, applying log-domain perceptual weights ($\log_2(1 + L)$) so dark night skies don't band while bright sun discs (`> 1000` nits) don't blow out adjacent blocks, and pre-filtering GGX specular mip chains with solid-angle importance sampling.
- **Cost & Evidence:** `derived` — a `256²×6` HDR cubemap with full mipchain = `4.19 MB` in `RGBA16F`, `0.53 MB` in `BC6H` (`8 bpp`), and `0.24 MB` in `ASTC_HDR_6x6` (`3.56 bpp` — `17.7×` smaller than `RGBA16F` and `2.2×` smaller than `BC6H` on M1 Pro UMA); cook time `< 0.6 s` in Rust.
- **ADR-010 & Guardrails:** Deterministic importance-sampling Hammersley sequence in `tools/sky-cooker`; pure Rust; zero Bevy dependency.

### W286 — Visibility-Weighted OptCuts / `xatlas` Auto-Unwrapping & Gutter-Safe Atlas Packing
- **Source Candidate:** `D06-47`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (Li et al., SIGGRAPH 2018 *OptCuts*; `xatlas` chart packing with mip-safe dilation gutters)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker/src/cook.mjs`, `tools/cooker/src/textures.mjs`
- **Competing Group:** `None`
- **Four-Customer Fit:** Eliminates manual UV unwrapping and mip-bleed seams on procedural, AI-generated, or HLOD-baked meshes across Siege, Flight, Road, and Sailing.
- **Mechanism:** When a source mesh lacks UVs or fails the UV-overlap/stretch QA gate (`W295`), automatically parameterize it with distortion-bounded chart cutting (`stretch <= 1.25`, `overlap == 0`), weight chart area by world-space surface area × exterior visibility (`W251`), pack charts with exact `8 px` minimum gutter (guaranteed seam-free down to mip 3) aligned to `4×4`/`6×6` compression-block boundaries, and apply Euclidean-distance-field bleed dilation into gutters.
- **Cost & Evidence:** `derived` — block-aligned `8 px` gutters waste `< 4%` of a `1024²` atlas while eliminating 100% of cross-chart ASTC/BC7 color bleed; `xatlas` parameterization of a 20k-tri mesh runs in `~0.8 s` at cook time.
- **ADR-010 & Guardrails:** Deterministic chart ordering; zero runtime overhead; enforces texel-density uniformity (`W296`).

### W287 — Offline Histogram-Preserving Stochastic Tile Pre-Cooker (Heitz & Neyret 2018)
- **Source Candidate:** `D06-49`
- **Critic Verdict:** `SALVAGE` (clarified LUT format as `256×1 RGBA8` `1 KB` or `256×3 u16` `1.5 KB`; hooked into existing `surfaces.mjs:21` `look.untile`; split `derived` cook/LUT vs `guess` `0.08 ms` runtime)
- **Provenance:** `[NEW-LITERATURE]` (Heitz & Neyret, SIGGRAPH 2018 *High-Performance By-Example Noise using a Histogram-Preserving Blending Operator*)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker/src/surfaces.mjs`, `tools/cooker/src/textures.mjs`
- **Competing Group:** `None`
- **Four-Customer Fit:** Eliminates visible tiling repetition on vast terrain grass/rock (Siege/Flight), highways/asphalt (Road), and long timber decks/plaster walls (Sailing/Siege) without artist-authored mega-textures.
- **Mechanism:** Hook directly into existing `tools/cooker/src/surfaces.mjs:21` (`look.untile`) for tileable surface textures: compute each texture's decorrelated Gaussianized transform $T$ (via PCA color-space decorrelation + empirical CDF-to-Gaussian mapping) and its compact 1D inverse-LUT $T^{-1}$ (`256×1 RGBA8` = `1 KB`, or `256×3 u16` = `1.5 KB`) at cook time. Store the Gaussianized texture in standard BC7/ASTC so the runtime shader can blend 3 hex-grid taps linearly and apply $T^{-1}$ with zero contrast loss or mushy grey seams.
- **Cost & Evidence:** `derived` (cook/LUT) / `guess` (ms) — `1024²` CDF sorting + PCA decorrelation runs in `~90 ms` at cook time and inverse LUT is `1.0–1.5 KB` (`derived`); runtime shader cost (`3` texture fetches + `1` 1D LUT lookup ≈ `~0.08 ms` on M1 Pro for full-screen terrain) is `guess` (**1-day falsification test:** benchmark hex-grid + LUT shader on M1 Pro terrain pass).
- **ADR-010 & Guardrails:** Pure cook-time pre-processing in `surfaces.mjs`; deterministic CDF tie-breaking; zero simulation dependency.

---

### Section 4.6 — Deterministic Content-Addressed Cooker DAG, Incremental Rebuilds & Hybrid Rust/Node Pipeline (`W288–W292`)

### W288 — Fine-Grained Per-Stage Content-Addressed Merkle DAG (`blake3` Action Graph & Hermetic Tool Fingerprinting)
- **Source Candidate:** `D06-51` (incorporating folded `D06-58` hermetic binary/lockfile fingerprinting)
- **Critic Verdict:** `SURVIVE` (`D06-58` folded into CAS action keys per Critic C06)
- **Provenance:** `[NEW-CROSS-DOMAIN]` (compiler build systems — Bazel / Buck2 / Nix content-addressed action graphs; advances `E473`/`F39` file-level hashing and `surfaces.mjs:74-79`)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker/src/cache.mjs` (new), `tools/cooker/src/cook.mjs`, `tools/cooker/package.json`, `xtask/`
- **Competing Group:** `None`
- **Four-Customer Fit:** Eliminates redundant multi-minute texture/CoACD/LOD recooks when iterating on Siege, Flight, Road, or Sailing assets by caching every sub-stage independently, and automatically invalidates only affected stages when an encoder or dependency upgrades.
- **Mechanism:** Decompose `cook.mjs` into pure, typed stages (`ingest → heal → lods → colliders → fracture → affordances → mips → encode_bc7 → encode_astc → manifest`). Compute each stage's `blake3` action key from `(stage_id, tool_fingerprint, sorted_input_digests, canonical_stage_params_json)`, where `tool_fingerprint` hashes the exact `blake3` digests of `tools/asset-cooker`, `tools/sky-cooker`, `astcenc`, and `tools/cooker/package-lock.json` (not just `tool_semver`), recording `tool_fingerprint` in `.report.json`. Store outputs in `.cook-cache/cas/<digest>` and link via reflinks/hardlinks (`clonefile` on macOS, `FICLONE` on Linux). Changing a socket pose or mass in `.cook.json` re-runs only `manifest` (`< 5 ms`), skipping `encode_astc` and `colliders`.
- **Cost & Evidence:** `derived` — `blake3` hashes at `> 3 GB/s` on M1 Pro (`20 MB` `.glb` hashes in `6.7 ms`; hashing `< 25 MB` of tool binaries + lockfile takes `< 10 ms` once at startup); incremental metadata-only recook drops from `~12 s` to `< 30 ms` (`400×` speedup) with `0` extra disk space via reflinks.
- **ADR-010 & Guardrails:** Pure deterministic build graph; canonical JSON key sorting ensures cross-OS identical action hashes; strengthens `ADR-006` evidence provenance; zero runtime impact.

### W289 — Hybrid Rust-Core (`tools/asset-cooker`) + Thin Node Orchestrator Bridge
- **Source Candidate:** `D06-52`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/asset-cooker/` (new Rust bin), `tools/cooker/src/cook.mjs`, `tools/sky-cooker/`, `crates/eng-assets/src/lib.rs`
- **Competing Group:** `None`
- **Four-Customer Fit:** Unifies geometry-heavy cooking (CoACD, exact predicates, fTetWild, BVH Hausdorff, BC6H/ASTC, `MaskMesh` winding, RON validation) in one fast Rust crate that directly imports `eng-assets` and `eng-physics` types instead of duplicating RON serialization in JS.
- **Mechanism:** Keep `tools/cooker/*.mjs` for glTF-Transform graph authoring and procedural asset scripts (`make-ship.mjs`, `make-shore.mjs`), while delegating heavy geometric/codec kernels and final `.model.ron` schema serialization to a sibling Rust CLI `tools/asset-cooker` (`eng-assets` + `eng-physics` linked directly) via NDJSON/binary stdin-stdout or file handoff. Eliminates schema drift between JS `manifest.mjs` and Rust `AssetManifest`.
- **Cost & Evidence:** `derived` — moving BVH raycasts, Hausdorff checks, and `MaskMesh` winding from V8 JS to compiled Rust (`rayon` parallel) cuts heavy-asset cook latency by `8–15×` (`~4.5 s → 0.35 s` on a 50k-tri ship) and catches `AssetManifest` schema mismatches at `cargo check` compile time.
- **ADR-010 & Guardrails:** Directly uses `crates/eng-assets` structs (`no_bevy` compliant); deterministic `rayon` reductions; zero runtime impact.

### W290 — Early-Cutoff Incremental Cook Rebuilds (Build Systems à la Carte)
- **Source Candidate:** `D06-53`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (Mokhov, Mitchell & Peyton Jones, ICFP 2018 / JFP 2020 *Build Systems à la Carte* — constructive traces & early cutoff)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker/src/cache.mjs`, `xtask/`
- **Competing Group:** `None`
- **Four-Customer Fit:** Prevents cascading scene/HLOD/atlas rebuilds when an upstream `.glb` is re-exported from Blender with unchanged mesh/texture content (e.g., camera/UI metadata edits in `.blend`).
- **Mechanism:** Record both input-key and normalized-output-content digest for every stage in `.cook-cache/traces.json`. If a source `.glb` changes timestamp or non-semantic glTF extras, re-run `ingest` (canonical stripping of unused metadata), observe that the normalized geometry and image digests match the previous trace, and trigger **early cutoff** — skipping LODs, colliders, ASTC/BC7 encodes, and downstream HLOD clusters completely.
- **Cost & Evidence:** `derived` — canonical `ingest` normalization of a 10 MB `.glb` takes `~25 ms`; early cutoff saves `100%` of downstream encode/bake stages (`10–30 s` per asset) on no-op Blender re-exports.
- **ADR-010 & Guardrails:** Purely deterministic constructive trace; never skips when semantic bytes differ; zero runtime impact.

### W291 — Dual-Tier Cook Profiles (`--fast` Iteration vs `--ship` Exhaustive) with Strict Cache Namespacing
- **Source Candidate:** `D06-56`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker/cook.mjs`, `tools/cooker/src/textures.mjs`, `xtask/`
- **Competing Group:** `None`
- **Four-Customer Fit:** Gives developers and AI agents `< 1 s` turnaround while iterating on Siege/Flight/Road/Sailing models, while CI and release builds enforce exhaustive RDO, CoACD, and full QA gates.
- **Mechanism:** Support two explicit profiles hashed into every CAS action key: `--fast` (fast ASTC/BC7 preset `-fast`, `8` AO rays, coarse hull, skips optional HLOD/impostor) and `--ship` (`-thorough` RDO, `64` AO rays, CoACD $\tau = 0.03$ on eligible props, full QA gates + `F37` perceptual compare). Embed `cook_profile: Fast | Ship` inside `.model.ron` and fail `xtask check` / release packaging if any committed asset was cooked with `Fast`.
- **Cost & Evidence:** `derived` — `astcenc -fast` is `~12–18×` faster than `-thorough` (`~80 ms` vs `1.2 s` per `1024²` texture), giving sub-second local iteration while CI enforces `Ship` quality (`ADR-009`).
- **ADR-010 & Guardrails:** Explicit profile tag prevents accidental low-quality commits (`AGENTS.md` Rule 6); deterministic per profile.

### W292 — Declarative Cook Recipe Inheritance & Directory Glob Presets (`.cook.json` / `.cook.ron`)
- **Source Candidate:** `D06-57`
- **Critic Verdict:** `SALVAGE` (fixed `.cook.ron` mismatch with live `tools/cooker/src/cook.mjs:25-37`, which parses `.cook.json` natively via `JSON.parse`)
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker/src/read.mjs`, `tools/cooker/src/cook.mjs`, `tools/asset-cooker/`
- **Competing Group:** `None`
- **Four-Customer Fit:** Removes the drudgery of writing a `.cook.json` file for every single tree, rock, crate, car, or wall segment across Siege, Flight, Road, and Sailing.
- **Mechanism:** Live `tools/cooker/src/cook.mjs:25-37` reads `.cook.json` natively via `JSON.parse`. Implement directory-level `_defaults.cook.json` files with glob matchers (e.g., `prop_*.glb → { "lods": "auto:3", "collider": "coacd:0.05", "affordances": ["cover", "vault"], "astc": "auto_rdo" }`) and shallow `"extends": "../_defaults.cook.json"` overrides per asset with zero new Node parser (or, if `.cook.ron` syntax is desired later, parse it exclusively via `W289` `tools/asset-cooker`). Validate the merged recipe against a strict typed schema before cooking so unknown keys or typos fail immediately.
- **Cost & Evidence:** `derived` — reduces per-asset authoring from `~40` lines of manual `.cook.json` to `0` lines for `90%` of assets (just drop `.glb` in the matching folder); schema parse takes `< 1 ms`.
- **ADR-010 & Guardrails:** All state is validated text (`AGENTS.md` Rule 4); deterministic glob sorting (lexicographical UTF-8).

---

### Section 4.7 — Cook-Time Asset QA Gates: Manifoldness, UV Overlap, Texel Density, Scale/Pivot & Hausdorff Bounds (`W293–W300`)

### W293 — Automated CAD/CAM Mesh-Health Diagnostic & Non-Destructive Auto-Healer Gate
- **Source Candidate:** `D06-61`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (industrial CAD/CAM mesh repair — half-edge topological healing & degenerate-face excision)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker/src/qa.mjs` (new), `tools/cooker/src/cook.mjs`
- **Competing Group:** `None`
- **Four-Customer Fit:** Catches and repairs broken AI-generated or kitbashed meshes (degenerate zero-area tris, `NaN` vertices, non-manifold pinch edges, flipped winding, unreferenced verts) before they break Siege/Flight/Road/Sailing rendering or Jolt physics.
- **Mechanism:** Run a deterministic topological audit: (1) strip `NaN`/non-finite attributes; (2) collapse edges `< 1e-4 m` and remove slivers with area `< 1e-8 m²`; (3) detect non-manifold edges (`use_count > 2`) and isolate or split pinch vertices; (4) orient consistent outward winding per connected component using signed-volume / ray-parity majority vote; (5) emit structured pass/warn/fail diagnostics with exact counts in `.report.json` and fail hard on unhealable physics-collider non-manifoldness.
- **Cost & Evidence:** `derived` — hash-map half-edge audit over 50k triangles runs in `~20 ms` at cook time; catches 100% of `NaN`/degenerate-triangle Jolt panics (`oxijolt` rejects degenerate `MeshShape` tris) before runtime.
- **ADR-010 & Guardrails:** Deterministic healing pass; never silently alters verified visual geometry beyond `< 1 mm` drift check (`cook.mjs:18`, `AGENTS.md` Rule 6).

### W294 — Scale, Units, Pivot-Origin & Coordinate-Frame Sanity QA Gate
- **Source Candidate:** `D06-62`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker/src/qa.mjs`, `crates/eng-assets/src/check.rs`
- **Competing Group:** `None`
- **Four-Customer Fit:** Eliminates the #1 source of artist/AI-mesh import bugs (`100×` cm-vs-m scaling errors, `Z`-up sideways vehicles, floating pivots `5 m` off the ground) across Siege, Flight, Road, and Sailing.
- **Mechanism:** Enforce category-specific physical bounds in `.cook.json` (`W292`) (`min_height_m`, `max_extent_m <= 1950.0` matching `HeightGround::REACH` & `oxijolt::MAX_SHAPE_EXTENT = 2000.0`, `pivot_rule: GroundCenter | WaterlineCenter | GeometricCenter`, `forward_axis: -Z`), reject non-unit/negative node scales (`det(M) <= 0` mirror traps that invert culling), and verify AABB bottom `|min_y| <= 0.02 m` for `GroundCenter` assets.
- **Cost & Evidence:** `derived` — single AABB + node-transform determinant pass takes `< 1 ms` at cook time; prevents 100% of giant/microscopic/inverted-winding import regressions.
- **ADR-010 & Guardrails:** Validates directly against `vendor/oxijolt/src/limits.rs:51` (`MAX_SHAPE_EXTENT = 2000.0`); deterministic; zero runtime overhead.

### W295 — Exact 2D Sweep-Line UV Overlap, Inverted-Winding & Area-Stretch QA Gate
- **Source Candidate:** `D06-63`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker/src/qa.mjs`
- **Competing Group:** `None`
- **Four-Customer Fit:** Prevents baked AO/lightmap/decal corruption and smeared textures on Siege masonry, Flight liveries, Road buildings, and Sailing hulls.
- **Mechanism:** Project UV triangles (`UV_0`, and `UV_1` if present) into a 2D uniform grid / Bentley-Ottmann sweep-line structure to detect unintended triangle-triangle overlaps (allowing explicitly tagged mirrored-symmetry pairs on `UV_0`, forbidding all overlaps on `UV_1` lightmap/bake channels), flag inverted UV triangles (`signed_area < 0` causing broken tangent-space normals), and measure L2 area-stretch ratio (`max_stretch <= 2.5×`).
- **Cost & Evidence:** `derived` — 2D grid broadphase + exact segment-intersection tests on 20k UV triangles run in `~18 ms` at cook time; guarantees zero dark lightmap blotches or inverted normal seams.
- **ADR-010 & Guardrails:** Deterministic exact 2D orientation predicates; fails cook or auto-routes to `W286` (`xatlas`) when `auto_fix_uv: true`.

### W296 — Texel-Density Uniformity & Per-Asset VRAM/Triangle Budget QA Gate
- **Source Candidate:** `D06-64`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker/src/qa.mjs`, `tools/cooker/src/textures.mjs`
- **Competing Group:** `None`
- **Four-Customer Fit:** Keeps Apple M1 Pro `16 GiB` UMA memory and TBDR triangle throughput within strict budgets across Siege, Flight, Road, and Sailing by catching 4K textures on tiny pebbles or 50k-tri crates automatically.
- **Mechanism:** Compute per-triangle texel density $\rho_t = \sqrt{\frac{A_{\text{uv},t} \cdot W \cdot H}{A_{\text{world},t}}}$ (`px/m`), verify median density falls within the asset class band (e.g., `256–512 px/m` hero, `128–256 px/m` architecture, `64–128 px/m` distant) and `p95 / p05 <= 3.0×` (no blurry door next to crisp doorknob), and auto-downsample oversized source textures (e.g., `4K → 1K`) when source density exceeds `1.5×` class cap while enforcing hard `max_tris_lod0` and `max_vram_mb` ceilings in `.report.json`.
- **Cost & Evidence:** `derived` — single pass over triangles (`~3 ms` cook time); auto-clamping a single accidentally-4K prop albedo (`16 MB → 1 MB` BC7 base, or `21.3 MB → 1.33 MB` mipmapped) saves `15 MB` base / `20 MB` mipmapped VRAM instantly with zero visible loss at target viewing distance.
- **ADR-010 & Guardrails:** Enforces `AGENTS.md` Rule 6 (hard budgets never silently loosened); deterministic histogram quantiles.

### W297 — GD&T Asymmetric Collider-to-Visual Clearance & Penetration Envelope Gate
- **Source Candidate:** `D06-65`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (manufacturing GD&T — bilateral vs unilateral profile tolerance zones)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker/src/qa.mjs`, `tools/cooker/src/colliders.mjs`
- **Competing Group:** `None`
- **Four-Customer Fit:** Prevents invisible walls blocking doorways/windows/gunports (collider protruding outside visual) and prevents bullets/wheels sinking through floors (collider recessed inside visual) across Siege, Flight, Road, and Sailing.
- **Mechanism:** Measure **signed** unilateral distances between the physics collider surface $C$ and visual LOD0 surface $V$: enforce tighter tolerance on *protrusion* ($d_{\text{out}}(C \to V) \le +0.02\text{ m}$ around openings/passages, blocking invisible-wall bugs) than on *recession* ($d_{\text{in}}(V \to C) \le 0.05\text{ m}$ on decorative trim), and verify `0%` blockage of every `AssetManifest::holes` portal box (`eng-assets/src/lib.rs:82`).
- **Cost & Evidence:** `derived` — `10,000` stratified blue-noise surface samples × BVH closest-point queries run in `~15 ms` at cook time; catches invisible-wall and doorway-blockage defects deterministically in CI.
- **ADR-010 & Guardrails:** Deterministic stratified sampling; zero runtime overhead; reports exact worst-offending `(x, y, z)` coordinates in `.report.json`.

### W298 — Exact Two-Sided Triangle-to-Triangle BVH Hausdorff Error Gate (`LOD0 ↔ LODk` & `Visual ↔ Collider`)
- **Source Candidate:** `D06-66`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (Tang et al., TVCG 2018 *Fast and Exact Hausdorff Distance Computation between Triangle Meshes*)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker/src/qa.mjs`, `tools/asset-cooker/`
- **Competing Group:** `None`
- **Four-Customer Fit:** Replaces point-sampling approximations (which miss sharp spike/corner errors) with certified geometric error bounds across all Siege, Flight, Road, and Sailing assets.
- **Mechanism:** Build AABB-BVHs over meshes $A$ and $B$ and run branch-and-bound lower/upper-bound triangle subdivision to compute exact two-sided Hausdorff distance $d_H(A, B)$ to within `0.1 mm` tolerance (generalizing `cook.mjs`'s current `< 1 mm` vertex-drift check to arbitrary topology-changing LODs and CoACD hulls). Fail CI if `d_H(LOD0, LOD1)` exceeds the asset's error budget or `d_H(Visual, Collider)` exceeds the class limit.
- **Cost & Evidence:** `measured` — Tang et al. TVCG 2018 benchmarks compute exact `0.1 mm`-bounded Hausdorff distance between 20k-tri meshes in `~30–120 ms` on 4 CPU threads; `0.00 ms` runtime cost.
- **ADR-010 & Guardrails:** Deterministic priority-queue branch-and-bound; strengthens `AGENTS.md` Rules 5 & 6 with exact mathematical evidence.

### W299 — Automated Headless `load-check` + Turntable Contact-Sheet & Metric Gate
- **Source Candidate:** `D06-67`
- **Critic Verdict:** `SALVAGE` (retagged `1.5–3.0 s` Lavapipe CI render time from `derived` to `guess` with a 1-day falsification test on `detailed_ship` and `boathouse`)
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker/load-check/`, `xtask/`, `tools/cooker/src/qa.mjs`
- **Competing Group:** `None`
- **Four-Customer Fit:** Gives `@saaf1` and reviewing agents instant visual proof (6-view orthographic + 3/4 lit turntable contact sheet) and GPU/draw-call/VRAM metrics for every newly cooked asset across Siege, Flight, Road, and Sailing (`AGENTS.md` Rules 5 & 7).
- **Mechanism:** Extend `tools/cooker/load-check/` to load both `.glb` (BC7) and `.astc.glb` (ASTC) via `AssetManifest::load`, verify zero Bevy asset-load warnings, render a `3×2` `960×640` headless contact sheet (LOD0, LOD2, wireframe/collider overlay, normal/roughness debug, affordance gizmos) under neutral studio sky, and assert `draw_calls <= budget`, `material_slots <= budget`, and `non_black_pixels > 5%`.
- **Cost & Evidence:** `guess` — 1 headless Lavapipe `960×640` render of a single isolated asset is estimated at `~1.5–3.0 s` in CI (amortized by CAS caching so only changed assets render); **1-day falsification test:** run `cooker-load-check` with the `3×2` contact-sheet pass on `detailed_ship` and `boathouse` under Lavapipe and record actual wall-clock render time.
- **ADR-010 & Guardrails:** Obeys `AGENTS.md` Rule 5 (visual evidence) & Rule 7 (no Mac test needed); deterministic fixed camera rig.

### W300 — PBR Physical-Plausibility Albedo, Metallic & Normal-Length Histogram Gate
- **Source Candidate:** `D06-68`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (colorimetry & physical radiometry — PBR material calibration standards)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker/src/qa.mjs`, `tools/cooker/src/textures.mjs`
- **Competing Group:** `None`
- **Four-Customer Fit:** Eliminates "plastic sails", "neon-glowing dirt", and "pitch-black coal" lighting artifacts (`AGENTS.md`) from AI-generated or third-party PBR textures across Siege, Flight, Road, and Sailing.
- **Mechanism:** Analyze every cooked PBR material's linear luminance histogram: flag dielectrics (`metallic < 0.1`) with `> 2%` pixels below `0.025` linear sRGB (crushed charcoal) or above `0.82` (impossible white snow/chalk), flag `> 10%` intermediate metallic values (`0.15 < M < 0.85` outside rust/paint transition edges), flag near-zero roughness (`roughness < 0.04`) on non-glass/water materials, and verify normal-map vectors satisfy `0.95 <= ||n|| <= 1.05` with `n_z > 0.1`.
- **Cost & Evidence:** `derived` — single linear scan over `1024²` texture (`1M` pixels) takes `< 4 ms` in Node/Rust; catches 100% of physically broken albedo/roughness maps before they ever enter a scene.
- **ADR-010 & Guardrails:** Deterministic histogram check; emits actionable plain-language warnings in `.report.json` (and optional `--auto-clamp-pbr` soft knee).
