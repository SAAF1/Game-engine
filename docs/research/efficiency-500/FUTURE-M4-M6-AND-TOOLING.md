# Future Milestones (M4–M6) & Dev/Cooker/CI Bonus Efficiency Ideas

> **Scope Notice:** Per user alignment, the **500 core ideas (`E001`–`E500`)** live strictly in currently coded or actively in-progress runtime systems (Domains `01`–`10`). This bonus appendix captures **40 high-leverage, non-counted ideas (`F01`–`F40`)** discovered during the audit that apply to **future milestones (M4–M6, `ENGINE-PLAN.md` Bricks 1–6, `LATER.md`)** and **offline cooker / headless CI / Lavapipe dev tooling**.

---

## Part A: Milestone 4 — Living Wind, Sails, Cloth & Dynamic Weather (`F01`–`F10`)

| ID | Title | Donor / Origin | Expected Payoff (`[G]`) | Key Spec Link |
|---|---|---|---|---|
| **F01** | **4-to-6 Mode PCA / Fourier Modal Sail Cloth** | `[PRIOR-EVOLVED]` / Modal Mechanics | `10–30×` cheaper than per-vertex XPBD on distant/multi-ship sails (`< 0.1 ms` for 40 sails) | `OUTLINE-M4-M6.md` §4 |
| **F02** | **Coarse-Mesh XPBD Sails + Analytic Wrinkle Normal Synthesis** | `[NEW-LITERATURE]` / Tension-Field Theory | `4–8×` fewer XPBD constraints (12×12 sim grid driving 48×48 visual normal wrinkles via principal strain!) | `OUTLINE-M4-M6.md` §4 |
| **F03** | **2-Capsule Analytic Mast/Spar Collision Replacing Triangle Mesh Cloth Colliders** | `[PRIOR-EVOLVED]` / Geometry | `8–15×` faster cloth-mast collision with zero sail clipping through spars | `OUTLINE-M4-M6.md` §4 |
| **F04** | **`u64` Sail-Tear Bitmask & Zero-Remesh Tatter Vertex Collapse** | `[PRIOR-EVOLVED]` / Bitboards | Instant cannonball holes through sails with zero CPU remeshing (`0.02 ms` GPU) | `ENGINE-PLAN.md` Brick 4 |
| **F05** | **1D Analytical Catenary + 2-Harmonic Wind Rope Sway (Zero XPBD for Rigging)** | `[NEW-CROSS-DOMAIN]` / Structural Cable Statics | Replaces 1,000+ spring-mass rope links per ship with a 6-op closed-form vertex catenary (`< 0.05 ms`) | `OUTLINE-M4-M6.md` §4 |
| **F06** | **Precomputed Lifting-Line Polar LUTs for `eng-aero` Sails & Wings** | `[NEW-CROSS-DOMAIN]` / Aerodynamics | Replaces iterative panel-method aerodynamics with 2D $(\alpha, \text{camber}) \to (C_L, C_D, C_M)$ bicubic LUT (`~0.01 ms`/ship) | `OUTLINE-M4-M6.md` §4 |
| **F07** | **Event-Driven Sub-Stepped Sail Furl/Brace Kinematics (0 Hz When Sheeted Home)** | `[NEW-CROSS-DOMAIN]` / Control Theory | Freezes yard/halyard constraint solving whenever braces aren't moving (`-80%` steady-sailing cloth CPU) | `OUTLINE-M4-M6.md` §4 |
| **F08** | **Distance-Cascaded Dynamic Sea-Weather Spectrum Blending (Pre-Normalized Basis Spectra)** | `[NEW-CROSS-DOMAIN]` / Signal Processing | Smooth calm→storm continuous transitions in `eng-ocean` by linear interpolation of 4 JONSWAP amplitude vectors without re-generating phases (`ADR-010` pure!) | `OUTLINE-M4-M6.md` §4 |
| **F09** | **Unified Ship-Local Rain/Snow/Spray Accumulation Grid (`wet` + `burnt` + `holed` + `shaded` 4-Channel Map)** | `[PRIOR-EVOLVED]` / Data Packing | Unifies `roofs.rs`, deck wetness, fire char, and plank holes into one `256²` `RGBA8` map per ship (`0.25 MB`, 1 read!) | `SPEED-IDEAS.md:796` |
| **F10** | **Dynamic Lightning-Driven Thunder Delay Queue & Cloud-Channel Ionization Glow** | `[NEW-CROSS-DOMAIN]` / Atmospheric Acoustics | Drives `eng-audio` thunder synthesis + room-GI sky impulse directly from `eng-env::Storm::flashes` with zero runtime raycasts | `SKY-PLAN.md:217` |

---

## Part B: Milestone 5 — Breaking Things, Fire Spread, Active Ragdolls & Autonomous Crew Minds (`F11`–`F22`)

| ID | Title | Donor / Origin | Expected Payoff (`[G]`) | Key Spec Link |
|---|---|---|---|---|
| **F11** | **Merged-Hull `u64` Breach Bitmask + Lazy Local 2 m Fracture Cluster Spawning** | `[PRIOR-EVOLVED]` / Lazy Materialization | Untouched hulls pay `0` fracture cost (1 merged mesh + 1 compound collider); only hit 2 m zones spawn breakable planks (`ENGINE-PLAN` Brick 4) | `ENGINE-PLAN.md` Brick 4 |
| **F12** | **Static Structural Load-Bearing Graph (`O(1)` Incremental Bridge/Articulation Updates)** | `[NEW-CROSS-DOMAIN]` / Graph Theory | Answers "does this wall/mast collapse when stone/plank X breaks?" via incremental dynamic connectivity instead of continuous Jolt tension solving (`ENGINE-PLAN.md:100`) | `ENGINE-PLAN.md` Brick 4 |
| **F13** | **Pre-Cooked Orthotropic Fracture Templates (Physika / Voronoi Grain-Aligned) Rotated & Impulse-Warped** | `[PRIOR-EVOLVED]` / Solid Mechanics | Reuses 8–12 grain-aligned oak/stone fracture patterns across hits instead of runtime 3D Boolean/Voronoi cutting (`< 0.1 ms`/hit vs `5–20 ms`) | `ENGINE-PLAN.md` Brick 4 |
| **F14** | **Analytical Kelvinlets (`O(1)` Elastic/Plastic Dent & Bending) for Non-Catastrophic Impacts** | `[NEW-LITERATURE]` / PIXAR Kelvinlets | Smooth cannonball gouges & hull/armor dents in closed form without finite-element meshing | `PRIOR-AUDIT-AND-RESCUES.md` §4.6 |
| **F15** | **16-Mode Precomputed Modal Vibration Subspaces Driving Both Structural Sound & Secondary Splinters** | `[NEW-LITERATURE]` / Modal Acoustics | One 16-float modal excitation per hit generates both physically accurate oak crack/boom audio (`eng-audio`) AND sympathetic dust/splinter emission! | `ENGINE-PLAN.md` Brick 3 |
| **F16** | **Pre-Baked Splinter Burst Micro-Library + 2.5D Heightmap-Bounce GPU Splinters (Only 2–4 Real Jolt Beams)** | `[PRIOR-EVOLVED]` / Hybrid Physics | Keeps full Jolt rigid-body physics for 2–4 lethal flying timbers while simulating 200+ cosmetic splinters on GPU (`100×` cheaper) | `SPEED-IDEAS.md:218` |
| **F17** | **Chunked Compound-Collider Rebuild Amortized Over 4 Ticks (`oxijolt` Shape Mutation Cure)** | `[NEW-CODE-AUDIT]` / Incremental Structures | Solves `ENGINE-PLAN.md:99` (rebuilding 1,000-part compound collider on hit) by partitioning hulls into 8–16 static sub-compounds so only one 60-part chunk rebuilds (`~0.1 ms` vs `5 ms` stall) | `ENGINE-PLAN.md:99` |
| **F18** | **Sparse `u64` Cellular Bitboard Fire & Heat Propagation on Ship/Building Wall Maps** | `[NEW-CROSS-DOMAIN]` / Bit-Parallel Automata | Advances 4,096 flammable 20 cm wall cells per tick in `64` bitwise ops (`< 0.01 ms`), reusing `eng-sim/src/solid.rs` and feeding directly into `eng-light` dynamic fire bounce! | `ENGINE-PLAN.md:89` |
| **F19** | **Active-Ragdoll Budget Pool (Max 8 Full 12-Part Jolt Ragdolls + Baked/Kinematic Fall-Limp Beyond 15 m)** | `[NEW-CODE-AUDIT]` / Resource Pooling | Mac benchmark `[M]` proved 50 driven 12-part ragdolls = `3.98 ms` (`0.08 ms`/body); pooling 8 near-player active ragdolls + cheap 3-body/animated collapse beyond 15 m caps ragdoll CPU at `< 0.7 ms` | `MAC-RESULTS-2026-12-27.md:31` |
| **F20** | **Squad-as-One-Brain / Micro-Station AI Controller (1 Decision per Gun Crew, Not per Sailor)** | `[PRIOR-EVOLVED]` / Swarm & Org Theory | Cuts autonomous mind inference calls `5–8×` (one gun-captain/watch mind assigns deterministic sub-orders to 6 crewmen via `LATER.md` single input door!) | `LATER.md:10-25` |
| **F21** | **Deterministic Async Inference Queue with Sticky-Plan Fallback for Small Local AI Minds (JEPA/SLM)** | `[NEW-CROSS-DOMAIN]` / Real-Time Systems | Runs small choosing models on idle E-cores/ANE at 1–2 Hz per active agent (`0 ms` main-thread stall), logging emitted orders at exact fixed step `S + K` so replay never re-runs inference (`ADR-010`) | `LATER.md:16-24` |
| **F22** | **Dual-Use `eng-light` Room-Portal Graph as Zero-Cost Moving-Deck Hierarchical NavMesh** | `[NEW-CROSS-DOMAIN]` / Graph Reuse | Reuses `eng-light`'s auto-discovered rooms + doors/hatches/ladders (`LIGHT-PLAN.md:51`) as the high-level HPA* navigation graph for crew pathfinding on rolling ships (`0` hand-authored nav links!) | `LIGHT-PLAN.md:51` |

---

## Part C: Milestone 6 — Large Worlds, Terrain, Foliage, Streaming & Flight (`F23`–`F31`)

| ID | Title | Donor / Origin | Expected Payoff (`[G]`) | Key Spec Link |
|---|---|---|---|---|
| **F23** | **CDLOD / Geometry-Clipmap GPU Terrain with `u16` Wavelet-Compressed Height Tiles** | `[NEW-LITERATURE]` / Signal Processing | Renders 16×16 km islands with `< 120k` triangles and `< 15 MB` RAM (vs 69 MB for a single 1 km @ 0.25 m Jolt grid!) | `OUTLINE-M4-M6.md` §6 |
| **F24** | **Procedural GPU-Driven Grass, Pebbles & Forest Scatter via Compute Indirect + Terrain Density Maps** | `[NEW-LITERATURE]` / Procedural Synthesis | Zero CPU entity count for 100k+ coastal pebbles/grass/shrubs; deterministic hash scatter culled against Hi-Z in `< 0.4 ms` | `OUTLINE-M4-M6.md` §6 |
| **F25** | **Distance-Tiered Island/Fleet 2.5D Octahedral Impostor & 10 Hz Horizon Cyclorama** | `[PRIOR-EVOLVED]` / Image-Based Rendering | Renders entire distant archipelagos and fleets beyond `800 m` in 1 draw call updated round-robin (`~0.1 ms` vs `8 ms`) | `SPEED-IDEAS.md:148` |
| **F26** | **Floating-Origin Sector Streaming with Asynchronous Jolt `HeightFieldShape` Background Builds** | `[NEW-CODE-AUDIT]` / Async Streaming | `eng-physics/README.md:72` measured 40–600 ms Jolt heightmap build stalls; building 256×256 m sub-tiles on worker threads and hot-swapping atomically eliminates frame hitches completely | `crates/eng-physics/README.md:65-72` |
| **F27** | **Quake-Style Room PVS Bitsets Derived Automatically from `eng-light::Rooms` Portal Sightlines** | `[PRIOR-EVOLVED]` / Visibility Graphs | Culls entire below-deck rooms and building interiors before ECS/transform/draw submission using the exact portal graph `eng-light` already computes! | `LIGHT-PLAN.md:51` |
| **F28** | **Sparse Virtual Texture (SVT) / Mip-Tail Feedback Streaming for Multi-Biome Worlds** | `[NEW-LITERATURE]` / Virtual Memory | Streams only screen-visible 128×128 texture pages from NVMe (`F_NOCACHE`), keeping open-world texture residency inside M1's `384–512 MB` budget | `OUTLINE-M4-M6.md` §6 |
| **F29** | **Flight-Speed Predictive Prefetch Cone & Adaptive Velocity-Linked LOD Bias** | `[NEW-CROSS-DOMAIN]` / Aerospace & Psychophysics | For high-speed flight games (`ENGINE-PLAN` Flight test), shifts chunk loading forward along $\mathbf{v}\cdot\Delta t$ and smoothly biases ground micro-detail down during high angular flow | `ENGINE-PLAN.md:11` |
| **F30** | **Cliffgen / Triplanar-Free Procedural Cliff Shell Instancing with Shared Weathering Masks** | `[PRIOR-EVOLVED]` / Asset Instancing | Replaces heavy triplanar terrain-cliff shaders (`3×` fetches) with instanced modular cliff shells (`docs/references/terrain-and-cliffs.md`) sharing 1 compressed texture array | PR `#153` |
| **F31** | **Deterministic Statistical Stock-Flow Simulation for Unloaded Out-of-Range World Sectors** | `[PRIOR-EVOLVED]` / Macroeconomics | Advances far towns, fleets, patrols, and weather fronts as closed-form ODEs/timers when `> 2 km` from all players, materializing full entities seamlessly on approach (`ADR-010` exact!) | `SPEED-IDEAS.md:410` |

---

## Part D: Offline Cooker, Asset Pipeline, Headless Lavapipe & CI Speedups (`F32`–`F40`)

| ID | Title | Donor / Origin | Expected Payoff (`[G]`) | Key Tool/File |
|---|---|---|---|---|
| **F32** | **Cook-Time Parallel `meshoptimizer` Vertex-Cache, Overdraw & `12-Byte` Quantization Pass** | `[NEW-CODE-AUDIT]` / Asset Cooking | Moves `reuse.rs` load-time triangle reordering offline into `tools/cooker` AND pre-quantizes vertex attributes, cutting startup time & VRAM simultaneously | `tools/cooker`, `crates/eng-bevy/src/reuse.rs` |
| **F33** | **Offline Pre-Baking of `walls.rs` Hull `Reach` Visibility Tables into Cooked `.model.ron` Sidecars** | `[NEW-CODE-AUDIT]` / Build-Time Caching | Eliminates the **`27-second` startup CPU storm** (`SPEED-IDEAS.md:604`) recomputing 2,281 hull ray-visibility spots every time a ship loads! | `crates/eng-bevy/src/walls.rs` |
| **F34** | **Cook-Time `ASTC 5×5 / 6×6 / 8×8` Per-Channel Profile Selection + Pre-Cooked Smoke KTX2** | `[NEW-CODE-AUDIT]` / Texture Compression | Replaces hardcoded `ASTC 4×4` in `tools/cooker/src/encode-worker.mjs:39` and raw RGBA8 smoke arrays with channel-tuned block sizes (albedo 6×6, ORM/mask 8×8, normals 5×5), slashing package size & load times `4–8×` | `tools/cooker/src/encode-worker.mjs` |
| **F35** | **Persistent `eng-shot` Lavapipe Shader-Cache & Studio Daemon Reuse Across CI Scenarios** | `[NEW-CODE-AUDIT]` / Build/CI Systems | Eliminates repeated Vulkan/Lavapipe pipeline compilation (`~5–15 s` per invocation) across multi-scenario `cargo xtask shot` CI matrices by keeping one warm `studio` process with scene hot-swap | `crates/eng-bevy/src/studio.rs`, `xtask/` |
| **F36** | **Cook-Time Precomputed `eng-light` Static-Hull `Room` & Opening-Share Basis Sidecars** | `[NEW-CODE-AUDIT]` / Offline Baking | Eliminates startup room-flooding and initial BVH ray-casting latency on unmodified ships/buildings while preserving instant live incremental updates when doors move or walls break | `crates/eng-light/src/` |
| **F37** | **Perceptual SSIM / Flip / ΔE2000 Automated Regression Gate Replacing Raw Pixel Diffs** | `[NEW-CROSS-DOMAIN]` / Computer Vision | Prevents harmless stochastic/blue-noise/f16 dithering improvements from tripping naive per-pixel thresholds in `cargo xtask compare` while catching real visual regressions tighter (`ADR-006`) | `xtask/` |
| **F38** | **Offline `PercepTune` (`ΔJOD/Δms`) Automated Shader Variant Search on Idle Mac Runner** | `[PRIOR-EVOLVED]` / Evolutionary Compiler Search | Uses `arXiv:2612.40376` Pareto search on `@saaf1`'s M1 Pro overnight to auto-discover faster `water.wesl`/`surface.wesl` algebraic approximations verified against perceptual JOD `< 0.05` | `SPEED-IDEAS.md:197` |
| **F39** | **Incremental Content-Hashed `tools/characters` & `tools/cooker` Dependency Cache** | `[NEW-CODE-AUDIT]` / Build Systems | Skips re-running Blender/Node texture encoding & mip generation when source glTF/RON recipe hashes match, cutting asset iteration loops from minutes to `< 2 s` | `tools/cooker/`, `tools/characters/` |
| **F40** | **Automated Static WGSL/WESL Register-Pressure & `discard`/HSR Linter in `tools/shader-check`** | `[NEW-CODE-AUDIT]` / Static Analysis | Fails CI or warns automatically if a new opaque/water shader reintroduces `discard`, `frag_depth`, `STORAGE_BINDING` on full-res RTs, or unguarded loop-invariant fetches (preventing future regressions of `E001`–`E500`!) | `tools/shader-check/` |
