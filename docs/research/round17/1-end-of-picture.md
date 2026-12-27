# Five milliseconds at the end of every picture

## 1. Shore (`3.6 ms`) vs. Open Sea (`5.0–5.2 ms`): Solved

**The shore is cheaper only because both shore benchmarks run dry (`Sunset`), while every open-sea benchmark runs in `Overcast` rain — and rain runs inside `join`'s pass in GPU Bucket 5.** `[read]`

- **Bucket 5 scope (`gputime.rs:37,152,327-356`):** Mark 4 fires `.after(main_transparent_pass_3d)` (3D camera); Mark 5 reads the `Joined` 2D camera's `ViewTarget` after submit. Bucket 5 (`"glow, tones, smooth edges"`) thus times `rain_folds`, `join` (which embeds `veil_before` + `draw_rain` streaks/splashes/drips, `join.rs:462-488`), `bloom`, `tonemapping`, and `finish` `[read]`. (`gleam.rs:74` and `haze.rs:135` run in `Core3dSystems::MainPass` at `1707×960`, Bucket 4: disabling `gleam` in J16 p5 cuts Bucket 4 `8.03→6.17 ms` while Bucket 5 stays `5.04→5.06 ms` `[read]`.)
- **Why open sea pays `+1.43–1.55 ms`:** All five open-sea scenarios (`battle_four_ships_new_men`, `battle_new_men`, `storm`, `breeze`, `flat_calm`) use `light: Overcast` + `golden.look.ron:8-9` (`drizzle: 0.35`, aliased to `rain`, `cinema/file.rs:58-59`), which `make_rain` (`cinema/mod.rs:187-190`) enforces as a floor — running full `RainDetail::Full` rain even in `flat_calm` and `breeze` `[read]`. Both shore scenarios (`live_sunset.scenario.ron:43`, `target_storm.scenario.ron:38`) use `light: Sunset` (`golden.look.ron:4`, `golden-left.look.ron:5-6`, `rain = 0.0`), so `let_it_fall` (`rain.rs:371,382`) clears `Falling`, `join.rs:479` picks the non-`RAIN` pipeline, and `draw_rain()` skips `[read]`.
- **Mac proof (`origin/mac/speed-results`, J24 & J16 p5, Bucket 5 GPU ms, `2560×1440`):** `[read]`
  - Open sea (`Overcast`): `four_ships` `5.23`, `two_ships` `5.09`, `storm` `5.04`, `breeze` `5.04`, `flat_calm` `4.98 ms`.
  - Open sea **`without rain`**: `two_ships` **`3.54`** (`-1.55`), `storm` **`3.51`** (`-1.53`), `breeze` **`3.54`** (`-1.50`), `flat_calm` **`3.55 ms`** (`-1.43`).
  - Shore (`Sunset`, dry): `target_storm` **`3.58`** (`without rain` `3.59`), `live_sunset` **`3.55 ms`** (`without rain` `3.55`).
  - Shore water omits `alpha = 2.0` (`water.wesl:2478`, so `restless = false`, `join.wesl:189`), but both `textureLoad`s still run; `flat_calm` dry (`3.55 ms`) == `live_sunset` (`3.55 ms`), clearing `restless` `[read]`.
- **Why `OneLastStep` (`last.rs`) showed `-0.5 ms` GPU yet `+0.5–1.4 ms` slower frames (J17–J18):** `last.rs:372` writes directly to `out_texture` (swapchain), bypassing `main_texture_view()` that `gputime.rs:274,337-339` synchronizes on — so Mark 5 stopped waiting for `last`/`spread`, while `last.wesl:65-73` ran `tone_mapping()` **3×/px** (`18 pow()`, `3` 3D LUT fetches) holding the drawable `[read]`.

## 2. Ranked Suspects (ALU, Fetch & Occupancy — No Byte/Fusion Ideas)

### #1. `join.wesl` — 3×3 loop & 5-tap Catmull-Rom at `2560×1440` (`2.10–2.31 ms` work; `~2.9 ms` pass)
- **Code:** `cinema/join.wesl:66-85,128-190,200-243`, `cinema/join.rs:419-489` `[read]`.
- **Mac splits (B5):** `Joined→Stretched` saves `2.20` (breeze J16 p5), `2.31` (sunset J18 p1), `2.10` (storm J18 p2), `2.11 ms` (battle J17 p4): `0.51–0.59 ms` in `before()`/clip (`Joined→Afresh`), **`1.57–1.72 ms` in the 3×3 loop** (`Afresh→Stretched`), plus `0.64 ms` base pass (`live_sunset` `Stretched`) `[read]`.
- **Per-pixel (`3.686M` px):** **27 fetches** (`9` `picture`, `9` `depths`, `1` `motions`, **`2` redundant `picture` reloads at line 189** of `own_at`/`nearest_at` already loaded in-loop, `1` `nearest_before`, `5` bilinear `history` = `20` texels; `99.5M`/f); **`12 exp()`**, `9` divides, `1 sqrt()`, `~300` ALU, `~41` live `f32` regs (no `f16`) `[read]`.
- **M1 Pro bottleneck:** Fetch volume + register pressure cutting Apple7 SIMD occupancy `[remembered]`. At `1.5×` upscale (`within = 4.5`, line 132), the 4 corners weigh `0.0001–0.10` and ≥3 always fail `fars_x+fars_y <= 1.0` (line 165) — wasting 44% of loop fetches `[read]`.
- **Experiment & cut:** Switch 3×3 to 5-tap cross (`+`) or nearest `2×2`, reuse loop alpha (drop line 189: `21→11` loads), replace `exp(-r²)` with `max(1-k·r²,0)²` (0 `exp()`), and test 1-tap bilinear `history` (on `restless` water first, then globally with `finish.sharpness`).

### #2. Rain in `join` — `veil_before` register spill & `draw_rain` (`1.43–1.55 ms` in `Overcast`)
- **Code:** `cinema/join.wesl:96,101-105,163`, `cinema/join.rs:462-488`, `cinema/rain.rs:381-474,510-532,563-566,686-705,755-773`, `cinema/rain.wesl:80-83,144-272,356-379,421-481` `[read]`.
- **Mac splits (J24 p4/p5/p7):** `veil_before+rain_folds` = **`0.86–0.92 ms`**; `rain_drops+splashes+drips` = **`0.51–0.66 ms`** `[read]`.
- **Per-pixel:** `veil_before` (`3.686M` px in `join.wesl`) uses dynamically indexed **`var<private> codes: array<f32, 9>`** (`join.wesl:96`), copied to `var each = codes` (`rain.wesl:472`), **3 `mat4×vec4`** (`steady()` 2, `towards()` 1), `1` `folds` + `1` `sky` cube fetch, `1 pow(x,1.5)`, `2 exp()` (`18` on edges). `rain_folds` (`512×288`): `56` hashes (`~670` int ALU/px), 3 `mat4`. `draw_rain` (3-MRT `join` pass, `20 B/px` tile footprint): at `drizzle: 0.35`, `27,236` streaks (`6` verts × `2` `light()` + `sheltered()` ≤4 `mat4`/loads) + `2,072` splashes (`6`-drop loop); each fragment runs `uncovered()` = **2 `mat4×vec4` + 9 `textureLoad(depth)`** `[read]`.
- **M1 Pro bottleneck:** `veil_before` (2 fetches, 0 writes) costs `0.86–0.92 ms` because `codes[9]`/`each[9]` causes register spill/occupancy collapse across all `3.69M` `join` pixels `[guess]`; `uncovered()` burns 9 depth loads + 2 matrices per particle fragment `[read]`.
- **Experiment & cut:** Pass `(center, nearest, farthest)` to `veil_before` (delete `codes[9]` & 9-tap loop), replace `steady()` with 2D `join.jitter` subtract and `towards()` with a vertex ray; cut `uncovered()` to 1 depth tap; drop `drizzle: 0.35` from `Overcast` (`golden.look.ron:9`) so `flat_calm`/`breeze` run dry.

### #3. `Bloom::NATURAL` — 16 passes & 9-tap full-res upsample (`0.50–0.60 ms` GPU; `0.8 ms` frame)
- **Code:** `cinema/mod.rs:521-523`, `bevy_post_process-0.20.1/src/bloom/mod.rs:157-271,326-346`, `bloom.wesl:48-193`, `settings.rs:127-144` `[read]`.
- **Work & bottleneck:** `max_mip_dimension = 512` builds **8 mips** (`910×512`..`7×4`, `Rg11b10Ufloat`) = **16 passes** (`8` down × 13 taps, `7` up × 9 taps + `LoadOp::Load`, **`1` full-res `2560×1440` final up × 9 taps** = `33.2M` of `46.8M` fetches = **71%**) `[read]`: full-res tent sampling + 16 TBDR pass boundaries (`8` reloads) `[remembered]`.
- **Experiment & cut:** `max_mip_dimension: 256` (`cinema/mod.rs:522` -> 14 passes, 4× smaller mip 0 `455×256`) and 1-tap bilinear final upsample — invisible at `glare: 0.03–0.05` (`golden.look.ron:9,14`).

### #4. `Tonemapping` — 12 `pow()`/px (`0.35 ms` GPU; `0.7 ms` frame)
- **Code:** `cinema/mod.rs:513-520,535-548`, `cinema/join.rs:200`, `bevy_core_pipeline-0.20.1/src/tonemapping/tonemapping_frag.wesl:18-32`, `tonemapping.wesl:88-93,313-428`, `bevy_render-0.20.1/src/maths.wesl:139-141` `[read]`.
- **Per-pixel (`3.686M` px):** `1` 2D + `1` `48³` 3D trilinear LUT (`TonyMcMapface`), 5-branch `sectional_color_grading` (3 identical sections!) + **`6 pow()`** (`gamma`, `exposure == 0`) + **`6 pow()` for `DEBAND_DITHER`** (`powsafe(1/2.2)` + `powsafe(2.2)` into `Rgba16Float`) = **12 `pow()` (24 SFU)/px** (`44.2M pow()`/f) `[read]`.
- **Experiment & cut:** Set `DebandDither::Disabled` (`cinema/join.rs:200`, 1 line -> kills `6 pow()`/px; `Rgba16Float` cannot band and `finish.wesl:56-62` adds `±0.006` grain next); test `ColorGrading::default()` for the other `6 pow()`.

### #5. `finish.wesl` — Sharpen, Vignette & Grain (`0.32 ms` GPU)
- **Code:** `cinema/finish.rs:120-147`, `cinema/finish.wesl:13-63` `[read]`.
- **Per-pixel & cut:** `5` `textureLoad` + `5` `textureDimensions`, `4 sqrt()`, `2` 32-bit hashes `[read]`. Bit-split 1 hash into two 12-bit uniforms (`2→1`), scale grain via scalar `sqrt(luma)` (`4→1 sqrt`), hoist `textureDimensions`.

## 3. Per-Pixel Budget (`2560×1440`, `Overcast`, `Medium`)

| Pass (`file`) | Resolution | Fetches/px | Heavy ALU/SFU/px | Mac B5 |
|---|---|---|---|---|
| `join` (`join.wesl`) | `2560×1440` (`3.69M`, 3 MRT) | `22` Load, `5` bilin (`99.5M`/f) | `12 exp`, `9 rcp`, `1 sqrt`, `~300` ALU | `~2.9 ms` (`2.10–2.31`+`0.64`) `[read]` |
| `rain_folds` (`rain.wesl:428`) | `512×288` (`0.15M`) | `0` | `56` hashes (`~670` ALU), `3 mat4` | `0.86–0.92 ms` (w/ veil) `[read]` |
| `veil_before` (`rain.wesl:445`) | `2560×1440` (`3.69M`) | `1` bilin, `1` cube (`7.4M`/f) | `codes[9]` spill, `3 mat4`, `1 pow`, `2–18 exp` | *(above)* `[read]` |
| `draw_rain` (`rain.wesl:267,356`) | `2560×1440` (`29.3k` quads) | `9` depth/frag; `2` cube/vert | `2 mat4`/frag; `6`-drop loop | `0.51–0.66 ms` (`0.00` dry) `[read]` |
| `bloom` 16× (`bloom.wesl`) | `910×512`..`7×4`+`2560×1440` | `13` down / `9` up (`46.8M`/f) | `5` Karis `rcp`, `8` `LoadOp::Load` | `0.50–0.60 ms` `[read]` |
| `tonemapping` (`tonemapping.wesl`) | `2560×1440` (`3.69M`) | `1` bilin, `1` `48³` 3D trilin | **`12 pow`** (`24` SFU), 5-branch | `0.35 ms` (`0.7` frame) `[read]` |
| `finish` (`finish.wesl`) | `2560×1440` (`3.69M`) | `5` Load (`18.4M`/f) | `4 sqrt`, `2` hashes | `0.32 ms` `[read]` |
| *(B4)* `gleam`+`haze` | `1707×960` (`1.64M`) | `gleam` ≤`85` depth Load | `gleam` 3×28 steps; `haze` 3D noise | `0.00` B5 (`1.86`+`0.70` B4) `[read]` |
