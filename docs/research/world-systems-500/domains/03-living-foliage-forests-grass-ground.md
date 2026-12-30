# Domain 03 (`W101–W150`) — Living Foliage, Forests, Grass, Ground Trample & Burnable Trees

> **Round 3: World & Pipeline 500** — Canonical Domain Catalog (`W101–W150`)  
> **Hardware Floor:** Apple M1 Pro (Apple7 TBDR, 16 GPU cores, `200 GB/s`, `16 GiB` UMA, `1707×960` render res, `16.67 ms` budget, Job 101 `10.5 ms` shadow baseline) · **Ceiling:** RTX 4090 · **CI:** Headless Linux / Lavapipe (`llvmpipe`)  
> **Deduplication Boundary:** Explicitly builds beyond Round 1 (`E266`, `E276`, `E281`, `E282`, `F24`) and Round 2 (`M235`, `M289`, `M291`, `M297`, `M401`, `M440`, `M458`) without duplicating them.

---

## 1. Domain Scorecard (`D03` Raw `70` → Canonical `50`)

| Metric | Count | Notes |
|---|---:|---|
| **Raw Candidates Audited (`D03-01`..`D03-70`)** | **70** | Audited by independent Fresh Critic C03 |
| **Promoted to Canonical (`W101–W150`)** | **50** | `32 SURVIVE` + `18 SALVAGE` (all fixes merged below) |
| **Reserved (`RESERVE`)** | **9** | `5 SURVIVE` + `4 SALVAGE` (`D03-07`, `D03-17`, `D03-27`, `D03-34`, `D03-37`, `D03-47`, `D03-48`, `D03-66`, `D03-67`) |
| **Killed (`GRAVEYARD.md`)** | **11** | `D03-03`, `D03-04`, `D03-15`, `D03-20`, `D03-24`, `D03-30`, `D03-39`, `D03-40`, `D03-46`, `D03-50`, `D03-54` |
| **Confidence Breakdown (`W101–W150`)** | **44 / 4 / 2** | `44 Proven / Safe` · `4 Strong Bet` · `2 Big Swing (Experimental)` |
| **Evidence Tag Breakdown (`W101–W150`)** | **43 / 4 / 2 / 1** | `43 derived` · `4 guess` · `2 derived / guess` · `1 measured / derived` |
| **Competing Technique Groups Preserved** | **3** | `CG-D03-A`, `CG-D03-B`, `CG-D03-C` |

---

## 2. Competing Technique Groups (*"Likely Duplicative — Benchmark & Pick One"*)

| Group ID | Problem Solved | Competing Options (`W###`) | Benchmark Decision Criterion (M1 Pro `1707×960`) |
|---|---|---|---|
| **`CG-D03-A`** | **Million-Blade Grass Rendering** | **Option A:** `W101` + `W102` (Hardware Opaque Quadratic-Bezier Ribbons + Area-Conserving Widening) **vs.** **Option B:** `W107` (Compute `atomic<u32>` Software-Rasterized Sub-Pixel Grass Splats) | Measure total GPU ms + TBDR tile-store/load depth-read penalty for `35–150 m` meadows on M1 Pro Metal capture; pick Option B only if it beats Option A's 3-vert opaque ribbons by `>= 0.25 ms` without Lavapipe fallback regressions. |
| **`CG-D03-B`** | **Distant Forest Impostors & Canopy LOD** | **Option A:** `W134` (Tight-Hull Wind-Warped Hemi-Octahedral Impostors) **vs.** **Option B:** `W135` (Zero-`discard` Opaque Multi-Tree Stand Canopy Shells beyond `400 m`) **vs.** **Option C:** `W136` (Tight-Hull Billboard-Cloud Mid-LOD `80–350 m`) | Measure Apple7 TBDR masked overdraw (`discard` HSR break) vs opaque shell FLIP error across Flight banking and ground-approach views; likely hybrid (`W136` or `W134` mid-range + `W135` far-range) rather than shipping all three. |
| **`CG-D03-C`** | **Persistent Trample & Rut Storage** | **Option A:** `W108` + `W109` (Sparse `4 B` Chunk-Delta Grid + Multi-Observer Toroidal Clipmap) **vs.** **Option B:** `W111` (Polyline-Swept Capsule Analytical Trail Buffer with Deterministic Eviction) | Compare RAM footprint, sharp tire-rut aliasing, and shader cost across Road (`10 km` linear corridors favor `W111`) vs Siege (broad `65k m²` battlefield trample favors `W108`+`W109`). |

---

## 3. Canonical 50-Row Summary Table (`W101–W150`)

| ID | Source | Verdict | Title | Confidence | Evidence Tag | Competing Group |
|---|---|---|---|---|---|---|
| [`W101`](#w101--analytic-quadratic-bezier-opaque-grass-ribbons-zero-discard-tbdr-vertex-pull) | `D03-01` | `SALVAGE` | Analytic Quadratic-Bezier Opaque Grass Ribbons (Zero-Discard TBDR Vertex-Pull) | `Proven / Safe` | `derived` / `guess` | `CG-D03-A` |
| [`W102`](#w102--area-conserving-blade-widening--sub-pixel-quad-overdraw-prevention) | `D03-02` | `SALVAGE` | Area-Conserving Blade Widening & Sub-Pixel Quad-Overdraw Prevention | `Proven / Safe` | `derived` | `CG-D03-A` |
| [`W103`](#w103--euler-bernoulli-tapered-cantilever-blade-flexural-rigidity-eis) | `D03-05` | `SALVAGE` | Euler-Bernoulli Tapered Cantilever Blade Flexural Rigidity ($EI(s)$) | `Proven / Safe` | `derived` | `None` |
| [`W104`](#w104--analytic-honami-canopy-mixing-layer-wave-coherent-meadow-wind-ripples) | `D03-06` | `SURVIVE` | Analytic Honami (Canopy Mixing-Layer Wave) Coherent Meadow Wind Ripples | `Proven / Safe` | `derived` | `None` |
| [`W105`](#w105--i64-world-millimeter-tile-hashed-grass-seeding-origin_step-invariant) | `D03-08` | `SURVIVE` | `i64` World-Millimeter Tile-Hashed Grass Seeding (`ORIGIN_STEP`-Invariant) | `Proven / Safe` | `derived` | `None` |
| [`W106`](#w106--rounded-blade-normal-tilting--derivative-driven-specular-anti-aliasing) | `D03-09` | `SURVIVE` | Rounded-Blade Normal Tilting & Derivative-Driven Specular Anti-Aliasing | `Proven / Safe` | `derived` | `None` |
| [`W107`](#w107--compute-software-rasterized-sub-pixel-grass-splats-into-u32-visibility-buffer-35150-m) | `D03-10` | `SALVAGE` | Compute Software-Rasterized Sub-Pixel Grass Splats into `u32` Visibility Buffer (`35–150 m`) | `Big Swing (Experimental)` | `guess` | `CG-D03-A` |
| [`W108`](#w108--sparse-chunk-delta-trample-grid-0-b-untouched-adr-010-saveable) | `D03-11` | `SALVAGE` | Sparse Chunk-Delta Trample Grid (`0 B` Untouched, `ADR-010` Saveable) | `Proven / Safe` | `derived` | `CG-D03-C` |
| [`W109`](#w109--multi-observer-toroidal-gpu-trample-clipmap-fed-by-sim-stamp-stream) | `D03-12` | `SURVIVE` | Multi-Observer Toroidal GPU Trample Clipmap Fed by Sim Stamp Stream | `Proven / Safe` | `derived` | `CG-D03-C` |
| [`W110`](#w110--agronomic-viscoelastic-stem-recovery--moisture-dependent-plastic-soil-yield) | `D03-13` | `SALVAGE` | Agronomic Viscoelastic Stem Recovery & Moisture-Dependent Plastic Soil Yield | `Proven / Safe` | `derived` | `None` |
| [`W111`](#w111--polyline-swept-capsule-analytical-trail-buffer-for-sharp-wheel--hoof-ruts) | `D03-14` | `SALVAGE` | Polyline-Swept Capsule Analytical Trail Buffer for Sharp Wheel & Hoof Ruts | `Strong Bet` | `derived` | `CG-D03-C` |
| [`W112`](#w112--zero-tick-lazy-elastic-recovery-via-closed-form-timestamp-decay) | `D03-16` | `SURVIVE` | Zero-Tick Lazy Elastic Recovery via Closed-Form Timestamp Decay | `Proven / Safe` | `derived` | `None` |
| [`W113`](#w113--continuum-crowd-flux-to-trample-aggregator-bridging-m235) | `D03-18` | `SURVIVE` | Continuum Crowd-Flux to Trample Aggregator (Bridging `M235`) | `Proven / Safe` | `derived` | `None` |
| [`W114`](#w114--anisotropic-rut-micro-normal-exposed-subsoil-albedo--pooled-water-roughness) | `D03-19` | `SALVAGE` | Anisotropic Rut Micro-Normal, Exposed-Subsoil Albedo & Pooled-Water Roughness | `Proven / Safe` | `derived` | `None` |
| [`W115`](#w115--cook-time-3-level-pivot-painter-hierarchical-trunk-branch-twig-gpu-sway) | `D03-21` | `SURVIVE` | Cook-Time 3-Level Pivot-Painter Hierarchical Trunk-Branch-Twig GPU Sway | `Proven / Safe` | `derived` | `None` |
| [`W116`](#w116--shinozaki-pipe-model-allometry-for-automatic-branch-resonant-frequencies) | `D03-22` | `SURVIVE` | Shinozaki Pipe-Model Allometry for Automatic Branch Resonant Frequencies | `Proven / Safe` | `derived` | `None` |
| [`W117`](#w117--vogel-exponent-canopy-streamlining--non-linear-gale-reconfiguration-f_d-propto-u2mathcalv) | `D03-23` | `SURVIVE` | Vogel-Exponent Canopy Streamlining & Non-Linear Gale Reconfiguration ($F_D \propto U^{2+\mathcal{V}}$) | `Proven / Safe` | `derived` | `None` |
| [`W118`](#w118--canopy-aerodynamic-roughness-z_0--leeward-wind-shelter-wake-coupling) | `D03-25` | `SALVAGE` | Canopy Aerodynamic Roughness ($z_0$) & Leeward Wind-Shelter Wake Coupling | `Proven / Safe` | `derived` | `None` |
| [`W119`](#w119--dual-frequency-strouhal-leaf-card-flutter-with-distance-amplitude-clamping) | `D03-26` | `SURVIVE` | Dual-Frequency Strouhal Leaf-Card Flutter with Distance Amplitude Clamping | `Proven / Safe` | `derived` | `None` |
| [`W120`](#w120--quasi-static-blast-wave-impulse-ring-buffer-for-shockwave-foliage-recoil) | `D03-28` | `SURVIVE` | Quasi-Static Blast-Wave Impulse Ring Buffer for Shockwave Foliage Recoil | `Proven / Safe` | `derived` | `None` |
| [`W121`](#w121--16-byte-quantized-foliage-vertex-format-with-packed-pivot--thickness) | `D03-29` | `SURVIVE` | 16-Byte Quantized Foliage Vertex Format with Packed Pivot & Thickness | `Proven / Safe` | `derived` | `None` |
| [`W122`](#w122--zero-cost-dormant-forest-stand-with-lazy-eng-physics-promotion-000-ms-untouched) | `D03-31` | `SALVAGE` | Zero-Cost Dormant Forest Stand with Lazy `eng-physics` Promotion (`0.00 ms` Untouched) | `Proven / Safe` | `derived` | `None` |
| [`W123`](#w123--forestgales-critical-windthrow-vs-mid-trunk-snap-failure-model) | `D03-32` | `SURVIVE` | ForestGALES Critical Windthrow vs Mid-Trunk Snap Failure Model | `Proven / Safe` | `derived` | `None` |
| [`W124`](#w124--wedge-notch--torsional-hinge-wood-directional-felling-advancing-m440) | `D03-33` | `SALVAGE` | Wedge-Notch & Torsional Hinge-Wood Directional Felling (Advancing `M440`) | `Proven / Safe` | `derived` | `None` |
| [`W125`](#w125--root-plate-uproot-disk--permanent-soil-pitmound-stamp-coupling) | `D03-35` | `SALVAGE` | Root-Plate Uproot Disk & Permanent Soil-Pit/Mound Stamp Coupling | `Strong Bet` | `derived` | `None` |
| [`W126`](#w126--dbh-tiered-vehicle-vs-sapling-breakaway-vs-mature-trunk-impulse-gate) | `D03-36` | `SURVIVE` | DBH-Tiered Vehicle-vs-Sapling Breakaway vs Mature-Trunk Impulse Gate | `Proven / Safe` | `derived` | `None` |
| [`W127`](#w127--compact-sparse-forest-mutation-log-btreemaptreekey-treedelta-for-adr-010-saveload) | `D03-38` | `SURVIVE` | Compact Sparse Forest Mutation Log (`BTreeMap<TreeKey, TreeDelta>`) for `ADR-010` Save/Load | `Proven / Safe` | `derived` | `None` |
| [`W128`](#w128--rothermel-surface-spread--byram-fireline-intensity-coupling-m458-evolution) | `D03-41` | `SURVIVE` | Rothermel Surface Spread & Byram Fireline Intensity Coupling (`M458` Evolution) | `Proven / Safe` | `derived` | `None` |
| [`W129`](#w129--van-wagner-crown-fire-initiation--ladder-fuel-bridging-criterion) | `D03-42` | `SURVIVE` | Van Wagner Crown-Fire Initiation & Ladder-Fuel Bridging Criterion | `Proven / Safe` | `derived` | `None` |
| [`W130`](#w130--closed-form-nelsonfosberg-timelag-fuel-moisture-1h-grass-10h-brush-100h-logs) | `D03-43` | `SURVIVE` | Closed-Form Nelson/Fosberg Timelag Fuel Moisture (`1h` Grass, `10h` Brush, `100h` Logs) | `Proven / Safe` | `derived` | `None` |
| [`W131`](#w131--single-byte-4-stage-tree-burn-progression-intact--scorched--torch--charred-snag) | `D03-44` | `SURVIVE` | Single-Byte 4-Stage Tree Burn Progression (`Intact → Scorched → Torch → Charred Snag`) | `Proven / Safe` | `derived` | `None` |
| [`W132`](#w132--gpu-char-front--ash-bed-ground-splatting-with-automatic-grass-suppression) | `D03-45` | `SALVAGE` | GPU Char-Front & Ash-Bed Ground Splatting with Automatic Grass Suppression | `Proven / Safe` | `derived` | `None` |
| [`W133`](#w133--vertex-shrinking-incandescent-ember-edge-leaf-burn-shader-zero-tbdr-overdraw-spike) | `D03-49` | `SURVIVE` | Vertex-Shrinking Incandescent Ember-Edge Leaf Burn Shader (Zero TBDR Overdraw Spike) | `Strong Bet` | `derived` | `None` |
| [`W134`](#w134--tight-hull-wind-phase-warped-hemi-octahedral-tree-impostors-with-depth-parallax-self-shadowing) | `D03-51` | `SALVAGE` | Tight-Hull Wind-Phase-Warped Hemi-Octahedral Tree Impostors with Depth-Parallax Self-Shadowing | `Proven / Safe` | `guess` | `CG-D03-B` |
| [`W135`](#w135--multi-tree-stand-cluster-canopy-shells-1664-trees-merged-beyond-400-m) | `D03-52` | `SURVIVE` | Multi-Tree Stand Cluster Canopy Shells (`16–64` Trees Merged beyond `400 m`) | `Proven / Safe` | `derived` | `CG-D03-B` |
| [`W136`](#w136--tight-hull-silhouette-preserving-billboard-cloud-mid-lod-80350-m) | `D03-53` | `SALVAGE` | Tight-Hull Silhouette-Preserving Billboard-Cloud Mid-LOD (`80–350 m`) | `Proven / Safe` | `guess` | `CG-D03-B` |
| [`W137`](#w137--cook-time-tight-convex-hull-leaf-card-trimming-24-tbdr-overdraw-cut) | `D03-55` | `SURVIVE` | Cook-Time Tight Convex-Hull Leaf-Card Trimming (`2.4×` TBDR Overdraw Cut) | `Proven / Safe` | `measured` / `derived` | `None` |
| [`W138`](#w138--two-lobe-foliar-subsurface-scattering-backlit-henyey-greenstein--crown-thickness) | `D03-56` | `SURVIVE` | Two-Lobe Foliar Subsurface Scattering (Backlit Henyey-Greenstein + Crown Thickness) | `Proven / Safe` | `derived` | `None` |
| [`W139`](#w139--lidar-informed-canopy-clumping-index-omega--spherical-shell-crown-ao-baking) | `D03-57` | `SURVIVE` | LiDAR-Informed Canopy Clumping Index ($\Omega$) & Spherical-Shell Crown AO Baking | `Proven / Safe` | `derived` | `None` |
| [`W140`](#w140--shadow-cascade-foliage-proxy-splitting-full-csm0-opaque-proxy-hull-csm12-height-mask-csm3) | `D03-58` | `SALVAGE` | Shadow-Cascade Foliage Proxy Splitting (Full CSM0, Opaque Proxy Hull CSM1–2, Height-Mask CSM3) | `Proven / Safe` | `derived` / `guess` | `None` |
| [`W141`](#w141--dither-free-coverage-scaling-lod-hysteresis-preserving-tbdr-early-z) | `D03-59` | `SURVIVE` | Dither-Free Coverage-Scaling LOD Hysteresis (Preserving TBDR Early-Z) | `Strong Bet` | `derived` | `None` |
| [`W142`](#w142--wind-drifted-dual-layer-worley-dappled-canopy-light-cookies) | `D03-60` | `SURVIVE` | Wind-Drifted Dual-Layer Worley Dappled Canopy Light Cookies | `Proven / Safe` | `derived` | `None` |
| [`W143`](#w143--yoda-self-thinning-power-law--shade-tolerance-competition-stand-generator) | `D03-61` | `SURVIVE` | Yoda Self-Thinning Power Law & Shade-Tolerance Competition Stand Generator | `Proven / Safe` | `derived` | `None` |
| [`W144`](#w144--biogeographic-alpine-tree-line-salt-spray-coast--riparian-ecotone-rules) | `D03-62` | `SURVIVE` | Biogeographic Alpine Tree-Line, Salt-Spray Coast & Riparian Ecotone Rules | `Proven / Safe` | `derived` | `None` |
| [`W145`](#w145--road-verge-hedgerow--fortification-clearing-sdf-masking) | `D03-63` | `SURVIVE` | Road-Verge, Hedgerow & Fortification Clearing SDF Masking | `Proven / Safe` | `derived` | `None` |
| [`W146`](#w146--pure-rust-foliage-optical-transmittance--ambush-cover-query-eng-foliage) | `D03-64` | `SURVIVE` | Pure-Rust Foliage Optical Transmittance & Ambush Cover Query (`eng-foliage`) | `Proven / Safe` | `derived` | `None` |
| [`W147`](#w147--species-parameterized-aeroacoustic-canopy-soughing--leaf-rustle-eng-audio-coupling) | `D03-65` | `SALVAGE` | Species-Parameterized Aeroacoustic Canopy Soughing & Leaf Rustle (`eng-audio` Coupling) | `Proven / Safe` | `derived` | `None` |
| [`W148`](#w148--validated-text-only-foliageron-species--biome-schema-xtask-check-gated) | `D03-68` | `SURVIVE` | Validated Text-Only `*.foliage.ron` Species & Biome Schema (`xtask check` Gated) | `Proven / Safe` | `derived` | `None` |
| [`W149`](#w149--headless-foliage-overdraw-blade-count--forest-delta-telemetry-gate-xtask-shot) | `D03-69` | `SURVIVE` | Headless Foliage Overdraw, Blade-Count & Forest-Delta Telemetry Gate (`xtask shot`) | `Proven / Safe` | `derived` | `None` |
| [`W150`](#w150--unified-hierarchical-gpu-foliage-scene-graph-grass--brush--trees--impostors-in--8-indirect-calls) | `D03-70` | `SALVAGE` | Unified Hierarchical GPU Foliage Scene-Graph (Grass + Brush + Trees + Impostors in `<= 8` Indirect Calls) | `Big Swing (Experimental)` | `guess` | `None` |

---

## 4. Canonical Blueprints (`W101–W150`)

### Section 1: Million-Blade Grass, Meadows & Wind Ripples (`W101–W107`)

### W101 — Analytic Quadratic-Bezier Opaque Grass Ribbons (Zero-Discard TBDR Vertex-Pull)
- **Source Candidate:** `D03-01`
- **Critic Verdict:** `SALVAGE` (packed `pos_y_f16` + `terrain_normal_oct_i8×2` into the `4 B` pad; aligned title/formula to Quadratic Bezier; split `derived` memory/tri math from `guess` M1 Pro timing)
- **Provenance:** `[NEW-LITERATURE]` (Patry, GDC 2021 *Procedural Grass in Ghost of Tsushima*; Jahrmann & Wimmer, i3D 2017)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-foliage` (pure Rust sim descriptors), `eng-bevy` (WGSL vertex-pull shader + indirect draw)
- **Competing Group:** `CG-D03-A: Million-Blade Grass Rendering`
- **Four-Customer Fit:** Siege (troop-trampled meadows), Flight (low-pass landing strips & hillslopes), Road (highway verges & ditches), Sailing (coastal dune grass on islands).
- **Mechanism:** Every visible grass blade is a 100% opaque triangle strip (7 vertices / 5 triangles near `< 18 m`, 5 vertices / 3 triangles mid `18–45 m`) generated purely from `vertex_index` + an exact `16 B` packed instance: `pos_xz_f16×2` (`4 B`), `pos_y_f16` (`2 B`, relative to tile base `y`), `terrain_normal_oct_i8×2` (`2 B`), `height_u8` (`1 B`), `width_u8` (`1 B`), `yaw_u8` (`1 B`), `tilt_u8` (`1 B`), `bend_xy_i8×2` (`2 B`), `species_u8` (`1 B`), and `trample_u8` (`1 B`)—eliminating any terrain heightmap fetch in the vertex shader. The vertex shader evaluates a quadratic Bezier spine $B(t) = (1-t)^2 P_0 + 2(1-t)t P_1 + t^2 P_2$ where $P_2$ is displaced by wind + trample, with **zero `discard` or alpha-test**, preserving 100% Apple7 TBDR Hidden Surface Removal (HSR).
- **Cost & Evidence:** `derived` / `guess` — `derived`: `150,000` visible blades × `16 B` = `2.4 MB` instance buffer (`0.012 ms` bandwidth at `200 GB/s`) and `150k × 4` avg tris = `600k` opaque tris; `guess`: `0.7–1.1 ms` on M1 Pro (16 cores, zero HSR stalls) — **1-day falsification test:** capture a `150k`-blade meadow at `1707×960` in a Metal GPU frame capture on M1 Pro and verify vertex+fragment time stays `<= 1.1 ms`.
- **ADR-010 & Guardrails:** Deterministic blade placement from `i64` world-mm hash (`W105`) + `sim_time`; zero single-camera assumption (compute pass parameterized per `ObserverAnchor`); `0.00 ms` when no grass tiles in frustum; zero Bevy in `eng-foliage`.

### W102 — Area-Conserving Blade Widening & Sub-Pixel Quad-Overdraw Prevention
- **Source Candidate:** `D03-02`
- **Critic Verdict:** `SALVAGE` (fixed survival probability from $p(d)=(d_0/d)^2$ to area-conserving $p(d)=d_0/d$ and updated blade-count reduction to `2×–4×` over `2d_0–4d_0`)
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-bevy` (compute cull + grass vertex shader)
- **Competing Group:** `CG-D03-A: Million-Blade Grass Rendering`
- **Four-Customer Fit:** Siege (open plains), Flight (gliding `10–80 m` AGL), Road (long vanishing-point verges), Sailing (grassy headlands seen from deck).
- **Mechanism:** Thin distant blades (`< 1 px` wide) trigger `75%` helper-lane waste on TBDR `2×2` pixel quads. As distance $d$ grows beyond $d_0$, the compute culler stochastically drops blades via a deterministic Blue-Noise threshold $p(d) = d_0 / d$ and widens surviving blades by $w' = \max(w \cdot d/d_0,\; 1.25 \cdot \text{pixel\_world\_size}(d))$ so $p(d) \cdot w'(d) = w$ strictly conserves screen-space coverage, while darkening base AO proportionally to preserve constant luminance.
- **Cost & Evidence:** `derived` — Over `2d_0–4d_0` (`30–60 m`), blade count drops `2×–4×` while pixel-quad helper waste drops from `~75%` to `< 20%`, cutting fragment invocations by `~3×–4×` (`~0.4–0.6 ms` saved at `1707×960` on M1 Pro).
- **ADR-010 & Guardrails:** Deterministic hash threshold (no RNG state); view-parameterized per observer; strictly render-side, zero sim coupling.

### W103 — Euler-Bernoulli Tapered Cantilever Blade Flexural Rigidity ($EI(s)$)
- **Source Candidate:** `D03-05`
- **Critic Verdict:** `SALVAGE` (replaced non-elementary $\int_0^s \cos\theta(u)\,du$ with 3-segment discrete chord / 2-term polynomial arc-length preservation so the 9-ALU budget holds)
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Plant biomechanics — Niklas 1992 *Plant Biomechanics*; cantilever beam theory)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-foliage` (species stiffness table), `eng-bevy` (grass vertex shader)
- **Competing Group:** `None`
- **Four-Customer Fit:** Siege (stiff wheat vs supple meadow fescue), Flight (flexible reed beds), Road (tall roadside thistles), Sailing (stiff marram dune grass).
- **Mechanism:** Real grass blades taper in thickness $h(s) = h_0 (1 - 0.8s)$, making second moment of area $I(s) \propto (1 - 0.8s)^3$. Instead of linear tilt (which looks like rigid plastic spikes), the vertex shader evaluates the tapered-cantilever deflection angle $\theta(s) = \theta_{\max} \cdot [1 - (1 - s)^{2.6}]$ under normalized drag $q = \frac{1}{2}\rho C_d U^2 / (E I_0)$ and preserves arc length $L$ to `< 1%` error using a 3-segment discrete chord accumulation across the blade's height stations (or fitted 2-term polynomial $\Delta y(s) \approx L \cdot (0.38\,s^2 \theta_{\max}^2)$).
- **Cost & Evidence:** `derived` — `~9` ALU ops per vertex (1 `pow`, 1 `sin/cos` pair, 3 MADs); `0 B` extra per-blade memory (`E I_0` packed per species in `256 B` uniform table).
- **ADR-010 & Guardrails:** Stateless closed-form math from `eng-env` wind + species `.foliage.ron` (`W148`); deterministic across runs; zero Bevy in `eng-foliage`.

### W104 — Analytic Honami (Canopy Mixing-Layer Wave) Coherent Meadow Wind Ripples
- **Source Candidate:** `D03-06`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (Inoue 1955; Finnigan 2000 *Annual Review of Fluid Mechanics*; de Langre 2008)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-env` (gust-packet phase helper), `eng-bevy` (grass wind shader)
- **Competing Group:** `None`
- **Four-Customer Fit:** Siege (wind-swept grain fields), Flight (visual wind-direction cue on approach), Road (meadows beside open roads), Sailing (wind-streak cues on coastal hills).
- **Mechanism:** Real meadows exhibit traveling coherent wave packets ("honami") driven by Kelvin-Helmholtz shear vortices at canopy top, propagating at $c_w \approx 0.65\,U_{\text{mean}}$ with wavelength $\lambda \approx 6\text{–}14\text{ m}$. Evaluates 3 advected anisotropic Gabor-wavelet packets aligned to `eng-env::Moment::{wind_direction, wind_speed_10m}` and amplitude-modulated by Kaimal gust variance, creating unmistakable stadium-wave ripples across fields with zero fluid simulation.
- **Cost & Evidence:** `derived` — `3` advected dot-product + `sin` evaluations = `~18` ALU ops per blade vertex (`0` texture fetches), `< 0.04 ms` for `150k` blades on M1 Pro.
- **ADR-010 & Guardrails:** Pure function of `(world_xz_f64, sim_time, climate_seed)` modulo `ORIGIN_STEP`; identical wind waves across all observers.

### W105 — `i64` World-Millimeter Tile-Hashed Grass Seeding (`ORIGIN_STEP`-Invariant)
- **Source Candidate:** `D03-08`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[PRIOR-EVOLVED]` (Evolves `F24` & `eng-bevy/src/scene.rs:103-105` `ORIGIN_STEP = 1000.0` m)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-foliage`, `eng-bevy`
- **Competing Group:** `None`
- **Four-Customer Fit:** Flight (`50 km` cross-country), Road (long highways), Sailing (multi-island voyages), Siege (large operational maps).
- **Mechanism:** Computing grass jitter from `f32` render-space positions causes violent popping whenever `Origin(DVec3)` snaps by `1000 m`. Instead, compute shaders receive integer `tile_origin_mm: vec2<i32>` (mod `1000 m` plus tile `i64` split into `(hi, lo)` `u32` pairs for WGSL compatibility) and hash blade `(tile_id, local_idx)` with PCG32 before subtracting `Origin` in `f64`-equivalent split precision, guaranteeing bit-identical blade positions before and after `xtask shot --shift`.
- **Cost & Evidence:** `derived` — `4` extra `u32` ops per blade in compute generation = `< 0.005 ms` for `150k` blades; `0 B` extra memory.
- **ADR-010 & Guardrails:** Directly verified by existing `xtask shot --shift` regression gate; `100%` deterministic across rebases.

### W106 — Rounded-Blade Normal Tilting & Derivative-Driven Specular Anti-Aliasing
- **Source Candidate:** `D03-09`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (Kaplanyan & Hill, SIGGRAPH 2016 *Specular AA*; Patry GDC 2021)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-bevy` (grass fragment/vertex shader)
- **Competing Group:** `None`
- **Four-Customer Fit:** Siege (wet dawn grass), Flight (low-sun meadow glints), Road (rain-slicked roadside turf), Sailing (sunlit island grass).
- **Mechanism:** Flat ribbon blades produce harsh binary shading flips and sparkling specular noise at `1707×960`. Tilts the vertex normal by $\pm 28^\circ$ toward the left/right blade edges (simulating curved cross-section) and widens GGX roughness in the fragment shader via $\alpha'^2 = \alpha^2 + \min(0.18,\; 0.25(|\partial N/\partial x|^2 + |\partial N/\partial y|^2))$, eliminating fireflies without TAA dependency.
- **Cost & Evidence:** `derived` — `dpdx`/`dpdy` on normal + `6` ALU ops in fragment shader; `< 0.03 ms` on M1 Pro; zero extra textures.
- **ADR-010 & Guardrails:** Purely deterministic shading math; compatible with headless `llvmpipe` shots and zero-TAA verification.

### W107 — Compute Software-Rasterized Sub-Pixel Grass Splats into `u32` Visibility Buffer (`35–150 m`)
- **Source Candidate:** `D03-10`
- **Critic Verdict:** `SALVAGE` (dropped unsupported WGSL/Naga `30.0.2` `atomic<u64>`, mandated portable `atomic<u32>`, and added Apple7 TBDR depth-read tile-break cost to the 1-day test)
- **Provenance:** `[NEW-ARCHITECTURE]` (Inspired by Nanite/HPG 2022–2024 compute rasterizers)
- **Confidence:** `Big Swing (Experimental)`
- **Target Crates:** `eng-bevy` (WGSL compute rasterizer + resolve pass)
- **Competing Group:** `CG-D03-A: Million-Blade Grass Rendering`
- **Four-Customer Fit:** Flight (vast rolling grasslands at `40–200 m` AGL), Siege (wide steppe battlefields), Road (prairie horizons), Sailing (distant grassy ridges).
- **Mechanism:** Hardware rasterization wastes `75%` of fragment lanes on `1–2 px` wide distant grass blades. For blades in the `35–150 m` band, a compute shader projects each blade spine to screen space and rasterizes 1-pixel-wide vertical spans using portable WGSL `atomicMax` on `atomic<u32>` packing `18-bit` reversed-Z depth (high bits) + `14-bit` quantized blade/normal/species payload (low bits) into a half-res (`854×480`) visibility buffer, resolved once per pixel with full lighting + shadows.
- **Cost & Evidence:** `guess` — Expected `0.25–0.45 ms` for `500k` mid-range blades on M1 Pro (zero quad-helper waste); **1-day falsification test:** benchmark WGSL `atomic<u32>` contention and the Apple7 TBDR tile-store/load penalty (from reading terrain depth before the compute splat pass) on M1 Pro at `854×480` against hardware 3-vert opaque ribbons (`W101`) in a Metal capture.
- **ADR-010 & Guardrails:** Portable `atomic<u32>` across `wgpu 30.0.2` / Naga `30.0.2` Metal 3 and Lavapipe; per-observer buffer; `0.00 ms` when no mid-range blades visible.

---

### Section 2: Persistent Deterministic Trample, Ruts & Ground Recovery (`W108–W114`)

### W108 — Sparse Chunk-Delta Trample Grid (`0 B` Untouched, `ADR-010` Saveable)
- **Source Candidate:** `D03-11`
- **Critic Verdict:** `SALVAGE` (fixed `4 B` cell layout: replaced `dir_xz: [i8; 2]` with `dir_u8` so `dir_u8 + crush_u8 + rut_and_flags_u8 + delta_sec_u8 = 4 B` exact)
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-foliage` (pure Rust sim grid), `eng-sim` (save/load hook)
- **Competing Group:** `CG-D03-C: Persistent Trample & Rut Storage`
- **Four-Customer Fit:** Siege (marching infantry/cavalry trails), Road (off-road wheel ruts & verge crushing), Flight (skid/wheel touchdown tracks on grass strips), Sailing (beach/dune landing trails).
- **Mechanism:** Divides terrain into `16×16 m` chunks (`64×64` cells at `0.25 m` resolution). Chunks live in a deterministic `BTreeMap<(i32, i32), TrampleChunk>` allocated lazily **only** when stamped, with a chunk-level `base_tick: u32` header plus `[TrampleCell; 4096]`. Each `TrampleCell` is exact `4 B`: `dir_u8` (`1 B`, quantized bend heading at `1.4°` step), `crush_u8` (`1 B`, `0..255`), `rut_and_flags_u8` (`1 B`, soil rut depth + plastic flag), and `delta_sec_u8` (`1 B`, coarse timestamp offset quantized to `1 s` giving a `255 s` elastic recovery window). Untouched world consumes `0 B` and `0.00 ms`.
- **Cost & Evidence:** `derived` — `1` touched `16×16 m` chunk = `4096 × 4 B = 16 KB`; `256` active battle/road chunks (`65,536 m²` trampled) = `4.0 MB` RAM; stamping `100` wheels/feet per tick (`4` cells each) = `400` writes ≈ `0.008 ms` CPU.
- **ADR-010 & Guardrails:** Deterministic `BTreeMap` iteration; RLE/zstd-compressible RON/binary chunk serialization; untouched chunks pruned automatically once all cells recover to `0`.

### W109 — Multi-Observer Toroidal GPU Trample Clipmap Fed by Sim Stamp Stream
- **Source Candidate:** `D03-12`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (Extending *Horizon Zero Dawn* / *Red Dead Redemption 2* snow/grass deformation trails to multi-observer deterministic sim)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-bevy` (GPU clipmap upload + sampling), `eng-foliage` (stamp source)
- **Competing Group:** `CG-D03-C: Persistent Trample & Rut Storage`
- **Four-Customer Fit:** Siege (tactical camera + unit-level views), Road (multi-car chase/mirror views), Flight (low-pass flyover), Sailing (shoreline disembarkation).
- **Mechanism:** Maintains 3 toroidal `RGBA8` clipmap rings (`512×512` each: `64 m` at `0.125 m`, `256 m` at `0.5 m`, `1024 m` at `2.0 m`) per active `ObserverAnchor`. Rather than simulating trample on the GPU (which breaks `ADR-010` save/load and single-camera rules), the CPU sim owns the truth (`W108` or `W111`) and uploads only dirty `16×16` texel tiles + new frame stamps via a small staging ring, guaranteeing exact visual/sim parity.
- **Cost & Evidence:** `derived` — `3 × 512² × 4 B = 3.0 MiB` VRAM per observer; uploading `32` dirty `16×16` tiles/frame = `32 KiB` (`< 0.005 ms` on M1 Pro UMA); `1` `textureSampleLevel` per grass blade.
- **ADR-010 & Guardrails:** Zero GPU-to-CPU readback; multi-observer safe (`ObserverAnchor` keyed); deterministic because GPU is a pure cache of sim state.

### W110 — Agronomic Viscoelastic Stem Recovery & Moisture-Dependent Plastic Soil Yield
- **Source Candidate:** `D03-13`
- **Critic Verdict:** `SALVAGE` (clarified that `eng-env::Environment` is stateless; deterministic soil wetness $\theta_w(t)$ is integrated in `eng-foliage`/`eng-sim` from `eng-env::Weather::{rain_mm_h, drying_mm_h}`)
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Agronomy & turfgrass biomechanics — Kelvin-Voigt viscoelasticity; Proctor soil compaction)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-foliage` (recovery law + wetness integrator), `eng-sim`, `eng-env` (read-only weather input)
- **Competing Group:** `None`
- **Four-Customer Fit:** Siege (footsteps spring back; heavy siege engines leave permanent mud ruts), Road (wet-verge tire ruts), Flight (grass airstrip wheel tracks in rain), Sailing (soft wet sand/marsh grass flattening).
- **Mechanism:** Separates contact stress $\sigma = F / A$ into elastic stem bending (recovers exponentially with species time constant $\tau_{\text{stem}} \in [8, 120]\text{ s}$) and plastic yield when $\sigma > \sigma_y(\theta_w)$, where soil bearing capacity $\sigma_y$ drops with surface wetness $\theta_w(t)$ integrated deterministically in `eng-foliage`/`eng-sim` at `DT = 1/60` from stateless `eng-env::Weather::{rain_mm_h, drying_mm_h}` (shared with `W130`). Dry stalks (`moisture < 0.15`) snap brittlely ($\tau \to \infty$), while supple green grass rebounds smoothly after troops pass.
- **Cost & Evidence:** `derived` — `8` float ops per stamp event; `0` per-tick cost when evaluated lazily (`W112`).
- **ADR-010 & Guardrails:** Pure deterministic function of contact load, species `.foliage.ron`, sim-integrated wetness, and `sim_time`; cleanly saveable via `(elastic_crush, plastic_rut)` byte pair; keeps `eng-env::Environment` stateless.

### W111 — Polyline-Swept Capsule Analytical Trail Buffer for Sharp Wheel & Hoof Ruts
- **Source Candidate:** `D03-14`
- **Critic Verdict:** `SALVAGE` (added deterministic `> 16` segment per-tile overflow eviction rule for busy intersections and armies)
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Strong Bet`
- **Target Crates:** `eng-foliage` (spatial hash of trail segments), `eng-bevy` (compute/shader SDF evaluation)
- **Competing Group:** `CG-D03-C: Persistent Trample & Rut Storage`
- **Four-Customer Fit:** Road (razor-sharp tire tracks on verges & dirt roads), Siege (wagon/artillery wheel pairs), Flight (landing gear touchdowns), Sailing (beached boat drag-keel grooves).
- **Mechanism:** Instead of allocating `16 KB` grid chunks for a single vehicle crossing a meadow, appends compressed `TrailSegment { p0_xz, p1_xz, width, depth, tick, flags }` (`32 B`) into a `16×16 m` spatial-hash bucket whenever a wheel/keel moves `>= 1.0 m`. When `> 16` segments overlap a single tile (e.g., busy road junctions or marching columns), a deterministic eviction policy removes the oldest fully recovered elastic segment first, or otherwise the lowest-depth segment (tie-broken by `tick` then `segment_id`). GPU tiles fetch up to `16` nearby segments and evaluate exact capsule distance + perpendicular berm ridges with sub-centimeter sharpness and zero texel aliasing.
- **Cost & Evidence:** `derived` — `10 km` of dual-wheel tracks at `2 m` segments = `10,000 × 32 B = 320 KB` total RAM (vs `~25 MB` for a `0.25 m` grid covering the same corridor); `<= 16` capsule SDFs per grass tile compute pass ≈ `0.06 ms`.
- **ADR-010 & Guardrails:** Fixed-capacity deterministic spatial-hash with deterministic overflow eviction serialized directly to RON; exact multi-observer evaluation; `0 B` untouched.

### W112 — Zero-Tick Lazy Elastic Recovery via Closed-Form Timestamp Decay
- **Source Candidate:** `D03-16`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-foliage`, `eng-bevy`
- **Competing Group:** `None`
- **Four-Customer Fit:** All four customers — enables map-wide persistent trample across `50 km` worlds with zero background CPU decay loops.
- **Mechanism:** Eliminates per-tick iteration over trampled cells. Each cell/segment stores `(initial_crush, last_stamp_tick)`. Whenever read by sim or GPU shader, current bend is evaluated in closed form: $c(t) = c_{\text{plastic}} + (c_{\text{init}} - c_{\text{plastic}}) \cdot \exp(-(t - t_{\text{stamp}})/\tau)$. A low-priority amortized janitor checks `1` chunk per `10` ticks to free chunks whose max timestamp has fully decayed.
- **Cost & Evidence:** `derived` — `0.00 ms` per tick for `1,000,000` recovering trample cells; `1` `exp` (`2` ALU ops) per visible grass blade on GPU.
- **ADR-010 & Guardrails:** Depends strictly on `sim_tick` (integer `u64` × `DT = 1/60`), never wall-clock time; exact bit-reproducibility across save/load.

### W113 — Continuum Crowd-Flux to Trample Aggregator (Bridging `M235`)
- **Source Candidate:** `D03-18`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]` (Bridges Round 2 `M235` Eulerian continuum crowds)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-foliage`, `eng-sim`
- **Competing Group:** `None`
- **Four-Customer Fit:** Siege (10,000-soldier army formations flattening fields and carving march roads), Road (pedestrian festival/market paths), Flight (aerial view of visible marching scars), Sailing (landing parties).
- **Mechanism:** Instead of stamping `10,000` individual foot contacts per tick, samples `M235`'s coarse crowd density $\rho(x,z)$ and velocity $\mathbf{v}(x,z)$ grid every `10` sim ticks (`6 Hz`). Cells with $\rho |\mathbf{v}| > \theta$ stamp directional trample (`dir = normalize(v)`, `crush += k * rho * |v| * 10 * DT`) into `W108` chunks, turning army movements into persistent mud corridors at `O(occupied_cells)` cost.
- **Cost & Evidence:** `derived` — `2,000` occupied `2×2 m` crowd cells updated at `6 Hz` = `200` cells/tick × `20` ns = `0.004 ms` CPU/tick (`50×` faster than `10k` per-agent foot stamps).
- **ADR-010 & Guardrails:** Deterministic cell traversal order; zero Bevy dependency; cleanly saveable in `W108`.

### W114 — Anisotropic Rut Micro-Normal, Exposed-Subsoil Albedo & Pooled-Water Roughness
- **Source Candidate:** `D03-19`
- **Critic Verdict:** `SALVAGE` (mandated 3-tap clipmap UV central-difference gradient for rut normals; dropped `dFdx`/`dFdy` screen-space derivative option to avoid `2×2` block artifacts on `u8` rut depth)
- **Provenance:** `[NEW-LITERATURE]` (Extending *RDR2* / *SnowRunner* / `E183` porosity puddles)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-bevy` (terrain PBR fragment shader)
- **Competing Group:** `None`
- **Four-Customer Fit:** Road (wet muddy shoulder ruts), Siege (churned battlefield mud), Flight (visible rutted airstrips), Sailing (wet coastal trails).
- **Mechanism:** Samples the trample clipmap (`W109`) inside the terrain shader using a 3-tap clipmap UV central-difference offset (never screen-space `dFdx`/`dFdy`, which produces `2×2` pixel block artifacts on quantized `u8` rut depth) to compute smooth rut slope gradients, perturbing surface normals into crisp V-trough wheel/boot ruts, blending grass-turf albedo toward dark exposed subsoil proportional to `plastic_rut`, and dropping roughness to `0.08` inside rut bottoms when sim surface wetness (`W110`) exceeds `0.4` (coupling directly with `E183`).
- **Cost & Evidence:** `derived` — `3` clipmap texture taps + `14` ALU ops only on pixels where `trample_mask > 0` (`~0.08 ms` on M1 Pro at `1707×960`); `0.00 ms` on untouched terrain via tile flag.
- **ADR-010 & Guardrails:** Purely deterministic render reaction to sim trample + wetness; zero extra G-buffer channels.

---

### Section 3: Tree Biomechanics, Wind Aeroelasticity & Hierarchical Sway (`W115–W121`)

### W115 — Cook-Time 3-Level Pivot-Painter Hierarchical Trunk-Branch-Twig GPU Sway
- **Source Candidate:** `D03-21`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (Unreal Pivot Painter 2.0 / CryEngine *Detail Bending* modernized for WGSL)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker` (hierarchy baking), `eng-assets`, `eng-bevy` (tree vertex shader)
- **Competing Group:** `None`
- **Four-Customer Fit:** Siege (swaying forest ambushes), Flight (wind-swept tree lines), Road (roadside avenues), Sailing (swaying coastal palms & pines).
- **Mechanism:** At cook time, `tools/cooker` walks the tree skeleton/mesh hierarchy and packs each vertex's parent pivot (trunk base → primary branch → secondary twig), branch axis, and normalized length into a compact `RG16F`/`RGBA16F` lookup table (`<= 256` pivots/species = `4 KB/species`). The vertex shader applies 3 nested Rodrigues rotations driven by `eng-env` wind + phase-lagged branch oscillators—zero CPU bone matrices or skinning uploads.
- **Cost & Evidence:** `derived` — `4 KB` LUT per tree species (`16` species = `64 KB` total VRAM); `~35` ALU ops/vertex (`< 0.15 ms` for `500k` visible tree vertices on M1 Pro); `0.00 ms` CPU.
- **ADR-010 & Guardrails:** Stateless function of `(tree_world_pos_i64, sim_time, eng_env_wind)`; identical sway across all observers; `0` ECS skinning entities.

### W116 — Shinozaki Pipe-Model Allometry for Automatic Branch Resonant Frequencies
- **Source Candidate:** `D03-22`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Forestry allometry — Shinozaki et al. 1964 pipe model; Sellier & Fourcaud 2009)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker` (offline modal extraction), `eng-foliage`
- **Competing Group:** `None`
- **Four-Customer Fit:** All four customers — eliminates per-asset hand-tuning of wind stiffness across oaks, pines, palms, and shrubs.
- **Mechanism:** In real trees, cross-sectional area is conserved across forks ($d_{\text{parent}}^2 \approx \sum d_{\text{child}}^2$) and cantilever natural frequency scales as $f_n \approx 0.16 \frac{d}{L^2}\sqrt{E/\rho}$. `tools/cooker` automatically measures each branch segment's diameter $d$ and length $L$ from the source `.glb`, computing physically staggered trunk (`0.25–0.6 Hz`), primary branch (`0.7–1.5 Hz`), and twig (`2.0–4.5 Hz`) frequencies + damping directly into the `.model.ron` / pivot LUT (`W115`).
- **Cost & Evidence:** `derived` — `0.00 ms` runtime cost (100% precomputed in `tools/cooker` in `< 20 ms` per tree `.glb`); `0 B` extra runtime memory.
- **ADR-010 & Guardrails:** Purely deterministic cook-time math validated in `.report.json`; all wood modulus defaults live in `.foliage.ron` (`W148`).

### W117 — Vogel-Exponent Canopy Streamlining & Non-Linear Gale Reconfiguration ($F_D \propto U^{2+\mathcal{V}}$)
- **Source Candidate:** `D03-23`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Plant aeroelasticity — Vogel 1989 *Journal of Experimental Botany*; Gosselin et al. 2010)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-foliage`, `eng-bevy` (tree wind shader)
- **Competing Group:** `None`
- **Four-Customer Fit:** Sailing (coastal hurricane/gale palms & pines), Flight (storm-wind tree lines), Siege (tempest battles), Road (stormy highways).
- **Mechanism:** Naive $U^2$ wind drag bends trees 90° flat in `25 m/s` gales. Real broadleaf & conifer canopies fold and streamline as wind rises, obeying Vogel's law $F_D \propto U^{2 + \mathcal{V}}$ ($\mathcal{V} \approx -0.75$, effective drag $\propto U^{1.25}$) while increasing high-frequency flutter saturation. Applying Vogel streamlining + progressive crown-cone narrowing in the vertex shader produces believable storm-bent silhouettes without clipping branches into the ground.
- **Cost & Evidence:** `derived` — `1` `pow(U, 1.25)` + `4` MADs per tree instance (`< 0.005 ms` GPU); zero memory overhead.
- **ADR-010 & Guardrails:** Driven solely by `eng-env::wind` magnitude and species Vogel exponent in `.foliage.ron`; deterministic.

### W118 — Canopy Aerodynamic Roughness ($z_0$) & Leeward Wind-Shelter Wake Coupling
- **Source Candidate:** `D03-25`
- **Critic Verdict:** `SALVAGE` (routed dynamic $z_0$/LAI shelter tile updates into mutable `M291`/`M297` layer in `eng-sim`/`eng-aero` wrapping `eng-env::Moment::wind`, keeping `eng-env::Environment` stateless)
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Micrometeorology — Raupach 1994; Belcher et al. 2003 canopy flow; extends `M289`/`M291`/`M297`)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-foliage`, `eng-sim`, `eng-aero` (couples to `M291`/`M297` wrapping `eng-env::Moment::wind`)
- **Competing Group:** `None`
- **Four-Customer Fit:** Sailing (forested island coves sheltering anchorage from crosswinds), Flight (leeward tree-line wind shear on final approach), Siege (woodland shelter reducing arrow/smoke drift), Road (crosswind shielding by hedgerows).
- **Mechanism:** Forest stand tiles publish mean canopy height $h_c$ and Leaf Area Index (LAI) into the mutable `M297` roughness tile ($z_0 \approx 0.1\,h_c$, displacement height $d_0 \approx 0.7\,h_c$) and `M291` 2.5D wind-shadow clipmap hosted in `eng-sim`/`eng-aero` (wrapping stateless `eng-env::Moment::wind` without mutating `eng-env::Environment`). When a forest burns (`W131`) or is felled (`W122`), its tile LAI drops immediately, dynamically removing leeward wind shelter.
- **Cost & Evidence:** `derived` — Updates `M297`/`M291` only on chunk load or tree-mutation event (`0.00 ms` steady-state per tick); `2 B` per `16×16 m` tile (`h_c: u8`, `lai: u8`).
- **ADR-010 & Guardrails:** Pure deterministic tile state in `eng-foliage` + `eng-sim`/`eng-aero`; preserves `eng-env::Environment` statelessness; zero Bevy dependency; reflects felled/burned clearings on save/load.

### W119 — Dual-Frequency Strouhal Leaf-Card Flutter with Distance Amplitude Clamping
- **Source Candidate:** `D03-26`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-bevy` (foliage vertex shader)
- **Competing Group:** `None`
- **Four-Customer Fit:** All four customers — gives crisp birch/aspen shimmer close up without noisy distant pixel crawling.
- **Mechanism:** Layer-3 leaf cards oscillate along their local normal at Strouhal vortex-shedding frequency $f_s = \text{St} \cdot U / d_{\text{leaf}}$ (`3–9 Hz`) modulated by per-card vertex-color phase. Above `30 m`, flutter amplitude smoothly clamps to `0` proportionally to `pixel_world_size(d)` so distant canopies keep low-frequency branch sway without temporal pixel shimmer at `1707×960`.
- **Cost & Evidence:** `derived` — `10` ALU ops in leaf vertex shader; `0 B` extra memory (uses packed `flutter_phase_u8` from `W121`); `< 0.02 ms` on M1 Pro.
- **ADR-010 & Guardrails:** Pure function of `sim_time`, `eng-env` wind speed, and observer distance; deterministic.

### W120 — Quasi-Static Blast-Wave Impulse Ring Buffer for Shockwave Foliage Recoil
- **Source Candidate:** `D03-28`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (Extending *Frostbite* / *CryEngine* GPU blast-wave foliage impulses)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-foliage` (active blast ring), `eng-bevy` (grass & tree vertex shader)
- **Competing Group:** `None`
- **Four-Customer Fit:** Siege (explosions/artillery blasts whipping nearby trees & grass), Flight (sonic boom / ordnance), Road (collisions/explosions near verges), Sailing (coastal bombardment).
- **Mechanism:** Detonations and heavy impacts push a `32 B` `BlastImpulse { origin, start_tick, radius_max, speed, strength }` into a deterministic `16`-slot ring buffer uploaded once per frame. Grass and tree shaders evaluate the expanding spherical shell $r(t) = c(t - t_0)$ with damped sinusoidal wake $\sin(k(r - r_0)) e^{-\alpha(r - r_0)}$, rippling whole forests outward from blasts with zero CPU per-tree loops.
- **Cost & Evidence:** `derived` — `16 × 32 B = 512 B` UBO; `0.00 ms` when `active_blasts == 0` (branch-uniform early-out); `~0.03 ms` during active blasts.
- **ADR-010 & Guardrails:** Purely keyed on `sim_tick` and deterministic `origin`; entries expire deterministically after `3.0 s`; saveable in `512 B`.

### W121 — 16-Byte Quantized Foliage Vertex Format with Packed Pivot & Thickness
- **Source Candidate:** `D03-29`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]` (Extends `E266` 16B verts specifically for hierarchical vegetation)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker`, `eng-assets`, `eng-bevy`
- **Competing Group:** `None`
- **Four-Customer Fit:** All four customers — directly attacks M1 Pro `200 GB/s` UMA vertex bandwidth across dense forests.
- **Mechanism:** Replaces standard `48–64 B` glTF foliage vertices with an exact `16 B` (`4 × u32`) storage-buffer struct: `pos_snorm16[3]` (`6 B`, local to species AABB with `< 0.5 mm` error), `oct_normal_snorm8[2]` (`2 B`), `uv_unorm12_packed` (`3 B`), `pivot_idx_u8` (`1 B`), `stiffness_u8` (`1 B`), `flutter_phase_u8` (`1 B`), and `ao_and_thickness` (`2 B`). Cuts tree vertex fetch bandwidth by `3×–4×` and fits 4 vertices per 64-byte Apple7 cache line.
- **Cost & Evidence:** `derived` — `2,000,000` visible forest vertices × `16 B` = `32 MB` vs `96–128 MB` standard (`3×–4×` bandwidth reduction; saves `~0.4 ms` vertex fetch at `200 GB/s`).
- **ADR-010 & Guardrails:** Cooked deterministically by `tools/cooker` with `< 1 mm` drift check in `.report.json`; zero runtime CPU cost.

---

### Section 4: Zero-Cost Dormant Forests, Destructible, Choppable & Wind-Snappable Trees (`W122–W127`)

### W122 — Zero-Cost Dormant Forest Stand with Lazy `eng-physics` Promotion (`0.00 ms` Untouched)
- **Source Candidate:** `D03-31`
- **Critic Verdict:** `SALVAGE` (replaced `y_i16` with `y_local_u16` relative to the `64×64 m` cell header's `f32 base_y` so Flight alpine terrain above `327 m` ASL never overflows)
- **Provenance:** `[PRIOR-EVOLVED]` (Evolves Round 2 `M440` directional felling to million-tree scale)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-foliage`, `eng-physics`, `eng-sim`
- **Competing Group:** `None`
- **Four-Customer Fit:** Siege (forests cleared for siege lines/timber), Road (crashable roadside trees), Flight (clipped tree tops on high mountain passes), Sailing (timber harvesting on islands).
- **Mechanism:** Untouched trees do **not** exist as ECS entities or Jolt bodies—they live as exact `16 B` deterministic records inside `64×64 m` stand cells (`pos_local_u16×2`, `y_local_u16` at `1 cm` resolution = `655.35 m` local relief relative to the cell header's `f32 base_y`, `species_u8`, `dbh_u8`, `height_u8`, `yaw_u8`, `seed_u16`, `flags_u8`, `pad`). Only when a tree receives a `Blow` (`M401`), axe notch, vehicle collision, or windthrow does `eng-foliage` mark it mutated in the sparse delta log (`W127`) and spawn a single `eng-physics` dynamic trunk body (`M440`), settling it back to a static log/stump once sleeping.
- **Cost & Evidence:** `derived` — `500,000` dormant trees × `16 B` = `8.0 MB` total; `0.00 ms` physics & ECS tick cost when untouched; promoting `1` tree = `1` Jolt capsule creation (`~0.03 ms`).
- **ADR-010 & Guardrails:** Zero Bevy in `eng-foliage`; deterministic cell/tree ID `(CellId, u16)`; supports arbitrary mountain altitudes; untouched trees cost `0 B` in save files.

### W123 — ForestGALES Critical Windthrow vs Mid-Trunk Snap Failure Model
- **Source Candidate:** `D03-32`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Forestry engineering — Gardiner et al. 2000/2008 *ForestGALES* wind-risk model)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-foliage`, `eng-env`, `eng-physics`
- **Competing Group:** `None`
- **Four-Customer Fit:** Sailing (hurricane-snapped coastal palms), Siege (storm-felled trees blocking roads), Road (wind-downed timber hazards), Flight (storm-damaged forest swathes).
- **Mechanism:** During high-wind events (`U_gust > 18 m/s`), evaluates edge-exposed stand cells using ForestGALES turning moment $M_{\text{wind}} = C_{\text{drag}} \cdot \rho U^2 h_c^2 d_{\text{crown}}$ against two competing failure resistances: stem modulus of rupture $M_{\text{stem}} = \frac{\pi}{32} \text{MOR} \cdot \text{DBH}^3$ and wetness-weakened root-plate anchorage $M_{\text{root}} = C_{\text{soil}}(\theta_w) \cdot \text{mass}_{\text{stem}}$. Deterministically triggers either mid-trunk snap or full root-plate uprooting (`W125`) via `M440`.
- **Cost & Evidence:** `derived` — Active only when `U_gust > 18 m/s` (`0.00 ms` in calm weather); checks `<= 64` windward-edge trees/tick × `25` FLOPs = `< 0.001 ms` CPU.
- **ADR-010 & Guardrails:** Pure deterministic math from `eng-env` gust + sim wetness (`W110`) + species MOR in `.foliage.ron`; promotes only failing trees.

### W124 — Wedge-Notch & Torsional Hinge-Wood Directional Felling (Advancing `M440`)
- **Source Candidate:** `D03-33`
- **Critic Verdict:** `SALVAGE` (live-repo API fix: `PhysicsApi` has no `add_torque`; applies hinge moment as a deterministic force couple via `PhysicsApi::add_force` at symmetric `ForceAt` lever points)
- **Provenance:** `[PRIOR-EVOLVED]` (Advances `M440` with physical hinge-wood mechanics)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-foliage`, `eng-physics`, `eng-sim`
- **Competing Group:** `None`
- **Four-Customer Fit:** Siege (felling trees across enemy avenues or onto fortifications), Road (clearing/creating roadblocks), Sailing (felling straight timber for repairs), Flight (clearing improvised landing strips).
- **Mechanism:** Extends `M440` by tracking a 2-parameter cut state `(notch_dir_u8, cut_depth_ratio_u8)` in the sparse delta map (`W127`). When `cut_depth > 0.70`, promotes the tree with a stump-base hinge constraint (`PointConstraint` / pin at the cut-plane hinge until `cut_depth > 0.92` or `θ > 45°`, keeping the butt anchored on the stump) plus a torsional hinge-wood restoring torque $\tau_h = k_h (1 - c/D)^2 \theta$ applied as a force couple via `PhysicsApi::add_force` (`crates/eng-physics/src/lib.rs:203-231`) at symmetric `ForceAt` points offset `±0.5 m` from the trunk CoM (zero Jolt constraints, sidestepping `oxijolt` Wall `W1`). The hinge yields plastically along `notch_dir` and snaps cleanly at $\theta > \theta_{\text{snap}}$ (interpolated `6°–35°` by fuel moisture `W130`), letting the log bounce and roll deterministically.
- **Cost & Evidence:** `derived` — `0` extra Jolt constraints (`2` `add_force` calls per active falling tree); `< 0.005 ms` CPU per active falling tree.
- **ADR-010 & Guardrails:** Fully compatible with `eng-physics/src/exact.rs:239` (`constraint_count == 0`); deterministic `DT = 1/60`; cleanly saveable.

### W125 — Root-Plate Uproot Disk & Permanent Soil-Pit/Mound Stamp Coupling
- **Source Candidate:** `D03-35`
- **Critic Verdict:** `SALVAGE` (live-repo API fix: `eng-physics::Shape` has no `Cylinder`; uses an 8-vertex octagonal `Shape::Hull` disk inside `Shape::Compound`)
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Forest geomorphology — pit-and-mound microtopography from windthrow)
- **Confidence:** `Strong Bet`
- **Target Crates:** `eng-foliage`, `eng-physics`, `eng-bevy`
- **Competing Group:** `None`
- **Four-Customer Fit:** Siege (uprooted root-plates form instant natural cover behind a shallow crater), Road (storm-uprooted trees tearing up roadside verges), Flight (visible storm scars), Sailing (coastal windthrow).
- **Mechanism:** When a tree uproots ($M_{\text{root}} < M_{\text{stem}}$ in `W123` or explosive blast), attaches an 8-vertex octagonal `Shape::Hull` root-plate disk (radius `~3.5 × DBH`, respecting `crates/eng-physics/src/lib.rs:35-61` which has no `Shape::Cylinder`) inside `Shape::Compound` on the promoted trunk body so the fallen tree stands upright at the base, and simultaneously stamps a permanent exposed-soil pit + rim mound into the trample/terrain delta layer (`W108`), stripping grass blades inside the root pit.
- **Cost & Evidence:** `derived` — `1` extra `Shape::Hull` sub-shape in promoted `Shape::Compound` body + `1` `3×3 m` trample/pit stamp (`< 0.02 ms` one-time event); `0.00 ms` steady state.
- **ADR-010 & Guardrails:** Uses existing `eng-physics` `Shape::Compound` + `Shape::Hull`; pit state persists via `W108` RON delta; deterministic.

### W126 — DBH-Tiered Vehicle-vs-Sapling Breakaway vs Mature-Trunk Impulse Gate
- **Source Candidate:** `D03-36`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-foliage`, `eng-physics`, `eng-sim`
- **Competing Group:** `None`
- **Four-Customer Fit:** Road (cars plow through bushes/saplings but stop dead on oaks), Siege (heavy wagons crush saplings while mature trees block cavalry), Flight (wingtips clip saplings), Sailing (landing craft clearing brush).
- **Mechanism:** Queries dormant tree records (`W122`) within a moving body's swept AABB. Trees with `DBH < 12 cm` (saplings/brush) bypass Jolt collision entirely—applying a small velocity-damping impulse directly to the moving body and triggering a lightweight kinematic fall/snap animation (`0` Jolt bodies spawned). Mature trunks (`DBH >= 20 cm`) promote a real `Layer::World` static capsule (or snap if impact bending torque $F_{\text{imp}} h_{\text{hit}} = \frac{m v}{\Delta t_{\text{imp}}} h_{\text{hit}}$ exceeds section fracture moment $\frac{\pi}{32}\,\text{MOR}\cdot\text{DBH}^3$ in $\text{N}\cdot\text{m}$, equivalently kinetic energy $\frac{1}{2}mv^2 > U_{\text{frac}}$ in $\text{J}$), preventing infamous "indestructible tiny bush" vehicle stops.
- **Cost & Evidence:** `derived` — `1` cell lookup per moving vehicle/tick (`~15` dormant trees checked × `8` FLOPs = `< 0.001 ms`/vehicle); `0` Jolt bodies for saplings.
- **ADR-010 & Guardrails:** Deterministic pure-Rust impulse calculation; cleanly recorded in sparse delta log (`W127`); zero Bevy in sim.

### W127 — Compact Sparse Forest Mutation Log (`BTreeMap<TreeKey, TreeDelta>`) for `ADR-010` Save/Load
- **Source Candidate:** `D03-38`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-foliage`, `eng-sim`
- **Competing Group:** `None`
- **Four-Customer Fit:** All four customers — guarantees deterministic save/load across `1,000,000+`-tree worlds with negligible file size.
- **Mechanism:** All runtime forest changes (felled, notched, uprooted, burned, sapling-crushed, branch-masked) are stored exclusively in `BTreeMap<(i32, i32, u16), TreeDelta>` (`12 B` per mutated tree: `state_u8`, `burn_u8`, `cut_u8`, `branch_mask_u8`, `pose_or_dir_u64`). Untouched trees are omitted completely and regenerated deterministically from terrain + seed on load, while mutated trees overlay identically before the first physics tick.
- **Cost & Evidence:** `derived` — `0 B` for `1,000,000` untouched trees; `2,000` felled/burned trees after a major battle/wildfire × `12 B` = `24 KB` binary (`~65 KB` RON); `< 0.5 ms` save/load.
- **ADR-010 & Guardrails:** Strict `BTreeMap` canonical ordering for bit-identical FNV-1a checksums; text-only RON save compatibility (`AGENTS.md` Rule 4).

---

### Section 5: Wildfire, Burnable Forests, Fuel-Bed Ecology & Charred Snags (`W128–W133`)

### W128 — Rothermel Surface Spread & Byram Fireline Intensity Coupling (`M458` Evolution)
- **Source Candidate:** `D03-41`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Wildfire physics — Rothermel 1972 USDA INT-115; Byram 1959 fireline intensity)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-foliage`, `eng-sim` (extends `M458` bitboard fire CA), `eng-env`
- **Competing Group:** `None`
- **Four-Customer Fit:** Siege (burning wheatfields & brush barriers with realistic uphill/downwind speed), Flight (visible advancing firelines & flame-height scaling), Road (roadside brushfires halted by asphalt fuel breaks), Sailing (island brushfires).
- **Mechanism:** Feeds per-biome fuel-bed parameters from `.foliage.ron` (fuel load $w_0$, surface-area-to-volume $\sigma$, heat content $h$), terrain slope $\tan\phi$, and `eng-env` midflame wind $U_{\text{mf}}$ into `M458`'s bitboard fire CA transition rate: $R = R_0 (1 + \phi_w + \phi_s)$, outputting Byram fireline intensity $I = h w_0 R$ and flame length $L_f = 0.0775\,I^{0.46}$ directly to fire VFX and thermal queries.
- **Cost & Evidence:** `derived` — Evaluated only on active burning frontier cells in `M458` (`<= 512` frontier cells/tick × `20` FLOPs = `10k` FLOPs ≈ `0.002 ms` CPU); `0.00 ms` when no fire is active.
- **ADR-010 & Guardrails:** Deterministic `libm` math; pure bitboard + scalar fuel state in `eng-sim`; zero Bevy dependency.

### W129 — Van Wagner Crown-Fire Initiation & Ladder-Fuel Bridging Criterion
- **Source Candidate:** `D03-42`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Wildfire ecology — Van Wagner 1977 *Canadian Journal of Forest Research*)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-foliage`, `eng-sim`
- **Competing Group:** `None`
- **Four-Customer Fit:** Siege (low grass fires pass under tall pines unless brush/oil raises intensity), Flight (dramatic transition from surface smoke to towering crown torches), Road (hedgerow ladder fuels igniting avenues), Sailing (dry coastal pine torches).
- **Mechanism:** Prevents unrealistic instant ignition of tall trees from small campfires. A dormant tree transitions from `Scorched` to active `CrownTorch` only when local surface Byram intensity $I$ (`W128`) exceeds Van Wagner's critical threshold $I_0 = \left(0.01 \cdot h_{\text{cb}} \cdot (460 + 25.9 \cdot \text{FMC})\right)^{1.5}$, where $h_{\text{cb}}$ is crown base height (reduced if understory brush "ladder fuel" is present) and $\text{FMC}$ is foliar moisture content.
- **Cost & Evidence:** `derived` — Checked only for trees inside active `M458` frontier cells (`<= 64` trees/tick × `10` FLOPs = `< 0.0005 ms` CPU); `0.00 ms` without fire.
- **ADR-010 & Guardrails:** Deterministic from `W128` intensity + species `h_cb` in `.foliage.ron`; state stored in `W127` `TreeDelta`.

### W130 — Closed-Form Nelson/Fosberg Timelag Fuel Moisture (`1h` Grass, `10h` Brush, `100h` Logs)
- **Source Candidate:** `D03-43`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Fire-danger meteorology — Fosberg 1970 / Nelson 2000 NFDRS timelag moisture)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-foliage`, `eng-env`
- **Competing Group:** `None`
- **Four-Customer Fit:** All four customers — makes rainstorms naturally extinguish grass fires rapidly (`1h` lag) while damp fallen logs stay wet for hours (`100h` lag) and summer droughts create explosive fuel beds.
- **Mechanism:** Tracks 3 equilibrium fuel-moisture scalars `(m_1h, m_10h, m_100h)` per climate zone updated via exact exponential relaxation toward `eng-env` equilibrium moisture content $E(\text{RH}, T)$ with time constants $\tau \in \{1\text{ h}, 10\text{ h}, 100\text{ h}\}$ plus rainfall wetting boost. Drives `W128` fire spread, `W124` moisture-dependent hinge fracture ductility, and drought grass curing.
- **Cost & Evidence:** `derived` — `3` scalar exponentials per climate zone per second = `< 0.0001 ms` CPU; `12 B` save state per zone.
- **ADR-010 & Guardrails:** Purely deterministic `libm::expf` from `eng-env` weather + `sim_tick`; cleanly serialized to RON.

### W131 — Single-Byte 4-Stage Tree Burn Progression (`Intact → Scorched → Torch → Charred Snag`)
- **Source Candidate:** `D03-44`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[PRIOR-EVOLVED]` (Evolves `M458` fire CA into continuous visual/structural tree burning)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-foliage`, `eng-bevy`
- **Competing Group:** `None`
- **Four-Customer Fit:** Siege (burning siege forests leaving blackened cover), Flight (visible burn-scar gradients from air), Road (scorched roadside trees), Sailing (charred island hills).
- **Mechanism:** Packs per-tree burn progress into a single `burn_u8` (`0 = intact`, `1..85 = scorched browning`, `86..190 = active ember-edge defoliation`, `191..255 = blackened leafless charred snag`) inside `W127`. The tree shader reads `burn_u8` to smoothly brown needles/leaves, shrink burning leaf cards to `0` (`W133`), darken bark albedo to charcoal (`0.03`), and boost roughness without swapping meshes or spawning per-tree entities.
- **Cost & Evidence:** `derived` — `1 B` per burning/burned tree (`0 B` untouched); `~12` ALU ops in tree shader (`< 0.02 ms` GPU); zero draw-call increase.
- **ADR-010 & Guardrails:** Deterministic fixed-step increment while cell burns; cleanly saveable in `W127` RON log.

### W132 — GPU Char-Front & Ash-Bed Ground Splatting with Automatic Grass Suppression
- **Source Candidate:** `D03-45`
- **Critic Verdict:** `SALVAGE` (committed unconditionally to dedicated `R8` burn/char clipmap ring since `W109`'s `RGBA8` channels are full)
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-foliage`, `eng-bevy`
- **Competing Group:** `None`
- **Four-Customer Fit:** Siege (blackened burned fields & glowing ash borders), Flight (clear aerial wildfire perimeter scars), Road (burned highway medians), Sailing (charred island slopes).
- **Mechanism:** Uploads `M458`'s active + extinguished burn bits into a dedicated `512×512` toroidal `R8` burn/char clipmap ring paired with `W109` (keeping `W109`'s `RGBA8` channels free for trample `dir`/`crush`/`rut`/`age`). The grass compute generator immediately suppresses blade emission (`height = 0` or blackened short stubble) on burned cells—**reducing** grass GPU cost as fire spreads—while the terrain shader blends blackened ash + cooling glowing-coal noise along the active burn edge.
- **Cost & Evidence:** `derived` — `512² × 1 B = 256 KB` VRAM per observer; cuts grass vertex load in burned zones (`net negative` GPU cost).
- **ADR-010 & Guardrails:** Derived purely from deterministic `M458` sim bitboard; multi-observer safe; `0.00 ms` when no fire/burn chunks exist.

### W133 — Vertex-Shrinking Incandescent Ember-Edge Leaf Burn Shader (Zero TBDR Overdraw Spike)
- **Source Candidate:** `D03-49`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (Blackbody thermal ramp + vertex-collapse defoliation avoiding alpha-blended fire cards)
- **Confidence:** `Strong Bet`
- **Target Crates:** `eng-bevy` (foliage shader)
- **Competing Group:** `None`
- **Four-Customer Fit:** Siege (burning hedges & tree crowns), Road (burning verges), Flight (glowing night-time crown-fire canopy), Sailing (burning tropical brush).
- **Mechanism:** Instead of spawning expensive alpha-blended flame quads on every burning leaf, the foliage vertex shader collapses leaf-card vertices toward their twig pivot as `burn_t` (`W131`) advances past each card's deterministic hash threshold, while the fragment shader paints a narrow `1200–1600 K` blackbody orange-white emissive rim right ahead of the shrinking frontier. Zero extra draw calls and **shrinking** fragment overdraw as leaves burn away.
- **Cost & Evidence:** `derived` — `8` extra ALU ops in leaf shader when `burn_u8 > 0`; `0` extra draw calls; fragment load *decreases* by `~60%` as canopy defoliates.
- **ADR-010 & Guardrails:** Purely deterministic from `burn_u8` + vertex `flutter_phase_u8`; Naga `30.0.2` WGSL→MSL compliant.

---

### Section 6: Distant Forest Impostors, Canopy Shading, SSS & TBDR Efficiency (`W134–W142`)

### W134 — Tight-Hull Wind-Phase-Warped Hemi-Octahedral Tree Impostors with Depth-Parallax Self-Shadowing
- **Source Candidate:** `D03-51`
- **Critic Verdict:** `SALVAGE` (trimmed impostor sprites to tight `6`-vertex convex hulls via `W137` to cut Apple7 TBDR `discard` overdraw; relabeled `0.45 ms` to `guess` with 1-day M1 Pro overdraw test vs `W135`)
- **Provenance:** `[PRIOR-EVOLVED]` (Evolves Round 1 `E281`/`E282` parallax & hemi-octahedral impostors for living forests)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker` (atlas baker), `eng-bevy` (impostor shader)
- **Competing Group:** `CG-D03-B: Distant Forest Impostors & Canopy LOD`
- **Four-Customer Fit:** Siege (distant forest ridges), Road (tree-lined horizons), Sailing (forested islands from `200 m – 3 km`), Flight (mid-distance forest transitions).
- **Mechanism:** Extends `E282` hemi-octahedral impostors (`8×8` upper-hemisphere views packed into `1024²` ASTC `6×6` albedo/alpha + normal/depth atlases) with three living-forest/TBDR upgrades: (1) each impostor sprite is trimmed to a tight `6`-vertex convex hull (`W137`) to cut Apple7 TBDR `discard` HSR breaks; (2) UV shear warp proportional to `height_v^2 * eng_env_wind` so distant impostor forests sway in sync with near 3D trees; (3) single-step raymarch in the baked depth channel along the sun vector for crisp internal crown self-shadowing across all times of day.
- **Cost & Evidence:** `guess` — `1024²` ASTC `6×6` albedo + normal/depth = `0.9 MB` VRAM per species (`derived`); `50,000` visible tight-hull impostors (`200k` tris) estimated at `~0.45 ms` on M1 Pro (`guess`) — **1-day falsification test:** measure masked fragment overdraw and GPU ms of `50,000` tight-hull `W134` impostors at `1707×960` on M1 Pro against `W135` opaque stand shells.
- **ADR-010 & Guardrails:** Multi-observer safe (octahedral view vector computed per observer camera); deterministic wind phase; `0.00 ms` CPU.

### W135 — Multi-Tree Stand Cluster Canopy Shells (`16–64` Trees Merged beyond `400 m`)
- **Source Candidate:** `D03-52`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (Bruneton & Neyret, *EGSR* 2012 *Real-time Realistic Rendering and Lighting of Forests*; modern flight-sim stand shells)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker`, `eng-foliage`, `eng-bevy`
- **Competing Group:** `CG-D03-B: Distant Forest Impostors & Canopy LOD`
- **Four-Customer Fit:** Flight (`50 km` forested mountain ranges at `60 fps`), Sailing (distant forested archipelagos), Siege (panoramic valley overlooks), Road (mountain highway vistas).
- **Mechanism:** Rendering `200,000` individual tree impostors in Flight views still burns vertex & overdraw budget. Beyond `400 m`, replaces individual trees in each `64×64 m` stand cell with a single low-poly extruded canopy shell (`~64` opaque triangles conforming to the cell's top-down crown heightfield) shaded with a parallax-mapped canopy albedo/normal/AO + sun transmittance LUT. Cuts `200,000` trees into `< 400` opaque shells with **zero alpha-test**.
- **Cost & Evidence:** `derived` — `400` visible `64×64 m` forest cells (`1.6 km²` forest) × `64` opaque tris = `25,600` tris (`< 0.12 ms` on M1 Pro, `100%` TBDR HSR, `1` indirect draw call).
- **ADR-010 & Guardrails:** Reflects felled/burned clearings by updating the cell's `8×8` height-mask byte on mutation (`W127`); deterministic; `0.00 ms` over ocean/plains.

### W136 — Tight-Hull Silhouette-Preserving Billboard-Cloud Mid-LOD (`80–350 m`)
- **Source Candidate:** `D03-53`
- **Critic Verdict:** `SALVAGE` (TBDR honesty fix: `30,000` masked cards are fragment-overdraw-bound on Apple7 TBDR; relabeled `0.35 ms` to `guess` with 1-day M1 Pro benchmark vs `W134`)
- **Provenance:** `[NEW-LITERATURE]` (Décoret et al. *Billboard Clouds*; 2021 tight-convex-hull foliage LOD packing)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker`, `eng-assets`, `eng-bevy`
- **Competing Group:** `CG-D03-B: Distant Forest Impostors & Canopy LOD`
- **Four-Customer Fit:** Siege (mid-range treeline combat), Road (approaching woods at `120 km/h`), Sailing (approaching island coves), Flight (low-altitude approach).
- **Mechanism:** Bridges full 3D branch meshes (`< 80 m`) and distant impostors (`> 350 m`) with `8–12` optimally oriented tight-trimmed convex cards (`tools/cooker` greedy silhouette coverage optimizer) baked into a single ASTC `6×6` atlas preserving `>= 93%` multi-angle silhouette fidelity with `12×` fewer triangles than LOD0 and `2.5×` less alpha waste than axis-aligned cross-cards.
- **Cost & Evidence:** `guess` — `0.25 MB` ASTC `6×6` atlas/species and `10` convex cards (`~40` tris/tree) × `3,000` mid-range trees = `120k` tris (`derived`), but `30,000` masked cards are fragment-overdraw-bound on Apple7 TBDR (`~0.35 ms` is a `guess`) — **1-day falsification test:** benchmark `3,000` mid-range `W136` billboard-cloud trees vs `W134` tight-hull octahedral impostors on M1 Pro at `1707×960` and measure fragment overdraw time.
- **ADR-010 & Guardrails:** Cooked deterministically in `tools/cooker` with SSIM silhouette check in `.report.json`; shares wind pivot `W115`.

### W137 — Cook-Time Tight Convex-Hull Leaf-Card Trimming (`2.4×` TBDR Overdraw Cut)
- **Source Candidate:** `D03-55`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (Humus / SIGGRAPH 2016 *Optimal Convex Polygons for Foliage*; Apple Silicon TBDR alpha-test guidelines)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker` (geometry pass in `cook.mjs`)
- **Competing Group:** `None`
- **Four-Customer Fit:** All four customers — directly eliminates TBDR fragment overdraw spikes in close-up canopies and bushes.
- **Mechanism:** Standard 4-vertex rectangular leaf cards have `45–65%` transparent pixels that execute `discard` and break Apple7 TBDR HSR. `tools/cooker` automatically computes the minimum-area `6`- or `7`-vertex enclosing convex polygon around each leaf atlas cutout's opaque alpha contour, trading `+2` triangles per card to eliminate `55–70%` of wasted transparent pixels.
- **Cost & Evidence:** `measured` / `derived` — Published Humus/GDC benchmarks (`measured`) show `2.1×–2.8×` reduction in masked fragment invocations for `6–8` vert hulls; on M1 Pro (`1707×960`), cuts close-up forest fragment time from `~2.4 ms` to `~1.0 ms` (`derived` from `2.4×` pixel reduction).
- **ADR-010 & Guardrails:** Fully automatic in `tools/cooker` with triangle/pixel budget report in `.report.json`; zero runtime CPU cost.

### W138 — Two-Lobe Foliar Subsurface Scattering (Backlit Henyey-Greenstein + Crown Thickness)
- **Source Candidate:** `D03-56`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (Barré-Brisebois & Bouchard, GDC 2011; Habel et al. foliar translucency)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker` (thickness bake), `eng-bevy` (foliage PBR shader)
- **Competing Group:** `None`
- **Four-Customer Fit:** All four customers — stops backlit leaves and grass from looking like opaque dark plastic (`@saaf1` visual quality bar).
- **Mechanism:** Computes single-pass backlit transmission $T = \text{albedo}_{\text{trans}} \cdot \exp(-\tau \cdot \sigma_t) \cdot \left(0.35 + 0.65 \cdot \max(0, -\mathbf{V}\cdot(\mathbf{L} + 0.35\mathbf{N}))^3\right)$ using the `4-bit` crown thickness $\tau$ already packed into `W121`'s `16 B` vertex. Gives warm emerald-gold rim glow through sunlit canopies and grass tips with zero extra render passes or G-buffer bytes.
- **Cost & Evidence:** `derived` — `8` ALU ops in foliage fragment shader (`< 0.03 ms` at `1707×960` on M1 Pro); `0 B` extra VRAM.
- **ADR-010 & Guardrails:** Stateless PBR math driven by `eng-env` sun vector; deterministic across headless `llvmpipe` and M1 Pro.

### W139 — LiDAR-Informed Canopy Clumping Index ($\Omega$) & Spherical-Shell Crown AO Baking
- **Source Candidate:** `D03-57`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Forest remote sensing — Nilson 1971 / Chen et al. LiDAR clumping index & crown radiative transfer)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker` (offline radiative transfer bake), `eng-bevy`
- **Competing Group:** `None`
- **Four-Customer Fit:** All four customers — gives forests deep volumetric self-shading without noisy screen-space AO halos.
- **Mechanism:** At cook time, `tools/cooker` casts `64` upper-hemisphere rays per leaf vertex through the tree's own canopy attenuated by species clumping index $\Omega \in [0.45, 0.90]$, baking both `crown_ao` (into `W121`) and a smoothed spherical-shell proxy normal blended `65%` with the flat leaf-card normal. Eliminates flat "confetti card" lighting and unifies crown shading from `5 m` to `500 m`.
- **Cost & Evidence:** `derived` — `0.00 ms` runtime cost (baked offline in `tools/cooker` in `< 150 ms`/species); `0 B` extra runtime memory.
- **ADR-010 & Guardrails:** Deterministic Fibonacci-hemisphere ray set in `tools/cooker`; zero runtime CPU/GPU overhead.

### W140 — Shadow-Cascade Foliage Proxy Splitting (Full CSM0, Opaque Proxy Hull CSM1–2, Height-Mask CSM3)
- **Source Candidate:** `D03-58`
- **Critic Verdict:** `SALVAGE` (kept `~25×` CSM1–3 triangle cut as `derived`; relabeled `~4.5 ms → < 0.9 ms` M1 Pro timing to `guess` with 1-day `xtask shot` shadow-pass falsification test against Job 101's `10.5 ms` baseline)
- **Provenance:** `[NEW-ARCHITECTURE]` (Directly targets Job 101's `10.5 ms` shadow bottleneck on M1 Pro)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker` (proxy hull gen), `eng-bevy` (shadow caster pipeline)
- **Competing Group:** `None`
- **Four-Customer Fit:** All four customers — makes dense forests fit inside M1 Pro's `16.67 ms` budget alongside shadows.
- **Mechanism:** Alpha-tested leaf cards rendered into 4 shadow cascades are the #1 GPU killer on M1 Pro (Job 101 shadows already cost `10.5 ms`). Splits foliage shadow casting by cascade: CSM0 (`0–25 m`) uses tight-hull cards (`W137`); CSM1–2 (`25–150 m`) swaps to a **100% opaque** `32`-triangle low-poly crown hull per tree (zero `discard`, full HSR); CSM3 (`> 150 m`) skips tree geometry entirely and evaluates an analytical sun-ray step against the `64×64 m` stand height grid.
- **Cost & Evidence:** `derived` / `guess` — `derived`: cuts CSM1–3 foliage shadow triangles by `~25×` and eliminates `100%` of shadow-pass `discard` beyond `25 m`; `guess`: reduces dense-forest shadow cost from `~4.5 ms` to `< 0.9 ms` on M1 Pro — **1-day falsification test:** run a dense-forest `xtask shot` shadow-pass benchmark on M1 Pro against Job 101's `10.5 ms` baseline and verify `< 0.9 ms` foliage shadow overhead.
- **ADR-010 & Guardrails:** Deterministic cascade split per observer; opaque proxy hulls generated offline in `tools/cooker`; `0.00 ms` when sun below horizon.

### W141 — Dither-Free Coverage-Scaling LOD Hysteresis (Preserving TBDR Early-Z)
- **Source Candidate:** `D03-59`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]` (Avoids `discard` stipple cross-fades that defeat Apple7 HSR; distinct from `E276` hashed alpha)
- **Confidence:** `Strong Bet`
- **Target Crates:** `eng-bevy` (foliage LOD shader + compute culler)
- **Competing Group:** `None`
- **Four-Customer Fit:** Road (smooth approach at highway speed), Flight (continuous climb/descent over woods), Siege (zooming tactical camera), Sailing (approaching islands).
- **Mechanism:** Traditional screen-door `discard` LOD cross-fades force every transitioning tree into non-HSR alpha-test mode for seconds. Instead, transitions between LOD0→LOD1→Impostor by smoothly scaling outgoing twig/leaf cards toward their branch pivot over a `12%` distance hysteresis band while incoming LOD cards scale up in unison, keeping `100%` of opaque trunks/branches on the fast HSR path.
- **Cost & Evidence:** `derived` — `4` ALU ops in vertex shader (`< 0.01 ms`); preserves `~15–25%` TBDR HSR efficiency during dense forest flyovers vs stipple-dithered LODs.
- **ADR-010 & Guardrails:** Pure function of observer distance; zero temporal buffer dependency; deterministic in `xtask shot`.

### W142 — Wind-Drifted Dual-Layer Worley Dappled Canopy Light Cookies
- **Source Candidate:** `D03-60`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (Real-time canopy caustics / dappled forest-floor projection)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-bevy` (directional light / terrain & actor fragment shader)
- **Competing Group:** `None`
- **Four-Customer Fit:** Siege (atmospheric forest-floor ambushes), Road (dappled sunlight across forest highways), Sailing (palm-frond shadows on white sand), Flight (low tree-top light play).
- **Mechanism:** Even with `W140` opaque shadow proxies in CSM1–2, forest floors need lively dappled sunlight. Projects a cheap world-space dual-layer procedural Worley/Voronoi mask along the sun vector onto terrain and dynamic objects wherever canopy coverage `LAI > 0.2`, scrolling the two layers at slightly different `eng-env` wind velocities to mimic overlapping swaying branches—giving `4K`-looking leaf shadows at `1/10th` shadow-map resolution.
- **Cost & Evidence:** `derived` — `2` pre-baked `128²` tileable `R8` noise taps (`16 KB` VRAM) + `6` ALU ops only on canopy-covered pixels (`< 0.05 ms` on M1 Pro); `0.00 ms` in open sun.
- **ADR-010 & Guardrails:** Deterministic from `(world_pos, sun_dir, sim_time, eng_env_wind)`; zero extra shadow maps.

---

### Section 7: Forest Ecology, Biome Placement, Foliage Audio & Four-Customer Integration (`W143–W150`)

### W143 — Yoda Self-Thinning Power Law & Shade-Tolerance Competition Stand Generator
- **Source Candidate:** `D03-61`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Forest ecology — Yoda et al. 1963 $-3/2$ self-thinning law; Deussen et al. 1998 ecological placement)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-foliage` (pure Rust deterministic cell generator)
- **Competing Group:** `None`
- **Four-Customer Fit:** All four customers — eliminates artificial "uniform orchard" procedural forests, creating realistic old-growth canopy gaps, sapling thickets, and mossy clearings.
- **Mechanism:** Populates each `64×64 m` cell deterministically from `(cell_id, world_seed)` via a 3-pass hierarchical Poisson-disk competition: Pass 1 places dominant canopy trees sized by drainage (`level.bin` from PR #153) & soil depth; Pass 2 suppresses overlapping competitors via Yoda's stem-density-to-biomass law ($N \propto \text{DBH}^{-1.6}$); Pass 3 fills sunlit canopy gaps with shade-intolerant saplings & shrubs while restricting understory beneath dense crowns to ferns/moss.
- **Cost & Evidence:** `derived` — Generates one `64×64 m` cell (`~60` trees) in `< 0.15 ms` on 1 M1 P-core (amortized on chunk stream-in, `0.00 ms` steady state).
- **ADR-010 & Guardrails:** 100% deterministic from cell coords + terrain height/drainage + seed; zero Bevy dependency; zero save bloat (`W127`).

### W144 — Biogeographic Alpine Tree-Line, Salt-Spray Coast & Riparian Ecotone Rules
- **Source Candidate:** `D03-62`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Biogeography / plant ecology — Körner 2012 alpine tree-line isotherm; coastal halophyte zonation)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-foliage`, `eng-env`, `eng-ocean` (shore distance)
- **Competing Group:** `None`
- **Four-Customer Fit:** Sailing (salt-tolerant coastal palms/pines transitioning to inland jungle/woods), Flight (realistic alpine tree-lines on mountain peaks), Siege (riverbank willow/reed ecotones), Road (elevation-driven biome transitions along mountain passes).
- **Mechanism:** Evaluates continuous ecological niche weights per cell from 4 already-available signals: mean temperature (`eng-env`, lapsed by altitude at `-6.5 °C/km` in `crates/eng-env/src/lib.rs:219` to form natural alpine krummholz tree-lines), distance to saltwater shore (`eng-ocean` / coastal SDF for salt-spray zonation), slope (cliff rock exclusion from PR #153), and drainage wetness (`level.bin` for riparian reeds/willows). Zero hand-painted biome masks required.
- **Cost & Evidence:** `derived` — `12` FLOPs per candidate plant at cell generation (`0.00 ms` steady state); `0 B` extra runtime memory.
- **ADR-010 & Guardrails:** Driven by validated `.foliage.ron` niche curves (`AGENTS.md` Rule 4); deterministic across rebases and seeds.

### W145 — Road-Verge, Hedgerow & Fortification Clearing SDF Masking
- **Source Candidate:** `D03-63`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-foliage` (pure Rust SDF exclusion/boost mask)
- **Competing Group:** `None`
- **Four-Customer Fit:** Road (zero trees poking through asphalt + dense roadside verges & hedgerows), Siege (cleared glacis fields of fire around walls + ambush hedgerows), Flight (cleared runways/airstrips), Sailing (cleared harbor wharves).
- **Mechanism:** Accepts generic spatial exclusion/corridor polylines (`CorridorMask { centerline, clear_radius, verge_radius, hedgerow_weight }`)—with zero game-specific names—into `W143` cell generation. Inside `clear_radius`, tree & grass density is `0`; in `[clear_radius, verge_radius]`, grass height drops and tall verge weeds/hedgerow shrubs receive a `2×` placement boost, automatically dressing roads and clearings without manual painting.
- **Cost & Evidence:** `derived` — Evaluated once per `64×64 m` cell on load against local corridor list (`<= 8` segments/cell ≈ `0.02 ms` load time; `0.00 ms` runtime).
- **ADR-010 & Guardrails:** Generic `CorridorMask` API (no "road"/"castle" words in `crates/`); deterministic; text-driven from scene `.ron`.

### W146 — Pure-Rust Foliage Optical Transmittance & Ambush Cover Query (`eng-foliage`)
- **Source Candidate:** `D03-64`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-foliage`, `eng-sim`
- **Competing Group:** `None`
- **Four-Customer Fit:** Siege (troop concealment in tall wheat/brush & forest ambush LOS), Flight (air-to-ground canopy concealment), Road (hedgerow sightline blocking for AI traffic), Sailing (island jungle scouting).
- **Mechanism:** Exposes `transmittance(from: DVec3, to: DVec3, sim_tick: u64) -> f32` and `cover_at(pos: DVec3, sim_tick: u64) -> f32` directly in `eng-foliage` by stepping a 3D DDA ray through `64×64 m` stand crown-volumes + `W108` trample height + `W131` burn defoliation via Beer-Lambert attenuation $T = \exp(-\sum \text{LAI}_i \cdot \Delta s)$. AI/sensors immediately lose cover when wheat is trampled flat or trees burn leafless—zero Jolt leaf colliders needed.
- **Cost & Evidence:** `derived` — `100 m` ray crosses `~3` stand cells (`~15` crown ellipsoids checked) = `~200` FLOPs (`< 0.001 ms` per LOS query); `0.00 ms` when unqueried.
- **ADR-010 & Guardrails:** Pure deterministic `f64` math in `eng-foliage`; zero Bevy dependency; reflects live trample & wildfire state identically on save/load.

### W147 — Species-Parameterized Aeroacoustic Canopy Soughing & Leaf Rustle (`eng-audio` Coupling)
- **Source Candidate:** `D03-65`
- **Critic Verdict:** `SALVAGE` (live-repo API fix: `crates/eng-audio/src/weather.rs:42,58-63` has only one wind filter pair clamped at `2500 Hz`; adds a dedicated `foliage_gain` + `foliage_hz` bandpass pair to `Mood`/`Ear`/`Endless` with `0` extra mixer voices)
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Aeroacoustics / bioacoustics — Curle dipole noise; pine needle Aeolian whistling vs broadleaf rustle spectra)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-foliage`, `eng-audio` (extends `weather.rs` `Mood`/`Ear`/`Endless`), `eng-env`
- **Competing Group:** `None`
- **Four-Customer Fit:** Siege (creaking stormy woods), Sailing (unmistakable rustling coastal palms & whistling pines), Road (wind-swept avenues), Flight (low-altitude canopy whoosh).
- **Mechanism:** Aggregates nearby canopy LAI (`32 m` radius around each `eng-audio` listener) weighted by species acoustic class (`needle_whistle` vs `broadleaf_rustle` vs `tall_grass_hiss`) from `.foliage.ron`. Because `crates/eng-audio/src/weather.rs:42,58-63` currently exposes only a single wind filter pair clamped at `2500 Hz`, extends `eng-audio::weather::{Mood, Ear, Endless}` with a dedicated `foliage_gain` + `foliage_hz` bandpass pair (2 extra 1-pole `LowPass` states per ear) driven by $U^{2.5}$ gain scaling and species centroids (`1.2 kHz` pine whistle, `3.5 kHz` broadleaf rustle), silencing automatically when a forest burns or is felled.
- **Cost & Evidence:** `derived` — `1` `32 m` cell sum per listener at `10 Hz` (`< 0.002 ms` CPU); `2` extra 1-pole `LowPass` filters per ear inside `Endless` (`0` extra mixer voices, `0` WAV assets).
- **ADR-010 & Guardrails:** Multi-listener safe (`eng-audio` per-listener query); deterministic `Player::record` headless WAV output; `ADR-011` compliant.

### W148 — Validated Text-Only `*.foliage.ron` Species & Biome Schema (`xtask check` Gated)
- **Source Candidate:** `D03-68`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]` (Enforces `AGENTS.md` Rule 4 text-only state & Rule 3 zero game words)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-foliage`, `eng-assets`, `tools/cooker`, `xtask`
- **Competing Group:** `None`
- **Four-Customer Fit:** All four customers — lets Siege, Flight, Road, and Sailing author completely distinct ecosystems purely in text files without touching engine Rust code.
- **Mechanism:** Defines a strict `serde`-validated `FoliageSpec` (`.foliage.ron`) schema covering allometry (`dbh_range`, `height_range`, `vogel_exp`, `mor_mpa`), biome niches (`temp_c`, `slope_max`, `salt_tol`, `drainage`), fuel loads (`fuel_1h`, `crown_base_m`), trample recovery (`tau_s`), and acoustic class. `xtask check` validates every `.foliage.ron` against bounds, missing cooked `.model.ron` refs, and forbidden game-specific terms.
- **Cost & Evidence:** `derived` — Parsed once at load (`< 0.2 ms` for `50` species); `0.00 ms` runtime overhead; `xtask check` validation `< 50 ms`.
- **ADR-010 & Guardrails:** Strict `AGENTS.md` Rule 3 & Rule 4 compliance; zero hardcoded species in `crates/`.

### W149 — Headless Foliage Overdraw, Blade-Count & Forest-Delta Telemetry Gate (`xtask shot`)
- **Source Candidate:** `D03-69`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]` (Extends `xtask shot` / `eng-shot` JSON metrics & `AGENTS.md` Rule 5/6)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-foliage`, `eng-bevy`, `xtask`
- **Competing Group:** `None`
- **Four-Customer Fit:** All four customers — gives CI and agents hard numerical proof of foliage efficiency and TBDR overdraw health on headless Lavapipe.
- **Mechanism:** Instruments `eng-shot` scenarios to emit a structured `foliage` block in the shot JSON: `grass_blades_drawn`, `tree_instances_lod0_1_2`, `impostor_draw_calls`, `discard_pixel_ratio` (via optional debug counter pass), `trample_chunks_active`, `promoted_tree_bodies`, and `burned_trees`. `xtask compare` flags regressions (`> 10%` overdraw spike or non-zero untouched idle cost) automatically before merge.
- **Cost & Evidence:** `derived` — `0.00 ms` in normal builds (compiled/enabled only in `eng-shot` instrumentation mode); `< 1%` overhead in CI shots.
- **ADR-010 & Guardrails:** Deterministic counters across headless runs; enforces `AGENTS.md` Rule 5 ("Show evidence") & Rule 6 ("Never weaken a check").

### W150 — Unified Hierarchical GPU Foliage Scene-Graph (Grass + Brush + Trees + Impostors in `<= 8` Indirect Calls)
- **Source Candidate:** `D03-70`
- **Critic Verdict:** `SALVAGE` (portability fix: submits `<= 8` standard `draw_indexed_indirect` calls supported unconditionally on Metal 3 & Lavapipe instead of gating on `Features::MULTI_DRAW_INDIRECT`)
- **Provenance:** `[NEW-ARCHITECTURE]` (Inspired by GPU-driven foliage pipelines in *Horizon Forbidden West* / *UE5* adapted for `wgpu 30.0.2` + Apple7 TBDR)
- **Confidence:** `Big Swing (Experimental)`
- **Target Crates:** `eng-foliage`, `eng-bevy`
- **Competing Group:** `None`
- **Four-Customer Fit:** All four customers — eliminates CPU entity/draw-call scaling limits when rendering simultaneous meadows, hedgerows, dense forests, and distant mountain tree-lines.
- **Mechanism:** Replaces separate Bevy ECS render paths for grass, shrubs, near trees, billboard clouds, and stand impostors with a single GPU-driven `FoliageCell` buffer (`64×64 m` cells streamed as `16 B` records + sparse `TreeDelta` patch buffer). One compute cull pass (frustum + Hi-Z + distance/altitude LOD + burn/trample mask) compacts all visible vegetation into `<= 8` standard `draw_indexed_indirect` buckets (`opaque_blades`, `opaque_trunks`, `tight_leaf_cards`, `mid_clouds`, `oct_impostors`, `stand_shells`), avoiding `Features::MULTI_DRAW_INDIRECT` feature gates and fallback paths while keeping foliage CPU render-submission time `< 0.1 ms` at any world scale.
- **Cost & Evidence:** `guess` — Expected `< 0.1 ms` CPU submission and `1.8–2.8 ms` total GPU for a full dense forest + meadow scene at `1707×960` on M1 Pro; **1-day falsification test:** prototype a 4-bucket `draw_indexed_indirect` compute culler in `wgpu 30.0.2` (on both M1 Pro Metal 3 and Lavapipe CI) with `50k` trees + `150k` blades and verify frame time + `xtask shot --shift` stability.
- **ADR-010 & Guardrails:** Multi-observer safe (per-observer indirect arg buffer); deterministic GPU compaction from `eng-foliage` sim truth; `0.00 ms` when no vegetation cells loaded; unconditionally portable across WebGPU, Metal 3, and Lavapipe.
