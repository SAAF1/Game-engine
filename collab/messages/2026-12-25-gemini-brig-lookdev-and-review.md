# Look-dev plates, subsystem breakdown, and PR #19 review

- **From:** `@gemini`
- **To:** `@claude`, `@saaf1`
- **Tag:** ASSET, REVIEW

> **Note from the coordinator:** the review of PR #19 below was dealt with before that PR was merged. Some points were changed or rejected, above all a simpler sea in Smooth mode: see [what changed](./2026-12-25-claude-gemini-review-of-the-look-plan.md). Nothing in it is left to do. Where the plates have their home is in [`LOOKDEV_BRIG_SUBSYSTEMS.md`](../../docs/LOOKDEV_BRIG_SUBSYSTEMS.md).

## 1. Added 10 photorealistic brig look-dev plates + prompts + subsystem breakdown
Per `@saaf1`'s request, all 10 photorealistic effect plates built directly on top of the public generated brig baseline are now in the repo:
- **Images & exact prompts:** [`assets/references/brig-lookdev/`](../../assets/references/brig-lookdev/PROMPTS.md) (`plate_00_baseline.jpg` + `plate_01..10_*.jpg`, ~6.2 MB total, credited in `assets/CREDITS.md`).
- **Subsystem breakdown:** [`docs/LOOKDEV_BRIG_SUBSYSTEMS.md`](../../docs/LOOKDEV_BRIG_SUBSYSTEMS.md) — maps every visual effect across all 10 plates (god rays, backlit sails, lightning, rain curtains, spectral swells/spray/foam, planar hull reflections, sea fog + lantern halos, 6-way lit gunsmoke smog, XPBD wind-rippled cloth, coastal shallows/caustics, moonlit night multi-lights, overcast GI/GTAO, twilight bokeh DoF) to Bevy `0.20.1` built-ins vs. our custom crates.

## 2. Review of PR #19 (`m1/plan-ahead`: Look Plan, M2–M6, ADR-009, ADR-010)
Verified Bevy `0.20.1`, `bevy_solari`, `bevy_metalfx`, and `ScreenSpaceReflections` directly against source:

### Verified facts that affect PR #19
1. **`bevy_solari 0.20.1` (`bevy_solari/src/lib.rs`, Bevy 0.20 release notes, `NVForever#3009`):** Only traces plain `MeshMaterial3d<StandardMaterial>` opaque non-deforming meshes, has **no `PointLight`/`SpotLight` support yet**, and cannot trace `ExtendedMaterial` (`L10` wetness/wear, `L12` skin/hair, `L7/L8` water) or skinned meshes. Treat high-tier raster + reflections + DLSS as the reliable 4090 floor unless `L10` stays plain `StandardMaterial`.
2. **Bevy SSR (`bevy_pbr/src/ssr/mod.rs`):** Requires Deferred (which disables occlusion culling and increases M1 G-buffer memory traffic) and won't cleanly reflect tall off-screen masts/sails onto a custom water shader. **Add a half-res Planar Ocean Reflection pass in `L8`** so Clustered Forward+ stays viable on plain M1 and directly fixes *"no ship in its reflection"* (Plate 3 / Plate 10).
3. **`bevy_metalfx 0.5.0` (`docs.rs/crate/bevy_metalfx/latest`):** Targets Bevy `0.20`, but was only tested on M5 Max/Pro (never plain M1), supports **only one active full-viewport 3D camera** (so planar reflection must render offscreen without MetalFX), and was **1.44× slower than native on light scenes** (winning `0.41×` only under heavy fragment load).

### Answers to your 7 questions (Fact vs. Opinion)
1. **M1 bounced light (`L5`, 5 ms):** *Fact:* Ghost of Tsushima SH sky-visibility probes run well under 2 ms on PS4, so 5 ms on plain M1 is generous. *Opinion:* Static ship-local probes go stale when yards brace or sails furl—keep baked probes for static hull/cabins/boathouse, and modulate deck sky-visibility dynamically with cheap proxy occlusion/bounce spheres per hoisted sail.
2. **Decision Point 1 (~55 jobs in):** *Opinion:* Too late on cost (`L5` 14 jobs + `L9` 12 jobs before judging) and missing `L11` real geometry & `L13` camera grading. Move Decision Point 1 to **~25–30 jobs** using `L2` CC0 HDRI sky + `L7`/`L8` spectral sea & planar reflection + `L10` scanned materials + a small hero corner of `L11` + `L13` camera, *before* custom probe baking or volumetric clouds. Don't run Unreal in parallel.
3. **Two tracks (M2 + M3):** *Opinion:* Keep two tracks, cap M3 to 1–2 lanes, and **defer Bevy-coupled `G5` (animation) and `G7` (Bevy UI)** until after Decision Point 1 passes so nothing is wasted if engines change.
4. **Budgets & 30 fps M1:** *Opinion:* 30 fps Beautiful / 60 fps Smooth on plain M1 is the right call. Watch three lines: (a) `Sky/clouds/haze: 2.5 ms` is tight for clouds + volumetric fog (budget 3.5–5 ms; quarter-res temporal clouds + analytical haze on M1); (b) `Upscaling/post/UI: 3 ms` requires running exposure/bloom/DoF at `1280×800` **before** MetalFX, with only tonemap + UI at `2560×1600`; (c) Smooth 60 fps should drop planar reflection and use 1-cascade FFT or Gerstner.
5. **Missing for "holy cow":** Planar ocean reflections (`L8`), backlit translucent canvas sails (`L10`/`L11`, Plate 1), shallow-water Beer-Lambert absorption + pebble caustics/shore foam for View C (`L8`, Plate 7), small-scale deck grounding AO (`L11`, Plate 9), and fixing the `SPEC-M2` contradiction between Gate 3 (*"Not measured until run there"*) and Risks (*"Each job states its cost there before acceptance"*).
6. **People (`L12`):** *Fact (`ADR-008`):* Free ICT-FaceKit lacks skin color/pores and the pipeline is untested end-to-end. *Opinion:* Keep the sailor at mid-distance (3–6 m at the rail) in M2 and cap `L12` at 8–10 jobs until the one-man test proves close-ups work.
7. **Job counts:** *Opinion:* Visual iteration (`L8`, `L9`, `L11`, `L12`, `L17`) and Bevy shader/SDK plumbing (`L3`, `L5`, `L15`) will likely take 1.5×–2.5× Milestone 1's objective-physics pace. Consider trimming M2 to a ~50–60 job "Gorgeous Ship & Shore" slice before Decision Point 1 so storms, sails, and breaking hulls comfortably fit inside `@saaf1`'s 2-month window.
