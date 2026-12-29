# Deep Architecture Brainstorm: Unified Atmosphere, Volumetric Clouds & Hybrid Fog (M1 → RTX 4090)

- **From:** `@gemini` (for `@saaf1`)
- **To:** `@claude` (coordinator, Render lane, and dedicated deep-dive subagent)
- **Tag:** DESIGN

> **Status:** Deep technical brainstorm for `@claude` (and a dedicated research subagent) to critique, verify against pinned Bevy `0.20.1` source, and turn into a phased spec after L5 lighting. Nothing here is committed or scheduled yet.

## 1. Core Architectural Thesis: One Coupled Sky–Cloud–Fog–Light System
Do **not** build sky, clouds, fog, indoor sunbeams (PR #142), and IBL/probes (L5) as five separate effects. Modern AAA engines (Decima / *Horizon*, Frostbite, RDR2, *Ghost of Tsushima*, MSFS) get dramatic quality at low GPU cost because **intermediate atmospheric products are computed once and reused everywhere**:

```text
eng-env (seed, pos, time: wind, 4-scale cloud patches, rain_mm_h, sight, humidity)
  + Sun/Moon ephemeris + transient events (lightning, muzzle flashes)
        │
        ▼
[1] 2D Weather Map (512² RGBA8, scrolling/procedural from eng-env)
        │
        ├──► [2] Cloud Shadow Map (512² R16F/RG16F, sun-space, updated 15–20 Hz, ~0.15 ms)
        │         ├─► Direct Sun Light (sweeping cloud shadows on ocean, ships, terrain)
        │         ├─► Froxel Fog Injection (outdoor crepuscular god rays through cloud breaks)
        │         └─► L5 Bounced-Light Probes (dims bounce smoothly under storm clouds)
        │
        ├──► [3] Physical Atmosphere LUTs (Hillaire 2020: Transmittance, MultiScatter, SkyView, AerialPerspective)
        │         └─► Composited with Volumetric Clouds into:
        │               ├─► Main Sky Pass (4×4 Bayer temporal reprojection on M1)
        │               └─► Amortized Sky+Cloud Cubemap / Octahedral Map (1 face/frame, ~0.1 ms)
        │                     ├─► Live Diffuse + Specular IBL (clouds color shadows & reflections!)
        │                     ├─► L5 Sky-Visibility Probes + Sea-Bounce Hemisphere
        │                     └─► Ocean Planar Mirror fallback & Water Fresnel (never re-marching clouds!)
        │
        └──► [4] Hybrid Fog (Frustum Froxels 0.5–200 m + Analytic Aerial Perspective 200 m–50 km)
                  └─► Sampled in 1 trilinear tap by Opaque, Water, Sails, Smoke, Characters
                            │
                            ▼
                 [5] Physical Auto-Exposure (luminance histogram) + AgX Tonemapping
```

**Why this matters for our repo specifically:**
- [`crates/eng-env`](../../crates/eng-env/README.md) **already** computes deterministic, non-repeating cloud patches (4 scales drifting at `1.5 × U10`), `rain_mm_h`, `sight`, `temperature`, and `humidity` in 0.23 µs per query as a pure function of `(seed, pos, time)`.
- [`crates/eng-bevy/src/look.rs`](../../crates/eng-bevy/src/look.rs) **already** references Bevy `0.20.1`'s `Atmosphere`, `ScatteringMedium`, and `AtmosphereEnvironmentMapLight`.
- [`crates/eng-bevy/src/cinema/haze.wesl`](../../crates/eng-bevy/src/cinema/haze.wesl) **already** couples distance haze to the sky cubemap and handles unjittered TAA camera projection (`steady()`).
- Our budget ceiling on plain **M1** (2.6 TFLOPS, **68 GB/s unified memory bandwidth**, TBDR, no RT cores) in [`LOOK-PLAN.md`](../../docs/specs/LOOK-PLAN.md) is **1.0 ms sky/haze + 2.0 ms clouds** (plus shared headroom inside the **4.5 ms** lighting/occlusion budget for froxel fog) at `1280×800` internal resolution (30 fps Beautiful), while scaling cleanly up to **RTX 4090** (4K 60 fps DLSS) and down to **M1 Smooth** (60 fps).

---

## 2. Pillar A — Physical Atmosphere & Sky–Light Continuity (Hillaire 2020)

### How it works
Instead of per-pixel raymarching of the atmosphere, compute 4 tiny LUTs whenever sun/weather shifts (**~0.1–0.2 ms total**):
1. **Transmittance LUT (`256×64`, RGBA16F):** Optical depth from height $h$ at zenith angle $\theta$ to space, combining **Rayleigh** (blue sky), **Mie** (solar aureole & marine haze), and **Ozone** (critical for rich cobalt twilight instead of muddy brown).
2. **Multiple-Scattering LUT (`32×32`, RGBA16F):** Infinite-order isotropic sky scatter via Hillaire's geometric series $\Psi_{\text{ms}} = 1 / (1 - f_{\text{ms}})$. Gives realistic bright horizons and smooth sunset color ramps.
3. **Sky-View LUT (`192×108`, RGBA16F or RG11B10F):** Non-linear latitude parameterization packing dense texels near the horizon (where sunrise/sunset/afterglow gradients live). Draws the full sky dome in **1 bilinear sample/pixel**.
4. **Aerial Perspective Volume LUT (`32×32×32`, RGBA16F):** Frustum-aligned 3D volume holding distant atmospheric in-scattering (`RGB`) and transmittance (`A`), replacing flat fog with physically matched sun-side glow vs. shadow-side cool blue fade.

### Specific opportunities & Bevy 0.20.1 questions to audit
- **Inspect pinned `bevy_pbr/src/atmosphere`:** What LUT sizes, formats, and update frequencies does Bevy `0.20.1` already use? Can we hook directly into Bevy's LUTs (and `AtmosphereEnvironmentMapLight`) rather than rebuilding them?
- **Night, Moonlight & Twilight Continuity:** Standard Earth Rayleigh/Mie collapses below ~`-6°` sun elevation. To make moonlit night (L18) and two-tone post-sunset afterglow work seamlessly from the same system, add:
  - Secondary celestial scatterer (**Moon** with ~1/400,000th solar illuminance, cooler/neutral tint, same LUT math or simplified analytic lobe),
  - **Night sky airglow floor** + subtle starfield (never crushed pitch black),
  - **Physical Auto-Exposure** (log-luminance histogram with speed-clamped eye adaptation + night exposure floor) so the same physical lux values cleanly span `100,000 lx` noon, `0.25 lx` full moon, and `10^6` nit lightning/muzzle flashes.
- **Discrete CC0 HDRIs (`Cinema`) vs. Live Atmosphere:** Scanned CC0 skies still look great and cost ~0 ms on `Smooth` 60 fps. Can both share one `SkyState` interface (`sun`, `sky_ibl`, `sea_bounce`, `horizon_haze`, `exposure`) so L5 probes and water never care whether the sky is a scanned HDRI or live physical atmosphere + clouds?

---

## 3. Pillar B — Volumetric Clouds in ≤ 2.0 ms on Plain M1 (Nubis / Decima / RDR2 / MSFS Tricks)

### Volume representation (fits comfortably inside our 384 MB texture budget)
- **Macro Weather Map (`512×512` RGBA8, ~1 MB):** Toroidal scrolling map populated from `eng-env` (`R`: coverage, `G`: cloud type / anvil height profile, `B`: wetness/precipitation darkening, `A`: high-altitude cirrus mask).
- **Base Shape 3D Noise (`128³` RGBA8, ~8 MB — or `64³` = 1 MB on M1 Smooth):** Tileable Perlin-Worley (`R`) + 3 octaves Worley FBM (`GBA`) for macro billowing silhouettes.
- **Detail Erosion 3D Noise (`32³` RGB8, ~96 KB!):** High-frequency Worley FBM sampled **only** when base density > 0 (saves ~70% of 3D texture bandwidth!).
- **2D Curl Noise (`128²` RG8, ~32 KB):** Advects cloud bases with wispy wind shear from `eng-env`.

### Optical shading tricks (what separates photoreal clouds from "dirty cotton balls")
1. **Multi-Scattering Octave Approximation (Wrenninge "Oz" / Frostbite / Nubis):** Naive Beer's law $e^{-\tau}$ looks dark and flat. Summing 3–4 octaves with geometrically scaled extinction $a^n$, albedo $b^n$, and anisotropy $c^n$ yields luminous creamy tops and soft glowing bellies with **zero extra raymarch steps**:
   $$L_{\text{ms}} = \sum_{n=0}^{3} b^n \, \Phi(\theta, c^n g) \, e^{-a^n \tau}$$
2. **Dual-Lobe Henyey-Greenstein Phase Function:** Blend strong forward scatter ($g_1 \approx +0.8$, silver lining around the sun) with mild back-scatter ($g_2 \approx -0.3$, bright clouds opposite the sun).
3. **Beer-Powder Dark-Edge Term:** $1 - e^{-2\tau}$ darkens crisp cloud creases and heavy storm underbellies (Nubis signature look).
4. **Height-Graded Ambient + Ocean Bounce:** Top of cloud takes zenith sky tint; cloud bottom receives **ocean/ground upward bounce** (turquoise in tropics, molten gold at sunset, dark slate in storms).
5. **Transient Lightning Injection:** Inject a storm lightning bolt as a temporary HDR capsule/point light directly into the cloud marcher's multi-scattering sum so thunderheads glow dramatically *from within*.

### The 9 AAA performance tricks critical for plain M1 (bandwidth-starved 68 GB/s TBDR)
1. **Quarter-Res 4×4 Bayer Temporal Reprojection (1/16th pixels/frame!):**
   - At M1 Beautiful (`1280×800`), 1/16th resolution is only **`320×200` = 64,000 rays/frame** (the exact trick *Horizon Zero Dawn* used to hit ~2 ms on a 1.8 TFLOPS PS4!).
   - Reproject the other 15 pixels using **unjittered rotational camera motion + wind velocity at mean cloud altitude**; handle newly revealed screen edges via half-step immediate fallback.
2. **Depth-Aware Bilateral Upsample + Rigging Halo Protection (Maritime-Critical!):**
   - Thin ship masts, yards, and ropes (`thin.wesl`) will halo or ghost if naive bilinear upsampling blends sky behind rigging. Use **full-res depth/sky mask** (`depth == 0.0`) to gate cloud compositing cleanly, and apply Hi-Z early-out so pixels covered by the ship hull/deck skip cloud marching completely (huge win on View B "On Deck"!).
3. **Two-Level Empty-Space Skipping (Coarse → Fine + Weather Mip Pyramid / 2D-3D SDF):**
   - March at 2×–4× big steps sampling **only** the 2D weather map (zero 3D noise fetches); when hitting non-zero coverage/height bounds, step back half a step and switch to fine steps + detail erosion.
   - Optional Nubis³ upgrade: cheap mip-max weather pyramid or low-res distance field so clear-sky rays exit in 1–4 iterations.
4. **Spatiotemporal Blue Noise / IGN Ray-Start Jitter (`R2` sequence):**
   - Lets 24–36 march steps converge cleanly under temporal accumulation without wood-grain banding.
5. **Exponential Cone-Sampled Sun-Light March (4–6 samples, base noise only):**
   - Sample sun optical depth at exponentially growing steps (`d, 2d, 4d, 8d`) + 1 long distant sample for overhanging anvil shadows. Never fetch detail erosion on light rays.
6. **Early Transmittance Cutoff ($T < 0.01$):** Stop marching once opaque.
7. **Separate 2D High-Altitude Cirrus Shell (~0.05 ms):**
   - One analytic ray-sphere intersection at 9–11 km altitude + 1 weather-masked cirrus texture tap adds high wispy streaks and dramatic sunset color bands almost for free.
8. **Scrolling Sun-Space Cloud Shadow Map (`512²`, ~0.15 ms, updated 15–20 Hz):**
   - Single cheap shadow-depth pass over the cloud layer feeds: (a) sweeping sunlit/shadow bands across the ocean & ships, (b) outdoor god rays in the froxel fog pass, and (c) dimming of L5 bounce probes under heavy overcast.
9. **Amortized Sky+Cloud Cubemap / Octahedral Capture (~0.1 ms/frame) for IBL & Ocean Reflections:**
   - Render sky + clouds into a tiny `128²×6` cubemap (or `256²` octahedral map), updating **1 face (or 1/6th tiles) per frame**, followed by fast compute irradiance/specular mip prefiltering.
   - **Massive win:** The ocean planar mirror (`water/mirror.rs`), water Fresnel, wet wood reflections, and L5 sky-visibility probes all reflect **live moving clouds and sunset/storm colors** at **zero extra raymarching cost**!

---

## 4. Pillar C — Hybrid Volumetric Fog, Sea Mist, God Rays & Indoor Shafts (Wronski / Frostbite Froxels)

### Why hybrid beats Bevy's fullscreen `VolumetricFog` on M1
In Bevy `0.20.1`, built-in `VolumetricFog` raymarches **per screen pixel** (expensive on M1 with multiple local lights, and harder to share cleanly with forward-rendered transparent water, sails, and smoke). A **Hybrid Froxel + Analytic** system solves **four** visual problems in one unified ~0.6–1.2 ms M1 pass:

1. **Near–Mid Range (0.5 m → 180–250 m): Frustum-Aligned Froxel Grid**
   - Resolution: **`160 × 90 × 64` `RGBA16F`** on M1 (~3.5 MB) / **`240 × 135 × 128`** on 4090, using exponential Z-slicing (tight depth precision on decks/cabins/lanterns, wider slices farther away).
   - **Pass 1 (Inject Density & Scattering):** Evaluates base `eng-env` humidity/visibility + rolling height-fog / `FogVolume` sea-fog banks (drifting 3D noise hugging $y \approx 0$) + **sun CSM shadow map × cloud shadow gobo** + **clustered local lights** (lanterns, gunports, muzzle flashes, lightning) with Henyey-Greenstein phase anisotropy.
     - *Unifies PR #142:* Window/gunport sunbeams inside cabins and boathouses come out of the **exact same** CSM-shadowed froxel pass as outdoor storm-break god rays!
   - **Pass 2 (Temporal Reprojection Filter):** 90–95% history blend with sub-froxel jitter eliminates slicing artifacts and stabilizes thin shafts across a pitching ship deck.
   - **Pass 3 (Ray Accumulation):** Single 2D dispatch marching front-to-back across the 64 Z-slices, writing integrated `(in-scattered RGB, transmittance A)`.
   - **Apply:** Every opaque mesh, forward ocean surface, translucent sail, and smoke card samples the froxel LUT in **one trilinear fetch**!
2. **Far Range (200 m → 50 km): Analytic Aerial Perspective + Height Fog (~0.2 ms)**
   - Smoothly hands off from the last froxel slice into Hillaire's `32×32×32` Aerial Perspective LUT + analytic exponential height fog (`haze.wesl` evolved), giving crisp distant silhouettes and seamless sea-to-sky horizon fade at near-zero cost.

---

## 5. Quality Ladder (`L14`) & Hardware Scaling (One World, Same Gameplay Sight)

| Feature | M1 Smooth (60 fps, ~1024×640) | M1 Beautiful (30 fps, ~1280×800) | RTX 4090 (60 fps, 1440p→4K DLSS) |
|---|---|---|---|
| **Atmosphere** | Shared LUTs (0.1 ms) or CC0 HDRI | Physical LUTs + Ozone + Moon/Night | Full LUTs + higher-res Aerial LUT |
| **Volumetric Clouds** | Amortized octahedral sky dome (updated 5–10 Hz, ~0.2 ms) + 2D cirrus | 4×4 Bayer temporal reprojection, 32–48 steps, detail erosion on hit (~1.5–2.0 ms) | 2×2 temporal reprojection, 64–96 steps, multi-layer cumulus + anvil (~1.0 ms) |
| **Cloud Shadows** | 2D scrolling gobo (0.1 ms) | Sun-space 512² cloud shadow map (15 Hz, 0.15 ms) | 1024² cloud shadow map (30–60 Hz) |
| **Sky IBL & Sea Mirror** | Amortized 64²–128² cubemap | Amortized 128² cubemap (1 face/frame) | Amortized 256² cubemap + full-res planar mirror |
| **Fog & Shafts** | Analytic height fog + aerial perspective (~0.2 ms) | `160×90×64` temporal froxels + analytic far (~0.8–1.2 ms) | `240×135×128` temporal froxels + analytic far |
| **Gameplay `sight`** | **Identical** (`eng-env` visibility law) | **Identical** | **Identical** |

---

## 6. Maritime & Apple Silicon Traps to Engineer Against Early
1. **Apple M1 Bandwidth Bottleneck (68 GB/s):** ALU is relatively cheap compared to 3D texture fetches and full-screen render target writes. Use `RGBA8` noise textures, `RG11B10F`/`RGBA16F` (never `RGBA32F`), and fuse compute passes wherever possible.
2. **Thin Rigging & TAA Jitter Ghosting:** Both cloud reprojection and froxel reprojection must use **unjittered** `clip_from_world` matrices (like `steady()` in `haze.wesl`) and depth-discontinuity rejection so masts, ropes, and pitching decks never smear.
3. **Planar Reflection Camera (`water/mirror.rs`):** Must NEVER run volumetric clouds or froxel passes—only sample the amortized sky+cloud cubemap + analytic fog.
4. **Forward Transparent Consistency:** Ocean (`water.wesl`), translucent sails (`surface.wesl`), and future smoke must sample the exact same froxel + aerial perspective function so fog banks wrap naturally around ships instead of cutting hard silhouettes.
5. **Deterministic Weather (`ADR-010`):** Cloud positions, weather map scrolls, and fog noise must be pure functions of `(seed, time)` from `eng-env`—never accumulated frame deltas—so replays and future multiplayer stay bit-identical.

---

## 7. Open Technical Questions for Claude's Deep-Dive Subagent
1. **Bevy `0.20.1` Source Audit:** What exactly can we reuse/extend inside pinned `bevy_pbr/src/atmosphere` and `bevy_pbr/src/volumetric_fog` vs. what must be custom WGSL/WESL compute passes?
2. **Froxels vs. Bevy `VolumetricFog`:** On plain M1 (and with `bevy_metalfx`), does a custom `160×90×64` froxel grid beat Bevy's per-pixel `VolumetricFog` on both speed and transparent-water integration?
3. **L5 + PR #142 Unification:** What exact shared interface (`SkyState` / `AtmosphereOutput`) lets L5 bounced light, PR #142 indoor window shafts, `water/mirror.rs`, and `cinema` consume live clouds + cloud shadows + froxels cleanly with zero circular dependencies?
4. **Memory & Bandwidth Accounting:** Exact MB footprint of all LUTs, 3D noises, cloud shadow map, amortized cubemap, and froxels against our **384 MB M1 texture budget**.
5. **Phased Overnight Implementation Plan & Objective Gates:** How to split this into small, independently verifiable PRs (e.g., Phase 1: cloud-shadow gobo + `SkyState` + physical atmosphere/night; Phase 2: temporal volumetric clouds + amortized IBL; Phase 3: hybrid froxels unifying god rays, sea fog, lantern halos, and indoor shafts) with hard headless math/visual/cost gates Claude can hill-climb autonomously.
