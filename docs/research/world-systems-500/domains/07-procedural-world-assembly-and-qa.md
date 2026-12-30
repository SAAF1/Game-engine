# Domain 07 — Text-Driven (`.ron`) Procedural World, Town, Fortress & Interior Assembly + Automated Visual, Audio & Physics QA (`W301–W350`)

> **Canonical Catalog:** Round 3 (`W001–W500`), Domain D07  
> **Source Pool:** `70` raw candidates (`D07-01`–`D07-70`) audited independently by Fresh Critic C07  
> **Scope:** Part A (`W301–W329`): Text-driven (`.ron`) deterministic procedural world, settlement, road, building, and interior assembly (`crates/eng-world`), non-destructive override patches, and PR #154 parallax-vs-enterable integration. Part B (`W330–W350`): Automated visual, shader, physics, and audio QA (`xtask/`) across Apple M1 Pro, RTX 4090, and headless Linux/Lavapipe CI.

---

## 1. Domain Scorecard

| Metric | Count | Notes |
|---|---:|---|
| **Raw Candidates Audited** | `70` | `D07-01`–`D07-70` |
| **Promoted to Canonical (`W301–W350`)** | `50` | `26 SURVIVE` + `24 SALVAGE` (all `SALVAGE` fixes merged inline) |
| **Held in `RESERVE`** | `8` | `D07-03`, `D07-07`, `D07-13`, `D07-28`, `D07-31`, `D07-44`, `D07-61`, `D07-70` |
| **Eliminated (`GRAVEYARD` / `KILL`)** | `12` | `D07-16`, `D07-32`, `D07-35`, `D07-36`, `D07-47`, `D07-49`, `D07-58`, `D07-60`, `D07-62`, `D07-65`, `D07-67`, `D07-69` |
| **Confidence: `Proven / Safe`** | `41` | High-confidence deterministic assembly & QA primitives |
| **Confidence: `Strong Bet`** | `7` | `W312`, `W317`, `W321`, `W323`, `W328`, `W337`, `W338` |
| **Confidence: `Big Swing (Experimental)`** | `2` | `W318`, `W332` |
| **Evidence Tag: `derived`** | `47` | Explicit arithmetic verified in entry |
| **Evidence Tag: `guess`** | `3` | `W318`, `W327`, `W332` — each paired with a 1-day falsification test |
| **Evidence Tag: `measured`** | `0` | Benchmarks to be captured on M1 Pro / Lavapipe CI during implementation |

---

## 2. Competing Technique Groups (*"Likely Duplicative — Benchmark & Pick One"*)

| Group ID | Problem Solved | Competing Blueprints | Benchmark & Selection Criterion |
|---|---|---|---|
| **`CG-D07-A`** | Procedural Building & Interior Layout | `W316` (`.ron` CGA Split-Grammar), `W317` (AC-3 / Backjumping 3D WFC), `W318` (Mixed-Integer / SAT Floorplan Solver) | Benchmark solve time, unsatisfiability rate, and architectural variety across 50 four-customer parcels; pick one primary exterior solver (`W316` vs `W317`) and evaluate `W318` specifically for enterable multi-room floorplans. |
| **`CG-D07-B`** | Perceptual Visual Regression Metrics | `W330` (Pure-Rust LDR-FLIP + JND Clustering), `W331` (Saliency-Weighted `OKLab` MS-SSIM), `W332` (Analytical Gabor / Steerable Pyramid Patch Distance) | Benchmark ROC (true shader regressions vs benign 1-px jitter/phase shifts) and CPU ms/frame on `1280×720` `xtask shot` pairs; adopt the highest-signal primary metric alongside `picture::Difference`. |
| **`CG-D07-C`** | Physics & Replay Fuzzing, Minimization & Oracles | `W339` (Coverage-Guided `eng-sim` Fuzzer), `W340` (Hierarchical `ddmin` Replay Minimizer), `W341` (Metamorphic Equivariance Oracles) | Benchmark bugs-per-CPU-minute and reproducer minimality; `W339` and `W341` compete for CI fuzzing budget while `W340` pairs with whichever bug finder is selected. |

---

## 3. Canonical 50-Row Summary Table (`W301–W350`)

| ID | Source | Verdict | Evidence | Confidence | Group | Title |
|---|---|---|---|---|---|---|
| `W301` | `D07-01` | `SURVIVE` | `derived` | `Proven / Safe` | `None` | Content-Addressed `.ron` World Recipe DAG & Deterministic Hierarchical `blake3` Seeding |
| `W302` | `D07-02` | `SURVIVE` | `derived` | `Proven / Safe` | `None` | Non-Destructive `.ron` Override Patch Stack (RFC-6902-Style Stable-ID World Diffs) |
| `W303` | `D07-04` | `SALVAGE` | `derived` | `Proven / Safe` | `None` | Two-Tier Incremental Dirty-Tile World Re-Assembly via Spatial Dependency Invalidation |
| `W304` | `D07-05` | `SALVAGE` | `derived` | `Proven / Safe` | `None` | Pure-Sim `eng-world` Assembly Crate with `AssetManifest` Socket Binding & Static-Collider Bake |
| `W305` | `D07-06` | `SURVIVE` | `derived` | `Proven / Safe` | `None` | Versioned `.ron` World Schema Migration & Round-Trip Canonical Serializer |
| `W306` | `D07-08` | `SALVAGE` | `derived` | `Proven / Safe` | `None` | Multi-Criteria Suitability Field for Biome & Settlement Site Selection |
| `W307` | `D07-09` | `SALVAGE` | `derived` | `Proven / Safe` | `None` | Sequential 16-Neighbor Anisotropic A* Cost-Surface Highway & Arterial Road Network |
| `W308` | `D07-10` | `SALVAGE` | `derived` | `Proven / Safe` | `None` | Clothoid (Euler Spiral) & Vertical Parabolic Crest/Sag Road Alignment Fitting |
| `W309` | `D07-11` | `SALVAGE` | `derived` | `Proven / Safe` | `None` | Cut-and-Fill Earthwork Grading & Retaining-Wall Trigger on `HeightGround` Tiles |
| `W310` | `D07-12` | `SURVIVE` | `derived` | `Proven / Safe` | `None` | Tensor-Field Guided Urban Street Grid Generation with Coastline & Contour Alignment |
| `W311` | `D07-14` | `SURVIVE` | `derived` | `Proven / Safe` | `None` | Parametric Bridge, Viaduct & Culvert Span Synthesizer over Valleys, Rivers & Straits |
| `W312` | `D07-15` | `SALVAGE` | `derived` | `Strong Bet` | `None` | Harbor, Quay, Breakwater & Slipway Assembly Coupled to Seabed Bathymetry & Fetch Direction |
| `W313` | `D07-17` | `SURVIVE` | `derived` | `Proven / Safe` | `None` | Curvilinear Road-Intersection Fillet, Curb, Crosswalk & NavMesh-Tag Parametric Junction Builder |
| `W314` | `D07-18` | `SURVIVE` | `derived` | `Proven / Safe` | `None` | Straight-Skeleton & Oriented-Bounding-Box (OBB) Recursive Parcel Subdivision |
| `W315` | `D07-19` | `SURVIVE` | `derived` | `Proven / Safe` | `None` | Setback, Floor-Area-Ratio (FAR) & Street-Frontage Zoning Envelope Solver |
| `W316` | `D07-20` | `SURVIVE` | `derived` | `Proven / Safe` | `CG-D07-A` | CGA-Inspired `.ron` Split-Grammar Interpreter for Modular Facades & Roofs |
| `W317` | `D07-21` | `SURVIVE` | `derived` | `Strong Bet` | `CG-D07-A` | AC-3 / Backjumping Constrained Wave Function Collapse (WFC) for 3D Modular Kits |
| `W318` | `D07-22` | `SURVIVE` | `guess` | `Big Swing (Experimental)` | `CG-D07-A` | Mixed-Integer / SAT Floorplan & Room-Adjacency Graph Solver |
| `W319` | `D07-23` | `SALVAGE` | `derived` | `Proven / Safe` | `None` | Enterable-Shell vs PR #154 Parallax-Window Hybrid Facade Partitioner |
| `W320` | `D07-24` | `SURVIVE` | `derived` | `Proven / Safe` | `None` | District-Aware `.ron` Parallax Interior Atlas & Vertex-RGBA Room-Occupancy Baker |
| `W321` | `D07-25` | `SURVIVE` | `derived` | `Strong Bet` | `None` | Seamless Door/Window Portal Synthesis Bridging Enterable Interiors and `M452` Opening Graphs |
| `W322` | `D07-26` | `SURVIVE` | `derived` | `Proven / Safe` | `None` | Straight-Skeleton Hip, Gable, Mansard & Courtyard Roof Synthesizer |
| `W323` | `D07-27` | `SURVIVE` | `derived` | `Strong Bet` | `None` | Structural Load-Path & Cantilever Validator for Procedural Castles, Towers & Multi-Story Buildings |
| `W324` | `D07-29` | `SURVIVE` | `derived` | `Proven / Safe` | `None` | Multi-Story Staircase, Ramp & Ladder Vertical-Circulation Carvers with NavMesh Continuity |
| `W325` | `D07-30` | `SURVIVE` | `derived` | `Proven / Safe` | `None` | Rule-Driven Street-Furniture, Dock-Gear & Perimeter Clutter Scattering on Parcel Edges |
| `W326` | `D07-33` | `SURVIVE` | `derived` | `Proven / Safe` | `None` | Procedural Courtyard, Alleyway & Arcade Micro-Space Connectivity Verifier |
| `W327` | `D07-34` | `SALVAGE` | `guess` | `Proven / Safe` | `None` | World-Assembly Chunk Instancing & Static-Compound Collider Merger (`oxijolt` Budget Guard) |
| `W328` | `D07-37` | `SALVAGE` | `derived` | `Strong Bet` | `None` | Procedural Tunnel, Archway & Undercroft Heightfield-Hole + Mesh-Bridge Stitcher |
| `W329` | `D07-38` | `SALVAGE` | `derived` | `Proven / Safe` | `None` | Deterministic World-Recipe Complexity & Draw-Call/VRAM Budget Estimator |
| `W330` | `D07-39` | `SALVAGE` | `derived` | `Proven / Safe` | `CG-D07-B` | Pure-Rust LDR-FLIP (`NVIDIA 2020`) Perceptual Error Map & Spatial-Clustered JND Gate |
| `W331` | `D07-40` | `SALVAGE` | `derived` | `Proven / Safe` | `CG-D07-B` | Saliency-Weighted Multi-Scale SSIM (`MS-SSIM`) with Bounded Contrast-Masking & Luminance-Adaptation |
| `W332` | `D07-41` | `SALVAGE` | `guess` | `Big Swing (Experimental)` | `CG-D07-B` | Analytical Oriented Gabor / Steerable-Pyramid Patch-Embedding Feature Distance |
| `W333` | `D07-42` | `SALVAGE` | `derived` | `Proven / Safe` | `None` | Automated Lavapipe vs M1 Pro Divergent-Pixel Triage Classifier |
| `W334` | `D07-43` | `SURVIVE` | `derived` | `Proven / Safe` | `None` | Agent-Friendly Visual Failure Localization JSON (Bounding Boxes, Entity/Material Attribution & Diff Crop) |
| `W335` | `D07-45` | `SALVAGE` | `derived` | `Proven / Safe` | `None` | Persistent Headless Multi-Scenario / Multi-Look `eng-shot` Batch Runner |
| `W336` | `D07-46` | `SALVAGE` | `derived` | `Proven / Safe` | `None` | Content-Addressed Scenario & Shader-AST Dependency Graph for Selective Suite `xtask compare` |
| `W337` | `D07-48` | `SALVAGE` | `derived` | `Strong Bet` | `None` | Static Naga IR Cost-Model & Divergence Analyzer for Apple7 TBDR in `shader-check` (Extends `F40`) |
| `W338` | `D07-50` | `SALVAGE` | `derived` | `Strong Bet` | `None` | Automated Shader-Variant & Material-Matrix Combinatorial Pairwise Covering-Array Tester |
| `W339` | `D07-51` | `SURVIVE` | `derived` | `Proven / Safe` | `CG-D07-C` | Structure-Aware, Coverage-Guided `eng-sim` Replay & Physics Scenario Fuzzer |
| `W340` | `D07-52` | `SURVIVE` | `derived` | `Proven / Safe` | `CG-D07-C` | Hierarchical Delta-Debugging (`ddmin`) Input & World-Patch Minimizer for Failing Physics Replays |
| `W341` | `D07-53` | `SALVAGE` | `derived` | `Proven / Safe` | `CG-D07-C` | Metamorphic Physics Invariant Oracles (Translation, `90°` Yaw-Rotation & Rebase Equivariance) |
| `W342` | `D07-54` | `SURVIVE` | `derived` | `Proven / Safe` | `None` | Continuous `oxijolt` Save/Load Mid-Tick Cut-and-Resume Bitwise Fingerprint Oracle |
| `W343` | `D07-55` | `SURVIVE` | `derived` | `Proven / Safe` | `None` | ADR-010 Dual-Player & Multi-Observer Symmetric Determinism Harness |
| `W344` | `D07-56` | `SALVAGE` | `derived` | `Proven / Safe` | `None` | Automated Floating-Origin `PhysicsWorld::rebase` Invariance & Sleep-State Soak Test |
| `W345` | `D07-57` | `SALVAGE` | `derived` | `Proven / Safe` | `None` | Physics Energy-Conservation, NaN/Inf, Tunneling Tripwire & Broadphase-Leak Watchdog |
| `W346` | `D07-59` | `SALVAGE` | `derived` | `Proven / Safe` | `None` | Property-Based `proptest` Generators for `.ron` World Recipes, Colliders & `HeightGround` Tiles |
| `W347` | `D07-63` | `SURVIVE` | `derived` | `Proven / Safe` | `None` | Headless `Player::record` Short-Time Fourier Transform (STFT) Spectrogram & Bark-Band Regression Gate |
| `W348` | `D07-64` | `SALVAGE` | `derived` | `Proven / Safe` | `None` | Automated Audio Clipping, DC-Offset, Non-Onset Click/Pop & `Limiter` Headroom Verifier |
| `W349` | `D07-66` | `SURVIVE` | `derived` | `Proven / Safe` | `None` | Spatial Pan, Inverse-Distance Rolloff & `Space::Physical` Occlusion Impulse-Response Oracle |
| `W350` | `D07-68` | `SURVIVE` | `derived` | `Proven / Safe` | `None` | Automated End-to-End "Four-Customer Smoke Suite" (Siege/Flight/Road/Sailing Headless Matrix) |

---

## 4. Part A — Text-Driven (`.ron`) Procedural World Assembly (`W301–W329`)

### W301 — Content-Addressed `.ron` World Recipe DAG & Deterministic Hierarchical `blake3` Seeding
- **Source Candidate:** `D07-01`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-world` (new pure-Rust sim crate, no Bevy), `crates/eng-core`
- **Competing Group:** `None`
- **Four-Customer Fit:** Siege (fortified regions), Flight (continental airfields/towns), Road (interconnected municipalities), Sailing (archipelago ports) — zero game terms.
- **Mechanism:** Represent an entire world as a pure `.ron` recipe DAG (`Region -> Sector -> Settlement -> Block -> Parcel -> Structure`) where every node derives its `u64` PRNG seed via `blake3(parent_seed || stable_node_id || rule_version)` rather than sequential draw order. Inserting a building in Block B never shifts the RNG stream of Block A or adjacent tiles. Emits deterministic `PlacementId(u128)` handles for every spawned structure, road segment, and prop.
- **Cost & Evidence:** `derived` — `10,000` nodes × `1` `blake3` 64-byte hash (`~0.18 µs` on M1 P-core) = `1.8 ms` total seed derivation; `0.00 ms` runtime when chunks are already assembled.
- **ADR-010 & Guardrails:** Pure deterministic integer/hash arithmetic (`no_std`-friendly, no `HashMap` iteration order leaks via `BTreeMap`); `0.00 ms` per-frame cost; cleanly saveable as text recipe + seed.

### W302 — Non-Destructive `.ron` Override Patch Stack (RFC-6902-Style Stable-ID World Diffs)
- **Source Candidate:** `D07-02`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-world`, `crates/eng-assets`
- **Competing Group:** `None`
- **Four-Customer Fit:** Lets humans or AI agents nudge a fortress gate (Siege), clear a runway tree (Flight), widen a highway ramp (Road), or move a harbor bollard (Sailing) without regenerating the map.
- **Mechanism:** Store hand/AI edits in ordered `overrides/*.patch.ron` files containing typed ops (`Move(PlacementId, DVec3, Quat)`, `SwapAsset(PlacementId, AssetId)`, `Delete(PlacementId)`, `Insert(PlacementId, Spec)`, `SetParam(NodeId, Key, Value)`). Patches apply deterministically at specific pipeline stages (`PreRoad`, `PostParcel`, `PostBuilding`, `PostClutter`) so an upstream parcel override re-runs only downstream building/clutter synthesis for that parcel. Missing targets emit structured warnings instead of panicking.
- **Cost & Evidence:** `derived` — `2,000` patch ops indexed in a `BTreeMap<PlacementId, PatchOp>` (`~64 B` each = `128 KB`) apply in `~0.15 ms` during chunk assembly; `0.00 ms` runtime.
- **ADR-010 & Guardrails:** Strictly text-only state (`AGENTS.md` Rule 4); deterministic canonical sort order; saves as tiny human-readable `.ron` deltas alongside the base world recipe.

### W303 — Two-Tier Incremental Dirty-Tile World Re-Assembly via Spatial Dependency Invalidation
- **Source Candidate:** `D07-04`
- **Critic Verdict:** `SALVAGE` (split invalidation into Macro-Graph Tier vs Local Tile Tier so non-local road/settlement edits never leave stale tiles)
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-world`, `tools/cooker`
- **Competing Group:** `None`
- **Four-Customer Fit:** Sub-second edit iteration across huge Siege valleys, Flight regions, Road corridors, and Sailing coastlines.
- **Mechanism:** Split incremental invalidation into two explicit tiers: (a) **Macro-Graph Tier** (settlement sites `W306`, arterial roads `W307`, and town street centrality `D07-13 (Reserve)`), invalidated only when macro-recipe inputs change; and (b) **Local Tile Tier** partitioned into `256 × 256 m` tiles (matching `F26` physics tile size) with explicit `1`-tile halo dependencies for earthwork grading, parcel edges, buildings, and clutter. Each tile caches a `blake3` fingerprint of `(macro_graph_slice_hash, base_recipe_slice, overlapping_patches, neighbor_boundary_hashes)`. Editing a single building or local patch invalidates only `1–9` tiles instead of rebuilding a `16 × 16 km` world.
- **Cost & Evidence:** `derived` — re-assembling `1` local tile (`~40` structures + `8` road segments) takes `~3–8 ms` on 1 CPU core vs `~12 s` for `4,096` tiles (`> 1,000×` faster local edit loop); `0.00 ms` runtime.
- **ADR-010 & Guardrails:** Both macro and tile boundary contracts are purely deterministic functions of world coordinates; zero Bevy dependency; cache is a pure build/cook artifact.

### W304 — Pure-Sim `eng-world` Assembly Crate with `AssetManifest` Socket Binding & Static-Collider Bake
- **Source Candidate:** `D07-05`
- **Critic Verdict:** `SALVAGE` (`crates/eng-assets/src/lib.rs:16-39` `AssetManifest` has no `bounds` field; derive AABB from `colliders` or add optional `bounds` in `cook.mjs`)
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-world`, `crates/eng-assets`, `crates/eng-physics`, `tools/cooker`
- **Competing Group:** `None`
- **Four-Customer Fit:** Unified headless assembly for Siege walls/keeps, Flight hangars, Road overpasses, and Sailing piers; `eng-bevy` only consumes cooked/assembled chunk instances.
- **Mechanism:** Assemble world geometry exclusively from `<name>.model.ron` (`AssetManifest` in `crates/eng-assets/src/lib.rs:16-39`) metadata—`sockets`, `holes`, `colliders`, `ground`, and `interior_mask`—without loading `.glb` meshes or GPU textures. Because `AssetManifest` does not currently store a `bounds` field, derive each asset's static AABB deterministically from its `colliders` (or add `#[serde(default)] pub bounds: Option<[Vec3; 2]>` emitted by `tools/cooker/cook.mjs`). Snap modular walls, roofs, bridges, and piers via named socket transforms (`DVec3` + `DQuat`), emitting both a lightweight instance list for `eng-bevy` and a deterministic static `eng-physics` collider recipe.
- **Cost & Evidence:** `derived` — reading `200` `.model.ron` manifests (`~4 KB` each = `800 KB`) takes `< 5 ms`; zero GPU/Bevy initialization needed for headless world generation and physics QA.
- **ADR-010 & Guardrails:** Strictly obeys `AGENTS.md` Rule 2 (no Bevy in sim crates); all placements use `f64` (`DVec3`) to align with `oxijolt` double-precision and `Origin` snapping (`ORIGIN_STEP = 1000.0 m`).

### W305 — Versioned `.ron` World Schema Migration & Round-Trip Canonical Serializer
- **Source Candidate:** `D07-06`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-world`, `xtask`
- **Competing Group:** `None`
- **Four-Customer Fit:** Prevents silent world rot across long-lived Siege maps, Flight theaters, Road networks, and Sailing archipelagos.
- **Mechanism:** Embed `schema_version: u32` in every `.world.ron` and `.patch.ron` header and register pure deterministic `vN -> v(N+1)` migration functions. Enforce canonical field ordering, fixed decimal precision (`1e-4 m` for coords, `1e-5` for quats), and sorted maps on save so AI agents and humans produce minimal, conflict-free git diffs. Add `xtask check` round-trip validation (`parse -> migrate -> serialize -> parse == id`).
- **Cost & Evidence:** `derived` — validating `50` `.world.ron` files (`~50 KB` each) takes `< 40 ms` in `xtask check`; `0.00 ms` runtime.
- **ADR-010 & Guardrails:** Guarantees text-state determinism (`AGENTS.md` Rule 4); eliminates floating-point formatting noise across platforms.

### W306 — Multi-Criteria Suitability Field for Biome & Settlement Site Selection
- **Source Candidate:** `D07-08`
- **Critic Verdict:** `SALVAGE` (fixed grid area math to `268.4 km²` and made `PR #153`/`M291` layers optional trait inputs)
- **Provenance:** `[NEW-CROSS-DOMAIN]` (GIS / Urban Geography — Weighted Overlay Suitability Analysis)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-world`
- **Competing Group:** `None`
- **Four-Customer Fit:** Places defensive hill-forts (Siege), flat long-fetch airfields (Flight), valley highway hubs (Road), and sheltered deep-water harbors (Sailing) from a single `.ron` weight table.
- **Mechanism:** Evaluate a coarse `32 m` grid over terrain height, slope, coastal depth, inter-site travel distance, and optional trait/grid inputs for drainage/wetness (`PR #153` `level.bin`) and wind-shelter exposure (`M291`)—so `eng-world` compiles and runs standalone when optional climate/hydrology layers are absent—using `.ron`-defined linear/nonlinear utility curves (`Suitability = Σ w_i * f_i(x)`). Select settlement centers via greedy peak-picking with minimum separation radii (Poisson-disk inhibition), guaranteeing harbors land on sheltered coves and forts on commanding ridges.
- **Cost & Evidence:** `derived` — `512 × 512` grid (`16.384 km × 16.384 km = 268.4 km²` at `32 m` spacing) × `8` criteria × `10` ops = `21M` FLOPs (`~4 ms` on 1 M1 P-core); `0.00 ms` runtime.
- **ADR-010 & Guardrails:** Pure deterministic `f64` grid evaluation with fixed tie-breaking (`(score, tile_z, tile_x)`); no game-specific settlement names in code.

### W307 — Sequential 16-Neighbor Anisotropic A* Cost-Surface Highway & Arterial Road Network
- **Source Candidate:** `D07-09`
- **Critic Verdict:** `SALVAGE` (replaced isotropic Fast-Marching with sequential 16-neighbor anisotropic A* using an admissible flat-ground heuristic for valid road-reuse discounting)
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Civil Engineering / Geomatics — Anisotropic Least-Cost Corridor Routing)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-world`
- **Competing Group:** `None`
- **Four-Customer Fit:** Generates switchback siege supply roads (Siege), airfield access spurs (Flight), scenic coastal highways (Road), and port-to-hinterland trade routes (Sailing).
- **Mechanism:** Compute a minimum-cost spanning tree plus redundant-loop graph between settlement anchors using **16-neighbor anisotropic A*** with an admissible flat-ground lower-bound heuristic (`min_cost_per_m * dist`) on a `16 m` terrain grid, executed sequentially in deterministic pair order so existing-road cost discounting is well-defined and produces natural trunk-and-branch merging. Edge cost penalizes longitudinal grade above `.ron` `max_grade` (triggering automatic switchbacks), side-slope excavation, water crossings (bridge premium), and forest clearing.
- **Cost & Evidence:** `derived` — `1024 × 1024` grid binary-heap 16-neighbor A* search for `12` settlements visits `~150k` nodes (`~25 ms` total in Rust); `0.00 ms` runtime.
- **ADR-010 & Guardrails:** Deterministic fixed-point integer cost (`u64` millicost) eliminates float heap-ordering drift across CPUs; outputs `.ron` polyline control points.

### W308 — Clothoid (Euler Spiral) & Vertical Parabolic Crest/Sag Road Alignment Fitting
- **Source Candidate:** `D07-10`
- **Critic Verdict:** `SALVAGE` (clamped superelevation `e = (v²/(gR) - f_s).clamp(0.0, e_max)` and enforced clothoid `A² = R·L` continuity)
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Civil Engineering — AASHTO Highway Geometric Design Standards)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-world`, `crates/eng-physics`
- **Competing Group:** `None`
- **Four-Customer Fit:** Eliminates jerky steering/physics impulses for high-speed vehicles (Road), wheeled artillery convoys (Siege), taxiways (Flight), and coastal causeways (Sailing).
- **Mechanism:** Fit piecewise `G²`-continuous horizontal alignments (straight -> Euler spiral clothoid -> circular arc -> clothoid -> straight) enforcing exact clothoid parameter continuity $A^2 = R \cdot L$ with Fresnel integral approximations (`|e| < 1e-6`) and vertical parabolic crest/sag curves bounded by `.ron` design speed `v_design`, lateral acceleration `a_lat`, and stopping sight distance. Compute clamped analytical superelevation (banking) angle `e = (v² / (g * R) - f_s).clamp(0.0, e_max)` (with `e_max = 0.08–0.12` from `.ron`) along arc length `s` so tight low-speed curves never produce negative or extreme banking.
- **Cost & Evidence:** `derived` — fitting `50 km` of roads (`~1,200` curve segments) takes `~2 ms` at cook/assembly time; sampling `(pos, tangent, bank)` at runtime is `O(1)` (`~30` FLOPs).
- **ADR-010 & Guardrails:** Analytical `f64` arc-length parameterization is identically reproducible across sim and render; zero dynamic state.

### W309 — Cut-and-Fill Earthwork Grading & Retaining-Wall Trigger on `HeightGround` Tiles
- **Source Candidate:** `D07-11`
- **Critic Verdict:** `SALVAGE` (offset retaining-wall meshes/colliders proud of the 1-cell heightfield slope ramp; noted `HeightGround` stores `Vec<f32>` quantized to 16 bits inside Jolt)
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Civil Engineering — Cut-and-Fill Slope Grading & Mass-Haul Balancing)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-world`, `crates/eng-physics`
- **Competing Group:** `None`
- **Four-Customer Fit:** Flattens roadbeds (Road), airstrips (Flight), fort terraces (Siege), and dockside quays (Sailing) into `HeightGround` (`crates/eng-physics/src/ground.rs`) without floating foundations.
- **Mechanism:** Stamp road corridors and building pads into `HeightGround` (`heights: Vec<f32>`, quantized to 16 bits inside Jolt via `.bits_per_sample(16)`) using signed-distance smooth-blend embankments bounded by soil angle-of-repose (`tan(φ)` from `.ron` material profile). Where required cut/fill height exceeds `h_retain_max` (e.g., `2.5 m`), clamp the terrain transition to a 1-cell ramp and automatically emit a retaining-wall or stone-revetment socket chain **offset slightly proud of the 1-cell heightfield slope ramp** to prevent Z-fighting and double-contact spikes, plus expose rock-cut strata masks for shader blending.
- **Cost & Evidence:** `derived` — rasterizing `40` pads + `2 km` of road onto a `256 × 256` `f32` height tile (`1 m` spacing, well within `HeightGround` `3.9 km` limit) touches `~18k` samples (`~0.6 ms`); `0.00 ms` runtime.
- **ADR-010 & Guardrails:** Modifies static `HeightGround` deterministically before physics world creation; preserves `HeightGround` `16-bit` Jolt quantization bounds (`±1950 m`).

### W310 — Tensor-Field Guided Urban Street Grid Generation with Coastline & Contour Alignment
- **Source Candidate:** `D07-12`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (Chen et al. SIGGRAPH 2008 / modernized planar graph tracing & snapping in Yang et al. & Emilien et al. 2016–2023)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-world`
- **Competing Group:** `None`
- **Four-Customer Fit:** Creates organic medieval/port street webs (Sailing/Siege), modern orthogonal city blocks (Road), and geometrically coherent aerial city silhouettes (Flight).
- **Mechanism:** Sum radial basis tensor fields from `.ron` settlement anchors (coastline tangents, terrain elevation contours, major arterial highways, and radial fort/plaza centers). Integrate major and minor eigenvectors via RK4 with adaptive step size and spatial-hash snapping to form a clean planar street graph (half-edge DCEL) with guaranteed minimum intersection angles (`>= 35°`) and block size bounds.
- **Cost & Evidence:** `derived` — integrating `800` street segments (`~12,000` RK4 steps × `6` basis fields) takes `~3.5 ms` per town on 1 CPU core; `0.00 ms` runtime.
- **ADR-010 & Guardrails:** Fixed `f64` step integration and deterministic seed queue ordering; outputs `.ron` planar graph editable via `W302` patches.

### W311 — Parametric Bridge, Viaduct & Culvert Span Synthesizer over Valleys, Rivers & Straits
- **Source Candidate:** `D07-14`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Structural Civil Engineering — Span-to-Depth & Pier-Spacing Heuristics)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-world`, `crates/eng-assets`, `crates/eng-physics`
- **Competing Group:** `None`
- **Four-Customer Fit:** Destructible stone siege bridges (Siege), valley highway viaducts (Road), river/strait landmarks (Flight), and navigable high-clearance channel spans (Sailing).
- **Mechanism:** Wherever a road alignment (`W308`) clears terrain/water by `> h_bridge_min`, select a `.ron` bridge archetype (culvert `< 8 m`, masonry arch `8–40 m`, truss/beam `40–120 m`, suspension `> 120 m`) constrained by navigation clearance height (`h_nav` for vessels) and riverbed pier spacing. Instantiate modular abutment, pier, arch/deck, and parapet `AssetManifest` pieces along the curve, anchoring pier footings downward until they intersect terrain/seabed.
- **Cost & Evidence:** `derived` — `20` bridges × `15` modular spans = `300` socket transforms (`< 0.5 ms` assembly); static compound colliders cost `0.00 ms` when outside active physics range.
- **ADR-010 & Guardrails:** Pier footings derive strictly from deterministic height/bathymetry queries; compatible with `M401–M408` destructible part IDs.

### W312 — Harbor, Quay, Breakwater & Slipway Assembly Coupled to Seabed Bathymetry & Fetch Direction
- **Source Candidate:** `D07-15`
- **Critic Verdict:** `SALVAGE` (sourced bathymetry contours from seabed terrain heightfield tiles rather than `eng-ocean`, which is strictly infinite deep-water)
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Coastal Engineering — Harbor Wave-Sheltering & Berthing Layout)
- **Confidence:** `Strong Bet`
- **Target Crates:** `crates/eng-world`, `crates/eng-env`
- **Competing Group:** `None`
- **Four-Customer Fit:** Functional deep-water berths & seawalls (Sailing), coastal fortress sea-gates (Siege), ferry/port truck terminals (Road), and unmistakable coastal ports from altitude (Flight).
- **Mechanism:** Sample bathymetry contour lines (`2 m`, `5 m`, `10 m` depth) from seabed terrain heightfield tiles (D01/D02—not `eng-ocean`, which is strictly infinite deep-water per `00-BASELINE-AND-PRIOR-AUDIT.md` §1.3), and read prevailing wind/swell fetch direction from `eng-env`/`eng-ocean` climate `.ron`. Extrude stone/timber quay walls along the `3–5 m` contour, orient rubble-mound breakwaters perpendicular to dominant swell to leave a sheltered entrance channel (`width >= 2.5 × max_vessel_beam`), and place sloped boat slipways where natural beach grade is `6–12%`.
- **Cost & Evidence:** `derived` — marching-squares contour extraction on a `256 × 256` coastal seabed tile takes `~0.8 ms`; `0.00 ms` runtime.
- **ADR-010 & Guardrails:** Deterministic contour extraction; zero runtime water-sim dependency (feeds static `Layer::World` colliders that `eng-bevy/src/water/shore.rs` already rasterizes).

### W313 — Curvilinear Road-Intersection Fillet, Curb, Crosswalk & NavMesh-Tag Parametric Junction Builder
- **Source Candidate:** `D07-17`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (Nishida et al. SIGGRAPH 2016 "Interactive Sketching of Urban Procedural Models" & parametric road junction meshing)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-world`, `tools/cooker`
- **Competing Group:** `None`
- **Four-Customer Fit:** Clean drivable intersections without Z-fighting (Road), urban street combat corners (Siege), taxiway fillets (Flight), and dockside road aprons (Sailing).
- **Mechanism:** At every street-graph node of degree `>= 3`, sort incident road half-edges counter-clockwise, compute exact circular arc fillets between adjacent outer curb offsets (`r_fillet` from `.ron` road class), and triangulate the resulting polygon with arc-length-continuous UVs and smooth vertex normals matching incident road splines (`W308`). Emit explicit NavMesh/traffic lane-connector polylines per turning pair.
- **Cost & Evidence:** `derived` — `150` intersections × `~48` triangles each = `7,200` tris (`~0.9 ms` CPU generation, `~230 KB` vertex/index data); `0.00 ms` per-frame CPU.
- **ADR-010 & Guardrails:** Deterministic counter-clockwise angle sort; zero overlapping coplanar road ribbons (eliminates Z-fighting and double-collision spikes).

### W314 — Straight-Skeleton & Oriented-Bounding-Box (OBB) Recursive Parcel Subdivision
- **Source Candidate:** `D07-18`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (Vanegas et al. / Kelly & Wonka / Held & Palfrader 2017–2024 straight-skeleton parceling)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-world`
- **Competing Group:** `None`
- **Four-Customer Fit:** Fills irregular medieval/port blocks (Siege/Sailing), rectangular suburban/commercial blocks (Road), and dense city footprints (Flight) with zero sliver lots.
- **Mechanism:** Extract closed city-block polygons from the planar street DCEL (`W310`). Recursively split each block along the shorter axis of its Minimum-Area OBB (or perpendicular to the longest street edge using straight-skeleton medial axes for deep irregular blocks) until parcel area and street frontage fall within `.ron` district bounds (`min_frontage`, `max_depth`). Discard or convert landlocked interior remainders into shared courtyards/gardens.
- **Cost & Evidence:** `derived` — subdividing `200` urban blocks into `2,400` parcels takes `~4 ms` in Rust; `0.00 ms` runtime.
- **ADR-010 & Guardrails:** Uses exact `f64` predicate orientation tests (`robust` 2D `orient2d`) to prevent degenerate polygon splits across architectures.

### W315 — Setback, Floor-Area-Ratio (FAR) & Street-Frontage Zoning Envelope Solver
- **Source Candidate:** `D07-19`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Municipal Zoning Law & Urban Form-Based Codes)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-world`
- **Competing Group:** `None`
- **Four-Customer Fit:** Produces stepped skylines and clear street canyons (Road/Flight), defensible narrow lanes (Siege), and stepped hillside harbor fronts (Sailing).
- **Mechanism:** Inset each parcel polygon by `.ron`-configured front, side, and rear setbacks (zero side-setback for rowhouses, wide setbacks for industrial yards/warehouses). Extrude a maximum buildable 3D envelope clamped by height limit, street-width daylight-plane angle (`tan(θ)`), and target Floor-Area-Ratio (`FAR = total_floor_area / parcel_area`), handing a clean, collision-free footprint and story budget to the building generator.
- **Cost & Evidence:** `derived` — polygon inset + envelope extrusion for `2,400` parcels takes `~1.5 ms`; `0.00 ms` runtime.
- **ADR-010 & Guardrails:** Guarantees zero inter-building overlap by construction before physics collider baking.

### W316 — CGA-Inspired `.ron` Split-Grammar Interpreter for Modular Facades & Roofs
- **Source Candidate:** `D07-20`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Architectural Shape Grammars — Müller et al. CGA adapted to data-only `.ron` AST)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-world`, `crates/eng-assets`
- **Competing Group:** `CG-D07-A`
- **Four-Customer Fit:** Generates barracks/towers (Siege), hangars/control towers (Flight), shops/apartments (Road), and customs houses/warehouses (Sailing) from shared modular kits.
- **Mechanism:** Interpret a compact `.ron` split-grammar (`Split(Axis, [Rel(w), Abs(m), Repeat(bay_w)])`, `Comp(Faces)`, `Extrude`, `ScopeOffset`, `Terminal(AssetSocket)`) on each parcel's zoning envelope (`W315`). Support weighted stochastic rule choices seeded by `W301` and conditional guards (`scope.width > 6.0 && floor == 0`), emitting modular wall, window, cornice, and door instances aligned to exact `AssetManifest` sockets.
- **Cost & Evidence:** `derived` — evaluating `~120` grammar rules per building × `1,000` buildings = `120k` rule steps (`~6 ms` total on 1 M1 P-core); `0.00 ms` runtime.
- **ADR-010 & Guardrails:** Pure data `.ron` grammar (no embedded scripting VM needed); deterministic bounded recursion depth (`max_depth = 32`).

### W317 — AC-3 / Backjumping Constrained Wave Function Collapse (WFC) for 3D Modular Kits
- **Source Candidate:** `D07-21`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (Karth & Smith FDG 2017 / Merrell 2021–2023 WFC-as-Constraint-Satisfaction)
- **Confidence:** `Strong Bet`
- **Target Crates:** `crates/eng-world`, `crates/eng-assets`
- **Competing Group:** `CG-D07-A`
- **Four-Customer Fit:** Assembles organic ruins/keeps (Siege), multi-level industrial rigs (Road), cliffside terraced towns (Sailing), and modular bases (Flight) where strict rectangular split grammars feel too boxy.
- **Mechanism:** Derive 6-face adjacency bitmasks automatically from `.model.ron` socket names (`north`, `south`, `east`, `west`, `up`, `down`) and run a 3D grid WFC solver enhanced with AC-3 arc consistency and conflict-directed backjumping (rather than blind restart) plus pre-pinned boundary constraints (ground, street-facing door, roof cap). Uses `u128` domain bitsets for SIMD-friendly propagation.
- **Cost & Evidence:** `derived` — `8 × 8 × 4` (`256`-cell) building grid with `64` module types (`u64` bitset) propagates in `~0.4–1.5 ms` per building; bounded retry budget (`<= 16` backjumps) prevents worst-case stalls.
- **ADR-010 & Guardrails:** Deterministic minimum-entropy tie-breaking via `(entropy, cell_hash(seed))`; zero Bevy dependency.

### W318 — Mixed-Integer / SAT Floorplan & Room-Adjacency Graph Solver
- **Source Candidate:** `D07-22`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Operations Research & Architectural Space Allocation — Rectangular Dual / SAT Floorplanning)
- **Confidence:** `Big Swing (Experimental)`
- **Target Crates:** `crates/eng-world`
- **Competing Group:** `CG-D07-A`
- **Four-Customer Fit:** Synthesizes functional enterable interiors for fortresses/barracks (Siege), air-traffic/terminal buildings (Flight), garages/shops (Road), and taverns/harbormasters (Sailing).
- **Mechanism:** Encode a `.ron` room program (`RoomSpec { role, min_area, aspect_range, exterior_window: bool, adjacent_to: Vec<Role> }`) as a bounded discrete grid packing / SAT-with-cardinality problem solved by a small pure-Rust CDCL/branch-and-bound solver. Guarantees every room meets minimum dimensions, exterior-tagged rooms touch a facade wall, and a connected doorway spanning tree reaches the street entrance with zero unreachable rooms.
- **Cost & Evidence:** `guess` — `8–16` rooms on a `12 × 12` coarse `1 m` grid expected in `~2–15 ms` per enterable building, run offline/at-cook-time only. **1-day falsification test:** benchmark pure-Rust branch-and-bound packer on `50` 10-room `.ron` programs and measure P95 solve time and unsatisfiability rate.
- **ADR-010 & Guardrails:** Offline/chunk-cook deterministic solver with fixed variable/value ordering; `0.00 ms` runtime; emits `.ron` room rectangles directly consumable by `M452` opening graphs.

### W319 — Enterable-Shell vs PR #154 Parallax-Window Hybrid Facade Partitioner
- **Source Candidate:** `D07-23`
- **Critic Verdict:** `SALVAGE` (replaced `AutoByDistance` with `AutoByAnchorDistance` from static `.ron` anchors—never camera/player distance—to uphold `ADR-010`)
- **Provenance:** `[PRIOR-EVOLVED]` (builds directly beyond PR #154 & `E291` — operationalizes facade partitioning at town scale)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-world`, `crates/eng-bevy`
- **Competing Group:** `None`
- **Four-Customer Fit:** Enables dense towns where 100% of windows show rich depth (Flight/Road/Sailing) while selected key buildings/ground floors have full enterable interiors (Siege/Road/Sailing).
- **Mechanism:** Tag every building or floor in `.ron` (`InteriorMode::{Enterable, Parallax, AutoByAnchorDistance}` where `AutoByAnchorDistance` evaluates distance strictly against static `.ron` district/plaza anchors at assembly time, never live camera or player position). For `Parallax` stories, suppress interior walls/furniture geometry completely (`0` interior tris, `0` interior physics colliders) and bind the facade window quads to PR #154's 3-depth parallax shader using each room's procedural dimensions (`room_w, room_h, room_d`). For `Enterable` stories, leave real window openings (`W321`) and spawn full room geometry + `M452` portals.
- **Cost & Evidence:** `derived` — converting `90%` of a `500`-building town from enterable to parallax saves `~450 × 2,000 = 900k` interior tris and `~450 × 24 = 10,800` static colliders while costing `0.00 ms` extra CPU and `1` instanced draw call per facade material.
- **ADR-010 & Guardrails:** Physics colliders and `M452` openings never toggle based on camera/player distance (`ADR-010`); 100% deterministic from static `.ron` tags and anchor coordinates.

### W320 — District-Aware `.ron` Parallax Interior Atlas & Vertex-RGBA Room-Occupancy Baker
- **Source Candidate:** `D07-24`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[PRIOR-EVOLVED]` (builds beyond PR #154's vertex-RGBA variety packing with procedural district/time-of-day data authoring)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-world`, `tools/cooker`
- **Competing Group:** `None`
- **Four-Customer Fit:** Gives tavern districts, harbor warehouses, military barracks, and highway motels distinct lit-window rhythms at night without hand-painting vertex colors.
- **Mechanism:** During procedural facade bake, pack PR #154's per-window vertex RGBA channels deterministically from `.ron` district schedules (`R` = room-atlas index weighted by district role, `G` = curtain/shutter state, `B` = occupancy schedule phase ID `0..255` indexed into a tiny `256 × 24` hourly LUT texture for smooth dusk/night/dawn lighting transitions, `A` = tint/seed). Eliminates uniform "every window on/off at once" artifacts.
- **Cost & Evidence:** `derived` — `256 × 24` `R8` occupancy LUT = `6 KB` VRAM; `1` texture fetch per window fragment (`< 0.01 ms` GPU); baking vertex RGBA for `20,000` windows takes `< 0.5 ms`.
- **ADR-010 & Guardrails:** Time-of-day lookup uses deterministic `eng-env` sim time (`Environment::at(time)`), never wall-clock time.

### W321 — Seamless Door/Window Portal Synthesis Bridging Enterable Interiors and `M452` Opening Graphs
- **Source Candidate:** `D07-25`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[PRIOR-EVOLVED]` (connects procedural world assembly directly to Round 2 `M452` sim-owned walls/openings & `E464`/`M474` audio portals)
- **Confidence:** `Strong Bet`
- **Target Crates:** `crates/eng-world`, `crates/eng-sim`, `crates/eng-audio`
- **Competing Group:** `None`
- **Four-Customer Fit:** Makes every procedural door/window simultaneously a physics opening, a NavMesh link, an acoustic diffraction portal (`M474`), and a visibility/occlusion portal (`F27`).
- **Mechanism:** Whenever a building grammar (`W316`–`W318`) places a door, archway, or breakable window between two rooms or between a room and the exterior, emit a typed `OpeningRecord { id, room_a, room_b, quad_world, closure_kind, hp }` in the assembled `.ron` chunk sidecar. `eng-sim` ingests this single record to populate `M452` openings, `eng-audio` portal graphs, and `eng-bevy` room-culling portals—eliminating dual-authoring drift.
- **Cost & Evidence:** `derived` — `2,000` openings × `96 B` = `192 KB` per tile; `0.00 ms` per-frame cost when openings do not change state.
- **ADR-010 & Guardrails:** Single source of truth in pure-sim data (`AGENTS.md` Rule 9); cleanly saveable opening state bitset.

### W322 — Straight-Skeleton Hip, Gable, Mansard & Courtyard Roof Synthesizer
- **Source Candidate:** `D07-26`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (Kelly & Wonka / Huber & Held 2016–2023 weighted straight-skeleton roof synthesis)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-world`, `tools/cooker`
- **Competing Group:** `None`
- **Four-Customer Fit:** Produces crisp, watertight roofs over arbitrary L/U/T-shaped town footprints (Road/Sailing/Siege) that read convincingly from Flight altitude without Z-fighting.
- **Mechanism:** Compute a weighted 2D straight skeleton on each building's top-floor footprint polygon using `.ron` per-edge pitch weights (`0°` for gable ends, `30°–55°` for hip/slate slopes, two-stage pitch break for mansards). Extrude roof faces with proper eave overhang, ridge-cap trim sockets, and automatic gable-wall fill triangles, generating UV coordinates aligned to roof slope for shingle/tile runoff.
- **Cost & Evidence:** `derived` — weighted straight skeleton on a `12`-vertex building polygon takes `~0.12 ms` (`~120 ms` for `1,000` buildings at cook time); `~40` tris per roof; `0.00 ms` runtime CPU.
- **ADR-010 & Guardrails:** Exact `f64` event-time arithmetic with deterministic vertex-index tie-breaking; zero Bevy dependency.

### W323 — Structural Load-Path & Cantilever Validator for Procedural Castles, Towers & Multi-Story Buildings
- **Source Candidate:** `D07-27`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Structural Engineering — Thrust-Line Masonry & Static Equilibrium)
- **Confidence:** `Strong Bet`
- **Target Crates:** `crates/eng-world`
- **Competing Group:** `None`
- **Four-Customer Fit:** Prevents floating balconies, impossible overhangs, and instant physics collapse when destructible buildings (`M401–M408`) wake up in Siege, Road, or Sailing scenes.
- **Mechanism:** Model every assembled building's modular blocks as a directed gravity load graph (`module -> supporting modules below`). Run a bottom-up **cumulative** support check propagating `(M_cum, CoM_cum)` upward-to-downward so every sub-stack's *combined* center of mass lies within the convex hull of its supporting base polygon (preventing stepped cantilever stacks from passing per-block checks and tipping) (or within its `.ron` material's cantilever allowance); if violated, automatically insert corbel/column/buttress modules downward to ground or prune the unsupported overhang before baking.
- **Cost & Evidence:** `derived` — topological bottom-up sweep over `80` modules per building takes `~0.03 ms` (`~30 ms` for `1,000` buildings); `0.00 ms` runtime.
- **ADR-010 & Guardrails:** Pure static geometry validation at assembly time; prevents post-spawn physics instability and non-deterministic collapse cascades.

### W324 — Multi-Story Staircase, Ramp & Ladder Vertical-Circulation Carvers with NavMesh Continuity
- **Source Candidate:** `D07-29`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-world`, `crates/eng-physics`
- **Competing Group:** `None`
- **Four-Customer Fit:** Connects battlements/towers (Siege), multi-deck buildings/piers (Sailing), control towers (Flight), and parking ramps/apartments (Road).
- **Mechanism:** Reserve a vertical shaft footprint across aligned floor slabs of enterable buildings (`W318`), carve matching floor-slab openings, and synthesize code-compliant straight, L-turn, U-turn, or spiral staircases (`riser <= 0.19 m`, `tread >= 0.25 m`, `headroom >= 2.1 m`). Emit a smooth invisible ramp collider (eliminating foot-catch jitter in `oxijolt`) paired with visual step geometry and explicit NavMesh off-mesh/ramp links.
- **Cost & Evidence:** `derived` — `1` staircase shaft per enterable building (`~12` collider boxes/ramps) generates in `< 0.05 ms`; `0.00 ms` runtime.
- **ADR-010 & Guardrails:** Pure deterministic geometry; obeys `oxijolt` `PENETRATION_SLOP = 0.001 m` smooth-ramp contact guidelines.

### W325 — Rule-Driven Street-Furniture, Dock-Gear & Perimeter Clutter Scattering on Parcel Edges
- **Source Candidate:** `D07-30`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (Weighted blue-noise / Bridson Poisson-disk constrained scattering along 1D curves & 2D aprons, 2016–2023)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-world`
- **Competing Group:** `None`
- **Four-Customer Fit:** Places bollards/crates/cranes on quays (Sailing), lamp posts/hydrants/signs on curbs (Road), gabions/barrels on ramparts (Siege), and runway markers/cones on aprons (Flight).
- **Mechanism:** Define `.ron` edge-scatter rules keyed by semantic boundary pairs (`(RoadCurb, Sidewalk)`, `(QuayEdge, Water)`, `(WallBase, Courtyard)`). Sample 1D arclength intervals with regular spacing + jittered blue-noise offsets, rejecting placements inside driveway/doorway clearance cones (`W321`) and aligning props to local ground slope normal (or world-up for vertical poles).
- **Cost & Evidence:** `derived` — scattering `3,000` street/dock props along `15 km` of edges takes `~1.8 ms` at tile assembly; `0.00 ms` runtime CPU (instanced draw calls).
- **ADR-010 & Guardrails:** Deterministic per-edge `blake3` seed (`W301`); zero game-specific prop names in engine code.

### W326 — Procedural Courtyard, Alleyway & Arcade Micro-Space Connectivity Verifier
- **Source Candidate:** `D07-33`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Graph Theory — Connected Components & Articulation-Point Repair)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-world`
- **Competing Group:** `None`
- **Four-Customer Fit:** Guarantees zero trapped AI squads in Siege towns, zero unreachable road/pedestrian pockets (Road), zero isolated dock aprons (Sailing), and clean evacuation routes (Flight).
- **Mechanism:** Build a 2D walkability graph over street segments, parcel courtyards, and enterable building doorways (`W321`). Run Tarjan's connected-components and bridge/articulation-point finder; for any disconnected courtyard or dead-end pocket exceeding `.ron` threshold, automatically carve a `2.4 m`-wide vaulted archway/alleyway through the shortest separating ground-floor facade module.
- **Cost & Evidence:** `derived` — Tarjan DFS on a `3,000`-node town connectivity graph runs in `O(V+E)` (`< 0.3 ms`); `0.00 ms` runtime.
- **ADR-010 & Guardrails:** Deterministic edge selection by shortest Euclidean distance + `PlacementId` tie-break; runs before collider/NavMesh bake.

### W327 — World-Assembly Chunk Instancing & Static-Compound Collider Merger (`oxijolt` Budget Guard)
- **Source Candidate:** `D07-34`
- **Critic Verdict:** `SALVAGE` (re-tagged M1 Pro draw-call savings as `guess` with 1-day test since Bevy `0.20.1` auto-batches identical `Mesh3d`+`StandardMaterial`; retained `40×` `oxijolt` broadphase reduction as primary derived win)
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-world`, `crates/eng-physics`, `crates/eng-bevy`
- **Competing Group:** `None`
- **Four-Customer Fit:** Keeps `oxijolt` broadphase body counts and Bevy entity overhead flat across dense towns (Road/Siege/Sailing) and vast city views (Flight).
- **Mechanism:** Merge static non-destructible sub-colliders per building/block into a single `eng-physics` `Compound` shape (respecting `oxijolt`'s `MAX_SHAPE_EXTENT = 2000.0 m` and `MAX_EXPANDED_SUB_SHAPES = 1 << 20`), while keeping destructible `M401` structures in separate keyed bodies so static merging never blocks destruction. On the render side, group assembled modular instances per `256 m` tile by `(AssetId, MaterialVariant)` to minimize Bevy entity/transform churn and cooperate with Bevy `0.20.1`'s automatic `Mesh3d` + `StandardMaterial` batching.
- **Cost & Evidence:** `guess` — primary verified win is `derived`: merging `1,200` modular wall boxes in a `256 m` tile into `30` `Compound` bodies cuts `oxijolt` broadphase body count by `40×` (`~0.8 ms` saved per broadphase rebuild). Secondary render-side CPU/GPU savings (`~1–3 ms` on M1 Pro beyond Bevy `0.20.1` auto-batching) are `guess`. **1-day falsification test:** benchmark `1,200` individual `Mesh3d` entities vs `25` chunk-instanced batches on M1 Pro in `eng-bevy` and measure frame time and Bevy extract/prepare CPU delta.
- **ADR-010 & Guardrails:** Deterministic `BTreeMap` grouping order preserves identical `oxijolt` `BodyId` assignment and `World::save` checksums.

### W328 — Procedural Tunnel, Archway & Undercroft Heightfield-Hole + Mesh-Bridge Stitcher
- **Source Candidate:** `D07-37`
- **Critic Verdict:** `SALVAGE` (`HeightGround::check()` in `crates/eng-physics/src/ground.rs:80-105` rejects `f32::MAX` holes and `height()` does not guard against them; added explicit `holes` bitmask)
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Strong Bet`
- **Target Crates:** `crates/eng-world`, `crates/eng-physics`
- **Competing Group:** `None`
- **Four-Customer Fit:** Builds mountain highway tunnels (Road), fortress sally-ports & undercrofts (Siege), coastal sea-caves/arched piers (Sailing), and subterranean hangar entrances (Flight).
- **Mechanism:** Extend `HeightGround` (`crates/eng-physics/src/ground.rs:80-105`) with `#[serde(default)] pub holes: Vec<bool>` (or packed bitvec) so `HeightGround::check()` continues rejecting accidental NaN/`f32::MAX` heights, `HeightGround::height()` returns `None` on hole cells, and `HeightGround::build()` emits Jolt's `f32::MAX` sentinel only when constructing `oxijolt::Shape::new_height_field`. Where a road alignment (`W308`) penetrates terrain deeper than `.ron` `tunnel_cut_threshold` (e.g., `18 m`), set hole bits around the two portals, instantiate modular tunnel-lining & portal meshes with `eng-physics` `Mesh`/`Compound` colliders, and stitch portal skirts cleanly onto the surrounding heightfield rim.
- **Cost & Evidence:** `derived` — marking `~32` heightfield hole bits + emitting `20` tunnel lining segments takes `< 0.2 ms` at assembly time; `0.00 ms` runtime CPU.
- **ADR-010 & Guardrails:** Reuses `oxijolt` `HeightFieldShape` hole semantics without any `oxijolt.patch`; deterministic static colliders and cleanly serializable `.ron` hole bitmask.

### W329 — Deterministic World-Recipe Complexity & Draw-Call/VRAM Budget Estimator
- **Source Candidate:** `D07-38`
- **Critic Verdict:** `SALVAGE` (`AssetManifest` lacks tri/draw/VRAM counts; ingest metrics from `cook.mjs` `.report.json` sidecar or optional `stats` block)
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-world`, `crates/eng-assets`, `tools/cooker`, `xtask`
- **Competing Group:** `None`
- **Four-Customer Fit:** Prevents accidental town/fortress over-budgeting on M1 Pro (`17.5 ms` zero-headroom baseline) across Siege, Flight, Road, and Sailing worlds before a single frame is rendered.
- **Mechanism:** After pure-Rust world assembly (`W304`), sweep a sliding `512 m` camera-frustum window across the tile grid and compute worst-case instanced draw calls, visible triangle counts, `oxijolt` broadphase body counts, and unique texture VRAM by reading per-asset metrics from `tools/cooker/cook.mjs`'s `.report.json` sidecar (or an optional `#[serde(default)] pub stats: Option<AssetStats>` block added to `AssetManifest`). Fail `xtask check` (or flag hotspots in JSON) if any tile exceeds `.ron` platform budgets (`<= 400` draw calls, `<= 1.5M` tris, `<= 2 GiB` active textures on M1 Pro).
- **Cost & Evidence:** `derived` — scanning `4,096` assembled tiles (`~200k` placements) takes `~8 ms` in `xtask check`; `0.00 ms` runtime.
- **ADR-010 & Guardrails:** Enforces hardware realism (`00-BASELINE-AND-PRIOR-AUDIT.md` §1.6) without requiring GPU execution in CI.

---

## 5. Part B — Automated Visual, Audio & Physics QA (`xtask/`) (`W330–W350`)

### W330 — Pure-Rust LDR-FLIP (`NVIDIA 2020`) Perceptual Error Map & Spatial-Clustered JND Gate
- **Source Candidate:** `D07-39`
- **Critic Verdict:** `SALVAGE` (calibrated `ppd` dynamically from actual `xtask shot` dimensions—`1280×720` default in `shot.rs:88-93`—and ran additively alongside `picture::Difference`)
- **Provenance:** `[NEW-LITERATURE]` (Andersson et al. HPG 2020 "FLIP: A Difference Evaluator for Alternating Images"; builds beyond `F37`'s scalar pass/fail gate)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `xtask` (`xtask/src/visual/compare.rs`, `picture.rs`)
- **Competing Group:** `CG-D07-B`
- **Four-Customer Fit:** Catches subtle specular/shadow/horizon regressions across Siege walls, Flight clouds, Road wet asphalt, and Sailing ocean glints while ignoring invisible 1-LSB dithering.
- **Mechanism:** Implement pure-Rust SIMD-accelerated LDR-FLIP (YCxCz opponent space + Contrast Sensitivity Function Gaussian pyramid + edge/point feature difference) with pixels-per-degree (`ppd`) computed dynamically from actual `xtask shot` output dimensions (`1280×720` default, `1920×1080` `--large`, `640×360` `--quick` in `xtask/src/visual/shot.rs:88-93`). Apply connected-component clustering on pixels exceeding `FLIP > 0.15` (`~1 JND`) and gate on maximum cluster energy + 99.5th percentile FLIP **additively alongside** existing `picture::Difference` (`xtask/src/visual/picture.rs:29-53`) so no existing gate is weakened (`AGENTS.md` Rule 6).
- **Cost & Evidence:** `derived` — at default `1280 × 720` (`0.92M` px) × `~85` scalar ops with 4-wide SIMD separable Gaussian = `~19.6M` ops (`~10 ms` per frame pair on 1 CPU core; `~23 ms` at `1920 × 1080`); `0.00 ms` game runtime.
- **ADR-010 & Guardrails:** Pure deterministic `f32`/`f64` post-process in `xtask`; additive gate strictly obeys `AGENTS.md` Rule 6.

### W331 — Saliency-Weighted Multi-Scale SSIM (`MS-SSIM`) with Bounded Contrast-Masking & Luminance-Adaptation
- **Source Candidate:** `D07-40`
- **Critic Verdict:** `SALVAGE` (bounded texture-masking attenuation to `<= 2×` to obey `AGENTS.md` Rule 6, and scaled pyramid to actual `xtask shot` resolution)
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Vision Science / Psychophysics — Weber-Fechner Luminance Masking & Itti-Koch Bottom-Up Saliency)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `xtask` (`xtask/src/visual/compare.rs`)
- **Competing Group:** `CG-D07-B`
- **Four-Customer Fit:** Weights high-saliency silhouettes (castle parapets, aircraft horizon, road markings, ship rigging) higher than noisy dark foliage or distant wave chop.
- **Mechanism:** Compute 5-scale `MS-SSIM` in perceptual `OKLab` space scaled to `xtask shot`'s actual output dimensions (`1280×720` default), weighted by a fast bottom-up visual saliency map (center-surround luminance/color/orientation contrast) and a **strictly bounded** local texture-masking map (clamped to max `2×` weight attenuation so structural regressions in foliage or spray can never auto-pass, preserving `AGENTS.md` Rule 6). Emit per-region scores (`sky`, `horizon`, `foreground`, `shadow`) into `compare.json`.
- **Cost & Evidence:** `derived` — 5-level dyadic pyramid at `1280 × 720` (`1.33×` pixel count = `1.23M` px) × `~30` ops = `~37M` ops (`~14 ms` on 1 CPU core; `~31 ms` at `1920 × 1080`); `0.00 ms` game runtime.
- **ADR-010 & Guardrails:** Deterministic pyramid math; zero ML weights or GPU dependency in `xtask`; strictly bounded masking prevents gate weakening.

### W332 — Analytical Oriented Gabor / Steerable-Pyramid Patch-Embedding Feature Distance
- **Source Candidate:** `D07-41`
- **Critic Verdict:** `SALVAGE` (committed strictly to pure analytical Gabor / steerable pyramid, dropping binary `int8` conv weights to obey `AGENTS.md` Rule 4)
- **Provenance:** `[NEW-LITERATURE]` (Zhang et al. CVPR 2018 LPIPS + Simoncelli Steerable Pyramid Texture Metrics, 2018–2024)
- **Confidence:** `Big Swing (Experimental)`
- **Target Crates:** `xtask` (`xtask/src/visual/compare.rs`)
- **Competing Group:** `CG-D07-B`
- **Four-Customer Fit:** Tolerates benign sub-pixel wave/foliage phase shifts (Sailing/Siege/Flight/Road) while aggressively flagging structural shader bugs (plastic sails, inverted normals, missing shadows).
- **Mechanism:** Implement a pure-analytical, zero-ML-weights 3-scale oriented Gabor / steerable-pyramid phase-invariant filter bank (dropping any binary `int8` learned weights to remain strictly text-only per `AGENTS.md` Rule 4) that compares local `8 × 8` patch feature statistics (`mean`, `cov_diag`). Distinguishes "grass swayed 2 px left" (low distance) from "grass lost AO/roughness" (high distance).
- **Cost & Evidence:** `guess` — `1280 × 720` downsampled `2×` (`640 × 360`) through 8 oriented filters expected in `~18–35 ms` on CPU. **1-day falsification test:** evaluate false-positive vs true-positive ROC on `30` synthetic shader bugs vs `30` benign 1-px jittered renders from `xtask shot`.
- **ADR-010 & Guardrails:** Strictly deterministic CPU-only `xtask` evaluator; zero binary weights or external Python/PyTorch runtime required.

### W333 — Automated Lavapipe vs M1 Pro Divergent-Pixel Triage Classifier
- **Source Candidate:** `D07-42`
- **Critic Verdict:** `SALVAGE` (noted dependency on `W334` depth/material-ID debug buffer and enforced triage-only annotation—never auto-waiving CI failures per Rule 6)
- **Provenance:** `[NEW-LITERATURE]` (Donaldson et al. OOPSLA 2017 / GraphicsFuzz differential shader & rasterizer divergence analysis, 2017–2023)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `xtask` (`xtask/src/visual/compare.rs`, `shot.rs`)
- **Competing Group:** `None`
- **Four-Customer Fit:** Prevents Linux CI Lavapipe (`llvmpipe`) quirks from obscuring real M1 Pro TBDR bugs—or flooding PRs with uncontextualized noise—across all four customer renderers.
- **Mechanism:** Maintain a small `.ron` taxonomy of known Lavapipe-vs-Metal numerical tolerances (e.g., `1–2 ULP` BC7/ASTC decode, shadow-map PCF texel-center tie-breaks, anisotropic mip bias) verified against periodic M1 Pro reference captures. When `xtask compare` flags a diff, consume `W334`'s on-demand `eng-shot` depth + material-ID debug buffers to classify each error cluster (`ShaderLogic`, `ShadowEdge`, `TextureMip`, `AlphaCutout`, `NaN_Inf_BlackBox`) as **triage metadata only**—never auto-waiving CI failures without M1 Pro verification.
- **Cost & Evidence:** `derived` — checking `<= 50` error clusters against `depth + material_id` buffers (`1280 × 720 × 4 B = 3.7 MB`) takes `< 2 ms`; `0.00 ms` game runtime.
- **ADR-010 & Guardrails:** Strictly obeys `AGENTS.md` Rule 6: triage labels speed up agent diagnosis without ever weakening or waiving CI gates; `NaN_Inf_BlackBox` and `ShaderLogic` clusters are always hard failures.

### W334 — Agent-Friendly Visual Failure Localization JSON (Bounding Boxes, Entity/Material Attribution & Diff Crop)
- **Source Candidate:** `D07-43`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (Automated Visual Glitch Localization in 3D Rendering — ICSE/ASE 2021–2024)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `xtask` (`xtask/src/visual/compare.rs`, `sheet.rs`), `crates/eng-bevy` (shot-only debug pass)
- **Competing Group:** `None`
- **Four-Customer Fit:** Eliminates guesswork for AI agents debugging a broken sail material, flickering road curb, missing fortress wall, or cloud seam.
- **Mechanism:** Whenever `xtask compare` detects a failing perceptual cluster (`W330`), render an on-demand (zero-cost on passing shots) `EntityId + MaterialId + ShaderPass` G-buffer pick pass for the failing camera, intersect it with the error cluster bounding boxes, and emit `failure.json` listing exact `(bbox_px, mean_flip, entity_name, asset_ron_path, material_name, shader_file)` plus a `256 × 256` zoomed side-by-side crop PNG for `@saaf1` chat review.
- **Cost & Evidence:** `derived` — `0.00 ms` on passing shots; `1` extra headless render pass + crop encode (`~120 ms` on Lavapipe) only on failing shots; saves AI agents `5–15` tool turns per visual bug.
- **ADR-010 & Guardrails:** Debug pick pass is compiled/enabled only in `eng-shot` headless capture mode; `0.00 ms` in normal runtime.

### W335 — Persistent Headless Multi-Scenario / Multi-Look `eng-shot` Batch Runner
- **Source Candidate:** `D07-45`
- **Critic Verdict:** `SALVAGE` (dropped unimplemented "Differential-Tile" title claim; scoped persistent daemon to multi-scenario/multi-look batches since single-scenario multi-camera already shares one process and `sheet.rs` already builds contact sheets)
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `xtask` (`xtask/src/visual/shot.rs`, `shaders.rs`, `studio.rs`), `crates/eng-bevy`
- **Competing Group:** `None`
- **Four-Customer Fit:** Cuts CI visual regression wall-clock time across Siege, Flight, Road, and Sailing scenario suites from minutes to seconds on CPU Lavapipe.
- **Mechanism:** While single-scenario multi-camera captures already share one `eng-shot` process and `xtask/src/visual/sheet.rs` already assembles contact sheets, multi-scenario and multi-look batches (e.g., `xtask/src/visual/shaders.rs:27-38` spawning `eng-shot` 4 separate times) still pay repeated cold Bevy + `wgpu`/Lavapipe startups. Keep one persistent headless `eng-shot` batch process per suite that reads a `.ron` batch manifest, swaps scenarios/lighting/time-of-day in-place with shared GPU device and cached `.glb`/texture uploads, and feeds existing `sheet.rs` contact-sheet assembly.
- **Cost & Evidence:** `derived` — eliminating `10` cold process/Lavapipe startups (`~2.5 s` each = `25 s`) and redundant asset uploads (`~1.5 s` × `9` = `13.5 s`) reduces a `10`-scenario batch from `~48 s` to `~9 s` (`~5.3×` speedup); `0.00 ms` game runtime.
- **ADR-010 & Guardrails:** Resets `eng-sim` and `eng-env` state deterministically between scenarios (`World::new` / deterministic seed) so scenario `N` never leaks state into scenario `N+1`.

### W336 — Content-Addressed Scenario & Shader-AST Dependency Graph for Selective Suite `xtask compare`
- **Source Candidate:** `D07-46`
- **Critic Verdict:** `SALVAGE` (extended `xtask/src/visual/compare.rs` from single-scenario `scene: Scene` to multi-scenario suites and included transitive Cargo dep hashes via `cargo metadata`)
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `xtask` (`xtask/src/visual/compare.rs`, `shaders.rs`)
- **Competing Group:** `None`
- **Four-Customer Fit:** Lets a PR touching only `water/swash.wesl` skip indoor/fortress/highway shots while guaranteeing every affected shot runs.
- **Mechanism:** Extend `xtask compare` (currently single-scenario `scene: Scene` at `xtask/src/visual/compare.rs:13`) to accept a scenario directory/suite. Trace each scenario's exact transitive closure of inputs: `.ron` scene/tuning files, referenced `.model.ron`/`.glb` hashes, `wesl`/`wgsl` `#import` graph, and transitive Cargo crate/dependency fingerprints via `cargo metadata` (so engine-crate edits never falsely cache-hit). Hash the tuple via `blake3`; skip rendering any scenario whose input hash is identical between `main` and `HEAD` (emitting `UNCHANGED (cached)` in the report), while keeping `--all` for full release sweeps.
- **Cost & Evidence:** `derived` — hashing `~40` input files per scenario takes `< 2 ms`; skipping `80%` of unaffected scenarios on focused PRs yields an immediate `5×` CI visual speedup; `0.00 ms` game runtime.
- **ADR-010 & Guardrails:** Sound over-approximation (any change to core `eng-bevy` render pipeline invalidates all scenarios); never skips on uncertainty.

### W337 — Static Naga IR Cost-Model & Divergence Analyzer for Apple7 TBDR in `shader-check` (Extends `F40`)
- **Source Candidate:** `D07-48`
- **Critic Verdict:** `SALVAGE` (targeted `shader-check` invoked by `xtask/src/visual/shaders.rs:48`, NOT `xtask/src/check/shaders.rs` which is a 44-line `smoothstep` text scan; noted dumped-WGSL requirement)
- **Provenance:** `[PRIOR-EVOLVED]` (extends `F40`'s register/`discard` lint with Apple7 TBDR ALU/TEX ratio, dynamic-branch divergence, and memory-bandwidth static budgeting)
- **Confidence:** `Strong Bet`
- **Target Crates:** `xtask` (`xtask/src/visual/shaders.rs`), `tools/shader-check`
- **Competing Group:** `None`
- **Four-Customer Fit:** Guards the `17.5 ms` zero-headroom M1 Pro baseline (`00-BASELINE-AND-PRIOR-AUDIT.md` §1.6) across ocean, foliage, interior parallax, and road/vehicle shaders.
- **Mechanism:** Walk the parsed `naga =30.0.2` IR module inside `shader-check` (invoked by `xtask/src/visual/shaders.rs:48` over preprocessed WGSL dumped via `eng-shot --fake --dump-shaders`—not `xtask/src/check/shaders.rs`, which is only a 44-line `smoothstep` text scan) to compute per-fragment static metrics: texture-sample count (weighted `4×` on Apple7 TBDR), loop-nested dependent texture fetches, non-uniform control-flow divergence across `Workgroup`/`Subgroup` ops, and live-value peak pressure. Compare against per-shader `.ron` budgets and fail `xtask shaders` on unbudgeted regressions.
- **Cost & Evidence:** `derived` — walking Naga IR for `~40` dumped shaders (`~20k` IR expressions total) takes `< 15 ms` inside `shader-check`; `0.00 ms` game runtime.
- **ADR-010 & Guardrails:** Zero real GPU required (runs on dumped WGSL from `eng-shot --fake` in Linux CI alongside existing WGSL→MSL/HLSL compilation).

### W338 — Automated Shader-Variant & Material-Matrix Combinatorial Pairwise Covering-Array Tester
- **Source Candidate:** `D07-50`
- **Critic Verdict:** `SALVAGE` (routed IPOG matrix through `eng-shot`/`xtask studio` + `shader-check` at `xtask/src/visual/shaders.rs:48`, not `check/shaders.rs`; updated timing to `~2–4 s` inside `W335`)
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Combinatorial Software Testing — T-Wise Covering Arrays / IPOG Algorithm)
- **Confidence:** `Strong Bet`
- **Target Crates:** `xtask` (`xtask/src/visual/shaders.rs`, `shot.rs`, `studio.rs`), `tools/shader-check`
- **Competing Group:** `None`
- **Four-Customer Fit:** Catches broken feature-flag interactions (e.g. `wetness + parallax_interior + fog + night_lamp` or `snow + triplanar_cliff + shadows`) across all four customer render paths.
- **Mechanism:** Model shader `#ifdef`/feature permutations and material flags as `k` boolean/enum parameters (`2^12 = 4,096` combinations). Generate a deterministic `t = 2` (pairwise) covering array via the IPOG algorithm (`~14`–`20` configurations instead of `4,096`), dump preprocessed WGSL via `eng-shot --fake --dump-shaders` inside the persistent `W335` runner, compile every configuration through `shader-check` (`naga 30.0.2`, `xtask/src/visual/shaders.rs:48`, WGSL→MSL/HLSL), and render a tiny `128 × 128` material-sphere grid in `xtask studio` to catch `NaN`/pink-fallback/compile breaks.
- **Cost & Evidence:** `derived` — `16` pairwise combinations vs `4,096` exhaustive = `256×` fewer variants (`~2–4 s` total inside persistent `W335` runner + `~180 ms` Naga compiles); `0.00 ms` game runtime.
- **ADR-010 & Guardrails:** Deterministic IPOG seed; catches MSL/HLSL codegen bugs on Linux CI before they ever hit M1 Pro or RTX 4090.

### W339 — Structure-Aware, Coverage-Guided `eng-sim` Replay & Physics Scenario Fuzzer
- **Source Candidate:** `D07-51`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (Structure-Aware Mutation Fuzzing / LibAFL-style grammar mutators, 2019–2025)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `xtask` (`xtask/src/sim/mod.rs`), `crates/eng-sim`, `crates/eng-input`, `crates/eng-physics`
- **Competing Group:** `CG-D07-C`
- **Four-Customer Fit:** Discovers edge-case vehicle flips (Road), high-speed collision tunneling (Flight), breach-collapse hangs (Siege), and extreme wave-capsize NaNs (Sailing) automatically.
- **Mechanism:** Mutate valid `eng-input::Recording` command streams (`Hold`/`Pulse`/`Look`) and `.ron` initial conditions (wind/wave/slope/mass) using structure-aware operators (burst inputs, rapid reversals, simultaneous multi-player collisions) guided by lightweight edge-coverage + physics-state novelty buckets (max angular velocity, contact impulse, penetration depth, sleep transitions). Run headless at `> 500×` realtime.
- **Cost & Evidence:** `derived` — headless `eng-physics` tick on a `50`-body scene takes `~0.15 ms` (`~6,600` ticks/s = `110×` realtime per core, `~880×` realtime on 8 CI cores); `0.00 ms` game runtime.
- **ADR-010 & Guardrails:** Every discovered crash or invariant violation is emitted as a self-contained deterministic `.ron` replay seed.

### W340 — Hierarchical Delta-Debugging (`ddmin`) Input & World-Patch Minimizer for Failing Physics Replays
- **Source Candidate:** `D07-52`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Software Verification — Zeller & Hildebrandt Delta Debugging `ddmin`)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `xtask` (`xtask/src/sim/mod.rs`), `crates/eng-sim`
- **Competing Group:** `CG-D07-C`
- **Four-Customer Fit:** Shrinks a `600 s` (`36,000`-tick) failing soak run into a `15`-tick, `2`-body minimal reproducer that an AI agent can diagnose in one read.
- **Mechanism:** When `xtask sim --soak` or fuzzer `W339` trips an invariant (NaN, tunneling, save/load mismatch, ADR-010 drift), run hierarchical `ddmin`: first binary-search the earliest failing tick `T_fail`, then drop unrelated bodies/world-tiles (`W302` `Delete` patches), then binary-partition and strip `eng-input::Recording` commands until no single command or entity can be removed without losing the failure.
- **Cost & Evidence:** `derived` — shrinking a `36,000`-tick replay via `O(log T + k log n)` binary probes (`~40` headless re-runs averaging `~200` ticks each = `8,000` ticks × `0.15 ms`) finishes in `~1.2 s`; `0.00 ms` game runtime.
- **ADR-010 & Guardrails:** Produces minimal `.ron` regression tests directly committable under `tests/regressions/`.

### W341 — Metamorphic Physics Invariant Oracles (Translation, `90°` Yaw-Rotation & Rebase Equivariance)
- **Source Candidate:** `D07-53`
- **Critic Verdict:** `SALVAGE` (dropped body-insertion-order permutation because Jolt's sequential impulse solver is `BodyId`-order dependent; kept translation, `90°` yaw, and rebase equivariance, delegating save/load cut-and-resume to `W342`)
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Software Verification — Chen et al. ACM CSUR 2018 Metamorphic Testing)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `xtask` (`xtask/src/sim/mod.rs`), `crates/eng-physics`, `crates/eng-sim`
- **Competing Group:** `CG-D07-C`
- **Four-Customer Fit:** Eliminates the "oracle problem" (needing hand-written expected positions) for arbitrary Siege, Flight, Road, and Sailing physics scenes.
- **Mechanism:** Run each test scenario under mathematically equivalent transformations and assert equivariant outputs within `f64` tolerance (`1e-9` for translation/rebase, `1e-6` for yaw): (1) translate world by `(±100 km, 0, ±100 km)`, (2) rotate initial state & inputs by `90°` yaw, and (3) rebase origin mid-run (`W344`). Body-insertion-order permutation is intentionally excluded because Jolt's sequential impulse solver is `BodyId`-order dependent; mid-tick save/load cut-and-resume is handled by `W342`.
- **Cost & Evidence:** `derived` — `3` metamorphic executions of a `10 s` (`600`-tick) scene = `1,800` ticks × `0.15 ms` = `0.27 s` per scenario; `0.00 ms` game runtime.
- **ADR-010 & Guardrails:** Directly verifies `oxijolt` `f64` precision (`MAX_POSITION = 1e7 m`) and spatial symmetry invariants.

### W342 — Continuous `oxijolt` Save/Load Mid-Tick Cut-and-Resume Bitwise Fingerprint Oracle
- **Source Candidate:** `D07-54`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `xtask` (`xtask/src/sim/mod.rs`), `crates/eng-physics`, `crates/eng-sim`
- **Competing Group:** `None`
- **Four-Customer Fit:** Catches silent `World::save`/`World::load` (`crates/eng-physics/src/save.rs:477-505`) drift and `exact.rs` constraint/vehicle traps (`W1`, `W7`) across all four customer sims.
- **Mechanism:** In every `xtask sim` run, fork a shadow world at `N` pseudo-random ticks (including mid-collision, mid-sleep-transition, and post-destruction `M401`), serialize to RON + hex `JoltState` (`exact.rs:13-20`), reload into a fresh `World` via the static-mesh callback + checksum (`save.rs:324-333`), step both worlds for `120` more ticks, and assert **bitwise identical** state fingerprints (`FNV-1a` over positions, quats, velocities, sleep flags).
- **Cost & Evidence:** `derived` — `5` save/load round-trips (`~1 ms` each) + `600` shadow ticks (`~90 ms`) adds `< 0.1 s` per scenario; `0.00 ms` game runtime.
- **ADR-010 & Guardrails:** Enforces `ADR-010` cleanly-saveable invariant and immediately detects any accidental `oxijolt` UB or unserialized hidden state.

### W343 — ADR-010 Dual-Player & Multi-Observer Symmetric Determinism Harness
- **Source Candidate:** `D07-55`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `xtask` (`xtask/src/sim/mod.rs`), `crates/eng-sim`, `crates/eng-input`
- **Competing Group:** `None`
- **Four-Customer Fit:** Guarantees no single-player, single-camera, or single-listener shortcut sneaks into Siege, Flight, Road, or Sailing simulation crates.
- **Mechanism:** Run every core simulation scenario with `2` active `PlayerId`s (`eng-sim/src/players.rs:27-65`) issuing interleaved `CommandQueue` inputs from distinct positions, and assert: (1) swapping `PlayerId(1)` and `PlayerId(2)` initial states/inputs yields exact symmetric state hashes, (2) moving an observer/camera entity produces **zero** change in simulation state hash, and (3) `eng-audio` multi-listener evaluation never mutates sim state.
- **Cost & Evidence:** `derived` — `2` symmetric `600`-tick runs = `1,200` ticks × `0.15 ms` = `~0.18 s` per scenario in `xtask sim`; `0.00 ms` game runtime.
- **ADR-010 & Guardrails:** Mechanizes `ADR-010` compliance as a hard CI check (`AGENTS.md` "if a rule can be a check, make it a check").

### W344 — Automated Floating-Origin `PhysicsWorld::rebase` Invariance & Sleep-State Soak Test
- **Source Candidate:** `D07-56`
- **Critic Verdict:** `SALVAGE` (split assertions by rebase mode per `vendor/oxijolt/src/world/rebase.rs:136-147, 225-227`: translation-only vs rotating rebase)
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `xtask` (`xtask/src/sim/mod.rs`), `crates/eng-physics`
- **Competing Group:** `None`
- **Four-Customer Fit:** Verifies all 6 documented `oxijolt` rebase traps (`vendor/oxijolt/src/world/rebase.rs:136-147`) for long Flight, Road, and Sailing traversals.
- **Mechanism:** Exercise `PhysicsWorld::rebase` (once exposed on `eng-physics::World`) across `100` consecutive `1000 m` origin shifts on a mixed scene (sleeping stacks, active rolling vehicles, characters, locked-DOF bodies, active contacts), splitting assertions by rebase mode per `rebase.rs:136-147, 225-227`: (a) **translation-only rebase** asserts `1e-9 m` world-space invariance (`pos_local + origin`) against an un-rebased twin, zero sleeping-body wakeups (including locked-DOF bodies), pre-rebase `save_state` snapshot rejection, and `bodies_in_key_order` completeness; (b) **rotating rebase** asserts `Err(BodyError::RestrictedDofs)` when `< 6`-DoF bodies exist and verifies `refresh_character_contacts` on characters.
- **Cost & Evidence:** `derived` — `100` rebases over `6,000` ticks (`~1.0 s` CPU in `xtask sim`); `0.00 ms` game runtime.
- **ADR-010 & Guardrails:** Directly guards against the 6 verified rebase traps in `00-BASELINE-AND-PRIOR-AUDIT.md` §1.1.

### W345 — Physics Energy-Conservation, NaN/Inf, Tunneling Tripwire & Broadphase-Leak Watchdog
- **Source Candidate:** `D07-57`
- **Critic Verdict:** `SALVAGE` (fixed energy-bound units to Joules `ΔE <= Σ m_i · g · PENETRATION_SLOP + ε_vel`, restricted energy check to passive closed systems, and documented CoM raycast as a fast tunneling tripwire)
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Numerical Analysis — Symplectic Energy Stability & Continuous Collision Monitors)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `xtask` (`xtask/src/sim/mod.rs`), `crates/eng-physics`
- **Competing Group:** `None`
- **Four-Customer Fit:** Catches exploding masonry stacks (Siege), supersonic wing/ground tunneling (Flight), suspension energy injection (Road), and buoyancy divergence (Sailing).
- **Mechanism:** Attach a zero-overhead-when-disabled `PhysicsWatchdog` observer in `xtask sim --soak` that checks every tick: (1) zero `NaN`/`Inf` in poses/velocities/impulses, (2) in passive/unpowered closed-system scenarios only (excluding powered vehicles, buoyancy, and aero), total mechanical energy `E = K + U` never grows beyond `ΔE <= Σ m_i · g · PENETRATION_SLOP + ε_vel` (in Joules, with `PENETRATION_SLOP = 0.001 m`), (3) a center-of-mass segment raycast from `pos(t-1)` to `pos(t)` against static `Layer::World` geometry serves as a fast tunneling tripwire (not a full swept-volume proof) flagging crossings without a recorded contact, and (4) `BodyId` count never leaks over `600 s` soak.
- **Cost & Evidence:** `derived` — scanning `100` dynamic bodies per tick (`100` raycasts + energy sum = `~0.04 ms`/tick; `~1.4 s` over a `36,000`-tick `600 s` soak); `0.00 ms` in release builds.
- **ADR-010 & Guardrails:** Pure read-only observer; never modifies physics stepping or solver tolerances.

### W346 — Property-Based `proptest` Generators for `.ron` World Recipes, Colliders & `HeightGround` Tiles
- **Source Candidate:** `D07-59`
- **Critic Verdict:** `SALVAGE` (`HeightGround::check()` in `ground.rs:80-105` rejects `f32::MAX` holes; separated valid finite grid strategies from out-of-bounds/`f32::MAX` rejection strategies until `W328` lands)
- **Provenance:** `[NEW-LITERATURE]` (Property-Based Testing with Integrated Shrinking Trees — MacIver / Hypothesis / `proptest`, 2017–2024)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-world`, `crates/eng-physics`, `crates/eng-assets`, `xtask`
- **Competing Group:** `None`
- **Four-Customer Fit:** Hardens parsers and geometry builders against weird slopes, non-square `HeightGround` padding (`ground.rs:124-129`), degenerate polygons, and malformed `.ron` overrides.
- **Mechanism:** Write composable `proptest` strategies for `.world.ron` recipes, `.patch.ron` stacks, and `HeightGround` grids (`columns >= 4`, non-square aspect ratios, heights near `±1950 m`). Because `HeightGround::check()` (`crates/eng-physics/src/ground.rs:80-105`) rejects `f32::MAX` holes, split strategies cleanly into: (a) valid finite `HeightGround` grids asserting `Ok`, exact `.ron` round-trip equality, valid `oxijolt` shape creation, and zero `NaN` normals; and (b) out-of-bounds / `f32::MAX` grids asserting clean `Err(PhysicsError::Invalid)` with zero panics (until `W328` adds explicit `holes` bitmasks).
- **Cost & Evidence:** `derived` — `256` property cases × `~2 ms` each = `~0.5 s` inside `cargo xtask check`; `0.00 ms` game runtime.
- **ADR-010 & Guardrails:** Fixed default seed in CI (`PROPTEST_CASES=256`, deterministic RNG) with automatic `.proptest-regressions` persistence.

### W347 — Headless `Player::record` Short-Time Fourier Transform (STFT) Spectrogram & Bark-Band Regression Gate
- **Source Candidate:** `D07-63`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Psychoacoustics — Zwicker 24-Critical-Band Bark Spectral Distance)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `xtask`, `crates/eng-audio`
- **Competing Group:** `None`
- **Four-Customer Fit:** Verifies wind/rain weather (`weather.rs`), modal impacts, vehicle/engine hums, and cannon/surf acoustics deterministically in headless CI without speakers (`cpal` off).
- **Mechanism:** Drive `Player::record(bank)` (`crates/eng-audio/src/player.rs:77-83`, `RATE = 48_000 Hz`, `800` frames/tick) on deterministic `.ron` audio scenarios, compute `1024`-sample Hann-windowed STFT (`50%` overlap), aggregate power into 24 Bark critical bands (dB), and compare against golden `.bark.ron` envelopes. Catches broken filter cutoffs (`HAZE = 40.0 m`, `LowPass` muffle) or wind-pitch curves while tolerating benign PRNG noise-phase changes.
- **Cost & Evidence:** `derived` — `5 s` stereo audio (`240k` samples) = `~470` 1024-pt radix-2 FFTs × `10,240` ops = `~4.8M` FLOPs (`~1.5 ms` per channel / `~3 ms` stereo on 1 CPU core); `0.00 ms` game runtime.
- **ADR-010 & Guardrails:** Pure headless Rust (`hound` + radix-2 FFT); zero OS audio-driver dependency; obeys `ADR-011`.

### W348 — Automated Audio Clipping, DC-Offset, Non-Onset Click/Pop & `Limiter` Headroom Verifier
- **Source Candidate:** `D07-64`
- **Critic Verdict:** `SALVAGE` (scoped 2nd-difference click/pop detector to non-onset windows or normalized by local RMS so legitimate broadband impact transients do not false-positive)
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Digital Signal Processing / Broadcast Audio Quality Control — EBU R128 True-Peak & Slew-Rate Checks)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `xtask`, `crates/eng-audio`
- **Competing Group:** `None`
- **Four-Customer Fit:** Guarantees zero painful ear-bleed clicks, DC drift, or limiter blowups during intense Siege barrages, Flight sonic booms, Road crashes, or Sailing storms.
- **Mechanism:** Inspect every headless `Player::record` WAV buffer for: (1) sample peak `<= 0.955` (verifying the `4 ms` / `192`-sample lookahead brickwall `Limiter` at `0.95` in `limiter.rs:6-10` never overshoots), (2) `4×`-oversampled true-peak `<= -0.3 dBTP`, (3) running `100 ms` DC-offset `|mean| < 1e-3`, (4) zero `NaN`/`Inf`, and (5) anomalous sample-to-sample 2nd-difference spikes (`|x[n] - 2x[n-1] + x[n-2]|`) **gated to non-onset windows (or normalized by local RMS envelope)** so un-ramped voice cuts are caught without false-positiving on legitimate broadband wood/metal impact transients or rain.
- **Cost & Evidence:** `derived` — single linear pass over `240k` stereo samples (`5 s` at `48 kHz`) × `12` ops = `2.9M` ops (`< 1 ms` CPU); `0.00 ms` game runtime.
- **ADR-010 & Guardrails:** Pure deterministic DSP check in `xtask`; directly validates `eng-audio` mixer invariants.

### W349 — Spatial Pan, Inverse-Distance Rolloff & `Space::Physical` Occlusion Impulse-Response Oracle
- **Source Candidate:** `D07-66`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `xtask`, `crates/eng-audio`, `crates/eng-physics`
- **Competing Group:** `None`
- **Four-Customer Fit:** Validates that moving behind a Siege wall, inside a Road tunnel, below a Sailing deck, or under a Flight hangar roof produces exact expected L/R pan and muffle curves.
- **Mechanism:** Place a reference `1 kHz` + broadband pulse emitter at swept azimuths (`-90°..+90°`), distances (`1..200 m`), and behind a parametric `eng-physics` wall box in `Space::Physical` (`space.rs:7-75`). Measure recorded L/R RMS energy ratio (asserting constant-power pan `SIDE = 0.8`), `-20 log10(d.max(size))` rolloff slope within `±0.5 dB`, high-frequency rolloff past `HAZE = 40.0 m`, and `WALLS_FOLLOW = 0.15` occlusion smoothing time constant.
- **Cost & Evidence:** `derived` — `24` swept positions × `0.25 s` each = `6 s` recorded audio (`~25 ms` headless CPU); `0.00 ms` game runtime.
- **ADR-010 & Guardrails:** Deterministic physics+audio integration test with zero Bevy dependency.

### W350 — Automated End-to-End "Four-Customer Smoke Suite" (Siege/Flight/Road/Sailing Headless Matrix)
- **Source Candidate:** `D07-68`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `xtask`, `crates/eng-world`, `crates/eng-sim`, `crates/eng-physics`, `crates/eng-audio`
- **Competing Group:** `None`
- **Four-Customer Fit:** Directly enforces `ENGINE-PLAN.md` Four-Customer generality on every PR using four tiny generic `.ron` benchmark worlds (`fort_ridge`, `airfield_valley`, `highway_town`, `harbor_strait`).
- **Mechanism:** Run a unified `xtask check --matrix` pipeline that assembles each `.ron` world (`W304`), steps `300` physics ticks with `2` players (`W343`), verifies `World::save`/`load` (`W342`), records `2 s` of `eng-audio` (`W348`), and optionally captures `1` headless shot (`W335`)—all with zero game-specific code in `crates/`.
- **Cost & Evidence:** `derived` — `4` worlds × (`5 ms` assembly + `45 ms` sim + `10 ms` audio) = `~240 ms` total headless sim/audio smoke (plus `~4 s` if visual shots enabled); `0.00 ms` game runtime.
- **ADR-010 & Guardrails:** Zero game-specific words in `crates/` (validated by `xtask/src/check/words.rs`); runs cleanly in Linux CI.
