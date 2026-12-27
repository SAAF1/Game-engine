# Round 10: Breaking the Fixed-Cost Floor on Apple M1 Pro

**Measured baseline (`4 ships, 400 men, 2560×1440`, Overcast):** `33.91 ms` frame / `32.26 ms` GPU (`shadow 3.81 | depth 5.68 | ssao+mirror 0.24 | main 15.66 | post 6.97`) `[read: mac/speed-results:3-what-is-left/part-2.txt]`. Cutting pixels **4×** (`1280×720`) drops GPU only `32.19 → 24.22 ms` (`shadow 4.92 | depth 5.14 | ssao 0.02 | main 11.68 | post 2.26`) `[read: part-3.txt]`—a **`~21.6 ms` resolution-invariant floor** (`0.75×` pixel drop saves only `7.97 ms`). Target: `16.7 ms` frame (`~14 ms` GPU) `[read: SPEED-BRAINSTORM.md]`.

---

## 1. Why 25% of Pixels Still Takes 24.2–24.8 of 32.2 ms (and How to Kill It)

Across `2560×1440 → 1280×720` (`part-3.txt` `[read]`), `post` scales (`6.98 → 2.26 ms`), while **`shadow + depth` (`9.45 → 10.06 ms`) is 100% invariant** and **`main` (`15.33 → 11.68 ms`) is `~10.5 ms` invariant**.

**What on Apple7 (M1 Pro) TBDR + Bevy 0.20.1 ignores pixel count (biggest lever first):**
1. **Duplicate vertex/tiler passes fighting hardware HSR.** Apple7 TBDR runs a full **Tiling phase** (vertex + clip + bin to Tiled Vertex Buffer, TVB) per render pass—scaling with **triangles/varyings, not pixels** `[read: Apple WWDC20; metalwatch-vi.github.io/playbook/guides/tbdr-pass-fusion/]`. We transform and bin opaque meshes in **`early_prepass`** (`5.59–5.68 ms`, including `2.0 ms` sea depth `[read: 1-open-sea/part-1.txt]`), copy depth (`bevy_core_pipeline-0.20.1/src/prepass/node.rs:235` `[read]`), re-bin everything in **`main_opaque_pass_3d`**, bin `145,208` unculled ship tris / `80` draws in **`water_mirror`** (`part-2.log.txt`, `water/mirror.rs:382` `[read]`), and bin **3 shadow cascades**. Apple7 **HSR** already kills opaque overdraw in one pass; a full Z-prepass doubles tiler load and risks **TVB overflow / Partial Renders** `[read: metalwatch-vi]`. Meanwhile `view_grid` runs 6 compute dispatches over up to `1.4M` points (`view_grid.rs:32,489-504` `[read]`; `1.9 ms` measured `[read: 1-open-sea/part-1.txt]`), and `gputime.rs:157-166` `[read]` omits SSAO/mirror textures at `mark::<3>`, so Metal overlaps SSAO (3 compute passes, `ssao/mod.rs:221-266` `[read]`) and `water_mirror` into `main`.
2. **Compute/render serialization & per-view GPU-preprocess churn.** Bevy 0.20.1 interleaves compute passes (`allocate_uniforms`, `unpack_bins`, `early_gpu_preprocess`, `*_build_indirect_parameters` per view and cascade: `gpu_preprocess.rs:540-579`, `light.rs:2995` `[read]`) and rebuilds preprocess bind groups every frame across `views × phases × batch sets` (`bevyengine/bevy#26257` `[read]`, where `NoIndirectDrawing` cut `-0.64 ms` p50 render-thread CPU on 10 views `[read]`). This fixed pass/tiler scaffold explains why `1 ship ≈ 4 ships` (`34.96` vs `33.72 ms`) and `1 → 400 men` adds only `4.2 ms` (`part-3.txt` `[read]`).

**How others eliminate it:** Single forward pass using Apple HSR (emit `color + motion + depth` via MRT—Apple7 allows 8 color targets `[read: metalwatch-vi]`), drop `early_prepass` + storm `water_mirror`, kill shadow passes (Q2), fuse post (Q3), clamp `view_grid` to haze visibility (`8 km` in `sea.look.ron` vs `EDGE = 40_000.0` in `view_grid.rs:37` `[read]`), and test `NoIndirectDrawing`.

- **What must be true:** Most of `main`'s `~10.5 ms` fixed part + `depth`'s `5.14 ms` is vertex/tiler/pass overhead, and Apple HSR keeps single-pass opaque overdraw low.
- **1-hour kill test:** At `1280×720` (`4 ships, 400 men`), time: (1) `NoIndirectDrawing` on 3D camera; (2) remove `DepthPrepass`/`NormalPrepass`/`MotionVectorPrepass` + SSAO + `join` (raw 1-pass forward at 720p); (3) 1-triangle stub sea + ship keeping all passes. If (2) drops GPU sharply while (3) stays high, pass/barrier tax dominates; if (3) drops sharply, vertex/tiler dominates.

---

## 2. Why Empty Shadow Maps Cost ~5 ms (and Whether Ships Need Maps at All)

| Mode (`3-what-is-left/part-1.txt` 2 ships & `part-2.txt` 4 ships `[read]`) | Frame | GPU | `shadow+depth` | `main` |
|---|---|---|---|---|
| `everything` (2 ships) | 26.99 | 27.14 | `4.33 + 3.45 = 7.78` | **12.65** |
| `nothing in any map` (`without_maps=7`) | 26.89 (`-0.10` med) | 26.18 | `7.14 + 0.22 = 7.36` | **11.63** |
| `one shadow sample` (`Hardware2x2`) | 26.43 (`-0.71` med) | 27.28 | `4.30 + 3.17 = 7.47` | **12.85** |
| `without shadows` (2 ships) | 23.58 (`-5.02` med) | 24.90 (`-3.82` med) | `1.11 + 6.01 = 7.12` | **9.78** |
| `everything → without shadows` (4 ships) | `33.91 → 28.42` (`-4.99`) | `32.26 → 28.74` (`-3.62`) | `9.49 → 8.67` | **15.66 → 12.67** |

**It is TWO costs that `WithoutMaps(7)` leaves untouched:**
1. **`main` drops `2.87–2.99 ms` ONLY when `shadow_maps_enabled = false` `[read]`.** Even when `models.rs:429` clears `meshes.entities`, `view_shadow_pass` (`bevy_pbr-0.20.1/src/render/light.rs:3050` `[read]`) **still opens 3–4 Metal passes** with `LoadOp::Clear(0.0)` + `StoreOp::Store` to the `2048×2048×3` `Depth32Float` array (`50.3 MB`—VRAM drops `986 → 937 MB`, `-49 MB`, in `part-1.txt` `[read]`). Every opaque shader (`pbr_functions.wesl:602`, `character/common.wesl:55`, `water.wesl:1830`, `water_mirror` `[read]`) binds and reads `directional_shadow_textures`, forcing a Metal **Fragment→Fragment hazard barrier** after the 50 MB depth store plus a cold L2/DRAM fetch (8→1 taps barely moved `main` because taps 2–8 hit L1 `[guess]`). Flipping `DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT = 0` lets every SIMDgroup uniformly skip `get_cascade_index`, `clip_from_world`, bias, the 20% overlap double-fetch (`shadows.wesl:243-256` `[read]`), and `skin.wesl:73`'s **second** `sun()` shadow call `[read]`. *(Caveat: if a crewman is `<3.0 m`, `models.rs:427` sets `others = 1` and `without_maps = 7` leaves cascade 0 un-cleared `[read]`!)*
2. **Extra `1.1–1.4 ms` frame-over-GPU bubble (`-5.0 ms` frame vs `-3.6–3.8 ms` GPU `[read]`):** With `WithoutMaps(7)`, CPU/render-thread STILL runs `build_directional_light_cascades` on **all** cameras including `Camera2d` (`bevy_light-0.20.1/src/cascade.rs:198` lacks `With<Camera3d>` `[read]`), `check_light_mesh_visibility` *before* `pick_levels` clears entities (`models.rs:205` `[read]`), `prepare_lights` spawning 3–4 cascade views (`light.rs:1950-2040` `[read]`), and `per_view_shadow_pass` running `run_build_indirect_parameters` (`light.rs:2995` `[read]`, `#26257` `[read]`) + 3–4 Metal encoders (`render_thread` drops `30.50 → 25.52 ms` in `part-2.txt` `[read]`).

**Can rigid ships do without shadow maps? YES.** Bake once at build time a **ship-local 3D SDF volume** (`128×64×128` `R8Unorm` = `1 MB`/ship class, shared by all ships of that class `[guess]`): 4–6 sphere-trace steps along `sun_local = ship_rot⁻¹ · sun` give soft self-shadows at any 360° yaw/pitch/roll/sun angle, **ship-on-sea** shadows (`water.wesl` already loops over hulls `[read]`), **ship-on-crew** shadows, and baked sky-AO—with **0 shadow passes** `[guess]`. Handle crew feet/ropes via 6-step **screen-space contact shadows** (`pbr_functions.wesl:607` `[read]`) and M5 broken planks by stamping a zero-box / plank bitmask `[guess]`.

- **What must be true:** The `2.87–2.99 ms` `main` drop comes from shadow reads/barrier/cascade math, and `1 MB` SDF (~0.3 m/voxel) + contact shadows hold up in motion.
- **1-hour kill test:** On `battle_rock` (`shadow_maps_enabled = true`, `WithoutMaps(7)`): **(A)** set `NotShadowReceiver` on all meshes + guard `water.wesl:1830` (kills `main` reads/barrier, keeps 3 empty passes + CPU); **(B)** read a 1×1 dummy depth texture and skip `per_view_shadow_pass` (kills 3 empty passes + 50 MB store + barrier); **(C)** verify `others == 0` in `models.rs:427` and test `NoIndirectDrawing`. Whichever reproduces the `3.52–5.02 ms` frame delta `[read: 2b/part-4.txt, 3-what-is-left/part-1.txt]` proves the culprit.

---

## 3. Turning the 7 ms End of the Picture Into One Pass on Apple Silicon

**Real breakdown of `post = 6.97–7.03 ms` (`2560×1440`, `Rgba16Float = 29.5 MB`/buffer `[read]`):**
- **`haze::draw`** (`cinema/haze.rs:85` `[read]`): 44%-res pass splitting opaque and transparent passes.
- **`main_opaque_pass_2d`** (`core_2d/main_opaque_pass_2d_node.rs:48`, `join.rs:58` `[read]`): empty clear+store pass.
- **`join::join`** (`cinema/join.rs:289`, `join.wesl:113-119` `[read]`): writes **3 MRTs (`88.5 MB`)**, 25 texture reads + **27 `exp()`/pixel**.
- **`haze::draw_drizzle_on_joined`** (`cinema/haze.rs:93`, `haze.wesl:62-115` `[read]`): **ALONE = `3.47 ms` (HALF OF `post`!)**—`without haze and drizzle` drops `post` `6.97 → 3.50 ms` (`part-2.txt` `[read]`), and Sunset (`drizzle: 0`) measures `post = 3.51 ms` (`4-every-kind-of-sea/part-2.txt` `[read]`). Separate `59 MB` pass re-loading a 3×3 depth grid (`9 textureLoad` = 33M loads) + 45 depth compares + `5×(atan2 + 3 hashes)`/pixel!
- **`bloom`** (`bloom/mod.rs:161-265`, `settings.rs:127` `[read]`): `max_mip_dimension = 512` (`mip_count = 8`) = **16 render passes** (`0.45 ms` in `post` / `1.02 ms` frame median `[read: part-2.txt]`).
- **`tonemapping`** (`tonemapping/node.rs:107`, `tonemapping_frag.wesl:24-28` `[read]`): `59 MB` pass + 3D LUT + `pow` dither.
- **`finish::draw`** (`cinema/finish.rs:62`, `finish.wesl:39-61` `[read]`): `59 MB` pass (5-tap sharpen + vignette + grain).
- **`upscaling`** (`upscaling/node.rs:68` `[read]`): `44 MB` swapchain blit. **Total: 22 `Camera2d` passes (+1 `haze`), `>300 MB/frame` DRAM.**

**How to collapse to ONE full-res pass on Apple7:**
- **Pure Bevy/wgpu today:** (1) Inline `haze` (6 lines) into opaque/sea shaders. (2) Run **bloom on the 44% HDR image (before `join`)** in 1 compute pass (4-mip dual-Kawase) `[guess]`. (3) Fuse **`join` + `drizzle` + `bloom composite` + `tonemap` + `finish` (sharpen/vignette/grain/dither)** into **ONE `16×16` compute pass** using an `18×18` tile in M1 Pro's `32 KiB` threadgroup SRAM `[read: metalwatch-vi]`: `join` replaces 27 `exp()` with a cheap curve and writes `history` + `Rg16Float` `nearest`; simplified `drizzle` reuses `join`'s `nearest`/`farthest` depth in-register (0 extra depth reads, added only to display, not `history`); `workgroupBarrier()` feeds 4-neighbor sharpen straight from on-chip SRAM (0 DRAM reads!) before LUT tonemap + vignette + grain + dither `[guess]`.
- **Small `as_hal` Metal hook:** Emit **1 Metal render pass** with **tile shaders (`dispatchThreadsPerTile:`) + `MTLStorageModeMemoryless` imageblock** (`128 KiB` implicit / `32 KiB` explicit on Apple7 `[read: metalwatch-vi]`) directly to the swapchain drawable (zero intermediate full-res DRAM), or replace `join.wesl` with `MTLFXTemporalScaler`.

- **What must be true:** 44%-input bloom + in-SRAM sharpen match quality, and 2-depth `drizzle` doesn't flicker on near hull edges.
- **1-hour kill test:** Fold `drizzle` into `join.wesl` using `nearest`, bypass `draw_drizzle_on_joined`/`tonemapping`/`finish` with one stub fullscreen `tonemap+vignette+grain` pass to swapchain. If `post` drops cleanly below the `3.50 ms` no-drizzle baseline `[read: part-2.txt]`, full 1-pass compute/tile fusion is validated.

---

## 4. One Unifying Idea: The "Single-Geometry, Single-Tile-Exit" Apple TBDR Frame

Q1, Q2, and Q3 are **one architectural bug**: a ~30+-pass immediate-mode graph re-transforming meshes 5–6× and flushing full-res DRAM >25×, fighting Apple7 HSR and tile SRAM.

**Collapse the whole frame to 3 TBDR-native stages—every mesh transformed ONCE, every 1440p pixel exits SRAM ONCE:**
1. **Stage 1 — One 44%-res Geometry Pass (`main_opaque_pass_3d` MRT: `color + motion + depth`):**
   - **Kills Q2:** `shadow_maps_enabled = false` (0 shadow passes, 0 50 MB array, 0 barrier, 0 cascade CPU/indirect churn); evaluate the **1 MB ship-local 3D SDF** inline for ship/sea/crew shadows + ship AO `[guess]`.
   - **Kills Q1:** Drop `early_prepass` (`5.68 ms` `[read: part-2.txt]`) + depth copy (`prepass/node.rs:235`) + pre-main SSAO (`0.05 ms` frame delta `[read: part-2.txt]`) + storm `water_mirror` (`SPEED-IDEAS.md` `[read]`). Apple7 HSR handles occlusion in one pass; inline `haze`; clamp `view_grid` to haze visibility (`8 km`).
2. **Stage 2 — One 44%-res Compact Screen-Space Pass:** 4-mip compute **bloom** on 44% HDR + optional 6-step depth **contact shadows** (crew feet/ropes) `[guess]`.
3. **Stage 3 — One 1440p Fused Tile/Compute Finish Pass (Kills Q3):** `join` + in-register `drizzle` + bloom composite + in-SRAM sharpen + tonemap + vignette/grain/dither → swapchain.

- **What must be true:** Single-pass MRT on Apple7 HSR doesn't lose more to hidden-fragment shading than the `5.68 ms` `early_prepass` it removes; `1 MB` SDF + contact shadows pass lookdev in motion; one custom `Core2d` finish pass cleanly replaces Bevy's post chain.
- **1-hour kill test:** On the Mac (`4 ships, 400 men, 2560×1440`), toggle all three cuts at once on a throwaway branch: `shadow_maps_enabled = false`, `DepthPrepass`/`NormalPrepass`/SSAO/`water_mirror` off (single 44% forward pass), and `drizzle`/`bloom`/`finish` off (single 1440p blit). This measures the **true single-geometry hardware floor** before writing SDF or fused-finish code; if it still exceeds the `14 ms` GPU budget `[read: SPEED-BRAINSTORM.md]`, the remaining bottleneck is pure 1-pass `view_grid` + `surface.wesl` + `water.wesl` shader cost.
