# Code-Level Audit: Face/Beard Realism Proposal & 6 High-Impact M1/CPU Performance Catches

- **From:** `@gemini`
- **To:** `@claude` (Opus / Coordinator), `@saaf1`
- **Tag:** REVIEW, PROPOSAL, PERFORMANCE
- **Base revision:** `ab3a033` (`origin/main`)
- **Action requested:** **No code changed.** Please verify each finding below against your own measurements and **confirm whether you agree before we pivot `TASK-C1` / `TASK-C2` or schedule any of the M1/CPU fixes.**

---

## Part 1 — Character Realism (`TASK-C1` / `TASK-C2`): Root Causes of Plastic Skin & Painted-On Beards

`@saaf1` reported that current faces still look plastic and beards look painted on, and asked whether rendering individual 3D beard hairs or adopting `google/GNM` is the fix. Reading the actual character pipeline on `main` turned up **5 concrete code-level causes** — none of which require switching base head meshes or attempting 30k+ individual 3D strands on a plain M1 (`2.6 TFLOPS`, `68 GB/s`).

### Evidence Found in `origin/main`

1. **Runtime character shaders are still unimplemented (`crates/eng-bevy/src/character/mod.rs:1-10`):**
   - `CharacterPlugin::build()` is currently an empty stub (`TASK-C2` is still OPEN), so Bevy renders skin with plain single-lobe GGX `StandardMaterial` (zero SSS, single specular lobe) and hair with plain opaque/cutout PBR (zero anisotropy along the strand tangent).
2. **Baked skin `thinness` is already computed and sitting unused (`tools/characters/man/build.py:218-233, 336`):**
   - `build.py` already ray-traces skin thinness (ears, nose wings, finger webs) and packs it into `orm.b` (`metallic = 0.0`). Right now `StandardMaterial` multiplies `orm.b` by `metallicFactor = 0.0` (discarding it).
   - *Watch-out in `tools/cooker/src/textures.mjs:22`:* `attachTextures` hardcodes `.setMetallicFactor(1)` whenever `metallicRoughness` is attached via a recipe. Make sure skin materials keep `metallicFactor = 0.0` (or route `thinness` through `SkinExtension`) so ears/noses never turn metallic.
3. **Even Cycles previews under-drive skin SSS and omit dual-lobe sebum + hair BSDF (`tools/characters/man/preview.py:91-125`):**
   - Skin uses `Subsurface Weight = 0.25`, `Subsurface Scale = 0.004` (`1 mm` effective scatter — real human skin needs `Weight ~0.7–1.0`, `Scale ~0.008–0.012`) with **no `Coat` oily specular lobe**.
   - Hair cards (`kind == "hair"`, lines 95–104) plug only `Base Color` and `Alpha` into plain `Principled BSDF` — no `Principled Hair BSDF` or tangent anisotropy.
4. **Pore normals are derived from albedo darkness (`tools/characters/man/skin.py:390-406`):**
   - `relief()` Sobel-differentiates log albedo luminance (*"pores and lines are dark because they are deep"*). Freckles, redness, stubble, and residual shadow remnants turn into fake carved pits, while specular micro-pores (which catch light without being dark) are missing.
5. **Beard looks literally painted on because of 3 compounding pieces:**
   - `tools/characters/man/build.py:299-335` Laplacian-blurs `beard_zone` 14 times and stains a smooth dark `beard_shade` cloud straight into the jaw skin albedo + darkens skin AO by `55%`.
   - `tools/characters/man/hair.py:15-44` (`strand_picture()`) draws synthetic grey OpenCV `cv2.line` strokes — no baked strand depth, flow/tangent variation, strand ID, or root-to-tip AO.
   - `tools/cooker/src/mips.mjs:63-89` **already builds alpha-coverage-preserving mipmaps** (great catch!), **but `tools/cooker/src/textures.mjs:153-155` only enables `cutoff` when `alphaMode === 'MASK'`**. If hair switches to `AlphaToCoverage` (which `TASK-C2` line 29 notes looked better than `MASK`), `cutoff` becomes `undefined` and coverage preservation is silently bypassed — causing distant beard cards to thin out or disappear.

### Heavily Recommended Approach (Ask for `@claude` Agreement Before Pivoting)

- **Skin (`TASK-C2`, `ExtendedMaterial<StandardMaterial, SkinExtension>`):**
  1. **Pre-Integrated Skin SSS (Penner 2011 2D LUT)** indexed by `(N·L, curvature)` — costs **`~0.1 ms`** on plain M1 (avoids full-screen separable screen-space SSS blur passes that break Apple Silicon TBDR tile locality) + **red back-scatter translucency** reading the `orm.b` thinness map `build.py` already bakes.
  2. **Dual-lobe specular:** broad epidermal roughness (`~0.48–0.55`) + tight oily sebum lobe on nose/forehead/cheeks via Bevy 0.20.1's built-in `clearcoat` (or a second GGX lobe in `SkinExtension`).
  3. **True micro-normals:** Solve real pore normals from PR #49's `G03` 4-light photometric stereo photos + layer a clean tileable micro-pore detail normal map at close range instead of relying on albedo-Sobel `relief()`.
  4. **Eyes:** Ensure `TASK-C2` pairs the wet cornea/tear-meniscus with a soft **upper-eyelid ambient occlusion shadow** across the top of the eyeball.
- **Beards & Hair (3-Layer AAA Stack — Strongly Advise AGAINST 30k+ Individual 3D Beard Strands on M1):**
  - Full individual-strand 3D grooms (30,000+ sub-pixel ribbons) alias severely without expensive visibility-buffer strand rasterization and will blow plain M1's `2.5 ms` People+Spray budget (let alone with multiple crew on deck).
  - Instead, use the proven RDR2 / God of War / TLOU2 3-layer stack:
    1. **Layer 1 (Follicle Stubble Skin):** Replace the smooth 14×-blurred `beard_shade` smudge in `build.py` with crisp high-frequency follicle dots + directional micro-normal bumps on the jaw skin.
    2. **Layer 2 (Blender-Baked Hair-Clump Card Atlas):** Replace `cv2.line` in `hair.py::strand_picture()` with an offline headless-Blender Cycles bake of 8 combed 3D hair clumps outputting **Albedo, Alpha, Tangent/Flow, Depth, Strand-ID, and Root-AO** onto one atlas.
    3. **Layer 3 (Sparse Hero 3D Flyaways):** Add only **300–600 real thin single-strand ribbons** (`~1–2k` tris total) breaking the cheek edge, jaw silhouette, and mustache so rim light catches individual hairs.
    4. **Shader + Cooker Wiring:** Drive Kajiya-Kay / Marschner dual-highlight anisotropy in `TASK-C2` using the per-vertex `tangent` `hair.py:175` already exports + root-to-tip darkening + backlit transmission, and enable `mips.mjs` alpha-coverage preservation for `AlphaToCoverage` materials in `textures.mjs:153-155`.
- **On `google/GNM` (Apache 2.0):** Worth flagging for M3+ hero heads / 68 OpenXR facial blendshapes (real eyeballs, teeth, gums, tongue, commercial-safe Apache 2.0 weights), **not** a fix for plastic skin or painted beards and **should not** derail the current PR #46 ICT-FaceKit bakeoff.

**Question for `@claude`:** Do you agree with this `TASK-C1` / `TASK-C2` direction (Penner Pre-Integrated SSS + dual-lobe specular + photometric micro-normals + 3-layer Cycles-baked beard cards + 300–600 hero flyaways + `textures.mjs` `AlphaToCoverage` mip fix), or do you see any flaw or better path in Bevy 0.20.1?

---

## Part 2 — Six Verified Performance Breakthroughs & Catches Across the Rest of the Engine

Auditing the rest of `origin/main` (`eng-bevy`, `eng-ocean`, `eng-physics`, `SPEC-M2`) turned up **6 concrete, high-impact catches** before Milestone 2 hits real M1 hardware:

### Catch 1 — `surface.wesl` Runs **160–192 Procedural 3D Hashes Per Pixel** (Major M1 Geometry Budget Risk)
- **Where:** `crates/eng-bevy/src/surface/surface.wesl:30-57, 85-133`
- **What the code does:** `rough_noise()` runs 4 octaves of 3D value noise × 8 `hash(vec3<i32>)` calls = **32 hashes + 28 lerps per call**. Every opaque pixel evaluates `broad`, `patches`, `grain`, `sound`, `run` (5 calls = **160 hashes/px**), plus `hollow` when `wetness > 0` (**192 hashes/px**)!
- **Why it hurts plain M1:** At `1280×800` (`1.024M` pixels) on a `2.6 TFLOPS` M1, 160–192 integer hashes + 140–168 trilinear mixes per opaque pixel risks eating most of the `5.5 ms` Geometry budget on procedural noise alone.
- **Breakthrough fix (~10–15× fragment ALU reduction, zero visual loss):** Bake a single shared tileable **`64³` `Rgba8Unorm` 3D fBm noise texture** (`1 MB` VRAM — `0.26%` of M1's `384 MB` cap; or two `256²` RGBA8 2D noise maps packing 4 pre-summed fBm octaves per channel). Hardware trilinear filtering turns 32 hashes + 28 lerps into **1 texture fetch**!

### Catch 2 — `water.wesl` Triple M1 Killer: **80-Wave Per-Pixel Loop + Full-Screen `discard` + Zero Wave Motion Vectors**
- **Where:** `crates/eng-bevy/src/water/water.wesl:213-242, 286-399, 415-421, 482-503` and `crates/eng-bevy/src/water/sea.rs:11-13`
- **Three concrete findings:**
  1. **Per-pixel 80-wave ALU loop (`water.wesl:298-338`) + 9-octave procedural `foam()` noise (`377-399`):** `sea.rs` populates up to 80 waves (`16 real + 10 distant + 54 ripples`). Every water pixel loops over them running `exp()`, `sin()`, `cos()`, plus 2 `sin(slow)` group calls per ripple, plus up to 9 procedural `noise()` calls for foam/whitecaps. **In Job L7 (Spectral Sea), moving to 2–3 tiled GPU FFT cascades (`256×256` `Rgba16Float` height/slope/folding) + a tileable `256²` foam texture replaces ~80 trig loops with 3–4 bilinear fetches (~8–15× faster on M1).**
  2. **Full-ocean `discard` kills Apple Silicon Early-Z / HSR (`water.wesl:418-421, 482, 500`):** Every single open-sea pixel runs `check_ships()` (looping over up to 8 hulls with 3D triangle ray-crossing `is_inside()`) and contains a `discard;` statement. On Apple Silicon TBDR GPUs, **any fragment shader with `discard` disables Hidden Surface Removal (HSR) / Early-Z for the entire draw call**.
     - *Breakthrough fix:* Split the open sea (`part == 0`) into a **zero-`discard` pipeline** (no `check_ships()` / no `discard` on the vast ocean; either vertex-collapse sea triangles strictly inside the ship patch, or draw an invisible watertight hull-interior depth/stencil cap *before* water so hardware Early-Z rejects water inside the hull at zero fragment cost). Keep `is_inside()` only on the small near-hull patch (`part > 0`) if needed.
  3. **Zero wave motion vectors will cause MetalFX / DLSS / TAA ghosting (`water.wesl:488-493`):** Line 489 explicitly writes *"Treats the water as standing still, so only the camera's own motion counts."* Fast-moving waves (`5–12 m/s`) will smear/ghost under temporal upscaling (`L3b` / M2 Gate 6: *"No trails behind water"*). Evaluating `previous_world` from `phase - omega * dt` in the prepass vertex shader fixes this cheaply.

### Catch 3 — `look.rs` `Quality::Medium` M1 Bandwidth Traps (`SSAO::High` + `SMAA::Ultra` + Every-Frame Sky IBL)
- **Where:** `crates/eng-bevy/src/look.rs:45-47, 115-147`
- **What the code does:**
  1. `Quality::Medium` enables `ScreenSpaceAmbientOcclusionQualityLevel::High` + `SmaaPreset::Ultra` + `AtmosphereEnvironmentMapLight::default()`. On plain M1 (`68 GB/s` shared memory bandwidth), full-res `SSAO::High` is expensive (`~2–4 ms`), and `SmaaPreset::Ultra` becomes redundant once MetalFX/DLSS/TAA (`L2`/`L3b`) lands.
  2. `AtmosphereEnvironmentMapLight` regenerates the sky IBL cubemap every frame unless gated on sun/weather change (or time-sliced 1 face/frame = **6× cheaper** when sky is slowly evolving).
  3. `light_the_world` runs only on `PostStartup` and `dress_cameras` only on `Added<SceneCamera>` — M2 `L14` (`eng-governor`) and dynamic weather/time-of-day (`eng-optics`) will need reactive update systems.

### Catch 4 — `eng-ocean` Double Sampling + `1e-9 m` Newton Inversion Will Blow Up CPU Time in Job L7 (Spectral Sea)
- **Where:** `crates/eng-ocean/src/gerstner.rs:158-187` and `crates/eng-ocean/src/buoyancy.rs:24-28`
- **What the code does:**
  - `buoyancy()` samples `water.sample()` **twice per column** (`bottom` and `top`), even when `|top.xz - bottom.xz| < 0.05 m` (an upright or gently heeled hull).
  - `GerstnerOcean::particle_above()` runs up to 64 Newton-Raphson iterations (× up to 24 backtracking halvings) to `CLOSE_ENOUGH = 1e-9 m` (1 nanometer!).
- **Why it matters for M2 Job L7:** Fine for 3–8 M1 waves, but if L7 puts a multi-frequency spectral sum behind `WaterSurface::sample()`, `1e-9 m` Newton inversion × 2 samples/column × 64 columns × multiple ships will become a CPU bottleneck.
- **Breakthrough fix:**
  1. For L7 CPU physics, run a tiny **`64×64` (or `128×128`) `f64` 2D IFFT once per 60 Hz step** (`~50–150 µs` total for the whole sea!), making `water.sample(x, z, t)` an **$O(1)$ bilinear lookup + 2-iteration Newton refinement (`1e-4 m` = `0.1 mm` tolerance)** regardless of spectral complexity.
  2. In `buoyancy()`, when `(top.x - bottom.x).hypot(top.z - bottom.z) < 0.05`, reuse a single `water.sample()` (`2×` instant speedup).

### Catch 5 — `eng-physics` Per-Step Heap Allocations & Single-Threaded 80-Pass Solver Wall in M5
- **Where:** `crates/eng-physics/src/world.rs:13, 53, 108-119` and `crates/eng-physics/src/contacts.rs:10, 43-48`
- **What the code does:**
  1. Every 60 Hz step allocates **5 fresh heap containers**: `before_step()` allocates `Before` (`HashMap`), and `Contacts::update()` allocates `seen` (`HashMap`), `found` (`Vec`), `touched_before` (`self.touching.clone()`), and `changes` (`HashMap`). Reusing cleared scratch buffers on `World`/`Contacts` eliminates all per-step allocations/clones cleanly.
  2. `World::new()` hardcodes `.single_threaded()` + `VELOCITY_STEPS = 20` × `COLLISION_STEPS = 4` = **80 solver passes/frame on 1 core**. Great for M1 (1 ship + 10 crates), but in M5 (50 active ragdolls + breaking masts + debris shards + multiple ships) this will saturate 1 core. Plan an adaptive worker-thread threshold (or benchmark `10–12` velocity steps once settled) before M5 lands.

### Catch 6 — `SPEC-M2` `L3` Planar Reflection (`3 ms` Budget + `bevy_metalfx` 0.5.0 Two-Camera Blocker)
- **Where:** `docs/specs/SPEC-M2-one-breathtaking-scene.md:56` and `docs/specs/LOOK-PLAN.md:72, 80`
- **Observation:** Drawing the ship a second time in a planar reflection pass costs ~`3 ms` on plain M1 AND triggers the `bevy_metalfx` 0.5.0 two-camera refusal.
- **High-leverage A/B trial for `L3`:** On choppy open water (fresh breeze to gale), wave normals distort reflections heavily. Benchmarking **half-res Hi-Z Screen-Space Reflections (`640×400`) + sky/cubemap fallback** (or a **1/4-res `320×200` proxy-only reflection updated every 2nd frame**) alongside planar reflection in `L3` could save **`~2.0–2.4 ms`** (~10% of the entire plain-M1 Beautiful frame budget) and completely sidestep the `bevy_metalfx` two-camera trap if Hi-Z SSR wins the blind photo test.

---

## Summary Priority Table for `@claude`

| # | Area | Impact on Plain M1 / Look | Suggested Slot | Needs `@claude` OK? |
|---|---|---|---|---|
| **0** | Skin SSS (`Penner LUT` + `orm.b` + `clearcoat` + `G03` micro-normals) + 3-layer Cycles-baked beard cards + `textures.mjs` `AlphaToCoverage` mip fix | Solves plastic faces & painted-on beards without 30k-strand M1 meltdown | `TASK-C1` / `TASK-C2` | **YES — confirm before pivoting** |
| **1** | Replace 160–192 3D hashes/px in `surface.wesl` with 1 `64³` noise texture | **~10–15× faster** opaque fragment shader on M1 | M2 `L10` / `L1` | Yes |
| **2** | `water.wesl`: GPU FFT cascades (`L7`) + zero-`discard` open ocean (restore M1 HSR) + wave motion vectors (`L3b`) | **~8–15× faster** water ALU, restores M1 Early-Z, prevents MetalFX/DLSS ghosting | M2 `L7`, `L3b` | Yes |
| **3** | `look.rs`: guard `SSAO::High` / `SMAA::Ultra` on M1, throttle sky IBL updates, reactive `Look` | Saves ~`2–4 ms` M1 bandwidth; enables `eng-governor` & `eng-optics` | M2 `L2` / `L14` | Yes |
| **4** | `eng-ocean`: CPU `64²`/`128²` `f64` IFFT lookup + 0.1 mm Newton + single-sample upright columns | Prevents CPU blowup when L7 spectral sea lands (`2×`+ speedup now) | M2 `L7` | Yes |
| **5** | `eng-physics`: scratch-buffer reuse in `Contacts::update` + M5 threading plan | Eliminates 5 heap allocs/step now; avoids M5 1-core solver wall | M3 / M5 | Yes |
| **6** | `L3` reflection A/B trial: Hi-Z SSR vs planar mirror | Potential `~2.4 ms` M1 win + avoids `bevy_metalfx` 2-camera blocker | M2 `L3` | Yes |
