# The Five Milliseconds at the End: DRAM Audit & Minimum-Bytes Redesign

**Bottom line `[read]`:** In a `2560×1440` storm battle (`1707×960` drawn, `DrawnShare::BUILT_UP=2/3`), post-opaque passes move **617.7 MB/frame** across M1 Pro UMA DRAM (**519.4 MB** inside `Core2d`, **140.9 B/px**, **23 passes**, **7 `MTLCommandBuffer`s**). Every `2560×1440` `Rgba16Float` target (**29.49 MB**) exceeds M1 Pro's **24 MB SLC**, so every `ViewTarget::post_process_write()` evicts SLC completely. Fusing the full-res end into **1 fragment pass straight to `Bgra8UnormSrgb` swapchain** (deleting `Camera2d`), running bloom at `1707×960` without full-res blend, shrinking `history` to `Rgb10a2Unorm` (`sqrt(dim)`) + `R8Unorm`, and replacing full-res `nearest` with previous `1707×960` depth cuts end-of-frame traffic **519.4 → 109.6 MB (−78.9%, 29.7 B/px)** and total post-opaque **617.7 → 175.1 MB (−71.6%)**, dropping the 200 GB/s bandwidth floor **2.60 → 0.55 ms** and freeing **125.3 MB** VRAM.

## 1. Byte-by-Byte DRAM Ledger (`origin/night/speed`, `2560×1440` Storm)

Constants `[read]`: Full `2560×1440` (`3.686M px`: `8B`=29.49, `4B`=14.75, `1B`=3.69 MB); Small `1707×960` (`1.639M px`: `8B`=13.11, `4B`=6.55 MB); `rain_folds` `512×288` (`rain.rs:153,513-521`); `Bloom::NATURAL` (`max_mip_dimension=512`, `bloom/settings.rs:127`) = 8 `Rg11b10Ufloat` mips (`910×512`→`7×4`, 2.48 MB, `bloom/mod.rs:41,326-345`). `Operations::default()` = `Clear(0)→Store` (`wgpu-types-30.0.2/src/render.rs:758-810`).

| # | Pass (`file:line`, schedule) | Read (MB) | Write (Load→Store, MB) | MB |
|---|---|---|---|---|
| 1 | `gleam` (`gleam.rs:74,178-204`, `Core3d`) | `small_a` 13.11 + wet 2×`D32F` (0–13.11) | `small_b` `Rgba16F` (Clear→Store 13.11) | **26.22** *(+Z)* |
| 2 | `haze` (`haze.rs:131-136,270-277`, `Core3d`) | `small_b` (**Load** 13.11) + `main_depth` 6.55 | `small_b` `Rgba16F` (Load→Store 13.11) | **32.77** |
| 3 | `main_transparent_3d` (`main_transparent_pass_3d_node.rs:73-86`) | `small_b` (**Load** 13.11) + `main_depth` (**Load** 6.55) | `small_b` 13.11 + `main_depth` (**Store** 6.55, #3776) | **39.33** |
| | *`gputime::mark::<4>` (`gputime.rs:152`) — Bucket 5 starts* | *Core3d post-opaque: R 52.44 + W 45.88* | | **98.31** |
| 4 | `main_opaque_2d` empty (`main_opaque_pass_2d_node.rs:45-55`, `join.rs:62,180`) | *(0 draws)* | `full_a` 29.49 + `depth_2d` `D32F` 14.75 (Clear→Store, 0-comp) | **44.24** |
| 5 | `join` (`join.rs:386-446`, `join.wesl:95-225`, `Core2d`) | `small_b` 13.11 + `prepass.depth` 6.55 + `motion` `Rg16F` **uncompressed** (`STORAGE_BINDING` `core_3d/mod.rs:911`, 6.55) + `history[r]` `Rgba16F` 29.49 + `nearest[r]` `Rg16F` (`join.rs:389`) 14.75 | **3 MRTs** (Clear→Store): `full_b` 29.49 + `history[w]` 29.49 + `nearest[w]` 14.75 | **144.18** |
| 6 | `rain_folds` (`rain.rs:513-525,671-690`, `Core2d`) | *(procedural)* | `rain_folds` `Rgba16F` (Clear→Store 1.18) | **1.18** |
| 7 | `rain` (`rain.rs:691-724`, `Core2d`) | `full_b` (**Load** 29.49) + `main_depth` 6.55 (9-tap) + `folds` 1.18 | `full_b` `Rgba16F` (Load→Store 29.49, `ColorWrites::COLOR`) | **66.72** |
| 8 | `bloom` **16 passes** (`bloom/mod.rs:158-271`, `Core2d`) | ds0 `full_b` 29.49; mips 7.45 (incl. Load); usFinal `full_b` (**Load** 29.49) | mips `Rg11b10F` 4.97; usFinal `full_b` (**Store** 29.49) | **100.89** |
| 9 | `tonemapping` (`tonemapping/node.rs:61-132`, `Core2d`) | `full_b` 29.49 + 48³ LUT 0.88 | `full_a` `Rgba16F` (Clear→Store 29.49) | **58.98** |
| 10 | `finish` (`finish.rs:120-147`, `finish.wesl:32-63`, `Core2d`) | `full_a` 29.49 (5-tap sharpen) | `full_b` `Rgba16F` (Clear→Store 29.49) | **58.98** |
| 11 | `upscaling` (`upscaling/node.rs:47-102`, `Core2d`) | `full_b` 29.49 | Swapchain `Bgra8UnormSrgb` (`framebufferOnly=YES`, 14.75) | **44.24** |
| | **`Core2d` (4–11)** / **Post-Opaque (1–11)** | **262.59** / **315.03 MB** | **256.82** / **302.71 MB** *(excl. empty: 475.18)* | **519.42** / **617.73** |

*Note `[read]`: `nearest` is already `Rg16Float` (14.75 MB, `join.rs:389`), not `Rg32Float`. `gputime::finish` (`gputime.rs:325-339`) reads `full_b`, so `upscaling` (44.24 MB) can overlap past `mark::<5>` while still charging frame time.*

## 2. Why Single Toggles Save Almost Nothing While "All Off" Saves 4–6 ms

Measured runs in `origin/mac/speed-results:docs/mac-speed-hour/13-cheaper-rain-one-sky/part-2.txt` (1 ship, 1440p) and `part-1.txt` (battle) show four mechanisms `[read]`:

1. **`join` anchors half of Bucket 5 (144.2 MB):** `without any of these` (`13/part-2`) leaves Bucket 5 at **2.85 ms**; dropping `join` drops it **2.85 → 0.03 ms**. `join` writes the **same 3.69M-px image twice** (`out.history=dim(rgb)` + `out.picture=undim(rgb)`, `join.wesl:221-222`, **+29.49 MB** redundant store) plus `nearest` (14.75 MB), with a **118 MB** working set (**4.9× SLC**) and uncompressed `motion` (`STORAGE_BINDING`). Cheaper `join.wesl` ALU sits under DRAM stalls (**0.0 ms** saved).
2. **Individual post passes are 0.3–0.6 ms (< jitter) and `gleam`+`haze` live in Bucket 4:** Single Bucket-5 deltas (`13/part-2`) are **`−1.50 ms` (`rain`)**, **`−0.57 ms` (`bloom`, 16 passes)**, **`−0.35 ms` (`tonemap`)**, **`−0.31 ms` (`finish`)**, **`−0.09 ms` (`empty`, zero-compressed)** (sum `2.82 ms` ≈ measured `5.11→2.85 ms`); `gleam`+`haze` live in **Bucket 4 (`Core3d`, ~2.1–2.8 ms)**. All six off deletes **~390 MB** and **21 passes** → **4.2–5.7 ms GPU (5.3–6.7 ms frame)**.
3. **24 MB SLC cliff & ping-pong survival:** Each 1440p `Rgba16Float` target (29.49 MB) overflows M1 Pro's **24 MB SLC** ([Apple M1](https://en.wikipedia.org/wiki/Apple_M1)), so every `post_process_write()` (`view/mod.rs:1034-1054`) evicts SLC 100%. At `1280×720` (7.37 MB), 3 targets fit in SLC, yet `5.2→2.2 ms` (2.36× vs 4× px) exposes a **~1.2 ms** pass/encoder floor. Disabling `tonemap` or `finish` alone also leaves `ViewTarget` + `upscaling` (44.24 MB) intact.
4. **Command-buffer fragmentation:** Each `RenderContext` system flushes its own `CommandEncoder` (`render_context.rs:197-212`) → 1 `MTLCommandBuffer` (`wgpu-hal-30.0.2/src/metal/command.rs:505`): **7 CBs / 23 render encoders** in `Core2d`.

## 3. Apple Silicon TBDR Rules & M1 Pro Bandwidth Math (`[read]`)

* **Hardware:** M1 Pro = **200 GB/s** UMA ([Apple Newsroom](https://www.apple.com/newsroom/2021/10/introducing-m1-pro-and-m1-max-the-most-powerful-chips-apple-has-ever-built/)) + **24 MB** SLC ([Wikipedia](https://en.wikipedia.org/wiki/Apple_M1)). Every `100 MB` uncompressed = **0.50 ms** peak floor (~0.67 ms at 150 GB/s `[guess]`): `519.4 MB` costs **≥ 2.60 ms** before cache misses, rain quads, or 23 encoder syncs.
* **Merge passes & avoid ping-pong:** Load/store actions dominate bandwidth; merge passes, use `MTLLoadActionDontCare` on full overwrites, fold clears, kill ping-pong ([WWDC20 10632](https://developer.apple.com/videos/play/wwdc2020/10632/), [Load/Store Actions](https://developer.apple.com/documentation/metal/setting-load-and-store-actions), [TBDR Guide](https://developer.apple.com/documentation/metal/tailor-your-apps-for-apple-gpus-and-tile-based-deferred-rendering)).
* **Preserve Apple7 lossless compression:** Active only when usage omits `shaderWrite` (`STORAGE_BINDING`), `pixelFormatView`, `unknown` ([Optimizing Texture Data](https://developer.apple.com/documentation/metal/optimizing-texture-data), [`shaderWrite`](https://developer.apple.com/documentation/metal/mtltextureusage/shaderwrite)). Strip unused `STORAGE_BINDING` from `prepass_motion_vectors` (`core_3d/mod.rs:911`).
* **Keep `framebufferOnly = YES` & `4 B/px` formats:** Bevy/wgpu sets `framebufferOnly = YES` (`window/mod.rs:423`, `wgpu-hal/src/metal/surface.rs:262,280`; [`framebufferOnly`](https://developer.apple.com/documentation/quartzcore/cametallayer/framebufferonly)), requiring a fragment pass to present. `RGB10A2Unorm`/`RG11B10Float`/`BGRA8Unorm_sRGB` ([`MTLPixelFormat`](https://developer.apple.com/documentation/metal/mtlpixelformat)) halve traffic and fit **14.75 MB < 24 MB SLC**.

## 4. Minimum-Bytes End-of-Frame Architecture (Identical Look)

1. **Shrink `history` (`29.49 → 18.43 MB`, fits in SLC):** `Rg11b10Ufloat`'s **5-bit Blue mantissa** (3.125% ULP vs 1.56% R/G) yields **0.55–0.75 sRGB-8 error** in midtones (`0.5–5.0`) and asymmetric rounding under `join.wesl:220`'s `1/25` step → TAA green/magenta drift. Use **`Rgb10a2Unorm` storing `sqrt(dim(rgb))` (14.75 MB) + `R8Unorm` (3.69 MB) for `so_far / 24.0`**: **≤ 0.11 sRGB-8 max error (`0.002–50.0`)** (7× tighter, zero hue drift) and `0.094`-frame `MOST=24.0` steps (impossible in 2-bit alpha), saving **−22.1 MB** R+W.
2. **Eliminate full-res `nearest` (`29.49 → 6.55 MB`, −22.94 MB):** `join.wesl:144-167` derives `nearest`/`farthest` solely from `1707×960` `depths`. Double-buffer `1707×960` depth (`DepthPrepassDoubleBuffer`, `core_3d/mod.rs:89`) and read `prev_small_depth` (6.55 MB R, **0 MB W**) at `from_uv * join.small` — exact `4%` check (`join.wesl:90-92`) at `D32F` precision, −1 MRT.
3. **Fuse `finish.wesl`'s 5-tap sharpen into ONE pass:** Vignette (`48-52`) + grain (`55-62`) are 0-neighbor ops. For the 5-tap clamped sharpen (`38-44`):
   * **Option A (Recommended — 1 FS pass, `0 MB` extra):** `before(from_uv)` (`join.wesl:65-84`) already loads the 5-tap full-res `history` cross (`3×3` small in registers). Apply halo-clamped unsharp mask in `sqrt(dim)` space (fallback to `3×3` small if `trust==0`) before `undim→bloom→tonemap→vignette→grain→swapchain`. Preserves `framebufferOnly=YES` + lossless compression.
   * **Option B (16×16 compute + `groupshared` `18×18` halo — REJECT on Apple7):** `STORAGE_BINDING` breaks `framebufferOnly=YES` (+44.24 MB blit), disables Apple7 lossless compression on `history`, and adds 18–29% halo waste.
   * **Option C (Fallback if rigging A/B differs):** 2nd compressed FS pass via `14.75 MB` `Rgb10a2Unorm` (in SLC) → swapchain (`+29.5 MB` nominal, still **−132.7 MB** vs `tonemap+finish+upscaling`).
4. **Place `gleam`, `haze`, `bloom`, `rain`, delete `Core2d`:**
   * **`gleam`+`haze` (`1707×960`):** Fuse `haze` into `gleam` when wet (**−26.22 MB**, `LoadOp::DontCare`); make `main_transparent_3d` depth read-only/`Discard` (**−6.55 MB**).
   * **`bloom` (`1707×960→854×480`):** 7-mip `Rg11b10Ufloat` pyramid (2.19 MB, 100% SLC-resident). **Delete `bloom_upsampling_final_pass` (−58.98 MB)**; sample `bloom_mip0` (1.64 MB) inside `join_and_present` (**100.89→22.40 MB**).
   * **`rain`:** `rain_folds` → `Rgba8Unorm` (`thickness/4`, `1.18→0.59 MB`). Fuse `rain_veil` into `join_and_present` (**−58.98 MB**). Draw `rain_drops`/`splashes`/`drips` as **Draws 2–4 in the SAME `MTLRenderCommandEncoder`** onto `@location(0)` (`Bgra8UnormSrgb` swapchain in **TBDR tile SRAM**, `ColorWrites::EMPTY` on `@location(1..2)` history MRTs, tonemapped vertex drop color) → **0 MB extra DRAM**.
   * **Delete `Camera2d`/`Core2d`:** Encode `small_bloom` + `rain_folds` + `join_and_present+rain` in **1 `CommandEncoder` (1 `MTLCommandBuffer`)** straight to swapchain (`LoadOp::DontCare`, **−125.3 MB VRAM**).

| Stage | Before (Passes / MB) | Minimum-Bytes Option A (Passes / MB) | Delta |
|---|---|---|---|
| `gleam` + `haze` (`1707×960`) | 2 / **58.99 MB** | 1 fused / **32.77 MB** | −26.22 MB |
| `main_transparent_3d` (`1707×960`) | 1 / **39.33 MB** | 1 (no Z store) / **32.77 MB** | −6.55 MB |
| Empty `main_opaque_2d` | 1 / **44.24 MB** | **Deleted** (0 MB) | −44.24 MB |
| `bloom` | 16 / **100.89 MB** | 12 small, no full-res blend / **22.40 MB** | −78.49 MB |
| `rain_folds` (`512×288`) | 1 / **1.18 MB** | 1 (`Rgba8Unorm`) / **0.59 MB** | −0.59 MB |
| `join`+`rain`+`tonemap`+`finish`+`upscaling` | 5 / **373.10 MB** | **1 fused** (R 53.44 + W 33.18) / **86.61 MB** *(23.5 B/px)* | **−286.49 MB** |
| **End-of-Frame (was `Core2d`)** | **23 passes, 7 CBs / 519.42 MB (140.9 B/px)** | **1 full-res pass, 1 CB / 109.60 MB (29.7 B/px)** | **−78.9%** |
| **Grand Total Post-Opaque → Screen** | **26 passes / 617.73 MB** | **16 passes / 175.14 MB** | **−71.6%** |
| *200 GB/s BW Floor (End)* | *2.60 ms* | ***0.55 ms*** *(Option C: 0.70 ms)* | *−2.05 ms* |
