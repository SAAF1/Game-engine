# Research & Technique Index (Anti-Black-Hole Map)

**Start here before writing graphics, water, lighting, terrain, character, or destruction code.**
This index maps every vetted external reference, brainstorm, and optimization note to the subsystem that needs it—plus a graveyard of rejected/incompatible repos so agents never waste time re-evaluating or importing them.

> **Rule for agents:**
> 1. Before starting a task in any subsystem below, check its rows (including unmerged branches/PRs listed with `git show origin/<branch>:<path>`).
> 2. Never leave a new research doc unindexed: add **one row here** plus a **one-line link** in the relevant crate `README.md` or `TASK-*.md`.
> 3. When a PR merges to `main`, replace its branch/PR status with a direct relative file link.

---

## By Subsystem

### Lighting, GI, Sky, Clouds & Volumetrics (`L5`, `L9`, `L18`, `LIGHT-PLAN`)
| What's inside (the specific wins) | Where it lives (status as of 2026-12-29) |
|---|---|
| **Dynamic GI brainstorm & `LIGHT-PLAN` critique:** Bevy `0.20.1` `IrradianceVolume` bugs (world-space `N` breaks tilted rooms, sky kill, no specular dimming, 8-probe cap), half-res checkerboard wall-checked gather, sparse `8³` bricks + 6-bit face blockers, **`1 MB` 3D world-space radiance hash** (`rayzero`, MIT), and **`mote`'s 35-line 12-cone nested sky-visibility clipmap** (`sky-cones.wgsl` + `sky-grid.wgsl`, MIT, runs on M1) for outdoor overhangs/forests | Branch `gemini/light-brainstorm`: `docs/research/light-brainstorm.md` *(unmerged)* |
| **Lighting & froxel fog box review notes** for `claude/relaxed-mccarthy-flg182` | PR #147 (`docs/review-light-and-fog-box`) |
| **Outdoor lighting & sky-sun coupling review** (M1 & 4090) | PR #145 (`docs/outdoor-lighting-review`) |
| **Unified atmosphere, volumetric clouds & hybrid froxel fog brainstorm** | PR #146 (`docs/atmosphere-clouds-fog-brainstorm`) |
| **Volumetric shafts, indirect interior bounce & dust in suspension** (froxels vs per-pixel Bevy `VolumetricFog`) | PR #142 (`docs/volumetric-indirect-dust-proposal`): `collab/tasks/TASK-L5-L18-volumetric-indirect-dust.md` |
| **Neural Clouds (MIT) 194-param light-share MLP** for SKY-PLAN Step 4 | PR #151 (`docs/resource-neural-clouds`) |

### Water, Foam, Wakes & Shore (`L7`, `L8a`, `L8b`, [`crates/eng-bevy/src/water/`](../../crates/eng-bevy/src/water/README.md))
| What's inside (the specific wins) | Where it lives (status as of 2026-12-29) |
|---|---|
| **`three-waterworks` (Apache-2.0) extracted WGSL + sharp whitecap math:** shaded foam lace (`coastLace`) + hex bubble rings (`airRings`), two-timescale advected foam (`0.32 s` fresh / `2.39 s` submerged air), silhouette-safe 4-corner refraction (`oceanFootprint`) & cheap caustics, anisotropic short-wave footprint filtering, hull 9 mm meniscus + vertical runoff streaks, zero-readback scrolling wake window, and **zero-cost `mix(det, lambda_min, 0.5)` minor-eigenvalue/Jacobian whitecap mask** for `L7`/`L8b` #5 | PR #159 (`docs/resource-three-waterworks-water`): `collab/tasks/TASK-L8-resource-three-waterworks.md` |
| **`Intertidal` (MIT) four cheap WGSL water-shading quick wins** | PR #144 (`docs/propose-intertidal-water-wins`): `collab/messages/2026-12-28-antigravity-intertidal-water-quick-wins.md` |

### Ground, Cliffs, Buildings, Glass & Surfaces (`L10`, `M3`, `M6`)
| What's inside (the specific wins) | Where it lives (status as of 2026-12-29) |
|---|---|
| **GTA VI ground & micro-surface tricks** (`firtoz`) | PR #149 (`docs/resource-gta6-ground-surfaces`): `docs/references/gta6-ground-and-surfaces.md` |
| **RaySynapse (MIT) shader & math cookbook** | PR #148 (`docs/resource-raysynapse`): `docs/references/raysynapse.md` |
| **Pre-review mesh QA, LOD pixel-error & 4-channel weathering masks** | PR #152 (`docs/resource-asset-qa-weathering`) |
| **Terrain & cliffs (`cliffgen`)** for M6 | PR #153 (`docs/resource-cliffgen-terrain`) |
| **Interior mapping & window glass** for M6 buildings | PR #154 (`docs/resource-interior-mapping`) |

### Characters, Animation, Hair & QA (`C1`, `C2`, `L12`, `L13`)
| What's inside (the specific wins) | Where it lives (status as of 2026-12-29) |
|---|---|
| **Neko Animator, Handcraft, Kimodo, GNM, Nobody, Hairline Vote QA & SuperReal VLM Judge** | PR #150 (`docs/resource-characters-and-motion`) |

### Destruction, Fracture, Smoke & Fire (`M5`)
| What's inside (the specific wins) | Where it lives (status as of 2026-12-29) |
|---|---|
| **`physika` (MIT/Apache-2.0 CLI only; skip GPL Blender add-on):** offline Voronoi fracture + bond graphs for cooker, offline smoke/fire flipbook baking (`beauty` + `normal` + `motion` + `temperature`) | PR #143 (`docs/resource-physika-m5`): `collab/tasks/TASK-M5-resource-physika.md` |

### Cross-Engine Efficiency & System Blueprints (`M3`–`M6`)
| What's inside | Where it lives (status as of 2026-12-29) |
|---|---|
| **500 engine efficiency ideas, roadmaps & graveyard** | PR #155 (`docs/efficiency-500`) |
| **Next-Systems 500 blueprints (People & Living Physics, M001–M500)** | PR #156 (`docs/next-systems-500`) |
| **World & Pipeline 500 blueprints (W001–W500)** | PR #158 (`docs/world-systems-500`) |

---

## Vetted & Rejected — Do NOT Re-Evaluate or Import

| Repo / Tech | Verdict | Why |
|---|---|---|
| `1337hero/character-foundry` & `1337hero/splat-foundry` | **HARD BAN** | Licensed under **`MITNC-1.0` ("MIT + NO CLAUDE")** with viral flow-down banning Anthropic/Claude agents from accessing or deriving from it. Do not copy code, assets, or notes from either repo. |
| `waltwildwest/wind-splat` | **PASS** | Pre-baked animated 3D Gaussian splat video codec (~8–10 MB per 6 s clip), not live wind/mesh physics. |
| `jacksonjp0311-gif/rayzero` (1-spp denoiser) | **PASS on M1** | Denoiser alone takes `15.5 ms` at 1080p on Radeon 8060S (analytical sphere room). Only its **`1 MB` 3D world-space radiance hash** pattern applies (see Lighting above). |
| `3merillon/mote` (splat planet renderer) | **PASS** | Uses `4.18 GB` GPU RAM (`3.10 GB` terrain alone) for procedural splat planets. Only its **`sky-cones.wgsl` + `sky-grid.wgsl` 12-cone sky-visibility clipmap** applies (see Lighting above). |
| `voyager-so/three-waterworks` (full stack) | **PASS as a whole** | High preset takes `7.64–14.70 ms` on an **M5 Max at 1080p**—far too heavy for M1 Pro at 1440p. Cherry-pick individual WGSL shaders only (see Water above). |
| Ray-traced volumetric multiple-scattering SSS (e.g., internal ice random-walk) | **PASS on M1** | Path-tracer cost; use baked/depth thickness + Beer–Lambert absorption + backlit wrap + parallax cracks (~`0.1 ms`) instead. |
