# Photo Gaps — Thread 1: Ordinary Days (Pictures 01–04)

All 12 remakes preserve the exact camera, ship, rigging, coast, wind, wave height, hour, and clouds; only photographic realism changed (HUD overlays removed; crew figures kept faceless/backlit). Every difference kept below appeared consistently in **3/3** remakes.

---

## Picture Pairs & Two-Second Notes (<= 5 lines each)

### 01 — Noon Breeze
Original: [01-noon-breeze.jpg](../../pictures/2026-12-27-photo-gaps/01-noon-breeze.jpg) | Remakes: [1-01-r1.jpg](1-01-r1.jpg) · [1-01-r2.jpg](1-01-r2.jpg) · [1-01-r3.jpg](1-01-r3.jpg)
- **Light & contrast:** Ours looks pale, milky, and flat across the water; 3/3 remakes deepen wave troughs (`p10/p90` drops `0.60 -> 0.42`, dark pixels `< 0.22` jump `4.7x`) and punch up sky-reflecting facets.
- **Large shapes:** Wave profiles match, but ours reads as broad airbrushed swells; 3/3 remakes break every swell into crisp multi-scale wind-chop ridges.
- **Materials:** Ours reads as smooth waxy plastic water, flat paper-cutout bow foam, and plastic-green hill; 3/3 remakes show crisp specular water facets, 3D frothy bow surf, and matte weathered wood/canvas.
- **Small detail:** Fine `10 cm–1 m` capillary/chop wavelets and horizontal sparkle flecks are absent across mid/far sea in ours (`hf_grad` `1.70x` lower near, `3.56x` lower far).
- **4 zooms:** *Near:* blurry swells + flat dark jib shadow smudge ahead of bow; *Far:* smooth milky bands vs crisp chop to horizon; *Hull/shore:* jagged spiky white "petals" vs aerated frothy bow & trailing hull lace; *Sky reflection:* smeared matte sheen vs crisp broken sky-glint facets.

### 02 — Morning Into the Sun
Original: [02-morning-into-the-sun.jpg](../../pictures/2026-12-27-photo-gaps/02-morning-into-the-sun.jpg) | Remakes: [1-02-r1.jpg](1-02-r1.jpg) · [1-02-r2.jpg](1-02-r2.jpg) · [1-02-r3.jpg](1-02-r3.jpg)
- **Light & contrast:** Left sea is a blown-out molten-tin smear (`73.6%` of sun-path pixels `> 0.85` vs `38.0%` in remakes) with no dark troughs between glints (`p10` `0.73 -> 0.54`).
- **Large shapes:** Shaded right water is soft low-contrast rolls (`std_y` `1.85x` lower); 3/3 remakes carve sharp dark wave backs against bright sunlit slopes.
- **Materials:** Ours looks like brushed chrome/wax in the sun path and matte painted wood on the hull; 3/3 remakes look like liquid mirror facets over dark deep water.
- **Small detail:** Missing thousands of discrete pinhole solar-disc glints across the glitter path (`hf_grad` `2.39x` lower, bright-pixel Laplacian `2.35x` lower).
- **4 zooms:** *Near:* smeared white highlight bands vs razor-sharp separated glints; *Far:* solid white glare band to horizon vs fine sparkling point texture; *Hull/shore:* spiky white bow teeth + sharp dark hull shadow streak vs turbulent aerated bow foam; *Sky reflection:* uniform metallic sheet vs fractured high-frequency glints.

### 03 — Deck at Sunset
Original: [03-deck-at-sunset.jpg](../../pictures/2026-12-27-photo-gaps/03-deck-at-sunset.jpg) | Remakes: [1-03-r1.jpg](1-03-r1.jpg) · [1-03-r2.jpg](1-03-r2.jpg) · [1-03-r3.jpg](1-03-r3.jpg)
- **Light & contrast:** Sea under the setting sun is dull and dark with only ~6 sparse flat yellow dashes; 3/3 remakes show a dense, continuous golden sun-glitter column (`bright > 0.65` is `3.05x` higher) and warmer golden bounce light across the deck.
- **Large shapes:** Far ocean dissolves into milky peach haze; 3/3 remakes hold crisp sea waves all the way to a sharp horizon line (`horizon_sharpness` `1.29x` higher).
- **Materials:** Ocean looks like smooth dull slate paint; deck planks, red bulwarks, grate, and backlit sail lack plank-seam tar depth, micro-roughness variation, and strong contact shadows (secondary to ocean scope).
- **Small detail:** Both port and starboard seas lack fine wind-chop texture (`hf_grad` `1.56x` lower starboard, `1.98x` lower port).
- **4 zooms:** *Near (port/starboard sea):* smooth plastic ripples vs crisp horizontal chop; *Far:* hazy washed-out horizon vs razor-sharp horizon line; *Shore (far left):* flat green-yellow CG hill vs soft atmospheric headland with rocky surf edge; *Sky reflection:* missing sunset glitter column vs thousands of golden point glints under the sun.

### 04 — Evening From Above
Original: [04-evening-from-above.jpg](../../pictures/2026-12-27-photo-gaps/04-evening-from-above.jpg) | Remakes: [1-04-r1.jpg](1-04-r1.jpg) · [1-04-r2.jpg](1-04-r2.jpg) · [1-04-r3.jpg](1-04-r3.jpg)
- **Light & contrast:** Open sea on the right is desaturated and overly pale in troughs (`p10/p90` `0.46 -> 0.34`, dark pixels `< 0.22` `1.97x` higher, saturation `1.54x` higher in remakes) and fades into milky evening haze at the horizon (`horizon_sharpness` `1.58x` higher in remakes).
- **Large shapes:** Right sea is plastered with evenly spaced, soft airbrushed whitecap ovals repeating like a dot-grid (`bright > 0.65` is `2.9x` higher in ours: `0.92%` vs `0.32%`); 3/3 remakes show rare, sharp, irregular breaking crests.
- **Materials:** Shoreline surf on the left is a flat matte-white ribbon glued onto dark gray sea; 3/3 remakes show translucent aerated turquoise-green shallow water and lacy multi-line swash foam.
- **Small detail:** Missing crisp wind-chop micro-facets across the whole sea (`hf_grad` `1.49x` higher in remakes) and delicate wispy foam trails behind the hull and breaking crests.
- **4 zooms:** *Near:* blurry white smears vs crisp frothy lacy wake around hull; *Far:* dot-grid whitecap ovals dissolving into fog vs dark choppy sea to a crisp horizon; *Hull/shore:* flat white shore stripe & muted hull wake vs luminous turquoise aerated shallows + lacy surf webs + rich frothy hull wake; *Sky reflection:* smooth matte blue-gray sheen vs crisp dark-trough / pale-facet evening chop.

---

## Consistent Gaps (3/3), Reality Check, Code Audit & Ablation Proofs

### Summary of Step 5 Ablations & Progressive Ladder
Every candidate gap was tested via **single-variable edits** on our original screenshots (leaving ship, sails, hill, sky, and all other water properties untouched), plus a **3-step progressive realism ladder** on `02-morning-into-the-sun.jpg`:

| Gap | Verdict (Step 5) | Proof Image(s) | Seas Affected |
|---|---|---|---|
| **G1. Missing high-frequency capillary/wind-chop micro-facets** | **PROVEN (#1)** — biggest single leap in `01` | [1-ablate-chop.jpg](1-ablate-chop.jpg), [1-ladder-1.jpg](1-ladder-1.jpg) | All open/coastal seas (breeze, strong wind, morning, noon, evening) |
| **G2. Smeared GGX sun sheet / missing discrete pinhole sun glints** | **PROVEN (#2)** — transforms `02` & `03` immediately | [1-ablate-glitter.jpg](1-ablate-glitter.jpg), [1-ablate-sunset-glitter.jpg](1-ablate-sunset-glitter.jpg), [1-ladder-1.jpg](1-ladder-1.jpg) | Any sun-facing sea (morning, sunset, noon breeze) |
| **G3. Flat/pale wave troughs & energy-violating `FAR_LIGHT` lift** | **PROVEN (#3)** — combines with G1+G2 to cross photo threshold | [1-ablate-troughs.jpg](1-ablate-troughs.jpg), [1-ladder-2.jpg](1-ladder-2.jpg) | All sunlit and breezy seas (especially near & mid-distance) |
| **G4. Over-abundant, periodic, airbrushed whitecap oval blobs** | **PROVEN (#4)** — glaring giveaway in aerial/elevated views | [1-ablate-whitecaps.jpg](1-ablate-whitecaps.jpg) | Breeze & strong-wind open seas (especially elevated views) |
| **G5. Flat opaque white shore surf & dim aerated shallows** | **PROVEN (#5, shore)** — makes coastal water look real immediately | [1-ablate-shore-surf.jpg](1-ablate-shore-surf.jpg) | All coastal/shallow seas |
| **G6. Spiky "petal" bow wave, thin hull wake lace & stark bow shadow** | **PROVEN — SECONDARY** — cleans up hull contact, doesn't fix open sea alone | [1-ablate-bow-wake.jpg](1-ablate-bow-wake.jpg), [1-ladder-3.jpg](1-ladder-3.jpg) | Any moving ship (hull, bow, wake) |
| **G7. Over-hazy evening horizon (`visibility_km: 3`)** | **CONDITIONAL / DEMOTED** — sharpening horizon alone exposes blurry whitecaps more; fix *after* G1–G4 | [1-ablate-horizon-haze.jpg](1-ablate-horizon-haze.jpg) | Clear sunset/evening seas |
| **G8. Water body hue/saturation tint alone (control)** | **DROPPED** — changing RGB sea tint without chop/troughs still looks 100% like a game | [1-ablate-sea-color.jpg](1-ablate-sea-color.jpg) | N/A (dropped) |

**Progressive Realism Ladder (`02-morning-into-the-sun.jpg`, ship/hill/sky kept 100% CG):**
- **Step 1 — [1-ladder-1.jpg](1-ladder-1.jpg)** (G1 chop + G2 discrete sun glints): Breaks the melted-tin smear (`hf` `0.0271 -> 0.0625`, `glint > 0.85` `73.6% -> 29.8%`); sea looks much better but troughs on right/left still feel pale.
- **Step 2 — [1-ladder-2.jpg](1-ladder-2.jpg)** (+ G3 deep dark troughs & wave contrast): **This is the inflection point where the open ocean stops looking like a game** (`hf` `0.0729`, shaded-right `p10/p90` `0.562 -> 0.336`, matching the 3-remake mean `0.361`). Only the spiky bow wave and shore contact still read as CG.
- **Step 3 — [1-ladder-3.jpg](1-ladder-3.jpg)** (+ G6 frothy 3D bow wave/wake lace + G5 shore surf): **All water pixels read as photographic**; only the untouched CG ship and grassy hill still reveal it is a game.

---

### Detailed Audit of Proven Gaps

#### G1. Missing High-Frequency Capillary & Wind-Chop Micro-Facets (`too weak` + `broken` mip-averaging)
- **Plain words:** Our sea looks smooth, waxy, and airbrushed — especially in mid-to-far distance — because decimetre-to-centimetre wind-chop facets vanish too early instead of crisply breaking up reflections all the way to the horizon.
- **Reality check [read]:** Cox & Munk (1954) ([JOSA 44(11)](https://opg.optica.org/josa/fulltext.cfm?uri=josa-44-11-838&id=50986); [Ocean Optics Web Book](https://www.oceanopticsbook.info/view/surfaces/cox-munk-sea-surface-slope-statistics)) show short gravity-capillary waves (`1 cm–1 m`) carry a large share of total sea-surface slope variance (`0.003 + 0.00512 * U10`). Bruneton, Neyret & Holzschuch (2010) ([Real-time Realistic Ocean Lighting](https://www.researchgate.net/publication/40837615_Real-time_Realistic_Ocean_Lighting_using_Seamless_Transitions_from_Geometry_to_BRDF)) emphasize preserving high-frequency normal variance seamlessly into anisotropic BRDF shading across viewing distances.
- **Code audit (`too weak` + `broken`):**
  - `crates/eng-bevy/src/water/ripples.rs:23-25, 79`: Finest ripple tile is `(128, 2.9, 0.45, 0.08, 71.0)` — stops at `8 cm` wavelength and dumps `TOO_SHORT = 0.2` (20% of Cox–Munk variance) into smooth analytic `roughness`.
  - `crates/eng-bevy/src/water/water.wesl:1173-1196`: `textureSampleGrad` mip-averages `ripples_2` (`0.45–2.2 m`) and `ripples_3` (`0.08–0.45 m`) into smooth `out.hidden` roughness within tens of metres. Worse, `origin/night/rain` (`water.wesl` diff) *removed* the `1.3x`/`1.5x` short-ripple slope boost (`water.wesl:1176-1181`) and directional crest sharpening (`ripples.rs:188-189`), which would make this gap even stronger if merged without capillary replacement.
- **Programmatic metric:** Mean pixel luminance gradient `hf_grad = 0.5 * (mean|dY/dx| + mean|dY/dy|)` on open-sea ROIs:
  - `01-noon-near`: ours `0.0188` vs remakes `0.0320` (`1.70x`; ablation `1-ablate-chop` `0.0262`).
  - `01-noon-far`: ours `0.0128` vs remakes `0.0455` (`3.56x`).
  - `02-shaded-right`: ours `0.0222` vs remakes `0.0412` (`1.86x`).
  - `03-port`: ours `0.0234` vs remakes `0.0464` (`1.98x`).
  - Target: `hf_grad >= 0.030` near and `>= 0.035` mid/far in breezy daylight seas.

#### G2. Smeared Waxy Sun-Path Sheet (`02`) / Missing Dense Sunset Glitter Column (`03`) (`missing` discrete glint lobe + `broken` roughness mapping)
- **Plain words:** Looking into morning sun (`02`), the reflection smears into a solid white-yellow metallic sheet instead of thousands of discrete sparkling points over dark troughs. Looking into low sunset (`03`), the wide roughness kills the glitter column down to ~6 stray dashes.
- **Reality check [read]:** Cox & Munk (1954) ([Ocean Optics Web Book](https://www.oceanopticsbook.info/view/surfaces/cox-munk-sea-surface-slope-statistics)) photographed sun glitter as discrete specular reflections of the `0.53 deg` solar disc on stochastically distributed wave-slope facets separated by unlit dark facets; Ross et al. (2005) ([JOSA A 22(11)](https://www.researchgate.net/publication/7467199_Detailed_analytical_approach_to_the_Gaussian_surface_bidirectional_reflectance_distribution_function_specular_component_applied_to_the_sea_surface)) and Bruneton et al. (2010) ([link](https://www.researchgate.net/publication/40837615_Real-time_Realistic_Ocean_Lighting_using_Seamless_Transitions_from_Geometry_to_BRDF)) show how Gaussian slope variance + Smith shadowing/masking governs the glint envelope, while real-time discrete glint models (e.g. micro-facet sparkle evaluation, [remembered] Yan et al. 2014/2016) preserve pinhole sparkles that single-lobe GGX blurs into a sheet.
- **Code audit (`missing` + `broken`):**
  - `crates/eng-bevy/src/water/water.wesl:1924-1926, 1942`: `let mirror = sqrt(sqrt(sea.roughness + 2.0 * (water.hidden + fallen.hidden)))` feeds Bevy's single smooth isotropic GGX lobe (`apply_pbr_lighting`). At `12 m/s` (`scenarios/m2_breeze_wind.sea.ron:3`), `sea.roughness = 0.0129`, so even at 0 m distance `perceptual_roughness >= 0.34`, rising to `0.55–0.65` in mid-distance — smearing the sun disc across the whole wave slope in `02` and flattening low-elevation sunset glints in `03`. No discrete micro-facet glint term exists.
- **Programmatic metric:**
  - `02-sun-glitter-path` ROI: blown-out fraction (`Y > 0.85`) is `73.6%` in ours vs `38.0%` in remakes (`25.5%` in `1-ablate-glitter`); `p10/p90` is `0.74` vs `0.56` (`0.45` in ablation); bright-pixel Laplacian `bright_lap` is `0.059` vs `0.138` (`2.35x` sharper edges around glints!).
  - `03-sunset-glitter-sea` ROI: `bright_frac (Y > 0.65)` is `4.6%` in ours vs `13.9%` in remakes (`3.05x` higher; `13.9%` in `1-ablate-sunset-glitter`).

#### G3. Flat Wave Troughs & Washed-Out Milky Mid/Far Sea (`broken` `FAR_LIGHT` energy violation + `too weak` trough occlusion)
- **Plain words:** Our wave troughs are too bright and milky, especially in mid-distance, flattening the sea's weight and depth.
- **Reality check [read]:** In real seas, steep wave backs self-shadow and mask sky reflection via Smith geometric shadowing/masking (`Bruneton et al. 2010` [link](https://www.researchgate.net/publication/40837615_Real-time_Realistic_Ocean_Lighting_using_Seamless_Transitions_from_Geometry_to_BRDF)), and Fresnel reflectance at steep viewing angles into troughs drops to `~2%` revealing dark deep-water radiance.
- **Code audit (`broken` + `too weak`):**
  - `crates/eng-bevy/src/water/water.wesl:1101, 1204, 1941`: `const FAR_LIGHT: f32 = 1.45` and `out.open = clamp(mix(0.9, FAR_LIGHT, coarse) + HOLLOW * short + coarse * wave, 0.3, mix(1.1, 2.4, coarse))` multiplies `pbr.specular_occlusion` above `1.0` (up to `2.4x`!), artificially brightening mid/far water and washing out troughs. *(Note: `origin/night/rain` deleted `FAR_LIGHT` and `HOLLOW` altogether, which removes the `>1.0` blow-out but also removes near-field trough darkening `HOLLOW` — needs physical Smith masking/trough occlusion instead!)*
  - `crates/eng-bevy/src/water/water.wesl:1310-1316`: `facing()` softens back-facing normals (`sqrt(toward^2 + 0.02)`) and lifts grazing reflected rays (`sqrt(mirrored.y^2 + 0.002)`), reducing contrast on steep troughs facing the camera.
- **Programmatic metric:** Trough-to-crest luminance ratio `p10 / p90` and dark fraction (`Y < 0.22`) on non-sun-path sea ROIs:
  - `01-noon-near`: `p10/p90` ours `0.60` vs remakes `0.42` (`dark_frac` `4.5%` vs `21.0%`, `4.67x`).
  - `02-shaded-right`: `p10/p90` ours `0.56` vs remakes `0.36` (`1-ladder-2` `0.34`).
  - `04-right-sea`: `p10/p90` ours `0.46` vs remakes `0.34` (`dark_frac` `14.2%` vs `27.9%`, `1.97x`).
  - Target: `p10/p90` in `0.33–0.44` on breezy sunlit near/mid sea (vs `0.50–0.60` today).

#### G4. Periodic, Airbrushed, Over-Abundant Whitecap Ovals (`broken` threshold scaling + distance smoothing)
- **Plain words:** In elevated views (`04`), dozens of evenly spaced, soft fuzzy horizontal white smudges dot the sea like wallpaper instead of rare, sharp, irregular lacy whitecaps.
- **Reality check [read]:** Monahan & O'Muircheartaigh (1980) ([JPO 10(12)](https://journals.ametsoc.org/view/journals/phoc/10/12/1520-0485_1980_010_2094_opldoo_2_0_co_2.pdf)) and Callaghan et al. (2008) ([TNO/GRL](https://publications.tno.nl/publication/34634744/GrDGh7/2008-U-P0367.pdf?ref=tiefenfalle.com)) establish sparse whitecap fractions at breeze speeds, and Monahan & Lu (1990) / Salisbury et al. (2013) ([JGR Oceans](https://eprints.whiterose.ac.uk/id/eprint/77830/1/Salisbury_2013_JGR_jgrc20436.pdf)) distinguish crisp, bright **Stage A** active breaking crests from thinner, wispy cellular **Stage B** decaying foam rafts — never soft Gaussian ovals on every swell.
- **Code audit (`broken`):**
  - `crates/eng-bevy/src/water/water.wesl:1105`: `const CAPS: f32 = 0.8;` lowers the Gaussian z-score threshold (`sea.rs:147`, `ripples.rs:339`) by 20% — in the tail of a normal distribution this inflates whitecap count by `~3–5x` in a breeze. *(And `scenarios/m2_breeze_wind.sea.ron:3` sets "breeze" to `12 m/s`, already strong-breeze / Beaufort 6!)*
  - `crates/eng-bevy/src/water/water.wesl:1876-1877`: `let soft = 0.6 + sqrt(lost); breaking = min(1.35 * smoothstep(-soft, soft, mixed - CAPS * sea.whitecaps), 0.72);` — huge `soft` (`0.6` near, `> 1.2` far) paints a blurry gray-white oval across every moderate wave crest instead of crisp rare breaks.
  - `crates/eng-bevy/src/water/water.wesl:1282-1286`: `veil = 0.3 * smoothstep(-0.4, 0.05, over)` adds a misty smudge around every patch. *(Note: `origin/night/rain` removed `CAPS` and `veil`, which helps, though `soft = 0.6 + sqrt(lost)` in `1876` still blurs distant crests.)*
- **Programmatic metric:** In `04-right-whitecaps-sea`, bright patch coverage (`Y > 0.65`) is `0.92%` in ours vs `0.32%` in remakes (`2.9x` over-coverage), and `bright_lap` / patch-count periodicity detects regular horizontal ovals vs sparse irregular lacy crests.

#### G5. Flat Matte-White Shore Surf & Dim Aerated Shallows (`too weak` shallow scatter + smooth surf mask)
- **Plain words:** Along the rocky beach (`04`, `01`), surf is a flat solid white stripe pasted on dark gray water rather than translucent turquoise-green aerated shallows laced with crisp broken swash lines.
- **Reality check [read]:** Breaking shore waves entrain dense microbubble plumes over shallow beds, raising diffuse cyan-green subsurface scattering and leaving cellular foam webs (`Salisbury et al. 2013` [link](https://eprints.whiterose.ac.uk/id/eprint/77830/1/Salisbury_2013_JGR_jgrc20436.pdf)).
- **Code audit (`too weak`):**
  - `crates/eng-bevy/src/water/water.wesl:1899-1900`: `shoal` maxes out at dark linear `vec3(0.022, 0.06, 0.05)` and `body` aerated bubbles at `vec3(0.08, 0.15, 0.145)`, too dim to show luminous turquoise aerated shallows.
  - `crates/eng-bevy/src/water/water.wesl:1839-1842`: `surf = ground.share * max(..., 0.9 * edge)` creates a continuous solid white band rather than crisp multi-line lacy swash. *(Note: `origin/night/shore` adds `spread_in()` diffuse scattering at `water.wesl:1762` and `above_beach()` waterline fix, improving brightness, but `shoal` albedo and continuous `surf` edge remain.)*
- **Programmatic metric:** Mean green-minus-red chromaticity `(G - R)` and lacy edge density (`hf_grad`) in the `5–25 m` nearshore band (`04` left beach): remakes show distinct turquoise uplift and fine swash lace compared to ours' flat white-on-gray step.

#### G6. Spiky "Petal" Bow Wave, Weak Hull Wake Lace & Stark Bow Sail Shadow (`broken` curl geometry + `too weak` hull aeration)
- **Plain words:** The bow wave (`01`, `02`) looks like a jagged row of vertical white paper spikes, lacks a turquoise aerated waterline and frothy trailing hull wake lace (`01`, `02`, `04`), and `01` shows a stark flat dark sail shadow smeared on smooth water ahead of the bow.
- **Reality check [read]:** High-resolution VOF ship-wake CFD (`MDPI JMSE 14(5):482` [link](https://www.mdpi.com/2077-1312/14/5/482)) confirms plunging bow breakers generate streamwise vortex bubble streamers that adhere to the hull and advect aft into a chaotic lacy stern wake.
- **Code audit (`broken` + `too weak`):**
  - `crates/eng-bevy/src/water/water.wesl:2114-2122`: `curl_at()` drives vertical `round = (1.0 - across*across)*(1.0 + torn)` teeth along a thin sheet, producing spiky "petals". *(Note: `origin/night/splash` adds deck/impact splashes and softens spray cards at `water.wesl:2316-2349`, but leaves `curl_at` petals unchanged.)*
  - `crates/eng-bevy/src/water/water.wesl:1623-1631, 1900`: bow/side foam decays rapidly and `milky` bubble tint (`vec3(0.08, 0.15, 0.145)`) is too faint along the hull.
- **Ablation note:** Secondary on medium shots ([1-ablate-bow-wake.jpg](1-ablate-bow-wake.jpg) alone still looks like a game until G1–G3 fix the open sea), but clearly finishes realism once G1–G3 are in place ([1-ladder-3.jpg](1-ladder-3.jpg)).

#### G7 (Demoted / Conditional) & G8 (Dropped)
- **G7 — Over-hazy evening horizon (`assets/looks/sea.look.ron:4`, `visibility_km: 3`; `crates/eng-bevy/src/cinema/haze.wesl:103-110`):** Horizon vertical jump is `1.29x` softer in `03` and `1.58x` softer in `04` than remakes (already fine on `01`/`02` at `5 km`). *(`origin/night/look` `d93d01df` added `clear: 2000 m`, helping foregrounds, not the `3 km` horizon.)* **Demoted** because [1-ablate-horizon-haze.jpg](1-ablate-horizon-haze.jpg) proves clearing haze alone exposes the blurry whitecap smudges even more harshly; raise evening `visibility_km` *after* fixing G1 and G4.
- **G8 — Water RGB hue/saturation shift alone (`crates/eng-bevy/src/water/water.wesl:1108, 1896`):** **DROPPED.** Control ablation [1-ablate-sea-color.jpg](1-ablate-sea-color.jpg) proves shifting sea color to deeper blue-teal without adding chop or dark troughs produces almost zero realism gain.
