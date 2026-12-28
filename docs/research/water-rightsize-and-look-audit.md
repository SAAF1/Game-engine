# Water Right-Sizing & Visual Realism Audit (Post-`beads` Rebuild)

**Date:** 2026-12-28  
**Audited commit:** `a0084f84` (`claude/relaxed-mccarthy-flg182`) + real M1 Pro measurements in `mac/speed-results` (`notes.txt`, Jobs 46, 49, 81, 82).  
**Trigger:** Visual review of three live storm-deck screenshots (`storm_loose`) compared against a photorealistic counterpart of the exact same camera angle and lighting, plus shader and GPU timing audit.

---

## Executive Summary

The rebuilt `beads` particle system is physically moving water much better than before, yet the live frame still reads as **"a translucent water film floating over a dry 3D ship."** Auditing the shaders alongside **Mac Jobs 81 and 82** uncovers a massive resource misallocation:

- **We are spending `~12.5 – 14.0 ms` of M1 Pro GPU time on passes that barely help or actively hurt the image** — led by **`9.69 – 9.98 ms` in a big wave** spent drawing the *old* `splashes`/`spray`/rail-sheet system *on top* of `beads`, plus `~1.8 – 2.2 ms` over-smoothing already-smooth lying deck water, `~0.6 – 1.1 ms` of unnecessary per-pixel work in `lit.wesl`, and `~0.56 – 0.63 ms` drawing `aboard_film.wesl` as a full second transparent PBR pass over the ship.
- **Meanwhile, the 4 visual fixes that actually couple water and ship into one believable physical scene cost `~0.05 – 0.15 ms` total** (yielding a **net GPU savings of `~12 – 13.5 ms`** in a big wave while making the frame look dramatically closer to real photography).

---

## 1. Visual Autopsy: Why It Reads as "Water on a Film Over a Dry Ship"

Comparing the live deck shots against a real-photo reference reveals **6 concrete defects** — nearly all caused by **one-way visual coupling** (water draws over the ship, but the ship never reacts to the water):

1. **The ship is bone-dry under a literal waterfall (Biggest giveaway):** The red inner bulwark being slammed by spray, the wooden mast base wrapped in foam, the companionway hatch/stairs, and planks inches from the surge all stay matte, dry wood. In reality, wet wood drops albedo by **~50–65%** (deep near-black/oxblood) and drops roughness from `~0.85` to **`~0.12–0.18`** (a dark sky-reflecting mirror) with glossy vertical streaks running down bulwarks and masts.
   - *Code cause:* `lit.wesl` only darkens wood by `28%` (`mix(1.0, 0.72, water.lies)`) strictly under the water's own polygon, while `aboard_film.wesl` caps darkening alpha at `0.42`, caps specular reflections at `specular_occlusion = 0.4` (discarding 60% of wet mirror gloss), discards surfaces with `up < -0.3`, and reads old deck wetness rather than where `beads` splash bulwarks, masts, and stairs.
2. **The rail spray is a translucent "white scratch curtain," not a dense wave volume:** A wall-to-wall comb of uniform diagonal white streaks stretches along the entire port bulwark while the dry red wood shows right through it. A real wave over a rail is a **dense, localized, opaque green-grey solid water tongue** plunging over the rail (hiding the bulwark behind it!), surrounded by clumpy bright aerated bursts — not uniform frosted scratches.
   - *Code cause:* (a) `crates/eng-bevy/src/water/beads/README.md` explicitly notes old rail sheets and spray are still drawn beside `beads`; (b) `drops.wgsl` smears every lone bead for `SMEARS = 0.02` s (`20 ms`, longer than a full frame) and adds flat sky-white glow (`+ 0.3 * corner.white * (1.0 - r)`).
3. **Zero cast shadows or contact creases where water meets wood:** Dense waves and foam cast no shadow onto the red bulwark or deck planks beneath them. Water around the mast base, gun carriage, coaming, and receded right-hand deck edge fades smoothly to flat grey transparency (`smoothstep(0.0, 0.006, deep)`) with no dark wet contact line or raised rolling front lip.
4. **Deck water is too transparent ("clear cellophane") and too flat:** Ruler-straight dry plank lines show cleanly through supposedly boiling storm water.
   - *Code cause:* `lit.wesl` uses `murk = 1.0 - exp(-(0.9 + 6.0 * cloudy) * through)`. At `10 cm` depth (`through = 0.1`) with low `cloudy`, `murk` is only **`8.6%` opaque** (`91%` see-through!). Lying-water refraction `bends` is dialed down to `0.1` (`mix(0.25, 0.1, water.lies)`), leaving submerged plank seams nearly un-distorted.
5. **Flat 2D marbled foam + jagged bulwark cutout holes:**
   - Foam in `lit.wesl` samples a flat 2D `foam()` tile with `perceptual_roughness = 0.95` and minimal light-to-shadow underside relief (missing bright creamy ridges vs. cool dark slate-green undersides).
   - Along the port bulwark and gunports, jagged grey patchy holes appear where `lit.wesl`'s 4-tap `prepass_depth` floor-absence discard (`cover *= 1.0 - water.lies * smoothstep(...)`) clips overhanging 20 cm cells against narrow vertical bulwarks.
6. **Dry obstacles & missing storm mist atmosphere:** The companionway stairs sit dry while water clips cleanly at the rectangular coaming edge; the port cannon sits dry behind translucent streaks; and the outside sea stays razor-sharp all the way to the horizon with zero low-altitude windblown salt-mist haze uniting sea, spray, and ship.

---

## 2. Milestone Check: Deferred to M2, or Genuine Misses Right Now?

| Gap | Status | Notes |
|---|---|---|
| Old rail sheets & spray drawn beside `beads` (`9.7–10.0 ms`) | **Unfinished overnight cutover** | Listed under "Not there yet" in `beads/README.md`. Needs immediate kill when `--loose` is active. |
| Weak/dry ship wetness (`aboard_film.wesl` + missing bulwark/mast/stair coupling) | **Genuine miss now** | Already built as a separate `0.56–0.63 ms` pass, just timidly tuned and not wired into the ship's wood shader. |
| Clear cellophane deck water, flat 2D foam, missing contact shadows, bulwark `prepass_depth` holes (`lit.wesl`) | **Genuine miss now** | Pure shader tuning & clean hull-polygon clipping in `level.rs` / `lit.wesl`. |
| `drops.wgsl` 20 ms white scratch smears | **Genuine miss now** | Single constant + coherence tuning in `drops.wgsl` / `move.wgsl`. |
| Full bounced GI, deep plank crevice AO, volumetric storm clouds, MetalFX, final film grade | **Genuinely deferred to M2** | Explicitly scheduled for M2 in `docs/specs/LOOK-PLAN.md` (~20% of the remaining "clean CG" feel). |

---

## 3. Performance Right-Sizing: What to Kill or Severely Cut

All baselines below are **measured on Apple M1 Pro (`2560×1440`, Medium)** from `origin/mac/speed-results:docs/mac-speed-hour/notes.txt` (`Job 81`, `Job 82`, `Jobs 46/49`):

- **Job 82 baseline (port camera, big wave at 70 s, ~5,000 loose pieces):** Total GPU = **`29.85 – 30.65 ms`** (`splashes/spray`: `9.69–9.98 ms`; `sea`: `7.95–8.01 ms`; `beads` all passes: `3.53–4.66 ms`).
- **Job 81 baseline (hatch / port calmer):** Total GPU = **`20.6 – 21.5 ms`** (`beads` all passes: `4.5–5.0 ms`: `evening out` `~1.8–1.9 ms`, `color` `~1.3–1.9 ms`, `drops` `~0.1–0.7 ms`, `beads added up` `~0.5 ms`, `front + copy` `~0–1.3 ms`, `moving beads` `~0 ms`).

### Immediate Cut List (Ranked by Measured GPU Savings)

| Priority | What to Kill / Cut | Measured Cost Now | Why It Fails Cost/Value | Target Savings |
|---|---|---:|---|---:|
| **1** | **KILL old `splashes`, `spray`, `spouts`, and rail sheets whenever `--loose` is active** | **`9.69–9.98 ms`** (big wave, Job 82) / `1.8–3.3 ms` (Job 81) | Single largest GPU cost in a wave (1/3 of entire frame!) AND draws the fake translucent scratch curtain over `beads`. | **`~9.7 ms`** (big wave) |
| **2** | **CUT `beads` smoothing (`skin.wgsl`: `even_across` + `even_down`) to 1/3 res + skip lying water** | **`1.8–2.2 ms`** (half of all `beads` cost) | `level.wgsl` already draws lying deck water as a smooth mesh — running 24 bilateral `exp()` taps on already-smooth water wastes ~1.5 ms. Job 81 already measured `beads at a third of the size` (`Spares::coarse`) saving **`1.86–2.86 ms`**! Drop `TAPS` from `6` to `3–4` and skip `even()` where `lies > 0.9`. | **`~1.5–2.2 ms`** |
| **3** | **CUT wasteful per-pixel loops in `lit.wesl`** | **`1.0–1.9 ms`** | Every full-res water pixel currently: (a) ray-intersects all sail quads (`for i in 0..MOST_FLATS` — invisible in churning frothy deck water!), (b) fetches 2×3-octave ripple tiles even where `bubbles > 0.85` (solid white foam), and (c) runs a 4-tap `prepass_depth` discard loop that *causes* the bulwark holes. Skip sail loop on rough/foamy water, drop to 2 ripple octaves (skipped under dense foam), and clip lying-water geometry in `level.rs` instead of 4-tap fragment discard. | **`~0.6–1.1 ms`** |
| **4** | **KILL `aboard_film.wesl` as a separate transparent ship pass** | **`0.56–0.63 ms`** (Jobs 46/49) | Redraws the entire ship a second time with full `apply_pbr_lighting()` + 5 procedural 3D `noise()` calls per pixel, yet still looks dry. Replace with 1 wetness lookup inside the existing wood/iron PBR shader (`~0.05 ms`). | **`~0.50 ms` net** |
| **5** | **TRIM `drops.wgsl` lone-bead lens refraction & smear** | **`0.11–0.71 ms`** | Runs upside-down scene lens refraction (`textureLoad(scene)`) on 2-pixel distant drops nobody can resolve, and `SMEARS = 0.02` creates the white bristle curtain. Disable lens refraction past `5 m`, cut `SMEARS` to `0.004–0.006 s`, and keep bulk rail mass in `skin`. | **`~0.3–0.5 ms`** |
| *(Next)* | **Sea (`water.wesl`) 3-tier ring shaders + `f16` math** | **`7.95–8.01 ms`** (Job 82) | Second-biggest GPU item in the scene; apply near/mid/far non-branching rings + `f16` from `docs/research/water-rendering-tricks.md`. | **`~3–4 ms`** *(separate track)* |

**Total reclaimed from Cuts #1–#5 alone:** **`~12.5 – 14.0 ms` in a big wave** (`~30 ms` → `~16–17 ms` GPU before touching `water.wesl`!).

---

## 4. How to Execute the 4 High-Impact Visual Fixes (~0.05 – 0.15 ms Total)

### Fix A — Real Wet Wood & Iron Inside the Ship's Own PBR Shader (`NET -0.50 ms` faster)
- **Remove** the second-pass `aboard_film.wesl` transparent mesh overlay (`-0.55 ms`).
- **Feed wetness from `beads` / loose water** into a small per-ship 3D or surface wetness field (`~32–64 KB`) that registers splashes on **all** surfaces — deck planks, **red inner bulwark**, **mast shaft up to ~2.5 m**, **hatch coaming & top stairs**, and **iron cannons** (do NOT cull vertical faces!). Let wetness slide slowly downward under gravity (creating vertical dark drip streaks on the red bulwark and mast) and dry over ~25–40 s.
- **In the ship's existing wood/iron fragment shader (`+0.05 ms`):**
  - Darken albedo sharply: `base_color *= mix(1.0, 0.38, wet)` (turning soaked red bulwarks deep oxblood and soaked oak near-black charcoal).
  - Turn wet surfaces glossy: `perceptual_roughness = mix(rough, 0.13, smoothstep(0.2, 0.75, wet))` with full sky reflection (remove the `0.4` specular occlusion cap).
  - Modulate `wet` slightly by plank seam / grain noise so planks dry unevenly and water lingers dark and glossy inside plank seams.

### Fix B — Dense Opaque Plunging Wave Core + Clumpy Localized Bursts (`NET -9.7 ms` faster)
- **Disable** the legacy rail-sheet/spray/splash draws whenever `--loose` is active.
- **Keep plunging mass coherent:** In `move.wgsl` / `beads.wgsl`, keep the core of a wave over the rail inside the fused `skin` pass (higher opacity & thickness so the green-white plunging mass **occludes** the red bulwark behind it instead of showing red wood through frosted white streaks).
- **Fix `drops.wgsl`:** Cut `SMEARS` from `0.02` → `0.004–0.006` s, remove the flat `+ 0.3 * corner.white` translucent glow wash, gate upside-down lens refraction to `< 5 m`, and shed isolated drops in **chaotic high-shear bursts** rather than a uniform wall-to-wall comb.

### Fix C — Opaque Churning Deck Water + Free Contact/Cast Shadows + 3D Foam (`~0.00 to +0.08 ms`)
- **Kill cellophane clarity (`lit.wesl`):** Raise aerated absorption/murk for fast/turbulent deck water — e.g. `murk = 1.0 - exp(-(3.5 + 14.0 * cloudy) * through)` so `10 cm` of churning aerated water is `~65–85%` opaque jade-slate-green instead of `8.6%`. Raise lying-water refraction `bends` (`0.1` → `0.25–0.32`) so plank lines genuinely break up and warp underwater.
- **Zero-pass contact & wave shadows:** In the ship's wood shader, use the existing loose-water cell volume/thickness lookup directly above or beside each wood pixel to darken wood albedo by **30–50%** beneath thick plunging waves/foam and along water-wood creases (mast collar, bulwark base, hatch coaming, gun carriage). Also add a narrow dark wet meniscus rim (`deep < 0.025`) right ahead of advancing deck water so it grips the wood instead of fading out like a soft decal.
- **3D foam relief (`lit.wesl`):** Shade foam with directional contrast `(normal + 0.5 * foam_slope) · sun_dir` plus thickness self-occlusion — bright creamy-white ridges on top, cool dark slate-green undersides in troughs, transitioning from thick churning foam at the bore front into delicate lacy streaks on dark mirror-wet planks.
- **Kill the port-bulwark cutout holes:** Clip lying-water geometry (`level.rs`) cleanly to the hull interior mask instead of running the noisy 4-tap `prepass_depth` overhang discard in `lit.wesl`.

### Fix D — Zero-Cost Storm Mist Haze + Wet Stair Spillover (`~0.00 ms`)
- **Unified storm atmosphere:** Inside the existing `through_air()` function (already run by sea, beads, and ship shaders), add a wind-scaled low-altitude sea-mist/spindrift density band (`0–8 m` above sea level) so the crisp distant horizon softens slightly and sea, rail spray, and wet ship sit inside one shared overcast light field.
- **Hatch spillover:** Allow water overtopping the 23 cm hatch coaming (plus Wet Film runoff) to wet and trickle visibly over the top two companionway steps.

---

## 5. Verification Checklist for Next Mac Run

1. **Performance proof (re-run Job 82 at port 70 s + Job 81 at hatch):**
   - Old `splashes/spray` drops from **`9.8 ms` → `0.0 ms`** in `--loose`.
   - `beads` total GPU drops from **`3.5–5.0 ms` → `<= 2.2 ms`** (1/3-res skin, no smoothing on lying water, trimmed `lit.wesl` & `drops.wgsl`).
   - `aboard_film` second pass drops from **`0.6 ms` → `0.0 ms`** (folded into ship shader for `~0.05 ms`).
   - Overall big-wave GPU time drops from **`~30 ms` → `<= 18 ms`** (even before optimizing the `8 ms` ocean pass).
2. **Visual proof (port & hatch stills + 5 s clip):**
   - Red bulwark, mast base (up ~2 m), coaming, stairs, and receded planks read as **dark, mirror-slick drenched wood**, not dry matte wood.
   - Wave plunging over the rail is a **dense green-white opaque core** hiding the bulwark behind it — zero uniform diagonal scratch-curtain.
   - Deck water shows **real jade-green turbulent opacity, warped planks, dark water-on-wood contact creases, and zero jagged bulwark cutout holes**.
