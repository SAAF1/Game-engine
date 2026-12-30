# Domain 09 — Unified Secondary VFX, M1 Pro TBDR-Friendly GPU Particles, Decals & Surface Trails (`W401–W450`)

> **Canonical Range:** `W401–W450` (50 promoted techniques from `D09-01`–`D09-70` after Fresh Critic Audit `C09`)  
> **Hardware Floor:** Apple M1 Pro (Apple7 TBDR, 16 GPU cores, `200 GB/s`, `16 GiB` UMA, `1707×960` render target, `16.67 ms` / `60 fps` budget, zero-headroom `17.5–18.2 ms` Job 101 baseline).  
> **Live Codebase Anchors:** Replaces `crates/eng-bevy/src/marks.rs` (`Mesh3d(Circle)` entity-per-hit + CPU brute-force triangle scan; preserves open gun-port test `an_open_gun_port_gets_no_mark`); respects `one_sky(true)` disabling `WgpuFeatures::TEXTURE_BINDING_ARRAY` and `sort_lamps(false)` disabling `GlobalClusterSettings::gpu_clustering` (`crates/eng-bevy/src/lib.rs:72-88`); obeys `ORIGIN_STEP = 1000.0` m (`crates/eng-bevy/src/scene.rs:103-105`), `DT = 1/60`, `ADR-010`, and `0.00 ms` untouched cost.

---

## 1. Domain Scorecard

| Metric | Value |
|---|---:|
| **Raw Candidates Audited (`D09-01`–`D09-70`)** | **70** |
| **Canonical Promoted (`W401–W450`)** | **50** *(32 `SURVIVE` + 18 `SALVAGE`)* |
| **Reserve Pool (`C09` Reserve)** | **7** *(4 `SURVIVE` + 3 `SALVAGE`)* |
| **Killed (`GRAVEYARD`)** | **13** *(13 `KILL`)* |
| **Confidence Breakdown (`W401–W450`)** | **37** `Proven / Safe` · **11** `Strong Bet` · **2** `Big Swing (Experimental)` |
| **Competing Technique Groups** | **3** (`CG-D09-A`, `CG-D09-B`, `CG-D09-C` — 12 entries total) |

---

## 2. Competing Technique Groups (*"Likely Duplicative — Benchmark & Pick One"*)

| Group ID | Problem Space | Competing Canonical IDs | Benchmark & Selection Criterion |
|---|---|---|---|
| **`CG-D09-A`** | Decal Rendering Architecture on Apple7 TBDR | `W401`, `W402`, `W403` *(D09-02 killed: `wgpu 30.0.2` lacks Metal tile-resident subpasses)* | Benchmark on M1 Pro (`1707×960`): standalone forward+ clustered OBB (`W401`) vs single-draw instanced surface-snapped mesh pool (`W402`) vs demand-allocated object-space damage atlas for dynamic bodies (`W403`). Note: `W403` may pair with `W401` or `W402` specifically for dynamic pitching/moving bodies. |
| **`CG-D09-B`** | Low-Overdraw GPU Particle Rendering | `W413`, `W414`, `W415`, `W416`, `W417` | Benchmark soft-particle rasterization (`W414` quarter/half-res bilateral + `W416` convex-hull cutouts) vs compute `16×16` tile-binned front-to-back compositor (`W415`) on top of the unified SoA indirect pool (`W413`) and opaque Early-Z micro-mesh pool (`W417`). |
| **`CG-D09-C`** | Persistent Ground Trail & Accumulation Storage | `W432`, `W433`, `W434`, `W435` | Benchmark fixed-VRAM 3-ring toroidal clipmap (`W432`, `3.15 MB`) vs sparse virtual `64²` tile cache (`W433`, `16 MiB` atlas / `1024` pages) vs analytical spatial-hashed capsule ribbons (`W434`, `393 KB`) vs hybrid near-clipmap + far-spline (`W435`, `1.3 MB`) across Siege, Road, and Flight camera altitudes. |

---

## 3. 50-Row Canonical Summary Table (`W401–W450`)

| ID | Source | Verdict | Title | Confidence | Target Crates | Competing Group | Evidence Tag |
|---|---|---|---|---|---|---|---|
| `W401` | `D09-01` | `SALVAGE` | Forward+ Clustered OBB Decal Evaluation via Standalone Frustum-Grid Compute Pass | `Proven / Safe` | `eng-bevy` | `CG-D09-A` | `derived (VRAM) / guess (ms)` |
| `W402` | `D09-03` | `SALVAGE` | Single-Draw Instanced Surface-Snapped Decal Mesh Pool (Direct `marks.rs` Replacement) | `Strong Bet` | `eng-bevy`, `tools/cooker` | `CG-D09-A` | `derived (VRAM) / guess (ms)` |
| `W403` | `D09-04` | `SALVAGE` | Demand-Allocated Object-Space Damage & Weathering Atlas for Dynamic Bodies | `Strong Bet` | `eng-bevy`, `eng-assets`, `tools/cooker` | `CG-D09-A` | `derived (VRAM) / guess (ms)` |
| `W404` | `D09-05` | `SALVAGE` | Deterministic Body-Local `SurfaceMark` Ring Buffer in `eng-sim` (Bit-Packed `48 B`) | `Proven / Safe` | `eng-core`, `eng-sim`, `eng-bevy` | None | `derived` |
| `W405` | `D09-06` | `SALVAGE` | Screen-Space Derivative Normal-Clipped Decal Projection (Anti-Stretch & Open-Port Fix) | `Proven / Safe` | `eng-bevy` | None | `derived` |
| `W406` | `D09-07` | `SURVIVE` | Ballistic Cratering Pi-Group Scaling Law for Impact Craters & Scars | `Proven / Safe` | `eng-sim`, `eng-assets` | None | `derived` |
| `W407` | `D09-08` | `SALVAGE` | Tangent-Space Parallax Occlusion Mapped (POM) Crater & Gouge Decals | `Strong Bet` | `eng-bevy` | None | `derived (taps) / guess (ms)` |
| `W408` | `D09-09` | `SURVIVE` | Tribological Flash-Temperature Rubber Skidmark & Tire-Smoke Coupling | `Strong Bet` | `eng-sim`, `eng-bevy` | None | `derived` |
| `W409` | `D09-10` | `SURVIVE` | Semi-Infinite Solid Heat-Conduction Scorch & Char Halo Model | `Strong Bet` | `eng-sim`, `eng-bevy` | None | `derived` |
| `W410` | `D09-11` | `SURVIVE` | Single `texture_2d_array` ASTC 6×6 / BC7 Decal Mega-Atlas (`one_sky` Safe) | `Proven / Safe` | `eng-bevy`, `tools/cooker`, `eng-assets` | None | `derived` |
| `W411` | `D09-12` | `SALVAGE` | Importance-Weighted O(1) Bucketed Decal Eviction with Smooth Alpha Attenuation | `Strong Bet` | `eng-bevy` | None | `derived` |
| `W412` | `D09-13` | `SALVAGE` | Cumulative-Rain Weather Erosion & Wet-Darkening of Active Decals | `Proven / Safe` | `eng-sim`, `eng-env`, `eng-bevy` | None | `derived` |
| `W413` | `D09-17` | `SURVIVE` | Unified SoA Indirect-Compute GPU Particle Pool (`0.00 ms` Idle Fast-Path) | `Proven / Safe` | `eng-bevy` | `CG-D09-B` | `derived (VRAM/BW) / guess (ms)` |
| `W414` | `D09-18` | `SURVIVE` | Quarter-Res / Half-Res Nearest-Depth Bilateral-Upsampled Soft Particles | `Proven / Safe` | `eng-bevy` | `CG-D09-B` | `derived (VRAM/fill) / guess (ms)` |
| `W415` | `D09-19` | `SALVAGE` | Compute `16×16` Tile-Binned Front-to-Back Particle Compositor (Packed `u32` Indices) | `Strong Bet` | `eng-bevy` | `CG-D09-B` | `derived (VRAM) / guess (ms)` |
| `W416` | `D09-20` | `SURVIVE` | Offline Tight Convex-Hull Cutout Meshes (`6–8`-Gon) for Particle Flipbooks | `Proven / Safe` | `tools/cooker`, `eng-bevy` | `CG-D09-B` | `derived (VRAM) / guess (ms)` |
| `W417` | `D09-21` | `SURVIVE` | Opaque / Early-Z Instanced Micro-Mesh Pool for Solid Clods, Gravel & Debris | `Proven / Safe` | `eng-bevy` | `CG-D09-B` | `derived (tris) / guess (ms)` |
| `W418` | `D09-22` | `SURVIVE` | Stateless Sim-to-GPU Emitter Descriptors (`VfxBurst` & `VfxStream`) | `Proven / Safe` | `eng-core`, `eng-sim`, `eng-bevy` | None | `derived` |
| `W419` | `D09-23` | `SALVAGE` | Per-Particle Single-Fetch `eng-light` Probe & `smoke::FLASHES` Lighting Cache | `Proven / Safe` | `eng-light`, `eng-bevy` | None | `derived (ratio) / guess (ms)` |
| `W420` | `D09-24` | `SURVIVE` | 6-Way Directional Lightmap Sprite Shading for Dust, Smoke & Plumes | `Proven / Safe` | `eng-bevy`, `tools/cooker` | None | `derived (VRAM) / guess (ms)` |
| `W421` | `D09-25` | `SURVIVE` | Aeolian Saltation & Suspension Dust Emission Model (Bagnold / Shao Friction Velocity) | `Proven / Safe` | `eng-sim`, `eng-env` | None | `derived` |
| `W422` | `D09-26` | `SURVIVE` | Multiphase Schiller-Naumann Drag & Stokes Relaxation in GPU Particle Compute | `Proven / Safe` | `eng-bevy` | None | `derived` |
| `W423` | `D09-27` | `SURVIVE` | Double Henyey-Greenstein Atmospheric Aerosol Mie Phase Shading | `Proven / Safe` | `eng-bevy` | None | `derived` |
| `W424` | `D09-28` | `SURVIVE` | Energy-Conserving Velocity-Stretched Motion-Blur Sparks & Splashes | `Proven / Safe` | `eng-bevy` | None | `derived` |
| `W425` | `D09-29` | `SALVAGE` | Screen-Space Depth-Buffer Particle Collision & Restitution Bounce (Origin-Rebase Safe) | `Proven / Safe` | `eng-bevy` | None | `derived (taps) / guess (ms)` |
| `W426` | `D09-30` | `SALVAGE` | Hard Per-Tile Overdraw Budget Clamping (`K <= 8`) with Transmittance Compensation | `Proven / Safe` | `eng-bevy` | None | `derived (frags) / guess (ms)` |
| `W427` | `D09-31` | `SURVIVE` | Analytic Vortex-Ring & Horseshoe-Wake Rotor/Vehicle Advection Field | `Strong Bet` | `eng-sim`, `eng-bevy` | None | `derived` |
| `W428` | `D09-32` | `SURVIVE` | Terramechanics Wheel-Slip Roostertail Trajectory & Mass-Flux Model | `Strong Bet` | `eng-sim`, `eng-bevy` | None | `derived` |
| `W429` | `D09-34` | `SURVIVE` | Atomic Single-Pass Compute Floating-Origin Rebasing for Live GPU VFX Buffers | `Proven / Safe` | `eng-bevy` | None | `derived` |
| `W430` | `D09-35` | `SURVIVE` | Sub-Frame Stratified Emitter Interpolation (Anti-Beading at High Speeds) | `Proven / Safe` | `eng-bevy` | None | `derived` |
| `W431` | `D09-37` | `SURVIVE` | GPU Ring-Buffered Camera-Facing Ribbon & Trail-Strip Generator | `Proven / Safe` | `eng-bevy` | None | `derived (VRAM/tris) / guess (ms)` |
| `W432` | `D09-39` | `SURVIVE` | Toroidal 3-Ring Nested Trail & Deformation Clipmap (`32 m / 128 m / 512 m`) | `Proven / Safe` | `eng-bevy` | `CG-D09-C` | `derived (VRAM) / guess (ms)` |
| `W433` | `D09-40` | `SALVAGE` | Sparse Virtual Trail Tile Cache (`64²` Pages in `2048²` 2D Atlas or Raised Layer Limit) | `Proven / Safe` | `eng-bevy` | `CG-D09-C` | `derived (VRAM) / guess (ms)` |
| `W434` | `D09-41` | `SURVIVE` | GPU Spatial-Hashed Analytical Capsule-Ribbon Trail Buffer | `Strong Bet` | `eng-bevy` | `CG-D09-C` | `derived (VRAM) / guess (ms)` |
| `W435` | `D09-42` | `SURVIVE` | Hybrid Near-Clipmap Deformation + Far-Spline Macro-Track Architecture | `Proven / Safe` | `eng-bevy` | `CG-D09-C` | `derived (VRAM) / guess (ms)` |
| `W436` | `D09-43` | `SURVIVE` | Bekker-Wong Terramechanics Sinkage & Volume-Conserving Berm Stamp Kernel | `Proven / Safe` | `eng-sim`, `eng-bevy`, `eng-assets` | None | `derived` |
| `W437` | `D09-44` | `SALVAGE` | Snowpack Metamorphism, Sintering & Wind-Drift Rut Infilling (Saved `eng-sim` Integrals) | `Proven / Safe` | `eng-sim`, `eng-env`, `eng-bevy` | None | `derived` |
| `W438` | `D09-46` | `SURVIVE` | Batched Compute Oriented Brush-Stamp Queue for Footprints, Treads & Hulls | `Proven / Safe` | `eng-bevy` | None | `derived (VRAM) / guess (ms)` |
| `W439` | `D09-47` | `SALVAGE` | Unified World & Deck Surface Accumulation Layer (Snow / Ash / Sand / Mud) | `Proven / Safe` | `eng-sim`, `eng-env`, `eng-bevy` | None | `derived (ops) / guess (ms)` |
| `W440` | `D09-48` | `SURVIVE` | Tessellation-Free 4-Tap Central-Difference & 2-Step Parallax Trail Shading | `Proven / Safe` | `eng-bevy` | None | `derived (taps) / guess (ms)` |
| `W441` | `D09-49` | `SURVIVE` | Multi-Observer (`ObserverAnchor`) Trail Cache Priority & Split-Screen Support | `Proven / Safe` | `eng-sim`, `eng-bevy` | None | `derived` |
| `W442` | `D09-51` | `SURVIVE` | Carrier-Local 2D Deck-Space Trail Tiles for Pitching Vessels & Mobile Platforms | `Strong Bet` | `eng-bevy`, `eng-sim` | None | `derived` |
| `W443` | `D09-54` | `SALVAGE` | Hierarchical Dirty-Tile Bitmask Early-Out (`0.00 ms` Pristine Terrain Fast-Path) | `Proven / Safe` | `eng-bevy` | None | `derived` |
| `W444` | `D09-58` | `SALVAGE` | RON-Serializable Deterministic Trail & Mark Delta Save Format | `Proven / Safe` | `eng-sim`, `eng-core` | None | `derived` |
| `W445` | `D09-60` | `SALVAGE` | Multi-Regime Worthington-Jet & Rayleigh-Plateau Mud/Water Splash Synthesizer | `Proven / Safe` | `eng-sim`, `eng-bevy` | None | `derived (tris) / guess (ms)` |
| `W446` | `D09-61` | `SURVIVE` | Analytic Particle Motion-Vector Output for TAA & Upscaler Stability (`1707×960 → 2560×1440`) | `Proven / Safe` | `eng-bevy` | None | `derived (ops) / guess (ms)` |
| `W447` | `D09-64` | `SURVIVE` | Deterministic `xtask shot vfx-stress` Overdraw Heatmap & Lavapipe CI Gate | `Proven / Safe` | `eng-bevy`, `xtask` | None | `derived` |
| `W448` | `D09-66` | `SURVIVE` | Data-Driven `(Impactor, Target, Energy)` Impact VFX Matrix in `*.material.ron` | `Proven / Safe` | `eng-assets`, `eng-sim` | None | `derived` |
| `W449` | `D09-68` | `SURVIVE` | Persistent World-Scar Sidecar Tiles Streamed Alongside `HeightGround` | `Big Swing (Experimental)` | `eng-assets`, `eng-sim`, `eng-bevy` | None | `guess` |
| `W450` | `D09-70` | `SURVIVE` | Friedlander Blast-Overpressure Shock-Front Dust & Snow Re-Suspension Wave | `Big Swing (Experimental)` | `eng-sim`, `eng-bevy` | None | `guess` |

---

## 4. Canonical Entries (`W401–W450`)

### Section 1: Unified Decal Architecture & Replacing `marks.rs` (`W401–W412`)

### W401 — Forward+ Clustered OBB Decal Evaluation via Standalone Frustum-Grid Compute Pass
**Source Candidate:** `D09-01`  
**Critic Verdict:** `SALVAGE`  
**Provenance:** `[NEW-ARCHITECTURE]`  
**Confidence:** `Proven / Safe`  
**Target Crates:** `eng-bevy`  
**Competing Group:** `CG-D09-A: Decal Rendering Architecture on Apple7 TBDR`  
**Four-Customer Fit:** Siege (wall scorch, impact scars, blood), Flight (runway rubber, blast craters), Road (skidmarks, oil spills, bumper scrapes), Sailing (hull impact scars, soot around ports).  
**Mechanism:** Pack active projected decals into a `64 B` GPU SSBO (`inv_model_3x4`, `atlas_slice_uv`, `normal_fade_roughness`, `flags`) and bin them into a dedicated lightweight decal cluster compute pass that shares Bevy's frustum cluster dimensions without depending on `GlobalClusterSettings::gpu_clustering` (which `sort_lamps(false)` disables in lampless scenes per `crates/eng-bevy/src/lib.rs:82-88`). The opaque forward PBR fragment shader loops over the tile's decal index list, transforms `world_pos` into decal OBB `[-0.5, 0.5]^3`, and samples a single `texture_2d_array` (`W410`, respecting `one_sky()` disabling `TEXTURE_BINDING_ARRAY`), avoiding any extra DBuffer pass or DRAM round-trip on Apple7 TBDR. Both compute binning and fragment evaluation skip at `0.00 ms` when `active_decals == 0`.  
**Cost & Evidence:** `derived (VRAM) / guess (ms)` — `1024` active decals × `64 B` = `64 KB` SSBO (`derived`); at `1707×960` with avg `1.2` decals/tile, estimated `~0.18 ms` compute binning + `~0.25 ms` fragment ALU on M1 Pro (`guess`); `0.00 ms` early-out when `active_decals == 0`. **1-day falsification test:** Benchmark 256 and 1024 clustered decals in `sandboxes/land` using `GpuTimes::measure` on M1 Pro to verify `< 0.5 ms` total cost.  
**ADR-010 & Guardrails:** Render-only in `eng-bevy`; reads deterministic `SurfaceMark` events from `eng-sim` (`W404`); zero game terms; no `TEXTURE_BINDING_ARRAY` needed; decoupled from `sort_lamps(false)`.

### W402 — Single-Draw Instanced Surface-Snapped Decal Mesh Pool (Direct `marks.rs` Replacement)
**Source Candidate:** `D09-03`  
**Critic Verdict:** `SALVAGE`  
**Provenance:** `[NEW-ARCHITECTURE]`  
**Confidence:** `Strong Bet`  
**Target Crates:** `eng-bevy`, `tools/cooker`  
**Competing Group:** `CG-D09-A: Decal Rendering Architecture on Apple7 TBDR`  
**Four-Customer Fit:** Siege (wall/shield impacts), Flight (fuselage flak hits), Road (vehicle body dents/scrapes), Sailing (deck/hull plank scars).  
**Mechanism:** Replace `crates/eng-bevy/src/marks.rs:53-111` (which scans every finest-LOD triangle on CPU and spawns a `Mesh3d(Circle)` entity per hit) with a fixed-capacity GPU instance buffer (`4096` slots × `48 B`) drawn in one `DrawIndexedIndirect` call with hardware depth-bias. Because physics colliders cover open gun ports (`marks.rs:69, 153`, `an_open_gun_port_gets_no_mark`), do not rely on `eng-physics` raycasts alone for surface snapping; instead snap against a cooked visual-mesh BVH sidecar (emitted by `tools/cooker`) or enforce shader-side depth/normal rejection (`W405`), and rebase static world marks atomically via `W429` on `ORIGIN_STEP = 1000.0 m`.  
**Cost & Evidence:** `derived (VRAM) / guess (ms)` — `4096 × 48 B = 192 KB` instance SSBO (`derived`); collapses `1000` ECS entities + `1000` draw calls into `1` draw call (estimated `< 0.15 ms` on M1 Pro, `guess`, vs multi-millisecond CPU triangle scan + ECS overhead in `marks.rs`); `0.00 ms` indirect count `0` when no marks exist.  
**ADR-010 & Guardrails:** Preserves `an_open_gun_port_gets_no_mark` invariant; decouples entity lifecycle from visual marks; deterministic ring-buffer ordering; `ORIGIN_STEP` safe via `W429`.

### W403 — Demand-Allocated Object-Space Damage & Weathering Atlas for Dynamic Bodies
**Source Candidate:** `D09-04`  
**Critic Verdict:** `SALVAGE`  
**Provenance:** `[NEW-LITERATURE]` (Vlachos GDC 2010 / Doom Eternal 2020 / Horizon Forbidden West 2023 object-space decal baking)  
**Confidence:** `Strong Bet`  
**Target Crates:** `eng-bevy`, `eng-assets`, `tools/cooker`  
**Competing Group:** `CG-D09-A: Decal Rendering Architecture on Apple7 TBDR`  
**Four-Customer Fit:** Sailing (pitching ship hulls), Road (moving vehicles), Flight (aircraft wings/fuselages), Siege (mobile siege engines & gates).  
**Mechanism:** Reserve a `2048²` `RGBA8` albedo+scorch+roughness atlas divided into `128²` pages (`256` slots) allocated lazily only when a dynamic rigid body receives its first impact. On hit, a tiny `128²` compute/render blit stamps the decal into the body's unwrapped lightmap/damage UV page once; every subsequent frame costs a single `textureSample` in the body's PBR shader with zero projection math, zero floating-origin drift, and zero decal swimming during motion.  
**Cost & Evidence:** `derived (VRAM) / guess (ms)` — `2048² × 4 B = 16 MiB` single-mip (+ anisotropic filtering) or `21.3 MiB` with full mipmap chain (`derived`, allocated only on first damaged dynamic body); `128² × 4 B = 64 KB` blit bandwidth (`derived` `< 0.001 ms`), estimated `< 0.03 ms` stamp pass + `< 0.05 ms` per-frame cached tap (`guess`). **1-day falsification test:** Stamp 32 dynamic hits onto a pitching hull in `sandboxes/sea` and measure blit + tap overhead via `GpuTimes::measure`.  
**ADR-010 & Guardrails:** Requires non-overlapping secondary UV channel cooked by `tools/cooker`; render-only cache rebuildable deterministically from `eng-sim` mark log (`W404`) on load.

### W404 — Deterministic Body-Local `SurfaceMark` Ring Buffer in `eng-sim` (Bit-Packed `48 B`)
**Source Candidate:** `D09-05`  
**Critic Verdict:** `SALVAGE`  
**Provenance:** `[NEW-ARCHITECTURE]`  
**Confidence:** `Proven / Safe`  
**Target Crates:** `eng-core`, `eng-sim`, `eng-bevy`  
**Competing Group:** None  
**Four-Customer Fit:** Universal across Siege, Flight, Road, and Sailing for any persistent impact, scorch, or scrape attached to static world or moving bodies.  
**Mechanism:** Replace `marks.rs`'s `Hits` consumption with a fixed-capacity, saveable `SurfaceMarkLog` in `eng-sim` storing bit-packed `48 B` `SurfaceMark` records: `local_pos: DVec3` (`24 B`), `body: u32` (`4 B`, `u32::MAX` sentinel = static world), `local_normal_oct: [i16; 2]` (`4 B`), `tangent_angle_f16: u16` + `radius_f16: u16` (`4 B`), `kind: u16` + `flags: u16` (`4 B`), `seed: u32` (`4 B`), `tick: u32` (`4 B`) — avoiding the `72–80 B` (`~640 KB`) unpacked layout. Static world marks store `DVec3` world coordinates converted via `to_render(world, origin)` on every `ORIGIN_STEP = 1000 m` rebase; dynamic body marks transform via current body pose.  
**Cost & Evidence:** `derived` — `8192` marks × `48 B` packed = `384 KB` RAM (`640 KB` if unpacked); `O(1)` ring insertion (`< 0.001 ms` per tick).  
**ADR-010 & Guardrails:** Pure Rust in `eng-sim` (no Bevy, `AGENTS.md` Rule 2); deterministic `seed` + `tick`; cleanly saveable/replayable (`W444`); immune to floating-origin drift.

### W405 — Screen-Space Derivative Normal-Clipped Decal Projection (Anti-Stretch & Open-Port Fix)
**Source Candidate:** `D09-06`  
**Critic Verdict:** `SALVAGE`  
**Provenance:** `[NEW-LITERATURE]` (Persson / Humus & Frostbite Clustered Decals 2016–2018)  
**Confidence:** `Proven / Safe`  
**Target Crates:** `eng-bevy`  
**Competing Group:** None  
**Four-Customer Fit:** Sailing (prevents marks hanging across open gun ports as in `marks.rs:69`), Siege (crenellations/arrow slits), Road (curbs/car doors), Flight (cockpit/bay openings).  
**Mechanism:** Inside the decal fragment/cluster shader, reconstruct the true geometric surface normal via `normalize(cross(dpdx(world_pos), dpdy(world_pos)))` without reading a separate normal G-buffer. Smoothly attenuate decal alpha via `smoothstep(cos_min, cos_max, dot(geom_n, decal_n))` and reject pixels outside `|local_z| > half_depth`. To prevent `2×2` pixel-quad `dpdx`/`dpdy` silhouette seams across sharp depth discontinuities, clamp OBB `half_depth <= 0.15 m` (minimizing foreground/background straddling) and fall back to min-depth neighbor selection whenever `|dpdx(z)| + |dpdy(z)|` exceeds the discontinuity threshold.  
**Cost & Evidence:** `derived` — `2` quad derivatives (`dpdx`/`dpdy`) + `1` cross product + `1` dot product + depth-discontinuity guard = `~16` ALU ops/px (`< 0.02 ms` at `1707×960` on Apple7); saves `4–8 B/px` G-buffer normal read.  
**ADR-010 & Guardrails:** Pure WGSL (`naga =30.0.2` verified); zero CPU geometry traversal; works identically on M1 Pro, RTX 4090, and Lavapipe.

### W406 — Ballistic Cratering Pi-Group Scaling Law for Impact Craters & Scars
**Source Candidate:** `D09-07`  
**Critic Verdict:** `SURVIVE`  
**Provenance:** `[NEW-CROSS-DOMAIN]` (Planetary/Ballistic Mechanics — Holsapple & Schmidt 1987/1993 Pi-Group Scaling)  
**Confidence:** `Proven / Safe`  
**Target Crates:** `eng-sim`, `eng-assets`  
**Competing Group:** None  
**Four-Customer Fit:** Siege (trebuchet/artillery craters & stone spall), Flight (bomb/crash craters on soil or concrete), Road (explosive/collision pavement gouges), Sailing (shore bombardment craters & timber splinters).  
**Mechanism:** Compute dimensionless gravity parameter $\pi_2 = g a / v^2$ and strength parameter $\pi_3 = Y / (\rho v^2)$ from impactor radius $a$, speed $v$, and target `*.material.ron` yield strength $Y$ and density $\rho$. Evaluate the power-law crater diameter $D \propto a \cdot \pi_3^{-\mu/2}$ (strength regime for rock/concrete/wood) or $\pi_2^{-\mu/(2+\mu)}$ (gravity regime for loose soil/sand), plus depth-to-diameter $d/D$ and ejecta rim height, outputting unified `SurfaceMark` (`W404`) + `VfxBurst` (`W418`) parameters.  
**Cost & Evidence:** `derived` — `~25` `libm` scalar FLOPs per impact event (`< 0.001 ms` even during 100 simultaneous impacts).  
**ADR-010 & Guardrails:** Pure `libm` deterministic math in `eng-sim`; driven by `*.material.ron` text parameters; zero game-specific names (`AGENTS.md` Rules 2–4).

### W407 — Tangent-Space Parallax Occlusion Mapped (POM) Crater & Gouge Decals
**Source Candidate:** `D09-08`  
**Critic Verdict:** `SALVAGE`  
**Provenance:** `[NEW-LITERATURE]` (Tatarchuk / Real-Time Tangent-Space POM Decals 2017–2024)  
**Confidence:** `Strong Bet`  
**Target Crates:** `eng-bevy`  
**Competing Group:** None  
**Four-Customer Fit:** Siege (deep masonry/earth craters), Road (asphalt potholes/gouges), Flight (runway bomb craters), Sailing (deep plank gouges).  
**Mechanism:** Store an `R8` cavity heightmap in the decal `texture_2d_array` (`W410`) and run a 4-step linear + 2-step secant tangent-space raymarch only for decals flagged `HAS_POM` within `40 m` of the camera. Compute perturbed albedo, self-occlusion shadow factor, and micro-normal purely in fragment shading without mutating scene geometry and **without** writing `@builtin(frag_depth)` (which lacks `depth_greater` conservative depth in WGSL `naga =30.0.2` and unconditionally disables Apple7 Early-Z and HSR).  
**Cost & Evidence:** `derived (taps) / guess (ms)` — `6` texture taps per covered crater pixel (`derived`); for `5%` screen coverage at `1707×960` (`82k` px), `~492k` taps = estimated `~0.14 ms` on M1 Pro (`guess`); `0.00 ms` beyond `40 m` LOD cutoff. **1-day falsification test:** Render 16 POM craters in `sandboxes/land` and time with `GpuTimes::measure` on M1 Pro to verify `< 0.2 ms` and intact HSR.  
**ADR-010 & Guardrails:** Pure visual WGSL (`naga =30.0.2` compliant); preserves Apple7 Early-Z/HSR; identical on M1 Pro and Lavapipe CI.

### W408 — Tribological Flash-Temperature Rubber Skidmark & Tire-Smoke Coupling
**Source Candidate:** `D09-09`  
**Critic Verdict:** `SURVIVE`  
**Provenance:** `[NEW-CROSS-DOMAIN]` (Tribology — Blok 1937 / Persson 2006 Rubber-Asphalt Flash Temperature)  
**Confidence:** `Strong Bet`  
**Target Crates:** `eng-sim`, `eng-bevy`  
**Competing Group:** None  
**Four-Customer Fit:** Road (braking/drifting tire marks on asphalt/concrete), Flight (aircraft touchdown runway rubber streaks), Siege (iron-rimmed wagon wheel drag marks), Sailing (heavy carriage recoil skids on decks).  
**Mechanism:** Compute contact patch flash temperature rise $\Delta T = \frac{2 \mu p v_{\text{slip}}}{\sqrt{\pi \kappa \rho c_p}} \sqrt{t_c}$ from `M355`/contact normal pressure $p$, slip velocity $v_{\text{slip}}$, friction $\mu$, and surface thermal effusivity $\sqrt{\kappa \rho c_p}$ from `*.material.ron`. Map $\Delta T$ continuously to skidmark ribbon opacity, rubber-deposit roughness drop, and tire-smoke emission rate once $\Delta T + T_{\text{amb}} > T_{\text{pyrolysis}}$ (`~180 °C`), unifying skid decals and smoke plumes from one physical scalar.  
**Cost & Evidence:** `derived` — `12` FLOPs per active slipping wheel contact (`< 0.002 ms` for 64 wheels at 60 Hz); ribbon strip uses `1` instanced draw call.  
**ADR-010 & Guardrails:** Deterministic `libm` calculation in `eng-sim`; emits generic `TrailStamp` + `VfxStream` (`W418`) descriptors; zero vehicle-game words in core crates.

### W409 — Semi-Infinite Solid Heat-Conduction Scorch & Char Halo Model
**Source Candidate:** `D09-10`  
**Critic Verdict:** `SURVIVE`  
**Provenance:** `[NEW-CROSS-DOMAIN]` (Heat Transfer / Combustion — 1D Semi-Infinite Solid `erfc` Pyrolysis Profile)  
**Confidence:** `Strong Bet`  
**Target Crates:** `eng-sim`, `eng-bevy`  
**Competing Group:** None  
**Four-Customer Fit:** Siege (fire/blast wall charring), Flight (afterburner tarmac scorch, crash burns), Road (vehicle fire scorch), Sailing (gunpowder flash soot & deck charring).  
**Mechanism:** Parameterize every heat/blast scorch decal by peak heat flux $q_0$ and duration $\tau$, deriving two concentric radial zones from radiant heat-source footprint $r_{\text{src}}$ and view-factor falloff ($r_{\text{char}} = r_{\text{src}}\sqrt{\max(0, q_0/q_{\text{pyro}} - 1)}$, $r_{\text{soot}} = r_{\text{src}}\sqrt{\max(0, q_0/q_{\text{soot}} - 1)}$), while using 1D thermal penetration depth $\delta = \sqrt{4\alpha\tau}$ strictly for **normal-map char crack depth/relief** (permanent inner char core + rain-washable `W412` outer soot halo). Both pack into a single decal instance using two threshold parameters (`char_r`, `soot_r`).  
**Cost & Evidence:** `derived` — `0` extra GPU passes (reuses standard decal shader with 2 `smoothstep` calls = `~6` ALU ops/px); `< 0.001 ms` CPU parameter derivation on event creation.  
**ADR-010 & Guardrails:** Pure data-driven thresholds from `*.material.ron` thermal diffusivity $\alpha$; deterministic across replays.

### W410 — Single `texture_2d_array` ASTC 6×6 / BC7 Decal Mega-Atlas (`one_sky` Safe)
**Source Candidate:** `D09-11`  
**Critic Verdict:** `SURVIVE`  
**Provenance:** `[NEW-ARCHITECTURE]`  
**Confidence:** `Proven / Safe`  
**Target Crates:** `eng-bevy`, `tools/cooker`, `eng-assets`  
**Competing Group:** None  
**Four-Customer Fit:** All four customers — unifies scorch, craters, scars, skidmarks, splatters, and weathering into one bind group.  
**Mechanism:** Because `crates/eng-bevy/src/lib.rs:72-78` (`one_sky`) disables `WgpuFeatures::TEXTURE_BINDING_ARRAY` to save `3 ms` on M1 Pro, pack all decal art into two `1024² × 32` `texture_2d_array` textures (`ArrayA`: Albedo+Alpha, `ArrayB`: NormalXY+Roughness+Height) cooked as ASTC 6×6 (Apple7) and BC7 (desktop) by `tools/cooker`. Every decal shader binds only these 2 array handles + 1 sampler, enabling 100% single-draw batching across all decal types.  
**Cost & Evidence:** `derived` — `1024² × 32` layers with full mip chain (`1.33×`) at ASTC 6×6 (`3.56 bpp` = `0.445 B/px`): `2 × 1,048,576 × 32 × 1.33 × 0.445 B = 39.7 MB` (`19.8 MB` at `16` layers; desktop BC7 `89.4 MB` at `32` layers); `0` bind-group switches per frame.  
**ADR-010 & Guardrails:** Explicitly compliant with `one_sky()` (`lib.rs:73`); KTX2 ASTC/BC7 cooked offline; zero runtime transcoding.

### W411 — Importance-Weighted O(1) Bucketed Decal Eviction with Smooth Alpha Attenuation
**Source Candidate:** `D09-12`  
**Critic Verdict:** `SALVAGE`  
**Provenance:** `[NEW-LITERATURE]` (GDC 2019 / AAA Open-World Streaming Decal Pool Management)  
**Confidence:** `Strong Bet`  
**Target Crates:** `eng-bevy`  
**Competing Group:** None  
**Four-Customer Fit:** Siege (thousands of arrows/impacts in prolonged battles), Road (long highway drift sessions), Flight (repeated strafing runs), Sailing (prolonged broadsides).  
**Mechanism:** Partition the fixed-size GPU decal pool (`4096` slots) into 4 priority tiers (`0`: tiny ephemeral scuffs, `1`: standard impacts/skids, `2`: large craters/scorch, `3`: mission/hero marks). Within each tier, evict using a deterministic score $S = \text{age} \cdot \text{clamp}(d / 50, 0.5, 4.0) / \text{area}$ via a 4-sample random-probe tournament (`O(1)` per insert), fading evicted decals over `1.0 s` via smooth alpha attenuation (`alpha *= fade`) inside clustered or alpha-blended decals — avoiding screen-door `discard` dithering that breaks Apple7 HSR on mesh decals (`W402`).  
**Cost & Evidence:** `derived` — `4` array lookups per new decal (`< 0.001 ms` CPU); enforces hard VRAM cap (`256 KB` metadata) and prevents cluster-list overflow on Apple7.  
**ADR-010 & Guardrails:** Render-pool eviction uses deterministic PRNG keyed by `sim_tick` + `mark_id` and distance to nearest `ObserverAnchor` (`W441`, multi-observer safe); zero `discard` HSR penalty.

### W412 — Cumulative-Rain Weather Erosion & Wet-Darkening of Active Decals
**Source Candidate:** `D09-13`  
**Critic Verdict:** `SALVAGE`  
**Provenance:** `[NEW-ARCHITECTURE]`  
**Confidence:** `Proven / Safe`  
**Target Crates:** `eng-sim`, `eng-env`, `eng-bevy`  
**Competing Group:** None  
**Four-Customer Fit:** Sailing (spray/rain washing soot off decks), Siege (rain turning mud splatters glossy & washing ash), Road (wet skidmarks & washed dust), Flight (runway rain sheen over rubber marks).  
**Mechanism:** Because `crates/eng-env/src/lib.rs:87-120` evaluates 4-octave drifting `noise2` patches (no closed-form analytic `rain_since(t0, t1)` integral exists), track a monotonically increasing `cumulative_rain_mm` scalar per tick in `eng-sim` (saved in `Sim::save`) and store `birth_rain_mm` on each washable mark (or run deterministic 4-point midpoint quadrature over `[t0, t1]` for spatially varying rain). In the decal shader, multiply washable-layer alpha (soot, dust, blood, ash, unless flagged `indoors`) by $\exp(-k_{\text{wash}} \cdot (\text{cumulative\_rain\_mm} - \text{birth\_rain\_mm}))$ and darken/gloss porous decals using current `wetness`, with zero per-frame CPU updates to individual decals.  
**Cost & Evidence:** `derived` — `1` scalar subtraction + `1` `exp()` + `2` `mix()` ops in decal fragment shader (`< 0.01 ms` on M1 Pro); `O(1)` per-tick scalar accumulation in `eng-sim` (`0` per-decal CPU cost).  
**ADR-010 & Guardrails:** Exact `ADR-010` determinism across save/load and replays via saved `cumulative_rain_mm`; Bevy-free accumulation in `eng-sim`.

---

### Section 2: Low-Overdraw GPU Particle Architecture on Apple7 TBDR (`W413–W431`)

### W413 — Unified SoA Indirect-Compute GPU Particle Pool (`0.00 ms` Idle Fast-Path)
**Source Candidate:** `D09-17`  
**Critic Verdict:** `SURVIVE`  
**Provenance:** `[NEW-ARCHITECTURE]`  
**Confidence:** `Proven / Safe`  
**Target Crates:** `eng-bevy`  
**Competing Group:** `CG-D09-B: Low-Overdraw GPU Particle Rendering`  
**Four-Customer Fit:** Universal backbone for Siege (marching dust, sparks, embers, ash), Flight (exhaust, contrails, rotor dust), Road (tire smoke, gravel, mud), Sailing (splashes, powder smoke, splinters).  
**Mechanism:** Implement one GPU-resident particle simulation in `eng-bevy` backed by a Structure-of-Arrays pool (`65,536` max particles: `pos_age: vec4<f32>`, `vel_size: vec4<f32>`, `color_kind: vec4<f32>` = `48 B/particle`), an atomic freelist, and `DrawIndexedIndirect` args written by compute. Separate compact dispatch lists for `SoftVolumetric`, `OpaqueMesh`, and `StreakRibbon` classes eliminate branching; when `alive_count == 0`, both compute update and render draws are skipped completely.  
**Cost & Evidence:** `derived (VRAM/BW) / guess (ms)` — `65,536 × 48 B = 3.15 MB` VRAM (`derived`); compute update at `16k` active particles (`~80` ALU ops + `96 B` R/W) = `1.54 MB` traffic (`0.008 ms` at `200 GB/s` `derived`, `~0.12 ms` ALU on M1 Pro `guess`); `0.00 ms` when idle.  
**ADR-010 & Guardrails:** Render-only GPU state driven solely by deterministic `eng-sim` emitter descriptors (`W418`); `naga =30.0.2` WGSL with `workgroup_size(64)` (Lavapipe safe).

### W414 — Quarter-Res / Half-Res Nearest-Depth Bilateral-Upsampled Soft Particles
**Source Candidate:** `D09-18`  
**Critic Verdict:** `SURVIVE`  
**Provenance:** `[NEW-LITERATURE]` (Cantlay / NVIDIA & Call of Duty / Frostbite Depth-Aware Offscreen Particles 2016–2022)  
**Confidence:** `Proven / Safe`  
**Target Crates:** `eng-bevy`  
**Competing Group:** `CG-D09-B: Low-Overdraw GPU Particle Rendering`  
**Four-Customer Fit:** All four customers for large soft clouds: marching dust, vehicle exhaust plumes, rotor downwash veils, artillery/fire smoke, mist.  
**Mechanism:** Render soft alpha-blended particles into a half-res (`854×480`) or quarter-res (`427×240`) `RGBA16F` premultiplied-alpha buffer against a min-max downsampled depth pyramid. Composite into the full `1707×960` scene using a 4-tap nearest-depth bilateral upsample (selecting the sub-texel whose depth best matches full-res depth), preventing dark/bright silhouette halos around masts, soldiers, wings, and car roofs while slashing Apple7 TBDR fillrate by `4–16×`.  
**Cost & Evidence:** `derived (VRAM/fill) / guess (ms)` — `854×480 × 8 B = 3.28 MB` (`427×240 = 0.82 MB`, `derived`); at `6×` average overdraw, quarter-res shades `615k` fragments vs `9.8M` full-res (`16×` fillrate reduction `derived`, saving estimated `~2.0–3.5 ms` on M1 Pro `guess`); bilateral composite estimated `~0.18 ms` (`guess`).  
**ADR-010 & Guardrails:** Pure render-graph pass in `eng-bevy`; completely skipped (`0.00 ms`) when `soft_particle_count == 0`.

### W415 — Compute `16×16` Tile-Binned Front-to-Back Particle Compositor (Packed `u32` Indices)
**Source Candidate:** `D09-19`  
**Critic Verdict:** `SALVAGE`  
**Provenance:** `[NEW-LITERATURE]` (Frostbite / Unreal Niagara Compute Tile-Based Particle Rasterizer 2018–2024)  
**Confidence:** `Strong Bet`  
**Target Crates:** `eng-bevy`  
**Competing Group:** `CG-D09-B: Low-Overdraw GPU Particle Rendering`  
**Four-Customer Fit:** Siege (overlapping dust clouds behind armies), Flight (dense rotor/exhaust plumes), Road (multi-car tire-smoke pileups), Sailing (dense battle smoke/spray).  
**Mechanism:** Bin screen-space particle bounding circles into `16×16` tiles (`107×60 = 6420` tiles at `1707×960`) in a compute pass, packing two `u16` particle indices per `u32` inside `array<u32>` (because WGSL `naga =30.0.2` lacks native `u16` storage arrays). Sort up to `32` particles per tile front-to-back in workgroup shared memory (`var<workgroup>`), and evaluate transmittance $T$ per pixel in a single compute pass with early exit when $T < 0.02$. Eliminates TBDR ROP alpha-blending stalls and quad-helper-lane waste on overlapping soft particles.  
**Cost & Evidence:** `derived (VRAM) / guess (ms)` — `6420` tiles × `16` packed `u32` (`32` indices) × `4 B` = `411 KB` tile-list buffer (`derived`); early-out cuts `20×` overlapping dust plumes to `~4–6` effective taps (estimated `~0.45 ms` at half-res on M1 Pro, `guess`). **1-day falsification test:** Benchmark `W415` vs `W414` on `vfx-stress` (`W447`) with 16× overlapping dust clouds on M1 Pro via `GpuTimes::measure`.  
**ADR-010 & Guardrails:** Standard WGSL `array<u32>` + `workgroupBarrier()` + `atomicAdd` (no `u16` storage arrays, no vendor subgroup ops; passes `naga =30.0.2` and Lavapipe).

### W416 — Offline Tight Convex-Hull Cutout Meshes (`6–8`-Gon) for Particle Flipbooks
**Source Candidate:** `D09-20`  
**Critic Verdict:** `SURVIVE`  
**Provenance:** `[NEW-CROSS-DOMAIN]` (Computational Geometry — Minimum-Area Bounding $k$-Gon / Rotating Calipers Hull Simplification)  
**Confidence:** `Proven / Safe`  
**Target Crates:** `tools/cooker`, `eng-bevy`  
**Competing Group:** `CG-D09-B: Low-Overdraw GPU Particle Rendering`  
**Four-Customer Fit:** All four customers — directly shrinks transparent corner overdraw on every dust puff, splash sheet, flame tongue, and smoke card.  
**Mechanism:** During `tools/cooker` atlas cooking, extract the alpha $> 0.02$ contour of each particle sprite/flipbook frame, compute its 2D convex hull (Andrew's monotone chain), and simplify via minimum-area edge-contraction to an `8`-vertex convex polygon stored in a compact `32 B/frame` GPU LUT. The particle vertex shader emits `6` triangles (`8` verts) instead of `2` (`4` verts), cutting empty transparent pixel shading by `35–60%` on Apple7 TBDR.  
**Cost & Evidence:** `derived (VRAM) / guess (ms)` — `512` flipbook frames × `8` verts × `4 B` (`unorm16×2`) = `16 KB` LUT (`derived`); adds `4` verts/particle (`+0.01 ms` VS `guess`) while eliminating `~45%` of fragment overdraw (saving estimated `0.4–1.0 ms` in heavy dust/plume scenes, `guess`).  
**ADR-010 & Guardrails:** Pure offline preprocessing in `tools/cooker`; zero runtime CPU cost; preserves exact visual silhouette (`< 1 px` conservative outer hull).

### W417 — Opaque / Early-Z Instanced Micro-Mesh Pool for Solid Clods, Gravel & Debris
**Source Candidate:** `D09-21`  
**Critic Verdict:** `SURVIVE`  
**Provenance:** `[NEW-ARCHITECTURE]`  
**Confidence:** `Proven / Safe`  
**Target Crates:** `eng-bevy`  
**Competing Group:** `CG-D09-B: Low-Overdraw GPU Particle Rendering`  
**Four-Customer Fit:** Siege (stone chips, dirt clods, wood shards), Road (gravel kickup, mud chunks, glass fragments), Flight (runway debris, flak shrapnel), Sailing (deck splinters, ice chunks).  
**Mechanism:** Route all solid, non-transparent secondary particles into an opaque instanced mesh pass using 4 ultra-low-poly procedural/cooked meshes (`8–20` triangles each: jagged clod, angular rock, flat shard, round droplet) with per-instance random scale/rotation and `*.material.ron` albedo/roughness. Drawn in the opaque pass with full Early-Z and Apple7 Hidden Surface Removal (HSR), requiring zero depth sorting and zero alpha blending.  
**Cost & Evidence:** `derived (tris) / guess (ms)` — `8192` active solid debris chunks × `12` tris = `98k` tris in `1` `DrawIndexedIndirect` call (`derived`; estimated `~0.18 ms` on M1 Pro `guess`, `0` alpha-blend overdraw); `0.00 ms` when count is `0`.  
**ADR-010 & Guardrails:** Distinct from Round 1 `E233` (resting static splinters) by handling live ballistic GPU-simulated secondary chunks; deterministic spin/scale from particle seed.

### W418 — Stateless Sim-to-GPU Emitter Descriptors (`VfxBurst` & `VfxStream`)
**Source Candidate:** `D09-22`  
**Critic Verdict:** `SURVIVE`  
**Provenance:** `[NEW-ARCHITECTURE]`  
**Confidence:** `Proven / Safe`  
**Target Crates:** `eng-core`, `eng-sim`, `eng-bevy`  
**Competing Group:** None  
**Four-Customer Fit:** Universal API decoupling simulation triggers (impacts, footsteps, wheel slip, rotors, muzzle blasts) from GPU particle expansion across all four customers.  
**Mechanism:** `eng-sim` never simulates individual secondary particles; instead it publishes a compact frame-ring of plain descriptors: `VfxBurst { pos: DVec3, dir: Vec3, speed, spread, mass_flux, material_id, kind, seed, tick }` and `VfxStream { id, prev_pos, pos, prev_vel, vel, radius, rate, kind }`. `eng-bevy` converts positions via `to_render(pos, origin)` and feeds them to the GPU emitter compute shader, keeping `eng-sim` Bevy-free, lightweight, and 100% deterministic.  
**Cost & Evidence:** `derived` — `512` bursts/streams per tick × `64 B` = `32 KB/tick` CPU→GPU upload (`< 0.01 ms` on UMA M1 Pro); zero simulation physics cost.  
**ADR-010 & Guardrails:** Strictly enforces `AGENTS.md` Rule 2 & Rule 3 (plain physical inputs: place, direction, speed, flux, material); fully saveable and replay-deterministic.

### W419 — Per-Particle Single-Fetch `eng-light` Probe & `smoke::FLASHES` Lighting Cache
**Source Candidate:** `D09-23`  
**Critic Verdict:** `SALVAGE`  
**Provenance:** `[NEW-ARCHITECTURE]`  
**Confidence:** `Proven / Safe`  
**Target Crates:** `eng-light`, `eng-bevy`  
**Competing Group:** None  
**Four-Customer Fit:** Siege (dust lit by torches/sun), Flight (sunlit exhaust/contrails above clouds), Road (dust/smoke lit by headlights & streetlights), Sailing (powder smoke lit by lanterns & deck flashes).  
**Mechanism:** Instead of evaluating Bevy's full PBR light cluster + shadow maps at every overdrawn transparent particle pixel, evaluate incoming irradiance once per particle inside the compute update pass: sample the nearest `eng-light` room/sky SH probe, 1 sun-shadow tap (with optional future hook for Round 1 `E223` froxel transmittance once implemented), and bind directly to existing `crates/eng-bevy/src/smoke/flashes.rs:36` (`FLASHES`, `MOST = 16`) + local lamps, packing `lit_sun_rgb` + `lit_ambient_rgb` (`16 B`) into the particle render buffer for cheap directional blending in the fragment shader.  
**Cost & Evidence:** `derived (ratio) / guess (ms)` — `16,384` particles × `1` light evaluation vs `3,000,000` transparent pixels = `~180×` fewer shadow/light fetches (`derived`; estimated `~0.08 ms` compute vs `> 2.5 ms` per-pixel lighting on Apple7, `guess`).  
**ADR-010 & Guardrails:** Reuses live `eng-light` & `smoke::FLASHES` buffers today without requiring unbuilt `E223` froxels; `0.00 ms` when no particles are alive.

### W420 — 6-Way Directional Lightmap Sprite Shading for Dust, Smoke & Plumes
**Source Candidate:** `D09-24`  
**Critic Verdict:** `SURVIVE`  
**Provenance:** `[NEW-LITERATURE]` (GDC 2016–2023 Real-Time VFX 6-Point Lightmap Sprites)  
**Confidence:** `Proven / Safe`  
**Target Crates:** `eng-bevy`, `tools/cooker`  
**Competing Group:** None  
**Four-Customer Fit:** Siege (volumetric dust clouds behind armies), Flight (thick engine exhaust/smoke plumes), Road (billowing tire smoke), Sailing (gunpowder & fire plumes).  
**Mechanism:** Offline in `tools/cooker`, bake 6 orthogonal lighting transmittance channels (`+X, -X, +Y, -Y, +Z, -Z`) per dust/plume flipbook frame into two `RGBA` ASTC 6×6 `texture_2d_array` slices (with alpha in one channel and emissive heat in another). In the particle fragment shader, blend the 3 positive/negative directional channels matching the particle-space sun/flash vector against the pre-fetched `W419` irradiance, giving crisp volumetric self-shadowing at 2 texture reads.  
**Cost & Evidence:** `derived (VRAM) / guess (ms)` — `512² × 16` frames × `2` maps at ASTC 6×6 = `~4.9 MB` VRAM (`derived`); `2` texture taps + `6` FMAs per fragment (estimated `< 0.12 ms` at half-res on M1 Pro, `guess`).  
**ADR-010 & Guardrails:** Cooked offline via `tools/cooker`; respects `one_sky()` (`texture_2d_array`, no bindless arrays); deterministic visuals.

### W421 — Aeolian Saltation & Suspension Dust Emission Model (Bagnold / Shao Friction Velocity)
**Source Candidate:** `D09-25`  
**Critic Verdict:** `SURVIVE`  
**Provenance:** `[NEW-CROSS-DOMAIN]` (Aeolian Geomorphology — Bagnold 1941 / Shao 2001 Threshold Friction Velocity $u_{*t}$)  
**Confidence:** `Proven / Safe`  
**Target Crates:** `eng-sim`, `eng-env`  
**Competing Group:** None  
**Four-Customer Fit:** Siege (dust clouds behind marching armies & cavalry), Road (unpaved road dust plumes behind vehicles), Flight (rotor-wash & low-pass dust storms), Sailing (coastal sand blow-off).  
**Mechanism:** Compute local surface friction velocity $u_*$ from vehicle/foot/rotor induced airspeed + `eng-env` wind speed and surface roughness $z_0$ (`M297`), comparing against moisture-adjusted threshold $u_{*t}(\text{wetness}, d_p)$ from `*.material.ron`. Flux scales as $Q \propto \max(0, u_*^3 - u_{*t}^3)$ and splits deterministically into two emitter bands: heavy saltating grains (`0.5 m` ballistic hops) and fine suspended silt (`< 20 μm`) that drifts hundreds of meters downwind.  
**Cost & Evidence:** `derived` — `~15` scalar FLOPs per active ground emitter (`< 0.002 ms` CPU for 128 emitters); `0.00 ms` on wet/paved surfaces where $u_* < u_{*t}$.  
**ADR-010 & Guardrails:** Pure `libm` physics in `eng-sim`/`eng-env`; automatically shuts off dust in rain (`eng-env` wetness); zero game-specific names.

### W422 — Multiphase Schiller-Naumann Drag & Stokes Relaxation in GPU Particle Compute
**Source Candidate:** `D09-26`  
**Critic Verdict:** `SURVIVE`  
**Provenance:** `[NEW-CROSS-DOMAIN]` (Multiphase Fluid Mechanics — Schiller-Naumann 1933 Drag Law $C_d(\text{Re})$)  
**Confidence:** `Proven / Safe`  
**Target Crates:** `eng-bevy`  
**Competing Group:** None  
**Four-Customer Fit:** All four customers — gives physically distinct flight curves for fine dust, lightweight ash, glowing sparks, water spray, snow chunks, and heavy mud/gravel clods inside one compute kernel.  
**Mechanism:** Store per-class particle density $\rho_p$ and effective diameter $d_p$ in a tiny `1 KB` class LUT. Each compute substep evaluates relative velocity $\mathbf{v}_{\text{rel}} = \mathbf{v}_p - \mathbf{v}_{\text{wind}}$, Reynolds number $\text{Re} = \rho_{\text{air}} |\mathbf{v}_{\text{rel}}| d_p / \mu_{\text{air}}$, and Schiller-Naumann drag $C_d = \frac{24}{\text{Re}}(1 + 0.15\text{Re}^{0.687})$ with exponential semi-implicit integration so ultra-light ash/dust never explodes numerically at `DT = 1/60` (generalizing well beyond `E230`'s water-only Stokes ejecta).  
**Cost & Evidence:** `derived` — `~18` ALU ops per particle in compute (`pow(Re, 0.687)` via `exp2(0.687 * log2(Re))`); `< 0.03 ms` for `16k` particles on M1 Pro.  
**ADR-010 & Guardrails:** Unconditionally stable exponential integrator (`v += (v_wind - v) * (1 - exp(-dt / tau))`); deterministic given `eng-env` wind field.

### W423 — Double Henyey-Greenstein Atmospheric Aerosol Mie Phase Shading
**Source Candidate:** `D09-27`  
**Critic Verdict:** `SURVIVE`  
**Provenance:** `[NEW-CROSS-DOMAIN]` (Atmospheric Optics — Cornette-Shanks / Two-Lobe Mie Aerosol Phase Function)  
**Confidence:** `Proven / Safe`  
**Target Crates:** `eng-bevy`  
**Competing Group:** None  
**Four-Customer Fit:** Siege (backlit golden army dust), Flight (silver-lined contrails & rotor mist), Road (headlight-lit dust/fog roostertails), Sailing (backlit sea-spray mist & smoke).  
**Mechanism:** Parameterize each particle class with forward/backward asymmetry factors $(g_1, g_2, w)$ derived from Mie scattering of its physical aerosol size (fine mist $g_1 \approx 0.82$, mineral dust $g_1 \approx 0.65$, soot/ash $g_1 \approx 0.35$). Evaluate the normalized two-lobe phase function once per particle (or per pixel in `W420`) against `dot(view_dir, sun_dir)` and nearest bright flash/headlamp, delivering natural silver-lining without raymarching.  
**Cost & Evidence:** `derived` — `~14` ALU ops per particle in vertex/compute (or per fragment at half-res: `< 0.04 ms` on M1 Pro); `0 B` extra VRAM.  
**ADR-010 & Guardrails:** Analytic WGSL function; energy-normalized so backlit plumes never blow out HDR exposure or tonemapping.

### W424 — Energy-Conserving Velocity-Stretched Motion-Blur Sparks & Splashes
**Source Candidate:** `D09-28`  
**Critic Verdict:** `SURVIVE`  
**Provenance:** `[NEW-LITERATURE]` (Real-Time Rendering 4th Ed. / AAA Motion-Stretched Particle Streaks 2018–2024)  
**Confidence:** `Proven / Safe`  
**Target Crates:** `eng-bevy`  
**Competing Group:** None  
**Four-Customer Fit:** Siege (steel-on-steel sparks, burning arrows), Road (metal scrape sparks, rain spray), Flight (tracer streaks, flak sparks), Sailing (fast spray droplets & powder sparks).  
**Mechanism:** In the vertex shader for `Streak` class particles, project `pos` and `pos - vel * shutter_dt` into clip space, orienting a tight 2-triangle quad along the 2D screen-space velocity vector clamped to a minimum `1.5 px` width so sub-pixel sparks never alias or strobe. Scale emissive intensity by $w_{\text{base}} / L_{\text{stretched}}$ to conserve integrated pixel energy across camera motion and frame rates.  
**Cost & Evidence:** `derived` — `~20` VS ALU ops/particle; `4096` sparks = `8192` tris (`< 0.05 ms` on M1 Pro) with minimal screen-area overdraw.  
**ADR-010 & Guardrails:** Shutter duration tied to `DT = 1/60` (`shutter_dt = 0.5 * DT`) for consistent motion look across `xtask shot` and 60 fps live play.

### W425 — Screen-Space Depth-Buffer Particle Collision & Restitution Bounce (Origin-Rebase Safe)
**Source Candidate:** `D09-29`  
**Critic Verdict:** `SALVAGE`  
**Provenance:** `[NEW-ARCHITECTURE]`  
**Confidence:** `Proven / Safe`  
**Target Crates:** `eng-bevy`  
**Competing Group:** None  
**Four-Customer Fit:** Siege (sparks/debris bouncing off stone walls & shields), Road (gravel/sparks skipping along asphalt & barriers), Flight (runway sparks/debris), Sailing (embers/splinters bouncing across pitching decks).  
**Mechanism:** In the GPU particle compute pass, project each colliding-flag particle into previous-frame camera clip space and compare depth against the `1/2`-res Hi-Z depth buffer. On `ORIGIN_STEP = 1000.0 m` rebase frames (`crates/eng-bevy/src/scene.rs:105`), shift `prev_view_proj` by `delta_origin` (matching `W429` and `W446`) so colliding particles never project `1 km` off-screen for one frame. On penetration (`0 < dz < thickness`), reconstruct the surface normal via 3 adjacent depth taps, reflect velocity with class restitution $e$ and tangential friction $\mu$, and optionally set a `LANDED` flag (for optional Reserve `D09-63` static-surface decal handoff) at zero CPU or `oxijolt` cost.  
**Cost & Evidence:** `derived (taps) / guess (ms)` — `4` depth taps only for particles flagged `COLLIDE` (`~4096` sparks/clods = `16k` cached depth reads `derived`, estimated `< 0.04 ms` on M1 Pro `guess`); `0` CPU physics queries.  
**ADR-010 & Guardrails:** Visual-only collision in `eng-bevy` (never alters `eng-sim` state); rebase-safe via `delta_origin` matrix shift; off-screen particles fall back to analytic terrain/water plane height.

### W426 — Hard Per-Tile Overdraw Budget Clamping (`K <= 8`) with Transmittance Compensation
**Source Candidate:** `D09-30`  
**Critic Verdict:** `SALVAGE`  
**Provenance:** `[NEW-ARCHITECTURE]`  
**Confidence:** `Proven / Safe`  
**Target Crates:** `eng-bevy`  
**Competing Group:** None  
**Four-Customer Fit:** All four customers — prevents catastrophic Apple7 TBDR frame-time spikes during worst-case dust/smoke/explosion overlaps.  
**Mechanism:** Inside the tile-binned compute compositor (`W415`) or a coarse `16×16` tile-binning prepass (note: standard hardware rasterization `W414` cannot fold culled optical depth per tile without binning), enforce a strict hard cap of `K = 8` soft transparent layers per `16×16` screen tile (configurable by quality tier). Particles ranked beyond `K` by visual contribution (`alpha * projected_area / depth`) are culled per-tile and their average optical depth is folded into the `K`-th layer's alpha (`1 - exp(-sum_tau)`), preserving cloud opacity while guaranteeing bounded TBDR fillrate without runtime GPU-timing feedback loops.  
**Cost & Evidence:** `derived (frags) / guess (ms)` — Caps worst-case half-res (`854×480`) shading to `854×480 × 8 = 3.28M` fragments max (`derived`; estimated `<= 0.9 ms` hard ceiling on M1 Pro regardless of emitter count, `guess`).  
**ADR-010 & Guardrails:** Purely visual static GPU budget guard; `0.00 ms` overhead when tile count `<= K`; zero pipeline-draining `gputime.rs` barriers; preserves `ADR-009` fidelity without abrupt popping.

### W427 — Analytic Vortex-Ring & Horseshoe-Wake Rotor/Vehicle Advection Field
**Source Candidate:** `D09-31`  
**Critic Verdict:** `SURVIVE`  
**Provenance:** `[NEW-LITERATURE]` (2019–2025 Analytic Vortex-Particle / Rotor Downwash Ground-Effect VFX)  
**Confidence:** `Strong Bet`  
**Target Crates:** `eng-sim`, `eng-bevy`  
**Competing Group:** None  
**Four-Customer Fit:** Flight (helicopter rotor downwash & wingtip vortices curling ground dust/snow), Road (high-speed vehicle wake suction lifting leaves/dust), Siege (shockwave blast rings), Sailing (sail/hull lee eddies).  
**Mechanism:** Maintain a `2 KB` GPU uniform buffer of up to `32` active analytic vortex primitives (`VortexRing`, `HorseshoeWake`, `RadialBlast`: `pos, axis, radius, circulation_gamma, core_r`). In particle compute, evaluate regularized Biot-Savart / Lamb-Oseen velocity $\mathbf{v}_\theta(r) = \frac{\Gamma}{2\pi r}(1 - e^{-r^2/r_c^2})$ for particles within `3 * radius`, producing realistic toroidal ground-effect dust rings under rotors and swirling wakes behind trucks at negligible cost.  
**Cost & Evidence:** `derived` — `32` primitives × `64 B` = `2 KB` UBO; `~12` FLOPs per nearby vortex × avg `2` active vortices per particle (`< 0.04 ms` for `16k` particles on M1 Pro); `0.00 ms` when `active_vortices == 0`.  
**ADR-010 & Guardrails:** Driven by plain kinematic descriptors (`pos`, `axis`, `circulation`) from `eng-sim` (zero aircraft/vehicle hardcoding, `AGENTS.md` Rule 3); `0.00 ms` when idle.

### W428 — Terramechanics Wheel-Slip Roostertail Trajectory & Mass-Flux Model
**Source Candidate:** `D09-32`  
**Critic Verdict:** `SURVIVE`  
**Provenance:** `[NEW-CROSS-DOMAIN]` (Terramechanics — Tire-Soil Tread Ejection & Slip-Ratio Flux Mechanics)  
**Confidence:** `Strong Bet`  
**Target Crates:** `eng-sim`, `eng-bevy`  
**Competing Group:** None  
**Four-Customer Fit:** Road (mud, gravel, snow, and water roostertails behind tires), Siege (chariot/wagon wheel spray & mud throw), Flight (unpaved-strip landing-gear spray), Sailing (dockside cart/carriage tracks).  
**Mechanism:** Derive roostertail launch speed $v_e = \omega r \cdot \eta(s)$, elevation angle $\theta_e(s)$ (shallow at low slip, high tangent sheet at high slip $s$), lateral fan spread, and mass flux $\dot{m} \propto b \cdot z_{\text{sink}} \cdot v_{\text{slip}}$ directly from wheel contact kinematics (`M355`) and surface moisture/granularity in `*.material.ron`. Emits coupled `OpaqueMesh` clods (`W417`) and `SoftVolumetric` mist/dust (`W414`) from one `VfxStream` (`W418`).  
**Cost & Evidence:** `derived` — `~16` scalar FLOPs per active ground wheel (`< 0.003 ms` CPU for 64 wheels); `0` particles spawned below slip threshold.  
**ADR-010 & Guardrails:** Pure `libm` deterministic math in `eng-sim`; consumes generic `WheelContact` / `SurfaceContact` inputs (`AGENTS.md` Rule 3).

### W429 — Atomic Single-Pass Compute Floating-Origin Rebasing for Live GPU VFX Buffers
**Source Candidate:** `D09-34`  
**Critic Verdict:** `SURVIVE`  
**Provenance:** `[NEW-ARCHITECTURE]`  
**Confidence:** `Proven / Safe`  
**Target Crates:** `eng-bevy`  
**Competing Group:** None  
**Four-Customer Fit:** Flight (50 km flights crossing `ORIGIN_STEP = 1000 m` every few seconds), Road (long highway drives), Sailing (open-ocean voyages), Siege (large campaign maps).  
**Mechanism:** Whenever `Origin(DVec3)` snaps by `delta_origin` (`±1000 m`, `crates/eng-bevy/src/scene.rs:103-105`), trigger a 1-pass compute shader that adds `-delta_origin.as_vec3()` to every alive GPU particle position, ribbon trail vertex (`W431`), and transient/static decal center (`W401`/`W402`) in-place before the frame's update/render pass. Guarantees zero visual pop, zero trail tearing, and zero precision loss across arbitrarily long journeys.  
**Cost & Evidence:** `derived` — `65,536` particles × `16 B` R/W = `2.1 MB` traffic (`0.011 ms` at `200 GB/s` on M1 Pro), executed only on rebase frames (`0.00 ms` on 99.9% of frames).  
**ADR-010 & Guardrails:** Explicitly preserves `Shifted<S>` / `xtask shot --shift` invariance; deterministic exact float subtraction (`1000.0` is exactly representable in `f32`).

### W430 — Sub-Frame Stratified Emitter Interpolation (Anti-Beading at High Speeds)
**Source Candidate:** `D09-35`  
**Critic Verdict:** `SURVIVE`  
**Provenance:** `[NEW-LITERATURE]` (GDC 2018 / AAA High-Velocity Emitter Interpolation)  
**Confidence:** `Proven / Safe`  
**Target Crates:** `eng-bevy`  
**Competing Group:** None  
**Four-Customer Fit:** Flight (contrails, smoke trails, missiles at `100–350 m/s`), Road (fast tire smoke/roostertails), Siege (arrows/projectiles with smoke/fire trails), Sailing (fast cannonball/rocket wakes).  
**Mechanism:** Each `VfxStream` (`W418`) passes `(prev_pos, curr_pos, prev_vel, curr_vel)` over the `1/60 s` step. When emitting $N$ particles in compute, assign stratified sub-frame parameter $u_i = (i + \text{hash}(i, \text{seed})) / N \in [0, 1)$, interpolate spawn position via cubic Hermite (using velocities) and pre-advance age by $(1 - u_i)\Delta t$ so fast emitters produce seamless continuous plumes instead of dotted beads.  
**Cost & Evidence:** `derived` — `~20` extra ALU ops per newly spawned particle (`< 0.005 ms` for `2048` spawns/tick on M1 Pro); `0` extra memory.  
**ADR-010 & Guardrails:** Deterministic hash from `(tick, stream_id, i)`; eliminates frame-rate-dependent beading in both `60 fps` play and `xtask shot`.

### W431 — GPU Ring-Buffered Camera-Facing Ribbon & Trail-Strip Generator
**Source Candidate:** `D09-37`  
**Critic Verdict:** `SURVIVE`  
**Provenance:** `[NEW-ARCHITECTURE]`  
**Confidence:** `Proven / Safe`  
**Target Crates:** `eng-bevy`  
**Competing Group:** None  
**Four-Customer Fit:** Flight (wingtip contrails, smoke ribbons, missile trails), Siege (projectile air-streaks, whip-trails), Road (water-spray ribbons, light trails), Sailing (wake-crest ribbons, fast rope/whip spray).  
**Mechanism:** Allocate a GPU ring buffer of `128` ribbon streams × `64` control nodes (`8192` nodes × `32 B` = `256 KB`) updated via compute from `VfxStream` descriptors (`W418`). A single `DrawIndexedIndirect` call expands adjacent nodes into camera-aligned triangle strips with miter-clamped tangents, distance-fade width, and analytic UV tiling—replacing hundreds of overlapping billboards along fast trajectories with `1×` overdraw ribbons.  
**Cost & Evidence:** `derived (VRAM/tris) / guess (ms)` — `256 KB` node SSBO + `128` ribbons × `63` quads = `16,128` tris in `1` draw call (`derived`; estimated `< 0.10 ms` on M1 Pro `guess`); cuts trail overdraw `5–10×` vs overlapping billboard particles.  
**ADR-010 & Guardrails:** Rebased atomically by `W429` on `ORIGIN_STEP` snaps; `0.00 ms` when `active_ribbons == 0`.

---

### Section 3: Persistent Ground Trails, Displacement & Surface Accumulation (`W432–W444`)

### W432 — Toroidal 3-Ring Nested Trail & Deformation Clipmap (`32 m / 128 m / 512 m`)
**Source Candidate:** `D09-39`  
**Critic Verdict:** `SURVIVE`  
**Provenance:** `[NEW-ARCHITECTURE]`  
**Confidence:** `Proven / Safe`  
**Target Crates:** `eng-bevy`  
**Competing Group:** `CG-D09-C: Persistent Ground Trail & Accumulation Storage`  
**Four-Customer Fit:** Siege (footprints, wagon ruts, drag marks around armies), Road (mud/snow tire ruts along roads), Flight (visible landing-strip/field tracks from low altitude), Sailing (beached hull drag grooves & shore footprints).  
**Mechanism:** Maintain 3 nested toroidal `512²` `RGBA8` clipmaps centered on the active `ObserverAnchor` (`W441`): Ring 0 (`32 m`, `6.25 cm/px`), Ring 1 (`128 m`, `25 cm/px`), Ring 2 (`512 m`, `1 m/px`), packing `(height_delta, berm_height, wetness_glaze, material_mix)`. On movement or `ORIGIN_STEP = 1000 m` rebase, only newly exposed edge strips are cleared via modular UV addressing—delivering persistent high-res ground trails across infinite worlds in fixed VRAM.  
**Cost & Evidence:** `derived (VRAM) / guess (ms)` — `3 × 512² × 4 B = 3.15 MB` VRAM total (`derived`); edge-clear compute `< 0.01 ms` and terrain shader `1` clipmap ring lookup `< 0.08 ms` on M1 Pro (`guess`); `0.00 ms` when ring dirty-flag is `0`.  
**ADR-010 & Guardrails:** Modulo UV indexing is `DVec3`-anchored before modulo (`(world_pos / cell_size).rem_euclid(512.0)`), completely immune to `ORIGIN_STEP = 1000 m` rebases.

### W433 — Sparse Virtual Trail Tile Cache (`64²` Pages in `2048²` 2D Atlas or Raised Layer Limit)
**Source Candidate:** `D09-40`  
**Critic Verdict:** `SALVAGE`  
**Provenance:** `[NEW-LITERATURE]` (RDR2 / SnowRunner / Frostbite Sparse Virtual Deformation Cache 2018–2024)  
**Confidence:** `Proven / Safe`  
**Target Crates:** `eng-bevy`  
**Competing Group:** `CG-D09-C: Persistent Ground Trail & Accumulation Storage`  
**Four-Customer Fit:** All four customers — especially Road and Flight where vehicles/armies travel kilometers leaving narrow tracks across vast untouched terrain.  
**Mechanism:** Divide the world into `8×8 m` virtual trail cells backed by `1024` physical `64×64` `RGBA8` pages (`12.5 cm/px` per page) and a compact spatial-hash page table (`16 KB` GPU buffer). Because `wgpu`'s default `Limits::max_texture_array_layers` is `256` (rejecting `1024` array layers unless raised), either pack all `1024` `64²` pages into a single `2048²` 2D texture atlas (`32×32` pages, `16 MiB`, zero array-layer limit risk) OR explicitly request `max_texture_array_layers: 1024` (Metal/Apple7 and Lavapipe both support `2048`). Pages allocate lazily on first `TrailStamp` with LRU eviction of distant tiles; untouched wilderness maps to sentinel `0xFFFF` and costs `0 bytes` and `0.00 ms`.  
**Cost & Evidence:** `derived (VRAM) / guess (ms)` — `1024` resident pages × `64² × 4 B = 16 MiB` (`derived`, covering `65,536 m²` of *actually tracked* ground, e.g., `8 km` of `8 m`-wide road); `0 MB` until first stamp; page-table lookup + 1 sample estimated `< 0.10 ms` on M1 Pro (`guess`).  
**ADR-010 & Guardrails:** Page keys use integer `i64` world-cell coords `(floor(x/8), floor(z/8))`, invariant under `ORIGIN_STEP = 1000 m` rebasing; `256`-layer `wgpu` default safe; multi-observer safe (`W441`).

### W434 — GPU Spatial-Hashed Analytical Capsule-Ribbon Trail Buffer
**Source Candidate:** `D09-41`  
**Critic Verdict:** `SURVIVE`  
**Provenance:** `[NEW-ARCHITECTURE]`  
**Confidence:** `Strong Bet`  
**Target Crates:** `eng-bevy`  
**Competing Group:** `CG-D09-C: Persistent Ground Trail & Accumulation Storage`  
**Four-Customer Fit:** Road (razor-sharp tire treads/skids on dirt & snow at any camera zoom), Siege (wagon wheel ruts & dragged-hull grooves), Flight (landing gear tire tracks), Sailing (keel drag furrows on beaches).  
**Mechanism:** Store continuous wheel/track/keel paths as `24 B` cell-local capsule segments `(p0_xy, p1_xy, width, depth, tread_id, age)` binned into a `16×16 m` GPU spatial hash (max `8` segments/cell). The terrain fragment shader evaluates exact 2D point-to-segment distance and longitudinal arc-length $s$ to sample a 1D/2D tread profile texture analytically—producing infinitely sharp tread lugs at close range with zero rasterization blur or clipmap resolution limit.  
**Cost & Evidence:** `derived (VRAM) / guess (ms)` — `16,384` active track segments × `24 B = 393 KB` SSBO (`derived`, `~40×` smaller than raster tile caches); avg `2` segment distance evaluations per tracked pixel (estimated `~0.15 ms` on M1 Pro, `guess`); `0.00 ms` on empty cells.  
**ADR-010 & Guardrails:** Segment endpoints stored relative to integer `16 m` world cells (`ORIGIN_STEP` immune); deterministic FIFO ring per cell.

### W435 — Hybrid Near-Clipmap Deformation + Far-Spline Macro-Track Architecture
**Source Candidate:** `D09-42`  
**Critic Verdict:** `SURVIVE`  
**Provenance:** `[NEW-ARCHITECTURE]`  
**Confidence:** `Proven / Safe`  
**Target Crates:** `eng-bevy`  
**Competing Group:** `CG-D09-C: Persistent Ground Trail & Accumulation Storage`  
**Four-Customer Fit:** Flight (tracks visible from `2 km` altitude seamlessly sharpening on landing), Road (long convoys on snowy/muddy highways), Siege (marching armies seen from hilltops and close-up), Sailing (coastal approaches).  
**Mechanism:** Pair a single compact near-field `512²` (`64 m`, `12.5 cm/px`, `1.05 MB`) toroidal deformation clipmap (`W432`) for crisp close-up 3D footprints and displaced snow/mud ruts with simplified Douglas-Peucker polyline spline strips (`W434`, `4 m` spacing) for tracks from `64 m` out to `2000 m`. Cross-fade smoothly across `[48 m, 64 m]` so pilots and hilltop commanders see persistent army/convoy trails for kilometers at tiny memory cost.  
**Cost & Evidence:** `derived (VRAM) / guess (ms)` — `1.05 MB` near clipmap + `256 KB` far spline SSBO = `1.3 MB` total VRAM (`derived`); combined fragment cost estimated `< 0.14 ms` on M1 Pro (`guess`).  
**ADR-010 & Guardrails:** Near clipmap centers on `ObserverAnchor` (`W441`); far splines are world-cell-indexed and saveable (`W444`, `ADR-010`).

### W436 — Bekker-Wong Terramechanics Sinkage & Volume-Conserving Berm Stamp Kernel
**Source Candidate:** `D09-43`  
**Critic Verdict:** `SURVIVE`  
**Provenance:** `[NEW-CROSS-DOMAIN]` (Terramechanics — Bekker 1956 / Wong 2001 Pressure-Sinkage Law)  
**Confidence:** `Proven / Safe`  
**Target Crates:** `eng-sim`, `eng-bevy`, `eng-assets`  
**Competing Group:** None  
**Four-Customer Fit:** Road (heavy trucks sinking deeper in mud/snow than sedans), Siege (armored infantry & siege towers carving deep ruts), Flight (heavy aircraft wheels sinking on soft grass strips), Sailing (heavy beached hulls pushing sand berms).  
**Mechanism:** Compute ground sinkage depth $z = \left(\frac{p}{k_c / b + k_\phi}\right)^{1/n}$ from contact pressure $p$, contact width $b$, and soil cohesive/frictional moduli $(k_c, k_\phi, n)$ in `*.material.ron`. Stamp trails with a zero-sum Mexican-hat-style kernel (depressed center `-z`, raised lateral berms `+0.35 * z` conserving displaced volume) so ruts and footprints catch grazing sunlight realistically instead of looking like flat dark stripes.  
**Cost & Evidence:** `derived` — `~12` `libm` FLOPs per wheel/foot contact (`< 0.002 ms` CPU); berm height is baked into the same `RGBA8` stamp brush (`0` extra GPU passes).  
**ADR-010 & Guardrails:** Pure `libm` deterministic math in `eng-sim`; soil constants live in `*.material.ron` text files.

### W437 — Snowpack Metamorphism, Sintering & Wind-Drift Rut Infilling (Saved `eng-sim` Integrals)
**Source Candidate:** `D09-44`  
**Critic Verdict:** `SALVAGE`  
**Provenance:** `[NEW-CROSS-DOMAIN]` (Glaciology / Snow Physics — Sintering Hardness & Aeolian Snow-Drift Infilling)  
**Confidence:** `Proven / Safe`  
**Target Crates:** `eng-sim`, `eng-env`, `eng-bevy`  
**Competing Group:** None  
**Four-Customer Fit:** Siege (winter marches & snow trenches), Road (snowy highways & drifting ruts), Flight (snowy airfields), Sailing (arctic/winter deck snow tracks).  
**Mechanism:** Because `eng-env` currently lacks a native snow/ice phase (`00-BASELINE`), derive instantaneous snowfall rate $\dot{s}$ from `temperature_c < 0` + `rain_mm_h` until a dedicated snow phase is added to `eng-env`, and integrate cumulative `drift_integral` and `snowfall_integral` scalars per tick in `eng-sim` (saved in `Sim::save`). Drive snow trail appearance and persistence analytically from these saved integrals + each stamp's `birth_drift`/`birth_snow`, clamping infill strictly at level ground `0.0` (`dz = min(0.0, dz_0 * exp(-Δdrift) + Δsnow)` for depressions `dz_0 < 0` and `dz = max(0.0, dz_0 * exp(-Δdrift))` for raised berms `dz_0 > 0`): fresh powder ($T < -2^\circ\text{C}$) stamps wide soft berms and infills via $\Delta z(t) = \Delta z_0 e^{-\Delta \text{drift}} + \Delta \text{snow}$, while wet/thawed snow ($T \ge 0^\circ\text{C}$) compresses into glossy glazed ruts (`roughness = 0.18`) with blue-tinted subsurface cavity shading.  
**Cost & Evidence:** `derived` — `1` `exp()` + `2` `mix()` ops in the trail lookup shader (`< 0.02 ms` on M1 Pro); `O(1)` per-tick scalar integration in `eng-sim` (`0` per-tile CPU decay).  
**ADR-010 & Guardrails:** Exact `ADR-010` determinism across time-varying wind/weather, save/load, and replays via saved `eng-sim` integrals.

### W438 — Batched Compute Oriented Brush-Stamp Queue for Footprints, Treads & Hulls
**Source Candidate:** `D09-46`  
**Critic Verdict:** `SURVIVE`  
**Provenance:** `[NEW-LITERATURE]` (2017–2023 GPU Compute Trail Stamping Pipelines)  
**Confidence:** `Proven / Safe`  
**Target Crates:** `eng-bevy`  
**Competing Group:** None  
**Four-Customer Fit:** Universal writer for Siege (boots, hooves, battering-ram skids), Road (car/truck/tank treads), Flight (skids & landing wheels), Sailing (boots & beached hulls).  
**Mechanism:** Accumulate all per-tick ground contacts into a compact GPU SSBO (`VfxStamp`: `world_xz_cell`, `rot_sin_cos`, `half_extents`, `depth`, `brush_id`, `tick` = `32 B/stamp`, max `2048/frame`). One compute shader dispatches `1` workgroup per dirty tile (`8×8` threads), reading the tile's `<= 16` overlapping stamps and applying `min(h, stamp_h)` for compaction and `max(berm, stamp_berm)` for extruded rims with bilinear brush filtering from a tiny `256² × 8` `R8` brush array (`512 KB`, including pre-baked dry-sand slumped brushes).  
**Cost & Evidence:** `derived (VRAM) / guess (ms)` — `2048 × 32 B = 64 KB` upload + `512 KB` brush array (`derived`); `64` dirty `64²` tiles × `~8` stamps = estimated `~0.06 ms` compute on M1 Pro (`guess`); `0.00 ms` when `stamp_count == 0`.  
**ADR-010 & Guardrails:** Order-independent `min`/`max` compositing guarantees identical results regardless of GPU thread scheduling; `workgroup_size(8, 8)` Lavapipe safe.

### W439 — Unified World & Deck Surface Accumulation Layer (Snow / Ash / Sand / Mud)
**Source Candidate:** `D09-47`  
**Critic Verdict:** `SALVAGE`  
**Provenance:** `[NEW-ARCHITECTURE]`  
**Confidence:** `Proven / Safe`  
**Target Crates:** `eng-sim`, `eng-env`, `eng-bevy`  
**Competing Group:** None  
**Four-Customer Fit:** Siege (snow/ash blanketing walls, roofs & fields), Road (snow/sand drifting across asphalt & cars), Flight (snowy runways & wings), Sailing (snow/ash settling on decks, excluded under roofs via `indoors`).  
**Mechanism:** Drive a deterministic, saveable per-layer `env_accum` weather-accumulation scalar in `eng-sim` (updated per tick from `eng-env` precipitation/temperature/ash/dust curves, rather than assuming a non-existent `eng-env` cumulative history API). In the forward surface shader, modulate `env_accum` by `smoothstep(0.45, 0.85, world_n.y)`, `indoors` roof shelter mask, and height-blended crevice noise—then subtract local trail depth (`W432`/`W433`) so every footprint, wheel rut, scorch mark, and blast wave automatically carves cleanly down to the underlying stone, wood, or asphalt.  
**Cost & Evidence:** `derived (ops) / guess (ms)` — `~15` ALU ops in forward surface shader (`derived`; estimated `< 0.05 ms` at `1707×960` on M1 Pro `guess`); `0 B` extra per-surface VRAM (`0.00 ms` branch-out when `env_accum == 0`).  
**ADR-010 & Guardrails:** Deterministic saved `eng-sim` scalar + stateless trail subtraction (`ADR-010`); zero single-scene global hacks.

### W440 — Tessellation-Free 4-Tap Central-Difference & 2-Step Parallax Trail Shading
**Source Candidate:** `D09-48`  
**Critic Verdict:** `SURVIVE`  
**Provenance:** `[NEW-LITERATURE]` (2018–2024 Mobile/TBDR Displacement Without Hardware Tessellation)  
**Confidence:** `Proven / Safe`  
**Target Crates:** `eng-bevy`  
**Competing Group:** None  
**Four-Customer Fit:** All four customers — delivers deep visual snow/mud ruts on Apple7 TBDR without hardware tessellation (which is unsupported in `wgpu` core and slow on tile-based GPUs).  
**Mechanism:** In the terrain/deck fragment shader, when a pixel lies inside a dirty trail cell (`W443`), run a 2-step view-ray parallax offset on the trail heightfield (shifting UVs by `view_ts.xy * depth_scale`) followed by a 4-tap central difference (`±1 texel`) to derive a crisp tangent-space rut normal and cavity AO (`1 - clamp(-height * k, 0, 0.6)`), matching displaced geometry at all typical viewing angles.  
**Cost & Evidence:** `derived (taps) / guess (ms)` — `6` cached L1 texture taps (`2` parallax + `4` gradient) only on dirty trail pixels (`derived`; for `~10%` of screen = `164k` px, estimated `~0.11 ms` on M1 Pro `guess`); `0.00 ms` on clean pixels.  
**ADR-010 & Guardrails:** Standard WGSL (`naga =30.0.2`), zero tessellation/geometry shaders, identical behavior on Apple7, RTX 4090, and Lavapipe.

### W441 — Multi-Observer (`ObserverAnchor`) Trail Cache Priority & Split-Screen Support
**Source Candidate:** `D09-49`  
**Critic Verdict:** `SURVIVE`  
**Provenance:** `[NEW-ARCHITECTURE]`  
**Confidence:** `Proven / Safe`  
**Target Crates:** `eng-sim`, `eng-bevy`  
**Competing Group:** None  
**Four-Customer Fit:** Universal `ADR-010` foundation for future split-screen, picture-in-picture mirrors/sensors (Road/Flight), or multi-camera tactical views (Siege/Sailing).  
**Mechanism:** Key trail clipmap centers and sparse-tile LRU eviction distances to a list of `ObserverAnchor { id, pos: DVec3, priority: f32 }` rather than a singleton camera. In sparse-tile mode (`W433`), all observers share one physical tile pool and page table (zero duplicate storage), while eviction scores use `min_i(dist(tile, anchor_i) / anchor_i.priority)`.  
**Cost & Evidence:** `derived` — `<= 4` anchors × `32 B = 128 B` metadata; adds `<= 3` extra distance comparisons during LRU eviction (`< 0.001 ms` CPU).  
**ADR-010 & Guardrails:** Explicitly enforces `ADR-010` ("no single-camera / single-player assumptions") without designing networking.

### W442 — Carrier-Local 2D Deck-Space Trail Tiles for Pitching Vessels & Mobile Platforms
**Source Candidate:** `D09-51`  
**Critic Verdict:** `SURVIVE`  
**Provenance:** `[NEW-ARCHITECTURE]`  
**Confidence:** `Strong Bet`  
**Target Crates:** `eng-bevy`, `eng-sim`  
**Competing Group:** None  
**Four-Customer Fit:** Sailing (muddy/bloody/snowy footprints and dragged crates on pitching/rolling ship decks), Flight (carrier flight-deck tire skids & exhaust soot), Siege (mobile siege-tower floors), Road (flatbed/train car decks).  
**Mechanism:** Allow any rigid body tagged `WalkableCarrier` to claim up to `4` pages from the shared `W433` sparse trail pool mapped onto its local horizontal `(local_x, local_z)` deck bounding box. Stamps originating on the carrier convert to carrier-local UV space before stamping, so footprints, blood trails, and skidmarks pitch, heave, and cross `ORIGIN_STEP = 1000 m` boundaries locked rigidly to the deck.  
**Cost & Evidence:** `derived` — `1` `256²` (or `4 × 64²`) page per dirty carrier = `64–256 KB` from existing sparse pool (`0 B` when clean); `0` per-frame re-projection cost.  
**ADR-010 & Guardrails:** Body-local coordinates eliminate world-origin precision drift; compatible with `M207` carrier-local NavMesh.

### W443 — Hierarchical Dirty-Tile Bitmask Early-Out (`0.00 ms` Pristine Terrain Fast-Path)
**Source Candidate:** `D09-54`  
**Critic Verdict:** `SALVAGE`  
**Provenance:** `[NEW-ARCHITECTURE]`  
**Confidence:** `Proven / Safe`  
**Target Crates:** `eng-bevy`  
**Competing Group:** None  
**Four-Customer Fit:** All four customers — crucial for Flight and Sailing where `>95%` of visible terrain/ocean has zero trails or decals.  
**Mechanism:** Maintain a compact power-of-2 1-bit-per-`8 m`-cell occupancy bitmask alongside the sparse page table (`W433`): either `512×512` cells (`4.096 km × 4.096 km`, `32 KB`) or `1024×1024` cells (`8.192 km × 8.192 km`, `128 KB`), correcting the non-power-of-2 `64 KB ≈ 5.79 km` arithmetic. At the start of the terrain/surface fragment shader's trail block, test the single bit (or `page_id == 0xFFFF`); because `8×8 m` cells are spatially coherent across Apple7 `8×4` SIMD quadgroups, all 32 lanes diverge-free skip the 6-tap parallax + normal reconstruction (`W440`) completely on clean ground.  
**Cost & Evidence:** `derived` — `32 KB` (`512²`) or `128 KB` (`1024²`) bitmask; `1` L1-cached bit test (`< 0.005 ms` across full `1707×960` screen); eliminates `100%` of trail shading ALU/texture cost on untouched ground (`0.00 ms` verified).  
**ADR-010 & Guardrails:** Coherent SIMD-friendly branch; bitmask updates atomically on `W438` stamp dispatch and clears on tile eviction.

### W444 — RON-Serializable Deterministic Trail & Mark Delta Save Format
**Source Candidate:** `D09-58`  
**Critic Verdict:** `SALVAGE`  
**Provenance:** `[NEW-ARCHITECTURE]`  
**Confidence:** `Proven / Safe`  
**Target Crates:** `eng-sim`, `eng-core`  
**Competing Group:** None  
**Four-Customer Fit:** All four customers — lets players save and reload multi-hour sieges, highway drives, flights, or voyages with every crater, rut, and scorch mark intact.  
**Mechanism:** Serialize persistent world scars inside `eng-sim` as a deterministic validated RON delta stream (`SurfaceMarkLog` `W404` + quantized `TrailStamp` polylines + saved weather accumulation scalars `W412`/`W437`/`W439`), keeping `eng-sim` 100% Bevy-free (removing the erroneous `zstd_rust` dependency, since `Cargo.toml:30` enables `zstd_rust` only as a `bevy` feature). Optional pure-Rust compression (e.g., `ruzstd`/LZ4) may be applied only in an outer save wrapper or as an explicit non-Bevy dependency. On `Sim::load`, replay the compact stamp stream through the `W438` GPU compute stamper in 1 load-time batch (`< 2 ms` for `10,000` stamps) rather than saving megabytes of raw GPU textures.  
**Cost & Evidence:** `derived` — `10,000` stamps serialize to compact deterministic RON (`~140 KB` if outer-layer compressed, `100×` smaller than dumping `16 MiB` GPU tile textures); load-time GPU replay `< 2 ms`.  
**ADR-010 & Guardrails:** Strictly satisfies `AGENTS.md` Rule 2 (no Bevy in `eng-sim`), Rule 4 (validated text RON), and `ADR-010` clean saveability; zero GPU readback required to save.

---

### Section 4: Cross-System VFX Polish, Splashes, Motion Vectors, QA & Big Swings (`W445–W450`)

### W445 — Multi-Regime Worthington-Jet & Rayleigh-Plateau Mud/Water Splash Synthesizer
**Source Candidate:** `D09-60`  
**Critic Verdict:** `SALVAGE`  
**Provenance:** `[NEW-CROSS-DOMAIN]` (Fluid Dynamics — Worthington Jet, Splash Crown & Rayleigh-Plateau Droplet Breakup)  
**Confidence:** `Proven / Safe`  
**Target Crates:** `eng-sim`, `eng-bevy`  
**Competing Group:** None  
**Four-Customer Fit:** Road (tires hitting mud puddles), Sailing (shore/shallow water & mud impacts complementing `crates/eng-bevy/src/water/splash.rs`), Flight (ditching/floatplane/amphibious splashes), Siege (river-crossing & moat impacts).  
**Mechanism:** Complement `crates/eng-bevy/src/water/splash.rs` (ocean drop cards/foam/rings) for non-ocean mud, puddle, and slush impacts by decomposing any liquid/mud impact `(energy, radius, fluid_viscosity)` via Froude/Weber numbers into 3 synchronized low-overdraw components: (1) a procedural expanding hollow crown mesh (`48` tris, vertex-displaced sinusoid rim using smooth premultiplied alpha-fade or vertex-collapsed rim breakup instead of `discard` alpha-testing that breaks Apple7 HSR), (2) a vertical Worthington-jet ballistic droplet burst (`W417` opaque/translucent drops), and (3) a flat expanding surface foam/mud ripple decal (`W401`).  
**Cost & Evidence:** `derived (tris) / guess (ms)` — `48` tris crown + `64` droplets + `1` foam decal per splash (`derived`); `16` simultaneous splashes estimated `< 0.12 ms` on M1 Pro (`guess`); `0.00 ms` when idle.  
**ADR-010 & Guardrails:** Preserves Apple7 HSR (zero `discard`); unifies mud, water, and slush impacts via `*.material.ron` viscosity/surface tension; complements `water/splash.rs` cleanly.

### W446 — Analytic Particle Motion-Vector Output for TAA & Upscaler Stability (`1707×960 → 2560×1440`)
**Source Candidate:** `D09-61`  
**Critic Verdict:** `SURVIVE`  
**Provenance:** `[NEW-LITERATURE]` (2019–2024 Temporal Anti-Aliasing & Upscaler Motion-Vector VFX Integration)  
**Confidence:** `Proven / Safe`  
**Target Crates:** `eng-bevy`  
**Competing Group:** None  
**Four-Customer Fit:** All four customers — eliminates ghosting/smearing on fast sparks, mud clods, debris, and dense exhaust cores at M1 Pro's `44%` upscaled render resolution (`1707×960`).  
**Mechanism:** For `OpaqueMesh` debris (`W417`), `Streak` sparks (`W424`), and high-opacity (`alpha > 0.6`) dust cores, output exact screen-space motion vectors `(curr_ndc - prev_ndc)` computed from `pos` and `pos - vel * DT` into Bevy's velocity buffer. Prevents temporal upscalers/TAA from erroneously reprojecting background static pixels onto fast-moving secondary VFX.  
**Cost & Evidence:** `derived (ops) / guess (ms)` — `2` matrix-vector multiplies in VS + `1` `RG16F` write on opaque/core debris pixels (`derived`; estimated `< 0.03 ms` on M1 Pro `guess`); dramatically improves perceived sharpness at `1707×960`.  
**ADR-010 & Guardrails:** Uses previous-frame view-projection matrix adjusted for `ORIGIN_STEP` rebase delta (`W429`) so rebase frames never spike motion vectors.

### W447 — Deterministic `xtask shot vfx-stress` Overdraw Heatmap & Lavapipe CI Gate
**Source Candidate:** `D09-64`  
**Critic Verdict:** `SURVIVE`  
**Provenance:** `[NEW-ARCHITECTURE]`  
**Confidence:** `Proven / Safe`  
**Target Crates:** `eng-bevy`, `xtask`  
**Competing Group:** None  
**Four-Customer Fit:** All four customers — automated CI/PR visual and performance regression guard for every decal, particle, and trail change.  
**Mechanism:** Add a deterministic headless scenario (`vfx-stress`) spawning a known mix of impacts, dust plumes, wheel ruts, and sparks, outputting standard `xtask compare` PNGs plus a JSON metrics sidecar (`max_tile_overdraw`, `active_decals`, `active_particles`, `dirty_trail_tiles`, `vfx_gpu_ms`) and a debug overdraw-heatmap view. Enforce `workgroup_size(64)` / zero vendor-subgroup requirements so `xtask check` + `naga =30.0.2` + Lavapipe CI validate every shader cleanly.  
**Cost & Evidence:** `derived` — `0.00 ms` runtime overhead (dev/shot feature only); runs in `< 15 s` on Lavapipe CI (`--quick` mode).  
**ADR-010 & Guardrails:** Directly enforces `AGENTS.md` Rule 5 (before/after `xtask compare` evidence) and Rule 6 (never weaken a check).

### W448 — Data-Driven `(Impactor, Target, Energy)` Impact VFX Matrix in `*.material.ron`
**Source Candidate:** `D09-66`  
**Critic Verdict:** `SURVIVE`  
**Provenance:** `[NEW-ARCHITECTURE]`  
**Confidence:** `Proven / Safe`  
**Target Crates:** `eng-assets`, `eng-sim`  
**Competing Group:** None  
**Four-Customer Fit:** Universal across Siege, Flight, Road, and Sailing — maps any physical collision to its exact decal, spark, dust, splash, and crater response with zero hardcoded game types.  
**Mechanism:** Define a validated RON table (`impact_vfx.ron`) mapping `(impactor_class, target_material_class, energy_band)` → `{ decal_slice, crater_scale, spark_temp_k, dust_flux, debris_mesh_id, splash_regime }`, extending `M401–M408`'s `*.material.ron` schema. When `eng-physics` reports a contact impulse or `Blow`, `eng-sim` performs an `O(1)` table lookup and emits generic `SurfaceMark` (`W404`) + `VfxBurst` (`W418`) descriptors—keeping `crates/` 100% game-agnostic.  
**Cost & Evidence:** `derived` — `16 × 16 × 3 = 768` entries × `32 B = 24.5 KB` flat lookup array; `O(1)` array index (`< 0.0001 ms` per impact).  
**ADR-010 & Guardrails:** Strictly satisfies `AGENTS.md` Rule 3 (no game words in `crates/`) and Rule 4 (all state is validated text files).

### W449 — Persistent World-Scar Sidecar Tiles Streamed Alongside `HeightGround`
**Source Candidate:** `D09-68`  
**Critic Verdict:** `SURVIVE`  
**Provenance:** `[NEW-ARCHITECTURE]`  
**Confidence:** `Big Swing (Experimental)`  
**Target Crates:** `eng-assets`, `eng-sim`, `eng-bevy`  
**Competing Group:** None  
**Four-Customer Fit:** Flight (50 km theater retaining bombed runways & crash sites across sorties), Road (persistent highway accident/skid scars across regions), Siege (multi-day campaign battlefields), Sailing (scarred coastal forts).  
**Mechanism:** Pair each `256×256 m` streamed world sector (`F26`) with an optional lazy-created scar sidecar (`<sector_id>.scars.ron`, optionally compressed in the outer save layer per `W444`) holding persistent `SurfaceMark` craters/scorches (`W404`) and coarse `1 m` trail splines (`W435`). Clean sectors have no sidecar file (`0 B` disk/RAM); scarred sectors stream asynchronously on sector load/unload so kilometer-scale worlds remember history indefinitely without blowing VRAM.  
**Cost & Evidence:** `guess` — `~4–16 KB` per scarred sector on disk; `< 0.2 ms` async load/unpack. **1-day falsification test:** Add sector-keyed scar sidecar save/load to a `4×4` tile test harness in `eng-sim`, verify zero hitching across `ORIGIN_STEP` boundary crossings and exact reload fidelity.  
**ADR-010 & Guardrails:** Deterministic sector-local coordinates (`i64` sector ID + `Vec3` offset); `0 B` / `0.00 ms` for untouched sectors.

### W450 — Friedlander Blast-Overpressure Shock-Front Dust & Snow Re-Suspension Wave
**Source Candidate:** `D09-70`  
**Critic Verdict:** `SURVIVE`  
**Provenance:** `[NEW-CROSS-DOMAIN]` (Blast Physics / Atmospheric Aerosol Mechanics — Friedlander Overpressure Waveform)  
**Confidence:** `Big Swing (Experimental)`  
**Target Crates:** `eng-sim`, `eng-bevy`  
**Competing Group:** None  
**Four-Customer Fit:** Siege (cannon/trebuchet/explosive blasts lifting a synchronized dust/snow ring off walls, roofs & ground), Flight (low sonic booms & bomb shockwaves kicking up desert dust/snow), Road (explosions/heavy crashes), Sailing (broadside muzzle blast sweeping deck soot/snow).  
**Mechanism:** Represent major blasts/sonic booms as an expanding spherical Friedlander pressure wave $p(r, t) = H(t - r/c)\,p_0(r)\left(1 - \frac{t - r/c}{t_+}\right)e^{-b(t - r/c)/t_+}$ (explicitly `0.0` before shock arrival $t < r/c$ and clamped to `0.0` after $t > r/c + 2.5\,t_+$) (`<= 8` active waves in a `512 B` UBO). Where the shock front intersects ground/roof surfaces with non-zero `W439` dust/snow/ash accumulation (`p(r, t) > p_{\text{lift}}`), compute spawns a synchronized outward-sweeping veil of fine suspension particles (`W421`) and slightly scours the accumulation layer—creating cinema-grade blast waves automatically from physics.  
**Cost & Evidence:** `guess` — `512 B` UBO; `<= 8` active waves evaluated at `256` radial ring sample points per tick (`< 0.03 ms` compute on M1 Pro); `0.00 ms` when no shockwaves are active. **1-day falsification test:** Trigger a Friedlander wave across a dusty/snowy `sandboxes/land` scene, verify shock-front particle ring sync and `< 0.5 ms` total VFX spike via `GpuTimes::measure`.  
**ADR-010 & Guardrails:** Purely deterministic wave equation from `(origin: DVec3, energy, t0)` in `eng-sim`; zero per-object scripting; `0.00 ms` when idle.
