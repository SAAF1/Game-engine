# Wood That Looks Orange and Clean, Clouds That Look Dirty

Matched measurements of four engine captures (`03-deck-at-sunset`, `12-deck-in-rain`, `01-noon-breeze`, `clouds` `after` panel) against four 1:1 photographic references (`pictures/j/01..04`, `[seen]`), paired with cooker and shader audits.

## Highest-Impact Number Fixes (Try First)

| Fix | File:Line | Current → Try | Gain |
|---|---|---|---|
| Orange mast & hull | `tools/cooker/src/detail.mjs:340` | `'spar/mast'`: `[0.88,0.60,0.32]`→`[0.56,0.52,0.44]`; `'spar/side'`: `[0.80,0.62,0.34]`→`[0.64,0.56,0.42]` | Mast rain Sat `51%→~18%`, `R/B` `2.05→~1.25` |
| Warm spar & gloss | `assets/surfaces/spar.surface.json:21-28` | `tint:[1.5,1.35,0.98]`→`[1.05,1.04,1.02]`, `sat:0.42`→`0.25`, `rough:[0.2,1.0]`→`[0.55,1.0]` | Ends double-warming; dry rough `0.56→0.75` |
| Silvering bug | `crates/eng-bevy/src/surface/surface.wesl:268` | `grey*vec3(1.18,1.0,0.84)`→`grey*vec3(0.96,0.99,1.04)` | Aged planks bleach cool silver, not tan |
| Deck tint & spread | `assets/surfaces/deck.surface.json:27-35` | `tint:[2.6,2.35,1.95]`→`[2.25,2.20,2.10]`, `sat:1.0`→`0.55`, `var:0.28`→`0.42` | Removes yellow rain cast; lifts contrast |
| Dirty low clouds | `crates/eng-bevy/src/cinema/haze.wesl:128-129` | Belly `(0.52,0.55,0.68)`→`(0.76,0.82,0.94)`; un-tinted `horizon()`; sun-driven top + Beer-Powder | Clean slate bellies; luminous ivory tops |
| Warm sky & tone | `tools/sky-cooker/skies.ron:29`; `assets/looks/sea.look.ron:13-14` | `tint:(1.14,1.0,0.84)`→`(1.05,1.0,0.93)`; `tone:Neutral`→`Film`, `sat:1.08`→`1.00`, `contrast:1.25`→`1.15` | Clean roll-off on clouds & sunset bulwarks |
| Rain sky & tar rope | `assets/looks/sea.look.ron:8`; `detail.mjs:341` | `ev100:10.75`→`10.45`, `contrast:1.45`→`1.25`; `'rope/tarred':[0.16,0.12,0.09]`→`[0.075,0.072,0.070]` | Rain sky `Y 175→~210`; black rigging |

## 1. Exact Measured Gaps (Ours / `j/01..04`)

Verified crops (`Y` = Rec.709 luma `0–255`, `C90-10` = `p90−p10` contrast, `R/B` = warmth, `Lab` = D65 `a*,b*`):

| Region | sRGB `(R,G,B)` | Hue° | Sat% | `Y` | `C90-10` | `R/B` | Lab `(a*,b*)` |
|---|---:|---:|---:|---:|---:|---:|---:|
| Planks sunset mid | `(51,52,52)`/`(99,88,80)` | 174/25 | 2.9/19.0 | 51.8/89.9 | 27.4/62.3 | 0.97/1.23 | `(-0.6,-0.1)`/`(+3.1,+6.1)` |
| Planks rain mid | `(76,73,66)`/`(101,98,94)` | 42/29 | 12.8/6.5 | 73.4/98.0 | 55.4/98.8 | 1.15/1.07 | `(-0.1,+4.5)`/`(+0.9,+2.4)` |
| Planks rain wet | `(77,74,66)`/`(86,80,75)` | 43/30 | 14.8/13.1 | 74.1/80.8 | 42.1/102.2 | 1.17/1.15 | `(-0.2,+5.4)`/`(+1.5,+4.4)` |
| Mast spar rain | `(105,74,51)`/`(74,68,61)` | 26/35 | **51.3/17.8** | 78.9/68.8 | 24.7/49.7 | **2.05/1.22** | `(+9.8,+18.9)`/`(+0.9,+5.4)` |
| Mast spar sunset | `(82,66,51)`/`(78,69,62)` | 29/26 | **37.8/20.5** | 68.1/70.1 | 13.9/47.0 | **1.61/1.26** | `(+4.3,+11.7)`/`(+2.4,+5.6)` |
| Red bulwark sun | `(148,76,39)`/`(148,81,50)` | 21/19 | **73.9/66.4** | 88.6/92.7 | 71.9/75.8 | **3.84/2.98** | `(+27.0,+34.6)`/`(+25.3,+30.3)` |
| Tar hull noon | `(45,47,50)`/`(62,61,62)` | 221/303 | 10.9/1.8 | 46.4/61.3 | 58.2/45.4 | 0.89/1.00 | `(+0.4,-2.8)`/`(+0.8,-0.5)` |
| Tarred rope sun | `(50,40,27)`/`(48,35,23)` | 32/30 | 45.6/52.0 | 40.9/36.9 | 17.7/26.2 | 1.84/2.08 | `(+2.9,+9.8)`/`(+3.9,+9.9)` |
| Sail rain wet | `(99,93,74)`/`(127,119,103)` | 45/41 | **25.5/19.1** | 92.6/119.8 | 81.6/92.5 | 1.34/1.24 | `(-0.9,+11.6)`/`(+0.1,+9.9)` |
| Cloud top (`clouds`) | `(200,165,137)`/`(215,196,177)` | 27/29 | **31.5/17.7** | 170.8/198.3 | 36.4/51.0 | **1.46/1.21** | `(+8.7,+19.4)`/`(+3.9,+11.8)` |
| Cloud belly (`clouds`) | `(158,151,148)`/`(145,150,159)` | **19/217** | 6.6/8.6 | 152.5/149.6 | 40.1/31.9 | **1.07/0.91** | **`(+2.2,+2.7)`/`(-0.1,-5.0)`** |
| Low cloud (`clouds`) | `(145,136,137)`/`(173,170,167)` | **355/25** | 5.9/3.6 | **138.0/170.2** | 26.5/26.7 | 1.06/1.04 | `(+3.4,+0.8)`/`(+1.0,+1.8)` |
| Overcast sky rain | `(170,176,179)`/`(205,212,219)` | 197/210 | 5.0/6.4 | **174.8/211.2** | 33.0/29.1 | 0.95/0.94 | `(-1.7,-2.1)`/`(-1.1,-4.3)` |

## 2. Root Causes in Code & Assets

### Why Wood Looks Orange and Clean
Running `assets/surfaces/scans/*_diff.webp` through `grade()` (`tools/cooker/src/surfaces.mjs:57-62`) and glTF `baseColorFactor` (`tools/cooker/src/detail.mjs:338-341`) proves the orange cast is baked into two stacked linear multipliers before lighting runs:

1. **Stacked orange tints on spars & paint:** `oak_wood_planks_diff.webp` is already warm (`Sat 48.5%`, `R/B=1.94`). `spar.surface.json:21-25` multiplies it by `tint:[1.5,1.35,0.98]` (`R/B=1.56`), then `detail.mjs:340` multiplies again by `'spar/mast':[0.88,0.60,0.32]` and `'spar/side':[0.80,0.62,0.34]`, driving mast albedo to **Sat `61.0%`, `R/B=2.57`**—so masts glow carrot-orange even in rain (`Sat 51.3%` vs `17.8%`). Likewise `'painted/red':[0.40,0.085,0.06]` (Sat `62.9%`) under sunset sun `(1.65,0.89,0.21)` (`skies.ron:17`) + `Tone::Neutral` (`TonyMcMapface`, `cinema/mod.rs:516`) + `saturation:1.08` pushes sunlit bulwarks to `R/B=3.84`. Update `detail.mjs:340-341`: `'spar/mast':[0.56,0.52,0.44]`, `'spar/side':[0.64,0.56,0.42]`, `'painted/red':[0.30,0.095,0.085]`, `'painted/ochre':[0.48,0.38,0.24]`, `'rope/tarred':[0.075,0.072,0.070]` (currently `Sat 67.6%`, `R/B=3.08`).
2. **Inverted silvering shader + warm deck cook:** `wood_planks_grey_diff.webp` is neutral (`Sat 9.7%`, `R/B=1.11`), yet `deck.surface.json:27-30` tints it yellow (`[2.6,2.35,1.95]`, `Sat 20.8%`), and `surface.wesl:268`—commented `"some go silver"`—blends toward warm tan `grey*vec3(1.18,1.0,0.84)`. Flip line 268 to `vec3(0.96,0.99,1.04)` and `deck.surface.json` `wearColor` to `[0.46,0.45,0.43]`.
3. **Plastic gloss & flat deck contrast:** `spar` cooked roughness averages `0.555` (raw `0.443` in `[0.2,1.0]`); raise `spar.surface.json:26-28` to `[0.55,1.0]` (mean `0.75`). On decks, `CORNERS_IN_SUN=0.7` (`surface.wesl:108,439`) + `contrast:1.25` (`cinema/mod.rs:538`) crushes shaded planks (`Y 51.8` vs `89.9`) and halves `C90-10` (`27.4` vs `62.3` sunset; `42.1` vs `102.2` rain). Try `CORNERS_IN_SUN=0.45`, `tone:Film` (`AgX`), `contrast:1.15`, `saturation:1.00`, `canvas.surface.json` `tint:[2.0,1.92,1.72]`, and lighter sail grime (`surface.wesl:418,426`: `0.62→0.76`, `0.85→0.94`).

### Why Clouds Look Dirty
Scanned HDRI skies (`low_sun`, `noon`) already match real sky hue (`sunset` belly `R/B 0.87` vs `0.88`; `noon` top `0.87` vs `0.87`, softer contrast `25.5` vs `46.0`). Dirty clouds come from **two code paths**:

1. **Procedural `low_clouds()` (`crates/eng-bevy/src/cinema/haze.wesl:103-132`, seen in `clouds.jpg` `after`):** Line `129` multiplies `horizon(away)`—already stacking `golden_warm` `tint:(1.14,1.0,0.84)` (`skies.ron:29`) with `haze_tint:(1.08,0.97,0.93)` (`golden-left.look.ron:5`) = `(1.23,0.97,0.78)`—by dark belly `vec3(0.52,0.55,0.68)`, yielding `(0.64,0.53,0.53)`: **pink-brown mud** (`Hue 19°/355°`, `Lab a* +2.2..+3.4`) instead of cool slate (`Hue 217°`, `R/B 0.91`, `b* -5.0`). Sunlit tops `(2.6,1.95,1.3)` hit `R/B=3.17` salmon (`Sat 31.5%` vs `17.7%`, `Y 171` vs `198`), and stay hardcoded orange in `Overcast` (`golden.look.ron:8`). Line `128` also subtracts `-0.8*thick` linearly without multi-scattering (`ω₀≈0.999`) or forward-scatter (`dot(away,terms.air.sun)` unused). **Fix `haze.wesl:128-130`:** un-tint `horizon()` for clouds; add dual-octave Beer-Powder `ms=max(exp(-3.2*thick),0.38*exp(-0.75*thick))` and HG rim `0.35/pow(1.49-1.4*dot(away,terms.air.sun),1.5)`; blend cool belly `(0.76,0.82,0.94)` to sun-driven top `mix(vec3(1.35),vec3(1.85,1.62,1.35),warmth)`; soften `skies.ron:29` to `(1.05,1.0,0.93)`.
2. **Dark overcast (`12-deck-in-rain`):** `skies.ron:54` (`cloud_contrast:1.35`) + `sea.look.ron:8` (`ev100:10.75`, `contrast:1.45`) pulls rain sky to `Y=174.8` vs `211.2`. Try `cloud_contrast:1.15`, `ev100:10.45`, overcast `contrast:1.25`.

## 3. Deck Wear & Use — Top 3 Highest-Impact, Lowest-Cost Cues

| Rank | Cue | Impact / Cost | Engine Hook |
|---:|---|---|---|
| **#1** | **Pitch-black caulk seams & bevel relief** | Highest / **~5 ALU, 0 B VRAM** | `surface.wesl:442-443`: pitch floor `0.025`, `smoothstep(0.25,0.55,corner)`, tar `rough=mix(rough,0.32,gap)` (closes 2× contrast gap) |
| **#2** | **Plank-to-plank silvering & rough jitter** | High / **~4 ALU, 0 B VRAM** | `surface.wesl:265-270`: cool `(0.96,0.99,1.04)`, `rough+=(fract(piece*11.3)-0.5)*0.18`, deck `variation:0.42` |
| **#3** | **Per-ship traffic lanes & dry salt rim** | High / **1 tap, 64 KB/ship** (`256²` RGBA8) | Reuse `roofs` `at.xz` (`surface.wesl:64`) in widened ship map (`SPEED-IDEAS.md:559`): `R`=foot-traffic (`+14%` silver, `rough-0.16`), `G`=dry waterway salt (`+15%` chalk × `1-wet`); `B`/`A` free for burnt/holed |
| #4 | Ironwork rust streaks below bolts/ports | Medium / bake cost | Bake iron-proximity into `uv_b` in `detail.mjs` driving `runs*patina` (`surface.wesl:336`) |
| #5 | Separate wet/oil decals | Low–Med / extra draws | Largely covered by `WetPlaces` (`wet.rs`) + #3 |
