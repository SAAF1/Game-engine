# SAAF1/Game-engine — Deep Architectural & Efficiency Baseline Audit

> **Purpose:** Ground-truth architectural map and verified waste inventory for the 500-idea efficiency research sweep. Every file path, symbol, line number, shader pass, buffer size, and Mac M1 Pro measurement below was verified directly against `/home/antigravity/SAAF1/Game-engine` (Rust + pinned Bevy 0.20.1 + wgpu-hal 30.0.2 + patched `oxijolt` 2.0.1).
>
> **Rule for Domain Subagents:** Do NOT re-propose anything listed under **Already Built** unless you explicitly evolve it (`[PRIOR-EVOLVED]`) or rescue a shelved/disabled variant (`[RESCUED]`). Cite exact file paths and symbols from this audit or directly verified source lines.

---

## 1. Hardware Targets & Real Measured Baseline (Apple M1 Pro, Dec 2026)

- **Primary GPU Target:** Apple M1 Pro (16 GPU cores, Apple7 TBDR, 200 GB/s unified memory, 16 GB RAM, `Metal`). Target: **60 fps (≤ 16.67 ms)** at 2560×1440 window (`MostDots::WINDOW` cap; internal scene render at `DrawnShare::BUILT_UP = 2/3` → **1707×960 = 44.4%** of pixels, temporally upscaled via `cinema/join.wesl`).
- **Secondary Targets:** NVIDIA RTX 4090 (4K 3840×2160 @ 60+ fps, discrete VRAM & warp execution), CPU scaling (400 → 3,200+ crew across 4–10 ships of the line), unified RAM/VRAM budget.

### Latest Real M1 Pro Timings (`docs/SPEED-IDEAS.md`, jobs 37–89, Dec 28, 2026)

| Scenario (2560×1440 `Max`/`Medium`, 44% drawn) | Frame (ms) | Main Thread (ms) | GPU (ms) | Notes / Bottleneck Split |
|---|---:|---:|---:|---|
| `calm` (1 ship, flat sea) | **14.9–15.5** | — | ~14.5 | Under 60 fps budget |
| `breeze` (1 ship, open sea) | **14.3–15.1** | — | ~14.3 | Climbs to ~19 ms when deck water accumulates |
| `live_sunset` (1 ship, near shore) | **15.6** | — | ~15.0 | Sea = 3.9 ms |
| `storm` (1 ship, open sea) | **16.9** | — | ~16.5 | On the 16.67 ms edge |
| `battle_four_ships` (4×32m ships, 400 men) | **17.8** | **11.7** | **17.8** | GPU-bound; GPU breakdown (~18.7 pre-batch): Main opaque/sea/sky **8.3**, Depth/normals+waves **5.0**, End (join/rain/bloom/tones/finish) **3.5**, Sky/reflections/SSAO **1.1**, Shadows/cull **1.1** |
| `battle_four_ships` @ 3456×1944 (full screen, uncapped) | **25.4–26.5** | ~12 | ~25 | Full-screen end alone = **5.4–5.5 ms** regardless of internal res |
| `target_storm` (storm at beach) | **30.1–33.9** | — | ~30 | Sea = **18.4 ms** (shading = 11.8 ms, foam 1.9, shine 2.2, light 1.8, air 1.0) |
| `battle_four_ships` (4×57m ships, **3,200 men**) | **30.4** | **27.0** | **23.2** | **CPU-bound**: joints/poses/transforms + loose water CPU (9.6 ms) + render thread `prepare` (12 ms) |
| Spyglass 5°–15° FOV in storm | **30.0–38.0** | — | ~30–38 | `view_grid` + `kept` wave prep = **11.5–11.6 ms**; sea corners = ~7 ms |

### Crucial Measured Facts (Avoid Debunked Claims!)
1. **Pixel-independent fixed GPU cost is ~14–15 ms on M1 Pro** in 4-ship scenes (dropping pixels by 4× only saved 2.9–6.5 ms GPU). Geometry, vertex shading, compute passes, pass-transition overhead, and full-res post-processing dominate once `DrawnShare = 2/3` is active.
2. **In `battle_four_ships` (overcast), `OverheadLight::Roofed` already eliminated shadow maps** (saving 5.0 ms!). Directional CSM shadows still cost **2–5 ms** in sunlit/clear scenes.
3. **Removing `discard` from sea mesh alone saved nothing** (`+0.16 ms`), because `water/once.rs` already deferred open-sea shading to a fullscreen pass after the depth/normal prepass.
4. **Fusing bloom+tones into `join` (`LastSteps::InJoin`/`ToScreen`) was built (`cinema/last.rs`),** saved 0.4–1.2 ms GPU at 3456×1944, but showed slightly *higher* frame wall-clock on M1 Pro in one test (kept off by default: `LastSteps::Apart`) — likely due to register pressure in `join.wesl` or command scheduling; **worth rescuing with compute/f16/tile-LDS!**
5. **CPU simulation (`eng-sim` + `eng-physics`) runs on a background thread (`ahead.rs`)** 6 steps ahead for non-interactive playback, but still limits scaling at 3,200 men (17–18 ms/step with 10% walking on single core; 70 ms before `rest.rs`).

---

## 2. Hard Engine Constraints & ADRs

- **ADR-001:** Bevy pinned to **0.20.1**. Simulation crates (`eng-core`, `eng-physics`, `eng-ocean`, `eng-sim`, `eng-audio`, `eng-assets`, `eng-light`) NEVER depend on Bevy.
- **ADR-002 & ADR-012:** Patched `oxijolt` 2.0.1 (Jolt Physics 5.7) with deterministic cross-platform simulation.
- **ADR-003:** Engine crates contain zero game-specific concepts (plain inputs: place, amount, speed, time).
- **ADR-004:** Must stay testable headless / GPU-less (Lavapipe CI); fidelity tiers (`Quality::Low`, `Quality::Medium`) share the same world.
- **ADR-009 ("The Look Comes First"):** Zero visible quality regression or physics drift; every efficiency trick must be perceptually invisible or strictly preserve visual/physical fidelity.
- **ADR-010 (Multiplayer & Determinism):** Simulation LOD/culling must NEVER depend on camera frustum/look direction; only on player proximity / physical reach. Visual-only effects may freely depend on camera look, and must be deterministic functions of `(time, state)` so jumping/scrubbing reproduces identical frames.
- **ADR-011:** Custom lock-free-channel stereo mixer (`eng-audio`) over `cpal`.
- **wgpu 30 / Apple7 Metal Limits:** No MetalFX native binding in stock wgpu (requires `as_hal`), no Rasterization Rate Maps / VRS in wgpu, no Metal tile shaders / framebuffer fetch in wgpu, no lossy compression (needs Apple8+), no `enable f16` currently used anywhere in `.wesl`/`.wgsl` (supported in wgpu/Metal via `shader-f16` / Naga!). `TRANSIENT_ATTACHMENT` *is* supported.

---

## 3. Master "Already Built" Inventory (Do NOT Redundantly Re-Propose)

| Subsystem | Already Implemented Optimizations | Exact Files |
|---|---|---|
| **1. Sky/Atmos/Weather** | Dynamic 3D fog froxel volume (`160×90×64` tiled into `1280×720` `Rgba16Float` with 8×8 slices); volumetric beams at quarter-res (`beams.rs`); cheap rain veil + sparse 2D drop strips (`rain.rs`); early-out haze when `left > 0.9998` & single `horizon()` lookup (`haze.wesl`); single-sky default (`--one-sky`). | `cinema/fog.rs`, `beams.rs`, `rain.rs`, `haze.wesl`, `clouds.rs` |
| **2. Lighting/Shadows/AO/GI** | Overcast roof-heightmap replaces CSM shadow maps (`cinema/roofs.rs`, `OverheadLight::Roofed`); SSAO skips sea/sky pixels (`corners.wesl` `read_later()` + `corners_smooth.wesl` early-out) and uses `1 slice × 3 samples` (`Occlusion::OverFrames`); incremental dirty-AABB async CPU GI raytracer (`eng-light/lit.rs`, 1 bounce/task, partial 3D texture sub-upload in `indoors/news.rs`); mirror uses coarsest LOD & skips skinned meshes (`water/mirror.rs`). | `cinema/corners.wesl`, `roofs.rs`, `indoors/mod.rs`, `eng-light/src/lit.rs`, `water/mirror.rs` |
| **3. Ocean/Water/Beads** | Polar spoke-ring GPU wave grid (`view_grid.wesl`) + temporal bicubic Hermite wave tile cache (`kept.rs`, `work_out_nodes`); prefix-sum subpixel slope filtering (`add_up_slopes` + `work_out_slopes`) + coarse 128×32 hidden-variance LUT (`work_out_hidden`); deferred open-sea shading (`once.rs` `FROM_DEPTH`, avoids 2×2 quad overdraw); strip-ordered sea mesh (`grid::STRIP = 8`); async chop/ripple CPU generation (`SmallWaves`); sea-floor distance-to-shore precompute; loose water (`beads`) half-res raster + 16×16 wet-tile culling + planar-water blur bypass (`even_*_sparing`) + froth ripple/sail bypass. | `water/view_grid.rs`, `kept.rs`, `once.rs`, `grid.rs`, `beads/drawer.rs`, `beads/skin.wgsl`, `beads/lit.wesl` |
| **4. Smoke/Fire** | Half-res smoke render + depth-aware 2×2 bilateral upsample (`smoke/draw.rs`, `smoke.wesl`); puff count LOD (`40 → 7` with distance/age); hierarchical cloud-vs-puff self-shadowing (`as_one`); per-vertex (5×5 grid) lighting/shadowing; custom 16-flash storage buffer (`flashes.rs`) avoiding Bevy clustered point lights; lazy WebP decode. | `smoke/mod.rs`, `smoke/draw.rs`, `smoke/smoke.wesl`, `smoke/flashes.rs` |
| **5. Surfaces/Geometry** | Precomputed 3D mipmapped 4-octave noise texture `rough` (128³ `R8Unorm`, 1 fetch = 4 octaves, `surface/noise.rs`); `16×4×16` bitmask spatial grid for splashed wet places (`surface/wet.rs`); CPU draw grouping (`draws.rs` `NoIndirectDrawing`); mesh triangle cache optimization on load (`reuse.rs`); per-cascade shadow LODs (`models.rs`); lamp shadow triangle cap (`HEAVY = 5,000`); lazy async ship-hull PVS visibility cubemaps (`walls.rs`). | `surface/noise.rs`, `surface/wet.rs`, `draws.rs`, `reuse.rs`, `models.rs`, `walls.rs` |
| **6. Characters/Crowds** | Unused-bone stripping per mesh (`skins.rs` `Bones::OnlyUsed`); disabling hidden character joints & meshes (`character/aside.rs`, `models.rs:rest`); screen-height animation rate throttling (`30 Hz` < 5%, `15 Hz` < 2%, staggered, `character/moves.rs`); combined single-draw far LOD shader (`small.wesl`); `CoarserMen(1.4)`; eyeball visibility gating in `gaze.rs`; quantized global wetness (`1/32` steps). | `skins.rs`, `character/aside.rs`, `character/moves.rs`, `character/small.wesl`, `character/gaze.rs` |
| **7. Post/AA/Upscaling** | Internal 2/3 res (`DrawnShare::BUILT_UP`, 44.4% pixels) with Halton-32 temporal upscaler (`cinema/join.rs/wesl`); `MostDots::WINDOW` 1440p cap with macOS hardware stretch (`most_dots.rs`); `SkipEmptyPass(true)` drops empty 2D camera pass; `LastSteps::InJoin`/`ToScreen` (built, currently OFF); `HalfGlow` (built, currently OFF); `gleam.rs` 1-ray temporal SSR + analytical `flats.wesl` sail reflection proxies; DebandDither disabled when film grain is on. | `cinema/join.rs`, `most_dots.rs`, `last.rs`, `gleam.rs`, `flats.rs` |
| **8. Physics/Ocean/Sim** | Background sim thread (`ahead.rs`, 6 steps ahead); resting/sleeping characters on moving ship decks (`eng-physics/src/rest.rs`, 2m spatial hash for loose props); 16-lane SIMD-friendly polynomial `sin_cos` + `fade` (`eng-ocean/src/many.rs`); timestamp-cached FFT chop tiles (`eng-ocean/src/chop.rs`); red-black cell ordering + active-cell bitset in FLIP `Tank` (`eng-ocean/src/pieces.rs`); staggered splash checks (`STANDING=15`, `RESTING=30` steps). | `ahead.rs`, `eng-physics/src/rest.rs`, `eng-ocean/src/many.rs`, `chop.rs`, `pieces.rs` |
| **9. Audio** | Lock-free mpsc audio thread (`eng-audio/src/mixer.rs`); future-peak `ahead` envelope for priority/voice stealing (`Sample::left_db`); silence threshold `-72 dB`. | `eng-audio/src/mixer.rs`, `player.rs` |
| **10. Assets/Memory** | Dual BC7/ASTC glTF manifests (`AssetManifest::gltf_for`); ship textures `RenderAssetUsages::RENDER_WORLD` (dropped from CPU RAM); shared material deduplication (`surface/mod.rs:Made`, `character/mod.rs:Made`). | `eng-assets/src/lib.rs`, `models.rs` |

---

## 4. Deep Subsystem-by-Subsystem Audit (Verified Waste & Opportunities)

### Subsystem 1: Sky, Atmosphere, Clouds, Fog, Beams, Haze & Rain
**Key Files:** `crates/eng-bevy/src/cinema/{mod.rs, air.wesl, through_air.wesl, haze.rs, haze.wesl, fog.rs, fog.wesl, beams.rs, beams.wesl, rain.rs, rain.wesl, clouds.rs, clouds.wesl, sky.rs}`

**Active Pipeline:**
- `fog.rs`: Full-grid compute (`160×90×64 = 921,600` froxels) every frame packed into a `1280×720` `Rgba16Float` 2D atlas (`8×8` slices) via `fill` (`workgroup_size(8,8)`) + `march` (`160×90` serial Z-loop over 64 slices).
- `beams.rs`: Quarter-res (`w/4 × h/4` `R16Float`) volumetric shadow-map raymarch (16 steps) + fullscreen additive `draw` pass.
- `haze.rs`: Fullscreen `post_process_write()` pass (`Rgba16Float` → `Rgba16Float`) + separate `low_clouds` / `moving_sky` raymarching.
- `rain.rs`: Distant rain veil folded into `join.wesl` (`@if(RAIN)`), plus instanced near drop quads (`draw_rain`).

**Verified Code-Audit Waste:**
1. **`fog.wesl:84-99` (`fill`) — 100% Unculled 3D Froxel Evaluation + Redundant `cloud_light`:** Runs ALL `160×90×64 = 921,600` froxels EVERY frame with NO depth-buffer occlusion culling (froxels behind ship hulls/islands are shaded identically to visible air!), NO temporal reprojection/checkerboarding, and calls `cloud_light()` (3× 2D value noise = 12 hashes) + 2× 3D `noise()` (16 hashes) per froxel = **~25.8M hashes/frame**! Even worse, `fog.wesl:103-118` (`march`) marches all 64 slices serially per `(x,y)` without early-out at scene depth or saturation (`left < 0.005`), and `fog.rs:144-166` allocates a fresh `UniformBuffer` + 2 `BindGroup`s EVERY frame!
2. **`beams.wesl:98-145` (`shine`) — Full 16-Step Cascade Shadow Raymarch Without Early-Out + 64× Redundant `cloud_light`:** Every quarter-res pixel marches 16 steps calling `fetch_directional_shadow` (cascade lookup + PCF + `cloud_shade`!) + 3D `noise()` (8 hashes) EVEN ON PIXELS WITH ZERO VISIBILITY/OCCLUDED SKY, and `beams.wesl:160-177` (`add`) runs a full-res fullscreen pass (5 bilinear/depth bilateral taps on 100% of pixels, copying/blending) even where `beams` is 0! Plus `beams.rs:212-238` creates new `BindGroup`s every frame.
3. **`haze.wesl:88-167` — Full-Screen Copy Pass + Expensive `moving_sky` & `low_clouds` Per Pixel:**
   - `haze.rs:198` calls `target.post_process_write()`, copying 100% of HDR `Rgba16Float` pixels even though `haze.wesl:104-110` early-outs to `return old` for near deck/ship pixels!
   - When `sky_height > 0` (`moving_sky`, lines 66-85), EVERY sky pixel runs a **4-octave procedural value noise + 2 finite-difference gradient calls = 12× 2D noise evaluations** per pixel (`1707×960`), with NO temporal reuse or sky-dome LUT caching despite clouds drifting slowly!
   - When `low_clouds > 0` (lines 120-165), every pixel near the horizon marches a procedural multi-layer cloud slab per pixel.
   - `haze.wesl:92-97` calls `cloud_light` twice (midpoint + endpoint) on every hazy pixel AND `through_air.wesl` duplicates this entire `haze` + `cloud_light` + `from_box` computation inside `water.wesl`, `film.wesl`, `wet.wesl`, `drops.wesl`, `aboard_surface.wesl`, `aboard_film.wesl`, `beads/lit.wesl`, and `smoke.wesl`!
4. **`clouds.wesl:40-72` (`cloud_light`) — Per-Pixel Multi-Octave Hash Evaluated Everywhere:** Called inside Bevy's patched `shadows.wesl` (`cloud_shade`), `haze.wesl`, `through_air.wesl`, `fog.wesl`, `smoke.wesl`, `water.wesl` (`SPRAY`), etc. — recalculating 3 octaves of 2D value noise (12 hashes + trig/smoothstep) **multiple times per pixel across 6+ passes** instead of sampling a tiny `256×256` `R8Unorm` scrolling cloud-transmittance texture updated once per frame (or even every 4 frames)!
5. **`rain.rs:285-315` & `rain.wesl` — Veil Evaluated on All 6 Neighbour Samples in `join.wesl`:** `join.wesl:234-235` calls `veiled()` for 6 depth taps on EVERY full-res output pixel (3.69M pixels at 1440p, 8.29M at 4K!), costing **0.5–0.9 ms** on M1 Pro alone, plus `rain.rs` creates fresh `UniformBuffer`/`BindGroup` every frame.

---

### Subsystem 2: Lighting, Shadows, Ambient Occlusion & Indoor GI
**Key Files:** `crates/eng-bevy/src/cinema/{mod.rs, corners.wesl, corners_smooth.wesl, roofs.rs}`, `crates/eng-bevy/src/indoors/{mod.rs, volume.wesl, news.rs}`, `crates/eng-bevy/src/water/{mirror.rs, mirror.wesl}`, `crates/eng-light/src/{bvh.rs, lit.rs, rooms.rs}`

**Active Pipeline:**
- Overcast: `OverheadLight::Roofed` disables directional shadow maps, uses `roofs.rs` `256×256` `R16Float` 2D array (up to 4 near ships). Sunlit: 3–4 Bevy CSM shadow maps (`2048×2048`, `ShadowFilteringMethod::Temporal`).
- SSAO: Patched `corners.wesl` (`Occlusion::OverFrames`: 1 slice × 3 samples/side) + `corners_smooth.wesl` at internal render res.
- Indoor GI: `eng-light` CPU raytraced 6-face light grid per room (`0.7 m` spacing) + `0.1 m` room-label 3D grid packed into one `Rgba16Float` 3D texture, sampled in patched `volume.wesl` (`irradiance_volume_light`) called from EVERY `apply_pbr_lighting()`.
- Planar Water Mirror: `water/mirror.rs` renders coarsest-LOD non-skinned meshes within 3,000 m into half-res `Rgba16Float` (`mirror.wesl`).

**Verified Code-Audit Waste:**
1. **`indoors/volume.wesl:117-159` (`irradiance_volume_light`) — CATASTROPHIC PER-PIXEL COST ON ALL SHADED PIXELS:**
   - Executed inside Bevy's `apply_pbr_lighting()` on EVERY pixel of EVERY ship, character, sail, wet film, spray, mirror, and ocean pixel when an indoor enclosure exists!
   - When inside the enclosure AABB (`taken_close_by`, lines 77-115): performs **18 full-res `depth_prepass_texture` raymarch loads (`3×6` steps)** + matrix projection per pixel to prevent wall light-leaking — EVEN FOR OPEN-DECK/OUTSIDE PIXELS whose bounding box overlaps the ship's enclosure AABB (which is an axis-aligned box enclosing the entire ship!), AND calls `spot_at` **TWICE** (`2× 6` trilinear 3D texture fetches = **12 3D texture fetches** + room-label 3D fetch)!
   - Even worse: **`water/mirror.wesl:85` calls `apply_pbr_lighting(pbr)`**, which invokes `volume.wesl` and runs `taken_close_by` against the **MAIN CAMERA's `depth_prepass_texture`** using mirrored-camera world coordinates (both wasted AND geometrically mismatched)!
2. **`eng-light/src/lit.rs:547-564` — MASSIVE 3D TEXTURE VRAM WASTE (60–100+ MB per ship!):**
   - Packs `labels` (`0.1 m` grid, e.g. `300×80×100`) and `light` (`0.7 m` grid, `44×13×16` × `6 faces` × `24 rooms`) into ONE dense `Rgba16Float` 3D texture of size `max(light.x, labels.x) × max(light.y, labels.y) × (1 + labels.z + points.z * rooms)`.
   - Because `labels.y` is ~7× taller than `points.y`, **~85% of all `24 × points.z` light slices are pure zero padding in Y**, AND all 24 rooms allocate full-ship extents even if each cabin is 5% of the ship, AND `labels` stores 4 small integer/ratio values in 8-byte `Rgba16Float` instead of 4-byte `Rgba8Unorm`/`Rg16Uint`! For a 30–40m ship this wastes **60–110 MB of VRAM per enclosure**!
3. **`eng-light/src/lit.rs:216, 280` & `bvh.rs:158` — Full SAH BVH Rebuild on Every Bounce + Inner-Loop Allocations:**
   - `Solver::solve` (`lit.rs:216`) rebuilds `Bvh::new(asked.triangles)` FROM SCRATCH on EVERY call — including pure bounce steps (`changed == Some(&[])`, 8× every time the ship rolls >2°!) where ZERO triangles moved!
   - `bvh.rs:158` (`leaves`) heap-allocates `vec![0u32]` on every call (3× per voxel × hundreds of thousands of voxels!), while `search` uses a stack `[0u32; 64]`.
   - `indoors/mod.rs:334-340` clones/transforms all triangles on the main thread every bounce, and `lit.rs:280` clones the entire `Lit` struct every bounce.
4. **`cinema/corners.wesl:161-167` (SSAO) — Dead Depth-Difference Writes on 60–80% of Pixels + Full-Res Execution:**
   - `calculate_neighboring_depth_differences(pixel_coordinates)` runs **BEFORE** `if !read_later(pixel_coordinates) { return; }`! Every sea and sky pixel executes 2 `textureGather` depth fetches + math + `textureStore(depth_differences)` even though `read_later` guarantees neither this pixel nor any 3×3 neighbor is solid!
   - Also runs at full internal resolution (`1707×960` / `2560×1440`) instead of half-res with bilateral upsample; `corners_smooth.wesl` performs 7 `textureGather`s per solid pixel.
5. **`water/mirror.rs` & `water/mirror.wesl` — Unculled, Unsorted, HSR-Killed Full-PBR Planar Mirror:**
   - **No frustum culling** (`mirror.rs:187-206`): renders every mirrored mesh within 3,000 m, including ships behind the camera or below the water!
   - **Per-draw `BindGroup` allocation every frame** (`mirror.rs:345-350`): allocates a new `water_mirror_texture` bind group per draw call every frame, with NO sorting by pipeline/texture!
   - **Two `discard`s + `cull_mode = None` + FULL `apply_pbr_lighting()`** (`mirror.wesl:58, 65, 85`; `mirror.rs:269`): disables backface culling on closed hulls, kills Early-Z/HSR with unconditional `discard`, and computes full CSM shadows + `cloud_shade` + clustered lights + indoor GI for a blurry wave-distorted reflection!
6. **`models.rs:132-140` (`LessInShadows`) & Bevy Light Clustering:**
   - `LessInShadows { only_where_seen, light_people, no_crumbs }` is ALREADY implemented in `models.rs:520-546` but **OFF by default**!
   - Bevy's clustered-forward light assignment runs every frame even in daylight scenes with zero point/spot lights (`SPEED-IDEAS.md:429`).

---

### Subsystem 3: Ocean, Shore, Breakers, Loose Water (`beads`/`aboard`), Splashes & Wetness
**Key Files:** `crates/eng-bevy/src/water/{mod.rs, water.wesl, view_grid.rs, view_grid.wesl, kept.rs, once.rs, corners.rs, grid.rs, breaker.rs, breaker.wesl, swash.wesl, film.wesl, wet.wesl, splash.wesl, drops.wesl, lamplight.wesl, aboard_surface.rs, aboard_surface.wesl, aboard_film.wesl}`, `crates/eng-bevy/src/water/beads/{drawer.rs, engine.rs, move.wgsl, skin.wgsl, lit.wesl}`

**Active Pipeline:**
- **Open Ocean:** `view_grid.wesl` (7 compute passes: `work_out_nodes` 9×9 bicubic Hermite wave cache → `work_out_hidden` → `work_out_spread` → `work_out_points` → `add_up_slopes` → `work_out_slopes` → `work_out_climbs`) → depth/normal prepass of strip-ordered polar mesh → deferred fullscreen shading pass (`once.rs` `FROM_DEPTH` + optional `FROM_DEPTH_ASHORE`).
- **Shore / Breakers:** Extra 8m×8m fine `Square` meshes within 26 m (`breaker.rs`, up to 90k tris) + transparent beach water pass + `wet.wesl` duplicate beach overlay.
- **Loose Water (`beads`):** 14 GPU passes per frame (`clear_buffer`, `gather`, `move_beads`, `copy_scene #1`, `plates`, `draw_softly`, `tell`, `join`, `even_across`, `even_down`, `shape`, full-res Bevy `lit.wesl`, `copy_scene #2`, `draw_drops`).

**Verified Code-Audit Waste:**
1. **`water/view_grid.rs:44-45, 469-475` — ~185.5 MB Unconditional VRAM Over-Allocation + 288 MB `SeaMeshes` Cache:**
   - Pre-allocates `MOST_POINTS = 1_400_000` (worst-case spyglass) across 4 storage buffers (`points` 44.8 MB + `climbs` 11.2 MB + `motions` 22.4 MB + `sums` 11.2 MB = 89.6 MB) PLUS `nodes` (`24576 × 81 × 6 × 8B` = **95.55 MB**) = **185.5 MB** even for normal wide views using <150k points! Plus `SeaMeshes::CORNERS_KEPT` retains up to **6M vertices × 48B = 288 MB** of unused corner meshes (`water/mod.rs:611`).
2. **`water/view_grid.wesl:476-652` — Non-Coalesced Serial Prefix-Sum & 93.75% SIMD Divergence:**
   - `add_up_slopes` & `work_out_climbs` dispatch `[spokes/16, 1]` with each thread looping serially up to **8,192 rings** at memory stride `grid.rings * 8 B` (up to 64 KB between adjacent SIMD lanes!) — worst-case non-coalesced global memory thrashing!
   - `work_out_points` skips `id.y % stride(ring) != 0u`, killing **15 of 16 threads** (93.75% idle SIMD lanes) on inner rings!
   - `view_grid.rs:601-626` allocates 4 fresh GPU `UniformBuffer`/`StorageBuffer`s (including 32 KB `radii`) + `Vec<u8>` + `BindGroup` EVERY SINGLE FRAME!
3. **`water/water.wesl` — Massive Per-Pixel Redundancy in Deferred Sea & Spray:**
   - **No stencil masking on `FROM_DEPTH` / `FROM_DEPTH_ASHORE` (`once.rs:95-100`, `water.wesl:2776-2785`):** Runs fullscreen fragment pass over 100% of sky/ship/land pixels (twice when shore is visible!) just to load `normal_prepass_texture` and `discard`.
   - **Duplicate lighting & shadow fetches (`water.wesl:3194-3209`):** `apply_pbr_lighting()` evaluates CSM shadows + `cloud_shade` + clustered point lights + indoor GI; THEN `lamp_glints()` re-iterates ALL clustered point lights & re-samples point shadow cubemaps; THEN `far_glitter()` calls `fetch_directional_shadow` a 2nd time!
   - **Per-pixel mip-20 constant fetch (`water.wesl:2193`):** `small_leans()` executes `textureSampleLevel(ripples_3, ripple_sampler, at, 20.0).z` per glint pixel just to read a **frame-constant scalar** (1×1 top mip average)!
   - **Heavy texture pressure:** Up to 4 `tile()` + `finest()` + `streaks` + 3× `lace` in `foam()` + 3× `small_leans` = **12 anisotropic/trilinear texture fetches + 6+ procedural `noise()` hashes** per sea pixel, even at grazing distance where haze hides detail (`SPEED-IDEAS.md`: sea color is 11.8 ms in `target_storm`, 6 ms in `breeze_from_above`).
   - **Spray vertex & fragment waste (`water.wesl:3541-3810`):** Vertex shader runs 6-iteration wave/shore search + `crests_run()` + `lip()` + `raise()` **4 times per quad corner** across up to 8,704 cards; fragment shader fetches `clusters` BEFORE `check_ships` discard, BEFORE `shade_curl` (which ignores it!), and BEFORE `sheet` overwrites it, and runs full `apply_pbr_lighting` + 3× `cloud_shade` on every overlapping spray quad!
   - **CPU `SeaTerms` (~18 KB) cloned 4–5× per frame** into `WaterMaterial`, `SprayMaterial`, `whole[0..1]`, `Skin` (`water/mod.rs:1053, 1094, 1124`; `beads/engine.rs:450`).
4. **`water/beads/` (Loose Water on Deck — 9.6 ms CPU on large ships, +4–5 ms GPU in `breeze`):**
   - **Separate `queue.submit()` per simulation substep** (`beads/engine.rs:578-595`) + 6 heap allocations & buffer uploads per step!
   - **Double full-res HDR `copy_scene` pass** per frame (`beads/engine.rs:640` AND `668`)!
   - **600,000 global `atomicAdd`s** in `gather` (`move.wgsl:150-154`) into a 64³ wrapping hash grid with severe contention in puddles, followed by up to 13 3D texture fetches + 8 atomic loads per bead in `move_beads`!
   - **14 separate passes** including full-res `lit.wesl` writing `@builtin(frag_depth)` (killing Early-Z/HSR), 12 half-res loads (`joined`), 5 `prepass_depth` loads, 2× `foam`, 6× `tile`, sail ray loop, full `apply_pbr_lighting` (with indoor GI!), 2× `sky_light`, and `through_air`!
   - **`draw_drops` (`drawer.rs:796`) draws all 75,000 beads (300k verts)** even for beads with `drop == 0.0` (skin beads) or offscreen/occluded!
   - **`tell` (`skin.wgsl:46-55`)** executes **81 texture fetches per tile** (`9×9` loop) instead of a 2-pass / mipmap reduction.
5. **`water/film.wesl`, `wet.wesl`, `aboard_film.wesl`, `aboard_surface.wesl` (Duplicate Overlay Meshes):**
   - `film.wesl` and `wet.wesl` rasterize the ENTIRE ship hull / entire terrain mesh as transparent overlays only to `discard` ~80% of fragments, unconditionally evaluate high-freq `noise()` even when `smoothstep(pixel) == 1.0` (`film.wesl:57-58, 72-73`; `wet.wesl:80-81, 95` duplicates `noise_at(place, 16.0)`!), loop up to `wet.waves` × 36 hashes in `wet.wesl:43-57`, and run full `apply_pbr_lighting` + `through_air` on top of already-shaded opaque pixels!
   - `aboard_surface.wesl:167-169` returns `vec4(0.0)` instead of `discard` on dry deck pixels while `depth_write_enabled = Some(true)` (`aboard_surface.rs:142`)!

---

### Subsystem 4: Smoke, Fire, Flashes & Volumetric Particulates
**Key Files:** `crates/eng-bevy/src/smoke/{mod.rs, draw.rs, smoke.wesl, flashes.rs, flashes.wesl}`

**Verified Code-Audit Waste:**
1. **`smoke.wesl:147-221` (`card` vertex shader — 25 vertices/puff):**
   - Computes **4 `sky_light` cubemap fetches** (`above`, `below`, `sunward`, `leeward`) PER VERTEX (100 cubemap fetches/puff!) even though `sky`, `sky_up`, `sky_level` are **100% frame-constant across all puffs**!
   - Computes `cloud_light` × 2 + `horizon` cubemap fetch + `sunlit` **25 times per puff** even though they depend only on `puff.place` and are `@interpolate(flat)`!
   - Loops over up to 16 flashes × `smoke_between` (all clouds + up to 40 own puffs = ~50 `exp()` calls) = **up to 20,000 `exp()` calls per puff** during broadsides!
   - No frustum culling in `smoke/mod.rs:305-327` (puffs behind the camera still generate `Puff`s, sort, and run 25 vertex invocations).
2. **`smoke.wesl:257-290` (`puff` fragment shader) & `join` (`294-313`):**
   - Fetches **4 `textureSampleGrad`s** (`ahead`/`behind` × 2 frames) BEFORE checking depth occlusion (`shown == 0.0`), and never `discard`s when `shown == 0.0` or `cover < 0.004` — burning full 6-sided lighting + `Rgba16Float` blend bandwidth on occluded/empty quad corners!
   - `smoke_join` runs over **100% of full-res pixels** (5 depth loads + 4 color loads = 9 loads/pixel) even when smoke occupies 2% of the viewport (no screen-space bounding rect or wet-tile mask)!
   - `smoke/draw.rs:418-440` creates 2 new `BindGroup`s every frame.
3. **`smoke/draw.rs:90-145` — 55.9 MB Uncompressed VRAM + Main-Thread Load Hitch:**
   - Decodes `ahead.webp` + `behind.webp` into two `256×256×80` `Rgba8Unorm` 2D arrays with CPU-generated mipmaps (`55.9 MB` uncompressed VRAM) synchronously on the main thread inside `Update` on the first frame smoke appears!

---

### Subsystem 5: Surfaces, Materials, Geometry, Ships, Rigging & Visibility
**Key Files:** `crates/eng-bevy/src/surface/{mod.rs, surface.wesl, vertex.wesl, depth.wesl, thin.wesl, noise.rs, wet.rs, soaked.rs}`, `crates/eng-bevy/src/{models.rs, draws.rs, marks.rs, walls.rs, reuse.rs}`

**Verified Code-Audit Waste:**
1. **`surface/surface.wesl` (Runs on EVERY opaque ship, terrain, sail & prop pixel — 1.2–3.6 ms GPU):**
   - **7–12 3D texture fetches (`rough_noise` / `noise`) per pixel**, many unguarded:
     - `sound = rough_noise(...)` (line 357) runs even when `terms.wear == 0.0`!
     - `run = rough_noise(...)` (line 381) runs even when `terms.grime == 0.0 && terms.patina == 0.0`!
     - **`folds(at, pixel)` on sails (lines 220-225, 501, 506):** Called **4 times** (central + 3 FD offsets × 3 `noise()` fetches = **12 3D texture fetches per sail pixel**) with **NO early-out when `pixel >= 0.4`**, executing 12 dead 3D fetches on every far sail pixel just to multiply by `0.0`!
     - **Terrain `untile` (lines 249-270):** Calls `pbr_input_from_standard_material` **TWICE** (8 anisotropic 2D fetches!) unconditionally on 100% of terrain pixels even though `smoothstep(0.3, 0.7, ...)` gives `share ∈ {0, 1}` on **~60% of the terrain** (only 1 sample needed outside the blend zone!), PLUS 4 more `rough_noise` fetches (lines 339-345) → **20 texture fetches/pixel**!
   - **Local position `at` reconstructed in fragment shader** (lines 237-243) via `get_world_from_local` + 3 dot products + 3 divisions instead of interpolating from `vertex.wesl`!
   - **Redundant overhead PBR evaluation (`surface.wesl:542-547`):** Evaluates `apply_pbr_lighting(pbr)` AND THEN evaluates `roofed()` (up to 16 loads) + recomputes `from_above(pbr)` (`F_AB` + full `directional_light`) just to subtract it back out!
   - **Uniform-driven runtime branching** (`terms.untile`, `terms.patina`, `terms.grain`, `diffuse_transmission`) in one monolithic uber-shader increases register pressure across ALL materials (hurting Apple7 occupancy even for simple dry opaque wood).
2. **`surface/wet.rs:278-324` — Per-Frame 9.6 KB `ShaderBuffer` Asset Replacement:**
   - `Sent = [Vec4; 600]` (`9.6 KB`). When raining, `since = time % 3600` changes every frame, triggering `*old = buffer(now)` — allocating a new `Vec` and replacing the `Assets<ShaderBuffer>` asset EVERY FRAME (causing Bevy GPU buffer re-extraction/upload) just to pass `time` (already in `globals.time`)! Similarly rebuilds the 1,024-cell `cells()` grid every frame whenever ships move with any `MakeWet` spots.
3. **`models.rs:441-482` (`choose_levels`) — Per-Model Heap Allocation & Transform Recompute:**
   - Allocates a heap `Vec<f32>` (`limits`) and calls `places.compute_global_transform(entity)` for EVERY `Model` entity (hundreds to 3,200+) every single frame!
4. **`marks.rs:63-80` — Brute-Force Main-Thread Ray-Triangle Scan + Unbatched Entities:**
   - On every cannon hit, linearly scans ALL finest-LOD mesh triangles (50k–200k tris) on the main thread (ignoring the BVH already built in `walls.rs`!) and spawns an individual unbatched `HitMark` entity/draw call per hole.
5. **Render-Thread Prepare Bottleneck with Unique Ship Materials (`SPEED-IDEAS.md:634-638`):**
   - 4 unique 57m ships spend **12 ms on the render thread** preparing hundreds of separate `SurfaceMaterial` instances (not bindless/material-arrayed, no static mesh merging per material, no far-ship impostors).
6. **`walls.rs:273-376` (`Reach::new`) — Heavy Startup Raycast Bake:**
   - Traces ~`1,024 + 1,536×8 + 1,536×8 + ~48×open + 128×open ≈ 35,000–60,000` rays per 0.5 m cell × 2,281 cells (27 s on 2 threads), uncached on disk (recomputed from scratch on every launch!).

---

### Subsystem 6: Characters, Faces, Hair, Strands & Massive Crowds
**Key Files:** `crates/eng-bevy/src/character/{mod.rs, person.rs, moves.rs, surface.rs, aside.rs, gaze.rs, looks.rs, mips.rs, common.wesl, skin.wesl, eye.wesl, cloth.wesl, hair.wesl, hair_depth.wesl, strand.wesl, strand_depth.wesl, shine.wesl, strands.wesl, small.wesl}`, `crates/eng-bevy/src/skins.rs`

**Verified Code-Audit Waste:**
1. **`character/skin.wesl:81-96` — 3× FULL SHADOW SAMPLING PER SKIN PIXEL!**
   - `apply_pbr_lighting(p)` samples directional + all clustered point/spot shadows; THEN lines 88 & 89 call `sun()` **TWICE MORE** (`plain` + `beside` 3mm offset), AND lines 92 & 93 call `lamp()` **TWICE MORE** per clustered light! That is **3× `fetch_directional_shadow` + 3× `cloud_shade` + 3× every point/spot shadow cubemap** on EVERY skin pixel — with NO distance fadeout for `sunk()` SSS (global `CharacterDetail::High` applies to all skin LODs)!
2. **`character/hair.wesl:43-52` & `strand.wesl:84-90` (`shine.wesl`) — 2× Full Shadow & Cluster Loops on Overdrawn Hair!**
   - `apply_pbr_lighting(p)` evaluates all lights + shadows + indoor GI; THEN `shine()` loops over ALL suns and ALL clustered point/spot lights a 2nd time re-fetching every shadow map! On alpha-blended `strand.wesl` (5–20× overdraw in close-ups), every overdrawn hair pixel runs full PBR + indoor GI + 2× all shadows!
3. **3,200-Man Main-Thread & Render-Thread Wall (`SPEED-IDEAS.md:478-482, 591-675`):**
   - Even with `aside.rs`, `walls.rs`, `moves.rs` throttling, and `skins.rs`, **525 visible crew still burn ~15–20 ms main thread** (60 ECS joint entities × 525 = 31,500 transform/animation entities + `extract_skins` serial sync!).
   - **No VAT / GPU Pose-Palette Instancing for mid/far crew (`height < 0.08`):** Distant crew sharing 2 clips (`stand`, `walk`) still maintain full 60-bone ECS skeletons, individual `AnimationPlayer`s, and un-instanced `SkinnedMesh` draws!
4. **`character/moves.rs:91-92` — `AnimationGraph` Asset Leak & Per-Man Duplication:**
   - Every character creates a brand-new `AnimationGraph` asset on every clip switch (`stand` ↔ `walk`) and NEVER frees old graphs from `Assets<AnimationGraph>`, instead of sharing 2 cached `Handle<AnimationGraph>`s across all 3,200 crew!
5. **`character/person.rs:31-41` & `gaze.rs:91-112` — Per-Frame Allocations & 3× Redundant Gaze Eval:**
   - `person.rs` rebuilds 2 `HashMap`s and allocates a heap `String` per character (`Moves::new(...)`) EVERY frame; `gaze.rs` rebuilds `EntityHashSet` every frame and recomputes `glance()` + `blink()` **3 times per character** (`eye_l`, `eye_r`, `LidsOf`).
6. **`models.rs:200-202` (`Model::load_person`) — Permanent CPU RAM Duplicate of All Character Textures:**
   - Uses `RenderAssetUsages::default()` (`MAIN_WORLD | RENDER_WORLD`) just so `mips::add` can run once on load — leaving full CPU copies of all 2K/4K character albedo/normal/roughness textures + generated mips permanently in RAM! (Should drop `MAIN_WORLD` after `mips::add` or pre-bake mips in cooker!)

---

### Subsystem 7: Post-Processing, Temporal Upscaling (`join`), Wet Mirrors (`gleam`), Bloom & Presentation
**Key Files:** `crates/eng-bevy/src/cinema/{join.rs, join.wesl, gleam.rs, gleam.wesl, finish.rs, finish.wesl, last.rs, tones.wesl, most_dots.rs, flats.rs}`

**Verified Code-Audit Waste:**
1. **`cinema/join.wesl` (3.5–5.5 ms at 1440p/3456p — Largest Fixed Full-Screen Cost):**
   - Runs at full output res (`3.69M–8.29M` pixels), writing **3 MRT targets (`20 bytes/pixel` = 74 MB/frame @ 1440p, 166 MB @ 4K!)**: `picture` (`Rgba16Float`), `history` (`Rgba16Float`), `nearest` (`Rg16Float`). Even when tonemapped (`TONES`), `picture` stays 8-byte `Rgba16Float` instead of 4-byte `Rgb10a2Unorm`!
   - Executes **5-tap Catmull-Rom bicubic `before()`** (`20` `Rgba16Float` texels) unconditionally even on static pixels (`speed < 0.01`) or smooth sky pixels (`nearest == 0.0`) where a single tap suffices!
   - Every 2×2 output block reads overlapping 3×3 small-res `picture`/`depths` texels from global memory (no compute-LDS tile sharing!).
   - `join.rs:504-536` allocates a fresh `UniformBuffer` + 2 `BindGroup`s every frame!
2. **`cinema/last.rs` — 16 Separate Render Passes for Bloom + `LastSteps::ToScreen` Shelved:**
   - Default `LastSteps::Apart` runs 4 separate full-res HDR passes (Bloom + Tonemap + Finish + Upscale copy).
   - Even with `LastSteps::InJoin`/`ToScreen`, `spread()` (`last.rs:383-432`) spawns **16 separate `RenderPass`es**, **16 fresh `BindGroup`s**, and a fresh `UniformBuffer` EVERY frame (instead of a 2-dispatch AMD SPD / compute shared-memory bloom pyramid!), and `bind_tones` allocates another `UniformBuffer` + `BindGroup` every frame!
3. **`cinema/gleam.rs` & `gleam.wesl` (1.4–2.1 ms GPU when wet):**
   - Fullscreen `post_process_write()` copies 100% of dry/sky/sea `Rgba16Float` pixels (`16 B/pixel`) untouched!
   - Reconstructs floor normals via **5 depth fetches + 5 matrix unprojections** (`gleam.wesl:44-62, 188-193`) even though `NormalPrepass` already has exact normals!
   - Linear/exponential raymarch (`hit()`, lines 85-119) takes up to **28 + 5 = 33 random full-res depth reads per ray** (up to 100 depth reads/pixel at `WAYS=3`) with NO Hi-Z min-depth pyramid acceleration and runs at full internal res instead of half-res wet-tile SSR!
4. **`cinema/finish.wesl` — Separate Full-Res Pass After `join`:**
   - Reads 5 `Rgba16Float` neighbors (CAS sharpen) + vignette + film grain on every output pixel in its own full-res pass; cannot fuse into fragment `join` because of the 4-neighbor read, **BUT CAN fuse directly into a 16×16 compute `join+tones+finish` pass using 1-pixel LDS halo!**

---

### Subsystem 8: Physics, Buoyancy, Fluid Simulation (`eng-ocean`, `eng-physics`, `eng-sim`)
**Key Files:** `crates/eng-ocean/src/{buoyancy.rs, gerstner.rs, many.rs, chop.rs, pieces.rs, pieces/press.rs}`, `crates/eng-physics/src/{character.rs, rest.rs, world.rs}`, `crates/eng-sim/src/{sim.rs, loose.rs, splash.rs}`, `crates/eng-bevy/src/ahead.rs`

**Verified Code-Audit Waste:**
1. **`eng-ocean/src/buoyancy.rs:27-49` — 3× Full Gerstner Newton Inversions Per Column:**
   - Every hull column calls `water.sample(bottom)` (Newton loop over 100+ waves), `water.sample(top)` (2nd independent Newton loop only ~0.5 m away horizontally!), AND `water.below(point)` (3rd Newton loop + 100-wave `exp()` decay sum!).
   - Also acquires `chop.last.read()` `RwLock` + `Arc::clone` on EVERY `sample()` and `below()` call (`gerstner.rs:217, 264`).
   - Far ships still evaluate full column grids (100–300+ columns) at 60 Hz instead of coarser multi-resolution hull quadrature / frequency-split swell integration (`SPEED-IDEAS.md:408`).
2. **`eng-ocean/src/pieces/press.rs:167-220` — Single-Threaded 30+15 Round SOR Without Convergence Check or Multigrid:**
   - `Tank::solve()` runs 30 fixed SOR iterations + 15 fixed `room_rounds` iterations sequentially on 1 CPU core even though `gather()` ALREADY partitioned `rows` into Red-Black `[BLACK, 0]` sets for parallel execution! No residual early-exit when water is nearly calm; no geometric multigrid coarse-level preconditioning (which converges 5–10× faster on deep flooded compartments).
3. **`eng-physics/src/character.rs` & `rest.rs` — Single-Threaded Walking Crew & Per-Step `Around` Rebuilds:**
   - Active walking crew (~0.035 ms each → 11+ ms for 320 walkers at 3,200 crew) run sequentially on 1 core (`SPEED-IDEAS.md:584`), because `CharacterVirtual::extended_update` runs one by one.
   - `rest.rs:125-199` (`look_around`) rebuilds `Around` (`HashMap` of `2 m` squares + `HashSet` ignore lists) from scratch EVERY physics step even when loose props haven't moved!
   - No hierarchical crew simulation tiers (full Jolt body near players → deck-local kinematic/continuum flow mid-range → statistical gun-crew state machines far away, obeying ADR-010!).
4. **`eng-sim/src/sim.rs` & `ahead.rs`:**
   - `sim.rs:341` linearly scans ALL `scenario.events` every single tick (60 Hz) instead of maintaining a sorted cursor!
   - `ahead.rs:57` clones the entire `Frame` (with `Vec<Named<Pose>>` for 3,200 characters + `String` names!) on EVERY 60 Hz step! (3,200 heap `String` clones × 60/s = **192,000 `String` allocations/sec** just to pass `Frame` across the channel!)

---

### Subsystem 9: Audio Mixing, Spatialization & Acoustic Occlusion (`eng-audio`)
**Key Files:** `crates/eng-audio/src/{player.rs, mixer.rs, space.rs, synth.rs, weather.rs, limiter.rs}`

**Verified Code-Audit Waste:**
1. **`eng-audio/src/player.rs:210-215` — Up to 9 Jolt Raycasts Fired BEFORE Distance/Silence/Voice-Stealing Culling:**
   - Calls `space.blocked()` (1 direct + 8 diffraction Jolt raycasts + heap `concat()` allocation in `space.rs:54`!) BEFORE checking if the unoccluded sound is already `< SILENCE` (`-72 dB`) or quieter than the lowest-weight active voice! During dense broadsides/splinters, 80–95% of events are immediately dropped after wasting up to 9 physics raycasts each!
2. **`eng-audio/src/player.rs:157` — Per-Voice 60 Hz Raycasting Without Dirty/Motion Tracking or Psychoacoustic Masking:**
   - Fires up to 9 raycasts per active voice EVERY 60 Hz tick even when neither source nor listener moved, or when a loud cannon blast (+30 dB) completely masks quiet footsteps/creaks (Bark-band / simultaneous & post-masking)!
3. **`eng-audio/src/mixer.rs:117-149` — Scalar `f64` Catmull-Rom + Per-Sample Division at 48 kHz:**
   - Evaluates 4-point cubic interpolation in `f64` with per-sample bounds checks (`Option<usize>`) AND per-sample scalar division `/ self.left` inside the 48 kHz audio hot loop, instead of SIMD `f32` block-linear ramp increments (`delta = (goal - cur) / block_len`) + fast fixed-step or 1:1 non-resampling fast path!

---

### Subsystem 10: Assets, Memory, Frame-Loop Plumbing & Apple Silicon TBDR Architecture
**Key Files:** `crates/eng-bevy/src/{scene.rs, models.rs, water/mod.rs, water/view_grid.rs, smoke/draw.rs, cinema/join.rs, cinema/last.rs, cinema/gleam.rs, cinema/fog.rs, cinema/beams.rs, indoors/mod.rs}`, `crates/eng-assets/src/lib.rs`

**Verified Systemic Waste Across the Whole Engine:**
1. **ZERO `f16` (`enable f16`) Usage Across All 40+ `.wesl`/`.wgsl` Shaders:**
   - Apple7 (M1 Pro) executes FP16 ALU at **2× rate** AND cuts fragment register pressure in half — directly boosting occupancy in register-heavy shaders (`water.wesl`, `surface.wesl`, `join.wesl`, `beads/lit.wesl`, `haze.wesl`, `fog.wesl`) where Apple7 currently spills/throttles!
2. **Per-Frame GPU Buffer & `BindGroup` Allocation Storm Across 10+ Custom Render Passes:**
   - Verified every-frame `UniformBuffer::from(...).write_buffer()` and/or `device.create_bind_group()` inside render loops in: `water/view_grid.rs:604-626`, `water/mirror.rs:345-364`, `smoke/draw.rs:418-440`, `cinema/join.rs:504-536`, `cinema/last.rs:365-378, 394-404` (17×/frame!), `cinema/fog.rs:144-166`, `cinema/beams.rs:212-238`, `cinema/gleam.rs:208-220`, `cinema/finish.rs:163-167`, `cinema/haze.rs`, `cinema/rain.rs`. Allocating ~35–50 ephemeral GPU buffers/bind groups every single frame drives Metal command-encoding CPU overhead!
3. **~550+ MB of Avoidable VRAM & RAM Footprint:**
   - `ViewGrid` spyglass worst-case static allocation: **185.5 MB** (mostly empty in wide views)
   - `SeaMeshes::CORNERS_KEPT`: up to **288 MB** of cached unused corner meshes
   - `eng-light` 3D GI texture Y-padding (`labels.y` vs `points.y`): **60–110 MB** per ship
   - `smoke` uncompressed `Rgba8Unorm` 2D arrays (`ahead`+`behind`): **55.9 MB**
   - `Model::load_person` keeping `MAIN_WORLD` CPU texture copies forever: **~50–150 MB RAM**
   - `battle_four_ships` with 4 unique ships: **454 MB** surface textures (2 GB total GPU memory) — no texture streaming, no shared trim/detail material arrays, no ASTC 6×6/8×8 for smooth maps (roughness/AO/smoke/noise currently 1 B/px ASTC 4×4 or 4 B/px RGBA8).
4. **CPU Per-Frame `String`-Keyed `HashMap` Rebuilds (`scene.rs:351-352`, `character/person.rs:31-33`, `water/mod.rs:1183, 1204`):**
   - `place_things()` rebuilds two `HashMap<&String, Pose>` every frame; `person.rs` rebuilds two more; `water/mod.rs` does `O(N)` linear `.find(|o| o.name == *name)` over `frame.0.objects` per ship/hull/floating object; `ahead.rs` clones 3,200 `String`s 60×/sec — when `Scenario` object/character indices are **fixed at load time** (integer index `usize` = `O(1)` slice indexing, zero hashing, zero `String` cloning!).
5. **TBDR Bandwidth & `StoreOp::Store` Waste:**
   - Unnecessary `StoreOp::Store` on depth attachments after last reader; full-screen `post_process_write()` copy passes (`gleam`, `haze`, `finish`) rewriting 60–90% untouched pixels (`Rgba16Float` = 16 B/px round-trip).
   - No `OcclusionCulling` (Hi-Z GPU occlusion culling) enabled on cameras for below-deck props/interiors/ships behind islands or smoke!

---

## 5. Summary of High-Leverage Attack Surfaces for the 10 Domain Subagents

| Domain Batch | Primary Bottleneck Targets (M1 Pro / RTX 4090 / RAM / Scale) |
|---|---|
| **D1: Sky/Atmosphere/Weather** | `fog.wesl` 921k froxels, `clouds.wesl` redundant noise, `haze.wesl` full-screen copy + `moving_sky`, `beams.wesl` 16-step CSM march, `rain.wesl` in `join`. |
| **D2: Lighting/Shadows/AO/GI** | `volume.wesl` 18-tap depth march on EVERY pixel, `eng-light` 60-110 MB VRAM padding & BVH rebuild every bounce, `mirror.wesl` full PBR+unculled, `corners.wesl` dead depth-diff writes + half-res GTAO, `LessInShadows` + CSM caching. |
| **D3: Ocean/Shore/Waves/Foam** | `view_grid.wesl` non-coalesced prefix-sum & 15/16 lane divergence, 185 MB + 288 MB VRAM, `water.wesl` 12 texture fetches + duplicate shadows/point-lights + unmasked fullscreen pass + `target_storm` 11.8 ms shore shading. |
| **D4: Loose Water/Beads/Splashes/Wetness** | `beads` 14 passes & double `copy_scene`, 600k global atomics, `lit.wesl` frag_depth+PBR+GI, `draw_drops` 75k unculled, `film.wesl`/`wet.wesl` duplicate overlay meshes, `spray` 4× vertex search + PBR overdraw. |
| **D5: Smoke/Fire/Volumetrics** | `smoke.wesl` 25× redundant per-vertex sky/haze/flash math, 4 fetches before occlusion test, full-res `smoke_join`, 55.9 MB uncompressed arrays + load hitch, thick-smoke occlusion culling. |
| **D6: Surfaces/Geometry/Ships/Rigging** | `surface.wesl` 7–20 fetches/pixel + dead `folds()` + double `untile` + monolithic register pressure, `wet.rs` 9.6 KB/frame re-upload, `marks.rs` brute-force scan, 12 ms render-thread prepare, static batching & impostors. |
| **D7: Characters/Faces/Hair/Crowds** | `skin.wesl` 3× shadows, `hair`/`strand` 2× shadows + overdraw, 3,200-man 27 ms CPU wall → VAT/pose-palette instancing, `moves.rs` graph leak, `person.rs`/`gaze.rs` churn, `load_person` RAM duplicate. |
| **D8: Post/AA/Upscaling/TBDR/Apple Silicon** | `join.wesl` 20 B/px MRT + 5-tap bicubic on static/sky + LDS compute fusion with `finish.wesl`, 16-pass bloom → 2-pass compute SPD, `gleam.wesl` full-screen copy + normal rebuild + Hi-Z SSR, global `f16` & bind-group caching. |
| **D9: Physics/Buoyancy/Fluids/Sim** | `buoyancy.rs` 3× Gerstner inversions + multi-res far hulls, `pieces/press.rs` parallel red-black + multigrid + early exit, parallel `CharacterVirtual` + hierarchical crew tiers (ADR-010), zero-alloc `Frame` indexing. |
| **D10: Audio/Assets/Memory/Cross-Cutting** | `eng-audio` pre-raycast culling + psychoacoustic masking + SIMD `f32` mixer, 550+ MB VRAM/RAM reclamation, ASTC 6×6/8×8 & streaming, GPU Hi-Z occlusion culling, `String`→index ECS plumbing. |
