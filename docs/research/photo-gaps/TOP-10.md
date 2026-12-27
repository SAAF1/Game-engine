# Top 10 Proven Ocean Gaps (Ranked by Single-Variable Ablation Impact)

> **Method:** Across all 12 engine renders (`docs/pictures/2026-12-27-photo-gaps/01`–`12`), Threads 1–3 remade each shot 3× as a photograph with the same camera, ship, light, wind, wave height, and weather, checked every 3/3-consistent difference against real oceanography/optics literature, audited `HEAD` (`claude/relaxed-mccarthy-flg182`) plus `origin/night/{look,shore,splash,rain}`, and proved impact by changing **one variable at a time** on our exact engine screenshots (Step 5).
>
> **How this joins the five threads:** Recurring gaps found independently across multiple threads are merged below into **10 distinct, non-overlapping proven gaps**. Unproven, 1-of-3, and low-impact differences were dropped (see [What Step 5 Dropped](#what-step-5-dropped)). Supporting files: [pairs-1.md](pairs-1.md) (`01`–`04`), [pairs-2.md](pairs-2.md) (`05`–`08`), [pairs-3.md](pairs-3.md) (`09`–`12`), [NEVER-ASKED.md](NEVER-ASKED.md) (Part B sailor-day blind spots + Part C motion timescales in seconds), and `docs/research/speed-brainstorm/ROUND10.md` on `gemini/speed-brainstorm`.
>
> **Measurement convention:** Every programmatic metric below was verified directly in Python/Pillow at **exact matched resolution** (ablation resized to original's pixels) using sRGB luminance $Y = 0.2126 R + 0.7152 G + 0.0722 B$, mean pixel gradient $\text{grad} = \tfrac{1}{2}(\overline{|\Delta_x Y|} + \overline{|\Delta_y Y|})$, foam edge gradient $\text{foam\_grad}$ (mean gradient on pixels with $Y > 0.55$), and bright-pixel Laplacian $\text{blap}$ (mean $|4Y - \sum Y_{\text{4-nbr}}|$ on pixels with $Y > 0.70$). **No millisecond estimates appear anywhere in this report.**

---

## Executive Ranking

| Rank | Proven Gap | Status | Pictures Showing It | Single-Fix Proof |
|---:|---|---|---|---|
| **1** | Open-sea whitecaps smear into bloated ovals & far-sea foam slabs | **Broken** | `04`, `05`, `06`, `09`, `10`, `11` | [3-ablate-far-sea-foam.jpg](3-ablate-far-sea-foam.jpg), [1-ablate-whitecaps.jpg](1-ablate-whitecaps.jpg), [2-ablate-whitecaps.jpg](2-ablate-whitecaps.jpg) |
| **2** | Missing capillary & short wind-chop micro-facets (waxy swells) | **Too weak + Broken** | `01`, `02`, `03`, `04`, `05`, `06`, `09`, `11` | [3-ablate-micro-chop.jpg](3-ablate-micro-chop.jpg), [2-ablate-microchop.jpg](2-ablate-microchop.jpg), [1-ablate-chop.jpg](1-ablate-chop.jpg) |
| **3** | Flat milky wave troughs & energy-violating `FAR_LIGHT` lift | **Broken + Too weak** | `01`, `02`, `04`, `05`, `09`, `11` | [1-ablate-troughs.jpg](1-ablate-troughs.jpg), [1-ladder-2.jpg](1-ladder-2.jpg) |
| **4** | Smeared GGX sun-path sheet (`02`) & missing sunset glitter column (`03`) | **Missing + Broken** | `02`, `03` | [1-ablate-glitter.jpg](1-ablate-glitter.jpg), [1-ablate-sunset-glitter.jpg](1-ablate-sunset-glitter.jpg) |
| **5** | Muddy-beige impact splashes & wispy/spiky bow-wave collars | **Broken + Too weak** | `11`, `09`, `05`, `01`, `02` | [3-ablate-splash-core.jpg](3-ablate-splash-core.jpg), [3-ablate-bow-collar.jpg](3-ablate-bow-collar.jpg), [2-ablate-hull-waterline.jpg](2-ablate-hull-waterline.jpg) |
| **6** | Smooth rubbery shore-breaker curl with no plunge boil or crest spray | **Missing + Broken** | `07`, `08` | [2-ablate-breaker-plunge.jpg](2-ablate-breaker-plunge.jpg) |
| **7** | Muddy swash sheet & alpha-smeared shingle edge (no mirror backwash) | **Broken + Too weak** | `07`, `08` | [2-ablate-swash-mirror.jpg](2-ablate-swash-mirror.jpg), [2-ablate-shingle-contact.jpg](2-ablate-shingle-contact.jpg) |
| **8** | Water on deck reads as cold opaque blue-grey frost/snow | **Broken + Missing** | `10` | [3-ablate-deck-clear-water.jpg](3-ablate-deck-clear-water.jpg) |
| **9** | Faint grey-blue/flat-white distant shore surf & dim aerated shallows | **Too weak + Missing** | `04`, `05`, `06` | [2-ablate-distant-surf.jpg](2-ablate-distant-surf.jpg), [1-ablate-shore-surf.jpg](1-ablate-shore-surf.jpg) |
| **10** | Rain-drenched deck looks nearly dry (lacks dark wood & mirror puddles) | **Too weak** | `12` | [3-ablate-wet-deck-puddles.jpg](3-ablate-wet-deck-puddles.jpg) |

---

## The 10 Proven Gaps (Full Audit)

### 1. Open-sea whitecaps smear into bloated ovals and horizontal far-sea foam slabs
- **What one sees:** Across elevated, distant, and deck-rail windy views (`04`, `05`, `06`, `10`), whitecaps turn into soft, airbrushed cream ovals or wide yellow-white horizontal stripes stretching to the horizon—never sparse, sharp-edged breaking crests and thin lacy foam rafts.
- **Status & code (`broken`):**
  - `crates/eng-bevy/src/water/water.wesl:1105` `[read]`: `const CAPS: f32 = 0.8;` lowers the Gaussian breaking threshold by 20%, inflating breeze whitecap counts ~3–5×.
  - `crates/eng-bevy/src/water/water.wesl:1871-1877` `[read]`: `let soft = 0.6 + sqrt(lost); breaking = min(1.35 * smoothstep(-soft, soft, mixed - CAPS * sea.whitecaps), 0.72);` widens the symmetric `smoothstep` with distance (`water.unseen`), lifting sub-threshold distant troughs into pale slabs (and `origin/night/rain:water.wesl:1818` `[read]` widens `soft` even further to `1.0 + sqrt(lost)` while dropping `CAPS`).
  - `crates/eng-bevy/src/water/water.wesl:1282-1286` `[read]`: `foam()` adds a second grazing blur (`soft = 0.09 + 1.7 * sqrt(...)`) plus a 30% grey halo (`veil = 0.3 * smoothstep(-0.4, 0.05, over)`). *(Related motion gap in [NEVER-ASKED.md](NEVER-ASKED.md): open-sea Stage B foam also has `0.0 s` persistence instead of decaying over $\tau \approx 3.5\text{–}4.5\text{ s}$.)*
- **Real source:** `[read]` Monahan & O'Muircheartaigh 1980 ([JPO 10(12)](https://journals.ametsoc.org/view/journals/phoc/10/12/1520-0485_1980_010_2094_opldoo_2_0_co_2.pdf)); Salisbury et al. 2013 ([JGR Oceans](https://eprints.whiterose.ac.uk/id/eprint/77830/1/Salisbury_2013_JGR_jgrc20436.pdf)): active Stage-A breaking lips are compact and sharp-edged while Stage-B plumes are sparse lacy rafts; even in a gale, fractional whitecap area is only a few percent, never merged horizon slabs.
- **Pictures (before → single fix):**
  - Deck far sea: [10-water-on-deck.jpg](../../pictures/2026-12-27-photo-gaps/10-water-on-deck.jpg) → [3-ablate-far-sea-foam.jpg](3-ablate-far-sea-foam.jpg)
  - Elevated breeze: [04-evening-from-above.jpg](../../pictures/2026-12-27-photo-gaps/04-evening-from-above.jpg) → [1-ablate-whitecaps.jpg](1-ablate-whitecaps.jpg)
  - Far ship & storm: [06-far-ship.jpg](../../pictures/2026-12-27-photo-gaps/06-far-ship.jpg) → [2-ablate-whitecaps.jpg](2-ablate-whitecaps.jpg); [05-storm-from-above.jpg](../../pictures/2026-12-27-photo-gaps/05-storm-from-above.jpg) → [2-ladder-1.jpg](2-ladder-1.jpg)
- **How a program can measure it:**
  - `10` far-sea-right ROI (`x:0.76..1.00, y:0.37..0.56`): fraction of bright foam pixels `Y > 0.55` is **19.8%** in ours vs **1.2%** repaired (`Y > 0.70`: **6.9% → 0.0%**), `R/B` shifts from yellowed **1.08** to blue-green **0.78**, and `foam_grad` sharpens **0.075 → 0.100** (`+33%`).
  - `05` far-right ROI (`x:0.75..0.99, y:0.30..0.75`): `foam_grad` sharpens **0.075 → 0.105** (`+40%` in `2-ladder-1.jpg`); `04` right-sea ROI (`x:0.68..0.99, y:0.42..0.95`): `foam_grad` **0.040 → 0.050** (`+25%`) and `p10/p90` deepens **0.33 → 0.23**.
  - **Gate:** On windy distant sea, keep `frac(Y > 0.70) <= 0.03` (no merged horizon slabs) AND `foam_grad >= 0.095` (sharp edges, no airbrushed ovals).
- **Seas where it shows:** Breeze, strong wind/whitecaps, storm, far ship, deck-level open sea (`OCEAN.md` rows 2–4).

---

### 2. Missing high-frequency capillary and short wind-chop micro-facets (smooth, waxy swells)
- **What one sees:** Near, mid, and far swells read as smooth greased plastic or airbrushed wax hills instead of water packed with crisp `5 cm–1 m` wind-chop facets breaking sky reflections into lively texture all the way to the horizon.
- **Status & code (`too weak` + `broken`):**
  - `crates/eng-bevy/src/water/ripples.rs:23-25, 79` `[read]`: finest ripple tile stops at `0.08 m` on `128×128`, dumping `TOO_SHORT = 0.2` (20% of Cox–Munk variance) into uniform smooth `roughness`; line `188-189` narrows cross-wind spread via `0.35 + 1.73 * along^4` (reverted on `origin/night/rain:ripples.rs:184`, `[read]`).
  - `crates/eng-bevy/src/water/water.wesl:1173-1196, 1924` `[read]`: `textureSampleGrad` rapidly mip-averages tiles `2` and `3` into smooth `out.hidden` roughness within tens of metres, and `mirror = sqrt(sqrt(sea.roughness + 2.0 * ...))` turns that variance into a broad matte blur. *(Caution: `origin/night/rain` also removes the `1.3×/1.5×` short-ripple slope boost at `1176-1181` without adding finer capillary facets.)*
- **Real source:** `[read]` Cox & Munk 1954 ([JOSA 44(11)](https://opg.optica.org/josa/fulltext.cfm?uri=josa-44-11-838&id=50986); [Ocean Optics Web Book](https://www.oceanopticsbook.info/view/surfaces/cox-munk-sea-surface-slope-statistics)) and Bruneton, Neyret & Holzschuch 2010 ([CGF](https://www.researchgate.net/publication/40837615_Real-time_Realistic_Ocean_Lighting_using_Seamless_Transitions_from_Geometry_to_BRDF)): short gravity and capillary waves (`1 cm–1 m`) carry a huge fraction of total ocean slope variance and drive surface crispness across distance.
- **Pictures (before → single fix):**
  - Open choppy sea: [11-splashes.jpg](../../pictures/2026-12-27-photo-gaps/11-splashes.jpg) → [3-ablate-micro-chop.jpg](3-ablate-micro-chop.jpg)
  - Storm foreground: [05-storm-from-above.jpg](../../pictures/2026-12-27-photo-gaps/05-storm-from-above.jpg) → [2-ablate-microchop.jpg](2-ablate-microchop.jpg)
  - Noon breeze: [01-noon-breeze.jpg](../../pictures/2026-12-27-photo-gaps/01-noon-breeze.jpg) → [1-ablate-chop.jpg](1-ablate-chop.jpg)
- **How a program can measure it:**
  - `11` open-sea-right ROI (`x:0.62..0.98, y:0.44..0.85`): mean pixel luminance gradient `grad` is **0.0111** in ours vs **0.0330** repaired (**3.0×** in `3-ablate-micro-chop.jpg`; **4.0×** in 3 remakes), while `p10/p90` deepens **0.58 → 0.36**.
  - `01` near-sea ROI (`x:0.02..0.45, y:0.62..0.95`): `grad` jumps **0.0258 → 0.0343** (`+33%` in `1-ablate-chop.jpg`; `1.70×` near and `3.56×` far in 3 remakes).
  - **Gate:** On non-calm open-sea ROIs, require `grad >= 0.030` (matched 720p/480p scale) instead of `0.011–0.026`.
- **Seas where it shows:** Every wind-driven sea — breeze, strong wind, storm, evening, morning, hull close-ups (`OCEAN.md` rows 2–5).

---

### 3. Flat, milky wave troughs and energy-violating `FAR_LIGHT` sky-reflection lift
- **What one sees:** Wave hollows and shaded wave backs look washed-out, milky, and weightless—especially in mid-distance—instead of deep dark blue-green troughs contrasting sharply against sky-lit wave flanks.
- **Status & code (`broken` + `too weak`):**
  - `crates/eng-bevy/src/water/water.wesl:1101, 1204, 1941` `[read]`: `const FAR_LIGHT: f32 = 1.45;` and `out.open = clamp(mix(0.9, FAR_LIGHT, coarse) + HOLLOW * short + coarse * wave, 0.3, mix(1.1, 2.4, coarse))` multiplies `pbr.specular_occlusion` up to **2.4×** (> 1.0 violates energy conservation!) while clamping trough sky visibility no lower than `0.3`. *(Note: `origin/night/rain` deleted both `FAR_LIGHT` and `HOLLOW`, fixing the >1.0 lift but leaving zero physical trough masking.)*
  - `crates/eng-bevy/src/water/water.wesl:1310-1316` `[read]`: `facing()` rounds back-facing normals (`sqrt(toward^2 + 0.02)`) and lifts grazing reflection rays (`sqrt(mirrored.y^2 + 0.002)`), brightening steep troughs facing the camera.
- **Real source:** `[read]` Bruneton, Neyret & Holzschuch 2010 ([CGF](https://www.researchgate.net/publication/40837615_Real-time_Realistic_Ocean_Lighting_using_Seamless_Transitions_from_Geometry_to_BRDF)): steep wave troughs experience geometric Smith shadowing/masking of sky reflections and low normal-incidence Fresnel (`F0 ≈ 2%`), revealing dark deep-water radiance.
- **Pictures (before → single fix & ladder tipping point):**
  - Noon troughs: [01-noon-breeze.jpg](../../pictures/2026-12-27-photo-gaps/01-noon-breeze.jpg) → [1-ablate-troughs.jpg](1-ablate-troughs.jpg)
  - Morning shaded sea (tipping point): [02-morning-into-the-sun.jpg](../../pictures/2026-12-27-photo-gaps/02-morning-into-the-sun.jpg) → [1-ladder-2.jpg](1-ladder-2.jpg) (stacking troughs onto chop+glints is the exact point `02`'s open sea stops looking like a game)
- **How a program can measure it:**
  - `02` shaded-right sea ROI (`x:0.65..0.98, y:0.68..0.96`): trough-to-crest ratio `p10/p90` is **0.48** in ours vs **0.26** repaired (`1-ladder-2.jpg`), and dark water fraction (`Y < 0.15`) jumps **3.8×** (**7.5% → 28.3%**).
  - `01` near-sea ROI (`x:0.02..0.45, y:0.62..0.95`): `p10/p90` drops **0.43 → 0.38**, median `p50` drops **0.465 → 0.344**, and dark fraction (`Y < 0.15`) jumps **3.2×** (**1.9% → 6.1%** in `1-ablate-troughs.jpg`).
  - **Gate:** Non-sun-path sea `p10/p90` should sit in `0.25–0.40` (ours sits at `0.43–0.58`), with `specular_occlusion` strictly clamped `<= 1.0`.
- **Seas where it shows:** All sunlit, breezy, evening, and storm open seas (`OCEAN.md` rows 1–4).

---

### 4. Smeared GGX sun-path sheet (`02`) and missing discrete pinhole sun glitter (`03`)
- **What one sees:** Looking into morning sun (`02`), the sun path merges into a blown-out molten-tin metallic smear with no dark water between sparkles. Looking into low sunset (`03`), the broad roughness erases the shimmering golden glitter column down to half a dozen stray dashes.
- **Status & code (`missing` + `broken`):**
  - `crates/eng-bevy/src/water/water.wesl:1924-1926, 1942` `[read]`: `let mirror = sqrt(sqrt(sea.roughness + 2.0 * (water.hidden + fallen.hidden)));` feeds a single smooth isotropic GGX lobe. Even at 0 m in a breeze (`sea.roughness ≈ 0.0129`), the 4th root forces `perceptual_roughness >= 0.34`, rising to `0.55–0.65` mid-distance—guaranteed to smear the `0.53°` solar disc into a wide sheet in `02` and crush low-sun sparkles in `03`. No discrete micro-facet glint evaluation exists.
- **Real source:** `[read]` Cox & Munk 1954 ([Ocean Optics Web Book](https://www.oceanopticsbook.info/view/surfaces/cox-munk-sea-surface-slope-statistics)); Ross et al. 2005 ([JOSA A 22(11)](https://www.researchgate.net/publication/7467199_Detailed_analytical_approach_to_the_Gaussian_surface_bidirectional_reflectance_distribution_function_specular_component_applied_to_the_sea_surface)): real sun glitter is thousands of discrete pinhole reflections of the `0.53°` solar disc on stochastically tilted facets separated by dark unlit troughs.
- **Pictures (before → single fix):**
  - Morning into sun: [02-morning-into-the-sun.jpg](../../pictures/2026-12-27-photo-gaps/02-morning-into-the-sun.jpg) → [1-ablate-glitter.jpg](1-ablate-glitter.jpg)
  - Sunset glitter column: [03-deck-at-sunset.jpg](../../pictures/2026-12-27-photo-gaps/03-deck-at-sunset.jpg) → [1-ablate-sunset-glitter.jpg](1-ablate-sunset-glitter.jpg)
- **How a program can measure it:**
  - `02` sun-path ROI (`x:0.00..0.35, y:0.58..0.96`): blown-out area (`Y > 0.85`) drops in half from **55.6%** to **27.6%**, while `grad` doubles (**0.0285 → 0.0568**) and bright-pixel Laplacian `blap` nearly doubles (**0.071 → 0.137**)—proving discrete sparks with dark water between them (`p10/p90` **0.58 → 0.44**).
  - `03` sunset-column ROI (`x:0.62..0.82, y:0.44..0.56`): `frac(Y > 0.55)` jumps **2.4×** (**14.7% → 35.3%**), `frac(Y > 0.85)` jumps **3.0×** (**2.9% → 8.8%**), and `p95` climbs **0.736 → 0.908**.
  - **Gate:** In a direct sun path, keep `frac(Y > 0.85) <= 0.40` AND `blap >= 0.12` (broken sparkle points, not a flat white sheet).
- **Seas where it shows:** Any backlit/sun-facing sea (breeze, morning, sunset, calm) and directly unlocks night moonpath & lantern glitter (`OCEAN.md` rows 1, 2, 9).

---

### 5. Muddy-beige impact splashes and wispy/spiky bow-wave collars lacking crisp droplets, frothy mass & turquoise aeration
- **What one sees:** Impact plumes (`11`) look like a fuzzy muddy-beige dust cylinder rather than a dazzling white erupting water crown breaking into sharp sparkling droplets over a pale turquoise bubble crater. Bow waves (`09`, `05`, `01`, `02`) look like thin grey-blue wisps or jagged vertical paper "petals" detached from dry hull planks instead of a dense sunlit frothy waterline collar with a wider dark hull shadow beneath.
- **Status & code (`broken` + `too weak`):**
  - `origin/night/splash:crates/eng-bevy/src/water/drops.wesl:482-492` `[read]`: `cluster()` biases normals upward (`+ vec3(0.0, 0.5, 0.0)`), dims `white` to `0.40..0.84` then multiplies by `mix(0.65, 1.0, through)`, sets `rough = 1.0`, and puts translucency glow strictly on `pow(toward, 8.0)`—which collapses to ~`0` under side lighting (`11`), turning aerated whitewater muddy tan! `HEAD:water.wesl:2324-2333` `[read]` similarly caps spray at `0.75`, `roughness = 1.0`, `reflectance = 0.0`, `pow(toward, 6.0)`.
  - `crates/eng-bevy/src/water/water.wesl:2114-2122` `[read]`: `curl_at()` generates vertical sawtooth `round = (1.0 - across*across)*(1.0 + torn)` foam-only spikes ("petals") with zero surface displacement (untouched by `origin/night/splash`).
  - `crates/eng-bevy/src/water/water.wesl:1900, 1945` `[read]`: `milky` bubble tint caps at dark `vec3(0.08, 0.15, 0.145)` (killing turquoise impact craters and bow aeration), and hull shadow darkening `smoothstep(0.0, 0.6, ships.distance)` stops at `0.6 m` (too narrow from mid/aerial angles). *(Motion check in [NEVER-ASKED.md](NEVER-ASKED.md): main-branch spray dies in `0.35–1.10 s`, and wakes hard-cut at `34 s`.)*
- **Real source:** `[read]` Koepke 1984 ([Applied Optics 23(11)](https://opg.optica.org/fulltext.cfm?uri=ao-23-11-1816)) on high optical reflectance of fresh aerated spray; Piskozub, Stramski, Terrill & Melville 2009 ([Optics Express PDF](https://airsea.ucsd.edu/wp-content/uploads/sites/10/2019/06/2009_Piskozub_et_al-Small_Scale_Effects_of_Underwater_Bubble_Clouds_Optics_Express_Vol_17.pdf)) on bright green-turquoise reflectance shifts from dense underwater bubble clouds; MDPI JMSE 14(5):482 ([link](https://www.mdpi.com/2077-1312/14/5/482)) on plunging bow-breaker vortex bubble collars.
- **Pictures (before → single fix):**
  - Impact splash (#1 single leap in Thread 3): [11-splashes.jpg](../../pictures/2026-12-27-photo-gaps/11-splashes.jpg) → [3-ablate-splash-core.jpg](3-ablate-splash-core.jpg)
  - Bow into wave: [09-bow-into-a-wave.jpg](../../pictures/2026-12-27-photo-gaps/09-bow-into-a-wave.jpg) → [3-ablate-bow-collar.jpg](3-ablate-bow-collar.jpg) (and ladder [3-ladder-3.jpg](3-ladder-3.jpg))
  - Aerial hull waterline: [05-storm-from-above.jpg](../../pictures/2026-12-27-photo-gaps/05-storm-from-above.jpg) → [2-ablate-hull-waterline.jpg](2-ablate-hull-waterline.jpg); [01-noon-breeze.jpg](../../pictures/2026-12-27-photo-gaps/01-noon-breeze.jpg) → [1-ablate-bow-wake.jpg](1-ablate-bow-wake.jpg)
- **How a program can measure it:**
  - `11` splash-plume ROI (`x:0.43..0.57, y:0.35..0.60`): bright core `frac(Y > 0.70)` jumps **28×** (**1.4% → 40.0%**), `p95` jumps **0.623 → 0.910**, and droplet crispness `grad` jumps **4.5×** (**0.0105 → 0.0472** in `3-ablate-splash-core.jpg`).
  - `09` bow-collar ROI (`x:0.25..0.70, y:0.40..0.62`): `frac(Y > 0.70)` jumps **24×** (**1.1% → 26.0%**), `p95` **0.600 → 0.940** (`3-ablate-bow-collar.jpg`).
  - **Gate:** Sunlit impact/bow plumes must reach `p95 >= 0.85`, `frac(Y > 0.70) >= 0.20`, and `grad >= 0.045` (crisp sunlit white droplets, not fuzzy tan smoke).
- **Seas where it shows:** Along a hull, bow and wake, cannon/debris splashes in every sea (`OCEAN.md` row 5).

---

### 6. Smooth rubbery shore-breaker curl with no aerated plunge boil, ragged lip, or backlit crest spray
- **What one sees:** Close-up breaking shore waves (`07`, `08`) read in 1 second as a smooth matte green silicone tube with painted streaks—missing ribbed concave wall tension, a ragged tearing lip, an explosive turbulent whitewater plunge boil where the lip hits, and wind-torn spray mist backlit off the crest.
- **Status & code (`missing` + `broken`):**
  - `crates/eng-bevy/src/water/breaker.wesl:84-89` `[read]`: `topple()` generates a smooth spline ribbon with zero irregular lip tearing or plunge-impact boil geometry.
  - `crates/eng-bevy/src/water/water.wesl:1850-1852` `[read]`: explicitly suppresses foam across `fall.clear` (`// The falling sheet is clear water. Only its edge is torn to foam`), leaving the wave face eerily smooth.
  - `crates/eng-bevy/src/water/water.wesl:2202-2205` `[read]`: shore spray spawns only on sparse fixed grid `CELL`s (`step(0.84, then.since)`), completely ignoring `fall.lip` and plunge impact. *(Note: `origin/night/shore:water.wesl:1963` `[read]` adds green backlit `backlit` tint `vec3(0.045, 0.13, 0.105)`, helping wave-face color, but still adds zero plunge boil or crest spray.)*
- **Real source:** `[read]` Wang, Yang & Stern 2016 ([JFM](https://www.cambridge.org/core/journals/journal-of-fluid-mechanics/article/highfidelity-simulations-of-bubble-droplet-and-spray-formation-in-breaking-waves/8B26A9EA5D63F43BDC6BA15B2AEA7AC1)); Erinin et al. 2022 ([arXiv:2112.01396](https://arxiv.org/html/2112.01396v2)): plunging jet impact generates secondary splash-ups, tearing ligaments, dense whitewater plunge boil, and wind-blown crest spray droplets.
- **Pictures (before → single fix):**
  - Close shore wave: [07-wave-at-the-shore.jpg](../../pictures/2026-12-27-photo-gaps/07-wave-at-the-shore.jpg) → [2-ablate-breaker-plunge.jpg](2-ablate-breaker-plunge.jpg) (combined with Gap #7 in [2-ladder-3.jpg](2-ladder-3.jpg), shore water stops looking like a game)
- **How a program can measure it:**
  - `07` breaker-crest ROI (`x:0.15..0.60, y:0.25..0.65`): aerated crest whitewater `frac(Y > 0.55)` jumps **33×** (**0.7% → 23.4%** in `2-ablate-breaker-plunge.jpg`; **22.5%** across 3 remakes), and `p95` jumps **0.449 → 0.695**.
  - **Gate:** Active shore-breaker crest ROI must reach `frac(Y > 0.55) >= 0.14` and `p95 >= 0.65` (aerated plunge boil & spray, not a smooth green cylinder).
- **Seas where it shows:** Shore breakers in sunlight and rain (`OCEAN.md` row 7).

---

### 7. Muddy swash sheet and alpha-smeared shingle edge instead of a glossy sky-mirror receding film, raised frothy lip & crisp lace
- **What one sees:** Foreground shore water (`07`) reads as flat muddy grey-brown noise instead of a thin dark sky-mirror receding film edged by a raised frothy white swash lip and crisp porous cellular foam holes. On wet shingle (`08`), water/foam ghosts across cobbles like milky alpha paint instead of pooling crisply around dark glistening wet stones.
- **Status & code (`broken` + `too weak`):**
  - `crates/eng-bevy/src/water/water.wesl:1282-1286, 1841` `[read]`: `foam()`'s `veil = 0.3` and grazing `1.7 * sqrt(...)` blur turn porous swash lace into grey mud, while `edge` is a flat scalar with no raised frothy leading ridge.
  - `crates/eng-bevy/src/water/wet.wesl:95-104` `[read]`: floors wet-beach `perceptual_roughness` at `0.2`, perturbs `pbr.N` by `0.6 * bumps`, cuts distance shine to `0.22` (killing the mirror-like wet sand sky reflection), and paints a separate blurry `noise_at(place, 7.0)` terrain foam smear (`lines 98-99`).
  - `crates/eng-bevy/src/water/water.wesl:1958-1959` `[read]`: fades shallow water via `smoothstep(0.0, 0.02, depth)` over a cobble-blind heightfield while spiking `edge` foam inside that fade band. *(Note: `origin/night/shore:water.wesl:1950` `[read]` suppresses water `bubbles` below `depth < 0.03`, helping the water edge, but `wet.wesl:98-99` smear remains AND `origin/night/shore:water.wesl:1920-1923` `[read]` adds `0.6 * noise(16.0)` pebble bumps into shallow water `slope`, further roughening the receding mirror film!)*
- **Real source:** `[read]` Coastal Wiki ([Swash zone dynamics](https://www.coastalwiki.org/wiki/Swash_zone_dynamics)): collapsed bores form thin supercritical sheets with thick bubbly uprush lips and mirror-smooth backwash films reflecting the sky at grazing Fresnel angles; on coarse shingle, swash percolates rapidly leaving dark glossy wet cobbles and crisp meniscus edges.
- **Pictures (before → single fix):**
  - Sandy swash mirror & lip: [07-wave-at-the-shore.jpg](../../pictures/2026-12-27-photo-gaps/07-wave-at-the-shore.jpg) → [2-ablate-swash-mirror.jpg](2-ablate-swash-mirror.jpg) (stacked with #6 in [2-ladder-3.jpg](2-ladder-3.jpg))
  - Shingle cobble contact: [08-shore-in-rain.jpg](../../pictures/2026-12-27-photo-gaps/08-shore-in-rain.jpg) → [2-ablate-shingle-contact.jpg](2-ablate-shingle-contact.jpg)
- **How a program can measure it:**
  - `07` swash ROI (`x:0.20..0.85, y:0.65..0.98`): lace crispness `grad` jumps **0.0410 → 0.0558** (`+36%`), mirror-vs-foam contrast `p10/p90` deepens **0.45 → 0.33**, and frothy lip/lace `frac(Y > 0.55)` nearly doubles (**10.8% → 20.4%** in `2-ablate-swash-mirror.jpg`).
  - `08` shingle-contact ROI (`x:0.50..0.95, y:0.60..0.98`): `foam_grad` sharpens **0.048 → 0.065** (`+35%`) while dark wet cobbles (`Y < 0.15`) nearly double (**2.4% → 4.3%** in `2-ablate-shingle-contact.jpg`).
  - **Gate:** Swash ROI must hit `grad >= 0.052` and `p10/p90 <= 0.38`; wet shingle contact must hit `foam_grad >= 0.060` without lifting wet-stone darks (`< 0.15 >= 4%`).
- **Seas where it shows:** Sandy beaches, rocky shores, and shingle beaches in all weather (`OCEAN.md` row 7).

---

### 8. Water on deck reads as cold opaque blue-grey frost/snow instead of clear glossy seawater showing warm wet wood + sail/sky reflection
- **What one sees:** Shipped seawater on deck (`10`) looks like opaque icy-blue frost with chalky snow blobs hiding the planks instead of transparent glossy saltwater revealing dark warm oak grain straight through at steep angles, warm golden sail/mast Fresnel reflection at grazing angles, and delicate lacy bubble rings around masts and cannons.
- **Status & code (`broken` + `missing`):**
  - `origin/night/splash:crates/eng-bevy/src/water/aboard_film.wesl:83-93` `[read]`: for clear standing water (`stands = 1.0`, `white = 0.0`), `base_color = 0` and `color.a = hides = mix(0.42, 0.74, deck.soaks)`, masking out up to **74%** of the warm oak planks underneath while painting cold sky-cubemap specular on top! Meanwhile `white` (`lines 71-72, 93`) uses a hard `0.07` threshold at `0.92` alpha, creating opaque snow chunks.
  - `origin/night/rain:crates/eng-bevy/src/cinema/gleam.wesl:123` `[read]` (`if textureLoad(finished, pixel, 0) > textureLoad(depth, pixel, 0) * 1.0001 { return done; }`): SSR explicitly skips shallow water overlays, so deck water can never reflect the sunlit golden sail, mast, or red bulwarks directly overhead—only the cold blue sky cubemap.
- **Real source:** `[read]` Lekner & Dorf 1988 (cited in [2023 Visual Wetness Review](https://eprints.soton.ac.uk/id/eprint/482855/1/2023_VisualWetness_JSS.pdf)) and Jensen, Legakis & Dorsey 1999 ([EGWR PDF](http://graphics.ucsd.edu/~henrik/papers/egwr99/rendering_wet_materials_egwr99.pdf)): clear water has normal-incidence Fresnel `F0 ≈ 2%`, so steep views look straight into darkened, chroma-deepened wet timber while grazing views reflect surrounding geometry (`sails`, `bulwarks`, `sky`).
- **Pictures (before → single fix):**
  - Water on deck: [10-water-on-deck.jpg](../../pictures/2026-12-27-photo-gaps/10-water-on-deck.jpg) → [3-ablate-deck-clear-water.jpg](3-ablate-deck-clear-water.jpg)
- **How a program can measure it:**
  - `10` deck-water ROI (`x:0.30..0.80, y:0.50..0.92`): mean channel ratio `R/B` is cold blue **0.84** in ours (`rgb=[0.178, 0.186, 0.211]`) vs **1.00** in `3-ablate-deck-clear-water.jpg` (and **1.33** warm wet oak across 3 remakes), while dark soaked planks (`Y < 0.15`) rise **44.6% → 57.1%** (clear film revealing dark wet wood rather than grey frost).
  - **Gate:** Under warm sunlit oak planks, clear deck-water ROI must keep `R/B >= 1.00` (no cold sky-blue frosting over wood) and `frac(Y < 0.15) >= 0.52`.
- **Seas where it shows:** Water on deck / heavy weather shipping green water (`OCEAN.md` row 6).

---

### 9. Distant coastal surf reads as faint grey-blue or flat matte-white tubes instead of bright ragged aerated surf, turquoise shallows & spray haze
- **What one sees:** Viewed from a ship or cliff (`04`, `05`, `06`), the coastline breaks as a single smooth grey-blue toothpaste cylinder or flat matte-white stripe instead of wide, bright, ragged churning surf bands over luminous turquoise aerated shallows with faint salt-spray mist.
- **Status & code (`too weak` + `missing`):**
  - `crates/eng-bevy/src/water/water.wesl:1455` `[read]`: turns shore wave curling off past `26 m` (`sea.shore.curls`).
  - `crates/eng-bevy/src/water/water.wesl:1839-1842` `[read]`: `front = smoothstep(0.86, 0.97, here.since)` (only 11% of the wave cycle) and fast decay `exp(-here.since * 4.5)` ($\tau \approx 1.56\text{ s}$ at $T = 7\text{ s}$, ~2–3× too fast per [NEVER-ASKED.md](NEVER-ASKED.md)) pixel-average into dull grey-blue ridges from afar, while `0.9 * edge` draws a continuous matte ribbon.
  - `crates/eng-bevy/src/water/water.wesl:1899-1900` `[read]`: `shoal` caps at dark `vec3(0.022, 0.06, 0.05)` and aerated `body` at `vec3(0.08, 0.15, 0.145)`, too dim to show luminous turquoise aerated shallows; zero coastal surf-spray mist exists. *(Note: `origin/night/shore` widens `front` slightly and adds `spread_in()`, but `shoal` albedo, fast bore foam decay, and missing surf mist remain.)*
- **Real source:** `[read]` Coastal Wiki ([Swash zone dynamics](https://www.coastalwiki.org/wiki/Swash_zone_dynamics)) and Salisbury et al. 2013 ([JGR Oceans](https://eprints.whiterose.ac.uk/id/eprint/77830/1/Salisbury_2013_JGR_jgrc20436.pdf)): active surf zones sustain continuous bright aerated bore rollers, dense turquoise microbubble plumes over shallow beds, and fine sunlit coastal spray haze.
- **Pictures (before → single fix):**
  - Far headland surf: [06-far-ship.jpg](../../pictures/2026-12-27-photo-gaps/06-far-ship.jpg) → [2-ablate-distant-surf.jpg](2-ablate-distant-surf.jpg)
  - Elevated evening coast: [04-evening-from-above.jpg](../../pictures/2026-12-27-photo-gaps/04-evening-from-above.jpg) → [1-ablate-shore-surf.jpg](1-ablate-shore-surf.jpg) (and storm coast [2-ladder-2.jpg](2-ladder-2.jpg))
- **How a program can measure it:**
  - `06` distant-surf ROI (`x:0.00..0.42, y:0.50..0.66`): bright surf coverage `frac(Y > 0.55)` jumps **2.8×** (**9.0% → 25.0%**), bright whitewater `frac(Y > 0.70)` jumps **62×** (**0.2% → 12.4%**), and `p95` jumps **0.600 → 0.898** (`2-ablate-distant-surf.jpg`).
  - `04` shore-surf ROI (`x:0.00..0.38, y:0.45..0.95`): `frac(Y > 0.55)` jumps **13×** (**1.2% → 15.5%**) and lacy texture `grad` climbs **+49%** (**0.0272 → 0.0404** in `1-ablate-shore-surf.jpg`).
  - **Gate:** Active distant surf band must sustain `frac(Y > 0.55) >= 0.15` and `p95 >= 0.66` (bright churning surf, not dull grey-blue ridges).
- **Seas where it shows:** Any coastal view beyond 26 m — shore, evening, storm, far ship (`OCEAN.md` row 7).

---

### 10. Rain-drenched deck looks nearly dry/satin instead of darkened soaked timber with broad sky-and-mast mirror puddles
- **What one sees:** In heavy rain on deck (`12`), the planks read as pale dry/satin wood with crisp white rain lines pasted in front. In all 3 remakes—and in Step 5 ablation—what instantly sells heavy rain is **deeply darkened soaked timber** contrasted against **broad glossy puddles mirroring the overcast sky, mast, and red bulwarks** (beating rain-streak fixes decisively in Step 5!).
- **Status & code (`too weak`):**
  - `crates/eng-bevy/src/surface/surface.wesl:295, 312-318` `[read]`: line 312 comment explicitly states `// Even in a downpour it covers only about a tenth` (`let depth = hollow - 0.94 + 0.3 * wet`), starving a storm-drenched deck of puddles, while wet-film roughness `gloss = mix(0.12, 0.26, terms.soak)` keeps soaked wood too matte/satin.
  - `origin/night/rain:crates/eng-bevy/src/cinema/gleam.wesl:137, 168` `[read]`: actually reduced puddle SSR compared to `HEAD`, multiplying reflection share by `0.7`, adding distance attenuation `1.0 / (1.0 + mix(0.3, 0.2, puddle) * reach)`, and blurring puddle reflections with `ROUGH.y = 0.025`—muting crisp mast/bulwark/sky mirror reflections.
- **Real source:** `[read]` Lekner & Dorf 1988 ([2023 Visual Wetness Review](https://eprints.soton.ac.uk/id/eprint/482855/1/2023_VisualWetness_JSS.pdf)) and Jensen, Legakis & Dorsey 1999 ([EGWR PDF](http://graphics.ucsd.edu/~henrik/papers/egwr99/rendering_wet_materials_egwr99.pdf)): saturated porous timber drops markedly in diffuse albedo via internal reflection absorption while flooded seams and deck hollows form low-roughness `IOR ≈ 1.33` specular mirrors.
- **Pictures (before → single fix):**
  - Rain on deck: [12-deck-in-rain.jpg](../../pictures/2026-12-27-photo-gaps/12-deck-in-rain.jpg) → [3-ablate-wet-deck-puddles.jpg](3-ablate-wet-deck-puddles.jpg) (compare against [3-ablate-rain-streaks-mist.jpg](3-ablate-rain-streaks-mist.jpg), which barely moves 2-second realism alone!)
- **How a program can measure it:**
  - `12` right-deck ROI (`x:0.65..0.95, y:0.65..0.95`): median wood luminance `p50` darkens **0.274 → 0.209** and dark soaked timber (`Y < 0.15`) rises **22.9% → 31.4%** (`+37%` in `3-ablate-wet-deck-puddles.jpg`, matching 3-remake average **31.0%**), while puddle sky-glare `p95` across mid-deck climbs **0.436 → 0.507** in 3 remakes.
  - **Gate:** Under heavy rain, exposed deck ROI must darken to `p50 <= 0.22` (`frac(Y < 0.15) >= 0.30`) with sharp specular puddle reflections (`puddle` coverage well above 10% and un-attenuated near-field SSR).
- **Seas where it shows:** Rain on deck & wet surfaces (`OCEAN.md` row 8).

---

## Progressive Ladders: Where It Stops Looking Like a Game

Keeping our exact 3D ship, sails, hills, boathouse, rocks, posts, and sky **100% untouched**, stacking just 2–4 of the proven water gaps above crosses the 2-second photorealism threshold in every major scene family:

| Scene Family | Starting Frame | Tipping-Point Image | Exact Proven Fixes Stacked |
|---|---|---|---|
| **Morning sun & breeze** | [02-morning-into-the-sun.jpg](../../pictures/2026-12-27-photo-gaps/02-morning-into-the-sun.jpg) | [1-ladder-2.jpg](1-ladder-2.jpg) (open sea) → [1-ladder-3.jpg](1-ladder-3.jpg) (all water) | **#2** micro-chop + **#4** discrete glints + **#3** dark troughs (`1-ladder-2`), then + **#5** bow wake + **#9** shore surf (`1-ladder-3`). |
| **Aerial storm & coast** | [05-storm-from-above.jpg](../../pictures/2026-12-27-photo-gaps/05-storm-from-above.jpg) | [2-ladder-1.jpg](2-ladder-1.jpg) (open sea) → [2-ladder-2.jpg](2-ladder-2.jpg) (all water) | **#1** crisp whitecaps + **#2** micro-chop (`2-ladder-1`), then + **#5** hull waterline/shadow + **#9** distant surf (`2-ladder-2`). |
| **Close shore breaker** | [07-wave-at-the-shore.jpg](../../pictures/2026-12-27-photo-gaps/07-wave-at-the-shore.jpg) | [2-ladder-3.jpg](2-ladder-3.jpg) | **#6** plunge boil & crest spray + **#7** glossy sky-mirror swash, frothy lip & porous lace. |
| **Ship bow into heavy wave** | [09-bow-into-a-wave.jpg](../../pictures/2026-12-27-photo-gaps/09-bow-into-a-wave.jpg) | [3-ladder-3.jpg](3-ladder-3.jpg) | **#2/#3** micro-chop & troughs + **#5** dense sunlit bow collar & droplets + **#1** crisp far sea & highlight ceiling. |

---

## What Step 5 Dropped (Do Not Prioritize Before the Top 10)

Single-variable ablation proved these real differences barely change 2-second realism on their own—fix them *after* the Top 10:
1. **Water RGB hue/saturation shift alone** ([1-ablate-sea-color.jpg](1-ablate-sea-color.jpg)): shifting water tint deeper blue-teal without micro-chop (#2) or dark troughs (#3) still looks 100% like a game. **Dropped.**
2. **Global highlight ceiling / exposure punch alone** ([3-ablate-highlight-ceiling.jpg](3-ablate-highlight-ceiling.jpg)): all `09`–`12` originals clip `p99` at `0.715–0.773` (`0% > 0.80`, `golden.look.ron:4,13` + `0.75` foam/spray caps), and lifting it helps finish [3-ladder-3.jpg](3-ladder-3.jpg), **but alone** smooth water and wispy spray still read immediately as CG. **Demoted to finishing multiplier.**
3. **Clearing evening horizon haze (`visibility_km: 3` in `sea.look.ron:4`) alone** ([1-ablate-horizon-haze.jpg](1-ablate-horizon-haze.jpg)): sharpening the horizon *before* fixing #1 (blurry whitecap ovals) actually makes the whitecap smudges look worse. **Demoted until after #1 and #2.**
4. **Rain-streak softness & bounce mist on deck alone** ([3-ablate-rain-streaks-mist.jpg](3-ablate-rain-streaks-mist.jpg)): even though `cinema/rain.wesl:182-194` over-brightens streaks, fixing streaks while the deck looks dry barely moves realism compared to **#10** ([3-ablate-wet-deck-puddles.jpg](3-ablate-wet-deck-puddles.jpg)). **Demoted behind #10.**
5. **Raindrop rings & capillary damping on active breaking surf alone** ([2-ablate-rain-surface.jpg](2-ablate-rain-surface.jpg)): physically real (`Tsimplis 1992`; still missing in `water.wesl:1808-1810` and crucial in calm rain), but invisible next to #6 and #7 on active surf (`08`). **Demoted for surf; keep for calm rain.**

---

## Cross-Pointers to Parts B & C (What Stills Alone Cannot Catch)

Even fixing all 10 still-image gaps leaves two classes of gaps documented in [NEVER-ASKED.md](NEVER-ASKED.md):
- **Motion timescales (Part C, seconds only):** open-sea whitecaps have `0.0 s` Stage-B foam persistence vs real $\tau \approx 3.5\text{–}4.5\text{ s}$ (`12–30 s` visible), ship wakes hard-cut at `34 s` with `0.0 s` smooth centerline slick (vs `120–600+ s`), main-branch open-sea crest spray dies in `0.50–1.10 s`, and hull exterior topsides dry in `35 s` (`film.rs:38`).
- **Scene capabilities never tested in `01`–`12` (Part B, `4-01.jpg`–`4-12.jpg`):** spatially split weather/cloud shadows (`4-01`, `4-06`, `4-08`, `4-12`), Earth curvature / hull-down ships (`4-02`), night/blue-hour + local cabin/lantern lights (`4-09`, `4-10`), low sea-surface advection fog (`4-07`), planar reflections of non-ship pilings/quays/cliffs (`4-11`), sea wildlife/kelp/tidal rips (`4-03`, `4-04`, `4-12`), and lens droplets (`4-05`).
