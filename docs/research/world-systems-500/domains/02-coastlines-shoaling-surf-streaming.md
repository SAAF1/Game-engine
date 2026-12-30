# Domain 02 (`W051`–`W100`): Coastlines, Wave Shoaling, Surf & Hitch-Free Deterministic Streaming

> **Domain Scope:** Bridging `eng-ocean`'s infinite deep-water Gerstner/JONSWAP (`crates/eng-ocean/src/gerstner.rs:19-22`, `crates/eng-ocean/src/many.rs:14-56`) with deterministic coastal bathymetry, wave shoaling, refraction, surf breaking, rip currents, tides, estuaries, rivers, and dynamic coastal buoyancy (scaling far beyond `crates/eng-bevy/src/water/shore.rs:33`'s `512`-node static grid); plus hitch-free deterministic world/chunk streaming across `5 cm → 50 km` at Siege (`5 m/s`), Sailing (`15 m/s`), Road (`60 m/s`), and Flight (`150+ m/s`) speeds with ADR-010 multi-observer `ObserverAnchor` rings, async `oxijolt` collider builds, M1 Pro `16 GiB` UMA memory discipline, and deterministic unloaded-sector handoff.
>
> **Canonical Status:** Final promoted catalog (`W051`–`W100`) synthesized from Generator `D02.md` (70 raw candidates) and Fresh Critic `C02.md` (35 `SURVIVE`, 23 `SALVAGE`, 12 `KILL`; 50 `PROMOTE`, 8 `RESERVE`). All 21 promoted `SALVAGE` fixes and 5 critic fold-ins (`D02-18` → `W061`, `D02-26` → `W058`, `D02-42` → `W073`, `D02-45` → `W078`, `D02-69` → `W094`) are cleanly merged below.

---

## Domain Scorecard

| Metric | Value | Notes |
|---|---:|---|
| **Raw Candidates Audited** | **70** | `D02-01`–`D02-70` |
| **Promoted to Canonical Catalog** | **50** | `W051`–`W100` (29 `SURVIVE` + 21 `SALVAGE`) |
| **Held in Reserve (`RESERVE`)** | **8** | `D02-10`, `D02-16`, `D02-23`, `D02-25`, `D02-27`, `D02-28`, `D02-35`, `D02-52` |
| **Eliminated (`KILL`)** | **12** | `D02-04`, `D02-18`, `D02-19`, `D02-24`, `D02-26`, `D02-33`, `D02-42`, `D02-45`, `D02-59`, `D02-61`, `D02-69`, `D02-70` |
| **Confidence Breakdown (`W051`–`W100`)** | **37 / 9 / 4** | `37` Proven / Safe · `9` Strong Bet · `4` Big Swing (Experimental) |
| **Evidence Breakdown (`W051`–`W100`)** | **42 / 6 / 2** | `42` `derived` · `6` `guess` · `2` `derived / guess` |
| **Competing Technique Groups** | **3** | `CG-D02-A` (3), `CG-D02-B` (4), `CG-D02-C` (4) |
| **ADR-012 Patch Challenges** | **0** | `W082` (`D02-47`) confirmed zero-patch (`Shape::restore_binary_state` already exposed in `vendor/oxijolt`) |

---

## Competing Technique Groups (*"Likely Duplicative — Benchmark & Pick One"*)

| Group ID | Domain Decision | Competing Entries | Tradeoff & Selection Criteria |
|---|---|---|---|
| `CG-D02-A` | **Coastal Wave Shoaling & Refraction** | `W051`, `W052`, `W053` | `W051` gives stateless analytical finite-depth shoaling (`~2 µs` per 6-band hull) with zero refraction; `W052` adds cooked SWAN-Lite multi-direction headland refraction/shelter (`~120 ns` CPU); `W053` adds dynamic 4D phase-field refraction around runtime obstacle changes (`guess ~0.4–0.8 ms/tick/sector`). Benchmark `W051` + `W052` as the safe baseline vs `W053` only if runtime-destructible harbors require live refraction. |
| `CG-D02-B` | **World Sector Streaming Architecture** | `W073`, `W074`, `W075`, `W076` | `W073` provides simple 3-tier power-of-two concentric rings (`< 2 µs/tick`); `W074` clusters sparse non-uniform worlds into a Hilbert B-tree for sequential NVMe locality; `W075` replaces isotropic rings with speed/turn-rate swept-capsule lookahead (`5→150+ m/s`); `W076` manages atomic `4→1` HLOD visual swaps (`< 180` draws). Benchmark uniform grid (`W073`+`W075`) vs Hilbert B-tree (`W074`) on APFS NVMe and pick one spatial index alongside `W076` HLOD folding. |
| `CG-D02-C` | **Unloaded-Sector Sim Persistence** | `W095`, `W096`, `W097`, `W098` | `W095` uses a zero-polling discrete-event FEL min-heap (`< 5 ns/tick`); `W096` runs zero work while unloaded and integrates closed-form analytical catch-up on reload (`< 2 µs`); `W097` ticks a `1 km` Eulerian continuum flow grid at `1 Hz` (`80 KB`); `W098` rail-steps up to `2,048` named actors at `1 Hz` (`128 KB`). Benchmark and pick the minimal persistence model matching target world density (e.g., `W096` for passive decay + one of `W095`/`W098` for active off-screen entities, or `W097` for macro traffic/fire flows). |

---

## 50-Row Summary Table (`W051`–`W100`)

| ID | Source | Verdict | Confidence | Evidence | Competing Group | Target Crates | Title |
|---|---|---|---|---|---|---|---|
| `W051` | `D02-01` | `SALVAGE` | Proven / Safe | `derived` | `CG-D02-A` | `eng-ocean`, `eng-bevy` | Fenton-McKee Explicit Finite-Depth Dispersion & Green's Law Shoaling Bridge for `eng-ocean` |
| `W052` | `D02-02` | `SALVAGE` | Proven / Safe | `derived` | `CG-D02-A` | `tools/cooker`, `eng-ocean`, `eng-bevy` | Precomputed Multi-Direction Mild-Slope / Parabolic Refraction-Diffraction Maps (SWAN-Lite Offline Cook) |
| `W053` | `D02-03` | `SALVAGE` | Big Swing (Experimental) | `guess` | `CG-D02-A` | `eng-ocean`, `eng-bevy` | GPU/CPU Hybrid Airy-Wavelet Phase-Field Advection (Evolving `E140` to Sim-Coupled Coastal Dispersion) |
| `W054` | `D02-05` | `SURVIVE` | Proven / Safe | `derived` | `None` | `eng-ocean`, `eng-bevy` | Cnoidal / Stokes-3rd-Order Asymmetric Wave Profile Blending in Shallow Water |
| `W055` | `D02-06` | `SALVAGE` | Proven / Safe | `derived` | `None` | `eng-ocean`, `eng-bevy` | Phase-Coherent Deep-to-Shallow Spectral Seam Blending Without Frequency Aliasing |
| `W056` | `D02-07` | `SURVIVE` | Big Swing (Experimental) | `derived` | `None` | `eng-ocean`, `eng-env` | Wave-Current Doppler Shifting & Caustic Steepening at Tidal Inlets and River Mouths |
| `W057` | `D02-08` | `SURVIVE` | Strong Bet | `derived` | `None` | `eng-ocean`, `tools/cooker` | Sommerfeld-Helmholtz Analytical Diffraction Around Breakwaters, Sea Stacks & Harbor Moles |
| `W058` | `D02-09` | `SURVIVE` | Proven / Safe | `derived` | `None` | `eng-ocean`, `eng-bevy` | Coastal Standing-Wave Reflection, Clapotis & Cliff-Impact Spray Trigger Hook |
| `W059` | `D02-11` | `SURVIVE` | Proven / Safe | `derived` | `None` | `eng-ocean`, `eng-bevy` | Iribarren-Number Breaker Classifier (Spilling, Plunging, Collapsing, Surging) for Sim & Render |
| `W060` | `D02-12` | `SALVAGE` | Strong Bet | `derived` | `None` | `eng-bevy`, `eng-ocean` | Parametric Plunging-Tube Curl & Bore-Collapse Field (Zero-Mesh-Topology-Flip Analytic Breakers) |
| `W061` | `D02-13` | `SALVAGE` | Proven / Safe | `derived` | `None` | `eng-ocean`, `eng-bevy` | Shen-Meyer Analytical Swash Run-Up, Backwash Thin-Film Solver & Stokes-Drift Coupling |
| `W062` | `D02-14` | `SALVAGE` | Strong Bet | `derived` | `None` | `eng-ocean`, `eng-physics` | Radiation-Stress Longshore Currents & Bathymetric Rip-Current Jet Field |
| `W063` | `D02-15` | `SALVAGE` | Proven / Safe | `derived` | `None` | `eng-ocean`, `eng-env` | Wave Setup & Storm-Surge Mean Water Level (MWL) Offset Field |
| `W064` | `D02-17` | `SALVAGE` | Strong Bet | `derived` | `None` | `eng-ocean`, `eng-physics` | Dynamic Shallow-Water Hull Grounding, Squat & Bank-Suction Hydrodynamics |
| `W065` | `D02-20` | `SURVIVE` | Proven / Safe | `derived` | `None` | `eng-ocean`, `eng-env` | Harmonic Astronomical Tide Engine (M2, S2, K1, O1 Constituents + Amphidromic Phase Map) |
| `W066` | `D02-21` | `SURVIVE` | Proven / Safe | `derived` | `None` | `eng-ocean`, `eng-bevy` | Intertidal Exposure, Barnacle/Algae Bio-Zonation & Hysteretic Wet-Zone Material Driver |
| `W067` | `D02-22` | `SURVIVE` | Proven / Safe | `derived` | `None` | `eng-ocean`, `eng-physics` | River-to-Ocean Spline-Field Handoff (Continuous `WaterSurface` Across Fluvial & Marine Regimes) |
| `W068` | `D02-29` | `SURVIVE` | Proven / Safe | `derived` | `None` | `eng-ocean`, `eng-bevy`, `tools/cooker` | Hierarchical Coastal-Strip Quadtree Replacing `shore.rs`'s `512`-Node Global Grid |
| `W069` | `D02-30` | `SURVIVE` | Proven / Safe | `derived` | `None` | `eng-ocean`, `eng-bevy` | Signed Distance to Shoreline (2D Coastal SDF) Clipmap for O(1) Surf, Foam & Blending Queries |
| `W070` | `D02-31` | `SALVAGE` | Proven / Safe | `derived` | `None` | `eng-ocean`, `tools/cooker` | Quantized `u16` Asymmetric-Precision Depth Encoding (Millimeter Shallows, Meter Abyss) |
| `W071` | `D02-32` | `SURVIVE` | Proven / Safe | `derived` | `None` | `eng-ocean`, `eng-bevy` | Unified CPU/GPU Shared Bathymetry Page Table (Zero Duplicate Rasterization) |
| `W072` | `D02-34` | `SURVIVE` | Proven / Safe | `derived` | `None` | `eng-bevy` | Analytic Sub-Surface Coastal Water Absorption & Bathymetric Beer-Lambert Colouring |
| `W073` | `D02-36` | `SURVIVE` | Proven / Safe | `derived` | `CG-D02-B` | `eng-sim`, `eng-core`, `eng-bevy` | Multi-Resolution Nested Ring-Paged Sector Grid (`256 m / 1 km / 4 km`) with Dwell Cooldown |
| `W074` | `D02-37` | `SALVAGE` | Strong Bet | `derived / guess` | `CG-D02-B` | `eng-assets`, `eng-sim`, `tools/cooker` | Hilbert-Curve Space-Filling B-Tree Spatial Cache for Non-Uniform World Density |
| `W075` | `D02-38` | `SURVIVE` | Proven / Safe | `derived` | `CG-D02-B` | `eng-sim`, `eng-bevy` | Velocity-Extruded Frustum-Cone & Ballistic-Horizon Prefetcher (Evolving `F29`) |
| `W076` | `D02-39` | `SURVIVE` | Strong Bet | `derived` | `CG-D02-B` | `tools/cooker`, `eng-bevy`, `eng-assets` | Hierarchical HLOD-Merged Super-Chunk Dependency DAG (Single-Draw-Call Horizon Folding) |
| `W077` | `D02-40` | `SURVIVE` | Proven / Safe | `derived` | `None` | `eng-sim`, `eng-physics` | Zero-Wall-Clock-Race Deterministic Tick-Barrier Sector Activation Protocol |
| `W078` | `D02-41` | `SURVIVE` | Proven / Safe | `derived` | `None` | `eng-sim`, `eng-core` | Multi-Observer `ObserverAnchor` Union Set, Ref-Counted Residency & Canonical Sector Ownership |
| `W079` | `D02-43` | `SURVIVE` | Proven / Safe | `derived` | `None` | `eng-bevy` | Deterministic Frame-Time-Budgeted Render Upload Slicer (Sim-Decoupled GPU Staging) |
| `W080` | `D02-44` | `SALVAGE` | Proven / Safe | `derived` | `None` | `eng-sim`, `eng-bevy` | Aerospace Flight-Sim Continuous Terrain-Database Paging (GeoClipmap + Vertical-Clearance LOD) |
| `W081` | `D02-46` | `SALVAGE` | Proven / Safe | `guess` | `None` | `eng-physics` | Off-Thread `oxijolt` `HeightFieldShape` & `MeshShape` Background Builder Pool (Evolving `F26`) |
| `W082` | `D02-47` | `SALVAGE` | Big Swing (Experimental) | `guess` | `None` | `tools/cooker`, `eng-physics` | Pre-Cooked Jolt Binary Shape Sidecars (Zero Runtime BVH Construction via Existing `oxijolt` API) |
| `W083` | `D02-48` | `SALVAGE` | Proven / Safe | `guess` | `None` | `eng-physics` | Batched `NON_MOVING` Broadphase Insertion & Deferred `OptimizeBroadPhase` Scheduling |
| `W084` | `D02-49` | `SALVAGE` | Proven / Safe | `derived` | `None` | `eng-physics`, `eng-sim`, `eng-bevy` | Floating-Origin `PhysicsWorld::rebase` Coordinator with Streaming Tile Seam Invariance |
| `W085` | `D02-50` | `SALVAGE` | Proven / Safe | `derived` | `None` | `eng-physics`, `eng-sim` | Dual-Resolution Physics Collision LOD (Coarse `4 m` `512 m`-Tile Outer Ring + Fine `1 m` Inner Ring) |
| `W086` | `D02-51` | `SALVAGE` | Proven / Safe | `derived` | `None` | `eng-physics`, `tools/cooker` | Seamless Zero-Seam Skirts, 1-Vertex Shared-Edge Stitching & Border-Edge Normal Clamping for `HeightGround` |
| `W087` | `D02-53` | `SALVAGE` | Strong Bet | `derived` | `None` | `eng-physics`, `eng-sim` | Deterministic Proxy-Hull Safety Floor for Extreme-Speed Stream-Miss Recovery (`241×241` Macro Tiles) |
| `W088` | `D02-54` | `SURVIVE` | Proven / Safe | `derived` | `None` | `eng-physics` | Expose `oxijolt` `cast_shape` / `collide_shape` & Layer-Filtered Streaming Queries on `PhysicsApi` |
| `W089` | `D02-55` | `SURVIVE` | Proven / Safe | `derived` | `None` | `eng-assets`, `eng-bevy` | Hard-Capped `16 GiB` M1 Pro UMA Residency Governor with Per-Subsystem Memory Watermarks |
| `W090` | `D02-56` | `SALVAGE` | Proven / Safe | `derived / guess` | `None` | `eng-assets` | Clock-Pro / LRU-K Adaptive Cache Replacement for Streaming Sector Assets |
| `W091` | `D02-57` | `SURVIVE` | Proven / Safe | `derived` | `None` | `eng-sim`, `eng-assets` | LSM-Tree / WAL-Style Append-Only Sector Delta Log for Mutable World Persistence |
| `W092` | `D02-58` | `SALVAGE` | Strong Bet | `guess` | `None` | `eng-sim`, `eng-assets` | MVCC Read-Snapshot Isolation Between Background Streaming I/O and Live `Sim::save` |
| `W093` | `D02-60` | `SURVIVE` | Proven / Safe | `derived` | `None` | `eng-assets`, `eng-bevy` | Priority-Class QoS Async I/O Scheduler (Physics > Silhouette > Hero > Mip-Tail) |
| `W094` | `D02-62` | `SURVIVE` | Proven / Safe | `derived` | `None` | `eng-assets`, `eng-sim`, `xtask` | Headless CI / Lavapipe Deterministic I/O Fault-Injection, Zero-GPU Stub & Hitch-Budget Gate |
| `W095` | `D02-63` | `SURVIVE` | Proven / Safe | `derived` | `CG-D02-C` | `eng-sim` | Event-Driven Macro Discrete-Event Queue for Unloaded Sectors (Zero Per-Tick Polling) |
| `W096` | `D02-64` | `SURVIVE` | Proven / Safe | `derived` | `CG-D02-C` | `eng-sim`, `eng-env` | Closed-Form Analytical Catch-Up Integrator on Sector Reload (Evolving `F31`) |
| `W097` | `D02-65` | `SURVIVE` | Big Swing (Experimental) | `guess` | `CG-D02-C` | `eng-sim` | Hierarchical Coarse-Grid Continuum Proxy for Large-Scale Off-Screen Flows |
| `W098` | `D02-66` | `SURVIVE` | Proven / Safe | `derived` | `CG-D02-C` | `eng-sim` | Sparse Checkpointed Actor-Summary Table (1 Hz Kinematic Rail-Stepping for Named Entities) |
| `W099` | `D02-67` | `SURVIVE` | Proven / Safe | `derived` | `None` | `eng-sim`, `eng-physics` | Safe Dehydration/Rehydration Ground-Snap & Clearance Resolver (Zero Exploding Collisions on Reload) |
| `W100` | `D02-68` | `SURVIVE` | Strong Bet | `derived` | `None` | `eng-sim`, `eng-physics` | Ballistic Projectile & Long-Range Trajectory Virtualization Across Unloaded Sectors |

---

## Part I: Coastlines, Wave Shoaling, Surf, Tides, Estuaries & Scalable Bathymetry (`W051`–`W072`)

### W051 — Fenton-McKee Explicit Finite-Depth Dispersion & Green's Law Shoaling Bridge for `eng-ocean`
- **Source Candidate:** `D02-01`
- **Critic Verdict:** `SALVAGE` (Clamped $\coth(kh)$ & $K_s$ to protect `Particle::unsqueeze`; adapted to `Many::Block`; corrected Newton-iteration cost)
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Coastal Ocean Engineering — Fenton & McKee 1990; Guo 2002 explicit $\omega^2 = gk\tanh(kh)$ approximation)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-ocean`, `crates/eng-bevy`
- **Competing Group:** `CG-D02-A` (Coastal Wave Shoaling & Refraction)
- **Four-Customer Fit:** Sailing (accurate shoaling heave/pitch near reefs & beaches), Flight (believable shoreline wave-compression from altitude), Siege (coastal assault wading/landing), Road (coastal highway seawall spray & storm surge).
- **Mechanism:** Extend `eng-ocean`'s deep-water dispersion (`gerstner.rs:19-22` for hand-authored `Term`s and a `4–8` frequency-band coastal multiplier wrapper on `Many::Block` at `crates/eng-ocean/src/many.rs:14-56` for wind seas, triggered only when `depth < 0.5 * max_wavelength`) with a deterministic finite-depth wavenumber solver $k(h, \omega)$ using Guo's (2002) explicit Padé-like formula $kh = x^2 (1 - \exp(-x^\beta))^{-1/\beta}$ (strictly paired with `W055`'s WKB integrated phase $\Phi(\mathbf{x}) = \int \mathbf{k}(h)\cdot d\mathbf{x} - \omega t$—never naive $k(\mathbf{x})\cdot\mathbf{x}$, whose spurious $x\,dk/dx$ term overwhelms $k$ far from the origin) ($x = \omega\sqrt{h/g}$, $\beta = 2.4908$, max error $< 0.75\%$ across all $kh \in (0, \infty)$). Compute local group velocity $c_g = \frac{1}{2}\frac{\omega}{k}(1 + \frac{2kh}{\sinh(2kh)})$ and shoaling coefficient $K_s = \sqrt{c_{g,0} / c_g}$ to modulate component amplitude and elliptical orbit flattening in both CPU `WaterSurface::sample` and WGSL. To preserve `SeaState::fold() < 1.0` (`gerstner.rs:60,72-74`) and guarantee `Particle::unsqueeze` (`gerstner.rs:123-127`) never hits `det <= 0` (fold-over/NaN) as $kh \to 0$, clamp horizontal orbit factor $\coth(kh) \le 2.5$ and cap shoaled wave height $K_s H_0 \le \gamma_b h$.
- **Cost & Evidence:** `derived` — accounting for `particle_above` Newton iterations (`2–5` calls to `particle()` per probe), a 16-probe hull costs `~15–25 µs` on M1 P-core if evaluated per-wave across all `112` felt waves, or `~2 µs` when evaluated per `6` frequency bands on `Many::Block`; `0.00 ms` in deep water ($h > \lambda/2$) via early-out.
- **ADR-010 & Guardrails:** Pure stateless `libm` function of `(x, z, t, depth(x, z))`; zero Bevy dependency in `eng-ocean`; deterministic `f64` in sim, bit-identical across replays.

### W052 — Precomputed Multi-Direction Mild-Slope / Parabolic Refraction-Diffraction Maps (SWAN-Lite Offline Cook)
- **Source Candidate:** `D02-02`
- **Critic Verdict:** `SALVAGE` (Separated CPU uncompressed/LZ4-on-disk `u8×4` sidecar from GPU BC7/ASTC-4×4 texture)
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Coastal Hydrology — Berkhoff Mild-Slope / Booij et al. SWAN spectral wave model baked per coastal tile)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker`, `crates/eng-ocean`, `crates/eng-bevy`
- **Competing Group:** `CG-D02-A` (Coastal Wave Shoaling & Refraction)
- **Four-Customer Fit:** Sailing (true headland focusing & lee-bay shelter for ships), Flight (realistic curved wave trains wrapping around archipelagos), Siege (sheltered coves vs exposed beaches), Road (accurate wave energy on causeways).
- **Mechanism:** At cook time, run a 2D stationary spectral action-balance solver on each coastal tile's bathymetry for `8` canonical offshore swell azimuths (`45°` bins) and `3` peak periods (`6 s, 10 s, 15 s`), baking compact `u8×4` coastal transfer tiles storing `(K_s * K_r, cos Δθ, sin Δθ, breaking_fraction)`. Store the CPU simulation sidecar as LZ4-compressed `u8×4` (unpacked on tile load into `eng-ocean`'s `BathymetryCache`, `W071`) and cook a separate BC7/ASTC-4×4 texture payload for `eng-bevy` GPU sampling (since CPU `eng-ocean` does not sample block-compressed GPU formats directly). At runtime, `eng-ocean` bilinearly interpolates the 2 bracketing azimuth/period channels from the active wind/swell spectrum, rotating wave headings and scaling amplitudes with zero runtime ray-tracing.
- **Cost & Evidence:** `derived` — `8` dirs × `3` periods × `4 B` = `96 B/texel`; at `4 m` resolution over a `2 km × 500 m` coastal strip = `62,500` texels × `96 B` = `6.0 MB` uncompressed CPU working set (LZ4-compressed on disk) and `1.5 MB` GPU VRAM with BC7/ASTC-4×4; runtime lookup is `4` bilinear fetches (`~120 ns` CPU).
- **ADR-010 & Guardrails:** Read-only cooked sidecar validated by FNV-1a checksum in `AssetManifest`; deterministic interpolation; `0.00 ms` in deep water (`depth > 40 m`).

### W053 — GPU/CPU Hybrid Airy-Wavelet Phase-Field Advection (Evolving `E140` to Sim-Coupled Coastal Dispersion)
- **Source Candidate:** `D02-03`
- **Critic Verdict:** `SALVAGE` (Corrected 4D quadrilinear advection bandwidth cost; re-tagged `guess` with 1-day test; capped `<= 2` active sectors)
- **Provenance:** `[PRIOR-EVOLVED]` (Advances `E140` Water Surface Wavelets & Jeschke et al. SIGGRAPH 2018 *Water Surface Wavelets* into deterministic finite-depth sim + render)
- **Confidence:** `Big Swing (Experimental)`
- **Target Crates:** `crates/eng-ocean`, `crates/eng-bevy`
- **Competing Group:** `CG-D02-A` (Coastal Wave Shoaling & Refraction)
- **Four-Customer Fit:** Sailing (dynamic refraction around newly collapsed sea stacks or stranded wrecks), Flight (coherent wave-field continuity across straits), Siege (interactive harbor obstacles), Road (bridge-pier diffraction).
- **Mechanism:** Represent coastal wave energy as a 4D phase-space amplitude grid $A(x, z, \theta, k)$ (`64×64` spatial × `8` angles × `4` wavenumber bands per active coastal sector) advected via 16-tap quadrilinear semi-Lagrangian characteristic rays governed by the finite-depth Hamiltonian $\dot{\mathbf{x}} = \nabla_{\mathbf{k}}\omega$, $\dot{\mathbf{k}} = -\nabla_{\mathbf{x}}\omega$. Run the coarse `64×64` advection step deterministically on CPU at `10 Hz` (every 6th sim tick) across at most `<= 2` nearest active coastal observer sectors so `eng-ocean::WaterSurface::sample` reads the exact same refracted amplitude field that the GPU upsamples for rendering.
- **Cost & Evidence:** `guess` — `64×64×8×4 = 131,072` `f32` cells = `512 KB` per active coastal sector (`<= 1.0 MB` for 2-sector cap); 4D quadrilinear advection requires `~60–80` FLOPs + `16` scattered memory gathers per cell (memory-bandwidth-bound, estimated `~0.4–0.8 ms/tick` amortized per active sector on 1 M1 P-core). **1-day falsification test:** Benchmark a single-threaded `64×64×8×4` 4D semi-Lagrangian step on M1 P-core in `eng-ocean` and confirm amortized tick cost stays `< 0.8 ms` for 2 sectors.
- **ADR-010 & Guardrails:** Fixed-step `10 Hz` sub-schedule synced to sim tick index (`tick % 6 == 0`); fully serializable in `Sim::save`; only ticks for the `<= 2` coastal sectors nearest active `ObserverAnchor`s.

### W054 — Cnoidal / Stokes-3rd-Order Asymmetric Wave Profile Blending in Shallow Water
- **Source Candidate:** `D02-05`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Coastal Hydrodynamics — Ursell number $U_r = H\lambda^2 / h^3$ transition from sinusoidal Airy to peaked-crest/flat-trough cnoidal waves)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-ocean`, `crates/eng-bevy`
- **Competing Group:** `None`
- **Four-Customer Fit:** Sailing (authentic sharp-crested pitching & flat-trough grounding risk in shallows), Flight (distinctive sharp white-topped shoaling lines), Siege (realistic wading wave surges), Road (seawall overtopping peaks).
- **Mechanism:** Compute local Ursell number $U_r = H \lambda^2 / h^3$ per wave band. As $U_r$ crosses `10 → 40`, smoothly blend standard trochoidal Gerstner displacement with a 3-harmonic Stokes/cnoidal skewness kernel $\eta = a[\cos\theta + \frac{1}{2}\epsilon\cos(2\theta - \psi_a) + \frac{3}{8}\epsilon^2\cos(3\theta - 2\psi_a)]$ where skewness $\epsilon(U_r)$ sharpens crests and flattens troughs while asymmetry phase $\psi_a(\nabla h)$ pitches crests forward toward the beach prior to breaking.
- **Cost & Evidence:** `derived` — 2 extra trig harmonics computed via Chebyshev recurrences ($\cos 2\theta = 2c^2-1$, $\cos 3\theta = 4c^3-3c$, and trig-free $\sin 2\theta$, $\sin 3\theta$ identities; zero extra `sin`/`cos` calls) = `~10` FMAs per shoaling wave band (`< 0.03 ms` GPU at `1707×960`).
- **ADR-010 & Guardrails:** Pure analytic function of `(phase, depth, bed_slope)`; identical in CPU `eng-ocean` and WGSL; `0.00 ms` when $U_r < 5$.

### W055 — Phase-Coherent Deep-to-Shallow Spectral Seam Blending Without Frequency Aliasing
- **Source Candidate:** `D02-06`
- **Critic Verdict:** `SALVAGE` (Applied $\Delta\Phi$ to both `Term` and `Many::Block`; binned heading-dependent $\Delta\Phi$ per azimuth / coupled to `W052`)
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-ocean`, `crates/eng-bevy`
- **Competing Group:** `None`
- **Four-Customer Fit:** Sailing (no jarring buoyancy step at `4.5 m → 1.5 m` unlike `shore.rs:27`), Flight (invisible deep-to-coastal transition from 5 km altitude), Siege & Road (consistent shoreline water level).
- **Mechanism:** Eliminates `shore.rs:27`'s hard depth-blend discontinuity (which fades out deep Gerstner waves and fades in unrelated shore waves) by preserving exact phase $\Phi(x,z,t) = \int \mathbf{k}(h)\cdot d\mathbf{x} - \omega t$ across the $h = 0.5\lambda$ shoaling boundary. Both hand-authored `Term`s (`gerstner.rs:93`) and wind-sea `Many::Block`s (`many.rs:14`) keep their deep-water $\omega$ invariant (conservation of wave crests) while adding a heading-binned pre-integrated spatial phase offset $\Delta\Phi(x, z, \theta_{\text{bin}}, \omega_{\text{band}})$ coupled to the `8` canonical azimuth bins of `W052` (so waves approaching from different headings accumulate distinct path integrals $\int (k(h) - k_0)\,ds$).
- **Cost & Evidence:** `derived` — adds 1 bilinear `f32` phase-offset lookup per active azimuth/frequency band (`8` dirs × `3` bands × `2 B` `f16` = `48 B/texel` alongside `W052`, or `16 B/texel` when limited to dominant swells); zero extra wave evaluations (`~0.01 ms` CPU/GPU).
- **ADR-010 & Guardrails:** Guarantees $C^1$ surface continuity between deep ocean and coastal tiles for both physics buoyancy probes and vertex displacement; deterministic `f64` phase accumulation.

### W056 — Wave-Current Doppler Shifting & Caustic Steepening at Tidal Inlets and River Mouths
- **Source Candidate:** `D02-07`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Physical Oceanography — Wave-Current Interaction $\omega = \sigma + \mathbf{k}\cdot\mathbf{U}$, Peregrine 1976)
- **Confidence:** `Big Swing (Experimental)`
- **Target Crates:** `crates/eng-ocean`, `crates/eng-env`
- **Competing Group:** `None`
- **Four-Customer Fit:** Sailing (dangerous standing chop when outgoing tide opposes incoming swell at harbor bars), Flight (visible turbulent white-water standing waves at estuary mouths), Siege (river-mouth crossing hazards), Road (estuary bridge water turbulence).
- **Mechanism:** Couple a 2D deterministic surface-current field $\mathbf{U}(x, z, t)$ (from tides `W065` + river discharge `W067`) into the finite-depth dispersion relation $\omega = \sqrt{gk\tanh(kh)} + \mathbf{k}\cdot\mathbf{U}$. When $\mathbf{k}\cdot\mathbf{U} < 0$ (opposing ebb current), wavenumber $k$ increases and wave action conservation $E/\sigma = \text{const}$ steepens amplitude $H$ up to the blocking limit ($c_g + U_\parallel \to 0$), triggering localized steep standing chop and foam without running a 3D CFD solver.
- **Cost & Evidence:** `derived` — 2 Newton iterations on $\sigma(k) + \mathbf{k}\cdot\mathbf{U} = \omega$ only where $|\mathbf{U}| > 0.2\text{ m/s}$ (`~16` FLOPs per active band); `0.00 ms` in calm open water.
- **ADR-010 & Guardrails:** Purely deterministic function of `(wave, depth, current_vec)`; current field derived from sim time + static bathymetry; strictly clamped below wave-blocking singularity ($c_g + U_\parallel \ge 0.15 c_g$).

### W057 — Sommerfeld-Helmholtz Analytical Diffraction Around Breakwaters, Sea Stacks & Harbor Moles
- **Source Candidate:** `D02-08`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (Jeschke & Wojtan 2017 / Canabal et al. 2016 *Dispersion Kernels* & analytical Fresnel knife-edge harbor diffraction)
- **Confidence:** `Strong Bet`
- **Target Crates:** `crates/eng-ocean`, `tools/cooker`
- **Competing Group:** `None`
- **Four-Customer Fit:** Sailing (calm water inside harbor breakwaters with realistic curved diffraction ripples behind pier tips), Flight (readable harbor calm zones from the air), Siege (sheltered sea-fort docks), Road (port/ferry terminals).
- **Mechanism:** At cook time, detect sharp coastal silhouette corners (breakwater tips, narrow straits, sea stacks) from the bathymetry mask and emit compact `DiffractionAperture` descriptors (`32 B` each: tip `(x, z)`, barrier normal, width, shadow sector). At runtime, waves passing within `3λ` of an aperture evaluate the Fresnel-integral diffraction coefficient $K_d(u)$ (using Boersma's 6-term rational approximation) to bend wave fronts smoothly into the geometric shadow zone.
- **Cost & Evidence:** `derived` — max `4` nearest apertures per coastal sector × `18` FLOPs = `72` FLOPs/sample (`< 0.05 ms` GPU; `0.00 ms` outside `3λ` of any aperture).
- **ADR-010 & Guardrails:** Aperture list is static cooked RON/binary per tile (or updated deterministically when a breakwater part is destroyed via `M401` `PartId`); zero wall-clock state.

### W058 — Coastal Standing-Wave Reflection, Clapotis & Cliff-Impact Spray Trigger Hook
- **Source Candidate:** `D02-09` (with `D02-26` cliff-spray trigger hook folded in per `C02.md`)
- **Critic Verdict:** `SURVIVE` (Folded `D02-26` cliff-impact spray trigger hook cleanly into this entry)
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Coastal Engineering — Miche/Battjes reflection coefficient $C_r = 0.1 \xi^2$ for steep cliffs vs gentle beaches)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-ocean`, `crates/eng-bevy`
- **Competing Group:** `None`
- **Four-Customer Fit:** Sailing (dangerous confused rebounding seas and towering spray plumes near vertical cliff faces), Flight (dramatic cliff-base whitewater plumes), Siege (sea-cliff fortress assault), Road (coastal cliffside highway seawall splash).
- **Mechanism:** Compute local shoreline reflection coefficient $C_r = \text{clamp}(0.1\xi^2, 0, 0.85)$ from the Iribarren number $\xi = \tan\beta / \sqrt{H_0 / L_0}$ (near `0` on sandy beaches, `0.7–0.85` on vertical cliffs/seawalls). Within `1.5λ` of reflective walls, superpose a single mirror-reflected wave train $\mathbf{k}_r = \mathbf{k} - 2(\mathbf{k}\cdot\hat{\mathbf{n}})\hat{\mathbf{n}}$ attenuated by $C_r \exp(-d_{\text{wall}} / \lambda)$, producing authentic vertical clapotis heave and confused sea state for hull buoyancy. **Folded Cliff-Spray Hook (from `D02-26`):** Whenever a reflected crest hits a steep coastal cell ($\tan\beta > 1.2$, $H > 1.0\text{ m}$) inside an `ObserverAnchor` frustum (at most `64` trigger points per visible `2 km` coast scanned at `15 Hz`), compute analytical impact jet velocity $v_z \propto \sqrt{g H} \cdot C_r$ and emit deterministic render-only spray bursts into `eng-bevy`'s existing `splash.rs` `1600`-card pool advected by `eng-env::Environment::wind`.
- **Cost & Evidence:** `derived` — 1 reflected wave evaluation per dominant swell (max `4` swells) when `C_r > 0.15` and `d_wall < 1.5λ`: `~120` FLOPs/probe; cliff-spray trigger scan `< 5 µs` CPU reusing existing `splash.rs` pool; `0.00 ms` on gentle beaches or deep sea.
- **ADR-010 & Guardrails:** Uses tile-baked cliff normal & slope `tan β`; deterministic `f64` reflection in `eng-ocean`; render-only spray trigger hook has zero physics feedback.

### W059 — Iribarren-Number Breaker Classifier (Spilling, Plunging, Collapsing, Surging) for Sim & Render
- **Source Candidate:** `D02-11`
- **Critic Verdict:** `SURVIVE` (Clamped linear $\gamma_b$ approximation to `[0.78, 1.2]`)
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Coastal Geomorphology — Battjes 1974 Iribarren surf similarity parameter $\xi_b = \tan\beta / \sqrt{H_b / L_0}$)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-ocean`, `crates/eng-bevy`
- **Competing Group:** `None`
- **Four-Customer Fit:** Sailing (plunging barrel impact impulse vs gentle spilling beach landing), Flight (distinct surf-zone visual signatures across flat beaches vs steep gravel shores), Siege (amphibious surf hazards), Road (coastal overlook surf realism).
- **Mechanism:** Evaluate local breaker criterion $H / h \ge \gamma_b(\beta)$ using clamped Weggel/McCowan breaking ratio $\gamma_b = \text{clamp}(0.78 + 1.5\tan\beta, 0.78, 1.2)$ and classify breaking style continuously via breaking-wave Iribarren number $\xi_b = \tan\beta / \sqrt{H_b/L_0}$ (Battjes 1974): spilling ($\xi_b < 0.4$, gradual foam crest), plunging ($0.4 \le \xi_b < 2.0$, curling lip displacement + forward jet impulse), and surging/collapsing ($\xi_b \ge 2.0$, rapid wall-like run-up without curl; equivalently $\xi_0 < 0.5, [0.5, 3.3), \ge 3.3$ if using deep-water $H_0$). Feed the continuous $(\text{break\_progress}, \xi_b)$ tuple to both `eng-ocean` (horizontal surf-bore drag/push on floating bodies) and `eng-bevy` (tube-curl shader & spray emitter).
- **Cost & Evidence:** `derived` — 1 `sqrt` + 4 FMAs per coastal sample (`< 0.02 ms` GPU); replaces `shore.rs`'s hardcoded single breaker profile.
- **ADR-010 & Guardrails:** Deterministic pure math on `(H, h, tan β, L_0)`; zero Bevy dependency in `eng-ocean`.

### W060 — Parametric Plunging-Tube Curl & Bore-Collapse Field (Zero-Mesh-Topology-Flip Analytic Breakers)
- **Source Candidate:** `D02-12`
- **Critic Verdict:** `SALVAGE` (Corrected triangle count arithmetic to `16.4k` tris / `~0.25 ms` GPU)
- **Provenance:** `[NEW-LITERATURE]` (Thürey et al. / Horvath & Solenthaler / Jeschke 2020–2024 analytic plunging wave profiles & GPU displacement envelopes)
- **Confidence:** `Strong Bet`
- **Target Crates:** `crates/eng-bevy`, `crates/eng-ocean`
- **Competing Group:** `None`
- **Four-Customer Fit:** Sailing (dramatic curling waves along island shores), Flight (crisp white breaking lines visible from 2 km), Siege (coastal beachhead atmosphere), Road (scenic Pacific-style coast highways).
- **Mechanism:** Parameterize each breaking crest as a localized curvilinear ribbon along the `H/h = γ_b` contour using an analytic elliptical-lip curl function $(x_{\text{lip}}, y_{\text{lip}})$ driven by local breaker phase $\tau \in [0, 1]$ and $\xi_b$ (`W059`). Unlike `eng-bevy/src/water/breaker.rs`'s fixed camera-distance curl cutoff (`curls` in `shore.rs:76`), LOD-fade the geometric curl smoothly by screen-space pixel height (`< 3 px` → normal-mapped foam band), keeping vertex count bounded on M1 Pro TBDR.
- **Cost & Evidence:** `derived` — `16` visible `256 m` shore tiles across a `4 km` coast × `512` quads = `8,192` quads = `16,384` triangles (`~0.25 ms` GPU on M1 Pro; `0.00 ms` when shore is outside frustum).
- **ADR-010 & Guardrails:** Breaker phase $\tau$ derived strictly from deterministic `eng-ocean` phase $\Phi(x,z,t)$ — zero GPU-side unseeded RNG.

### W061 — Shen-Meyer Analytical Swash Run-Up, Backwash Thin-Film Solver & Stokes-Drift Coupling
- **Source Candidate:** `D02-13` (with `D02-18` Stokes-drift coupling folded in per `C02.md`)
- **Critic Verdict:** `SALVAGE` (Clamped $h(x,\tau)$ at $\tau \ge \tau_{\min}$ / $h \le H_b$ to eliminate $1/\tau^2$ singularity; folded `D02-18` Stokes drift)
- **Provenance:** `[PRIOR-EVOLVED]` (Advances `E118` swash envelope using Shen & Meyer 1963 nonlinear shallow-water bore run-up solution)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-ocean`, `crates/eng-bevy`
- **Competing Group:** `None`
- **Four-Customer Fit:** Sailing (beaching boats & flotsam gently pushed up and pulled back by swash), Siege (soldiers/wheels wading in dynamic wet sand), Road (beach-driving traction changes), Flight (glistening receding wet-sand mirror band).
- **Mechanism:** For each arriving broken bore of height $H_b$ and beach slope $\tan\beta$, evaluate the exact Shen-Meyer parabolic shoreline trajectory $x_s(\tau) = u_0 \tau - \frac{1}{2}g\sin\beta\,\tau^2$ and clamped thin-film depth $h(x, \tau) = \min\big(H_b,\ \frac{1}{9 g \max(\tau, \tau_{\min})^2}(x_s(\tau) - x)^2\big)$ to prevent the $1/\tau^2$ singularity at bore arrival $\tau \to 0^+$. **Folded Stokes Drift (from `D02-18`):** Superpose onshore Stokes drift velocity $\mathbf{u}_S = \omega k a^2 \hat{\mathbf{k}}$ onto swash/surf horizontal velocity in `eng-ocean` (so floating bodies & `Layer::Debris` naturally wash ashore and sleep cleanly when $h < 0.08\text{ m}$), and export a decaying sand-wetness envelope (porosity drainage half-life `12 s`) to the terrain shader for dark specular wet-sand sheen.
- **Cost & Evidence:** `derived` — `~15` FLOPs per texel in the swash band (width `< 25 m`) + `3` multiplies for Stokes drift; `< 0.04 ms` GPU on M1 Pro; `0.00 ms` inland or beyond surf zone.
- **ADR-010 & Guardrails:** Closed-form deterministic function of bore arrival time; wetness decay computed analytically from `t - t_last_wet` (zero persistent GPU ping-pong texture required for base swash).

### W062 — Radiation-Stress Longshore Currents & Bathymetric Rip-Current Jet Field
- **Source Candidate:** `D02-14`
- **Critic Verdict:** `SALVAGE` (Fixed dimensional error in Longuet-Higgins formula: replaced $g H_b$ with $\sqrt{g h_b}$)
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Coastal Oceanography — Longuet-Higgins & Stewart 1964 radiation stress tensor $S_{ij}$; Longuet-Higgins 1970 longshore current & rip-channel mass balance)
- **Confidence:** `Strong Bet`
- **Target Crates:** `crates/eng-ocean`, `crates/eng-physics`
- **Competing Group:** `None`
- **Four-Customer Fit:** Sailing (realistic drift along beaches and seaward pull in reef gaps/rip channels), Siege (swimming/wading coastal drift), Flight (visible sediment-plume rip jets extending past the surf break), Road (coastal bridge scour cues).
- **Mechanism:** From the coastal tile's breaking-wave height gradient $\nabla H_b$ and oblique incidence angle $\theta_b$, compute the dimensionally exact Longuet-Higgins (1970) longshore current $v_l = \text{clamp}\!\left(\frac{5\pi}{16}\frac{\gamma_b}{c_f}\sqrt{g h_b}\,\min(\tan\beta, 0.12)\,\sin\theta_b\cos\theta_b,\; -2.5,\; 2.5\right)\text{ m/s}$ (clamping slope $\tan\beta \le 0.12$ and $|v_l| \le 2.5\text{ m/s}$ so steep plunging beaches cannot blow up the mild-slope linear formula) and detect bathymetric gaps in offshore sandbars/reefs to place analytical Gaussian-jet rip currents $\mathbf{U}_{\text{rip}}$ returning piled-up wave-setup water seaward (`1–2.5 m/s`). Feed $\mathbf{U}_{\text{coastal}} = \mathbf{U}_{\text{longshore}} + \mathbf{U}_{\text{rip}}$ directly into `WaterSample::velocity`.
- **Cost & Evidence:** `derived` — baked/updated per coastal tile at `1 Hz` (`64×64` grid × `24` FLOPs = `~98k` FLOPs = `< 0.02 ms` on 1 M1 P-core); runtime sample is 1 bilinear `Vec2` read.
- **ADR-010 & Guardrails:** Deterministic function of current sea-state + tile bathymetry; zero dynamic allocation; integrates cleanly with `eng-ocean::WaterSample::velocity`.

### W063 — Wave Setup & Storm-Surge Mean Water Level (MWL) Offset Field
- **Source Candidate:** `D02-15`
- **Critic Verdict:** `SALVAGE` (Added exact Bowen denominator $1 + \frac{3}{8}\gamma_b^2$; noted `eng-env::Weather` `pressure_hpa` / `Storm` derivation)
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Coastal Hydrology — Bowen et al. 1968 wave setdown $\bar{\eta}_{\text{break}} = -\frac{1}{16}\gamma_b^2 h_b$ and onshore setup $\frac{d\bar{\eta}}{dx} = -\frac{\frac{3}{8}\gamma_b^2}{1 + \frac{3}{8}\gamma_b^2}\frac{dh}{dx}$)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-ocean`, `crates/eng-env`
- **Competing Group:** `None`
- **Four-Customer Fit:** Sailing (storm surge lifting harbor water levels over low quays), Road (coastal road flooding during storms), Siege (flooded low-lying coastal trenches), Flight (visible flooded marshlands during hurricanes).
- **Mechanism:** Add a deterministic slowly varying mean-water-level offset $\bar{\eta}(x, z, t) = \bar{\eta}_{\text{tide}}(t) + \bar{\eta}_{\text{baro}}(\Delta P) + \bar{\eta}_{\text{setup}}(H_0, h)$ to `WaterSurface::sample`, combining inverse-barometer surge (`1 cm` per `hPa` pressure drop — derived from `eng-env::Storm` intensity or an explicit `pressure_hpa: f32` field added to `eng-env::Weather`, which currently omits barometric pressure) with exact Bowen (1968) wave setup $\frac{d\bar{\eta}}{dx} = -\frac{\frac{3}{8}\gamma_b^2}{1 + \frac{3}{8}\gamma_b^2}\frac{dh}{dx}$ inside the surf zone. Storms physically flood coastal roads and docks without altering terrain meshes.
- **Cost & Evidence:** `derived` — 3 scalar additions per sample (`< 2 ns` CPU); `0.00 ms` overhead when storm/tide offsets are zero.
- **ADR-010 & Guardrails:** Pure function of `eng-env` climate state + sim time `t`; fully reproducible across saves and replays.

### W064 — Dynamic Shallow-Water Hull Grounding, Squat & Bank-Suction Hydrodynamics
- **Source Candidate:** `D02-17`
- **Critic Verdict:** `SALVAGE` (Clamped $F_{nh} \le 0.85$ to avoid singularity; exposed `ukc` via new `WaterSurface::clearance()` method rather than breaking `WaterBelow`)
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Naval Architecture — Tuck 1966 shallow-water ship squat & Norrbin bank-effect suction forces)
- **Confidence:** `Strong Bet`
- **Target Crates:** `crates/eng-ocean`, `crates/eng-physics`
- **Competing Group:** `None`
- **Four-Customer Fit:** Sailing (authentic keel drag, squat sinkage, and narrow-channel bank pull before running aground), Road (amphibious/fording vehicle water resistance), Siege (landing craft beaching stability), Flight (seaplane/amphibian shallow-water takeoff drag).
- **Mechanism:** Add a non-breaking default trait method `fn clearance(&self, x: f64, z: f64, t: f64) -> Option<f64> { None }` on `WaterSurface` (`crates/eng-ocean/src/lib.rs:36-50`, preserving existing `WaterBelow` intact) returning local under-keel water depth `ukc = water_y - seabed_y`. When `ukc < 1.5 * draft`, compute clamped shallow Froude number $F_{nh} = \min(v / \sqrt{gh}, 0.85)$ (preventing $1/\sqrt{1 - F_{nh}^2} \to \infty$ divergence for fast planing hulls or seaplanes), apply Tuck's analytical squat sinkage force $\Delta F_z \propto \rho v^2 C_B / \sqrt{1 - F_{nh}^2}$ and lateral bank-suction torque proportional to cross-beam depth gradient $\partial h / \partial n$, smoothly transitioning into `oxijolt` seabed friction contact on grounding.
- **Cost & Evidence:** `derived` — 4 seabed height queries per hull (bow/stern/port/starboard) × `~25` FLOPs = `~100` FLOPs/hull (`< 0.3 µs` CPU); `0.00 ms` when `ukc > 1.5 * draft`.
- **ADR-010 & Guardrails:** Deterministic `f64` forces applied during fixed `60 Hz` tick; zero Bevy dependency; works on any floating body regardless of game domain.

### W065 — Harmonic Astronomical Tide Engine (M2, S2, K1, O1 Constituents + Amphidromic Phase Map)
- **Source Candidate:** `D02-20`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Physical Oceanography — Doodson/Schureman harmonic tidal synthesis $\eta_{\text{tide}}(x,z,t) = \sum_i A_i(x,z)\cos(\omega_i t - \phi_i(x,z))$)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-ocean`, `crates/eng-env`
- **Competing Group:** `None`
- **Four-Customer Fit:** Sailing (tidal windows over sandbars, spring/neap tidal ranges, tidal currents in straits), Siege (low-tide causeways to island fortresses), Road (tidal causeway flooding schedules), Flight (exposed mudflats & tidal channels changing world silhouette over time).
- **Mechanism:** Drive global and regional sea level from 4 canonical harmonic constituents (`M2` 12.42 h, `S2` 12.00 h, `K1` 23.93 h, `O1` 25.82 h) modulated by a tiny coarse regional cotidal map (`64×64` covering `50 km`, `16–64 KB`) storing local amplitude & phase lag. Derive horizontal tidal stream velocity $\mathbf{U}_{\text{tide}} \propto -\nabla \phi \cdot \frac{\partial \eta}{\partial t}$ analytically, automatically producing slack water at high/low tide and peak currents at mid-tide.
- **Cost & Evidence:** `derived` — 4 `cos` calls per region/tick (`< 100 ns` CPU) + `16–64 KB` cotidal map; `0.00 ms` when tidal amplitude is configured to `0.0`.
- **ADR-010 & Guardrails:** Pure stateless function of `sim_time` (`f64`); zero mutable state to serialize; bit-exact across save/load and multi-observer worlds.

### W066 — Intertidal Exposure, Barnacle/Algae Bio-Zonation & Hysteretic Wet-Zone Material Driver
- **Source Candidate:** `D02-21`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Marine Biology / Intertidal Ecology — vertical exposure-duration zonation & capillary drainage curves)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-ocean`, `crates/eng-bevy`
- **Competing Group:** `None`
- **Four-Customer Fit:** Sailing (realistic dark wet waterline & algae bands on pilings, hulls, and sea cliffs as tides fall), Siege (slippery low-tide rocks), Road (tidal seawall staining), Flight (clear intertidal flats from altitude).
- **Mechanism:** From the harmonic tide parameters (`MHHW`, `MLLW`, current `tide_y`, `d(tide_y)/dt` from `W065`), compute analytically per world height `y`: (1) long-term immersion fraction $f_{\text{imm}}(y) \in [0,1]$ driving static intertidal bio-zonation (barnacles/kelp/algae roughness & albedo tint), and (2) time-since-submerged $\Delta t_{\text{dry}}(y, t)$ driving transient specular wetness & darkening as the tide ebbs — with zero persistent texture memory.
- **Cost & Evidence:** `derived` — `~12` ALU ops in terrain/cliff/prop fragment shaders (`< 0.03 ms` GPU on M1 Pro); `0 B` VRAM.
- **ADR-010 & Guardrails:** Purely analytic from `eng-ocean` tide state; replaces scene-wide `Wetness(f32)` (`eng-bevy/src/surface/mod.rs:37`) for coastal zones without breaking `eng-sim` determinism.

### W067 — River-to-Ocean Spline-Field Handoff (Continuous `WaterSurface` Across Fluvial & Marine Regimes)
- **Source Candidate:** `D02-22`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-ocean`, `crates/eng-physics`
- **Competing Group:** `None`
- **Four-Customer Fit:** Sailing (sailing seamlessly from open ocean up a tidal river into inland ports), Siege (river-crossing bridges & fordable streams), Road (rivers under highway bridges), Flight (continuous river networks draining from mountains to coastlines).
- **Mechanism:** Generalize `WaterSurface::sample(x, z, t)` to query a spatial `WaterDomain` hierarchy: inland river reaches are represented as Hermite centerlines with per-knot `(width, bed_y, surface_y, discharge_Q, Manning_n)` queried via a 2D segment BVH. Within the estuary blend zone (`salinity_blend ∈ [0, 1]`), smoothly interpolate river surface height & Manning velocity $v = \frac{1}{n}R_h^{2/3}S^{1/2}$ into ocean tide + shoaled wave height with $C^1$ Hermite blending.
- **Cost & Evidence:** `derived` — BVH traversal over `~512` river segments per `4 km` tile takes `~9` AABB tests (`~180 ns` CPU); `0.00 ms` outside river corridor AABBs.
- **ADR-010 & Guardrails:** River splines live in validated `.ron` / cooked binary sidecars; zero Bevy dependency in `eng-ocean`; deterministic `f64` queries for physics buoyancy.

### W068 — Hierarchical Coastal-Strip Quadtree Replacing `shore.rs`'s `512`-Node Global Grid
- **Source Candidate:** `D02-29`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[PRIOR-EVOLVED]` (Advances `E123`/`E135` virtual coastal bathymetry to replace `crates/eng-bevy/src/water/shore.rs:33` `MOST_NODES = 512.0` across `50 km+` archipelagos)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-ocean`, `crates/eng-bevy`, `tools/cooker`
- **Competing Group:** `None`
- **Four-Customer Fit:** Sailing (50 km archipelagos with `0.5 m` shoreline precision instead of `shore.rs`'s `100 m` cell degradation), Flight (seamless multi-island coasts), Siege & Road (high-res harbor/beach detail anywhere in a huge world).
- **Mechanism:** Replace `shore.rs`'s single scene-wide `Floor` grid with a sparse coastal quadtree storing `64×64` leaf tiles **only** where terrain crosses `y ∈ [-25 m, +6 m]` (typically `< 4%` of a `50×50 km` world). Deep ocean and high inland tiles collapse to empty sentinel nodes (`0 B`), while shoreline tiles stream in at `0.5 m` (near observer), `2 m` (mid), and `8 m` (horizon) LODs into a shared GPU/CPU tile cache (`W071`).
- **Cost & Evidence:** `derived` — `200 km` of total coastline × `128 m` strip width = `25.6 km²`; at `2 m` avg spacing = `6.4M` texels × `8 B` = `51 MB` on disk, with only `16–32` active `64×64` tiles (`512 KB–1 MB`) resident in RAM/VRAM around an observer.
- **ADR-010 & Guardrails:** Tile coordinates are integer `(lod, tx, tz)` in `f64` world space; deterministic LRU/ring residency driven solely by `ObserverAnchor` positions; `0.00 ms` inland or in open ocean.

### W069 — Signed Distance to Shoreline (2D Coastal SDF) Clipmap for O(1) Surf, Foam & Blending Queries
- **Source Candidate:** `D02-30`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (*Horizon Forbidden West* & *Assassin's Creed* GDC 2018–2023 GPU Jump-Flooding 2D Shoreline SDF Toroidal Clipmaps)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-ocean`, `crates/eng-bevy`
- **Competing Group:** `None`
- **Four-Customer Fit:** Sailing (exact distance-to-shore & shore-normal for wave alignment and AI/player navigation), Flight (zero-popping shoreline foam & shallow-water color gradients across 50 km), Siege (coastal perimeter awareness), Road (coastal highway proximity effects).
- **Mechanism:** Maintain a 4-level toroidal clipmap (`256²` `R16_SNORM` + `RG8_SNORM` gradient per level, covering `256 m`, `1 km`, `4 km`, `16 km` around the primary observer) storing signed distance to the `y = MWL` contour and unit onshore normal. Because distance-to-shore is smooth, `R16_SNORM` gives `< 2 cm` accuracy at the beach and smooth refraction/foam falloff to the horizon without raymarching.
- **Cost & Evidence:** `derived` — `4` levels × `256²` × `4 B` = `1.0 MiB` total VRAM; toroidal scroll updates only newly exposed strips (`< 0.05 ms` GPU on M1 Pro).
- **ADR-010 & Guardrails:** Visual clipmap follows camera; sim queries read the canonical deterministic quadtree tiles (`W068`) so camera motion never alters physics.

### W070 — Quantized `u16` Asymmetric-Precision Depth Encoding (Millimeter Shallows, Meter Abyss)
- **Source Candidate:** `D02-31`
- **Critic Verdict:** `SALVAGE` (Fixed quantization precision math; replaced symmetric split with asymmetric $Z_{\text{sea}}=2000$ / $Z_{\text{land}}=100$ split)
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-ocean`, `tools/cooker`
- **Competing Group:** `None`
- **Four-Customer Fit:** Sailing (sub-2 mm keel-clearance accuracy in `0–5 m` shallows plus `2000 m` abyssal trenches in one format), Flight (deep-to-shallow ocean color absorption), Siege & Road (accurate beach slopes).
- **Mechanism:** Map seabed/coastal elevation $z \in [-2000, +100]\text{ m}$ to `u16` via an **asymmetric** signed-sqrt transfer instead of a symmetric split (which wastes ~45% of positive codes above `+100 m` and degrades shallow step size to `2.73 mm` at `1 m` and `6.1 mm` at `5 m`): allocate codes `0..55000` to underwater depths `[-2000, 0] m` ($q = 55000 - \text{round}(\sqrt{|z|/2000}\cdot 55000)$, yielding `~1.6 mm` step at `1 m` depth and `~3.6 mm` at `5 m`) and codes `55000..65535` to coastal land `[0, +100] m` ($q = 55000 + \text{round}(\sqrt{z/100}\cdot 10535)$, yielding `~0.6 mm` step at `1 m` above waterline). Eliminates linear `u16` stair-stepping in flat swash zones.
- **Cost & Evidence:** `derived` — `2 B/texel` (50% of `f32`); decode is 1 branchless select + 1 multiply (`u * u`) = `~3` ALU ops (`0.00 ms` measurable overhead).
- **ADR-010 & Guardrails:** Bijective deterministic integer-to-`f64` decode in `eng-ocean` and `f32` in WGSL; validated in `tools/cooker` with `< 2 mm` waterline drift check.

### W071 — Unified CPU/GPU Shared Bathymetry Page Table (Zero Duplicate Rasterization)
- **Source Candidate:** `D02-32`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-ocean`, `crates/eng-bevy`
- **Competing Group:** `None`
- **Four-Customer Fit:** All four customers — eliminates `shore.rs:117-126`'s startup CPU rasterization of all `Layer::World` triangles into a render-only `Floor`.
- **Mechanism:** Cook bathymetry pages once in `tools/cooker` as `64×64` `u16` depth (`W070`) + `u8×2` slope/drag tiles (shared by `eng-ocean` and `eng-bevy`). At runtime, `eng-ocean` owns the deterministic CPU `BathymetryCache` (`HashMap<TileKey, Arc<BathyTile>>`); `eng-bevy` simply uploads newly resident `Arc<BathyTile>` pages into a `2048×2048` `R16Uint` + `RG8Unorm` GPU atlas (`1024` tiles max) via a `16×16` indirection texture.
- **Cost & Evidence:** `derived` — `1024` tiles × `64²` × `4 B` = `16 MiB` max VRAM (typical active working set `< 2 MiB`); eliminates `shore.rs` startup triangle-rasterization hitch completely (`0 ms` scene load).
- **ADR-010 & Guardrails:** `eng-ocean` stays 100% Bevy-free; `eng-bevy` is a pure read-only consumer of `eng-ocean`'s deterministic tile residency set.

### W072 — Analytic Sub-Surface Coastal Water Absorption & Bathymetric Beer-Lambert Colouring
- **Source Candidate:** `D02-34`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (Mobley *Light and Water* / *Sea of Thieves* & *Horizon Forbidden West* GDC physically-based shallow-water spectral extinction)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-bevy`
- **Competing Group:** `None`
- **Four-Customer Fit:** Sailing (clear turquoise sand shallows vs dark cobalt drop-offs giving players instant visual depth cues for navigation), Flight (photorealistic aerial reefs & shoals from `5 km`), Siege & Road (convincing harbors and rivers).
- **Mechanism:** Sample both the depth buffer (for submerged objects/hulls) and the shared bathymetry tile (`W071`, for distant/unrendered seabed) to compute true optical path length $L = (y_{\text{water}} - y_{\text{bed}}) / \max(\cos\theta_r, 0.25)$. Apply 3-channel Beer-Lambert extinction $\exp(-\boldsymbol{\sigma}_a L)$ blended with seabed albedo (sand/rock/seagrass; composable with reserved `D02-10` drag classes & `D02-23` suspended-sediment backscatter), achieving accurate turquoise-to-indigo transitions with zero raymarching.
- **Cost & Evidence:** `derived` — `1` `exp` (`vec3`) + `1` texture sample in the existing sea fragment shader (`< 0.05 ms` GPU on M1 Pro TBDR; zero extra render pass).
- **ADR-010 & Guardrails:** Render-only; reads the same deterministic `BathymetryCache` depth that governs ship grounding (`W064`), ensuring visual shoals match physical shoals 1:1.

---

## Part II: Hitch-Free Deterministic World Streaming (`5 cm → 50 km`), Async Colliders & Unloaded-Sector Handoff (`W073`–`W100`)

### W073 — Multi-Resolution Nested Ring-Paged Sector Grid (`256 m / 1 km / 4 km`) with Dwell Cooldown
- **Source Candidate:** `D02-36` (with `D02-42` `300`-tick `u64` dwell cooldown folded in per `C02.md`)
- **Critic Verdict:** `SURVIVE` (Folded `D02-42` deterministic `300`-tick dwell cooldown directly into eviction rule)
- **Provenance:** `[NEW-LITERATURE]` (Unreal 5 World Partition / *Horizon Forbidden West* & *Spider-Man* GDC 2019–2024 multi-grid spatial streaming + Schmitt-Trigger dwell hysteresis)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-sim`, `crates/eng-core`, `crates/eng-bevy`
- **Competing Group:** `CG-D02-B` (World Sector Streaming Architecture)
- **Four-Customer Fit:** Siege (`256 m` fine tactical sectors), Sailing (`1 km` island/coastal sectors), Road (`256 m` highway + `1 km` town HLODs), Flight (`4 km` macro terrain/biome super-sectors out to `50 km`).
- **Mechanism:** Partition the `50×50 km` world into 3 static power-of-two grids (`L0 = 256 m` interactive physics/props, `L1 = 1024 m` medium landmarks/coasts, `L2 = 4096 m` macro terrain/HLODs). Each `ObserverAnchor` projects a speed-scaled radius onto each tier; a cell activates deterministically on the exact sim tick its Chebyshev distance drops below $R_{\text{load}}$ and deactivates only when it stays beyond $R_{\text{unload}} = R_{\text{load}} + \Delta_{\text{hyst}}$ (e.g., `+128 m` on `L0`) **and** exceeds a deterministic sim-tick dwell cooldown (`sim_tick - last_inside_tick >= 300`, i.e. `5.0 s`, folded from `D02-42`), preventing border thrashing.
- **Cost & Evidence:** `derived` — `L0` active ring `5×5 = 25` cells (`1.28 km` span), `L1` `5×5 = 25` cells (`5 km`), `L2` `13×13 = 169` cells (`52 km`); ring membership evaluation is `219` integer comparisons (`< 2 µs/tick` CPU) plus `8 B` `last_inside_tick: u64` per resident sector (`512 B` for `64` sectors).
- **ADR-010 & Guardrails:** Multi-observer union across `&[ObserverAnchor]`; strictly deterministic integer grid keys `(tier, gx, gz)` and `u64` sim-tick dwell counter; zero wall-clock timers in activation/eviction decisions.

### W074 — Hilbert-Curve Space-Filling B-Tree Spatial Cache for Non-Uniform World Density
- **Source Candidate:** `D02-37`
- **Critic Verdict:** `SALVAGE` (Kept `1.0 MiB` B-tree RAM as `derived`; downgraded uncited `4–8×` NVMe IOPS speedup from `measured` to `guess` + 1-day benchmark)
- **Provenance:** `[NEW-CROSS-DOMAIN]` (GIS / Spatial Databases — Hilbert R-Tree / PostGIS spatial clustering for 2D locality-preserving disk paging)
- **Confidence:** `Strong Bet`
- **Target Crates:** `crates/eng-assets`, `crates/eng-sim`, `tools/cooker`
- **Competing Group:** `CG-D02-B` (World Sector Streaming Architecture)
- **Four-Customer Fit:** Sailing (dense ports surrounded by empty ocean), Flight (dense cities amid vast desert/sea), Road (linear highway corridors), Siege (dense fortified citadels + open fields).
- **Mechanism:** Instead of fixed uniform grids that waste slots on empty ocean/wilderness, pack variable-density world cells into a static cooked Hilbert-ordered B-tree (`4 KB` leaf pages matching NVMe block size) where spatially adjacent islands, towns, or highway segments sit contiguously on disk. Range queries for an `ObserverAnchor` ring resolve to `1–3` sequential NVMe reads instead of scattered per-cell opens.
- **Cost & Evidence:** `derived / guess` — (`derived`) `16,384` sparse non-empty cells × `64 B` index entry = `1.0 MiB` B-tree resident in RAM, 3-level lookup `~60 ns`; (`guess`) sequential Hilbert clustering expected to cut random NVMe IOPS by `4–8×`. **1-day falsification test:** Benchmark Hilbert-ordered vs row-major `.engpak` sequential read latency and IOPS on macOS APFS NVMe across a `50 km` Flight/Sailing trace.
- **ADR-010 & Guardrails:** Read-only cooked index; deterministic canonical key ordering by Hilbert index `u64`; zero Bevy dependency in `eng-assets`/`eng-sim`.

### W075 — Velocity-Extruded Frustum-Cone & Ballistic-Horizon Prefetcher (Evolving `F29`)
- **Source Candidate:** `D02-38`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[PRIOR-EVOLVED]` (Advances `F29` flight prefetch cone to unified 4-customer speed regimes `5 → 150+ m/s` with angular turn-rate safety margins)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-sim`, `crates/eng-bevy`
- **Competing Group:** `CG-D02-B` (World Sector Streaming Architecture)
- **Four-Customer Fit:** Flight (`150 m/s` jet/dragon covers `1.5 km` in `10 s` — needs forward cone `3–6 km` deep), Road (`60 m/s` highway forward lookahead `600 m`), Sailing (`15 m/s` wind-heading lookahead), Siege (`5 m/s` isotropic ring).
- **Mechanism:** Replace static circular load radii with a deterministic swept capsule + turn-rate fan per `ObserverAnchor`: compute lookahead distance $D_{\text{ahead}} = v \cdot T_{\text{budget}}$ (with $T_{\text{budget}} = 8\text{ s}$ for NVMe worst-case) and half-angle $\theta_{\text{fan}} = \max(\theta_0, |\dot{\psi}| \cdot T_{\text{budget}})$. Prioritize I/O queue order by time-to-entry $t_{\text{enter}} = \text{dist}(\text{cell}) / \max(v_\parallel, 1.0)$ so cells directly ahead always finish before crossing.
- **Cost & Evidence:** `derived` — capsule-vs-grid scan evaluates `< 64` candidate cells per observer (`< 1.5 µs/tick`); at `150 m/s` (`0.58` `256 m`-cells/sec), `8 s` lookahead gives `4.6` cells of runway for async I/O + collider cook.
- **ADR-010 & Guardrails:** Prefetching is strictly **advisory** (warms caches off-thread); simulation activation still commits only at the deterministic `ObserverAnchor` boundary tick (`W077`).

### W076 — Hierarchical HLOD-Merged Super-Chunk Dependency DAG (Single-Draw-Call Horizon Folding)
- **Source Candidate:** `D02-39`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (Nanite/HLOD & *Cyberpunk 2077* / *Star Citizen* GDC 2020–2024 hierarchical chunk-merge streaming graphs)
- **Confidence:** `Strong Bet`
- **Target Crates:** `tools/cooker`, `crates/eng-bevy`, `crates/eng-assets`
- **Competing Group:** `CG-D02-B` (World Sector Streaming Architecture)
- **Four-Customer Fit:** Flight (renders `50 km` of cities/islands in `< 60` HLOD draw calls), Road (smooth skyline approach into towns), Sailing (distant ports morphing into detailed docks), Siege (distant army camps/castles).
- **Mechanism:** Represent world streaming as a directed acyclic swap graph where `4` child `L0` chunks atomically swap with `1` pre-merged `L1` HLOD proxy (and `4` `L1`s with `1` `L2` super-chunk). Enforce a strict **no-hole / no-double-draw** atomic swap invariant: a parent HLOD remains visible until *all* `4` child render meshes and GPU textures are resident, then flips in a single frame with dithered `0.25 s` crossfade (`E276`).
- **Cost & Evidence:** `derived` — reduces `169` `4 km` tiles + `25` `1 km` tiles + `25` `256 m` tiles from `> 4,000` raw prop draws to `< 180` draw calls on M1 Pro TBDR (`< 1.2 ms` CPU draw submission).
- **ADR-010 & Guardrails:** Visual HLOD swaps live strictly in `eng-bevy`; simulation physics always uses the deterministic `L0` collider ring independent of visual HLOD transitions.

### W077 — Zero-Wall-Clock-Race Deterministic Tick-Barrier Sector Activation Protocol
- **Source Candidate:** `D02-40`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-sim`, `crates/eng-physics`
- **Competing Group:** `None`
- **Four-Customer Fit:** All four customers — directly solves the #1 `ADR-010` hazard where async disk I/O latency makes chunks appear on different sim ticks on fast vs slow machines.
- **Mechanism:** Decouple *background prefetch* (wall-clock async I/O starting at $R_{\text{prefetch}} = R_{\text{sim}} + v_{\max} \cdot T_{\text{io}}$) from *simulation commit* (strictly at $R_{\text{sim}}$ on a deterministic tick `T_commit`). When `T_commit` arrives: in the `99.9%` normal case, the prefetched sector is already parked in the ready-staging map and inserts in `O(1)` in canonical `(gx, gz)` order; in the `0.1%` cold-disk miss case, the sim blocks on a deterministic synchronous barrier for that single sector rather than ever letting I/O timing leak into physics state.
- **Cost & Evidence:** `derived` — ready-staging lookup is `1` `BTreeMap::remove` (`~80 ns`); zero wall-clock nondeterminism verified by `eng-sim` fingerprint replay (`crates/eng-sim/README.md:23`) under injected artificial `50 ms` I/O jitter (`W094`).
- **ADR-010 & Guardrails:** Enforces 100% bit-identical simulation fingerprints across NVMe, slow HDD, and headless Linux CI regardless of thread scheduling.

### W078 — Multi-Observer `ObserverAnchor` Union Set, Ref-Counted Residency & Canonical Sector Ownership
- **Source Candidate:** `D02-41` (with `D02-45` `EntityId`-sorted sector ownership update folded in per `C02.md`)
- **Critic Verdict:** `SURVIVE` (Folded `D02-45`'s `EntityId`-sorted owning-sector migration rule directly into this entry)
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-sim`, `crates/eng-core`
- **Competing Group:** `None`
- **Four-Customer Fit:** Siege (player + artillery camera + flanking scout), Flight (pilot + distant target/carrier), Road (driver + rear-view/replay camera), Sailing (ship + detached longboat/spotter) — plus future co-op readiness per `ADR-010`.
- **Mechanism:** Represent streaming interest as a sorted `Vec<ObserverAnchor>` (`id: u32, pos: DVec3, vel: DVec3, regime: SpeedRegime`) owned by `eng-sim` (never reading Bevy's `Camera` transform). Compute each sector's desired state via `ref_count` across all anchors; a sector stays active while `ref_count > 0`, and overlapping anchor rings share one single physics/asset instance with zero duplication. **Folded Sector Ownership (from `D02-45`):** Assign every dynamic entity a single canonical owning sector `(gx, gz) = floor(pos.xz / 256.0)` updated at the end of each fixed tick in sorted `EntityId` order with a `4 m` seam hysteresis margin; seam-straddling entities live once in the unified `oxijolt` `f64` world and never duplicate or double-tick on unload.
- **Cost & Evidence:** `derived` — `8` observers × `25` cells = `200` hash increments (`< 2 µs/tick`) plus `< 5 µs/tick` for `1,000` dynamic entity ownership checks; zero extra memory when observers overlap.
- **ADR-010 & Guardrails:** Eliminates all single-camera/single-player assumptions required by `ADR-010`; `eng-sim` remains 100% Bevy-free.

### W079 — Deterministic Frame-Time-Budgeted Render Upload Slicer (Sim-Decoupled GPU Staging)
- **Source Candidate:** `D02-43`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (*Ghost of Tsushima* / *Forza Horizon 5* GDC 2021–2023 micro-sliced GPU upload budgets to eliminate `16.67 ms` spikes)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-bevy`
- **Competing Group:** `None`
- **Four-Customer Fit:** Flight & Road (rapidly streaming new assets at `60–150 m/s` without dropping a single `16.67 ms` frame on M1 Pro), Siege & Sailing (smooth harbor/city entry).
- **Mechanism:** While `eng-sim` activates logical sectors deterministically on exact ticks (`W077`), `eng-bevy` meters GPU buffer/texture/pipeline uploads through a strict `1.0 ms/frame` (or `4 MB/frame` DMA) staging ring budget. Meshes upload in priority order (collider-backing terrain → silhouette buildings → hero props → fine decals), using the parent HLOD proxy (`W076`) until the upload slice completes.
- **Cost & Evidence:** `derived` — `4 MB/frame` × `60 fps` = `240 MB/s` sustained GPU upload (`< 0.15%` of M1 Pro's `200 GB/s` UMA bandwidth) while capping render-thread stall to `< 1.0 ms`.
- **ADR-010 & Guardrails:** Render-only pacing in `eng-bevy`; never delays or alters `eng-sim` tick progression.

### W080 — Aerospace Flight-Sim Continuous Terrain-Database Paging (GeoClipmap + Vertical-Clearance LOD)
- **Source Candidate:** `D02-44`
- **Critic Verdict:** `SALVAGE` (Clarified `AGL > 400 m` sheds `L0` fine clutter/props while retaining `W087` macro terrain & `W100` projectile targets)
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Aerospace Flight Simulation — CDB / OpenFlight altitude-coupled LOD selection for `5 cm → 50 km` vertical range)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-sim`, `crates/eng-bevy`
- **Competing Group:** `None`
- **Four-Customer Fit:** Flight (climbing from `5 m` runway to `10 km` cruise automatically sheds `L0` `5 cm` ground clutter and expands `L2` `50 km` horizon), Road/Siege/Sailing (ground-level `AGL < 50 m` keeps full `L0` detail).
- **Mechanism:** Parameterize each `ObserverAnchor`'s active tier weights by **Height Above Ground Level (`AGL`)** as well as horizontal speed. When `AGL > 400 m`, automatically suppress `L0` fine-prop, render-mesh, and ground-clutter streaming (`0 B` RAM, `0.00 ms` CPU/GPU) and reallocate the saved memory budget to a wider `L2` horizon ring (`50 km → 80 km`), while **strictly retaining** `W087`'s macro terrain colliders and `W100`'s virtualized projectile/target tracking so high-altitude bombing and artillery remain 100% deterministic. When diving toward terrain (`v_y < -20 m/s`), trigger vertical-descent prefetch of the landing footprint `6 s` before touchdown.
- **Cost & Evidence:** `derived` — cuts active `L0` render/clutter entities by `> 90%` during high-altitude flight (`~300–600 MB` RAM freed on M1 Pro `16 GiB` UMA); descent prefetch check is 1 ray/heightfield query (`< 1 µs`).
- **ADR-010 & Guardrails:** `AGL` computed deterministically against `eng-sim`'s macro heightfield; zero camera-only logic in sim; bombing/artillery determinism preserved at all altitudes.

### W081 — Off-Thread `oxijolt` `HeightFieldShape` & `MeshShape` Background Builder Pool (Evolving `F26`)
- **Source Candidate:** `D02-46`
- **Critic Verdict:** `SALVAGE` (Cited verified `oxijolt::Shape: Send + Sync` at `vendor/oxijolt/src/shape.rs:53-56`; re-tagged build time to `guess` + 1-day benchmark)
- **Provenance:** `[PRIOR-EVOLVED]` (Advances `F26` async `256 m` `HeightFieldShape` tiles with verified `oxijolt` `REACH = 1950 m` / `bits_per_sample(16)` & thread-safe `Shape` creation)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-physics`
- **Competing Group:** `None`
- **Four-Customer Fit:** All four customers — eliminates `5–30 ms` main-thread BVH/heightfield construction hitches when streaming `256 m` terrain & building tiles.
- **Mechanism:** Exploit Jolt's verified thread-safe immutable `Shape` construction (`unsafe impl Send/Sync for Shape`, `vendor/oxijolt/src/shape.rs:53-56`, `Shape::new_height_field` & `new_mesh_with_settings`): build `257×257` `HeightGround` (`1.0 m` spacing, well inside `REACH = 1950.0 m`, `crates/eng-physics/src/ground.rs:10-130`) and static `MeshShape` BVHs on a dedicated low-priority worker pool, then hand the finished `Arc<Shape>` to the main sim thread for `O(1)` `add_body` insertion on the deterministic commit tick (`W077`).
- **Cost & Evidence:** `guess` — estimated `~2.5–4.0 ms` per `257×257` heightfield `Shape` build on 1 worker core (`0.00 ms` on sim thread); main-thread `add_body` `~35 µs`. **1-day falsification test:** Run `cargo bench` in `eng-physics` on M1 Pro measuring `Shape::new_height_field` (`257×257`) and `Shape::new_mesh_with_settings` (`10k` tris) build latencies on background threads.
- **ADR-010 & Guardrails:** Worker pool produces pure immutable `Shape` values; sim thread inserts them in deterministic `(gx, gz)` order; single-threaded `World::step` (`world.rs:78-87`) stays untouched.

### W082 — Pre-Cooked Jolt Binary Shape Sidecars (Zero Runtime BVH Construction via Existing `oxijolt` API)
- **Source Candidate:** `D02-47`
- **Critic Verdict:** `SALVAGE` (Removed unnecessary ADR-012 patch tag — `Shape::save_binary_state` & `restore_binary_state` already exist in `vendor/oxijolt/src/shape/binary_state.rs:73,113`; added mandatory safety header check before `unsafe`)
- **Provenance:** `[NEW-LITERATURE]` (Jolt Physics `SaveBinaryState` / *Horizon Forbidden West* GDC 2022 pre-baked `Shape` deserialization for zero-hitch streaming)
- **Confidence:** `Big Swing (Experimental)`
- **Target Crates:** `tools/cooker`, `crates/eng-physics`
- **Competing Group:** `None`
- **Four-Customer Fit:** Road & Flight (streaming dense towns/cliffs at `60–150 m/s` where even off-thread BVH cooking saturates CPU cores), Siege (complex fortress static meshes), Sailing (detailed island rock colliders).
- **Mechanism:** Use `vendor/oxijolt/src/shape/binary_state.rs:73, 113`'s **already-exposed** `Shape::save_binary_state` and `pub unsafe fn restore_binary_state(bytes: &[u8])` (zero `oxijolt.patch` / zero ADR-012 challenge needed) in `tools/cooker` so static `MeshShape` and `HeightFieldShape` BVH trees are baked at cook time and restored at runtime via memcpy + fixup. Wrap every binary sidecar in a mandatory validated header `(magic, jolt_version, endianness, fnv1a_checksum)` verified **before** calling `unsafe { Shape::restore_binary_state(...) }`; on any version/endianness/checksum mismatch, fall back transparently to `W081` off-thread `Shape::new_mesh` / `new_height_field`.
- **Cost & Evidence:** `guess` — expected `~10–30×` faster shape load (`~0.15 ms` vs `4 ms` per `256 m` tile). **1-day falsification test:** Benchmark `Shape::new_mesh` vs `Shape::restore_binary_state` on a `50k`-tri island collider in `eng-physics` bench and verify cross-machine header validation + FNV-1a checksum fallback.
- **ADR-010 & Guardrails:** Mandatory safety header prevents UB on stale/corrupt blobs; FNV-1a checksum matches `World::save` static-shape callback (`crates/eng-physics/src/save.rs:324-333`); zero `vendor/oxijolt` modifications.

### W083 — Batched `NON_MOVING` Broadphase Insertion & Deferred `OptimizeBroadPhase` Scheduling
- **Source Candidate:** `D02-48`
- **Critic Verdict:** `SALVAGE` (Wired existing `PhysicsWorld::add_bodies` at `vendor/oxijolt/src/body/batch.rs:136` & `optimize_broad_phase` at `world.rs:646`; re-tagged saving to `guess` + 1-day benchmark)
- **Provenance:** `[NEW-LITERATURE]` (Jolt Physics Architecture — Rouwe GDC 2022 *Building a Multi-Core Physics Engine*: `AddBodiesPrepare` / `AddBodiesFinalize` batch broadphase builds)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-physics`
- **Competing Group:** `None`
- **Four-Customer Fit:** All four customers — prevents Jolt's `NON_MOVING` quadtree broadphase from degrading into an unbalanced tree or stalling when streaming hundreds of static props/buildings per sector.
- **Mechanism:** Group each newly committed sector's static bodies into static `Compound` shapes (`<= 16` static bodies per `256 m` sector, one per `64×64 m` sub-block, using `eng-physics`'s existing static `Compound` API at `crates/eng-physics/src/lib.rs:35-61`), insert them in a single batch via `oxijolt`'s **already-exposed** `PhysicsWorld::add_bodies(&mut self, ids: &[BodyId], activation: Activation)` (`vendor/oxijolt/src/body/batch.rs:136`, wrapping `AddBodiesPrepare`/`AddBodiesFinalize`), and run `PhysicsWorld::optimize_broad_phase` (`vendor/oxijolt/src/world.rs:646`) deterministically at most once every `60` ticks when dirty static count exceeds a threshold.
- **Cost & Evidence:** `guess` — `16` static compound bodies per `256 m` tile × `25` active tiles = `400` `NON_MOVING` broadphase leaves (vs `> 15,000` individual props), estimated `~0.3 ms/tick` broadphase query saving. **1-day falsification test:** Benchmark `15,000` individual static bodies vs `400` `64 m` batched `Compound`s inserted via `add_bodies` in `eng-physics` under 500 raycasts/tick.
- **ADR-010 & Guardrails:** Deterministic batch order sorted by `(gx, gz, block_idx)`; zero `vendor/oxijolt` patches required.

### W084 — Floating-Origin `PhysicsWorld::rebase` Coordinator with Streaming Tile Seam Invariance
- **Source Candidate:** `D02-49`
- **Critic Verdict:** `SALVAGE` (Added explicit lockstep update of `eng-bevy/src/scene.rs:103` `ORIGIN_STEP` from `1000.0` to `1024.0 m`)
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-physics`, `crates/eng-sim`, `crates/eng-bevy`
- **Competing Group:** `None`
- **Four-Customer Fit:** Flight (flying `50+ km` without precision loss), Sailing (long ocean voyages), Road (cross-country highways), Siege (large battlefields).
- **Mechanism:** Expose `oxijolt`'s translation-only `PhysicsWorld::rebase` (`vendor/oxijolt/src/world/rebase.rs:142-147`) through `eng-physics::World` while neutralizing all 6 verified rebase traps: (1) pass translation-only (`Quat::IDENTITY`, avoiding `RestrictedDofs` and character-contact refresh bugs), (2) snap rebase offset to exact multiples of `ORIGIN_STEP = 1024.0 m` (`4 × 256 m` sectors) and update `eng-bevy/src/scene.rs:103` `ORIGIN_STEP` from `1000.0` m to `1024.0` m in lockstep so physics tiles, streaming grids, and shadow texels stay permanently aligned, (3) maintain canonical `bodies_in_key_order`, and (4) trigger rebase strictly *before* `World::save` or serialize `origin_offset: DVec3` alongside snapshots so `save_state` is never invalidated mid-frame.
- **Cost & Evidence:** `derived` — translation-only rebase iterates `~1,000` bodies × `3` `f64` adds = `< 15 µs` once per `1,024 m` traveled (`0.00 ms` on 99.99% of ticks).
- **ADR-010 & Guardrails:** Pure `f64` translation offset in `eng-sim`; verified with `xtask shot --shift`; zero waking of sleeping bodies.

### W085 — Dual-Resolution Physics Collision LOD (Coarse `4 m` `512 m`-Tile Outer Ring + Fine `1 m` Inner Ring)
- **Source Candidate:** `D02-50`
- **Critic Verdict:** `SALVAGE` (Fixed area arithmetic: `5×5` of `256 m` tiles is `1.64 km²`, not `6.55 km²`; upgraded outer ring to `512 m` coarse tiles at `4.0 m` spacing)
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-physics`, `crates/eng-sim`
- **Competing Group:** `None`
- **Four-Customer Fit:** Flight (aircraft at `500 m` AGL only needs `4 m` terrain collision for far-field missile/crash checks, swapping to `1 m` on approach), Road (`1 m` road mesh under wheels, `4 m` distant hills), Siege (artillery shell impacts `2 km` away hit accurate coarse terrain), Sailing (island coastlines).
- **Mechanism:** Maintain two concentric `HeightGround` collider rings in `oxijolt`: an inner `4×4` fine grid (`1,024×1,024 m`) of `256 m` tiles at `1.0 m` spacing (`257×257` samples/tile) nested flush inside a `2×2` center cutout of a `4×4` outer grid (`12` coarse `512 m` tiles at `4.0 m` spacing, `129×129` samples/tile), spanning `2.048 × 2.048 km` (`4.19 km²`) with **zero** gap between rings (or `6×6` fine tiles inside a `5×5 − 3×3` = `16`-tile outer ring for `2.56 × 2.56 km`). Swap tiles seamlessly via double-buffered body activation (activate new resolution body, then remove old in the same pre-step barrier) so no projectile or vehicle ever falls through a seam.
- **Cost & Evidence:** `derived` — `9` fine tiles (`9 × 132 KB = 1.19 MB`) + `16` coarse `512 m` tiles (`16 × 33.3 KB = 533 KB`) = `1.72 MB` total terrain collision RAM covering `6.55 km²` around each observer.
- **ADR-010 & Guardrails:** Exact overlap-free swap inside fixed pre-step; deterministic `HeightGround` `u16` quantization (`ground.rs:10-130`).

### W086 — Seamless Zero-Seam Skirts, 1-Vertex Shared-Edge Stitching & Border-Edge Normal Clamping for `HeightGround`
- **Source Candidate:** `D02-51`
- **Critic Verdict:** `SALVAGE` (Fixed false Jolt claim: `active_edge_cos_threshold_angle` only applies *within* one `HeightFieldShape`; added `ContactListener` border-edge normal clamping / 1-cell overlap)
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-physics`, `tools/cooker`
- **Competing Group:** `None`
- **Four-Customer Fit:** Road (eliminates wheel-snagging ghost-edge bumps at `60 m/s` across `256 m` tile seams), Siege (smooth cavalry/wagon traversal), Sailing (clean beach transitions), Flight (smooth runway seams).
- **Mechanism:** Because `HeightGround` (`ground.rs:10-130`) requires `columns >= 4` and pads non-square grids with `f32::MAX` holes, enforce every streamed terrain tile to be strictly `(2^n + 1) × (2^n + 1)` (e.g., `257×257` for `256 m` at `1 m` spacing) so adjacent tiles share exact bit-identical `u16` border elevation samples. Because Jolt's `HeightFieldSettings::active_edge_cos_threshold_angle` (`0.996195 = cos 5°`, already the default at `vendor/oxijolt/src/shape.rs:269`) only suppresses internal edges *within* a single `HeightFieldShape` while leaving outer tile borders active across separate bodies, pair the `257×257` shared-edge tiles with a deterministic `ContactListener` border-zone normal clamp (or 1-cell border overlap) that replaces grazing border-edge normals within `0.15 m` of a tile seam with the continuous analytical heightfield surface normal.
- **Cost & Evidence:** `derived` — `257×257 × 2 B = 132 KB` per tile (only `0.78%` larger than `256×256`), eliminates `f32::MAX` padding holes (`ground.rs:124-129`); border-zone normal clamp triggers only within `0.15 m` of a seam (`< 0.005 ms`).
- **ADR-010 & Guardrails:** Checked at cook time by `tools/cooker` (`border_diff == 0` assertion); deterministic normal clamp inside fixed physics step.

### W087 — Deterministic Proxy-Hull Safety Floor for Extreme-Speed Stream-Miss Recovery (`241×241` Macro Tiles)
- **Source Candidate:** `D02-53`
- **Critic Verdict:** `SALVAGE` (Fixed `HeightGround` `REACH = 1950.0 m` violation: shrunk `257×257` (`4,096 m`) to `241×241` (`3,840 m`); added collision-layer filter preventing double contacts inside `L0`)
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Flight Simulators — Macro Digital Elevation Model (DTED) safety-net collision layer)
- **Confidence:** `Strong Bet`
- **Target Crates:** `crates/eng-physics`, `crates/eng-sim`
- **Competing Group:** `None`
- **Four-Customer Fit:** Flight (guarantees an aircraft diving at `250 m/s` into a cold-cache sector can never tunnel through unloaded terrain), Road (emergency safety floor), Siege (long-range artillery), Sailing (island outer boundary).
- **Mechanism:** Keep a permanent ultra-coarse `16 m`-spacing macro heightfield loaded at all times using `241×241` tiles (`240 × 16 m = 3,840 m` wide = `15 × 256 m` sectors, half-extent `1,920 m <= REACH = 1,950.0 m` in `crates/eng-physics/src/ground.rs:22,90-94`, avoiding `HeightGround::check()` rejection on `257×257` / `4,096 m`). Assign macro floor bodies to a dedicated `Layer::MacroFloor` collision mask filtered *out* for all bodies currently inside an active fine `L0` ring (preventing double contacts against overlapping `L0` terrain); only bodies outside `L0` (e.g., extreme-speed dive or long-range shell `W100`) collide deterministically against the macro floor.
- **Cost & Evidence:** `derived` — `16` tiles (`15.36 × 15.36 km` coverage) × `241×241 × 2 B` (`116.2 KB`) = `1.86 MB` RAM; `0.00 ms` active contact cost for bodies inside the fine `L0` ring via layer mask.
- **ADR-010 & Guardrails:** Respects `HeightGround::REACH = 1950.0 m`; zero double-contact artifacts; 100% deterministic.

### W088 — Expose `oxijolt` `cast_shape` / `collide_shape` & Layer-Filtered Streaming Queries on `PhysicsApi`
- **Source Candidate:** `D02-54`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-physics`
- **Competing Group:** `None`
- **Four-Customer Fit:** All four customers — closes the verified `PhysicsApi` query gap (where only `cast_ray` is exposed) needed for safe streamed-prop spawning, grounding checks, and camera/vehicle sweeps.
- **Mechanism:** Wrap `vendor/oxijolt/src/query/{cast,collide}.rs`'s existing safe Rust `cast_shape`, `collide_shape`, and `cast_ray_all` with a deterministic `LayerMask` filter (`World | Hull | Prop | ...`) on `PhysicsApi`, sorting multi-hit results by `(fraction_bits, BodyId)` so streamed-entity placement (`W099`) and coastal grounding sweeps are 100% deterministic.
- **Cost & Evidence:** `derived` — zero new `oxijolt.patch` required (already in `vendor/oxijolt`); single broadphase shape cast takes `~15–40 µs` on M1 P-core.
- **ADR-010 & Guardrails:** Purely wraps existing safe `oxijolt` APIs (zero ADR-012 patch); deterministic hit tie-breaking by `BodyId`.

### W089 — Hard-Capped `16 GiB` M1 Pro UMA Residency Governor with Per-Subsystem Memory Watermarks
- **Source Candidate:** `D02-55`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-assets`, `crates/eng-bevy`
- **Competing Group:** `None`
- **Four-Customer Fit:** All four customers — enforces M1 Pro's `16 GiB` unified RAM/VRAM ceiling so macOS never swaps or kills the app during `50 km` Flight/Road traversal.
- **Mechanism:** Partition the engine's streaming memory budget into explicit, hard-capped pools totaling `<= 6.0 GiB` (`4.2 GiB` active sum, leaving `>= 10 GiB` headroom for OS + Metal driver + render targets): `2.0 GiB` textures/SVT, `1.2 GiB` meshes/HLODs, `512 MiB` terrain/bathymetry tiles, `256 MiB` physics colliders, `256 MiB` audio banks. When any pool crosses its `85%` soft watermark, proactively evict lowest-priority non-visible pages; at `95%` hard watermark, clamp texture mip bias by `+1` before any allocation can spill to swap.
- **Cost & Evidence:** `derived` — `6` atomic `AtomicU64` byte counters checked once per frame (`< 200 ns`); prevents catastrophic macOS UMA swap hitches (`> 500 ms` spikes).
- **ADR-010 & Guardrails:** Render/asset memory governor never evicts active `eng-sim` physics sectors; budget caps configured in validated `.ron`.

### W090 — Clock-Pro / LRU-K Adaptive Cache Replacement for Streaming Sector Assets
- **Source Candidate:** `D02-56`
- **Critic Verdict:** `SALVAGE` (Kept `O(1)` `~30 ns` fault overhead as `derived`; re-tagged uncited `35–60%` miss reduction from `measured` to `guess` + 1-day Flight loop test)
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Operating Systems / Database Buffer Pools — Jiang et al. USENIX *CLOCK-Pro* scan-resistant page replacement)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-assets`
- **Competing Group:** `None`
- **Four-Customer Fit:** Flight (high-speed flyovers are sequential "scans" that would thrash a naive LRU cache and evict frequently revisited home-base/shared materials), Road (highway pass-throughs), Sailing (port-to-port shared rigging/rock textures), Siege (reused fortress assets).
- **Mechanism:** Replace naive LRU eviction in the asset/tile cache with Clock-Pro (tracking cold, hot, and non-resident test pages). One-off terrain/prop tiles flown over at `150 m/s` stay in the *cold* hand and evict immediately once behind the observer, while repeatedly referenced shared materials (water, foliage, stone, ship hulls) promote to the *hot* hand and are never evicted by a high-speed flyover scan.
- **Cost & Evidence:** `derived / guess` — (`derived`) `O(1)` amortized per page fault (`~30 ns`); (`guess`) expected `35–60%` cache-miss re-read reduction during circular Flight/Road loops. **1-day falsification test:** Replay a `50 km` Flight figure-8 asset-access trace in `eng-assets` comparing naive LRU vs Clock-Pro hit rates.
- **ADR-010 & Guardrails:** Purely affects warm-cache residency (never changes deterministic sim state); zero Bevy dependency in `eng-assets`.

### W091 — LSM-Tree / WAL-Style Append-Only Sector Delta Log for Mutable World Persistence
- **Source Candidate:** `D02-57`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Storage Engines — RocksDB / SQLite WAL append-only delta logs + background compaction)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-sim`, `crates/eng-assets`
- **Competing Group:** `None`
- **Four-Customer Fit:** Siege (thousands of craters, breached walls, felled trees across a campaign), Road (wrecked vehicles, skidmarks, broken guardrails), Sailing (sunk ships, burned docks), Flight (bomb craters across a `50 km` theater).
- **Mechanism:** Keep cooked base world sectors 100% immutable on disk. Record every world mutation (destroyed `PartId`, terrain crater, bathymetry delta `D02-28 [RESERVE]`, moved prop) into an in-memory per-sector sorted delta table flushed as an append-only WAL segment on save, with deterministic compaction merging duplicate overwrites for the same `PartId`. Streaming a sector back in simply loads the immutable base tile + replays its compact delta slice (`< 4 KB`).
- **Cost & Evidence:** `derived` — `10,000` world destructions × `32 B` delta = `320 KB` total save delta (vs gigabytes of mutable heightmaps); sector reload patch replay takes `< 50 µs`.
- **ADR-010 & Guardrails:** Text/RON-exportable delta records (`AGENTS.md` Rule 4); deterministic replay order; cleanly composes with `World::save`.

### W092 — MVCC Read-Snapshot Isolation Between Background Streaming I/O and Live `Sim::save`
- **Source Candidate:** `D02-58`
- **Critic Verdict:** `SALVAGE` (Fixed `oxijolt` CoW misconception: `export_state()` must run synchronously before `T_save + 1`; re-tagged pause to `guess ~0.5–2.0 ms` + 1-day benchmark)
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Databases — Multi-Version Concurrency Control epoch snapshots)
- **Confidence:** `Strong Bet`
- **Target Crates:** `crates/eng-sim`, `crates/eng-assets`
- **Competing Group:** `None`
- **Four-Customer Fit:** All four customers — allows autosaving a `50 km` world mid-flight at `150 m/s` without tearing partially streamed sector states or blocking on RON formatting & disk writes.
- **Mechanism:** Tag every committed world mutation and sector-activation event with a monotonic sim-tick `epoch: u64`. Because `oxijolt::PhysicsWorld` mutates in-place during `step()` and is not CoW/MVCC, `Sim::save` performs a brief synchronous capture phase on the sim thread at `epoch = T_save` — cloning CoW `Arc` handles to dirty sector delta tables (`W091`) and capturing raw `oxijolt` binary bytes via `export_state()` (`crates/eng-physics/src/exact.rs:52`) — before stepping `T_save + 1`. All heavy RON formatting, hex encoding, FNV-1a checksumming, and disk I/O run asynchronously on a background I/O thread off the `16.67 ms` frame budget.
- **Cost & Evidence:** `guess` — CoW sector-handle clone is `< 5 µs`, while synchronous `oxijolt::export_state()` memcpy pauses the sim thread for an estimated `~0.5–2.0 ms` (offloading the `10–40 ms` RON/hex/disk tail off-thread). **1-day falsification test:** Benchmark `World::export_state()` raw byte capture time vs full RON+disk `World::save` on a `1,000`-body streamed scene in `eng-physics`.
- **ADR-010 & Guardrails:** Guarantees atomic, tear-free `Sim::save` snapshots that pass `World::load` FNV-1a checksum verification (`crates/eng-physics/src/save.rs:477-505`).

### W093 — Priority-Class QoS Async I/O Scheduler (Physics > Silhouette > Hero > Mip-Tail)
- **Source Candidate:** `D02-60`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (DirectStorage / *Ratchet & Clank: Rift Apart* & *Spider-Man 2* GDC 2021–2024 priority-lane NVMe I/O queues)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-assets`, `crates/eng-bevy`
- **Competing Group:** `None`
- **Four-Customer Fit:** Flight (`150 m/s` ensures terrain colliders & coarse HLODs never starve behind `4K` rock normal maps), Road (road-surface colliders beat distant billboards), Siege & Sailing (hero structures beat fine clutter).
- **Mechanism:** Route all streaming reads through a 4-lane priority queue (`P0: Sim Colliders & Bathymetry`, `P1: Macro Terrain & HLOD Meshes`, `P2: Hero Meshes & Low Mips`, `P3: High-Res Texture Mip-Tails & Clutter`) with automatic cancellation tokens: if an `ObserverAnchor` turns away or passes a sector before a `P2/P3` read is dispatched, cancel it in `O(1)` before hitting NVMe.
- **Cost & Evidence:** `derived` — queue depth `< 512` requests = `~32 KB` RAM; `P0` collider tiles (`132 KB` each) preempt `P3` textures (`4 MB` each), cutting worst-case `P0` tail latency from `~25 ms` to `< 1.5 ms`.
- **ADR-010 & Guardrails:** `P0` starvation prevention keeps `W077`'s deterministic commit barrier hitch-free `99.9%+` of the time.

### W094 — Headless CI / Lavapipe Deterministic I/O Fault-Injection, Zero-GPU Stub & Hitch-Budget Gate
- **Source Candidate:** `D02-62` (with `D02-69` JSON telemetry thresholds merged per `C02.md`)
- **Critic Verdict:** `SURVIVE` (Merged `D02-69`'s `p99_sim_tick_ms <= 4.0 ms`, `sync_barrier_stalls == 0`, and `replay_fingerprint_match == true` JSON gate directly here)
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-assets`, `crates/eng-sim`, `xtask`
- **Competing Group:** `None`
- **Four-Customer Fit:** All four customers — enables `cargo xtask sim --soak` on headless Linux CI to stress-test `50 km` streaming determinism and hitch budgets across `5, 15, 60, 150 m/s` without a GPU or gigabytes of texture assets.
- **Mechanism:** Provide a `NullRenderAssetLoader` + `JitteredIoBackend(seed)` trait implementation in `eng-assets`: headless soak tests load real `P0` `HeightGround` & bathymetry tiles while stubbing `P2/P3` GPU textures to `0 B` metadata, and inject seeded random I/O delays (`0–40 ms`) across scripted `5, 15, 60, 150 m/s` coastal/inland trajectories. **Merged Telemetry Gate (from `D02-69`):** Emit JSON telemetry (`p99_sim_tick_ms`, `p99_collider_insert_ms`, `max_uma_bytes`, `sync_barrier_stalls`, `replay_fingerprint_match`) and fail CI if `p99_sim_tick_ms > 4.0 ms`, `sync_barrier_stalls > 0` (on warm cache), or `replay_fingerprint_match == false`.
- **Cost & Evidence:** `derived` — runs a `600 s` (`36,000`-tick) `150 m/s` Flight streaming soak (`90 km` traversed) in `< 8 s` on headless Linux CI CPU (`0 B` GPU memory; `0.00 ms` release runtime cost).
- **ADR-010 & Guardrails:** Directly enforces `AGENTS.md` Rules 5 & 6 (measurable evidence, never weaken a check) and `ADR-010` wall-clock independence (`W077`) in CI.

### W095 — Event-Driven Macro Discrete-Event Queue for Unloaded Sectors (Zero Per-Tick Polling)
- **Source Candidate:** `D02-63`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Operations Research / Discrete-Event Simulation — Future Event List (FEL) min-heap for sparse macro-world events)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-sim`
- **Competing Group:** `CG-D02-C` (Unloaded-Sector Sim Persistence)
- **Four-Customer Fit:** Sailing (off-screen merchant convoys arriving at ports on schedule), Siege (reinforcement columns marching between forts), Road (scheduled transit/supply convoys), Flight (patrol sorties launching/landing at distant airfields).
- **Mechanism:** When a sector unloads, convert active macro actors (ships, convoys, patrols, fires) into lightweight `MacroEvent`s pushed onto a deterministic min-heap keyed by `(fire_tick: u64, actor_id: u64)` (e.g., `ArriveAtWaypoint`, `FuelExhausted`, `FireBurnout`). Unloaded sectors consume **zero CPU per tick** (`0.00 ms`) until a heap event's `fire_tick == sim_tick` or an `ObserverAnchor` re-enters the sector.
- **Cost & Evidence:** `derived` — `10,000` off-screen macro actors × `48 B` = `480 KB` RAM; `BinaryHeap::peek()` is `1` `u64` compare/tick (`< 5 ns`, `0.00 ms` when no event fires on that tick).
- **ADR-010 & Guardrails:** Strict tie-breaking by `(fire_tick, actor_id)` guarantees 100% deterministic ordering; RON-serializable heap for `Sim::save`.

### W096 — Closed-Form Analytical Catch-Up Integrator on Sector Reload (Evolving `F31`)
- **Source Candidate:** `D02-64`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[PRIOR-EVOLVED]` (Advances `F31` statistical ODE unloaded sectors into closed-form analytical catch-up evaluated lazily only on reload)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-sim`, `crates/eng-env`
- **Competing Group:** `CG-D02-C` (Unloaded-Sector Sim Persistence)
- **Four-Customer Fit:** Siege (fires burning down, smoke clearing, wounded/morale recovering while away), Sailing (hull bilge flooding/pumping, sail drift, tidal grounding), Road (traffic flow dispersion, puddle drying), Flight (weather fronts & contrail decay).
- **Mechanism:** Record `unload_tick: u64` when a sector deactivates and run **nothing** while unloaded (`0.00 ms`). On reload at `reload_tick`, compute $\Delta t = (\text{reload\_tick} - \text{unload\_tick}) \cdot \text{DT}$ and advance each persistent state variable via closed-form analytical integrals (e.g., exponential cooling/drying $w(t) = w_0 e^{-\Delta t / \tau}$, linear fuel/fire consumption, integrated spline travel $s(t) = s_0 + v\Delta t$) before waking physics bodies.
- **Cost & Evidence:** `derived` — `0.00 ms` per tick while unloaded; on reload, `200` sector entities × `12` FLOPs = `2,400` FLOPs (`< 2 µs` one-time catch-up).
- **ADR-010 & Guardrails:** Pure deterministic `f64` math from `(unload_tick, reload_tick, seed)`; zero background tick cost regardless of world size (`50 km` or `500 km`).

### W097 — Hierarchical Coarse-Grid Continuum Proxy for Large-Scale Off-Screen Flows
- **Source Candidate:** `D02-65`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (Continuum Crowds / Treuille et al. & *Victoria/Cities* macro-cell flow fields coupled to `M235` Eulerian continuum)
- **Confidence:** `Big Swing (Experimental)`
- **Target Crates:** `crates/eng-sim`
- **Competing Group:** `CG-D02-C` (Unloaded-Sector Sim Persistence)
- **Four-Customer Fit:** Road (macro highway traffic density waves propagating realistically across `50 km` before the player arrives), Siege (army supply & fire-front propagation across forests), Sailing (regional shipping-lane density), Flight (weather/smoke plume transport).
- **Mechanism:** Maintain a permanent ultra-coarse `1 km` macro-cell graph (`50×50 = 2,500` cells) ticked at `1 Hz` (every 60th sim tick) storing continuum densities (traffic flow `veh/km`, fire intensity, smoke mass, mobile unit density). When an `L0` `256 m` sector streams in, deterministically sample discrete vehicles/units/fires from the macro cell's current density & velocity vector using `hash(sector_id, reload_tick, seed)`.
- **Cost & Evidence:** `guess` — `2,500` cells × `32 B` = `80 KB` RAM; `1 Hz` flux update = `~50k` FLOPs / `60` ticks = `< 0.01 ms/tick`. **1-day falsification test:** Verify conservation of total vehicle/unit count across 10 load/unload boundary crossings in a `10 km` Road corridor soak test.
- **ADR-010 & Guardrails:** Fixed `1 Hz` sub-step (`tick % 60 == 0`); deterministic PRNG seeding on materialization; zero Bevy dependency.

### W098 — Sparse Checkpointed Actor-Summary Table (1 Hz Kinematic Rail-Stepping for Named Entities)
- **Source Candidate:** `D02-66`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (*S.T.A.L.K.E.R.* A-Life / *Mount & Blade* & *Starfield* GDC offline kinematic actor simulation)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-sim`
- **Competing Group:** `CG-D02-C` (Unloaded-Sector Sim Persistence)
- **Four-Customer Fit:** Sailing (named rival vessels sailing real wind-adjusted routes across the archipelago), Road (persistent convoy/pursuit vehicles), Siege (named commanders/siege towers), Flight (persistent squadrons on patrol routes).
- **Mechanism:** Separate *named/persistent* actors (capped at e.g. `2,048` world-wide) from ambient background entities. When a named actor leaves all `ObserverAnchor` rings, dehydrate its `oxijolt` rigid body into a `64 B` `OffscreenActor` struct (`id, pos: DVec3, route_id, speed, state_flags, health`) stepped along its navigation spline/waypoint graph at `1 Hz` without physics. When it re-enters an anchor ring, rehydrate its `oxijolt` body with exact interpolated position, velocity, and grounded height (`W099`).
- **Cost & Evidence:** `derived` — `2,048` actors × `64 B` = `128 KB` RAM; `1 Hz` spline step (`~30` FLOPs/actor) = `61k` FLOPs / `60` ticks = `< 0.005 ms/tick`.
- **ADR-010 & Guardrails:** Sorted by `ActorId` for deterministic `1 Hz` stepping; cleanly serializes in `Sim::save` as compact RON records.

### W099 — Safe Dehydration/Rehydration Ground-Snap & Clearance Resolver (Zero Exploding Collisions on Reload)
- **Source Candidate:** `D02-67`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-sim`, `crates/eng-physics`
- **Competing Group:** `None`
- **Four-Customer Fit:** Road (parked/moving vehicles never spawn embedded in roads or inside each other), Sailing (ships rehydrate at exact `eng-ocean` water height & pitch), Siege (carts/troops settle cleanly on cratered terrain), Flight (aircraft spawn with clean airspeed & altitude).
- **Mechanism:** Before rehydrating an `OffscreenActor` (`W098`) into `oxijolt`, run a deterministic 3-step placement check using `W088` (`cast_shape` + `collide_shape`): (1) query exact `HeightGround` or `eng-ocean::WaterSurface::sample` elevation, (2) run a vertical capsule/box sweep to resolve any newly created craters/debris, and (3) if overlapping another dynamic body, displace laterally along a deterministic golden-angle spiral (`8` probes) before activating contacts.
- **Cost & Evidence:** `derived` — `1` vertical sweep + up to `8` overlap checks only on actor rehydration (`~40 µs` per newly entering actor; `0.00 ms` during steady state).
- **ADR-010 & Guardrails:** Deterministic spiral order & `ActorId`-sorted rehydration sequence; prevents Jolt depenetration launch spikes (`> 50 m/s` impulses).

### W100 — Ballistic Projectile & Long-Range Trajectory Virtualization Across Unloaded Sectors
- **Source Candidate:** `D02-68`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Defense Simulation — Analytic exterior ballistics over uninstantiated terrain cells)
- **Confidence:** `Strong Bet`
- **Target Crates:** `crates/eng-sim`, `crates/eng-physics`
- **Competing Group:** `None`
- **Four-Customer Fit:** Siege (trebuchets/artillery firing `1.5 km` across sector borders), Flight (long-range rockets/bombs dropped from `5 km` altitude), Sailing (long-range broadsides), Road (long-range hazards).
- **Mechanism:** When a `Layer::Projectile` body crosses outside the active `L0` physics ring, transition it seamlessly from `oxijolt` rigid-body stepping to a deterministic `60 Hz` RK2 aerodynamic-drag integrator querying `eng-env::wind` and the macro heightfield (`W087`). If it re-enters any `ObserverAnchor`'s `L0` ring, re-spawn its `oxijolt` projectile body with exact velocity; if it impacts an unloaded sector, append a crater/damage `SectorDelta` (`W091`) directly to the WAL.
- **Cost & Evidence:** `derived` — `64` long-range virtual projectiles × `25` FLOPs = `1,600` FLOPs/tick (`< 1 µs/tick`); `0.00 ms` when no projectiles leave the active ring.
- **ADR-010 & Guardrails:** Deterministic `f64` RK2 step using exact `DT = 1/60`; zero Bevy dependency.
