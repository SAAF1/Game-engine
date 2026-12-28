# Round 19.1 — What a Ship Costs (`"ships, things, sea and sky"`, 7.4–8.7 ms without sea)

## 1. The Riddle Solved

**85% of bucket 4 is pixel work, and ~half is fullscreen or leaked passes — not extra ships.** At `2560×1440` `Medium` (`DrawnShare=2/3` → `1707×960`, `1.64M` px `[read]` `cinema/join.rs:98,217`), shrinking the scene to `256×144` cuts bucket 4 from `7.45` to `1.15 ms` (`0.16 ms` ship geometry) `[read]` `15/part-4`. Four ships + 400 men add only `+0.55 ms` over 1 ship (`8.72` vs `8.17 ms` `[read]` `30/p1`, `26/p1`) because the shared `deck` camera `[read]` `scenarios/{breeze,storm,battle_four_ships_new_men}.scenario.ron` is filled mainly by Ship 1 with early-Z from `DepthPrepass`, while **three fullscreen `1707×960` passes sit inside or leak into bucket 4**:

**Exact passes inside bucket 4 (`mark::<3>` → `mark::<4>`, `crates/eng-bevy/src/gputime.rs:151-152` `[read]`):**
1. **Leaked from bucket 3 (`0.02–0.09 ms`) — Bevy SSAO + `water::mirror::draw`:** `gputime.rs:159-167,262-292` `[read]` syncs Metal by reading only `color`, `prepass.depth`, and `shadows`. Neither SSAO (`preprocess_depth`, `ssao`, `spatial_denoise`) nor `water::mirror::draw` (`water/mirror.rs:66,392` `[read]`, writing `853×480` `MirrorImage`) writes those textures, so `mark::<3>` completes in `0.02 ms` without waiting. `main_opaque_pass_3d` stalls on them, billing both to bucket 4 (`without corner shading` leaves bucket 3 at `0.02 ms` while dropping bucket 4 `0.48–1.35 ms` `[read]` `24/p5,6`, `15/p2`, `26/p3`).
2. **`main_opaque_pass_3d`:** Ships (`surface.wesl`), crew (`character/*.wesl`), sea, `Skybox` (`overcast.background.ktx2`, `4.7 MB` `[read]` `cinema/mod.rs:440`).
3. **`cinema::gleam::draw` (wet-deck SSR):** `.after(main_opaque_pass_3d).before(haze::draw)` `[read]` `cinema/gleam.rs:74`. **Never toggled in `Part::B`** (jobs 24–30 toggled `WaterMirror`, not `without.wet_mirror` `[read]` `bench/extra/parts.rs:51-71`). Always ON in `Overcast` (`golden.look.ron:9` `drizzle:0.35` → `HowWet=0.66 > DAMP=0.25` `[read]` `surface/mod.rs:44-47`, `gleam.rs:33,86`). Measured **`1.05–1.86 ms`** in `Part::N` `[read]` `16/p5`, `13/p2`, `17/p3`.
4. **`cinema::haze::draw` (`mist:0.6`, `low_clouds:1`):** `.after(main_opaque_pass_3d).before(main_transmissive_pass_3d).before(main_transparent_pass_3d)` `[read]` `cinema/haze.rs:134-139`. Measured **`0.54–1.36 ms`** `[read]` `25/p1,2`, `26/p2,3`, `24/p7`, `30/p1`.
5. **`main_transmissive_pass_3d` + `main_transparent_pass_3d`:** `water/film.wesl`, `aboard_film.wesl`, `spray`, hair/glass (`0.02–0.14 ms` `[read]` `15/p2`, `job 26`).

**Cross-checks:** Dry `live_sunset` (`without sea=5.58 ms` `[read]` `24/p6`) skips `Gleam`, `drops()`, `roofed()`/`from_above()`, and `low_clouds` (`2.6 ms` below wet `storm` `8.17 ms` `[read]` `26/p1`). `storm` adds `+0.8 ms` over `breeze` (`7.37 ms`) on the same ship because `water/aboard.rs:679` `[read]` emits `MakeWet` splashes (up to 32 `splashed()` checks in `surface.wesl:42-52`, pushing `gleam.wesl:150,161` from `13` to `28` steps, plus `aboard_film.wesl`). `breeze_from_above` (tiny ship) still leaves **`6.45 ms`** without sea `[read]` `25/p6`.

**Claude's warning — what renders behind where the sea was (`without_sea=true`, `bench/extra.rs:427-433` `[read]`):**
`without_sea` only hides sea meshes and `Overlay::Spray` (`RenderLayers::layer(31)`). Five costs fill the vacated pixels (making `30/p2` `battle_new_men` *slower*: `9.76→10.23 ms` `[read]`):
1. **Unoccluded underwater hulls + `Overlay::Film`:** Without sea prepass depth, underwater hulls pass early-Z and run `surface.wesl`, while `bench/extra.rs:431` `[read]` keeps `Overlay::Film` (`water/film.wesl:72-120`: 48 3D hashes + `apply_pbr_lighting`) running over them.
2. **`Skybox` + `haze.wesl` `depth==0.0` branch:** Vacated pixels shade `Skybox` and enter `haze.wesl:146-156` `[read]` with `away*20000.0`: near-horizon rays (`away.y∈[-0.009,0]`, `eye.y≈3.2 m`) pass `nearest>2.0` (`74-76`) and run 4 `through_mist` layers (64 hashes); exposed `away.y>0.028` pixels run `low_clouds` (88 hashes).
3. **`gleam.wesl` ray misses:** Deck SSR rays past the rail see `depth==0.0` (`shown=∞`, `gleam.wesl:61` `[read]`) and march all `13–28` steps instead of hitting waves early.
4. **`water::mirror::draw` keeps running:** `without_sea` never clears `WaterMirror` (`36k–145k` tris, `20–80` draws `[read]` `26/p1.log`, `30/p1.log` → `853×480`), leaking into bucket 4.
5. **Leaked SSAO keeps running fullscreen** across all `1.64M` pixels including the vacated sea.

## 2. Ranked Causes (Untried Only — Excluding `SPEED-IDEAS.md` Done/Tried)

1. **`cinema::gleam::draw` (wet-deck SSR) — `1.05–1.86 ms` | Certain**
   - `gleam.rs:74,178-204`, `gleam.wesl:13-16,114-175` `[read]`: `post_process_write` copies `26.2 MB` HDR even on dry/sky pixels + `13.1 MB` depth. Wet deck (`old.a∈(1.01,1.5)`) runs `5` depth loads + `WAYS=3` × `13–28` steps + `4` bisection + `1` verify (**45–102 depth + 3 cube + 3 color fetches**).
   - **Test / Fix:** Add `without.wet_mirror=true` to `Part::B` (`-1.86 ms` `16/p5` `[read]`). Blend in-place (`ALPHA_BLENDING`, `discard` dry/sky) and cut `WAYS` `3→1` via temporal `dither()` (`108`) across `join`'s 32-frame TAAU (or run at `853×480`).

2. **`cinema::haze::draw` (`mist`/`low_clouds` + redundant cubes) — `0.54–1.36 ms` | Certain**
   - `haze.rs:134-139,251-282`, `haze.wesl:49-162`, `golden.look.ron:8` `[read]`: `26.2 MB` HDR blend + `6.6 MB` depth. Calls `horizon(away)` **2× on geometry** (`160`+`138`, even `<clear_m=60 m`) and **3× on low-cloud sky** (`152`+`138`+`129`); `mist:0.6` + `low_clouds:1` run `8+11` `cloud()` calls (**152 3D hashes/px**).
   - **Test / Fix:** `without haze` (`-0.54 to -1.36 ms` `[read]` `25/p1,2`, `26/p2,3`), plus `mist:0, low_clouds:0`. `discard` `<clear_m`, hoist `horizon()`, bake static `low_clouds` (`103-132`) into a `512×64` strip at load, sample `block` 3D texture in `through_mist`.

3. **Ship PBR (`8×` aniso + `MipBias(-1.585)`) & `apply_pbr_lighting` — inside `3.05 ms` ships (`15/p2`) | High**
   - `cinema/mod.rs:245`, `golden.look.ron:34`, `join.rs:185`, `assets/surfaces/*.surface.json`, `surface/mod.rs:249` `[read]`: Ship pixels fetch 3–4 `2048²` maps at **8× aniso** biased **−1.585 mips** (L1 thrash on slanted decks `[guess]`), then run `apply_pbr_lighting`: empty cluster lookup, 2 IBL cubes (`0.47 ms` `[read]` `15/p2`), plus a **2nd** back-side lobe + diffuse cube on sails (`diffuse_transmission>0` `[read]` Bevy PBR docs).
   - **Test / Fix:** `texture_samples:4` + `MipBias(share.log2())` (`-0.585`); separately zero `look.translucent` in `Overcast`. Ship `texture_samples:4` + `MipBias(share.log2()-0.5)` (`join` adds `+0.67` sharpening `[read]` `cinema/mod.rs:526`), skip back-side directional lobe when `sky.sun.is_none()`.

4. **Leaked full-res SSAO (`OverFrames`) + `gputime.rs` barrier — `0.48–1.35 ms` | Certain**
   - `gputime.rs:159-167`, `cinema/mod.rs:470-483`, `bench/extra.rs:418` `[read]`: `preprocess_depth` + `ssao` (`6` taps + normal) + `spatial_denoise` run across all `1.64M` pixels including sky/sea.
   - **Test / Fix:** `without corner shading` (`-0.48 to -1.35 ms` `[read]` `24/p5,6`, `15/p2`); bind `ssao` + `MirrorImage` in `mark::<3>`. Early-out sky (`depth==0.0`) and far sea (`>30 m`), or run `OverFrames` SSAO at `853×480`.

5. **`surface.wesl` 3D noise (`128³` `2.1 MB` × 5–20 taps) — `0.83–0.90 ms` | Certain**
   - `surface/noise.rs:12,45-121`, `surface.wesl:169-174,251-430` `[read]`: `block`/`rough` (`2.1 MB` each) take **5–7 trilinear 3D taps** on wood/hull, **+2** on wet deck (`387`), **+15** on sails (`folds()` 4× = **12 `block` taps**, `423-428`).
   - **Test / Fix:** `without surface noise` (`-0.83 to -0.90 ms` `[read]` `15/p2`, `26/p1`); test `SIZE=64` + no finite-diff `folds()`. Shrink to `64³` (`256 KB`), pack 4 scales in `RGBA8` `64³`, use `dpdx`/`dpdy` for sail `folds()` (3 taps vs 12).

6. **`surface.wesl` `roofed()` + duplicate `from_above()` BRDF — `0.38–0.75 ms` | Certain**
   - `surface.wesl:60-105,450-456`, `cinema/roofs.rs:18,366` `[read]`: Upward pixels loop `4` `mat4×4`s, do **4 `textureLoad(roofs)`**, and if `kept>0` **re-run full GGX `directional_light(0u)` + `F_AB`** to subtract it.
   - **Test / Fix:** `OverheadLight::Unshadowed`/`Off` (`-0.38 to -0.75 ms` `[read]` `17/p1,2,6`, `26/p1,3`). Filterable `R16Float` + 1 linear `textureSampleLevel` and 3-op diffuse subtraction `(diffuse_color/PI)*N.y*overhead_lux*exposure`.

7. **`surface.wesl` → `drops.wesl` rain rings — `0.34–0.75 ms` | Certain**
   - `surface.wesl:404-411`, `drops.wesl:27-81`, `golden.look.ron:9` `[read]`: Wet deck `<20 m` (`fine<=0.03`) runs **4 layers** × 2 PCG hashes, `cos`, `2×exp`, `3×smoothstep` (~140 ALU, ~16 SFU/px).
   - **Test / Fix:** `without rings of drops` (`-0.34 to -0.75 ms` `[read]` `24/p5,7`, `26/p1,3`). Gate on `wettest>0.15`, `fine<=0.015` (~9 m), `2` layers when `rain<0.5`.

## 3. Bucket 4 Summary (`2560×1440` `Medium`, `1707×960`, `Overcast`, `deck`)

| Pass / Component `[read]` | Res | Per-Pixel Work | Measured Split (`mac/speed-results`) |
|---|---|---|---|
| `gleam::draw` (`gleam.rs:74`) | `1707×960` | `26.2 MB` copy, `5–102` depth, `3` cube/color | **`1.05–1.86 ms`** (`16/p5`,`13/p2`,`17/p3`) |
| `haze::draw` (`haze.rs:134`) | `1707×960` | `26.2 MB` blend, `2–3×` cube, `152` hashes | **`0.54–1.36 ms`** (`25/p1,2`,`26/p2,3`) |
| Leaked SSAO (`gputime.rs:160`) | `1707×960` | `5`-mip depth, `6` taps, normal, denoise | **`0.48–1.35 ms`** (`24/p5,6`,`15/p2`) |
| 3D noise (`noise.rs:12`) | `1707×960` | `5–9` (deck) to `18–20` (sails) 3D taps | **`0.83–0.90 ms`** (`15/p2`,`26/p1`) |
| `roofed()`+`from_above()` (`surface.wesl:60`) | `1707×960` | `4` `mat4×4`, `4` loads, duplicate GGX | **`0.38–0.75 ms`** (`17/p1,2,6`,`26/p1,3`) |
| `drops.wesl` rings (`drops.wesl:27`) | `1707×960` | `4` layers × `2` hashes, `cos`/`2×exp` | **`0.34–0.75 ms`** (`24/p5,7`,`26/p1,3`) |
| Ship PBR (`8×` aniso/`-1.585`) + fixed | `1707×960` | `3–4` `2048²` aniso, `2` IBL cubes, sail 2nd lobe | **`0.47 ms`** IBL, **`3.05 ms`** ships (`15/p2`), **`1.15 ms`** tiny (`15/p4`) |
| Leaked `mirror` + `film`/`spray` | `853×480`/`1707×960` | `36k–145k` tris (`20–80` draws), `film.wesl` | **`0.02–0.14 ms`** film/spray (`15/p2`), mirror noise (`30/p1`) |
