# Pictures We Can Build From — Index & Lessons (`gemini/pictures`)

**Deliverables:** 78 verified images across threads A–E (`a/`: 18, `b/`: 24, `c/`: 20 PNGs, `d/`: 10, `e/`: 6; `32.03 MB` total). All invented: zero real people/faces, zero real/named ships, zero brands, zero web inputs. Tool for all 78: `gemini-nano-banana-3` (`1K`, `thinkingLevel: MINIMAL`; `1344×756` JPEG `≤ 367 KB` for A/B/D/E; `1024×1024` PNG `≤ 1.83 MB` for C). Tags: **`[seen]`** = observed directly in these images (invented images are not proof of nature); **`[read]`/`[remembered]`/`[guess]`** = real-sea physics.

---

## Ten Most Useful Things We Learned (Best First)

1. **Darkening wet wood & breaking glare sheets beat every other single-variable tweak (`Thread A`).** `[seen]` Turning matte grey planks in `9-deck-after.jpg` into dark, sky-and-sail-reflecting wet oak (`a/05-deck-wet-3.jpg`) and breaking the solid milky sun-sheet in `02-morning-into-the-sun.jpg` into deep slate troughs dotted with pinpoint glints (`a/02-sun-path-3.jpg`) transformed the entire frame without touching ship, sky, or big waves (water fills wood pores to cut diffuse albedo while adding sharp Fresnel specular `[read]`; real sun glitter hits only facets near the half-vector `[read]`).
2. **Under overcast noon, ~85–90% of visually "white" foam is mid-high grey (`140–214` luma), NOT pure white (`Thread D`).** `[seen]` Even in Beaufort 6–10 (`d/03-strong-*`, `d/04-storm-*`), only `1.06–2.66%` of sea pixels exceed `215` luma while `11–17%` sit above `170`, and storm troughs plunge to `RGB 21–35` right beside `228–237` crest cores (`p99 - p01 = 191` luma). Over-brightening foam lace to `255` under overcast clouds is what makes CG foam look painted on.
3. **Rain without wind darkens water ~22 luma below calm under the exact same overcast sky (`Thread D`).** `[seen]` In `d/05-rain-normal.jpg` vs `d/01-calm-normal.jpg` (sky mean `226` vs `221`), brightest water drops from `p99 = 203` to `181` with `0.00%` whitecaps because dense `1–2 cm` concentric rings & `3–6 mm` splash crowns scatter away grazing sky reflection (rain physically damps short wind ripples `[read]`).
4. **Gunsmoke changes optical character completely in 1 second, while fading takes 90 seconds (`Thread B`).** `[seen]` In `b/01-gunsmoke-*`: straight muzzle flame collapses by `0.3s` and vanishes by `1s`; crisp chalk-white cauliflower density peaks at `0.3–1s` and detaches by `3s`; from `10–90s`, edge contrast collapses far faster than spatial footprint (strictly warm-white to neutral grey, zero turquoise). Supports splitting short-lived gunport stamps (`0–2s`) from a slow drifting veil (`3–90s`).
5. **Splash silhouettes peak twice at different times (`Thread B`).** `[seen]` In `b/02-splash-*`: vertical height peaks sharply at `0.5s` (narrow tapering Worthington jet), overall whitewater width peaks at `1s` (collapsing dome + rain curtains), airborne spray clears almost completely by `2s`, and a ragged expanding foam ring lingers past `5s`.
6. **Deck green-water drainage is sharply one-sided (`Thread B`).** `[seen]` In `b/04-deckwave-*`: by the pouring stage (`4-pouring`), the windward half of the deck is already bare gleaming wet oak while frothy streams still gush through leeward scuppers; at `1 min` (`5-wet1min`), only wet sheen and tiny seam flecks remain.
7. **In an evening rain battle, 5 coarse cues carry 90% of realism—and distant ship detail is invisible (`Thread E`).** `[seen]` **Missed first:** warm horizon/flash reflections on wet deck planks, orange-gold internal scatter inside white-grey smoke + shimmering water reflection beneath, atmospheric depth falloff across 100–600 m ships, tiny raindrop splash crowns on wet planks, and slanted rain/wind agreement. **Nobody misses:** spiral deck rope coils, deadeye holes/belaying pins, carriage bolts, lower hulls behind smoke, or rigging/gunports/hull stripes beyond ~300–350 m.
8. **Steep downward camera pitch cuts overcast water brightness by almost a full stop (`Thread D`).** `[seen]` Looking down ~45–55° at 3 m (`d/01-calm-down.jpg`) drops median sea luma from `131 → 73` (`p01 = 35`) vs horizon view (`d/01-calm-normal.jpg`), matching Fresnel reflectance falling to ~2–3% near vertical `[read]`.
9. **Single-shot image generation nails seamless non-periodic textures, but fails diagonal periodic twist (`Thread C`).** `[seen]` Testing 2×2 tile sheets: **`05-sailcloth` (`0.83x/0.88x` LR/TB RMSE ratio), `06-wet-sand` (`1.31x/1.23x`), and `01-oak-dry` (`0.43x/1.12x`) truly meet cleanly on all 4 sides**; `02-oak-wet` (`1.62x/1.06x`) & `03-oak-split` (`1.98x/0.93x`) meet cleanly TB with faint LR grain/fiber breaks; **`04-tarred-rope` (`0.82x/2.00x`) fails vertical twist phase-locking even after retry**—periodic diagonal geometry needs procedural or offset-blended tiling.
10. **Monochrome VFX masks (`Thread C`) come out engine-ready on first or second try.** `[seen]` All 14 white-on-black PNGs (`c/07`–`20`: 4 foam decay stages, 4 smoke puffs, 4 spray bursts, 2 drop sheets) achieved `border_mean ≤ 0.3` (pure `#000000` margin), `chroma_mean ≤ 1.12`, zero clipped borders, and crisp droplet/filament detail.

---

## Compact Per-Thread Findings (`[seen]`)

**Thread A — Single-variable edits (`orig → 1 → 2 → 3`):**
- `01-noon-breeze` (*fine water*): Eye sees stretched plastic snap into crisp dark-hollowed chop; brightness widens from narrow mid-tones to dark navy hollows + bright facets; detail drops from multi-m swells to cm ripples; color shifts grey-blue → saturated navy-teal + cool sky facets.
- `02-sun-path` (*glints*): Eye sees the solid milky left sheet shatter into dark slate water with pinpoint diamonds; left troughs drop from clipped white to deep shadow; feature size shrinks from screen-wide blob to tiny foreground glints.
- `03-storm-foam` (*whitecaps/streaks*): Eye sees smeared right bars turn into sharp crests, Langmuir windrows & gossamer lace (`-3`); brightness gains sunlit/shadowed ridge contrast; color splits warm peach-gold sunlit caps from cool slate shadows + faint teal sub-foam.
- `04-bow-spray` (*bow spray*): Eye sees muddy smear & dark diagonal bar vanish into tearing liquid curtains & backlit droplets; color separates dark emerald-teal sheet core, white froth & golden mist halos.
- `05-deck-wet` (*wet planks*): Eye sees flat grey planks & milky decals turn into dark mirror-slick espresso oak reflecting golden sail/mast & cool sky, with glossy seam rivulets & lacy foam edges.
- `06-shore-foam` (*sand foam*): Eye sees flat white blotches turn into 3D bubbly scalloped spiderweb lace casting micro-shadows onto dark mirror-wet pebbles/sand, with golden-cream sunlit rims.

**Thread D — Five weathers (`4 m` eye, `50°` lens, overcast noon; `normal` / `down` `[seen]`):**
| Weather | Visual white % | `> 215` / `> 170` luma % | Darkest `p01` (n / d) | Brightest `p99` (n / d) | Smallest visible feature (`down`, ~3 m) |
|---|---|---|---|---|---|
| Calm | 0% | 0.00 / 23.9 (n), 0.00 / 1.3 (d) | 56 / 35 | 203 / 172 | 1.5–4 cm oily capillary wrinkles |
| Breeze | ~1–3% | 0.14 / 15.8 (n), 0.51 / 12.1 (d) | 59 / 43 | 198 / 209 | 1.5–3 cm ripples, 5–10 mm foam flecks |
| Strong wind | ~10–25% | 1.36 / 11.1 (n), 1.61 / 11.3 (d) | 57 / 46 | 218 / 220 | 2–4 cm chop, 1–2 cm lace ribs, 5–10 mm drops |
| Storm | ~25–45% | 1.06 / 14.9 (n), 2.66 / 16.6 (d) | 45 / 34 | 216 / 225 | 2–5 cm chop, 1–3 cm foam webs, 3–8 mm spray |
| Rain (calm) | 0% | 0.00 / 2.2 (n), 0.00 / 1.9 (d) | 40 / 39 | 181 / 178 | 1–2 cm ring crests & crowns, 3–6 mm stalks |

---

## Cost & What Didn't Work (Honest Disclosure)

**Total API spend: `$4.1531` of `$10.00` cap (`41.5%`)** across **109 API calls** (78 kept, 31 rejected on visual/seam QA) on `gemini-nano-banana-3` (`$1.50/1M` input, `$7.50/1M` thinking/text, `$30/1M` image output) + **`$0.00` for Round 15 (`f/`: 13), Round 16 (`g/`: 8), Round 18 (`h/`: 10, `i/`: 7, `j/`: 4), Round 19 (`k/`: 8), Round 20 (`l/`: 12 + `l/NOTES.md`), and Round 21 (`m/`: 11 via built-in free `generate_image`)** (`$4.1531 + $0.00 = $4.1531 / $10.00`):
- **A:** `$1.0124` (26 calls, 18 kept) | **B:** `$1.2456` (32 calls, 24 kept) | **C:** `$0.8384` (23 calls, 20 kept) | **D:** `$0.6344` (17 calls, 10 kept) | **E:** `$0.4222` (11 calls, 6 kept) | **F:** `$0.00` (9 PNG + 4 JPG) | **G:** `$0.00` (5 PNG + 3 JPG) | **H:** `$0.00` (10 JPG) | **I:** `$0.00` (7 JPG) | **J:** `$0.00` (4 JPG) | **K:** `$0.00` (8 JPG) | **L:** `$0.00` (12 JPG + `l/NOTES.md`) | **M:** `$0.00` (11 JPG via free `generate_image`).

**What didn't work perfectly:**
- **C1 tile seams:** `04-tarred-rope.png` has a diagonal twist phase jog on TB (`2.00x`) even after retry; `02-oak-wet` (`1.62x` LR) & `03-oak-split` (`1.98x` LR) have faint horizontal-grain edge breaks (still clean TB). `05-sailcloth` & `06-wet-sand` were losslessly palette-indexed (PSNR `> 46 dB`, zero seam edit) to stay under 2 MB.
- **A `3-lace.jpg` split input & conservative steps:** `3-lace.jpg` was a stacked before/after strip; we cropped its bottom `after` panel to 16:9 for `06-shore-foam-1` and locked `-2`/`-3` to it. `03-storm-foam-1/2` stayed modest under tight pixel lock before `-3` jumped strongly; `04-bow-spray-3` & `06-shore-foam-3` slightly upgraded adjacent wave texture for blending.
- **B chained background freeze:** Tight frame-to-frame `--input` locking froze distant background swells/clouds across multi-second spans (`01-gunsmoke`, `02-splash`, `04-deckwave`); a tiny bow stub disappeared between `01-gunsmoke-3s` and `10s`.
- **D downward pitch & storm sky:** Top ~20% of `-down` views recedes ~10–20 m (~40–48° effective pitch vs strict 53°), and `04-storm-normal` darkened the nimbostratus sky (`181` vs `216–228`), depressing `> 215` pixel count vs `03-strong-normal` despite heavier foam.
- **F engine-ready parts (all 4 PASS; honest caveats):** (1) `f/foam-4ages-rgba.png` (`R≥G≥B≥A` exact, 0 violations, LR/TB `0.71–1.07x`): in sparse `A` (`7.5%` cov) tiled 3×3, one slightly larger shred cluster repeats visibly at overview scale (hide with dual-octave/rotated UVs). (2) `f/smoke-64-*.png` (`96³` C99 Navier-Stokes, `border_max_alpha=0`): late frames `f50–63` thin gradually (`max alpha ~229`) rather than reaching 0 by `f64` (drive fade via particle lifetime curve) and round slightly inside the anti-clipping sphere. (3) `f/gunfire-16-*.png`: standard pyro packing (`RGB` = pure blackbody emissive fire, `A` = combined opacity), so `f9–15` have `RGB=0` and take smoke color from 6-way `light-pos`/`light-neg`. (4) `f/oak-dry.png` + `f/oak-wet.png` (`0.00 px` grain jump, `0.9862` grad corr, healed 2 px dark border on `c/01-oak-dry.png` → LR `0.91x`, TB `0.39x`): inherits `c/01-oak-dry`'s alternating wide/narrow plank cadence.
- **G spray & mist parts (all 3 PASS after 3–4 visual iterations; honest caveats):** (1) `g/burst-64-{alpha,light-pos,light-neg}.png` (C99+OpenMP 3D Lagrangian-Eulerian hybrid: 8 Voronoi-tearing curved sheets, 68 branching Rayleigh-Plateau ropes, 9,600 velocity-streaked ballistic drops, 3,400 gossamer mist wisps, `112³` 6-way optical-depth grid, `2×` supersampled `512²→256²`, `border_max_alpha=0`): reads unmistakably as heavy liquid ropes/sheets snapping into falling droplets + fine mist rather than smoke, with strong 6-way directional relief (`f18`: `+X` L/R `74.6/115.6`, `-X` L/R `108.4/76.0`, `+Y` T/B `128.4/118.0`, `-Y` T/B `63.5/90.7`, `-Z` p10/p50/p90 `120/179/216`). Caveats: widest mid-late outer spray (`f28–48`) softens near the side anti-clipping margin, `f0` begins just after impact (`0.085s`) rather than empty, and `f63` keeps faint lingering falling mist/drops (`mean_a=1.5`, `max=170`; taper via shader lifetime curve). (2) `g/sheet-16-alpha.png` (`1024²` 4×4 RGBA, `border_max_alpha=0`): v1 failed as a solid white rectangle and v3 showed periodic stair-step bars on `f0–f2`; v4 replaced those with FBM-warped lacy crest ribbons + horizontal wind-streaked spindrift drops & mist. Caveats: single-sheet RGBA (no separate 6-way lightmap, so engine should tint with sky/sun color), and `f0–f2` crest ribbons remain slightly high-contrast before wind shear shreds them by `f3`. (3) `g/mist-16-alpha.png` (`1024²` 4×4 RGBA, `border_max_alpha=0`): v1 leaked a faint rectangular micro-droplet box on dark sea; v3 fixed that via envelope-gated curl-advected wisps (`peak alpha 114→48`, 45%→19%). Caveats: late frames `f11–f15` are intentionally very faint against bright glare skies (`luma > 215`) and work best stacked across multiple drifting world-space sprites.
- **H shore targets & 6-frame break burst (all 10 PASS, `$0.00`, 4 free retries):** `h/01` & `h/03` cleanly extended ultra-wide strips (`1280×356`/`1280×360`) to `16:9` without stretching; `h/04` cropped the right `after` half of `6-landing.jpg`; `h/05`–`h/10` stayed pixel-locked on headland/pebbles/two boulders across all 6 stages (minor caveat: foreground bottom-left swash curve stays nearly static across `h/05`–`h/07` while the offshore wave rises, throws, and lands, then surges and retreats cleanly off the boulders in `h/08`–`h/10`).
- **I breaking & impact damage (all 7 PASS, `$0.00`, 1 retry on `05-hull-hole-inside`):** `i/01→03` pixel-locked on exact same oak rail (`1/3/8` hatchet blows); `i/05` v1 rejected for wedged ball on beam, v2 clean; caveat: `i/07-mast-nearly-through` right-side peel bows outward slightly dramatically for pure tension/compression bending.
- **J wood & sky targets (all 4 PASS, `$0.00`):** `j/01..04` lock camera/framing/lighting to `03-deck-at-sunset`, `12-deck-in-rain`, `01-noon-breeze`, and `clouds` (`after` panel expanded cleanly to 16:9); HUD/people removed; because `clouds.jpg` is a 3-panel strip (`1100×248` middle strip) vs 16:9 `j/04`, cloud measurements used matched feature crops.
- **K capsize sequence & own-deck heel (all 8 PASS, `$0.00`, 2 free retries on `02`/`08`):** `k/01`–`k/06` hold tight foreground-rail camera lock across `broadside → 45–50° → 90° flat → 135° → 180° bottom-up → stern-down plunge` (caveats: chained clouds/far-right crest stay nearly static, and the inverted hull in `04`–`06` reads slightly larger/closer in frame than `01`–`03`); `k/07`–`k/08` hold exact own-deck continuity (caveat: `k/08` reads closer to `~50–55°` with rail awash rather than a full wall-like `70°` submerged rail).
- **L deck wave coming aboard (`12` PASS + [`l/NOTES.md`](./l/NOTES.md), `$0.00`, 1 free retry on `l/10`):** `l/01`–`l/08` stay pixel-locked to `12-deck-after.jpg` across `-0.5 s → +8 s` (caveats: distant clouds/far-right crest stay static across `05–08` and deck heel stays fixed; port cannons occluded in `12-deck-after` appear cleanly); `l/10` v1 rejected for outward waterfall look, v2 floods inward cleanly with a secondary aft hull spill; `l/12` uses an open waist freeing port beside the gun carriage for clear `2 m` drainage readability.
- **M night lighting targets (all 11 PASS, `$0.00`, 4 free retries on `01`/`03`/`08`/`10`):** `m/01`–`m/10` lock geometry/camera/waves to `12-deck-after.jpg` and `15-ship-after.jpg` across 5 night conditions plus `m/11` `2.5 m` lantern close-up; caveats: `m/08` & `m/10` upper sails stay at `Y 34–43` (flagged in `1-night.md` as playable dark-adapted ceiling rather than zero-lux black), and `m/03`'s low moon sits tucked behind the starboard sail edge.

---

## Complete File Catalog (151 Kept Images + `l/NOTES.md`: 78 API + 13 `f/` + 8 `g/` + 10 `h/` + 7 `i/` + 4 `j/` + 8 `k/` + 12 `l/` + 11 `m/`)

| File | T | Words Used to Make It |
|---|---|---|
| `a/01-noon-breeze-1.jpg` | A | Keep `01-noon-breeze` ship/sky/swells; subtle small wind wavelets, darker hollows |
| `a/01-noon-breeze-2.jpg` | A | Keep `01-noon-breeze`; multi-scale sharp wind waves, darker navy-teal hollows |
| `a/01-noon-breeze-3.jpg` | A | Keep `01-noon-breeze`; photographic nested chop & capillary ripples, deep navy hollows |
| `a/02-sun-path-1.jpg` | A | Keep `02-morning-into-the-sun`; subtly split glare sheet into shimmer bands |
| `a/02-sun-path-2.jpg` | A | Keep `02-morning-into-the-sun`; darken 60% glare sheet to slate troughs + sparkling ridges |
| `a/02-sun-path-3.jpg` | A | Keep `02-morning-into-the-sun`; deep slate water + razor-sharp single pinpoint sun glints |
| `a/03-storm-foam-1.jpg` | A | Keep `05-storm-from-above`; crisper breaking whitecap crests & cleaner foam lines |
| `a/03-storm-foam-2.jpg` | A | Keep `05-storm-from-above`; sharper sunlit/shadowed crests, lacy ribbons & faint teal sub-foam |
| `a/03-storm-foam-3.jpg` | A | Keep `05-storm-from-above`; gale whitecaps, spindrift, Langmuir windrows & spiderweb lace |
| `a/04-bow-spray-1.jpg` | A | Keep `9-bow-after`; refine soft smear & coarse dots into cleaner wisps & fine droplets |
| `a/04-bow-spray-2.jpg` | A | Keep `9-bow-after`; remove dark bar, add crisp frothy tearing sheets & golden droplets |
| `a/04-bow-spray-3.jpg` | A | Keep `9-bow-after`; 1/2000s tearing translucent water curtains, ligaments & backlit droplets |
| `a/05-deck-wet-1.jpg` | A | Keep `9-deck-after`; subtle damp wood sheen reflecting sky, soften milky decals |
| `a/05-deck-wet-2.jpg` | A | Keep `9-deck-after`; dark soaked oak planks, glossy sky/sail reflections & seam rivulets |
| `a/05-deck-wet-3.jpg` | A | Keep `9-deck-after`; rain-slicked oak, crisp distorted mast/sail reflections & lacy foam |
| `a/06-shore-foam-1.jpg` | A | Bottom `after` of `3-lace` in 16:9; subtly crisper ragged foam lace on wet sand |
| `a/06-shore-foam-2.jpg` | A | Lock to `06-shore-foam-1`; bubbly foam webs, scalloped sunlit rims & dark wet-sand cells |
| `a/06-shore-foam-3.jpg` | A | Lock to `06-shore-foam-1`; macro 3D bubbly lace casting micro-shadows on wet sand/pebbles |
| `b/01-gunsmoke-0p1s.jpg` | B | Side hull gunport, straight horizontal muzzle flame + tight white-cream burst, no turquoise |
| `b/01-gunsmoke-0p3s.jpg` | B | From `0p1s`: flame retracted to dying ember, expanding bright white-cream cauliflower puff |
| `b/01-gunsmoke-1s.jpg` | B | From `0p3s`: no flame, dense opaque chalk-white to pale-grey billowing cloud pushing right |
| `b/01-gunsmoke-3s.jpg` | B | From `1s`: cloud detached from muzzle, drifting right & curling upward, looser grey-white folds |
| `b/01-gunsmoke-10s.jpg` | B | From `3s`: muzzle clear, wider softer partly-translucent grey-white cloud in right half |
| `b/01-gunsmoke-30s.jpg` | B | From `10s`: thinned stretched semi-transparent grey-white veil, horizon showing through |
| `b/01-gunsmoke-90s.jpg` | B | From `30s`: hull & sea clear, faint ghostly grey-white haze far downwind at right edge |
| `b/02-splash-0p05s.jpg` | B | Open overcast sea, violent impact cavity + low sharp outward radial white splash crown |
| `b/02-splash-0p2s.jpg` | B | From `0p05s`: expanded splash crown + jagged central Worthington jet rising halfway |
| `b/02-splash-0p5s.jpg` | B | From `0p2s`: outer crown collapsed, tall jagged Worthington jet peaking into overcast sky |
| `b/02-splash-1s.jpg` | B | From `0p5s`: crater filled with boil, jet collapsing to broad dome & falling spray curtains |
| `b/02-splash-2s.jpg` | B | From `1s`: dome collapsed below horizon, sky clear, low spray rain onto wide white boil ring |
| `b/02-splash-5s.jpg` | B | From `2s`: zero airborne spray, wide ragged lacy white surface foam ring & damped ripples |
| `b/03-breaker-1-rising.jpg` | B | Along-shore overcast beach, wet sand left, steep rising translucent green-grey swell |
| `b/03-breaker-2-lip.jpg` | B | From `1-rising`: steeper concave face, thinned crest pitching left into feathered lip |
| `b/03-breaker-3-curled.jpg` | B | From `2-lip`: crest curled into hollow cylindrical plunging barrel tube, spray off crest |
| `b/03-breaker-4-falling.jpg` | B | From `3-curled`: barrel collapsed, lip slammed into trough exploding to turbulent whitewater |
| `b/03-breaker-5-runup.jpg` | B | From `4-falling`: broad bright frothy white swash sheet rushing up wet dark sand/shingle |
| `b/03-breaker-6-runback.jpg` | B | From `5-runup`: foam draining back exposing mirror-wet dark sand & thin lacy filaments |
| `b/04-deckwave-1-arriving.jpg` | B | Unmanned sloped oak deck, stormy grey sky, dark foaming wave crest lipping over left rail |
| `b/04-deckwave-2-ondeck.jpg` | B | From `1-arriving`: solid white-green seawater sheet crashing over left rail onto deck/hatch |
| `b/04-deckwave-3-lowside.jpg` | B | From `2-ondeck`: outer wave subsided, churning ankle-deep foam surge hitting right scuppers |
| `b/04-deckwave-4-pouring.jpg` | B | From `3-lowside`: left deck bare gleaming wet oak, frothy water gushing out right scuppers |
| `b/04-deckwave-5-wet1min.jpg` | B | From `4-pouring`: 1 min later, surge gone, dark soaked glistening oak + tiny seam foam flecks |
| `c/01-oak-dry.png` | C | Seamless 1:1 PBR albedo, dry salt-greyed horizontal oak planks, dark caulked seams, flat light |
| `c/02-oak-wet.png` | C | Seamless 1:1 PBR albedo, dark water-soaked wet oak planks, black seams, shadowless zero glare |
| `c/03-oak-split.png` | C | Seamless 1:1 PBR albedo, freshly split pale-blonde oak fibers straight horizontal, flat light |
| `c/04-tarred-rope.png` | C | Seamless 1:1 PBR albedo, tightly laid vertical dark tarred 3-strand hemp ropes, flat light |
| `c/05-sailcloth.png` | C | Seamless 1:1 PBR albedo, old woven off-white linen sailcloth, 2 vertical seams, salt mottling |
| `c/06-wet-sand.png` | C | Seamless 1:1 PBR albedo, dark damp coastal wet sand with fine shell/mineral grit, zero glare |
| `c/07-foam-1-fresh.png` | C | White-on-#000000 mask: stage 1 dense bright bubbly sea foam with small ragged holes |
| `c/08-foam-2-medium.png` | C | White-on-#000000 mask: stage 2 medium lacy net of crisp white foam ribs & cellular holes |
| `c/09-foam-3-thin.png` | C | White-on-#000000 mask: stage 3 thin stretched wispy white foam web filaments |
| `c/10-foam-4-fading.png` | C | White-on-#000000 mask: stage 4 sparse broken fading white foam shreds (~5% area) |
| `c/11-smoke-1.png` | C | White-on-#000000 VFX sprite: centered compact cauliflower gunsmoke puff, wide black margin |
| `c/12-smoke-2.png` | C | White-on-#000000 VFX sprite: centered asymmetrical turbulent curling smoke puff |
| `c/13-smoke-3.png` | C | White-on-#000000 VFX sprite: centered wind-sheared diagonal smoke puff |
| `c/14-smoke-4.png` | C | White-on-#000000 VFX sprite: centered wispy dispersing translucent smoke plume puff |
| `c/15-spray-1.png` | C | White-on-#000000 VFX sprite: centered explosive upward fan of white spray mist & droplets |
| `c/16-spray-2.png` | C | White-on-#000000 VFX sprite: centered angled wind-driven bow spray sheet breaking into drops |
| `c/17-spray-3.png` | C | White-on-#000000 VFX sprite: centered tall narrow cannonball splash column burst |
| `c/18-spray-4.png` | C | White-on-#000000 VFX sprite: centered fine feathered sea-spray mist plume & outer pinpricks |
| `c/19-drops-1-fine.png` | C | White-on-#000000 mask sheet: evenly scattered isolated tiny varied white water droplets |
| `c/20-drops-2-streaks.png` | C | White-on-#000000 mask sheet: evenly distributed ~20° wind-slanted white rain/spray streaks |
| `d/01-calm-normal.jpg` | D | 4m eye, 50° lens, overcast noon horizon, Beaufort 0–1 glassy swell, zero foam |
| `d/01-calm-down.jpg` | D | 4m eye, 50° lens, steep down 3m away, overcast noon, dark glassy swell & cm ripples |
| `d/02-breeze-normal.jpg` | D | 4m eye, 50° lens, overcast noon horizon, Beaufort 3–4 chop, sparse isolated whitecaps (~2%) |
| `d/02-breeze-down.jpg` | D | 4m eye, 50° lens, steep down 3m away, overcast noon, 15–50cm wavelets, 1 small whitecap |
| `d/03-strong-normal.jpg` | D | 4m eye, 50° lens, overcast noon horizon, Beaufort 6–7 rough waves, frequent whitecaps/windrows |
| `d/03-strong-down.jpg` | D | 4m eye, 50° lens, steep down 3m away, overcast noon, steep slopes, breaker & lacy bubble webs |
| `d/04-storm-normal.jpg` | D | 4m eye, 50° lens, overcast noon horizon, Beaufort 9–10 gale swells, heavy foam & spindrift |
| `d/04-storm-down.jpg` | D | 4m eye, 50° lens, steep down 3m away, overcast noon, violent foam mats, flying spray & hollows |
| `d/05-rain-normal.jpg` | D | 4m eye, 50° lens, overcast noon horizon, steady rain + calm sea, leaden swell & rain haze |
| `d/05-rain-down.jpg` | D | 4m eye, 50° lens, steep down 3m away, overcast noon, edge-to-edge raindrop rings & crowns |
| `e/01-broadside-line.jpg` | E | Wet waist deck, 3 ships 120–550m firing broadsides in smoke/rain, left amber twilight break |
| `e/02-smoke-bank-flash.jpg` | E | Wet deck & gun, thick smoke bank 100–250m glowing orange inside, 2 masts above, 3rd at 500m |
| `e/03-quarterdeck-rain.jpg` | E | Elevated wet quarterdeck past own rigging, 3 ships in smoke & heavy rain 150–600m, right dusk |
| `e/04-close-engagement.jpg` | E | Tight deck view past wet cannons at rival ship ~100m firing broadside, 2 ships 350–600m |
| `e/05-after-salvo-drift.jpg` | E | Seconds after salvo, choking backlit pale smoke rolling over wet deck, veiling 3–4 ships |
| `e/06-twilight-squall.jpg` | E | Late-evening rain squall from wet deck w/ raindrop splashes, 3 dark ship silhouettes, 2 flashes |
| `f/foam-4ages-rgba.png` | F | Python/SciPy 5-scale toroidal Plateau-cell foam (`1024²` RGBA, `R≥G≥B≥A`, 0 seam, `$0`) |
| `f/proof-foam-3x3.jpg` | F | Proof: 3×3 tiled R/G/B/A foam + continuous R→G→B→A→0 ramp + 1:1 4-corner seam zoom |
| `f/smoke-64-alpha.png` | F | C99+OpenMP `96³` Navier-Stokes 64-step rolling smoke puff alpha (`2048²` 8×8 L PNG, `$0`) |
| `f/smoke-64-light-pos.png` | F | C99 `96³` 6-way smoke lightmap: Right `+X`→R, Above `+Y`→G, Front `+Z`→B (`2048²` RGB, `$0`) |
| `f/smoke-64-light-neg.png` | F | C99 `96³` 6-way smoke lightmap: Left `-X`→R, Below `-Y`→G, Behind `-Z`→B (`2048²` RGB, `$0`) |
| `f/proof-smoke-strip.jpg` | F | Proof: smoke frames `1, 8, 16, 28, 44, 60` relit under sunset, orange flash, and overcast |
| `f/gunfire-16-rgba.png` | F | C99 `96³` 16-step straight `+X` cannon blast: blackbody fire RGB + opacity A (`1024²` 4×4, `$0`) |
| `f/gunfire-16-light-pos.png` | F | C99 `96³` 6-way gunfire smoke lightmap `+X/+Y/+Z` aligned 1:1 (`1024²` 4×4 RGB, `$0`) |
| `f/gunfire-16-light-neg.png` | F | C99 `96³` 6-way gunfire smoke lightmap `-X/-Y/-Z` aligned 1:1 (`1024²` 4×4 RGB, `$0`) |
| `f/proof-gunfire-strip.jpg` | F | Proof: all 16 gunfire steps on dark backdrop + 8 key steps over evening sky w/ 6-way relight |
| `f/oak-dry.png` | F | Python 2D periodic Poisson stitch of `c/01-oak-dry.png` (`1024²` RGB, LR `0.91x`/TB `0.39x`, `$0`) |
| `f/oak-wet.png` | F | Linear Lekner-Dorf pore-saturated wet oak from `f/oak-dry.png` (`0.00 px` jump, `0.986` corr, `$0`) |
| `f/proof-oak-3x3.jpg` | F | Proof: 3×3 dry oak, 3×3 wet oak, diagonal dry→wet wipe & 1:1 4-corner seam zooms |
| `g/burst-64-alpha.png` | G | C99+OpenMP 3D hull-wave burst: Voronoi sheets, Rayleigh-Plateau ropes, drops & mist (`2048²` 8×8 RGBA, `$0`) |
| `g/burst-64-light-pos.png` | G | C99 `112³` 6-way burst lightmap: Right `+X`→R, Above `+Y`→G, Front `+Z`→B (`2048²` 8×8 RGB, `$0`) |
| `g/burst-64-light-neg.png` | G | C99 `112³` 6-way burst lightmap: Left `-X`→R, Below `-Y`→G, Behind `-Z`→B w/ Mie rim (`2048²` 8×8 RGB, `$0`) |
| `g/sheet-16-alpha.png` | G | C99+OpenMP 16-step strong `+X` wind-sheared crest spindrift ribbons, drop streaks & mist (`1024²` 4×4 RGBA, `$0`) |
| `g/mist-16-alpha.png` | G | C99+OpenMP 16-step thin curl-drifting post-breaker sea-mist veil, peak alpha `45%→19%` (`1024²` 4×4 RGBA, `$0`) |
| `g/proof-burst-strip.jpg` | G | Proof: burst frames `f0, f4, f10, f18, f28, f40, f52, f60` 6-way relit on dark storm sea & backlit bright sky |
| `g/proof-sheet-strip.jpg` | G | Proof: wind-sheet frames `f0, f2, f5, f8, f11, f14` composited from saved PNG on dark storm sea & bright sky |
| `g/proof-mist-strip.jpg` | G | Proof: hanging mist frames `f0, f2, f5, f8, f11, f14` composited from saved PNG on dark storm sea & bright sky |
| `h/01-wave-at-shore-real.jpg` | H | Real-water photo edit of `07-wave-at-the-shore.jpg`: same golden beach/posts/rocks/sky, real plunging surf, spray & lace (`$0`) |
| `h/02-shore-in-rain-real.jpg` | H | Real-water photo edit of `08-shore-in-rain.jpg`: same overcast rainy cobble beach/boathouse/ship, real surf, stone lace & rain rings (`$0`) |
| `h/03-curl-real.jpg` | H | Real-water photo edit of `2-curl.jpg` (breakers half): same golden shore/shack/posts, close-up translucent hollow curl & spindrift (`$0`) |
| `h/04-landing-real.jpg` | H | Real-water photo edit of `6-landing.jpg` (after half): same close-up angle/light, ragged pitching lip, impact splash & capillary glints (`$0`) |
| `h/05-wave-1-rises.jpg` | H | Locked-tripod eye-height shore burst 1/6: steep unbroken backlit olive-green swell rising concave off dark pebble beach (`$0`) |
| `h/06-wave-2-lip-throws.jpg` | H | Locked-tripod shore burst 2/6: crest pitches forward throwing feathered translucent green lip over dark hollow + offshore spray (`$0`) |
| `h/07-wave-3-lands.jpg` | H | Locked-tripod shore burst 3/6: lip slams into trough, hollow pocket collapsing in tall vertical splash & backlit spray plumes (`$0`) |
| `h/08-wave-4-boils.jpg` | H | Locked-tripod shore burst 4/6: turbulent aerated whitewater bore boiling rightward with tumbling self-shadowed rollers & mist (`$0`) |
| `h/09-wave-5-runs-up.jpg` | H | Locked-tripod shore burst 5/6: thin frothy swash sheet rushing far up wet beach around the two boulders with scalloped rim (`$0`) |
| `h/10-wave-6-runs-back.jpg` | H | Locked-tripod shore burst 6/6: thin glassy backwash draining seaward, exposing mirror-wet dark sand, pebbles & stranded lace (`$0`) |
| `i/01-rail-1-blow.jpg` | I | Weathered oak ship rail, locked 3/4 overcast daylight; 1 sharp hatchet chop ~2 cm V-notch exposing pale heartwood + tiny curled chips (`$0`) |
| `i/02-rail-3-blows.jpg` | I | Locked to `01-rail-1-blow`; 3 hatchet blows widening notch ~5 cm deep with stepped walls, torn fibers & scattered pale chips (`$0`) |
| `i/03-rail-8-blows.jpg` | I | Locked to `02-rail-3-blows`; 8 hatchet blows chopping >65% through oak rail, hanging shards, grain splits & chip pile on rail/deck (`$0`) |
| `i/04-hull-hole-outside.jpg` | I | Exterior dark weathered oak ship hull strakes; clean ~13 cm round cannonball entry hole, inward-crushed rim, grain splits & pale fibers (`$0`) |
| `i/05-hull-hole-inside.jpg` | I | Gun deck interior looking out through ~3x wider blown-out cannonball exit crater, shattered framing beam, dagger oak splinters & deck debris (`$0`) |
| `i/06-crate-sword.jpg` | I | Weathered wooden crate on wet deck planks; diagonal sword slash across two thin slats splitting upper slat along grain into pale splinters (`$0`) |
| `i/07-mast-nearly-through.jpg` | I | Vertical weathered ship mast chopped 75–80% through from left, listing under tension with peeling vertical splinters on back fiber strip (`$0`) |
| `j/01-deck-sunset-real.jpg` | J | Matching real-photo target for `03-deck-at-sunset`: salt-bleached oak planks, weathered brick bulwark, cool grey-tan mast, clean sunset clouds (`$0`) |
| `j/02-deck-rain-real.jpg` | J | Matching real-photo target for `12-deck-in-rain`: rain-soaked dark silver-taupe planks w/ puddles, non-orange wet mast, luminous overcast sky (`$0`) |
| `j/03-noon-breeze-real.jpg` | J | Matching real-photo target for `01-noon-breeze`: weathered pale ochre-taupe hull band, crisp off-white flax sails, luminous white/slate noon cumuli (`$0`) |
| `j/04-clouds-real.jpg` | J | Matching real-photo target for `clouds` (`after` panel): golden-hour ivory cumulus tops, clean cool slate-blue bellies, azure coastal sky (`$0`) |
| `k/01-caught-broadside.jpg` | K | Locked-rail 60 m storm sequence 1/6: unnamed ~25 m wooden square-rigged brig caught broadside on steep 8 m breaking wave (`$0`) |
| `k/02-heels-past-rail.jpg` | K | Locked to `01-caught-broadside` (2/6): brig heeling ~45–50°, leeward rail buried in whitewater, wet deck tilted into view (`$0`) |
| `k/03-on-her-side.jpg` | K | Locked to `02-heels-past-rail` (3/6): knocked down flat at 90° beam ends, deck vertical and both masts/sails flat in storm sea (`$0`) |
| `k/04-rolls-over.jpg` | K | Locked to `03-on-her-side` (4/6): rolling past ~135° inverted, dark bottom planking/keel heaving skyward as masts submerge (`$0`) |
| `k/05-bottom-up.jpg` | K | Locked to `04-rolls-over` (5/6): floating completely bottom-up (180° keel up) in storm swells with broken spars and rigging (`$0`) |
| `k/06-goes-down.jpg` | K | Locked to `05-bottom-up` (6/6): overturned dark hull plunging steeply stern-first beneath churning foam, spray and debris (`$0`) |
| `k/07-deck-30deg.jpg` | K | Unmanned own-deck view looking forward at ~30° starboard heel: tilted horizon, water lipping scuppers, strained guns and crates (`$0`) |
| `k/08-deck-70deg.jpg` | K | Chained from `07-deck-30deg` at extreme ~50–55°+ heel: steep wet oak deck, waves surging past mast base, starboard rail awash (`$0`) |
| `l/01-deck-m0p5s.jpg` | L | Locked to `12-deck-after` (`-0.5 s`): bare mirror-wet dark oak foredeck; steep dark-teal foaming crest rising above port bow rail (`$0`) |
| `l/02-deck-0p0s.jpg` | L | Chained (`0.0 s`): translucent green-white wave lips directly over port cap rail with backlit spray bursting onto windward planks (`$0`) |
| `l/03-deck-0p2s.jpg` | L | Chained (`+0.2 s`): thick continuous emerald-green tongue vaults port rail, slamming left planks into explosive white impact curtain (`$0`) |
| `l/04-deck-0p5s.jpg` | L | Chained (`+0.5 s`): `15–30 cm` frothy bore (dark translucent green under tumbling white lip) sweeps center deck past mast & hatch (`$0`) |
| `l/05-deck-1p0s.jpg` | L | Chained (`+1.0 s`): port rail clear; deep green-white surge slams starboard bulwark/guns in tall sunlit vertical splash fan (`$0`) |
| `l/06-deck-2p0s.jpg` | L | Chained (`+2.0 s`): port half bare gleaming wet oak w/ torn foam tails; `10–25 cm` swirling frothy pool draining out starboard side (`$0`) |
| `l/07-deck-4p0s.jpg` | L | Chained (`+4.0 s`): bulk surge gone; thin `1–3 cm` glassy rivulets & broken spiderweb foam lace streaming along seams to starboard (`$0`) |
| `l/08-deck-8p0s.jpg` | L | Chained (`+8.0 s`): deck cleared to mirror-slick dark oak reflecting golden sail/sky; tiny stranded foam flecks in starboard scuppers (`$0`) |
| `l/09-outside-0p0s.jpg` | L | Exterior low 3/4 port bow (`0.0 s`): same evening ship/sails; steep dark-green breaking wave climbs hull and curls over port waist rail (`$0`) |
| `l/10-outside-0p5s.jpg` | L | Chained exterior (`+0.5 s`): higher dark-green crest bridges port rail flooding waist around foremast w/ backlit spindrift blowing downwind (`$0`) |
| `l/11-close-front-2m.jpg` | L | `2 m` low close-up of `6–15 cm` advancing surge: thin clear glassy leading tongue w/ scalloped rim ahead of tumbling white-jade roller (`$0`) |
| `l/12-close-bulwark-2m.jpg` | L | `2 m` close-up of `20–35 cm` starboard bulwark pileup: vertical clear/white splash sheet up red planks & frothy gush out waist opening (`$0`) |
| `l/NOTES.md` | L | Per-image `[seen]` visual breakdown (wave origin, white vs clear, thickness, foam tearing) + shader takeaways for `l/01..12` |
| `m/01-deck-full-high.jpg` | M | Locked to `12-deck-after`: clear starry night, high full moon (~55–65°); desaturated cool silver-slate sails/mast, crisp wet-plank reflections, near-black bulwark shade (`$0`) |
| `m/02-ship-full-high.jpg` | M | Locked to `15-ship-after`: clear starry night, high full moon; pale silver-grey lit sails, dark near-black hull flank, crisp lunar glints on black-navy swells (`$0`) |
| `m/03-deck-full-low.jpg` | M | Locked to `12-deck-after`: full moon low ahead behind bow/sail; dark backlit sail w/ silver rim, blazing narrow silver glitter path on sea & grazing wet-deck glare (`$0`) |
| `m/04-ship-full-low.jpg` | M | Locked to `15-ship-after`: full moon low (~8–12°) behind ship near horizon; dark hull silhouette, razor silver rim on yards/sails/spray, blazing silver water corridor (`$0`) |
| `m/05-deck-half-cloud.jpg` | M | Locked to `12-deck-after`: half moon veiled by drifting silver-rimmed night clouds; dimmer softer slate-grey light, patchy subdued wet-plank sheen & muted glints (`$0`) |
| `m/06-ship-half-cloud.jpg` | M | Locked to `15-ship-after`: half moon & broken dark clouds; softer lower-contrast pale-grey sails, dark moody sea w/ muted scattered glints under cloud breaks (`$0`) |
| `m/07-deck-nomoon-lanterns.jpg` | M | Locked to `12-deck-after`: pitch-black moonless starry sky + Milky Way; two warm `2200 K` oil lanterns (mast & stbd gun) casting `2–5 m` amber pools & spray glow (`$0`) |
| `m/08-ship-nomoon-lanterns.jpg` | M | Locked to `15-ship-after`: moonless starry night & faint horizon; dark ship silhouette lit only by two warm stern/waist lanterns spilling tight amber shimmer onto water (`$0`) |
| `m/09-deck-storm-lanterns.jpg` | M | Locked to `12-deck-after`: moonless overcast night storm (zero stars) + driving rain; two warm amber deck lanterns lighting glistening planks & swirling port spray (`$0`) |
| `m/10-ship-storm-lanterns.jpg` | M | Locked to `15-ship-after`: moonless overcast storm night + rain/mist; dark ship silhouette w/ two misty golden-amber lanterns catching nearby wet hull, mist & foam (`$0`) |
| `m/11-close-lantern-deck.jpg` | M | `2.5 m` deck close-up (matched timber/gun/mast style) of hanging brass oil lantern on moonless night: hot core, `1–3 m` amber wet-oak pool, fast `1/r²` falloff to black past `5–6 m` (`$0`) |

