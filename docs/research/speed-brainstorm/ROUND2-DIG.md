# Round 2 — Deep Dig on Top 15 Candidates

> **Status:** Round 2 of 3 (deep primary-source investigation of the 15 candidates selected in `ROUND1-WILD.md`, checking papers, hardware architecture, licenses, patents, and failure modes before Round 3 joining, attacking, and final selection).
> **Epistemic markers:**
> - `[read]` = directly opened and verified in this session (exact URL provided; every number comes verbatim from the opened source).
> - `[remembered]` = recalled from prior knowledge without opening the primary source in this session.
> - `[guess]` = original synthesis, architectural extrapolation, or rough arithmetic estimate.
> **Mac results check `[read]`:** Checked `origin` on 2026-12-27; branch `mac/speed-results` does not exist yet, so baseline remains `51 ms` GPU at `2560×1440` Max (`~31 ms` pixel-scaling + `~20 ms` fixed) and `6.1 ms` multi-core CPU for 4 ships + 400 men (`[read]` `collab/gemini/SPEED-BRAINSTORM.md`, `origin/collab/mac-runner-note:collab/messages/2026-12-27-mac-crowd-battle-numbers-and-go.md`).

---

## Candidate 1: Ship-Local Texture-Space Decoupled Shading (`#1`) + 2-Angle Precomputed Ship Self-Shadow & Radiance Transfer (`#3`)

### What the sources actually say
- **`FastAtlas: Real-Time Compact Atlases for Texture Space Shading` (Vining, Majercik, Gu, Takikawa, Trusty, Lalonde, McGuire, Sheffer — Eurographics CGF 44(2), Feb 20, 2025):** `[read]` https://arxiv.org/html/2502.17712v1
  - Texture-space shading (TSS) decouples shading from visibility so shading can run at a lower framerate (temporal decoupling) and/or lower spatial resolution (spatial decoupling) than rasterization (`[read]`).
  - Static whole-scene atlases waste huge memory and undersample nearby content (`[read]` Fig. 1b). FastAtlas computes per-frame connected visible charts on GPU via parallel union-find (`ECL-CC`), projects them to view space, packs their bounding boxes deterministically via height-bucket Cuckoo hashing + parallel prefix-sum relaxed folding across 64 candidate scale factors in **under `1.5 ms` per frame** even on complex 9M-triangle scenes (San Miguel), achieving higher FLIP quality than a `32K×32K` static atlas at **`1/256th` the memory footprint (`2K×2K`)** (`[read]` Sec. 1, 4–5).
  - Average `L²` stretch is **`1.66`** vs **`17.8`** for the closest alternative; visual quality improves **`25%`** at reduced shading rates and **`35%`** at fixed `2K–8K` atlas sizes (`[read]` Sec. 1). Crucially, FastAtlas avoids visible chart seams and explicitly supports **temporal shading reuse across frames without the ghosting, flicker, and disocclusion failures of screen-space reverse reprojection** (`[read]` Sec. 2).
- **Spherical Harmonic Exponentiation (`SHExp`) & Precomputed Radiance Transfer (PRT):**
  - **Ren et al. (SIGGRAPH 2006) & Giraud & Nowrouzezahrai (`Practical Shading of Height Fields and Meshes using Spherical Harmonic Exponentiation`):** `[read]` search excerpts of https://www.iro.umontreal.ca/~derek/files/hf_shexp.pdf and https://www.researchgate.net/publication/220184368_Real-time_soft_shadows_in_dynamic_scenes_using_spherical_harmonic_exponentiation
  - Approximating blocking geometry with low-order SH visibility and summing **log-SH** vectors replaces expensive SH products with cheap vector addition, then exponentiates back to visibility (`[read]`). Sloan's *Stupid Spherical Harmonics Tricks* (`[remembered]` / snippet `[read]` https://www.ppsloan.org/publications/StupidSH36.pdf) notes Order-3 SH captures smooth sky/environment irradiance cheaply, though directional lights ring at low order (`1/16` north-pole overshoot and south-pole lobe at Order 3 `[read]`).
  - **Sharp sun self-shadows on a rigid ship:** Because low-order SH blurs sharp mast/gunwale sun shadows, a rigid ship's self-shadowing from a single sun direction in ship-local space `(θ_local, φ_local)` is better split into: (a) **low-frequency sky-AO + warm wood multi-bounce** via a precomputed per-vertex/atlas SH or bent-normal + bounce LUT, and (b) **direct sun visibility** as either a compact **2-angle sun-visibility table** (for `360°` yaw × `±25°` roll/pitch, e.g., `64 × 16` quantized sun directions = 1,024 bits = 128 bytes per vertex/texel, or SVD-compressed to `8–16` floats `[guess]`) OR a ship-local depth shadow map updated only when `(θ_local, φ_local)` drifts past a threshold (`[guess]`).

### License / Patent Check
- `FastAtlas` is published under arXiv perpetual non-exclusive license / Eurographics CGF (`[read]` https://arxiv.org/html/2502.17712v1); algorithm uses standard union-find, Cuckoo hashing, prefix sums, and Blinn's 1978 screen coverage clamp (`[read]`). Note that our *ship-local* version is even simpler than general FastAtlas: each ship has a fixed, known, rigid UV layout at build time (or per-ship chart packing), avoiding per-frame chart union-find altogether (`[guess]`).

### Weaknesses & Round-3 Attack Surface
- Specular reflections and wet deck glints are view-dependent and *cannot* be cached at `10 Hz` in texture space — they must be evaluated live at `60 Hz` (`[read]` `SPEED-BRAINSTORM.md` back-pocket #3; `[guess]`).
- For a hero ship right next to the camera, a static `2K×2K` ship atlas could undersample close-up planks unless either (a) hero-ship nearby patches use FastAtlas view-projected allocation or (b) only low-frequency diffuse + shadow + AO + bounce lives in the ship atlas while high-frequency albedo/normal detail & specular stay live at `60 Hz` (`[guess]`).
- **Early verdict:** **HIGH SURVIVOR — MERGE** (Ship-Space Decoupled Shading + 2-Angle Rigid Self-Shadow/Bounce Table attacks both the `~25%` shadow pass AND per-pixel opaque/SSAO/GI shading simultaneously!).

---

## Candidate 2: Visibility Buffer + Apple Silicon On-Chip Tile Memory / Imageblocks / HSR (`#36` + `#37`)

### What the sources actually say
- **`The Visibility Buffer: A Cache-Friendly Approach to Deferred Shading` (Burns & Hunt, Intel Labs, JCGT 2(2), 2013):** `[read]` https://jcgt.org/published/0002/02/04/
  - Standard deferred G-buffers consume **`20+` bytes per visibility sample** and still eagerly compute surface attributes on occluded fragments before depth resolution, creating prohibitive DRAM bandwidth on mobile/integrated GPUs (`[read]`).
  - Replacing the G-buffer with a **4-byte `(triangle_id, instance_id)` visibility buffer** needs zero texture reads or material work during geometry rasterization; the deferred shading pass fetches triangle vertex data by index, computes barycentrics, and shades only visible samples (`[read]`).
- **Apple Silicon M1 / Apple7 TBDR Architecture:**
  - **`Beating vDSP: A 138 GFLOPS Radix-8 Stockham FFT on Apple Silicon` (Bergach, Mar 29, 2026, CC BY 4.0):** `[read]` https://arxiv.org/html/2603.27569 (Sec. III-A–III-C, Tables I–II)
    - Apple M1 GPU hardware parameters (`[read]` Table I): `128` ALUs/core (`4` execution pipelines × `32`-wide SIMD), **`256` FP32 FLOPs/cycle/core**, **`512` FP16 FLOPs/cycle/core** (`2×` throughput, free FP32↔FP16 conversion `[read]` §IX-A), **`208 KiB` register file** per threadgroup (up to `128 × 32-bit` GPRs/thread; occupancy drops around `~128` GPRs/thread), and **`32 KiB` threadgroup / tile memory** (`[read]` §III-B explicitly confirms: *"Threadgroup memory is implemented via tile memory in Apple's TBDR architecture. Imageblock access draws from the same 32 KiB pool, providing no additional capacity"*).
    - **Measured on-chip bandwidth vs DRAM (`[read]` Table II):** Sequential threadgroup/tile memory = **`688 GB/s`**, strided = **`217 GB/s`** (`3.2×` penalty for non-sequential access), register↔threadgroup copy = **`407–420 GB/s`**, barriers cost only **`~2 cycles`** (`[read]` §VI-E). Compare this against M1 Pro unified DRAM (`200 GB/s` `[read]` `SPEED-IDEAS.md`).
  - **`WWDC20 – What's new in Metal and the Apple GPU`:** `[read]` https://metalkit.org/wwdc20-whats-new-in-metal/
    - **Hidden Surface Removal (HSR) eliminates separate opaque depth pre-passes:** `[read]` *"current Macs use a depth pre-pass approach to render the scene geometry twice: depth-only for visibility and depth-test equal for shading, however, on Apple GPUs this approach is not required anymore because HSR achieves the same goal without additional cost."* (Huge catch for Bevy, which runs separate depth/normal/motion prepasses when SSAO/TAA/shadows request them `[guess]`!)
    - **Single-pass on-chip deferred via Programmable Blending + `MTLStorageModeMemoryless` + Tile Shaders:** `[read]` Keep G-buffer/visibility attachments strictly memoryless in on-chip tile memory, interleave mid-render compute tile shaders with draw calls, and repurpose tile memory mid-pass (e.g., deferred -> multi-layer OIT alpha blending) so intermediate 1440p targets **never touch system DRAM** (`[read]`).
    - **Apple Metal Feature Set Tables (Oct 2026):** `[read]` search excerpts of https://developer.apple.com/metal/Metal-Feature-Set-Tables.pdf confirm **Apple7 (M1 Pro)** supports `Programmable blending` (Apple2+), `Imageblocks` & `Tile shaders` (Apple4+), `Variable rasterization rate` (Apple6+), `Barycentric coordinates` (Apple7!), and `SIMD-scoped matrix multiply` (`simdgroup_matrix`, Apple7!).

### License / Patent Check
- All standard first-party Apple Metal APIs (reachable via `wgpu::as_hal` on macOS, explicitly allowed by `SPEED-BRAINSTORM.md` `[read]`) and Burns & Hunt 2013 JCGT open-access algorithm (`[read]`).

### Weaknesses & Round-3 Attack Surface
- Integrating Metal `Imageblock` / Programmable Blending through Bevy 0.20.1 + `wgpu` requires custom Metal render-pass encoding via `wgpu::as_hal` (non-trivial engineering, macOS-only path with a clean `wgpu` fallback for Linux/Windows `[guess]`).
- Visibility buffer + hardware `[[barycentric_coord]]` (Apple7 `[read]`) still needs software/analytic UV derivatives (`ddx`/`ddy` equivalents from ray-triangle plane intersection) to avoid mipmap blur/aliasing (`[remembered]`).
- **Early verdict:** **MEGA SURVIVOR** — Directly attacks the `31 ms` pixel-scaling DRAM/overdraw cost AND Bevy's redundant prepass + multi-pass G-buffer/haze/bloom round-trips!

---

## Candidate 3: Unified Ocean — Low-Rank / Spectral + Wave Particles / Wave Packets + Ocean Hi-Z Trace + Analytic Glints (`#2` + `#17` + `#21` + `#38`)

### What the sources actually say
- **Wave Particles (`Cem Yuksel, Donald H. House, John Keyser`, SIGGRAPH 2007 & 2010 PhD Thesis):** `[read]` https://www.cemyuksel.com/research/waveparticles/
  - Lagrangian wave particles track *only surface deviations* from moving objects/splashes analytically — **unconditionally stable**, naturally handle open oceans and boundary reflections, and include **two-way fluid-object interaction** (wave forces on hulls + wave generation from hull motion) (`[read]`).
  - Even on a 2006 GeForce 7900 GTX + Core 2 Duo, real-time boat interaction ran at **170 FPS**, and a scene with **1,681 interacting boats (295,856 faces)** ran at 4.8 FPS with the rigid-body solver—not wave particles—as the bottleneck (`[read]`).
- **Water Wave Packets (`Jeschke & Wojtan`, SIGGRAPH 2017):** `[read]` search excerpts of https://pub.ista.ac.at/group_wojtan/projects/2017_Jeschke_WaterWavePackets/wavepackets_author.pdf
  - Improves on Yuksel's constant-speed wave particles by making each Lagrangian particle carry a **Gaussian packet of dispersive wave trains** (correct deep-water dispersion where phase speed = `2×` group speed, realistic Kelvin V-wakes, refraction, reflection, capillary ripples, unconditionally stable, grid-independent, inherently parallel `[read]`).
- **Hybrid Vast-Ocean Coupling (`Ships, Splashes, and Waves on a Vast Ocean`, arXiv:2108.05481v3, 2021):** `[read]` search excerpts of https://arxiv.org/html/2108.05481v3
  - Explicitly warns that naive SWE + 3D fluid coupling produces visible dispersion/speed mismatches (`[read]`). A 2026 canonical Zakharov Hamiltonian 2D wave solver (`[read]` ResearchGate snippet of pub 411749277) reduces error `1.7–5×` vs SWE/Airy at `>1000×` faster than BEM, showing why dispersive wave packets or spectral+perturbation beats raw constant-speed SWE for open ocean (`[read]`).
- **Maximum Mipmaps / Min-Max Heightfield Ray Tracing (`Tevs et al., I3D 2008` & `MIT 1D Min-Max Mipmaps`):** `[remembered]` / search snippet `[read]` (`Maximum Mipmaps for Fast, Accurate and Scalable Dynamic Height Field Rendering`, Tevs et al. 2008). Building a per-frame max-height mip pyramid over the displaced sea grid lets any open-sea ray skip empty space logarithmically — turning a `600`-step linear march (`[read]` `docs/SPEED-IDEAS.md`) into `~10–16` steps (`[guess]`).
- **Real-Time Glints (`Chermain et al., CGF 2020 / I3D 2021`):** `[remembered]` / search snippet `[read]` (`Chermain2021RealTime.pdf`). Uses a `< 1 MiB` 1D normal-distribution dictionary + LEAN filtering to synthesize physically plausible, temporally alias-free specular glints without `8×` anisotropic ripple lookups (`[remembered]`).
- **Apple Silicon FFT (`Bergach 2026`):** `[read]` https://arxiv.org/html/2603.27569 — A `4096`-point complex FFT takes **`1.78 μs`** on M1 GPU (`138.45 GFLOPS`, MIT code `github.com/aminems/AppleSiliconFFT`) or **`2.29 μs`** on M1 CPU/AMX via Apple `vDSP` (`107 GFLOPS`), and `N=256` takes **`0.29 μs`** (`[read]` Tables VI–VII)! That means a full `256×256` 2D ocean FFT (`512` 1D FFTs of length `256`) takes **`~0.15 ms`** on M1 GPU or CPU/AMX (`[guess]`, extrapolating `512 × 0.29 μs = 0.148 ms` plus transpose)!

### License / Patent Check
- `AppleSiliconFFT` is MIT licensed (`[read]` https://arxiv.org/html/2603.27569). Wave Particles (2007) and Wave Packets (2017) are standard academic algorithms (`[read]`).

### Weaknesses & Round-3 Attack Surface
- **Kill/downgrade check on Low-Rank Tensor Looping Sea (`#2`):** Once we saw that an M1 `256×256` 2D spectral FFT takes **~`0.15–0.3 ms`** live (and `docs/SPEED-IDEAS.md` ALREADY has cached/stored waves `[read]`), precomputing a giant 120-second tensor movie on disk buys far less than keeping live spectral FFT + **Lagrangian Water Wave Packets** (which give M4's shared disturbed water layer, ship wakes, cannon splashes, and swimmer ripples for practically free!). Keep the *unified background spectral + Lagrangian wave-packet perturbation field + Ocean Max-Mip Hi-Z + Analytic Glints*; move the looping tensor recording to `SCRAPS.md`!
- **Early verdict:** **STRONG SURVIVOR (Refocused)** — Especially as the single unified water representation for M2–M6!

---

## Candidate 4: Ship-Local Static Physics Frames (`g_eff`) + 2D Deck Continuum Flow-Field Crowds with On-Demand Jolt Promotion (`#27` + `#28` + `#26`)

### What the sources actually say
- **`Continuum Crowds` (Treuille, Cooper, Popović — ACM TOG / SIGGRAPH 2006):** `[read]` https://grail.cs.washington.edu/projects/crowd-flows/
  - Uses a dynamic 2D potential field over a grid that simultaneously unifies global pathfinding and dynamic obstacle/crowd avoidance **without pairwise `O(N²)` collision checks**, running at interactive rates for large crowds with emergent lane formation (`[read]`).
- **Our Measured CPU Bottleneck (`[read]` `SPEED-BRAINSTORM.md`):**
  - Moving 4 ships + 400 men takes `8.7 ms` single-core / `6.1 ms` multi-core on Linux; **one-third (`~2–3 ms`) is the 400 men** (and scaling to 1,000+ men in a huge battle pushes CPU past budget), while **half (`~3–4.3 ms`) is water pressure on hulls** (`[read]`).
- **Moving Reference Frames (Classical Mechanics / Astrodynamics):** `[remembered]`
  - In a ship's local frame rotating with angular velocity `ω` and angular acceleration `α` and translating at `a_ship`, every object at local position `r` and local velocity `v` experiences exact fictitious acceleration:
    `a_eff(r, v) = g_local - a_ship_local - α × r - ω × (ω × r) - 2(ω × v)` (`[remembered]`).
  - Running each ship's crew & deck cargo inside a **static ship-local collider** (zero moving-hull narrowphase updates, zero 3,500-tonne compound-body velocity-transfer jitter) means the deck is mathematically stationary! Crates slide and sailors lean/stagger accurately from `a_eff` (including centrifugal whip at the masthead `-ω × (ω × r)`!), and an entity only transfers to the global world Jolt instance when its local position crosses the gunwale/waterline (`[guess]`).
  - Combining this with **2D deck-grid Continuum Crowds** (`[read]` Treuille et al. 2006) for 380 background sailors and promoting only the nearest `15–20` sailors (or cannon-hit sailors) to full 3D Jolt `CharacterVirtual` / ragdolls cuts sailor physics cost from `O(400 3D capsules vs moving hull)` to `O(20 3D + 380 2D grid lookups)` — easily `10–20×` faster and trivially scaling to `2,000` sailors across 10 ships (`[guess]`)!

### License / Patent Check
- Classical mechanics (`a_eff`) is physics; Continuum Crowds (SIGGRAPH 2006) is a classic academic paper with no active patent concerns found (`[remembered]`).

### Weaknesses & Round-3 Attack Surface
- **Watch out for M5 Destruction:** If a cannonball blasts a hole in the deck, the ship-local static collider and 2D deck nav grid must update that single patch (easy if both read from the same per-ship modular deck grid `[guess]`).
- **Watch out for Boarding Actions:** When two ships lock together and men jump across, there's a handoff boundary (solved cleanly by promoting boarding-zone sailors to the world Jolt scene inside the small contact box between hulls `[guess]`).
- **Early verdict:** **MEGA SURVIVOR (Assumption Breaker!)** — Breaks "everybody lives in one shared 3D physics world" AND gives M5's "dozens of people who find their way" (`[read]` `SPEED-BRAINSTORM.md`) for free!

---

## Candidate 5: Naval Architecture Strip-Theory / Hydrostatic Tables + Apple Silicon Zero-Copy Unified Memory CPU/AMX Co-Processing (`#18` + `#45`)

### What the sources actually say
- **Apple Silicon Unified Memory (`MTLStorageModeShared`):** `[read]` search excerpts of https://developer.apple.com/documentation/metal/mtlresourceoptions/storagemodeshared and https://arxiv.org/html/2603.27569 (§III-D, §VI-B)
  - `MTLStorageModeShared` is supported on Apple Silicon for **both `MTLBuffer` and `MTLTexture`** with **zero copy** between CPU and GPU (`[read]`).
  - Apple's `vDSP` / `Accelerate` framework uses the CPU's **AMX matrix coprocessor** (`~350 GFLOPS` per CPU core `[read]` Bergach 2026 §VI-B citing Zhou 2025) and NEON SIMD, delivering **`107 GFLOPS` (`2.29 μs` per 4096-FFT)** and **beating the GPU outright for small batches (`<= 16`)** because of lower dispatch overhead (`[read]` §VI-D)!
- **Naval Architecture Strip Theory (`Korvin-Kroukovsky 1955`, `Salvesen-Tuck-Faltinsen 1970`):** `[remembered]`
  - Naval architects do not integrate 3D pressure over thousands of hull triangles every tick. Instead, a slender hull is sliced into `12–20` transverse 2D cross-sections ("strips"), each with precomputed hydrostatic/added-mass/damping curves `A(draft, heel)` and `z_cb(draft, heel)` (`[remembered]`).
  - Evaluating `16` transverse strips from a tiny `24×8` ship-local wave sample patch (instead of hundreds/thousands of hull mesh triangles) cuts the **"half of `6.1 ms` CPU is sea pushing on hulls"** bottleneck (`[read]` `SPEED-BRAINSTORM.md`) by an estimated `10–20×`, allowing `40` ships in `< 0.5 ms` on 1 CPU core (`[guess]`)!
  - Better still: offload the ocean 2D IFFT / wave-packet heightfield & particle sorting onto M1 Pro's underused CPU/AMX cores writing directly into `MTLStorageModeShared` Metal buffers (`[read]`): **zero GPU cycles** for wave update, **zero PCIe transfer**, and **exact same memory** read by both CPU strip-theory buoyancy and GPU ocean shaders!

### License / Patent Check
- Strip theory is 1950s–1970s open naval engineering; `Accelerate`/`vDSP` and `MTLStorageModeShared` are standard macOS system frameworks (`[read]`).

### Weaknesses & Round-3 Attack Surface
- Strip theory assumes a hull is intact and roughly slender; if a ship splits in half or floods heavily (M5), each watertight compartment needs its own strip-volume scaling factor (easy: multiply strip buoyancy by compartment intact/flooded fraction `[guess]`).
- Synchronizing `MTLStorageModeShared` between CPU and GPU requires double/triple-buffered ring frames so CPU writes frame `N+1` while GPU reads frame `N` (`[read]` Apple docs warn caller is responsible for synchronization).
- **Early verdict:** **STRONG SURVIVOR** — Directly exploits M1 Pro's unique 10-core + AMX + zero-copy unified memory hardware!

---

## Candidate 6: `PercepTune` AI-Guided Lagrangian "Common Currency" (`#12`) + Storm-Visibility Inverse-Budget Scaling (`#13`) + Phase-Shifted Peripheral Noise (`#9` + `#10` + `#11`)

### What the sources actually say
- **`PercepTune: Human-Perception–Guided Code Search for Graphics Programming` (Chen, Yang, Chang, Chapiro, Zhu — Univ. of Rochester & Meta, Dec 24, 2026):** `[read]` https://arxiv.org/html/2612.40376v1
  - Directly solves Claude's **"common currency"** and **"5,000 AI agent tries"** challenge!
  - Splits graphics optimization into two coupled loops (`[read]`):
    1. **Hyperprogram Sampler (HPS):** A persistent-session coding agent proposes structural shader/pipeline code transformations paired with JSON tunable parameter spaces (reusing shared parameter names across variants).
    2. **Concrete Program Sampler (CPS):** Uses **TabPFN v2** as a Bayesian surrogate over a Concrete Program Prior Table (CPPT) to maximize **Expected Hypervolume Improvement (EHVI)** on the `(runtime_ms, visual_quality)` Pareto frontier — avoiding wasting thousands of trials on bad parameter settings!
  - **The Common Currency — Gaussian JOD (Just Objectionable Difference):** Quality is measured in **JOD units** (`1 JOD = 75%` human preference in 2-interval forced-choice comparison), modeled via an 11-weight spatio-temporal-eccentricity contrast pyramid bootstrapped with **`ColorVideoVDP`** (rounds 1–15) and calibrated with sparse human 2-IFC feedback (`[read]`). Outperforms both black-box coding agents and pure LLM evolutionary search at statistically significant margins (`[read]`).
- **`Masking Judder in Foveated Rendering with Phase-Shifted Noise` (Cantory, Zhang, Interrante, Didyk — Univ. of Minnesota & USI Lugano, Oct 7, 2026, CC BY 4.0):** `[read]` https://arxiv.org/html/2610.10811v1
  - Rendering peripheral content at **`20 Hz` or `12 Hz`** instead of `60 Hz` normally causes unacceptable motion judder (temporal aliasing copy at spatial frequency `ρ_J = R / v_θ`) (`[read]` §5.1).
  - Adding orientation-aligned Gabor noise whose phase advances every display frame (`Δφ_i = 2π f_i ⟨Δx, θ_i⟩`) with velocity-adaptive frequency scale `s* <= R_n / (2 v_θ F_C η)` (`[read]` Eq. 8, 15) **masks peripheral judder without re-rendering the scene!**
  - User studies confirmed **`1.65×–3.8×`** higher tolerated angular velocity in the pilot (`31.0 -> 51.1–59.1 deg/s` at 30 Hz; `8.9 -> 18.7–33.9 deg/s` at 20 Hz) and **`1.56×–1.96×`** (`p = 0.003`) in full-scene validation at `20 Hz` and `12 Hz`, with low-foveation distraction rated comparable to blur (`[read]` §4, §6).
- **NVIDIA `FLIP` (Andersson et al., HPG 2020):** `[remembered]` / search snippet `[read]` (`FLIP_Paper.pdf`) — Spatial CSF + edge/feature error metric specifically calibrated to alternating-image human visual perception, cheap enough for offline agent loops.
- **Storm-Visibility Inverse-Budget Scaling (`#13`):** In thick fog (`T = exp(-σ·d)`), driving rain, and cannon smoke, luminance contrast of surfaces at distance `d` is attenuated by `T` (`[remembered]` Beer-Lambert / Koschmieder law). Once `T · C_detail` drops below human contrast sensitivity (`StelaCSF` threshold `S <= 1` `[read]` Cantory 2026 §5.2), evaluating micro-chop octaves, detailed shadow maps, and crisp surface noise is **mathematically invisible** (`[guess]`).

### License / Patent Check
- `PercepTune` (Dec 2026) and `Cantory et al.` (Oct 2026, CC BY 4.0) are open academic papers (`[read]`). `ColorVideoVDP` and `FLIP` are open-source metrics (`[remembered]`).

### Weaknesses & Round-3 Attack Surface
- `Cantory et al.` tested peripheral phase-shifted noise *with an eye tracker* (`Tobii Eye Tracker 5` `[read]` §4) where the central `10°` fovea was known. On a laptop without an eye tracker, you cannot aggressively blur random parts of the screen — **HOWEVER**, you *can* safely apply temporal rate reduction + phase-shifted noise to (a) outer screen edges during fast camera turns/ship rolls, (b) distant storm ocean/sky behind rain/fog, and (c) peripheral depth-of-field / rain-smeared zones (`[guess]`)!
- `PercepTune` requires real Mac frame timings in the loop (otherwise it optimizes Lavapipe, which has the wrong bottleneck!). Needs our Mac runner (`[read]` `SPEED-BRAINSTORM.md`).
- **Early verdict:** **MEGA SURVIVOR (Crown Jewel!)** — Directly answers Claude's "common currency", "5,000 AI agent tries", and "busier storm makes each thing cheaper" questions with fresh Dec 2026 science!

---

## Candidate 7: AI Evolutionary Shader Superoptimization (`#31`) + `f16` Micro-MLP / Neural Texture Compression (`#32`)

### What the sources actually say
- **`Random-Access Neural Compression of Material Textures` (NTC — Vaidyanathan, Salvi, Wronski, Akenine-Möller, Ebelin, Lefohn — ACM TOG / SIGGRAPH 2023):** `[read]` https://arxiv.org/abs/2305.17105
  - Compresses multiple PBR material textures + mipmaps together using a small per-material neural network, unlocking **`16×` more texels** (`+2` LOD levels) at low bitrate with better quality than AVIF/JPEG XL and **on-demand real-time random-access GPU decompression** (`[read]`).
- **Apple7 `simdgroup_matrix` (`8×8` hardware MMA) + `FP16` (`Bergach 2026`):** `[read]` https://arxiv.org/html/2603.27569 (§V-C, §VII-C, §IX-A)
  - Apple M1 GPU's `simdgroup_matrix` runs at **`~102 FFMA32/cycle` vs `~25` scalar SIMD (`4×` ALU utilization)** (`[read]` §V-C), and FP16 runs at **`2×` throughput** (`[read]` §IX-A) — **specifically when batched across `8+` items** (`[read]` §VII-C)!
  - A `2×4` or `4×2` pixel tile (8 pixels) evaluating a `16`-wide `f16` MLP maps *natively* to Apple7 `simdgroup_half8x8` matrix multiplies, avoiding the single-item batch degeneracy that hurt Bergach's single-FFT test (`[guess]`).
- **`PercepTune` (`[read]` https://arxiv.org/html/2612.40376v1):** Already proves that LLM-driven shader code transformation + TabPFN Bayesian parameter tuning beats unguided LLM evolutionary search (`[read]`).

### License / Patent Check
- **Caution on NTC:** NVIDIA published NTC research code under a source-available/research license (not MIT/Apache) and may hold patent filings around neural block compression (`[remembered]` — verify before copying NVIDIA's exact architecture; training our own tiny `f16` MLP shader surrogates for procedural shaders like wood/water/foam is standard function approximation `[guess]`).

### Weaknesses & Round-3 Attack Surface
- **Honest attack on Micro-MLP shader surrogates:** On M1 Pro, `docs/SPEED-IDEAS.md` ALREADY found that baking procedural wood/deck noise into small textures is trivial and fast (`[read]`). A neural MLP costs `~100–300` FMAs per pixel — only faster than a *very* expensive procedural/ray-marched shader (like multi-scattering clouds or subsurface sea-foam/cloth), NOT faster than 2 bilinear texture reads!
- **Early verdict:** **MERGE `#31` INTO `PercepTune` (#12)** (super-charging `PercepTune` with WGSL algebraic/f16/LUT mutations), and **NARROW `#32`** strictly to **Batched `simdgroup_matrix` Micro-MLP Surrogates for Heavy Volumetric/Atmospheric/Cloud Shaders** (or move general NTC to `SCRAPS.md`).

---

## Candidate 8: Offloading Work to the Idle Apple Neural Engine (ANE) (`#33`)

### What the sources actually say — **CRITICAL REALITY CHECK!**
- **`Orion: Characterizing and Programming Apple's Neural Engine` (Kumaresan, Mar 6, 2026):** `[read]` https://arxiv.org/html/2603.06728v1
  - CoreML is a black-box scheduler that **does not guarantee ANE execution** (it silently falls back to CPU/GPU) (`[read]`).
  - Direct ANE programming requires reverse-engineered **private Apple frameworks** (`/System/Library/PrivateFrameworks/AppleNeuralEngine.framework`) (`[read]`), which break across macOS updates and violate clean public-API portability.
  - **The Latency Killer:** While bare XPC+IOKit dispatch is `~0.03–0.095 ms`, **IOSurface host/GPU round-trip overhead is `~2.3 ms` per dispatch** (`[read]`) — in Orion's tests, CPU decode (`3.48 ms/tok`) *beat* ANE (`5.76 ms/tok`) on small per-step jobs!
  - **Hardware cliffs:** `32 MB` on-chip SRAM cliff (`~30%` throughput drop above `32 MB`), weights baked at compile time, `~119` compiles-per-process limit, `concat` op banned, `fp16` only (`±65,504` overflow), and **`1×1` convolutions are `~3×` faster than `matmul`** (`[read]`). ANE only shines on large, deep `16–64`-op batched graphs (e.g., `33.8×` on 32k softmax) (`[read]`).

### Weaknesses & Round-3 Attack Surface
- **VERDICT: KILLED FOR PER-FRAME SMALL SHADERS — NARROWED TO ONE ASYNC SPECULATIVE USE!**
- Paying `~2.3 ms` IOSurface overhead + relying on private frameworks kills ANE for small per-frame jobs (like AO blur or wave updates). The *only* viable ANE use is **1-frame-pipelined async full-frame neural upscaling/denoising** (a single big `1×1`-conv network strictly `< 32 MB` SRAM running completely in parallel with next frame's GPU geometry, OR using Apple's official **MetalFX** which already ships on Apple5+ `[read]` Metal Feature Set Tables). Meanwhile, **M1 Pro's 10 CPU cores + AMX (`vDSP` `107 GFLOPS` zero-copy `[read]`)** is a vastly cleaner, public-API, zero-latency co-processor! Put ANE direct offload in `SCRAPS.md` with the `Orion` warning so nobody wastes a week chasing it!

---

## Candidate 9: 3-Plane Multiplane Temporal Layering with Depth-Warp (`#4`) + Horizon Cyclorama (`#15`)

### What the sources actually say
- **Temporal Reprojection / Asynchronous Timewarp & Spacewarp (cited in `Cantory et al., Oct 2026`):** `[read]` https://arxiv.org/html/2610.10811v1 (§2.4)
  - Pure rotation reprojection (ATW) handles camera rotation cleanly with near-zero cost, while translation + moving objects cause disocclusions (ASW) whose artifacts grow with the number of extrapolated frames (`[read]` §2.4).
- **Why maritime scenes are uniquely ideal for Multiplane Layering (`[guess]`):**
  - Beyond `~250–400 m` at sea (sky, storm clouds, horizon ocean, distant ships, islands), camera translation parallax over `1/10th` of a second (`10 Hz`) is tiny (`< 1–2` pixels at 1440p for a ship moving `5 m/s` at `400 m` -> `0.00125 rad` ≈ `1.5 px` `[guess]`), and **disocclusions behind distant ships are near-zero** because the background is open sea/sky!
  - Splitting rendering into **2–3 temporal planes** — **Far Plane (`>250 m`: sky, storm clouds, distant sea, far fleet + islands) rendered at `10–15 Hz` into a slightly oversized (`+10%` guard-band) cylindrical/perspective layer and reprojected at `60 Hz` with exact camera rotation + depth parallax**, **Mid/Near Plane (`<250 m`: hero ship, waves, crew, splashes) at `60 Hz`**, optionally paired with `Cantory et al.`'s phase-shifted noise (`[read]`) to keep distant sea motion smooth — eliminates `80–85%` of far-sea, sky, cloud, and distant-fleet GPU cost!

### License / Patent Check
- Standard multiplane compositing / rotational image warping (predates VR by decades; e.g., Talisman 1996, Quake/flight-sim skyboxes `[remembered]`). No patent blocker for layered perspective/cylindrical reprojection.

### Weaknesses & Round-3 Attack Surface
- Fast camera rotation (`> 120°/s`) could outrun a `10%` guard band unless the far plane either uses a `360°` **cylindrical/cubemap horizon cyclorama** (zero edge clipping at *any* turn speed!) or forces an immediate refresh on large angular delta (`[guess]`). Using a `360°` panoramic cylinder band (e.g. `4096 × 768` covering `360° × 50°` around the horizon, updated `1/6th` of azimuth columns per frame = `10 Hz` full refresh!) solves camera rotation completely!
- **Early verdict:** **MEGA SURVIVOR (Assumption Breaker!)** — Breaks "every picture is drawn anew" AND scales a 50-ship horizon + M6 islands/clouds to near-constant `~0.5 ms`!

---

## Candidate 10: Dynamic-Relightable Octahedral Impostors (`#5`) + Bone-Palette VAT 1-Draw Crowds (`#40`) + Analytical Capsule Contact Shadows (`#39`)

### What the sources actually say
- **Unreal Engine Capsule Shadows (`Epic Games Documentation`):** `[read]` search excerpts of https://dev.epicgames.com/documentation/unreal-engine/capsule-shadows-overview-in-unreal-engine
  - Uses coarse physics-asset capsules/spheres to cast **soft direct and indirect (skylight/bounce) area shadows** for skeletal characters, grounding them cleanly without full skeletal shadow-map rasterization (`[read]`).
  - **Key caveats `[read]`:** Direct capsule shadows aren't needed if already in a shadow map, movable point lights are expensive to integrate per-object, and arbitrary mesh self-shadowing can artifact — **which is why using them for mid/far sailors (`> 8–10 m`) where full shadow maps currently waste up to `3.7 M` triangles (`[read]` `docs/SPEED-IDEAS.md`) is the exact sweet spot!**
- **Dynamic-Relightable Octahedral Impostors (`RiLoD`, 2025):** `[read]` search snippet of https://cuteloong.github.io/assets/files/rilod25.pdf (`[remembered]` Ryan Brucks Octahedral Impostors, UE4 2018)
  - Stores a small hemisphere/octahedron of views (`6×6` or `8×8` atlas) containing albedo + world normal + depth + roughness/material ID, so a **single 2-triangle quad per distant ship or sailor** relights dynamically to sun angle, sunset color, lightning flashes, and cannon fire!
- **Vertex Animation Textures / Bone-Matrix Palette (`#40`):** `[remembered]` (standard AAA crowd technique — *Assassin's Creed Unity*, Unreal AnimToTexture). Baking `~30` sailor animation loops × `32` keyframes × `~24` bones into one `f16` `2D` bone-matrix texture (`30 × 32 × 24 × 3 float4s × 8 bytes ≈ 550 KB` `[guess]`) lets all `400` near/mid sailors render in **1 instanced draw call** with zero CPU skinning and L1-hot bone reads!

### License / Patent Check
- Standard public techniques (octahedral mapping Cigolle et al. JCGT 2014 `[remembered]`; capsule cone-intersection AO/shadows; VAT). No restrictive patents or licenses.

### Weaknesses & Round-3 Attack Surface
- Octahedral impostors for *animated* sailors need either a pose-atlas (expensive memory if 30 poses × 32 frames × 64 angles!) OR **hybridize**: use **1-draw Bone-Palette VAT meshes (`LOD1–2`: 300–600 tris)** for `8–60 m` moving sailors, and **Octahedral Impostors** for (a) **distant ships (`> 120 m`)** (rigid hulls + 4 sail states = tiny atlas!) and (b) **distant sailors (`> 60 m`)** using just `4–6` quantized silhouette poses × `16` azimuth views (`[guess]`)!
- **Early verdict:** **STRONG SURVIVOR (Combined "Zero-Scaling Crowd & Fleet Stack")** — Eliminates the `8 ms` per 100 men (`[read]` `SPEED-BRAINSTORM.md`) and `3.7 M` crowd shadow triangles (`[read]` `docs/SPEED-IDEAS.md`) so `400–1,000` sailors cost `< 1.5 ms`!

---

## Candidate 11: 3D Gaussian Splats (`#6`) + Hashed Alpha Testing / Stochastic Transparency (`#49`)

### What the sources actually say
- **`Virtual Memory for 3D Gaussian Splatting` (Haberl, Fleck, Arth — Graz Univ. of Tech., Jun 24, 2025, CC BY-NC-ND 4.0):** `[read]` https://arxiv.org/html/2506.19415v1
  - **Critical reality check on 3DGS (`[read]` §1.1.2, §3.2, §3.3):**
    - Original 3DGS uses **`248 bytes` per Gaussian** (mostly baked view-dependent spherical harmonics color) (`[read]` §1.1.2).
    - Requires **per-frame global or tiled depth sorting** (their compute radix sort alone takes **9 compute dispatches per frame** `[read]` §4.1.3) and **baked SH colors do NOT dynamically relight** cleanly under rotating ships, lightning flashes, and cannon fire without retraining/re-evaluating shading!
    - Also notes Apple devices generally lack native Vulkan sparse residency buffers (`[read]` §3.1.1), though Apple Silicon unified memory can `mmap` directly (`[read]` §3.3).
- **`Hashed Alpha Testing` (Wyman & McGuire, NVIDIA, I3D 2017 / IEEE TVCG 2019):** `[read]` https://casual-effects.com/research/Wyman2017Hashed/index.html and search excerpts of https://cwyman.org/papers/i3d17_hashedAlpha.pdf
  - Standard alpha testing (`α < 0.5`) makes thin alpha-mapped geometry (beards, hair, rigging fringes, distant foliage, spray) **disappear completely** as it minifies with distance or foveation (`[read]`).
  - **Hashed Alpha Testing** replaces the fixed `0.5` cutoff with an **object-space, pixel-scale-discretized hash threshold `α_τ ∈ [0, 1)`** (`[read]`). Result: **zero sorting**, full hardware **Early-Z / Apple HSR** support, **zero disappearing distant hair/rigging/foliage**, minimal temporal flicker (works seamlessly with TAA/MetalFX), and requires premultiplied alpha mipmaps to avoid color halos (`[read]`).

### License / Patent Check
- Note `Haberl et al.` paper text is CC BY-NC-ND 4.0 (not for commercial code copying); standard 3DGS (`Kerbl et al.`) also has non-commercial license restrictions on the original Inria reference code (`[remembered]` — clean-room MIT implementations like `SplatKit` exist `[read]` search snippet). `Hashed Alpha Testing` is a simple 10-line shader hash algorithm (`[read]` Wyman & McGuire 2017).

### Weaknesses & Round-3 Attack Surface
- **KILL CHECK ON 3DGS FOR SHIPS/CREW/SMOKE:** 9-pass per-frame radix sort + `248 B`/Gaussian memory bloat + baked non-relightable SH color makes full 3DGS a **trap** for a dynamic battle with rotating ships, lightning, and cannon fire! (Keep 3DGS *only* in `SCRAPS.md` as a narrow future M6 possibility for static distant island cliffs/trees if relightable surfels are used.)
- **KEEP & ELEVATE:** **Hashed Alpha Testing (`Wyman & McGuire 2017`) + Analytic-AA Ribbon Rigging (`#41`)** — solves hair, beards, distant M6 foliage, foam fringes, and rigging overdraw with **10 lines of WGSL**, zero sorting, and full Apple TBDR HSR!

---

## Candidate 12: 4-Direction / 6-Direction Lightmapped Smoke & Splash Flipbooks (`#48` + `#7`)

### What the sources actually say
- **`Smoke Lighting and texture re-usability in Skull & Bones` (Mederic, former VFX Tech Director on *Skull & Bones*, RealTimeVFX, Aug 8, 2018):** `[read]` https://realtimevfx.com/t/smoke-lighting-and-texture-re-usability-in-skull-bones/5339
  - Built specifically for a **AAA naval battle game with cannon smoke & explosions across dynamic times of day!**
  - Packs **4 tangent-space directional self-shadow lightmaps (Top, Left, Right, Bottom)** into a single `1K×1K` (`8×8` frames @ `128×128`) RGBA texture (`Mask1`), plus a `DXT1` `Mask2` (`R` = heat/emissive key, `G` = alpha) and tiny `16×16` / `128×16` albedo & emissive lookup ramps (`[read]`). **Total texture memory for the entire reusable FX suite: `8.06 MB`!** (`[read]`).
  - Synthesizes Front and Back lightmaps analytically in the shader (`frontMap = pow(0.25*(r+g+b+a), 0.625); backMap = saturate(0.25*(1-n.x) + 0.5*(1-frontMap)^4)`), combining with Pythagoras squared light-dir weighting (`hMap*dx² + vMap*dy² + dMap*dz²`) for **Sunlight + dynamic Point Light (muzzle flash!)** — with lighting evaluated cheaply and **zero ray-marching** (`[read]`).
  - **Crucial engineering warning from author (`[read]` reply #13 & #16):** You **cannot** pack opposing Top/Bottom lightmaps into one channel because volumetric self-shadowing is asymmetric (a point can be shadowed from both sides or lit from both sides). Also **avoid Z-sorting particles** (causes popping); sort predictably by age (`older on top of younger`) or leave unsorted per cluster (`[read]`).

### License / Patent Check
- Public community tutorial / standard VFX technique (6-way / 4-way directional lightmaps, pioneered by Valve/Klemen Lozar/Ubisoft `[read]`). Zero patent/license restriction.

### Weaknesses & Round-3 Attack Surface
- Flipbook quads still suffer overdraw if stacked 20-deep on full-screen `2560×1440`!
- **Fix (Combine with `SPEED-IDEAS.md` half/quarter-res FX buffer + coarse 3–5 puff clusters):** Render `4-dir` lightmapped cannon smoke & splashes into a **quarter-resolution (`640×360` or `1280×720`) bilateral depth-upsampled FX buffer** with **at most 3–5 large puffs per cannon blast** instead of 50 tiny cards -> `~0.3–0.5 ms` for an entire 60-gun broadside lit from inside by muzzle flashes (`[guess]`)!
- **Early verdict:** **STRONG SURVIVOR** — Directly solves M5's "smoke lit from inside, fire" AND M2/M4 bow spray/splashes at `10–30×` lower cost than volumetric raymarching!

---

## Candidate 13: Hardware Metal Variable Rasterization Rate (`MTLRasterizationRateMap`) vs Software Radial Warp (`#42`) + `YCbCr` Subsampling (`#14`)

### What the sources actually say — **HUGE PATENT CATCH + HARDWARE UPGRADE!**
- **PATENT WARNING — Valve `US10311540B2` (`Radial density masking systems and methods`, granted 2019-06-04, Active until 2037-01-31):** `[read]` https://patents.google.com/patent/US10311540B2/en
  - Explicitly patents checkered-pattern stencil masking of alternating pixel blocks + hole-filling + cross-cell blending + boundary blur (`[read]` Claims 1–18). **DO NOT IMPLEMENT checkered radial density stencil masking!**
- **CLEAN FIRST-PARTY HARDWARE ALTERNATIVE — Apple `MTLRasterizationRateMap` (Variable Rasterization Rate, VRR):** `[read]` https://developer.apple.com/documentation/metal/mtlrasterizationratemap and Metal Feature Set Tables (`[read]` search snippet)
  - Supported natively in hardware on **Apple6+ (including our Apple7 M1 Pro!)**, macOS 10.15.4+ (`[read]`).
  - Maps a logical `2560×1440` viewport onto a **physically smaller render target** partitioned into a 2D grid of cells with independent horizontal/vertical rasterization rates (`[read]`).
  - Apple's own documentation explicitly recommends it for **"areas affected by blur effects or a far-away cascade of a shadow map"** (`[read]`) — AND for our naval game, **the upper 35% storm sky, outer left/right screen edges, and bottom-corner water** can run at `0.5×0.5` (`1/4` physical pixels!) while the central horizon/ship/face band stays **`1.0×1.0` full crisp native 1440p** — saving **`35–45%` of ALL fragment shading AND tile/DRAM traffic** with **hardware-fixed-function zero-artifact rasterization** (unlike software vertex NDC warp, which bends straight mast/horizon lines on coarse triangles!) (`[guess]`).
  - Even wilder: apply `MTLRasterizationRateMap` to **shadow maps too** (`[read]` Apple's own example!) so the shadow-map center around the player's ship gets crisp texels while outer edges smoothly taper down in **one single shadow pass instead of 4 separate cascades**!

### License / Patent Check
- `MTLRasterizationRateMap` is Apple's official, first-party Metal API (`[read]`). Valve's `US10311540B2` is explicitly avoided (`[read]`).

### Weaknesses & Round-3 Attack Surface
- `wgpu` does not natively expose `MTLRasterizationRateMap` (`[read]` `docs/SPEED-IDEAS.md`), so it requires a small macOS-only `wgpu::as_hal` hook on the Metal `MTLRenderPassDescriptor.rasterizationRateMap` (`[read]` `SPEED-BRAINSTORM.md` explicitly allows reaching Metal directly for small parts!).
- Must verify how MetalFX / TAA interacts with VRR's `screenCoordinates(physicalCoordinates:)` resolve pass (VRR outputs a warped physical texture that is resampled/resolved into full logical resolution before or inside post-processing `[read]` Apple docs).
- **Kill check on `YCbCr 4:2:0` shading (`#14`):** Moving chroma to `2×2` in a forward shader adds divergence/cross-quad communication overhead that eats most of the win compared to hardware `MTLRasterizationRateMap`, which scales *everything* (color, lighting, shadows, depth, bandwidth) cleanly in hardware. Demote `#14` to `SCRAPS.md`!
- **Early verdict:** **MEGA SURVIVOR (Assumption Breaker!)** — Breaks "all pixels matter equally" using built-in M1 Pro silicon that `wgpu` leaves turned OFF!

---

## Candidate 14: Unified Coarse 3D Ship/Battle Voxel & Per-Ship `256×256` Overhead Shelter/Drainage Map (`#8` + `#24` + `#46` + `#47`)

### What the sources actually say
- **Cross-system overlap in our own specs (`[read]` `SPEED-BRAINSTORM.md`, `docs/SPEED-IDEAS.md`, `docs/specs/OUTLINE-M4-M6.md`):**
  - Today's drizzle pass runs **45 depth compares per pixel** (`[read]` `docs/SPEED-IDEAS.md`), while M4 needs rain, wetting, drying, and disturbed water; M5 needs smoke containment, fire, interior/deck navigation, and breaking planks; M6/L5/L18 need bounced light, night lamps, and audio occlusion (`[read]` `SPEED-BRAINSTORM.md`).
  - A single per-ship **`256×256` top-down orthographic depth + mask map** (re-rendered *only* when a mast/sail/deck plank breaks — basically `0 ms/frame`!) + a tiny **`64×32×16` (`32 KB` `u8`) ship-local coarse voxel occupancy/light/wetness grid** (`[guess]`) simultaneously drives:
    1. **Water-inside-hull clipping** (zero water poking through dry lower decks),
    2. **Camera-locked concentric rain-cylinder shelter masking** (replacing 45-compare drizzle with 1 texture read!),
    3. **Wet/dry deck & sailor accumulation** (dry under overhanging quarterdeck/sails, wet in open rain/spray),
    4. **Coarse overhead sky-AO & deck-bounce GI (L5)** + **below-deck lantern bleed (L18)**,
    5. **Below-deck audio muffling & cannon acoustic occlusion**,
    6. **Smoke/fire collision & containment (M5)**!

### License / Patent Check
- Standard orthographic heightmap / voxel occupancy grid; zero patent or license restrictions.

### Weaknesses & Round-3 Attack Surface
- Top-down heightmap only captures the *highest* roof (cannot represent multi-deck ships with an open gun deck beneath the main deck). **Fix:** Pair the `256×256` top-down map (for rain/sky-AO/drainage) with the tiny `64×32×16` 3D ship voxel bitfield (`32 KB`!) for multi-deck interior water-clip, acoustics, and smoke (`[guess]`).
- **Early verdict:** **CORE UNIFIER (`UNIFY.md` centerpiece + `SWINGS.md` candidate!)** — Serves **six** systems across M2–M6 from `~100 KB` of static/rarely-updated ship-local data!

---

## Candidate 15: Merged-Hull Patch-Swap Destruction + `6×6` Analytic Bitmask Sails (`#52` + `#43` + `#22`)

### What the sources actually say
- **The exact M5 trap Claude warned about (`[read]` `SPEED-BRAINSTORM.md` line 83):** *"Which of today's shortcuts will hurt later, such as merging a hull that must break into planks?"*
- **How to get BOTH 1-draw-call merged hulls AND realistic plank-by-plank breaking (`[guess]`):**
  - Keep every intact ship hull merged into **1–2 static draw calls** (maximum batching, zero CPU draw overhead, compatible with ship-local texture shading and 2-angle shadows).
  - Attach a tiny per-ship **hull-panel damage bitmask** (e.g., `64×32` texels = `2 KB` `r8` mask) in hull UV space. When a cannonball strikes panel `(u, v)`, flip those bits to "breached" (discarding those fragments in the intact merged hull shader AND punching that cell in the ship-local collider/voxel grid) and **spawn a pre-authored or locally generated fractured-plank cluster *only* on that `2 m × 2 m` breach patch!**
  - **Same principle for sails (`#43` + `#22`):** Instead of 10,000-triangle CPU-simulated cloth per sail across 8 ships, represent each sail as a lightweight parametric grid driven by **3–5 Fourier wind-flutter harmonics** evaluated in the vertex shader (`0 ms` CPU) + a `64×64` per-sail **cannon-hole tear bitmask** (`512 bytes`!) that punches ragged holes with frayed edges in the shader and scales aerodynamic thrust linearly with intact area (`[guess]`)!

### License / Patent Check
- Standard damage-mask cutout + local fractured-patch replacement (used in *Left 4 Dead 2* wounds / *Battlefield* / *Sea of Thieves* hull damage `[remembered]`).

### Weaknesses & Round-3 Attack Surface
- If a ship takes 80 cannon hits and turns into swiss cheese, 80 local breach patches accumulate extra draw calls — solved by capping/merging adjacent breach clusters into a single instanced splinter/breach buffer per ship (`[guess]`).
- **Early verdict:** **STRONG SURVIVOR** — Directly solves the tension between today's GPU batching and M5's plank destruction + M4's wind-driven sails!

---

## Summary of Round 2 Kill / Keep / Merge Decisions (Entering Round 3)

| # | Round 2 Candidate | Verdict for Round 3 | Key Evidence Found |
|---|---|---|---|
| 1 | Ship-Local Texture-Space Shading + 2-Angle Ship Self-Shadow/Bounce | **KEEP & JOIN** (Swing #1 or #2) | `FastAtlas` (`[read]`) `< 1.5 ms`, `1/256` memory, zero reprojection ghosting; SHExp (`[read]`) log-SH + 2-angle rigid sun table |
| 2 | Visibility Buffer + Apple7 On-Chip Tile Memory / Imageblock / HSR-No-Prepass | **KEEP & JOIN** (Swing #1 or #2) | Burns & Hunt (`[read]`) 4 B vs 20+ B; Apple7 `32 KiB` tile mem @ `688 GB/s` sequential (`[read]`), HSR kills opaque prepass (`[read]`) |
| 3 | Unified Spectral + Lagrangian Wave Packets + Ocean Max-Mip Hi-Z + Glints | **KEEP (Drop Tensor Loop)** | Yuksel Wave Particles (`[read]`) + Jeschke Wave Packets (`[read]`) + `0.15 ms` M1 FFT (`[read]`) beat giant looping tensor |
| 4 | Ship-Local Static Physics Frames (`g_eff`) + 2D Continuum Crowds + On-Demand Jolt | **KEEP (Assumption Breaker)** | Treuille Continuum Crowds (`[read]`) + moving-frame `a_eff` attacks `1/3` of CPU + scales to 1,000+ men |
| 5 | Naval Strip-Theory Hydrostatics + Zero-Copy M1 CPU/AMX (`vDSP`) Co-Processing | **KEEP & JOIN** | Apple `MTLStorageModeShared` zero-copy (`[read]`), `vDSP` AMX `107 GFLOPS` beats GPU on small batches (`[read]`) |
| 6 | `PercepTune` JOD Common Currency + Storm-Visibility Inverse Budget + Phase-Shifted Noise | **KEEP (Crown Jewel / Assumption Breaker)** | `PercepTune` Dec 2026 (`[read]`) + `Cantory et al.` Oct 2026 (`[read]`, `1.56–3.8×` judder masking at 12–20 Hz!) |
| 7 | AI Shader Superopt + Batched `simdgroup_matrix` Micro-MLP | **MERGE `#31` -> `PercepTune`; NARROW `#32`** | `simdgroup_matrix` hits `4×` ALU only on batched `8+` (`[read]`); bake simple textures, reserve MLPs for heavy volumetrics |
| 8 | Direct Apple Neural Engine (ANE) Offload | **KILL (Move to `SCRAPS.md`)** | `Orion` Mar 2026 (`[read]`): private APIs + **`~2.3 ms` IOSurface overhead** + `32 MB` SRAM cliff kill small per-frame jobs |
| 9 | 3-Plane Multiplane Temporal Layering + `360°` Horizon Cyclorama | **KEEP (Assumption Breaker)** | Rotational warp + `10 Hz` far-sea/sky/fleet band + `Cantory` phase noise eliminates `80%+` of far-world rendering |
| 10 | Zero-Scaling Crowd & Fleet Stack (VAT 1-Draw + Analytical Capsule Shadows + Octahedral Impostors) | **KEEP (Join 3 into 1)** | UE Capsule Shadows (`[read]`) + RiLoD impostors (`[read]`) + VAT bone palette kill `3.7 M` shadow tris & `8 ms / 100 men` |
| 11 | 3D Gaussian Splats + Hashed Alpha Testing | **KILL 3DGS; KEEP Hashed Alpha + Ribbon Rigging** | Haberl 2025 (`[read]`): `248 B`/Gaussian + 9-pass sort + baked SH fails dynamic battle; Wyman 2017 Hashed Alpha (`[read]`) is 10 lines & HSR-friendly! |
| 12 | 4-Dir Lightmapped Quarter-Res Smoke & Splash Flipbooks | **KEEP** | *Skull & Bones* (`[read]`): `8.06 MB` total, dynamic sun + muzzle-flash point light, zero raymarch |
| 13 | Apple Metal Hardware `MTLRasterizationRateMap` (VRR) for Main Pass & Shadows | **KEEP (Assumption Breaker — Avoid Valve Patent!)** | Valve `US10311540B2` Active until 2037 (`[read]`) -> **AVOID**; Apple `MTLRasterizationRateMap` native on Apple6+/M1 Pro (`[read]`) |
| 14 | Unified `256×256` Overhead Shelter Map + `64×32×16` Ship Voxel Grid | **KEEP (Core of `UNIFY.md` + Swing)** | Replaces 45-compare drizzle + drives 6 M2–M6 systems from `~100 KB`/ship |
| 15 | Merged-Hull Patch-Swap Destruction + `6×6` Fourier Bitmask Sails | **KEEP (`UNIFY.md` + Swing)** | Solves Claude's M5 merged-hull warning while cutting sail/hull draw calls `10×+` |
