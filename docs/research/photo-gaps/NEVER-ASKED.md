# What We Never Thought to Ask (Part B) & Ocean Motion Timescales (Part C)

> **Scope:** Thread 4 of the `PHOTO-GAPS` investigation.
> **Part B** starts from 12 ordinary-to-unusual moments a real sailor sees across a full day at sea (`4-01.jpg` – `4-12.jpg`, generated *before* auditing the engine), then audits our codebase (`crates/eng-bevy/src/water/`, `cinema/`, `surface/`, `assets/looks/`, `assets/skies/`, `crates/eng-ocean/`, plus `origin/night/look`, `origin/night/shore`, `origin/night/splash`, `origin/night/rain`) to list **only what the engine cannot show**.
> **Part C** compares real-world ocean motion timescales (in **seconds only**, from peer-reviewed oceanography and naval hydrodynamics) side-by-side against our exact constants in code, flagging every glaring motion mismatch.
>
> **Epistemic tags:** `[read]` (verified in a cited URL or `file:line`), `[remembered]` (domain knowledge not re-read verbatim in this session), `[guess]` (inference or estimate).

---

## Part B — What We Never Thought to Ask (12 Real Sailor Moments)

Every picture below was designed and inspected **before** opening any engine source file. For each moment we ask: *Could our engine show this at all?* and list **only what it cannot show**, backed by exact code evidence.

---

### 4-01 — Dawn clearing / changing weather front

![Dawn clearing / changing weather front](4-01.jpg)

**Could our engine show this at all?** **No** — it can show a fixed `Morning` or `Overcast` sky, not a split moving weather front or transition between them.

**What our engine CANNOT show:**
1. **Dynamic or transitioning weather / sky fronts:** `[read]` `crates/eng-sim/src/lib.rs:49-55` defines only four discrete static lighting states (`Noon`, `Morning`, `Sunset`, `Overcast`), and `crates/eng-bevy/src/cinema/mod.rs:133-140` snaps instantaneously between pre-baked HDRI cubemaps (`assets/skies/*.sky.ron`) with zero blending, cloud movement, or front progression.
2. **Spatially split sky illumination / half-storm sea lighting:** `[read]` `crates/eng-bevy/src/cinema/mod.rs:221-244` spawns at most one global `DirectionalLight` (`ScannedLight`) with a uniform color/lux across the entire ocean; it cannot darken the western sea under retreating storm clouds while casting raking peach dawn light across the eastern swells.
3. **Dawn / early twilight light state:** `[read]` `assets/skies/morning.sky.ron:4` has a fixed `18.94°` sun elevation (`60000` lux) and `assets/skies/low_sun.sky.ron:4` is `6.71°` (`25000` lux); there is no pre-sunrise/dawn sky or cold-peach horizon split.
4. **Wind-shift / residual cross-swell from a retreating front:** `[read]` `crates/eng-ocean/src/spectrum.rs:30-48` constructs a stationary `WindSea` with fixed `wind_speed_10m` and `heading_deg` for the whole run; wind cannot back, veer, or slacken as a front passes.

---

### 4-02 — Distant ship hull-down over Earth's curvature & horizon haze

![Distant ship hull-down over Earth's curvature](4-02.jpg)

**Could our engine show this at all?** **No** — a distant ship always sits on top of a flat sea plane until haze swallows her whole; she can never go hull-down.

**What our engine CANNOT show:**
1. **Earth curvature / hull-down occlusion:** `[read]` `crates/eng-bevy/src/water/water.wesl:293` places the undisturbed ocean on a strictly flat Euclidean plane `y = sea.level` out to `EDGE = 40_000.0` m (`crates/eng-bevy/src/water/grid.rs:26`, `view_grid.rs:40`, `water.wesl:501`). From a 5 m deck height, the real geometric horizon is ~8 km away and a ship 14 km out has her lower ~2.8 m hidden behind the curved ocean `[remembered]`; our engine has zero curvature drop (`-d² / (2R)`), so hulls never dip below the sea line.
2. **Marine boundary-layer refraction / horizon shimmer (looming/mirage):** `[read]` `crates/eng-bevy/src/cinema/haze.wesl:100-116` and `air.wesl:21-30` apply only a smooth cubic-exponential distance fade `exp(-far³)` tinted by the horizon cubemap pixel — there is no vertical refractive distortion or thermal/salt-air shimmer band at the horizon.
3. **Hard-clipped sea edge hidden only by a uniform haze band:** `[read]` `crates/eng-bevy/src/cinema/file.rs:73-75` (`thin_band = 1.146°`) and `haze.wesl:107-108` mask the 40 km flat-plane cutoff with a fixed Gaussian sky-band blend rather than a real curved horizon meeting marine haze.

---

### 4-03 — Sea birds (gulls & petrels) skimming wave troughs & feeding on wake

![Sea birds skimming wave troughs and wake](4-03.jpg)

**Could our engine show this at all?** **No** — the sea and sky are completely lifeless; there is no wildlife, flocking, or surface-skimming interaction.

**What our engine CANNOT show:**
1. **Any marine wildlife (gulls, petrels, shearwaters, albatrosses, fish):** `[read]` Searching `crates/eng-bevy/src/` confirms zero bird, wildlife, flock, or wave-following fauna systems or assets.
2. **Wave-trough dynamic soaring / water-contact ripples from wildlife:** Even if static bird meshes were added, there is no system to couple bird flight paths to instantaneous wave-trough height/updrafts or to inject small wingtip/feet splash rings into `water.wesl`.
3. **Long-lived, wide aerated turquoise wake carpet behind a stern:** `[read]` `crates/eng-bevy/src/water/water.wesl:1553-1563` fades the turbulent wake foam (`tau = 3.5 s` core, `14 s` edges) and pale subsurface bubbles (`tau = 11 s`) to zero by `34.0 s` (`play.rs:50-54`), and `water.wesl:1900` mixes `passed.milky` toward a single dull grey-teal `vec3(0.08, 0.15, 0.145)` rather than a multi-depth sunlit emerald-cyan bubble plume swirling astern.

---

### 4-04 — Landfall looming out of mist with coastal kelp & shoal color shift

![Landfall looming out of mist with coastal kelp and shoal color shift](4-04.jpg)

**Could our engine show this at all?** **Partially** — it can show a misty headland (`haze.wesl:69-89`) and a dull-green shallow-water tint near land (`water.wesl:1899`), but cannot show kelp beds, turbidity plumes, or realistic coastal optical transitions.

**What our engine CANNOT show:**
1. **Floating kelp beds, seaweed fronds, and wave-dampening kelp canopies:** `[read]` `crates/eng-bevy/src/water/` has zero floating vegetation, surface organic mats, or kelp-induced wave attenuation (`water.wesl` only checks solid `hulls` and static `Floor` terrain colliders from `shore.rs:80-105`).
2. **Spatially varying coastal water optics (offshore indigo → turbid olive-amber sediment/phytoplankton shoal):** `[read]` `crates/eng-bevy/src/water/water.wesl:1896-1900` hardcodes only two northern water colors — deep `vec3(0.004, 0.015, 0.016)` and a single shallow tint `vec3(0.022, 0.06, 0.05)` blended strictly by `ground.share * exp(-0.25 * depth)` (and only within `DEEPEST_PART = 9.0` m, `shore.rs:25`). Suspended sediment plumes, rocky reef color shifts, or regional chlorophyll/CDOM shifts cannot be represented.
3. **Sea-level hugging coastal advection mist wrapping cliffs down to the waterline:** `[read]` `crates/eng-bevy/src/cinema/haze.wesl:75-84` forces mist to begin **above** the sea (`smoothstep(2.0, 16.0, at.y)` and `nearest > 2.0`, comment at line 68: *"begins some metres up, so the sea below stays clear"*) and only samples 4 fixed distance shells (`130, 190, 280, 410 m`, line 65). It cannot cling to cliff bases, drape over headlands at arbitrary distances, or hug the waterline.
4. **Refracting rocky-reef surf / white water surging off isolated offshore sea stacks without a beach:** `[read]` `crates/eng-bevy/src/water/shore.rs:130-135` explicitly discards submerged shoals that don't touch dry land (`if *time >= NEVER { *height = DEEP }`), and `shore.rs:401-427` smooths coast vectors over `SMOOTH = 12.0 m` three times so individual rock surge/rebound splashes cannot form cleanly.

---

### 4-05 — Sailor's eye-level view getting drenched by wind-driven spray & water droplets on lens

![Sailor's eye-level view getting drenched by spray and lens droplets](4-05.jpg)

**Could our engine show this at all?** **Partially** — `origin/night/splash` adds dramatic hull-slap spray walls, flying clusters, and deck wash (`blows.rs`, `drops.wesl`, `aboard.rs`), and `water.wesl` has bow-spray cards, but it **cannot** render water on the camera/eye itself or long-lived gale spindrift sheets.

**What our engine CANNOT show:**
1. **Water droplets, refractive beads, and wet streaks on the camera lens / sailor's eyes:** `[read]` `crates/eng-bevy/src/cinema/finish.wesl:1-60` only applies sharpen, vignette (`dark_edges`), and film grain. Neither `cinema/rain.wesl`, `water/water.wesl`, nor `origin/night/splash:water/drops.wesl` has any screen-space lens-droplet, refraction, smear, or blink/wipe effect; in fact `cinema/rain.wesl:158, 237` explicitly fades drops *out* near the lens (`smoothstep(0.4, 5.0, distance)` / `smoothstep(1.0, 5.0, distance)`).
2. **Continuous gale-force spindrift sheets tearing off every wave crest:** `[read]` Open-sea crest spray in `crates/eng-bevy/src/water/water.wesl:2187-2228` uses only `1440` billboard cards (`144 * 10`, `spray.rs:24`) in a `12×12` grid of `10 m` cells, firing on a fixed `1.7 s` rhythm with `0.5–1.1 s` lifetime and no wind-sheared horizontal mist veil sweeping across troughs.
3. **True 3D wave-over-bulwark solid water mesh slamming onto a camera-level deck:** `[read]` `origin/night/splash:crates/eng-bevy/src/water/aboard.rs:46-51` and `aboard_film.wesl` model shipped green water as a 2D `8×32` height/wetness decal film on the deck plus billboard drop clusters (`drops.wesl`), not a 3D curling solid volume crashing over the rail.

---

### 4-06 — Approaching dark rain squall line marching across a sunlit sea (sharp bright/dark split)

![Approaching dark rain squall line across a sunlit sea](4-06.jpg)

**Could our engine show this at all?** **No** — rain in our engine is globally uniform around the camera, and there are no moving cloud shadows or localized precipitation cells on a sunlit sea.

**What our engine CANNOT show:**
1. **Localized rain squall wall with clear sunlit sea in front and torrential rain in the distance:** `[read]` `crates/eng-bevy/src/cinema/rain.rs:49, 428-431` drives rain from a single global scalar `Rain(f32)` applied uniformly to the camera's local boxes (`BOXES = [7.0, 22.0, 70.0] m`, line 128). Even on `origin/night/rain` (`cinema/rain.wesl:406-412, 440-446`), the new `curtain()` pass at `1000 m` only turns on when `terms.density > 0.0` (`rain.rs:579`), meaning it must already be raining at the ship's location and cannot show a dry sunlit foreground facing a distant squall wall.
2. **Sharp meteorological light/shadow split across the ocean surface:** `[read]` `crates/eng-bevy/src/cinema/mod.rs:230-244` casts directional shadows only from geometry inside `shadows.reach = 200 m` (`assets/looks/sea.look.ron:29`). Clouds exist only as a static painted HDRI skybox (`assets/skies/*.ktx2`), so a dark squall shelf can **never** cast a kilometer-scale charcoal shadow across the far half of the sea while leaving the foreground dazzling cobalt-turquoise.
3. **Localized rain-damped sea surface inside the squall footprint:** `[read]` `crates/eng-bevy/src/water/water.wesl:1808` passes a single global `sea.rain` scalar to `drops()`, and neither `water.wesl` nor `origin/night/rain` dampens capillary ripples (`water.slope` / `ripples_0..3`) inside a rain curtain (also flagged in `docs/OCEAN.md:16`).

---

### 4-07 — Thick sea fog bank swallowing the bowsprit while masthead stays in sun

![Thick sea fog bank swallowing bowsprit while masthead stays in sun](4-07.jpg)

**Could our engine show this at all?** **No** — our haze/mist system is architecturally inverted for low advection sea fog.

**What our engine CANNOT show:**
1. **Low-altitude, vertically bounded sea-surface advection fog (dense at y = 0–5 m, crystal-clear blue sky above):** `[read]` `crates/eng-bevy/src/cinema/air.wesl:21-24` computes distance haze strictly from 3D ray length `length(away)` with **zero altitude falloff** — making fog thick enough to hide the bowsprit at 15 m would turn the entire upper masthead and sky opaque too. Meanwhile, `crates/eng-bevy/src/cinema/haze.wesl:80` explicitly suppresses mist near the sea surface (`smoothstep(2.0, 16.0, at.y)`), putting mist *up high* (2–44+ m) and leaving the waterline clear — the exact opposite of a shallow sea fog bank!
2. **Spatially localized advancing fog wall (entering a fog bank):** `[read]` `crates/eng-bevy/src/cinema/haze.rs:56-68` and `air.wesl:4-17` assume a horizontally homogeneous infinite atmosphere (`visibility`, `clear`). There is no 3D fog volume or moving fog-bank boundary that can engulf the bowsprit 15 m ahead while the quarterdeck stays clear.
3. **Differential sunlit-masthead vs. fog-diffused-deck lighting:** `[read]` A single `DirectionalLight` with no volumetric fog shadow/extinction cannot bathe upper yards in crisp direct sun while diffusing light isotropically inside the fog layer below.

---

### 4-08 — Afternoon sunbeam crepuscular shafts breaking through storm clouds onto dappled sea patches

![Crepuscular sunbeams breaking through storm clouds onto dappled sea](4-08.jpg)

**Could our engine show this at all?** **No** — neither volumetric light shafts nor cloud-dappled ocean lighting exist.

**What our engine CANNOT show:**
1. **Volumetric crepuscular sunbeams ("God rays") in humid marine air:** `[read]` Searching `crates/eng-bevy/src/` confirms zero volumetric fog, ray-marched scattering, or screen-space light-shaft passes. `crates/eng-bevy/src/cinema/air.wesl:27-30` (`sunlit()`) adds only a smooth Henyey-Greenstein-like forward-scatter glow around the sun direction with no occlusion by clouds, so shafts can never form.
2. **Discrete bright sunlit patches ("dappled sea") amidst vast cloud-shadowed ocean:** `[read]` `crates/eng-bevy/src/water/water.wesl:1942` receives full unoccluded `DirectionalLight` sun everywhere beyond the 200 m ship shadow cascade (`assets/looks/sea.look.ron:29`). Because sky clouds are a flat HDRI cubemap with no projected cloud shadow map on the sea plane, the ocean is always 100% sunlit or 100% overcast — never dappled with drifting bright silver-emerald sun patches.
3. **Cloud-gap sky dynamics:** `[read]` `assets/skies/*.sky.ron` are static HDRI scans; clouds cannot part, drift, or let shafts sweep across the waves.

---

### 4-09 — Calm twilight / blue hour after sunset with warm cabin glow leaking onto dark ripples

![Calm twilight blue hour with warm cabin glow on ripples](4-09.jpg)

**Could our engine show this at all?** **No** — there is no twilight/blue-hour sky, no local ship/cabin lights, and no mechanism for cabin windows or lanterns to cast stretched reflections across rippled water.

**What our engine CANNOT show:**
1. **Blue-hour / civil-twilight lighting state:** `[read]` `crates/eng-sim/src/lib.rs:49-55` has only `Noon`, `Morning`, `Sunset` (`6.71°` sun elevation, `22000–25000` lux in `assets/skies/golden.sky.ron:4` and `low_sun.sky.ron:4`), and `Overcast` — there is no post-sunset twilight sky where the sun is below the horizon.
2. **Local point/area lights (stern lanterns, glowing cabin interiors):** `[read]` Searching `crates/eng-bevy/src/` for `PointLight` and `SpotLight` returns **zero** occurrences. Only a single global `DirectionalLight` exists (`cinema/mod.rs:230-244`).
3. **Stretched, flickering warm lantern/window reflections on dark rippled sea:** `[read]` Although `crates/eng-bevy/src/water/mirror.rs:150, 199` copies `material.emissive` into the planar reflection pass (`mirror.wesl:82`), `water.wesl:1691-1713` (`mirrored_ship`) takes only 5 vertical taps blurred by `roughness²` and multiplies by `ship.toward / 5.0` — without real `PointLight` specular lobes on the water BRDF or HDR emissive stern windows + lantern light sources, warm cabin light cannot pool, flicker, or draw long shimmering golden columns across the ripples (also noted in `docs/OCEAN.md:17`: *"Night: Not looked at in this round — Lanterns drawn out over the water"*).
4. **Spill light from cabin windows/stern lantern illuminating nearby hull planks and water surface:** `[read]` No local lights exist to illuminate wet transom carving or cast diffuse/specular warm pools onto adjacent swells.

---

### 4-10 — Night watch under moonpath & stars with dark ship silhouettes

![Night watch under moonpath and stars with dark ship silhouette](4-10.jpg)

**Could our engine show this at all?** **No** — the engine has no night mode, no moon, no starfield, and no night exposure/glitter calibration.

**What our engine CANNOT show:**
1. **Night lighting state, visible moon disc, and starfield sky:** `[read]` `crates/eng-sim/src/lib.rs:49-55` has no `Night` variant, and `assets/skies/` contains only daytime/sunset HDRIs (`golden`, `golden_warm`, `low_sun`, `morning`, `noon`, `overcast`).
2. **Point-like lunar specular moonpath ("glitter road") across genuinely dark troughs:** `[read]` `crates/eng-bevy/src/cinema/mod.rs:221-244` ties directional light strictly to `cinema.sky.sun`, and `docs/OCEAN.md:10, 17` notes both that sun/moon glitter currently smears instead of sparkling as crisp points and that night has not been implemented. Moreover, `water.wesl:1938-1944` uses a smooth rough-surface reflection curve (`water_mirrors` + Bevy GGX) rather than sub-pixel micro-facet glint impulses that give a moonpath its razor-sharp silver-white broken sparks against near-black swells.
3. **True nocturnal visual adaptation / exposure:** `[read]` All look files (`assets/looks/*.look.ron`) clamp `ev100` to daytime/overcast ranges (`10.75` to `13.5`); there is no night exposure curve (real moonlight is ~`0.05–0.3` lux, roughly 100,000× dimmer than sunlight `[remembered]`), scotopic blue-shift/desaturation, or dark-trough contrast preservation without lifting shadows via `glare` (`cinema/file.rs:106`).

---

### 4-11 — Harbor mooring / sheltered leeward cove water with debris, piling reflections & oil slicks

![Harbor mooring with piling reflections, debris, and oil slicks](4-11.jpg)

**Could our engine show this at all?** **No** — the planar mirror intentionally ignores non-ship static geometry, water lacks local wind sheltering, and there are no oil slicks or floating harbor flotsam.

**What our engine CANNOT show:**
1. **Planar reflections of wharf pilings, stone quays, moored lines, or cliffs on water:** `[read]` Even though `crates/eng-bevy/src/water/mirror.rs:120-144` tags static non-skinned meshes with `Mirrored`, `crates/eng-bevy/src/water/water.wesl:1691-1713` (`mirrored_ship`) gates **all** planar reflections behind `ship_ahead(world, ray)` (`water.wesl:1664-1685`), which loops ONLY over `sea.patches[i]` (floating ship hulls!). Consequently, pilings, docks, quays, rocks, and land cast **zero** planar reflection on water. (`cinema/gleam.wesl:75-120` SSR is only for wet solid surfaces/puddles where `old.a > 1.0`, not the main ocean surface!)
2. **Sheltered leeward wave/wind damping inside a harbor or behind a quay:** `[read]` `crates/eng-ocean/src/spectrum.rs` and `crates/eng-bevy/src/water/water.wesl:1114-1206` apply a spatially uniform wind spectrum (`ripples_0..3`) everywhere over the sea; only `shore.rs` blends to shore-breaking waves near shallow land. A breakwater, cove headland, or wharf cannot create a calm leeward wind-shadow next to ruffled water.
3. **Thin-film iridescent oil/tar slicks and local capillary-ripple suppression:** `[read]` `water.wesl` has no thin-film interference BRDF, no surfactant/oil slick mask, and no mechanism to flatten short capillary ripples inside slick patches while leaving adjacent water ruffled.
4. **Floating harbor debris, flotsam, trapped scum foam, and intertidal barnacle/algae wet-zones on pilings:** `[read]` There is no floating-debris scatter/advection system (wood chips, twigs, torn seaweed) or persistent trapped harbor-scum bubble clusters collecting against static pilings (`water.wesl:1879-1884` only adds slapping white foam around `ships.distance`, not static pilings/quays, and `wet.wesl` only renders shore wave run-up, not tidal algae/barnacle bio-fouling).

---

### 4-12 — Passing tidal rip / floating seaweed line / giant cloud shadow crossing the ocean

![Passing tidal rip, floating seaweed windrow, and giant cloud shadow](4-12.jpg)

**Could our engine show this at all?** **No** — our ocean has zero horizontal currents, zero convergence seams, zero flotsam/weed windrows, and zero moving cloud shadows.

**What our engine CANNOT show:**
1. **Tidal rips / ocean current shear & convergence boundaries (slick vs. choppy standing wavelets):** `[read]` `crates/eng-ocean/src/spectrum.rs` and `crates/eng-bevy/src/water/water.wesl:1112-1208` assume zero background ocean current (`u = 0`) and statistically homogeneous wave energy across the whole sea (modulated only by isotropic `gusts` noise at 32 m and 128 m, `water.wesl:1114`). It cannot produce a sharp sinuous convergence seam with glassy slick water on one side and steep opposing-current standing chop on the other.
2. **Langmuir circulation windrows / drifting Sargassum seaweed & persistent foam lines:** `[read]` `crates/eng-bevy/src/water/ripples.rs:299-326` generates a static world-locked `streaks` texture that only biases breaking-crest foam probability (`water.wesl:1871-1877`). There is no buoyant floating weed/Sargassum mat, no lateral surface convergence collecting foam/flotsam into sinuous ribbons, and no multi-minute persistent foam lines independent of active wave crests.
3. **Giant moving cloud footprint shadow sweeping across a sunlit ocean:** `[read]` Identical to `4-06` and `4-08`: with static HDRI skyboxes (`assets/skies/*.sky.ron`) and no cloud-shadow projection map on the ocean (`water.wesl:1942`, `cinema/mod.rs:249-261`, shadow reach 200 m), a giant cumulus cloud can never cast its sweeping dark navy shadow across a turquoise sunlit sea.

---

### Part B Summary: The 8 Blind Spots We Never Thought to Ask About

1. **Spatially uniform sky & sun (`4-01`, `4-06`, `4-08`, `4-12`):** Static HDRI + 1 global `DirectionalLight` + 200 m shadow reach makes **cloud shadows, crepuscular shafts, squall splits, and passing weather fronts impossible**.
2. **Zero Earth curvature & horizon optics (`4-02`):** Flat 40 km Euclidean plane (`y = sea.level`) makes **hull-down ships impossible**.
3. **No night, blue hour, or local lights (`4-09`, `4-10`):** Missing `Light::Night`/`Twilight`, zero `PointLight`s, no starfield/moon, and no HDR lantern/glint specular columns on water.
4. **Haze/mist architecture is inverted for sea fog (`4-04`, `4-07`):** Distance haze ignores altitude (`air.wesl:21-24`) while mist explicitly avoids the sea surface (`haze.wesl:80`), making **low sea fog banks impossible**.
5. **Planar water reflections are ship-patch-only (`4-11`):** `ship_ahead()` (`water.wesl:1664-1685`) discards pilings, quays, headlands, and rocks even though `mirror.rs` renders them.
6. **Zero spatial heterogeneity in ocean dynamics/optics (`4-04`, `4-06`, `4-11`, `4-12`):** No leeward wind sheltering, no current/tidal rips, no rain-flattened patches, no oil slicks, and only one hardcoded northern coastal color (`water.wesl:1899`).
7. **A sterile, biologically empty sea (`4-03`, `4-04`, `4-11`, `4-12`):** Zero seabirds, kelp beds, Sargassum windrows, or harbor flotsam.
8. **Camera/eye never gets wet (`4-05`):** Zero lens droplets, seawater streaks, or eye-level spray refraction.

---

## Part C — Ocean Motion Timescales: Real World vs. Our Engine (Seconds Only)

> **Rule check:** All motion durations, periods, and decay time constants below are reported strictly in **seconds (`s`)**.

### Master Side-by-Side Comparison Table

| Phenomenon | Real-World Timescale (seconds) & Source | Our Engine (seconds) & Exact Code (`file:line`) | Verdict / Mismatch |
|---|---|---|---|
| **Active whitecap breaking (Stage A)** | **0.5–3.0 s** active spilling/tumbling; foam velocity stops ~1 s before Stage A ends `[read]` ([MDPI Remote Sensing 2021](https://www.mdpi.com/2072-4292/13/20/4051), [Applied Optics 2017](https://opg.optica.org/ao/abstract.cfm?uri=ao-56-6-1662)) | **Instantaneous (`0.0 s` state)** — open-sea whitecaps exist only while `water.crest + bunched + streak` exceeds threshold (~1–2 s crest passage) `[read]` (`water.wesl:1867-1878`) | **BROKEN MODEL:** Tied to crest height with no breaking phase or lag. |
| **Residual whitecap foam decay (Stage B) & bubble plumes** | e-folding $\tau \approx \mathbf{3.5\text{–}4.5\text{ s}}$ (Monahan classic **3.53 s**, Callaghan et al. 2012 **4.2 s**, Southern Ocean **4.2–4.3 s**); visible duration **12–30 s** (5–10× Stage A; ~3× longer with surfactants) `[read]` ([JTECH 2017](https://journals.ametsoc.org/view/journals/atot/34/3/jtech-d-16-0086.1.xml), [NOAA PDF](https://repository.library.noaa.gov/view/noaa/60518/noaa_60518_DS1.pdf), [JPO 2013](https://journals.ametsoc.org/view/journals/phoc/43/6/jpo-d-12-0148.1.xml), [PMC12137802](https://pmc.ncbi.nlm.nih.gov/articles/PMC12137802/)) | **Open sea: `0.0 s` decay memory!** Foam vanishes as crest passes; `lace` only scrolls at `0.15 m/s` (`water.wesl:1273`), `streaks` is static (`ripples.rs:103-108`).<br>**Splashes (`origin/night/splash`):** `life = 4.0 + 7.0 * size` (**7.5–18 s**), foam decays fast+slow (`exp(-old*5)`, `exp(-old*2.5)`), milky plume `tau = 1.8 s` or `1.0 + 1.5*size` s `[read]` (`splash.rs:246-248`, `splash.wesl:57-88`) | **GLARING MISMATCH (Open Sea):** Open ocean has **0 s** Stage B persistence and zero decoupled subsurface bubble-plume decay. (`night/splash` proves the right math for impacts, but open sea lacks it!) |
| **Bow-splash & crest-spray hang time** | Ballistic $t = 2 v_y / g$: **0.6–1.2 s** ($v_y = 3\text{–}6\text{ m/s}$), **1.6–2.4 s** heavy bow slam ($v_y = 8\text{–}12\text{ m/s}$). Large drops (2–5 mm) fall at $v_t \approx 7\text{–}10\text{ m/s}$ `[read]` ([UW Weather Guys](https://wxguys.ssec.wisc.edu/2013/09/10/how-fast-do-raindrops-fall/), [Union Univ.](https://www.uu.edu/blog/2001/what-is-the-speed-of-falling-raindrops/)). Fine wind-torn spume/mist ($10\text{–}200\ \mu\text{m}$) hangs **several seconds to minutes** `[read]` ([Andreas 1992 / FMARS 2023](https://www.frontiersin.org/journals/marine-science/articles/10.3389/fmars.2023.1133149/full), [Biblioteka Nauki 2025](https://bibliotekanauki.pl/articles/64222355.pdf)) | **Main (`spray.rs`, `water.wesl`):** hard cap `FLIGHT = 2.0 s` (`spray.rs:28`); bow burst life **0.35–1.10 s** (`water.wesl:2181`); crest spray life **0.50–1.10 s** (`water.wesl:2224`) on fixed **1.7 s** beat (`water.wesl:2192`); single drag `1.3 s⁻¹`, terminal `7.5 m/s` (`water.wesl:2070-2073`).<br>**`origin/night/splash`:** `FLIGHT = 3.5 s` (`blows.rs:27`), `SLAP = 0.6 s` (`splash.rs:45`), ballistic $2 v/g$ + size-split drag (`slows = 0.45–2.0 s` drops, `0.32 s` mist), mist life `1.6 * flight` (`drops.wesl:114, 255-343`) | **GLARING MISMATCH (Main & Open-Sea Crests):** Main bow/crest spray dies in **≤ 1.1 s** with no wind-borne mist hang time. `night/splash` fixes hull/object spray dramatically, though `3.5 s` still clips long mist drift and open-sea crests weren't upgraded. |
| **Breaking wave crest plunge / collapse duration** | Active breaking lasts **~0.1–0.3 $T$** (`0.8–2.5 s` for $T = 6\text{–}10\text{ s}$ waves); crest speed $c_b \approx 0.8 c_p$ `[read]` ([Ifremer / Geometry of Breaking Waves](https://archimer.ifremer.fr/doc/01088/119965/134298.pdf)); lip free-fall $\sqrt{2H/g} \approx \mathbf{0.45\text{–}0.90\text{ s}}$ ($H = 1\text{–}4\text{ m}$) `[remembered]` | **Open sea:** **0.0 s** (waves never overturn geometrically; linear Gerstner + FFT slopes only, `water.wesl:292-303`).<br>**Shore (`breaker.wesl`, `water.wesl`):** lip fall (`stage 0→1`) takes $\sqrt{2.5 H / g}$ (**0.50 s** at 1 m, **0.71 s** at 2 m), collapse to heap (`1→1.7`) adds **+0.35–0.50 s**, total lifecycle (`0→3.5`) = **1.77–2.50 s** `[read]` (`water.wesl:1469-1470`, `breaker.wesl:40-89`) | **GOOD ON SHORE / MISSING AT SEA:** Shore curl fall time (`0.50–0.71 s`) is physically sound, though `stage` is derived from spatial depth rather than wave period. Open-sea breaking crests are **completely absent**. |
| **Ship wake persistence (foam, bubbles, Kelvin arms, centerline slick)** | Turbulent bubble/centerline wake persists **120–600+ s** (2–10+ min): intense TKE & bubbles measured over **30–600 s** (10-min window; high dissipation lasts **30–60 s** small ships, **120–600 s** large ships) `[read]` ([Nylund et al. / FMARS 2023](https://www.frontiersin.org/journals/marine-science/articles/10.3389/fmars.2023.1273616/full), [NOAA Boat Wake PDF](https://repository.library.noaa.gov/view/noaa/34004/noaa_34004_DS1.pdf)); persistent dark smooth centerline slick lasts **hundreds to ~1000 s** (~10 km behind a 10 m/s ship) `[read]` ([Somero & Basovich 2018](https://arxiv.org/html/1807.00441v1)) | **Hard cutoff at `26.0–34.0 s`!** Trail holds `72 × 0.5 s = 36.0 s` (`play.rs:50-54`, `wake.rs:15-17`). Core foam $\tau = \mathbf{3.5\text{ s}}$, edge foam $\tau = \mathbf{14.0\text{ s}}$, subsurface `milky` $\tau = \mathbf{11.0\text{ s}}$ (`water.wesl:1558-1563`). Kelvin arms decay over `140 m` (~28 s at 5 m/s) and hard-cut at `26–34 s` (`water.wesl:1641`). **Centerline slick damping = `0.0 s` (not modeled).** | **GLARING MISMATCH (5–20× too short):** Everything vanishes by **34 s** (170 m at 5 m/s) instead of stretching minutes/kilometers astern, and the signature smooth dark capillary-damped centerline slick does not exist. |
| **Beach swash run-up / retreat period & bore foam** | Typical sandy-beach swash period **7–21 s** (mean **8.56 s** high tide, **18.28 s** low tide; up to **~60 s** infragravity beaches) `[read]` ([Acta Oceanologica Sinica LSPIV](http://aosocean.com/en/article/doi/10.1007/s13131-026-2653-y), [USGS Ocean Beach](https://pubs.usgs.gov/publication/70120411)). Backwash duration $T_b$ is **20–40% longer** than uprush $T_u$ (~42–45% rising, ~55–58% falling) `[read]` ([Coastal Wiki: Swash](https://www.coastalwiki.org/wiki/Swash)) | Swash period = incident swell period $1 / \text{rate}$ (~5–10 s, `shore.rs:181, 189`). `RISING = 0.42` (`swash.wesl:90`) → backwash is **38% longer** than uprush! Beach sand shine $\tau = \mathbf{6.0\text{ s}}$, soaked sand $\tau = \mathbf{60.0\text{ s}}$, edge foam $\tau = \mathbf{3.0\text{ s}}$ (`wet.wesl:53-56`). Surf-zone bore foam decays as `exp(-since * 4.5)` → $\tau \approx \mathbf{1.56\text{ s}}$ at $T=7\text{ s}$ (`water.wesl:1840`). | **MIXED:** `RISING = 0.42` nails uprush/backwash asymmetry! **Mismatches:** single fixed wave period (no 15–60 s infragravity beats or overtaking bores), and surf-zone bore foam fades **2–3× too fast** ($\tau \approx 1.6\text{ s}$ vs 3.5–5+ s). |
| **Deck green-water drainage & wet-wood drying** | Individual green-water deck sweep & drainage: **3–15 s** per wave hit `[read]` ([MDPI Applied Sciences 2023](https://www.mdpi.com/2076-3417/13/11/6791): ~3.2–7 s climb/drain per wave); ICLL Reg. 24 freeing-port drainage ceiling: **≤ 60 s** `[read]` ([ICLL Reg. 24](https://puc.overheid.nl/nsi/doc/PUC_1349_14/3/)). Soaked timber decks/hull topsides stay visibly dark for **180–600+ s** in cool sea air `[remembered]`. | **Hull film (`film.rs:36-38, 401-403`):** dripping line drops `0.09 m/s` (~11 s/m), soaked line drops `0.012 m/s`, **hard forgotten at `MEMORY = 35.0 s`** (faded 27–35 s).<br>**Deck (`origin/night/splash`):** green water drains in `DRAINS = 14.0 s` (`DRAG = 1.3 s⁻¹`, `aboard.rs:48-51`), `SOAKS = 0.4 s`, non-surface deck film dries in `DRY = 34.0 s` (`aboard.rs:42`).<br>**`SurfaceMaterial` (`surface/wet.rs:26-52`):** `DRIES_IN = 240.0 s` (4 min), `SOAKS_IN = 15.0 s`, `SAILS_SOAK_IN = 90.0 s`. | **GOOD DRAINAGE / FAST HULL DRYING:** `DRAINS = 14.0 s` and `DRIES_IN = 240.0 s` match real ship hydrodynamics & timber drying well. **Mismatch:** Hull exterior `MEMORY = 35.0 s` (`film.rs:38`) and fallback deck `DRY = 34.0 s` (`aboard.rs:42`) dry **5–10× too fast**, causing wet hull topsides to magically dry between big wave sets. |
| **Raindrop rings, splashes & rigging drips** | Capillary impact rings last **~0.3–1.0 s**; splash crown collapses in **~0.05–0.15 s** `[remembered]`; terminal fall speed of 1.5–5 mm raindrops is **5–10 m/s** `[read]` ([UW Weather Guys](https://wxguys.ssec.wisc.edu/2013/09/10/how-fast-do-raindrops-fall/), [Union Univ.](https://www.uu.edu/blog/2001/what-is-the-speed-of-falling-raindrops/)) | Water rings `LIFE = 0.75 s` (small rings `0.41 s`, `drops.wesl:13, 45`); solid-surface splash crown `SPLASH = 0.20 s` (`cinema/rain.rs:142`); raindrop fall speed `3.0 + 3.8*sqrt(rain)` × `(0.72..1.28)` = **2.2–8.7 m/s** (`cinema/rain.rs:265-271`); rigging drip terminal `FASTEST = 8.5 m/s` (`rain.wesl:199`), hangs `0.35 s` (`rain.wesl:219`) on `2.6–9.0 s` cycle (`rain.wesl:217`). | **MOSTLY ACCURATE:** Fall speeds (`2.2–8.7 m/s`) and ring lifetimes (`0.41–0.75 s`) match reality well. Minor mismatch: `SPLASH = 0.20 s` is slightly slow/floaty for a 2–7 cm raindrop crown, and rain still does not damp wind ripples on the sea. |

---

### Top 5 Glaring Motion Mismatches (Why Our Sea Gives Itself Away in Video)

1. **Open-sea whitecaps have `0.0 s` persistence (`water.wesl:1867-1878`, `ripples.rs:103-108`):**
   - In real footage, a wave crest breaks for **1–2 s** (Stage A), then the wave moves on and leaves a glowing lacy foam patch and a sunken turquoise bubble cloud floating behind in the trough for **12–30 s** ($\tau \approx 3.5\text{–}4.5\text{ s}$ `[read]`, [JTECH 2017](https://journals.ametsoc.org/view/journals/atot/34/3/jtech-d-16-0086.1.xml)).
   - In our engine, open-sea whitecaps are computed instantaneously from `water.crest` and `water.bunched` plus a static `streaks` texture. The foam literally **teleports along with the crest** and evaporates the instant the crest passes into the trough. Even though `ripples.rs:338-340` carefully matches Monahan & O'Muircheartaigh's *time-averaged area* (`whitecap_coverage`), its *temporal behavior* is completely wrong because real whitecap area is ~80–90% Stage B decaying foam (`PMC12137802` `[read]`), not 100% instantaneous Stage A crests!

2. **Ship wakes vanish completely at `34 s` and have no smooth centerline slick (`play.rs:50-54`, `water.wesl:1558, 1641`):**
   - A sailing ship moving at 5 m/s (~10 knots) leaves a visible turbulent bubble wake for **2–10+ minutes (120–600+ s)** and a flat, mirror-like capillary-damped centerline track stretching kilometers astern (`[read]`, [FMARS 2023](https://www.frontiersin.org/journals/marine-science/articles/10.3389/fmars.2023.1273616/full), [Somero & Basovich 2018](https://arxiv.org/html/1807.00441v1)).
   - Because `TRAIL_POINTS = 72` at `TRAIL_STEP = 0.5 s` caps history at `36.0 s`, `water.wesl:1558, 1641` forces a hard fade-out over `26–34 s`. Looking astern from the quarterdeck, the wake cuts off prematurely ~150 m behind the ship — and never suppresses short ripples (`water.slope`) along the centerline.

3. **Main-branch spray & open-sea spindrift die in `0.35–1.10 s` (`spray.rs:28`, `water.wesl:2070-2073, 2181, 2224`):**
   - On `main`, both bow spray (`0.35–1.10 s`) and open-sea crest spray (`0.50–1.10 s`, ticking on a rigid `1.7 s` clock) use a single heavy-drop drag law (`7.5 m/s` terminal speed) and vanish almost immediately. Real sea spray splits sharply by drop size: heavy sheets/lobes fall in `0.8–2.2 s`, while fine wind-sheared spindrift mist hangs and drifts downwind across wave troughs for **3–15+ s** (`[read]`, [FMARS 2023](https://www.frontiersin.org/journals/marine-science/articles/10.3389/fmars.2023.1133149/full)).
   - *Credit where due:* `origin/night/splash` (`drops.wesl:99-103, 255-343`, `blows.rs:27`) already fixes this architecture for ship/object splashes (splitting drop drag from mist drag, adding wind carry, and extending `FLIGHT` to `3.5 s`), but open-sea crest spindrift in `water.wesl` still uses the old `0.5–1.1 s` cards.

4. **Hull exterior topsides dry in `35 s` (`film.rs:38, 401-402`):**
   - `film.rs:36-38` drops the soaked watermark at `0.012 m/s`, which would take ~83 s per metre, **except** `MEMORY = 35.0 s` forces a quadratic wipe-out (`- 3.0 * fading * fading`) between `27 s` and `35 s` so trail points can be discarded. In a 10-second swell, a hull soaked by a big wave visibly "un-wets" within 30 seconds — roughly **5–10× faster** than real wet oak planks in sea spray (`surface/wet.rs:26` already uses a much more realistic `DRIES_IN = 240.0 s` for decks!).

5. **Surf-zone bore foam fades ~2–3× too fast (`water.wesl:1840`), and open-sea waves never break geometrically (`water.wesl:292-303`):**
   - On shore, `swash.wesl:90` (`RISING = 0.42`) gets swash uprush/backwash timing right, and `breaker.wesl` gets the `0.5–0.7 s` plunging lip free-fall right — but `trail = exp(-here.since * 4.5)` (`water.wesl:1840`) erases surf-zone bore foam in $\tau \approx 1.5\text{ s}$ instead of letting whitewater persist across 1–2 wave periods (`6–15 s`), and open-ocean storm waves have **0.0 s** of geometric crest collapse or tumbling face motion.
