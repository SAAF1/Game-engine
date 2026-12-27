# Round 10: Killing the Fixed-Cost Floor on Apple M1 Pro

**Measured baseline (`4 ships, 400 men, 2560×1440`, Overcast storm):** `33.91 ms` frame / `32.26 ms` GPU (`shadow 3.81 | depth 5.68 | ssao+mirror 0.24 | main 15.66 | post 6.97`) `[read: mac/speed-results:3-what-is-left/part-2.txt]`. Cutting pixels **4×** (`1280×720`) drops GPU only `32.19 → 24.22 ms` (`shadow 4.92 | depth 5.14 | ssao 0.02 | main 11.68 | post 2.26`) `[read: part-3.txt]`—implying a **~21–22 ms resolution-invariant floor** (`0.75×` pixel drop saves only `7.97 ms`, so `~10.6 ms` is pixel-bound and `~21.6 ms` is fixed). Target: `16.7 ms` frame (`~14 ms` GPU).

---

## 1. Why a Quarter of the Pixels Still Takes 24.2–24.8 of 32.2 ms (and How to Kill It)

Look at which buckets refused to shrink across a **4× pixel cut** (`2560×1440 → 1280×720` in `part-3.txt`) `[read]`:
- **`shadow + depth` (`3.86 + 5.59 = 9.45 → 4.92 + 5.14 = 10.06 ms`):** 100% invariant.
- **`main` (`15.33 → 11.68 ms`, only `-3.65 ms`):** `~10.5 ms` invariant, `~4.9 ms` pixel-bound.
- **`post` (`6.98 → 2.26 ms`, `-4.72 ms`):** ~90% pixel-bound.

**Four Apple7 (M1 Pro) TBDR + Bevy 0.20.1 mechanisms own that ~22 ms fixed floor (biggest first):**

1. **Duplicate geometry / vertex-tiler work across ~6 passes (biggest lever).** On Apple7 TBDR, every render pass runs a full **Tiling phase** (vertex shader + clipping + binning into the Tiled Vertex Buffer, TVB) before fragment shading; vertex/tiler cost scales with triangles and varyings, **not pixels** `[read: Apple WWDC20 / metalwatch-vi.github.io/playbook/guides/tbdr-pass-fusion/]`. Today we transform and bin opaque meshes in **`early_prepass`** (`DepthPrepass` + `MotionVectorPrepass` + `NormalPrepass`, `5.59–5.68 ms`, including `2.0 ms` measured for sea in depth pass `[read: 1-open-sea/part-1.txt]`), copy the depth texture (`bevy_core_pipeline-0.20.1/src/prepass/node.rs:235` `[read]`), transform and bin the same meshes again in **`main_opaque_pass_3d`**, bin `145,208` unculled ship triangles / `80` draws in **`water_mirror`** (`part-2.log.txt`, `water/mirror.rs:382` `[read]`), and bin again into **3 shadow cascades**. Apple TBDR already performs **hardware Hidden Surface Removal (HSR)** for opaque geometry inside a single pass—a full-scene Z-prepass doubles vertex/tiler time and risks **TVB overflow / implicit Partial Renders** (mid-pass DRAM spills) `[read: metalwatch-vi]`. *Also:* `view_grid` runs 6 compute dispatches over up to `1,400,000` sea points (`water/view_grid.rs:32,489-504` `[read]`; `1.9 ms` measured `[read: 1-open-sea/part-1.txt]`) whose point count barely shrinks at 720p, and `gputime.rs:157-166` `[read]` does not read SSAO or mirror textures at `mark::<3>`, so Metal overlaps `water_mirror` + SSAO (3 compute passes, `ssao/mod.rs:221-266` `[read]`) into `main`.
2. **Shadow-pass + GPU-preprocess + pass-boundary serialization.** Bevy 0.20.1 interleaves compute passes (`allocate_uniforms`, `unpack_bins`, `early_gpu_preprocess`, `*_build_indirect_parameters` per view and per cascade, `bevy_pbr-0.20.1/src/render/gpu_preprocess.rs:540-579`, `light.rs:2995` `[read]`) between render passes, and recreates bin-unpacking / uniform-allocation bind groups every frame across `views × phases × batch sets` (`bevyengine/bevy#26257` `[read]`, where `NoIndirectDrawing` cut `-0.64 ms` p50 render-thread CPU on a 10-view scene `[read]`). Every `Render ↔ Compute` or `Store → Sample` boundary serializes TBDR work.
3. **Why 1 ship ≈ 4 ships (`34.96` vs `33.72 ms`) and 1 man → 400 men adds only `4.2 ms` (`part-3.txt` `[read]`):** Fixed per-frame passes (sea mesh `view_grid` + depth + color, 3 shadow cascades, `early_prepass`, `water_mirror`, 22 `Camera2d` passes, GPU-preprocess compute) already saturate the baseline; per-instance ship/crew cost is smaller than the fixed pass/tiler scaffold.

**How others eliminate it:** Single-geometry forward pass relying on Apple HSR (no Z-prepass; emit motion vectors + depth as MRT from the forward pass `[guess]`), skip `water_mirror` in storms (`SPEED-IDEAS.md` `[read]`), kill shadow passes (Q2), fuse post passes (Q3), and test `NoIndirectDrawing` + coarser/haze-clamped `view_grid` (`EDGE = 40_000.0` in `view_grid.rs:37` `[read]` vs `visibility_km: 8` in `sea.look.ron` `[read]`).

- **What must be true:** (a) Most of the `10.5 ms` fixed part of `main` + `5.0 ms` of `depth` is vertex/tiler + multi-pass/compute-barrier overhead rather than fragment ALU; (b) dropping `early_prepass` does not trigger severe opaque overdraw on M1 Pro HSR (ships/sea are mostly opaque; alpha-tested hair/film stay after opaques).
- **1-hour kill test:** At `1280×720` (`4 ships, 400 men`), run 3 toggles on the Mac: (1) add `NoIndirectDrawing` on the 3D camera; (2) remove `DepthPrepass`/`NormalPrepass`/`MotionVectorPrepass` + SSAO + `join` (raw single-pass forward `main_opaque_pass_3d` at 720p); (3) draw a 1-triangle stub sea + 1-triangle ship mesh while keeping all passes intact. If (2) drops GPU sharply while (3) stays high, pass/encoder overhead dominates; if (3) drops sharply, vertex/tiler count dominates.

---

## 2. Why Empty Shadow Maps Still Cost ~5 ms (and Whether Ships Need Maps at All)

**Read the measured buckets carefully (`3-what-is-left/part-1.txt` 2 ships & `part-2.txt` 4 ships `[read]`):**

| Mode | Frame | GPU | `shadow` | `depth` | `shadow+depth` | `main` |
|---|---|---|---|---|---|---|
| `everything` (2 ships) | 26.99 | 27.14 | 4.33 | 3.45 | **7.78** | **12.65** |
| `nothing in any map` (`without_maps=7`) | 26.89 (`-0.10` med) | 26.18 | 7.14 | 0.22 | **7.36** | **11.63** |
| `one shadow sample` (`Hardware2x2`) | 26.43 (`-0.71` med) | 27.28 | 4.30 | 3.17 | **7.47** | **12.85** |
| `without shadows` (2 ships) | 23.58 (`-5.02` med) | 24.90 (`-3.82` med) | 1.11 | 6.01 | **7.12** | **9.78** |
| `everything` → `without shadows` (4 ships) | 33.91 → 28.42 (`-4.99`) | 32.26 → 28.74 (`-3.62`) | 3.81 → 1.00 | 5.68 → 7.67 | 9.49 → 8.67 | **15.66 → 12.67** |

**What this proves—it is TWO costs, neither of which `WithoutMaps(7)` removes:**
1. **`main` drops by `2.87–2.99 ms` ONLY when `shadow_maps_enabled = false`, NOT with `Hardware2x2` or `WithoutMaps(7)` `[read]`.** Why?
   - **Cross-pass hazard & 50 MB depth store/read barrier:** Even when `models.rs:429` clears `meshes.entities`, `view_shadow_pass` (`bevy_pbr-0.20.1/src/render/light.rs:3050` `[read]`) **still opens 3–4 Metal render passes** with `LoadOp::Clear(0.0)` and `StoreOp::Store` onto the `2048×2048×3` `Depth32Float` array (`50.3 MB`—confirmed by card memory dropping `986 → 937 MB`, `-49 MB`, in `part-1.txt` `[read]`). Every opaque shader (`pbr_functions.wesl:602`, `character/common.wesl:55`, `water.wesl:1830`, `water_mirror` binding `view.main` `[read]`) binds and samples `directional_shadow_textures`, forcing Metal's hazard tracker to serialize `main` behind the shadow passes' 50 MB depth stores and causing cold L2/DRAM fetches on the first lookup (whereas the other 7 taps of `Temporal` hit the same L1 cache line, explaining why 8→1 tap barely moved `main` `[guess]`).
   - **Uniform skip of cascade math + register pressure:** When `DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT == 0` (`pbr_functions.wesl:602` `[read]`), every SIMDgroup uniformly skips `get_cascade_index`, `clip_from_world` mat4×vec4, normal/depth bias, the 20% cascade-overlap double fetch (`shadows.wesl:243-256` `[read]`), and `skin.wesl:73`'s **second** `sun()` shadow call per skin pixel `[read]`. (Note also a subtle benchmark caveat: in `models.rs:427` `[read]`, if any crewman is within `3.0 m`, `close_up` inserts cascade 0 (`others = 1`) and `without_maps = 7` leaves cascade 0 populated!)
2. **An extra `1.1–1.4 ms` frame-over-GPU tax (`-5.0 ms` frame vs `-3.6–3.8 ms` GPU in every run `[read]`):** With `shadow_maps_enabled = true` and `WithoutMaps(7)`, CPU + render-thread STILL run `build_directional_light_cascades` on **all** active cameras including `Camera2d` (`bevy_light-0.20.1/src/cascade.rs:198` lacks `With<Camera3d>` `[read]`), `check_light_mesh_visibility` across 3–4 cascade frusta *before* `pick_levels` clears them (`models.rs:205` `[read]`), `prepare_lights` spawning 3–4 cascade `ExtractedView`s + `TextureView`s (`light.rs:1950-2040` `[read]`), and `per_view_shadow_pass` running `run_build_indirect_parameters` (`light.rs:2995` `[read]`, `#26257` bind-group churn `[read]`) + 3–4 Metal encoders. That render-thread delay creates a CPU→GPU submission bubble (`render_thread` drops `30.50 → 25.52 ms` in `part-2.txt` `[read]`).

**Can rigid ships do without shadow maps at all? YES.**
A ship is rigid in ship-local space (until M5 plank breaks). Precompute at build time a **ship-local 3D Signed Distance Field (SDF) / occupancy volume** (e.g., `128×64×128` `R8Unorm` = `1 MB` per ship class, shared by all ships of that class `[guess]`):
- **Ship self-shadows:** Transform `sun` into ship-local space (`sun_local = ship_rot⁻¹ · sun`); march 4–6 sphere-trace steps in `surface.wesl` → smooth soft penumbra at **any** 360° yaw, pitch, roll, or sun elevation, with **zero** shadow passes and **zero** cascade seams `[guess]`.
- **Ship-on-sea & ship-on-crew shadows:** `water.wesl` already loops over nearby hulls (`water/hulls.rs` `[read]`) and crew stand in ship-local space—both sample the exact same 1 MB volume `[guess]`.
- **Crew-on-deck & fine contact (ropes/rails):** 6-step **screen-space contact shadow** raymarch in the existing scene depth buffer (`pbr_functions.wesl:607` already has Bevy's `ContactShadows` hook `[read]`) + optional analytical capsule occlusion for nearby sailors `[guess]`.
- **M5 breaking planks:** Stamp a zero-box into that ship's 3D volume (or check a per-plank alive bitmask) when a plank shatters `[guess]`.

- **What must be true:** (a) The measured `2.87–2.99 ms` drop in `main` `[read]` is caused by the shadow-texture read/barrier/cascade-math rather than a hidden Bevy state change; (b) `1 MB` SDF resolution (~0.3 m/voxel on a 40 m hull) + screen-space contact shadows hide thin mast/rigging softness in motion.
- **1-hour kill test (isolates all 3 halves in one Mac run):** On `battle_rock` (`shadow_maps_enabled = true`, `WithoutMaps(7)`): **(A)** add `NotShadowReceiver` to all meshes + guard `water.wesl:1830` with `SHADOWS_ENABLED_BIT` (kills `main` reads/barrier, keeps 3 empty shadow passes + CPU); **(B)** keep shader reads on a 1×1 dummy depth texture, skip `per_view_shadow_pass` completely (kills 3 empty passes + 50 MB `StoreOp::Store` + barrier); **(C)** check if `others > 0` in `models.rs:427` and test `NoIndirectDrawing`. Whoever reproduces the measured `3.52–5.02 ms` frame delta `[read: 2b/part-4.txt, 3-what-is-left/part-1.txt]` is the proven culprit.

---

## 3. Collapsing the 7 ms End of the Picture Into One Pass on Apple Silicon

**Where the `6.97–7.03 ms` (`part-1,2,3.txt` `[read]`) actually goes—and why it is 22 render passes:**
Look at the `Camera2d` (`Joined`) chain in `crates/eng-bevy/src/cinema/` and Bevy 0.20.1 (`2560×1440`, `Rgba16Float` = `29.5 MB`/buffer `[read]`):
1. **`haze::draw`** (`cinema/haze.rs:85` `[read]`): runs at 44% res inside `Core3dSystems::MainPass`, splitting `main_opaque_pass_3d` and `main_transparent_pass_3d` with an extra HDR `Load+Store` pass.
2. **`main_opaque_pass_2d`** (`bevy_core_pipeline/src/core_2d/main_opaque_pass_2d_node.rs:48` `[read]`): empty pass clearing + storing 2560×1440 color + depth (`SkipEmptyPass` defaults `false`, `join.rs:58` `[read]`).
3. **`join::join`** (`cinema/join.rs:289`, `join.wesl` `[read]`): writes **3 full-res MRTs** (`picture` `Rgba16Float` + `history` `Rgba16Float` + `nearest` `Rg32Float` = **88.5 MB written**), does **25 texture reads** and **27 `exp()` calls/pixel** (`join.wesl:113-119` `[read]`).
4. **`haze::draw_drizzle_on_joined`** (`cinema/haze.rs:93`, `haze.wesl:62-115` `[read]`): **ALONE COSTS `3.47 ms` (HALF OF THE ENTIRE 7 ms!!)**—proven by `part-2.txt` (`without haze and drizzle`: `post` drops `6.97 → 3.50 ms` `[read]`) and `4-every-kind-of-sea/part-2.txt` (Sunset, `drizzle: 0`: `post = 3.51 ms` `[read]`). It opens a full-res `Load+Store` pass (`59 MB`) and re-loads a **3×3 depth neighborhood** (`9 textureLoad` = 33M loads) + **45 depth compares** + `5×(atan2 + 3 hashes)` per 1440p pixel!
5. **`bloom`** (`bevy_post_process/src/bloom/mod.rs:161-265`, `settings.rs:127` `[read]`): `Bloom::NATURAL` (`max_mip_dimension = 512`, `mip_count = 8`) runs **16 separate render passes** (8 down + 8 up, final pass `Load+Store` on 2560×1440 HDR); measured `0.45 ms` in `post` (`6.97 → 6.52 ms`) / `1.02 ms` median frame delta `[read: part-2.txt]`.
6. **`tonemapping`** (`tonemapping/node.rs:107`, `tonemapping_frag.wesl:24-28` `[read]`): `59 MB` round-trip + TonyMcMapface 3D LUT + `pow(1/2.2)`/`pow(2.2)` dither.
7. **`finish::draw`** (`cinema/finish.rs:62`, `finish.wesl:39-61` `[read]`): `59 MB` round-trip (5-tap sharpen + vignette + grain).
8. **`upscaling`** (`upscaling/node.rs:68` `[read]`): `44 MB` blit (`Rgba16Float → Bgra8UnormSrgb` swapchain).

**Total today: 22 full-res/mip render passes in `Camera2d` (+1 `haze` in `Core3d`), bouncing `>300 MB/frame` through DRAM.**

**Which passes can become ONE pass on Apple7:**
- **Inside Bevy/wgpu TODAY (zero `as_hal`):**
  1. **Inline `haze::draw` into opaque/sea shaders** (6 lines of exponential fog) → **0 passes**.
  2. **Run bloom on the 44% HDR image (before `join`)** as a **single compute pass** (or 4-mip dual-Kawase) → bloom is low-frequency blur, never needs 1440p input, drops `16` passes to `1` tiny dispatch `[guess]`.
  3. **Fuse ALL remaining full-res passes (`join` + `drizzle` + `bloom composite` + `tonemapping` + `finish` sharpen/vignette/grain/dither) into ONE wgpu Compute pass** (`16×16` workgroups + `18×18` shared tile in M1 Pro's `32 KiB` threadgroup SRAM `[read: metalwatch-vi]`):
     - Thread computes `join` (replace 27 `exp()` with cheap polynomial/Gaussian LUT; write `history` + `nearest` `Rg16Float` instead of `Rg32Float`),
     - Evaluates **simplified `drizzle`** in-register against the `nearest`/`farthest` depths `join` **already loaded** (0 extra depth fetches, 0 extra pass; adds drizzle only to output, never to `history`),
     - Samples 1 bilinear tap of the 44%-source bloom mip and stores post-bloom HDR into `18×18` workgroup SRAM,
     - `workgroupBarrier()`, reads 4 neighbors from **on-chip SRAM** for `finish` sharpen (0 DRAM reads!), applies TonyMcMapface LUT + grading + vignette + grain + dither, writes final sRGB output (`upscaling` becomes 1 thin swapchain copy, or direct storage write if surface allows).
- **With a small `as_hal` Metal hook:** Replace the final compute→swapchain copy with **1 Metal render pass** using **tile shaders (`dispatchThreadsPerTile:`) + `MTLStorageModeMemoryless` imageblock** (`128 KiB` implicit / `32 KiB` explicit on Apple7 `[read: metalwatch-vi]`) writing directly to the swapchain drawable—**0 full-res intermediate textures in DRAM**—or swap `join.wesl` for hardware-tuned `MTLFXTemporalScaler`.

- **What must be true:** (a) Running bloom on 44% HDR (before `join`) and sharpening in HDR (or in-SRAM post-tonemap inside a `16×16` tile) matches current quality; (b) `drizzle` using `join`'s `nearest`/`farthest` depth (2 checks instead of 45) doesn't flicker on near ship edges.
- **1-hour kill test:** Replace `haze::draw_drizzle_on_joined` + `tonemapping` + `finish` with one stub fullscreen pass that reads `join`'s output + bloom mip 0 and runs `tonemap + vignette + grain` straight to swapchain (with `drizzle` folded into `join.wesl` using `nearest`). If `post` drops cleanly below the measured `3.50 ms` no-drizzle baseline `[read: part-2.txt]` on the Mac, the full 1-pass compute/tile fusion is validated.

---

## 4. One Idea That Joins 1, 2, and 3: The "Single-Geometry, Single-Tile-Exit" Apple TBDR Frame

1, 2, and 3 are the **same bug in three places**: our frame executes **~30+ separate passes** built for desktop immediate-mode GPUs, re-transforming every mesh 5–6 times and flushing full-screen buffers to DRAM >25 times—directly fighting Apple7 TBDR's hardware HSR and on-chip tile SRAM.

**Unifying architecture—collapse the entire frame to 3 stages where every mesh is transformed ONCE and every 1440p pixel leaves SRAM ONCE:**
1. **One 44%-res Geometry Pass (`main_opaque_pass_3d` as MRT: `HDR color` + `motion_vectors` + `depth`):**
   - **Kills Q2 (shadows):** `shadow_maps_enabled = false` → 0 shadow passes, 0 50 MB depth array, 0 cascade CPU/indirect-prep churn, 0 cross-pass shadow barrier. Ship/sea/crew lighting evaluates the **1 MB prebaked ship-local 3D SDF** inline (plus baked sky-AO from the same volume) `[guess]`.
   - **Kills Q1 (fixed vertex/tiler floor):** Drops `early_prepass` (`5.68 ms` measured `[read: part-2.txt]`) + depth copy (`prepass/node.rs:235` `[read]`) + pre-main SSAO (`without corner shading`: `0.05 ms` frame delta `[read: part-2.txt]`) + storm `water_mirror` (`SPEED-IDEAS.md` `[read]`). Apple7 **HSR** handles opaque occlusion in one pass while outputting `color`, `motion`, and `depth` together (`8` color targets supported on Apple7 `[read: metalwatch-vi]`). Inline `haze` into the shaders. Clamp `view_grid` to haze visibility (`8 km` vs `40 km`).
2. **One 44%-res Async/Compact Screen-Space Pass:**
   - Tiny 4-mip compute **bloom** on the 44% HDR image + optional **6-step depth-buffer contact shadow** (for crew feet/ropes on deck) in the same low-res pass `[guess]`.
3. **One Fused 1440p Tile/Compute Finish Pass (Kills Q3):**
   - `join` + `drizzle` (reusing `join`'s depth) + `bloom composite` + `tonemap` + in-SRAM `finish` (sharpen/vignette/grain/dither) → swapchain.

Every piece **multiplies** the others: dropping SSAO frees `early_prepass` (which removes half of all vertex/tiler work and the sea depth pass); dropping shadow maps removes the 50 MB barrier *and* 3–4 views of GPU-preprocess churn *and* lets the 1 MB ship SDF supply both shadows and ship AO; moving bloom to 44% lets the entire 22-pass `Camera2d` tail collapse into 1 pass.

- **What must be true:** (a) Single-pass forward MRT (`color + motion + depth`) on M1 Pro HSR does not suffer hidden-fragment overdraw worse than the `5.68 ms` `early_prepass` it removes; (b) `1 MB` ship-local SDF + depth contact shadows pass lookdev in motion for ships, sea, and crew; (c) Bevy's `Camera2d` post chain can be bypassed cleanly by one custom render-graph system.
- **1-hour kill test:** On the Mac (`4 ships, 400 men, 2560×1440`), measure a single branch with **all three structural cuts toggled at once**: `shadow_maps_enabled = false`, `DepthPrepass`/`NormalPrepass`/SSAO/`water_mirror` off (single forward pass at 44% res), and `drizzle` + `bloom` + `finish` off (single 1440p blit). That measures the **true hardware floor** of our single-geometry frame before writing a single line of SDF or fused-finish shader; if that floor is still above the `14 ms` GPU budget `[read: SPEED-BRAINSTORM.md]`, the remaining bottleneck is pure 1-pass vertex/fragment shader cost (`view_grid` + `surface.wesl` + `water.wesl`) and must be attacked there next.
