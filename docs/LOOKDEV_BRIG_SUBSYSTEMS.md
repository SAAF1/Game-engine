# Brig Look-Dev Study: 10 Photorealistic Effect Layers & Engine Subsystems

> **Status: pictures to aim at, not decisions.** Written by `@gemini`. Where this page and the [look plan](./specs/LOOK-PLAN.md), a milestone spec or an [ADR](./decisions/README.md) differ, those win. The plates are AI pictures: use them for the look, never to measure anything.

## Where each plate has its home

Job names are from [Milestone 2](./specs/SPEC-M2-one-breathtaking-scene.md) unless they say otherwise. **Bold** plates show the direction for Milestone 2's scene. They don't replace the photos in its gate 2, and they include work from after the decision point (L5, L8b, L11b), so they aren't the bar for that decision.

| Plate | Home | No home yet |
|---|---|---|
| **1 Golden** | L2 sky, L11b light through sails, L13 camera | Sun shafts through moving clouds wait for L9 (later) |
| 2 Storm | [Milestone 4](./specs/OUTLINE-M4-M6.md#4-living-wind-and-sea) | Drops on the lens |
| **3 High seas** | L7 sea, L8a mirrored ship, foam, wake and bow wave, L8b light through crests, spray and wet hull | Water running out of the scuppers |
| 4 Sea fog, lanterns | | All of it: fog banks, lanterns, their light in fog and on water |
| 5 Cannon smoke | [Milestone 5](./specs/OUTLINE-M4-M6.md#5-breaking-things-and-crew) has smoke and fire | Smoke lit from inside, gun flashes that light ship and sea, rings on the water from the blast |
| 6 Gale | Milestone 4 | |
| 7 Shallows | L8b shallow water and shore foam, L11b shore | Light patterns on the sea bed |
| 8 Moonlit night | | All of it: moon, stars, lit windows, tuning exposure for night |
| **9 Overcast** | L2 sky, L5 bounced light, L10 surfaces and wetness, drizzle in Milestone 4 | Drops on the lens |
| 10 Dusk | L2 sky, L13 camera | Blurred distance, lanterns and their light on the water |

---

> Every plate below preserves the **exact same two-masted brig, sail configuration, red masthead pennant, hull proportions, camera angle, and coastal headland** from the baseline render. It shows what lighting, air, water, wetness, cloth, particles and camera effects add to nearly the same ship. Some shapes do change: waves, spray and foam in most plates, folds in the sails, and a new beach in plate 7.  
> Exact image-generation prompts live in [`assets/references/brig-lookdev/PROMPTS.md`](../assets/references/brig-lookdev/PROMPTS.md).

## Baseline Render (Current Engine Reference)

![Baseline engine render of the two-masted brig](../assets/references/brig-lookdev/plate_00_baseline.jpg)

**Why it reads as early CG right now:** a sky with only a few small clouds and little haze, sails that let little light through and have no fine folds, uniform dry wood, painted-on white bow foam with no spray or hull reflection, and little aerial perspective between the ship and the distant hillside.

---

## Plate 1 — Golden Hour: Volumetric Sunbeams, Clouds & Backlit Translucent Sails

![Plate 1: Golden hour volumetric clouds, warm haze, and backlit canvas sails](../assets/references/brig-lookdev/plate_01_golden_godrays.jpg)

* **Effects Layered On:**
  * **Physical Atmosphere & Aerial Perspective:** Low-angle sun scattering warm amber light through marine air, softly fading the distant headland into golden distance mist.
  * **Volumetric Clouds & Crepuscular Light Beams (God Rays):** Layered cumulus clouds casting sun-shafts through forward-scattered haze (Henyey-Greenstein phase function).
  * **Thin-Surface Subsurface Scattering (SSS) on Sails:** Sunlight passes *through* the woven canvas so the backlit sails glow warm amber while stitched seams and spars cast crisp shadow lines across them.
  * **HDR Bloom & AgX Filmic Tonemapping:** Soft warm halation around the bright sun-side sky and specular glints without clipping colors to harsh yellow.
* **Engine Subsystems Responsible:**
  * **Atmosphere & Sky System** (`eng-bevy` sky LUT / CC0 HDRI + volumetric cloud ray-marcher)
  * **Volumetric fog** (Bevy `VolumetricFog`, which marches rays per pixel, + `VolumetricLight` on the sun)
  * **Material / Shader System** (`ExtendedMaterial` / PBR thin-translucency SSS + stitched detail normal map)
  * **Post-Processing Pipeline** (Bevy HDR `Bloom` + `AgX` tonemap + auto-exposure)

---

## Plate 2 — Maritime Thunderstorm: Forked Lightning, Rain Curtains & Wet Specular

![Plate 2: Thunderstorm with forked lightning flash, slanted rain curtains, and drenched hull](../assets/references/brig-lookdev/plate_02_storm_lightning.jpg)

* **Effects Layered On:**
  * **Towering Volumetric Storm Anvil Clouds:** Multi-scattering dark indigo/slate cloud bottoms with bright silver scattering right around the lightning discharge.
  * **Procedural Lightning Bolt + Dynamic Flash Light:** Jagged emissive ribbon/bolt geometry paired with a transient high-intensity cool-white directional/point flash that instantaneously relights the sails, rigging, and wave faces.
  * **Slanted Rain Sheets & Rain Curtains:** Wind-advected GPU rain streaks near the camera + distant grey rain-curtain billboards sweeping over the island.
  * **Surface Moisture & Rain-Soaked Wood:** Darkened porous oak planks and soaked canvas glistening with sharp wet specular highlights + water streams pouring off the deck.
* **Engine Subsystems Responsible:**
  * **Weather** (`eng-env`: wind, cloud and rain as a pure function of seed, place and time. It has no lightning yet)
  * **Dynamic Lighting & VFX System** (transient HDR lightning light source + procedural ribbon/bolt mesh + bloom)
  * **GPU Particle System** (wind-slanted rain streaks & sea-surface raindrop splashes)
  * **Physically Based Wetness System** (Lagarde porosity albedo darkening + roughness drop + water-film clearcoat)

---

## Plate 3 — High Seas: Spectral Ocean Swells, Bow Spray, Foam Streaks & Hull Reflections

![Plate 3: Deep spectral ocean swells, explosive bow spray, scupper streams, and hull reflections](../assets/references/brig-lookdev/plate_03_heavy_seas_foam.jpg)

* **Effects Layered On:**
  * **Waves from the wind's spectrum:** Realistic irregular swells + mid-waves + fine wind chop (zero tiled repetition), with **emerald subsurface translucency** glowing through thin wave crests.
  * **Explosive Bow Wave, Spray & Scupper Streams:** Churning white 3D bow-foam volume, airborne sea-spray particles tearing off the cutwater, and dynamic water streams pouring back out of the deck scuppers.
  * **Persistent Lacy Foam & Aerated Wake:** Jacobian crest whitecaps + frothy turquoise wake trailing behind the stern.
  * **Distorted Planar / Hybrid Ocean Reflections:** Warm wooden hull strakes and sails reflected crisply across the rippling wave troughs.
  * **Dynamic Wet Waterline:** Wave-height-driven darkening and mirror-gloss wetness wrapping the lower strakes.
* **Engine Subsystems Responsible:**
  * **Ocean Simulation & Water Renderer** (`eng-ocean` + `eng-bevy/src/water`. L7 adds up a limited number of waves for everything ships feel, not an FFT. Shorter ripples are only drawn)
  * **Reflection System** (half-res **Planar Reflection** pass distorted by wave normals + sky IBL fallback)
  * **Fluid Contact & Particle VFX** (bow-wave foam emitter, airborne sea-spray GPU particles, scupper drip streams, persistent wake trail buffer)

---

## Plate 4 — Dense Rolling Sea Fog: Froxel Mist, Volumetric Lantern Halos & Dew Moisture

![Plate 4: Dense rolling sea fog banks with glowing warm amber lantern halos](../assets/references/brig-lookdev/plate_04_sea_fog_lanterns.jpg)

* **Effects Layered On:**
  * **Layered Volumetric Sea Fog (Froxels + Local Fog Volumes):** Non-uniform rolling fog banks hugging the sea surface, swallowing the distant island into a faint silhouette while drifting around the bowsprit and lower shrouds.
  * **Volumetric Mie-Scattering Lantern Halos:** Warm amber point lights at the stern and mainmast scattering rich glowing light cones through the suspended mist droplets.
  * **Specular Water Reflections of Local Lights:** Shimmering vertical golden light trails dancing across the oil-smooth dark water beneath each lantern.
  * **Cold Marine Moisture / Dew Sheen:** Subtle damp darkening and glossy low-angle Fresnel sheen across every timber and damp canvas panel.
* **Engine Subsystems Responsible:**
  * **Volumetric fog** (Bevy `VolumetricFog` + `FogVolume` banks with a 3D density texture. A froxel grid would be our own work, and nobody has decided on one)
  * **Clustered Local Lighting** (HDR point lights injected into both surface shading *and* the volumetric fog scattering pass)
  * **Water Surface & Reflection Shader** (analytic specular lobe for local point lights on capillary ripples)

---

## Plate 5 — Broadside Action: HDR Muzzle Flashes, Volumetric Gunsmoke Smog & Shockwaves

![Plate 5: Broadside cannon fire with HDR muzzle flashes, sparks, and billowing multi-scattered gunsmoke smog](../assets/references/brig-lookdev/plate_05_cannon_smoke_smog.jpg)

* **Effects Layered On:**
  * **Blinding HDR Muzzle Flashes & Glowing Embers:** Ultra-bright orange-white fire cores triggering realistic lens **bloom**, surrounded by ballistic glowing black-powder spark streaks.
  * **Multi-Scattered Volumetric Gunsmoke & Battle Smog:** Billowing smoke plumes shaded with **6-way lightmaps / volumetric self-shadowing**—warm sunlit cream on top, dense shadowed dark soot underneath, lingering leeward as battle smog driven by the 3D wind field.
  * **Dynamic Point-Light Bounce:** Transient fiery orange illumination bouncing off the wet wooden hull, lower sails, and glowing across the rippling sea surface right under the guns.
  * **Blast Shockwave Ripples:** Localized water disturbance rings radiating beneath the muzzle blast.
* **Engine Subsystems Responsible:**
  * **GPU Particle & Volumetric VFX System** (soft particles with depth-fade, 6-way lit smoke flipbooks / ray-marched smoke puffs, wind-field advection, spark trails)
  * **Dynamic Clustered Lighting** (short-lived high-intensity HDR orange point lights spawned by simulation `Fire` events)
  * **Interactive Water Ripple System** (rings drawn as tilted light only, so that drawn and simulated height still agree)

---

## Plate 6 — Gale-Force Wind: Rippling Cloth Sails, Spindrift & Weathered Wet Oak

![Plate 6: Gale-force wind straining rippled canvas sails, blowing spindrift, and soaking weathered oak planks](../assets/references/brig-lookdev/plate_06_wind_cloth_wet.jpg)

* **Effects Layered On:**
  * **Wind-Rippled Cloth Deformation:** Dynamic **XPBD cloth simulation** + high-frequency **wind-flutter micro-wrinkles** along the leech edges, visible stitched canvas seams, reef-point cords, and taut snapping motion on the red masthead pennant.
  * **Wind-Whipped Spindrift:** Horizontal sheets of fine white spray sheared off steep choppy wave crests by the exact same wind vector driving the sails.
  * **Weathered Wet Timber & Running Water Streaks:** Layered PBR oak planks with bevelled plank seams, salt-weathered wear, porosity darkening from sea spray, and vertical gravity-driven wet specular streaks running down the hull.
* **Engine Subsystems Responsible:**
  * **Unified 3D Wind Field** (`eng-env` shared vector wind + gust turbulence queried by cloth, ocean, and particles simultaneously)
  * **Cloth & Rigging Physics** (a cloth solver with lift and drag, plus small flutter in the shader. Milestone 4; there is no cloth crate yet)
  * **Layered PBR Material & Wetness Shader** (`eng-bevy` scanned CC0 wood/canvas detail normals, wear masks, and gravity-scrolling wetness streaks)

---

## Plate 7 — Bright Midday Coast: Crystal Shallows, Underwater Caustics & Crisp Rigging Shadows

![Plate 7: Bright midday coastal shallows with turquoise water absorption, submerged pebbles, caustics, and crisp rigging shadows](../assets/references/brig-lookdev/plate_07_shallows_caustics.jpg)

* **Effects Layered On:**
  * **Beer-Lambert Depth Absorption & Refraction:** Water depth buffer drives physical color absorption—crystal-clear emerald/turquoise near the shallow pebble beach (refracting submerged stones underneath) smoothly deepening to rich cobalt blue offshore.
  * **Refractive Underwater Caustics:** Animated sunlight caustic patterns projected onto the shallow seabed and lower hull.
  * **Shoreline Breaking Surf & Sun Glitter:** White frothy surf foam hugging the coastal depth contour + high-frequency capillary normal maps sparkling with crisp midday sun glitter.
  * **High-Resolution Cascaded Sun Shadows:** Razor-sharp shadows of every shroud, ratline, stay, and spar projected cleanly across the sunlit woven sails and wooden deck.
* **Engine Subsystems Responsible:**
  * **Coastal Water Optics** (`eng-bevy/src/water` scene-depth readback for Beer-Lambert extinction, screen-space refraction, seabed caustic projection, and depth-based shore foam)
  * **Shadow Mapping System** (high-resolution 4-cascade **Cascaded Shadow Maps [CSM]** with tight near-cascade texel density for thin rigging)
  * **Terrain & Coastal Blending** (wet-sand darkening band along the waterline where waves wash onto the pebble shore)

---

## Plate 8 — Moonlit Night: Silver Moonpath, Night Clouds & Warm Gunport Cabin Glow

![Plate 8: Moonlit night sea with silver-rimmed volumetric clouds, glittering moonpath, and warm glowing gunports](../assets/references/brig-lookdev/plate_08_moonlit_night.jpg)

* **Effects Layered On:**
  * **Nocturnal Sky & Silver-Lined Volumetric Clouds:** Moon disc scattering cool blue-silver rim light along cloud edges with subtle starfield and night marine horizon haze.
  * **Glittering Silver Moonpath:** Anisotropic micro-facet specular glint stretching across the wind-rippled dark indigo swells directly beneath the moon.
  * **Warm Multi-Light Interior Cabin & Gunport Spill:** Warm 2200 K candlelight shining out through the stern cabin windows and gunports, bouncing warm orange light across the red bulwarks, lower main sail, and shimmering vertically across the dark rippling sea.
* **Engine Subsystems Responsible:**
  * **Time-of-Day Sky & Celestial Lighting** (continuous sun/moon elevation rig driving sky scattering, ambient irradiance, and directional moonlight)
  * **Clustered Multi-Light Shading** (dozens of cheap local warm point/spot lights for cabin windows, gunports, and deck lanterns; cost on an M1 not measured)
  * **Auto-Exposure / Eye Adaptation** (histogram-driven night exposure tuning so shadows stay rich blue-black instead of muddy grey)

---

## Plate 9 — North Atlantic Overcast Drizzle: Diffused Sky GI, Crevice AO & Lens Moisture

![Plate 9: Moody North Atlantic overcast drizzle with diffused sky GI, crevice ambient occlusion, and damp porous surfaces](../assets/references/brig-lookdev/plate_09_overcast_drizzle.jpg)

* **Effects Layered On:**
  * **Overcast Diffuse Global Illumination (IBL + Sky Visibility Probes):** Heavy textured stratus cloud blanket eliminates harsh sun shadows; realism comes entirely from soft directional sky occlusion and bounced ambient light.
  * **Deep Crevice Ambient Occlusion (GTAO / SSAO):** Crisp natural darkening inside every gunport recess, under the railings, between timber strakes, and inside sail folds so nothing looks flat or "pasted on."
  * **Continuous Drizzle Saturation & Porous Darkening:** Every exposed wood and canvas surface darkened uniformly by absorbed moisture, contrasted with cool grey sky reflections on wet rails and muted rain-dimpled steel-grey swells.
  * **Muted Filmic Color Grading (3D LUT):** Subtle desaturated cool-slate palette inspired by *Master and Commander*.
* **Engine Subsystems Responsible:**
  * **Global Illumination & Ambient Occlusion** (sky-visibility SH probes + **GTAO / SSAO** + baked micro-AO in scanned PBR textures)
  * **Wetness & Weather Blending** (`eng-env` gives rain and drying rates; how wet a surface is gets added up outside it)
  * **Color Grading Pipeline** (32³ **3D LUT** + subtle film grain)

---

## Plate 10 — Blue-Hour Twilight: Rayleigh/Mie Horizon, Shallow Bokeh DoF & Lens Optics

![Plate 10: Blue-hour twilight dusk with amber-indigo horizon gradient, shallow bokeh depth of field, and glossy Fresnel water](../assets/references/brig-lookdev/plate_10_twilight_bokeh_dusk.jpg)

* **Effects Layered On:**
  * **Physical Twilight Rayleigh + Mie + Ozone Scattering:** Smooth photographic gradient from fiery amber-rose at the horizon through violet into deep twilight indigo overhead.
  * **Shallow Cinematic Depth of Field (Bokeh DoF):** Keeps the weathered brig razor-sharp while softly defocusing the distant hazy headland and nearest foreground swells via Circle-of-Confusion separation.
  * **Fresnel Dual-Tone Sky Reflections:** Smooth dusk swells and wet hull clearcoat reflect warm amber on wave fronts facing the horizon and deep blue on slopes facing the zenith.
  * **Optical Lens Polish:** Soft HDR bloom on warm deck lanterns, delicate horizontal flare, subtle vignette, and clean AgX highlight roll-off.
* **Engine Subsystems Responsible:**
  * **Physical Atmosphere LUT** (Hillaire/Bruneton Rayleigh + Mie + Ozone scattering model)
  * **Camera Optics & Post-Processing** (Bevy physically based `DepthOfField`, `Bloom`, `ColorGrading`, `ChromaticAberration`, and lens-droplet screen overlay)

---

## Master Summary: Effects → Engine Subsystems (Bevy 0.20.1 vs. Custom Crates)

| Visual "OMG" Effect | Plates | Responsible Engine Subsystem | How it can be built |
|---|---|---|---|
| **Sky gradient, sun/moon haze, aerial perspective** | 1, 7, 8, 10 | Physical Atmosphere LUT / Scanned CC0 Sky | Built into Bevy `0.20.1` (`Atmosphere` + HDRI `EnvironmentMapLight`) |
| **Volumetric clouds & cloud shadows** | 1, 2, 8, 9 | Ray-Marched 3D Cloud Pass (¼-res temporal on M1) | Custom shader/pass in `eng-bevy` (use CC0 HDRI first!) |
| **Sea fog, lantern halos & god rays** | 1, 4 | Ray-marched volumetric fog + local `FogVolume` | Built into Bevy `0.20.1` (`VolumetricFog`, `FogVolume` with a density texture). Cost on an M1 not measured. Bevy calls using it together with `Atmosphere` untested |
| **Spectral swells, foam, wakes, bow spray, caustics** | 3, 6, 7 | Summed waves from the wind's spectrum + Depth Absorption + Wake/Spray VFX | Custom `eng-ocean` + `eng-bevy/src/water` |
| **Ship & lantern reflections in water** | 1, 3, 4, 8, 10 | Half-Res **Planar Ocean Reflection** + Specular Point-Light Lobe | Custom pass in `eng-bevy/src/water` (fits forward drawing; not yet run on a real M1) |
| **Wet wood, puddles, rain ripples, dripping streaks, lens drops** | 2, 3, 4, 6, 9, 10 | Lagarde Porosity/Roughness Wetness Material + Lens Post Pass | Surface wetness (L10) + rain and drying rates from `eng-env` + our own lens pass |
| **Backlit glowing sails & wind-rippled cloth** | 1, 6 | Thin-Surface SSS Material + XPBD Cloth & Vertex Micro-Flutter | Sail shader (L11b). Cloth that moves: Milestone 4, no crate yet |
| **Gunsmoke smog, muzzle flashes, lightning, rain** | 2, 5, 9 | GPU Particles (6-Way Lit Smoke, Sparks, Rain) + Dynamic HDR Lights | Custom particles + Bevy Clustered Point Lights |
| **Diffused overcast GI, bounced deck light, crevice AO** | 4, 8, 9 | Sky-Visibility SH Probes (Ship-Local) + SSAO/GTAO + Baked Micro-AO | Bevy `ScreenSpaceAmbientOcclusion` + Custom Probe Baker (+ RTX optional) |
| **Cascaded rigging shadows, Bokeh DoF, Bloom, AgX grading** | 1, 7, 10 | CSM Shadow Maps + Camera Optics Post-Processing Stack | Built into Bevy `0.20.1` (`CascadeShadowConfig`, `DepthOfField`, `Bloom`, `AgX`) |

> **Key takeaway:** the brig's outline hardly changes across the 10 plates, though water, sail folds and shore do. Most of the jump comes from **5 repeatable engine layers**: (1) real scanned PBR wood/cloth + wet porosity, (2) real sky + aerial haze + volumetric fog/clouds, (3) spectral ocean + planar ship reflections + bow spray/foam, (4) backlit sail translucency + bounced shade light/AO, and (5) filmic exposure/bloom/DoF/AgX camera optics.
