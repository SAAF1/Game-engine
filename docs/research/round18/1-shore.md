# Round 18 — A Shore in Photos (`h/01`–`h/10`)

Comparing our four engine shots (`07-wave-at-the-shore.jpg`, `08-shore-in-rain.jpg`, `2-curl.jpg`, `6-landing.jpg`) against real-water edits (`h/01`–`h/04`) and a 6-frame locked-tripod shore-break burst (`h/05`–`h/10`), ranked by what the eye sees first.

### 1. Empty air over breaking crests — no lip spindrift or landing splash plumes
- **[seen]** `07-wave-at-the-shore.jpg`, `2-curl.jpg`, `08-shore-in-rain.jpg`, and `6-landing.jpg` show empty air over curling crests and impact lines (two flecks in `6-landing.jpg`). `h/01`, `h/03`, `h/04`, and `h/06`–`h/08` show backlit spindrift off pitching lips (`h/06`), vertical splash curtains on impact (`h/04`, `h/07`), and hanging bore mist (`h/08`).
- **[read]** `water.wesl:2598-2600,2799-2806` and `spray.rs:27-28` poll `swash()` 6× per `10 m` cell every `2.2 s`, decoupled from `topple()` `stage`; upward speed caps at `0.8 + 2.2 * up * most` (`water.wesl:2830`); `water.wesl:2881` fades mist within `4–16 m` (`smoothstep(4.0, 16.0, away)`).
- **Fix:** Drive shore spray from `front_at()`/`topple()` `stage` (`0.2..0.9` crest mist; `0.85..1.4` bursts `v.y = 2.5..5.5 m/s`), poll every `0.5 s`, and relax mist fade (`water.wesl:2881`) to `1.5..4.0 m` when `on.share > 0.5`.

### 2. Flat, muddy swash foam — no billowing bore roller or raised run-up rim
- **[seen]** Swash in `07-wave-at-the-shore.jpg` and `2-curl.jpg` reads as mottled grey-brown camo; `08-shore-in-rain.jpg` pastes flat blotches without a rim. `h/01`, `h/02`, `h/08`, and `h/09` show billowing, self-shadowed rollers (`h/08`), crisp bubble lace (`h/01`–`h/02`), and a raised scalloped foam lip climbing sand (`h/09`).
- **[read]** `foam_color` (`water.wesl:1581-1583`) dims thin foam to `vec3(0.36, 0.45, 0.48)` and caps thick foam at `vec3(0.70, 0.77, 0.83)`; `veil = 0.2` (`water.wesl:1625`) greys holes; `tongue_at()` (`water.wesl:1751-1757`) tapers flat; `water.wesl:2420` multiplies `bubbles` by `smoothstep(0.0, 0.03, depth)`, erasing the leading edge.
- **Fix:** Raise bright `foam_color` to `vec3(0.88, 0.91, 0.93)` and cut `veil` to `0.06` (`water.wesl:1582,1625`); add a `2–4 cm` rim bump for `part < RISING` (`swash.wesl:90`, `water.wesl:1755`); keep full `bubbles` to `depth = 0` on rising swash (`water.wesl:2420`).

### 3. Stepped, rubbery curling lip instead of a ragged liquid curtain
- **[seen]** `6-landing.jpg` shows faceted steps along the curved lip and a stiff overhang; `2-curl.jpg` ends in a dark-rimmed flap on the left. `h/03`, `h/04`, and `h/06` show a thin, scalloped translucent curtain tearing into liquid fingers and drops.
- **[read]** `breaker.rs:18` (`SQUARE = 8.0`) and `grid.rs:35` (`SQUARE_CELLS = 44`) give `~18 cm` rest spacing across `KNOTS = 6.0` (`breaker.wesl:33-35,58-72`), snapped into a crease by `onto_lip()` (`water.wesl:1863-1880`). `water.wesl:2339-2346` paints `under` gaps as opaque dark `fall.hollow` instead of eroding the silhouette.
- **Fix:** Warp `topple()`'s `ahead` density near `LIP` (`breaker.wesl:44-72`) to pack existing vertices into the fold, and alpha-discard thin `under` gaps (`water.wesl:2344-2346`) to carve liquid fingers.

### 4. Heavy dark-teal wave wall missing sunlit olive-emerald translucency
- **[seen]** Steep wave faces in `07-wave-at-the-shore.jpg`, `2-curl.jpg`, and `6-landing.jpg` look dark charcoal-teal up to the crest. `h/01`, `h/03`, `h/04`, `h/05`, and `h/06` glow warm olive-emerald through the upper wall, deepening only at the base.
- **[read]** `water.wesl:2490` passes open-sea `thin` (`water.wesl:2426`) to `shine_through()` instead of shore `thinned` (`water.wesl:2358`). `shine_through()` (`water.wesl:2123-2138`) uses tiny `vec3(0.009, 0.034, 0.021)` gated by `pow(toward, 3.0)` (`water.wesl:2131`), vanishing under side sun; `backlit` (`water.wesl:2433`) is dim `vec3(0.045, 0.13, 0.105)`.
- **Fix:** Pass `max(thin, thinned)` at `water.wesl:2490`, add wrap floor `0.35 + 0.65 * pow(toward, 2.0)` in `shine_through()`, and warm `backlit`/`shine_through` (`water.wesl:2433,2137`) to `vec3(0.07, 0.18, 0.08)` / `vec3(0.035, 0.085, 0.032)`.

### 5. Blacked-out hollow barrel and harsh curl-end seam
- **[seen]** Barrel undersides in `2-curl.jpg` (left) and `07-wave-at-the-shore.jpg` (center) crush near-black and pinch off abruptly. `h/01`, `h/03`, and `h/06` stay shadowed yet luminous with green roof glow and spilling shoulder foam.
- **[read]** `water.wesl:2497` scales final light by `1.0 - 0.75 * fall.hollow` *after* `shine_through()`, and `water.wesl:2376-2377` adds `0.8 * turned` at curl ends. `front_at()` (`water.wesl:1823,1840`, `breaker.rs:24` `REACH = 26 m`) fades curls without shoulder foam.
- **Fix:** Soften `water.wesl:2497` to `1.0 - 0.45 * fall.hollow` *before* `shine_through()`, and boost spilling `surf` (`water.wesl:2348`) across the `w.strength` taper.

### 6. Matte, bumpy wet sand lacking mirror sky sheen and stranded lacy webs
- **[seen]** Exposed wet sand in `07-wave-at-the-shore.jpg`, `08-shore-in-rain.jpg`, and `2-curl.jpg` looks dull matte brown with faint grey foam. `h/05`–`h/10` (especially `h/10`) gleam like a dark sky-reflecting mirror with crisp stranded foam rings around pebbles.
- **[read]** `wet.wesl:95-96` jitters shiny normals by `0.6 * bumps`, `wet.wesl:101` floors `perceptual_roughness` at `0.2`, `wet.wesl:104` cuts distant shine to `0.22`, and foam decays in `3.0 s` (`wet.wesl:56`).
- **Fix:** Drop shiny bump to `0.08` (`wet.wesl:96`), roughness floor to `0.05` (`wet.wesl:101`), remove the `0.22` distance kill (`wet.wesl:104`), and extend foam decay to `10.0 s` (`wet.wesl:56`).

### 7. No foam collars around cobbles and buried raindrop rings in rain swash
- **[seen]** `08-shore-in-rain.jpg` smears swash past cobbles with zero raindrop rings on thin water; `07-wave-at-the-shore.jpg` rocks lack foam collars. `h/02` and `h/09`–`h/10` wrap tight foam lace around every stone and pockmark rainy swash with glinting rings (`h/02`).
- **[read]** `shore.rs:125` quantizes `Floor` at `cell >= 1.0 m`, hiding sub-metre stones from `depth_ashore()` (`water.wesl:2308`). `water.wesl:2369-2372` overwrites thin-film `slope` with static noise while heavy `surf` (`water.wesl:2322`) masks `fallen.slope`/`fallen.white` (`water.wesl:2277,2420`).
- **Fix:** Blend `DEPTH_PREPASS` vertical clearance into `depth` below `0.3 m` for stone collars, trim swash `surf` by `1.0 - 0.35 * sea.rain`, and keep `fallen.slope` unattenuated on thin rain films (`water.wesl:2373`).

### 8. Uniform sausage wave ridge and coarse, plastic wave-face glints
- **[seen]** `07-wave-at-the-shore.jpg` and `08-shore-in-rain.jpg` break as one continuous uniform ridge; `6-landing.jpg` breaks sunlight into broad blobby streaks. `h/01`, `h/03`, `h/04`, and `h/06` break in staggered peeling sections with crisp capillary sparkle (`h/04`).
- **[read]** `swash.wesl:68-76` modulates phase/height only at `1/64..1/4 m⁻¹` around one `shore.rate` (`shore.rs:185`), and `water.wesl:2317,2353` damps `water.slope` to `0.35`, leaving coarse `lumps()` (`water.wesl:1889-1891`) normals.
- **Fix:** Strengthen `1/8 m⁻¹` along-shore phase/height variation in `early()`/`size_of()` (`swash.wesl:69-75`) for `6–15 m` peeling sections, and raise clear-face `water.slope` retention (`water.wesl:2317`) to `0.60`.
