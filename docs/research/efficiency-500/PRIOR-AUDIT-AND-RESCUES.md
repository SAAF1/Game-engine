# Prior Proposals, Implemented Speedups & Rescue Audit Dossier

**Audit Date:** 2026-12-29  
**Audited Baseline:** `docs/efficiency-500` off `claude/relaxed-mccarthy-flg182` (`543499b7`), plus fetched remote branches (`origin/gemini/speed-brainstorm`, `origin/gemini/water-rightsize-audit`, `origin/docs/*`, `origin/collab/*`, `origin/night/*`, `origin/mac/speed-results`).  
**Target Hardware Reference:** Apple M1 Pro (16 GPU cores, Apple7 TBDR, 200 GB/s unified memory, 16 GB RAM, 24 MB SLC, 32 KiB tile/threadgroup SRAM, 60 fps = 16.7 ms @ 2560×1440 drawn at 44% = 1707×960 = 1.64M px) + RTX 4090 (4K 60+ fps).  
**Governing ADRs (tag any challenge `[ADR-CHALLENGE: ADR-XXX]`):**
- `ADR-001`: Pinned Bevy `0.20.1`; simulation crates (`eng-core`, `eng-env`, `eng-ocean`, `eng-physics`, `eng-sim`, `eng-light`, `eng-audio`, `eng-input`) never depend on Bevy.
- `ADR-004`: GPU-less CI testing + fidelity tiers (gameplay sight/physics must not diverge across tiers).
- `ADR-009`: Look comes first, one world across all machines, Forward+ core without requiring HW RT (Bevy 0.20.1 Solari skips `ExtendedMaterial` and skinned meshes).
- `ADR-010`: Deterministic simulation for replay/multiplayer — **physics/mass/water/crew state must NEVER depend on camera frustum/distance or GPU readbacks**.
- `ADR-012`: Patched `vendor/oxijolt` (Jolt Physics 5.7 via `oxijolt 2.0.1`).

---

## 1. Executive Map of All Prior Idea Sources

### 1.1 Local Docs on `docs/efficiency-500` (`543499b7`)

| File Path | Scope | Approx. Idea / Item Count | Status / Provenance |
|---|---|---:|---|
| `docs/SPEED-IDEAS.md` (880 lines) | Master ledger of M1 Pro speedups, Rounds 1–20 reviews, Jobs 1–89 real Mac benchmarks, fixed-cost floor, 4-ship/400-man & 4-large-ship/3200-man profiling, 120 Hz pacing, Apple7 anti-patterns | ~75 distinct ideas + ~30 measured Mac jobs | Living ledger; mixes `[M]` Mac measurements, code audits, and Gemini round verdicts |
| `docs/LATER.md` (84 lines) | Deferred wishes & architectural invariants (`xtask check` enforced): autonomous sailors, modular characters, organ/wound injury, procedural destruction, parked water/smoke revisit, 3200-man off-sync sim idea, Intertidal 2 tweaks | 7 major deferred tracks | Active contract (`Touches:` checked by CI) |
| `docs/OCEAN.md` (39 lines) | Sea-state coverage matrix (calm, breeze, strong, storm, hull/wake, deck, shore, rain, night, shallow, underwater) + 6 photo-gap findings | 11 sea regimes + 6 gaps | Status tracker; calm/breeze already at 14.3–14.4 ms (60+ fps) on M1 Pro |
| `docs/specs/ENGINE-PLAN.md` (104 lines) | Genre-agnostic M5 roadmap (Siege/Flight/Road/Sail test): spawn/despawn, bonds/joints, material-agnostic blows, structural breaking, holes/consequences, rules door | 6 engine bricks | Proposed 2026-12-28 |
| `docs/specs/LIGHT-PLAN.md` (118 lines) | Per-room leak-free light lattices (`eng-light`), share-based relighting, thin-wall shut faces, dimmed reflections, surface scatter, exposure adaptation, air beams, PR #145 outdoor review | 4 implementation steps + 11 review deltas | Steps 1–3 built (room light ~0.85–1.25 ms M1 Pro in Job 97); fire bounce & local exposure open |
| `docs/specs/SKY-PLAN.md` (286 lines) | Unified sky/clouds/fog/weather contract (`SkyNow`), Bevy 0.20.1 `Atmosphere`/`VolumetricFog` audit, cloud dome vs photos, `128×64×64` froxel fog box, lightning, soft-hour blending, PR #147 box review | 5 steps + 10 tricks + 8 review catches | Steps 1, 3 (partial), 5 built; Step 4 live dome clouds **STOPPED** (lost blind test vs photos); soft-hour baked sky blend planned |
| `docs/specs/ONE-WATER.md` (93 lines) | Unified 3-form loose water (`Sea` / `Pieces` 2L / `Wet`), CPU FLIP + GPU beads, exact integer-mL ledger, known faults & next-time thin-layer hybrid note | 3 forms + 8 acceptance tests | **Switched on for good** (parked with known faults: 2L clumps, dry hatch strip, rail spawn) |
| `docs/specs/WATER-ABOARD.md` (65 lines) | Replaced shallow-water deck `basin` spec (20 cm SWE, gunports, scuppers, holds, weight/torque) | 8 mechanics + 4 sub-phases | Superseded by `ONE-WATER.md`, though `eng_ocean::basin` SWE is explicitly nominated in `ONE-WATER.md:19` as the next-time deck thin-layer rescue |
| `docs/research/deep-water/{DESIGN,IDEAS,SOURCES}.md` (322 lines) | Independent CPU-pieces + GPU-beads design (`DESIGN.md`), 72 weighed fluid ideas (`IDEAS.md`: 13 own, USED/LATER/NO verdicts across MLS-MPM, PB-MPM, PBF, SPH, FLIP, APIC, LBM, super-droplets, screen-space splatting, density grid) | **72 fluid ideas** | Directly birthed `eng-ocean/src/pieces/` and `eng-bevy/src/water/beads/` |
| `docs/research/light/{README,1-best-games,2-cheaply-on-a-mac}.md` (400 lines) | AAA lighting survey (DOOM TDA, Enshrouded, 007 First Light, Lumen/Lite, Tiny Glade, AC Shadows, Teardown, Far Cry 3, Barringer rooms) + M1 Pro cost/bandwidth/leak audit + 3 unusual ideas (Openings-as-lamps, CPU room-network radiosity, ship-local lamp visibility grid) | ~25 lighting techniques + 3 novel architectures | Directly shaped `eng-light` per-room architecture |
| `docs/research/water-rendering-tricks.md` (237 lines) | Pure rendering/shading shortcuts for M1 Pro: 3-tier non-branching rings, `f16`, TBDR HSR + half-res refraction, sky/depth LUTs, Wronski/AMD dual-source reflections, Bruneton geom→normal→BRDF, Dupuy-Bruneton whitecaps, TNDF, Chermain/Deliot-Belcour glints, inline Laplacian/Hex-tiling foam, 4-line SSS, 1-tap height self-shadow, Wallace caustics, Horizon VDM curls, compute point-splatting droplets, 3-tier droplet LOD | **21 rendering tricks** (6 sections) | Mostly **UNIMPLEMENTED** in `water.wesl` (explicitly queued in `ONE-WATER.md:92`) |
| `docs/research/round17/{1..4}.md` (241 lines) | (1) Forensic 5 ms end-of-picture breakdown (`join.wesl` 27 fetches/12 exp, `veil_before` `codes[9]` spill, 16-pass bloom, 12 `pow()` tonemap); (2) Open-sea breaking lifecycle + 256 KB toroidal foam-age map; (3) Shore dual-depth `corners`+`once` architecture; (4) 6 proven simulation/physics bugs | ~25 diagnostic findings & fixes | Shore `once` partially landed; several `join`/tonemap/bloom/breaking-map optimizations remain open |
| `docs/research/round18/{1..3}.md` (192 lines) | (1) 8 shore photo gaps; (2) Unified `Blow` + `MaterialDamage` orthotropic oak fracture (`<195 KB` for 100 planks); (3) Quantified Lab/sRGB audit of orange wood & dirty low clouds + top 5 cheap deck wear cues | ~20 look & destruction designs | Destruction design feeds `ENGINE-PLAN` Brick 4; some color/cloud tweaks landed |
| `docs/research/round19/{1..3}.md` (167 lines) | (1) Forensic Bucket 4 ("ships/things/sea/sky" 7.4–8.7 ms w/o sea) breakdown: `gleam` 1.05–1.86 ms, `haze` 0.54–1.36 ms, leaked SSAO 0.48–1.35 ms, `128³` 3D noise 0.83–0.90 ms, `roofed()`+duplicate GGX 0.38–0.75 ms, `drops` rings 0.34–0.75 ms, 8× aniso `-1.585` mip bias; (2) 3-tier battle smoke (`≤1.5 ms`); (3) Capsize physics audit (8 failing tests) | ~18 perf catches + smoke + capsize audit | SSAO sea/sky skip & `haze` early-skip landed; `gleam`, `128³→64³` noise, aniso/mip-bias, `drops` rings still open/partially open |
| `docs/research/round20/1-water-aboard.md` (52 lines) | Green-water naval numbers (Buchner/Ritter/Torricelli) & 6 `pools.rs` code-audit failures | 6 fixes | Historical (superseded by `ONE-WATER.md`) |
| `docs/research/round21/{1..3}.md` (132 lines) | (1) Quantified night lighting & playable cheats (5 modes + lantern falloff); (2) Harsh 10-item visual critic review + 3 "stop polishing" items; (3) Physical thresholds for water hitting sailors, brig stability (`GM_eff`), barrels/crates | 10 visual critiques + physical tables | Guides night lighting & M5 water-crew interaction |
| `docs/research/round23/{1..3}.md` (260 lines) | (1) Independent APIC sparse-brick one-water design; (2) Harsh critique of 7-system `ONE-WATER` draft (camera-woken `Liquid` ADR-010 break, PBF 100k–200k M1 blowup, negative wave particles, Weber breakup, 3D foam POM); (3) 10 cross-domain fluid tricks (narrow-range anisotropic fusion, closed-form drag arcs, meteorology super-droplets, wave particles, static-SDF APIC, Stage A/B ocean foam, naval `2D+t` bow slicing, tall cells, damping collars, peripheral angular LOD + curl-noise + FMM vortices) | **10 cross-domain fluid tricks** + 5 structural critiques | Partially adopted (super-droplets, narrow-range filter, ship-local frame); several tricks (`2D+t` bow, negative wave particles, Stage A/B POM foam, closed-form drag arcs) unused |
| `docs/research/round24/{1..4}.md` (216 lines) | (1) Flat-array 25 cm CPU 2×2×2 FLIP + 16-SOR + atomic-free GPU G2P skin (diagnosing Job 48's **21.6M contended global atomics**); (2) Catalog of **22 fluid architectures** (PB-MPM, CK-MPM, Gather-FLIP, FluidX3D M1 Pro LBM `2329 MLUPs/s`, THINC VOF, bilevel meshlets, Force-Group "Water-Bone" skinning); (3) 4 doubts & 3 kill tests; (4) **Rescue Notes for Claude** (9 deep rescue blueprints incl. `@saaf1`'s Force-Group / Water-Bone skinning) | **22 fluid ideas + 9 rescue blueprints** | High-value rescue source for fluid & particle efficiency |
| `docs/research/round25/{ANSWER,AUDIT,ADDENDUM-glob-teleport-bugs}.md` (175 lines) | Code trace of `beads` bugs: `loose.rs` inside-rail teleport, `move.wgsl` `room=0.36 m` invisibility + `FARTHEST=0.45 m` leash + `age>10` lock, `level.rs` `LIES=0.2` jelly ridge & `shores()` 60 cm smudges, `skin.wgsl` `even` 2–2.6 ms over-smoothing, `surface.wesl` `wet*=outside` dry seams, 2-lookup 3D `Tank::wet()` wetness | 10+ root-cause diagnoses & fixes | Partially merged (`39917bf3`, `b054a4f4`, `22799b26`, `2cfef0a9`); `from_edge` & free ballistic ring buffer remain unmerged/unbuilt |
| `docs/research/round26/{1-own-ideas,3-plan,puffs/README}.md` (95 lines) | Unified explosion recipes (`MJ`/fuel/particles), 4 air-motion architectures (fixed box, growing box, 300 whirls/vortices, recorded 3D), final decision for **recorded 6-way puffs only** (`1.53 ms` measured Job 93, live air dropped) | 4 smoke architectures + offline puff pipeline (`grid.cpp`, `sim.py`, `relight.py`, `pack.py`) | Recorded 6-way puffs shipped on `HEAD` (`crates/eng-bevy/src/smoke/`) |
| `docs/references/{neural-clouds,raysynapse,gta6-ground-and-surfaces,asset-qa-and-weathering,characters-and-motion}.md` (253 lines) | External MIT/open references: Kyle McDonald 194-param cloud multi-scattering MLP + sun-disc occlusion glare; RaySynapse (ephemeris/cirrus, EV100 auto-exposure, rain shelter, 6-kernel GPU radix-sort particles, GPU crowd skinning); GTA VI ground (power-sharpened height blending, SPX/PXM parallax, texture-offset contact shadows, horizon-cone specular occlusion); Angelo QA + 4-ch weathering masks; Neko/Handcraft/GNM/`Nobody` eye/skin WGSL | ~25 curated external techniques | None yet integrated into runtime shaders (except partial rain shelter) |

### 1.2 Fetched Remote Branches (`git show`)

| Remote Branch & Files | Scope | Approx. Idea Count | Notes / Status |
|---|---|---:|---|
| `origin/gemini/speed-brainstorm`: `docs/SPEED-IDEAS.md` (early snapshot) + `ROUND1-WILD.md`..`ROUND14.md` + `SWINGS.md` + `UNIFY.md` + `SCRAPS.md` (18 files, ~2,800 lines) | Massive 14-round cross-disciplinary optimization campaign: R1 (54 wild ideas), R2 (15 deep literature dives + patent/HW kills), R4 (7 code smoking guns + 10 1000× breakthroughs), R5 (7 false axioms, multiplicative cheats), R6-Paradigm (Single-Field SDF, ANE, VSM/PVS, NTC, Koopman/POD/FMM/MRI/Gautschi/Wavelets/OT, Cortex hacks), R6-Sea-4ms (5 sea architectures), R7 (Recorded 3-track fluid playback + 6 seam-killers + 10 anti-clone tricks), R8–R9 (16 sea-state/optical photo cues collapsed to 3 primitives), R10 (Breaking 21.6 ms fixed floor, empty shadow map forensics, 1-pass TBDR), R11 (Toroidal `O(1)` wake clipmap, 2 cm LEADR ripples, SGSR/1440p post-glints, contrast-gated rain, 2.5D parallax ship cards, co-moving Hermite FFT), R12 (Apple7 HSR/compression/staging/XNU QoS, `PercepTune` + `L14` JOD/ms MCKP governor, `256²` weather + froxels, 3-tier BAT crowd + 6-DOF RAO, `MTLFXFrameInterpolator` + zero-copy ANE, cinema optics, 10-ship ASTC residency), R13 (`water.wesl` compile-time amputation + vertex-hoist `corners.rs`, BSD SGSR v2 fragment vs compute, prepass surgery, convergent 2×2 quad work-sharing + unsharp faceting, 3-regime smoke + `z_opaque` reverse-cost culling), R14 (Overcast shadow kill + 4th cascade removal + screen-space shadow mask, `corners.rs` Cartesian bug, `8×8` perceptual `V_tile` classifier + `alpha=3.0` rope lock, 100 MB wood weathering + 5 orange fixes, battle landmines & smoke cost reversal) | **~220+ distinct ideas** (many overlapping/refined across rounds; ~35 explicitly killed/narrowed in `SCRAPS.md` & critiques) | Largest prior brainstorm archive; **mandatory deduplication checklist** (Section 4) |
| `origin/gemini/water-rightsize-audit`: `docs/research/water-rightsize-and-look-audit.md` (107 lines) | Job 81/82 M1 Pro audit of `beads` + legacy `splashes/spray` (`9.7–10 ms` overlap!), `skin.wgsl` 1/3-res & lying skip, `lit.wesl` sail-loop/ripple/4-tap discard cuts, `aboard_film` merge into ship shader, `drops.wgsl` refraction/smear cuts | 5 cut items (`~12.5–14 ms` reclaimed) + 4 visual fixes | Partially landed (`cf89729b`, `2cfef0a9`, `39917bf3`, `b054a4f4`); `aboard_film` folding, `lit.wesl` sail/ripple cuts, full old-spray removal still open |
| `origin/docs/atmosphere-clouds-fog-brainstorm`: `collab/messages/2026-12-28-gemini-atmosphere-clouds-fog-brainstorm.md` (150 lines) | Unified Hillaire 2020 LUTs + Nubis 4×4 temporal clouds (9 M1 tricks) + `160×90×64` Wronski froxels + amortized sky cubemap + cloud shadow map | ~18 atmosphere/fog ideas | Critiqued in `SKY-PLAN.md:263-272` (plain-M1 assumptions outdated; 4×4 screen clouds rejected for rolling ropes; cloud shadows & froxel box adopted) |
| `origin/docs/review-light-and-fog-box`: `collab/messages/2026-12-29-gemini-review-light-and-fog-box.md` (34 lines) | Code review of `a664a93` froxel fog box: exposure-ratio history bug, `NEW=0.08` flash/door trails, far-plane backward reprojection clamp, hidden-behind-wall wasted `box_fill` slices & single-pixel rope depth hijack, `beams.wesl` consolidation | 7 concrete code catches | Exposure & flash fixed (`5fbd7873`); **hidden-behind-wall skip, conservative depth, door trails, and `beams.wesl` fold-in STILL OPEN** |
| `origin/docs/outdoor-lighting-review`: `collab/messages/2026-12-28-gemini-outdoor-lighting-review-and-questions.md` (44 lines) | 7 cheap raster outdoor lighting additions: sea-bounce hemisphere, 2D cloud-shadow gobos, backlit sail shadow-through-cloth, contact shadows, analytic water lantern pillars, 6-way smoke, unified `SkyState` | 7 lighting items | Cloud shadows, sea-bounce glitter, sail shadows, lantern pillars, 6-way smoke built; contact shadows tried & dropped; smooth `SkyState` transitions open |
| `origin/docs/propose-intertidal-water-wins`: `collab/messages/2026-12-28-antigravity-intertidal-water-quick-wins.md` (31 lines) | 4 MIT WGSL water tweaks from `jeantimex/Intertidal`: Worley cellular foam web, velocity-aligned sub-px spray streaks, foam `dpdx`/`dpdy` thickness normal tilt, capillary dispersion $\omega = \sqrt{gk + (\sigma/\rho)k^3}$ | 4 micro-tweaks | Explicitly rejected in `LATER.md:82` (lace/streaks/tilted foam already exist, surface tension invisible); only 2 other Intertidal ideas kept in `LATER.md:82` (darker foam hollows, open-sea sparkle cap) |
| `origin/docs/volumetric-indirect-dust-proposal`: message + `TASK-L5-L18-volumetric-indirect-dust.md` (71 lines) | Interior sun bounce, aperture sunbeams, suspended dust motes, cross-ref to unmerged PRs `#61` (`eng-irradiance`), `#55` (`eng-optics`), `#109` (`props-interior`) | 4 lighting/dust features | Superseded by `LIGHT-PLAN.md` + `eng-light` + `cinema/beams.rs` + `8987efab` room dust |
| `origin/collab/gemini-face-and-perf-catches`: `collab/messages/2026-12-25-gemini-face-and-perf-catches.md` (110 lines) | Early M2 audit: Penner skin SSS + 3-layer beard cards + `AlphaToCoverage` mip bug + 6 perf catches (`surface.wesl` 192 hashes, `water.wesl` 80-wave/discard/MV, `look.rs` SSAO/SMAA/IBL, `eng-ocean` double sampling & `1e-9` Newton, `eng-physics` 5 per-step heap allocs & 80-pass solver, planar mirror vs Hi-Z SSR) | 11 catches | Early baseline (`ab3a033`); Catch 1 partially fixed (`128³` noise tex), Catch 2 partially fixed (mesh+`once`), **Catches 4, 5, 6 still largely open!** |
| `origin/night/{speed,liquid,smoke,splash}` + `origin/mac/speed-results` | Implementation branches & 97 real M1 Pro benchmark jobs (`docs/mac-speed-hour/notes.txt`) | ~97 timed Mac runs | `night/speed`, `night/smoke`, `night/splash` are **100% merged** into `HEAD`. Only 4 commits on `night/liquid` (`1c929100`, `69f8fcc0`, `59fc1b5e`, `516b6b66`) remain unmerged |

---

## 2. Already-Implemented Speedups (DO NOT Re-Propose!)

Every item below is **already built and active on `HEAD` (`543499b7`)** unless marked `[built, off by default]`. Domain generators must NOT propose these as new work (they may only build *further* on them if tagged `[PRIOR-EVOLVED]`).

### 2.1 Ocean & Water
1. **Mesh Sea Replacing Raymarching (`water/corners.rs`, `water/view_grid.rs`, `water/kept.rs`, `water/once.rs`):** Replaced per-pixel raytracing (`141–167 ms` storm battle) with a radial view-dependent corner mesh + `once` ("each pixel colored once from depth") + `kept` wave tile cache. Cut storm sea from `~120 ms` to **`3.6–5.3 ms`**; 8× spyglass speedup (`304 → 38 ms`, fixed GPU hangs in Jobs 19–23).
2. **Shore-Free Shader Specialization (`water/mod.rs`):** Separate open-sea shader path compiled without shore math (`-1.8 to -1.9 ms` in breeze/target_storm).
3. **Deep Water at Shore Colored Once + Depth-Pass Beach Early Vertex Kill + Distance-to-Shallow Prepass (`03e17e1f`, `35d00f16`, Job 64):** Eliminated coarse shore fallback for deep pixels, killed beach depth-pass triangles at corners (`-0.3 to -0.8 ms`), pre-marked shallow-water proximity in floor map.
4. **Sea Triangles in Strips of 8 (`SPEED-IDEAS.md` Job 59):** Reordered radial sea index buffer into strips of 8 instead of 600+ rings to improve post-transform vertex cache reuse (`2.0 → 1.1` shading/vert; **`-1.1 ms` frame / `-0.8 ms` GPU**).
5. **Single Wave Sum per Corner Near Far Ships (`8c697dc5`, Job 15):** Fixed 6× wave re-evaluation per corner near far ships (**`30.8 → 26.4 ms` frame**, depth pass `8.1 → 5.3 ms`).
6. **Relaxed Sea Point Error Beyond 54 m (`view_grid.rs`, `2cfef0a9`):** Increased wide-view error tolerance beyond 54 m from `0.65 px` to `0.95 px` (spyglass kept tight).
7. **Loose Water (`ONE-WATER.md`, `eng-ocean/src/pieces/`, `eng-bevy/src/water/beads/`):** CPU 2L FLIP pieces + GPU beads (narrow-band hiding of occluded beads, active-tile-only smoothing/coloring `2c12464a`, lying water drawn as smooth `level.wgsl` mesh, `even` skipped on level water `2cfef0a9`, froth simplified `2cfef0a9`, quarter-work rail mist `cf89729b`, runs in background sim thread `57c736d9`). *Built-but-off switch:* beads at 1/3 resolution (`Spares::coarse`, measured `-0.3 ms` frame / `-1.9 to -2.9 ms` card in Jobs 81 & `round25/AUDIT.md`).

### 2.2 Geometry, Materials & Meshes
8. **Post-Transform Vertex Cache Reordering (`crates/eng-bevy/src/reuse.rs`, Job 59):** Reorders loaded model triangles at load time (sailor face ACMR dropped `4.2 → 1.3`; **`-1.8 ms` frame / `-1.2 ms` GPU** on 4 ships).
9. **Processor-Side Draw Grouping / `NoIndirectDrawing` (`crates/eng-bevy/src/draws.rs`, `2cfef0a9`, Job 87):** Default `Grouping::ByProcessor` inserts `NoIndirectDrawing` on `Camera3d`, avoiding Bevy's per-(material, buffer, pass, cascade) GPU indirect-prep explosion on multi-material ships (cut large-ship render-thread prepare `24–41 → 12 ms` locally; contributed to 35.3 → 30.4 ms on Mac).
10. **3D Noise Texture (`crates/eng-bevy/src/surface/noise.rs`):** Replaced raw procedural 3D hash loops in `surface.wesl` with `128³` precomputed 3D noise textures (`block`/`rough`, 2.1 MB each). *(Note: still costs `0.83–0.90 ms` due to 5–20 taps of `128³` — see Section 3.5 for rescue!)*
11. **Spatial Binning of Wet Places (`crates/eng-bevy/src/surface/soaked.rs`, Jobs 49–50):** Binned up to 32 wet splash marks into `16×4×16` ship cells instead of testing all 32 per pixel (`-0.6 to -0.8 ms`).

### 2.3 People, Crowds & Animation
12. **Coarser Far Men LODs + 1.4× Earlier LOD Switch (`models.rs`, Job 16 & `5ed7bf31` / Job 87):** Cut 400-man cost from `~4.6 ms` to `1.3–1.9 ms` (`26.8 → 24.1 ms` in Job 16); 1.4× earlier coarse LOD saved another **`-3.0 ms` frame / `-2.3 ms` card** on 3,200 men.
13. **Standing-Still Character Physics Sleep (`crates/eng-physics/src/rest.rs`):** Stationary sailors sleep in `World::step`, cutting 3,200-man sim step from **`105 ms → 9.8–21 ms`** (10% walking) and 400-man `11.6 → 4.5 ms`.
14. **Frustum & Behind-Planks Visibility Resting + Joint/Mesh Put-Aside (`walls.rs`, `character/aside.rs`, `models.rs`, `scene.rs`, `a68a5cae`, Jobs 79 & 87):** Precomputes ray-cast hull visibility per 0.5 m deck spot asynchronously across half CPU cores; hidden men (outside frustum, behind planks, or `< 8` px / `< 40` px/m shadow below deck on other ships) freeze poses, put meshes aside, and detach 60-bone hierarchies (`88 → 62 → 35.3 → 30.4 ms` on 3,200 men!).
15. **Per-Mesh Used-Bone Compaction (`crates/eng-bevy/src/skins.rs`, `62aeddf2`, Job 83):** Strips unused bones per character sub-mesh at load (`1,080 → 134` bone matrices/man; halved `extract_skins` & `prepare_skins`; **`-3.5 ms` frame** on 3,200 men, `-0.4 ms` on 400 men).
16. **Half/Quarter-Rate Animation for Small Men (`character/moves.rs`, `4368054b`, Job 70):** Men `< 1/20` screen height animate at 30 Hz, `< 1/50` at 15 Hz (still ride ship transform at 60 Hz; `-0.4 ms` main thread on 400 men).
17. **Lamp-Reach Crew Wakeup Fix (`76dd73ee`):** Fixed the `scene.rs` bug where a single `PointLight` woke *all* unseen men; now a lamp wakes only men inside its light radius.

### 2.4 Lighting, Shadows, Atmosphere & Smoke
18. **Single Sky (`one_sky(true)` disabling `WgpuFeatures::TEXTURE_BINDING_ARRAY`, `crates/eng-bevy/src/lib.rs:68-75`, Job 11):** Disabled Bevy's multi-environment binding-array lookup (`27.4 → 24.4 ms`, **`-3.0 ms` GPU**).
19. **Overcast Without Shadow Maps (`cinema/mod.rs`, `cinema/roofs.rs`, Job 17):** Uses roof map / no directional shadow maps under overcast sky (**`-5.0 ms`** on 4 ships, `-2.6 ms` on 2 ships, `-1.7 ms` breeze, `-1.6 ms` calm).
20. **Custom Shader Replacements (`cinema/replaced.rs`, race-condition fixed in `bf896ada`):** Swaps 7 Bevy embedded shaders:
    - `corners.wesl` / `corners_smooth.wesl`: **SSAO skips sea and sky** + 1-direction corner shading instead of 3 (`-0.5 ms`, `e0510bbd`).
    - `haze.wesl`: hoists single `horizon()` lookup, skips pixels with `< 0.02%` haze.
    - `smooth.wesl`: water-aware temporal forgetting (`alpha > 1.5`).
    - `glow.wesl`: reduced bloom reads.
    - `indoors/volume.wesl` & `mirrors.wesl` (`eng-light`): per-room share-based light grids + dimmed reflections (~0.85–1.25 ms M1 Pro, leaves half CPU cores to frame `1a986248`).
    - `shadows.wesl`: integrates scrolling 2D cloud-shadow map directly into `fetch_directional_shadow`.
21. **Optional GPU Lamp Clustering Disable (`sort_lamps(false)` in `lib.rs:79-85`):** Hook exists to set `GlobalClusterSettings.gpu_clustering = None` when scenes have no lamps.
22. **Recorded 6-Way Smoke Puffs + Custom Flash Uniforms (`crates/eng-bevy/src/smoke/`):** Replaced live air-box simulation with recorded 6-way puffs + distance thinning + `smoke/flashes.wesl` uniform list (bypassing Bevy `PointLight`s); cut from `4.08 ms → 1.53 ms` (Job 93).
23. **Cheaper Rain (`cinema/rain.rs`, Job 13):** Replaced full-screen 45-depth-compare drizzle (`3.7 ms`) with `rain_folds` + rain drops, cutting `~2 ms` in overcast and `0 ms` when dry.
24. **Froxel Fog Box (`128×64×64`, `cinema/fog.rs`, `box_fill.wesl`, `box_gather.wesl`, `a664a93b` + `5fbd7873`):** Built & wired to `through_air.wesl` (haze, spray, water films, smoke), with exposure-ratio history correction and un-smoothed gun/lightning flashes.

### 2.5 Frame Resolution, Post-Processing & Simulation Threading
25. **44% Drawn Pixel Share + Temporal Enlarger (`cinema/join.rs`, `DrawnShare = 2/3` → `1707×960`):** Default internal rendering at 44% pixels (2/3 width & height) temporally enlarged to 2560×1440 (`~15–20 ms` win vs native 1440p).
26. **Full-Screen Pixel Cap (`cinema/most_dots.rs`, `5ed7bf31`):** Caps rendered display target on 3456×2168 Retina full screen to at most 2560×1440 dots (`MostDots::WINDOW`), letting macOS display controller stretch for free (`25.4 → ~17.8 ms`).
27. **Asynchronous Simulation Thread (`crates/eng-bevy/src/ahead.rs`, Job 2b):** Runs `eng-sim` up to 6 steps ahead on a worker thread beside rendering (cut 4-ship main thread `22.7 → 10.2 ms`).

### 2.6 Tried, Measured, and REVERTED / Dropped (Do NOT Blindly Re-Propose Without Fixing the Root Cause!)

| Tried Idea | Measured M1 Pro Result | Why Dropped / Reverted |
|---|---|---|
| **Naive Fused `OneLastStep` (`cinema/last.rs`, Jobs 17, 18, 45)** | `-0.4 to -1.2 ms` GPU, but **`+0.5 to +1.4 ms` SLOWER frames** | `round17/1-end-of-picture.md:14` exposed the root cause: `last.wesl:65-73` ran `tone_mapping()` **3×/px** (`18 pow()`, `3` 3D LUTs) AND wrote straight to swapchain holding the drawable. Not proof that post-fusion is bad — proof that 3× tonemapping + naive swapchain sync was bad! |
| **Cheaper `join.wesl` (`51041295` Revert: "5 to 9 reads a pixel fewer", Job 15)** | `5.2 ms` before and after (no gain) | Register spill (`codes[9]` in `veil_before`) and 3-MRT / `12 exp()` dominated over removing 5–9 reads alone. |
| **Drop sea `discard` alone (`SPEED-IDEAS.md:162`)** | `+0.16 ms` (no gain) | Tested while `frag_depth` / prepass / other factors were still active; cannot unlock Apple7 HSR unless `frag_depth` AND `AlphaMode::Mask`/`discard` are BOTH absent on opaque open sea. |
| **Drop wave sums for spare sea corners (`SPEED-IDEAS.md` Job 59)** | `+0.5 ms` slower | Branch divergence in vertex shader hurt more than saved ALU. |
| **Dropping shadow-map geometry (`LessInShadows`, Job 2b/3)** | `-0.1 ms` even with empty maps! | Maps still allocated/cleared (`50 MB`), 3–4 Metal passes still opened, and **55–65% of shadow cost (`2.9 ms`) was *reading* shadows in `main`** + Metal hazard barrier! |
| **25% internal pixel share (`SPEED-IDEAS.md` Job 2b/39)** | `-2 to -3 ms` (4 ships `26 → 22.5 ms`) | Rejected because thin ropes stepped/aliased (later traced partially to far rain eating rope edges, `SPEED-IDEAS.md:831`). |
| **Half-height Bloom (`--mac-test x`, Job 87)** | `-0.9 ms` card, `0.0 ms` frame | Frame was main-thread / present bound in that test; left off. |
| **Bevy `ContactShadows` on deck (`LIGHT-PLAN.md:74`)** | Hardly visible difference vs CSM+SSAO | Dropped for default deck; still untested as a replacement for the **4th close-up face shadow cascade** (which saves 16 MB VRAM + 1 pass!). |
| **Live Volumetric Dome Clouds (`SKY-PLAN.md:219`)** | Lost 2 blind comparisons vs photographed skies (noon 65%, evening 65%; hard lumpy edges) | Stopped live dome marching; painter moved offline to `tools/sky-cooker/src/painted.rs` (won morning 88% and night 85%/78%!). |

---

## 3. Shelved / Criticized / Partially-Working Ideas Worth Re-Examining

Each entry below gives **(a) Original proposal**, **(b) Exact pushback recorded**, **(c) Where we AGREE with the pushback**, and **(d) Concrete RESCUE hypotheses / tweaks** ready for domain generators (`[RESCUED]` / `[PRIOR-EVOLVED]`).

---

### R1. ONE-WATER 2L Pieces + GPU Beads & Force-Group ("Water-Bone") Dynamics
- **(a) Original Proposal:** `docs/specs/ONE-WATER.md`, `docs/research/deep-water/DESIGN.md`, `docs/research/round24/1-answer.md` & `4-rescue-notes-for-claude.md` §9. Unify all loose water as CPU 2L (or 4L) FLIP pieces (`eng-ocean/src/pieces/`) driving up to 75k–150k GPU passive beads (`water/beads/`), with `@saaf1`'s wildcard extension: 100–2,000 affine force globs ("water-bones") skinning 50k–100k molecules with shear-triggered breakaway.
- **(b) Exact Pushback Recorded:**
  - `@saaf1` & `ONE-WATER.md:11-16`: Water clumps into sliding white puddles, leaves a straight dry edge beside the hatch coaming, teleports onto deck without crossing the rail, never spreads thin (< 1 cm) leaving wet wood; falling water looks like gray smoke / soap bubbles / larger clumps (`night/liquid` `516b6b66`).
  - `round25/AUDIT.md` & `ADDENDUM-glob-teleport-bugs.md`: Exact code bugs — `loose.rs:326` spawns pieces inside the rail; `move.wgsl` widens falling `room = 0.36 m` dropping `joins <= 0.35` (`out.radii = 0`, erasing airborne water!) and leashes detached spray to `FARTHEST = 0.45 m` with `age > 10` lock; `level.rs` converts crashing water to a 20 cm jelly ridge at `LIES = 0.2` and wraps single drops in 60×60 cm `shores()` smudges; `skin.wgsl` `even` burns `1.8–2.6 ms` smoothing already-smooth lying water; old `splashes`/`spray` ran alongside costing `9.7 ms` in Job 82 (partially cut in `cf89729b`).
  - `ONE-WATER.md:13,19,45`: A 2L ball (16 cm diameter) mathematically cannot represent a 5 mm spreading deck film; pure force-globs can't lie level as a puddle or pass a 15 cm scupper.
- **(c) Where We AGREE:** Agreed that 2L discrete balls cannot resolve a 5 mm receding deck apron, that 20 cm solid cells over-fatten thin hatch rims causing dry strips, and that `even` smoothing on already-flat lying water is pure GPU waste. Also agreed that pure unconstrained force-globs fail flat-deck settling without a surface pressure constraint.
- **(d) Concrete RESCUE Hypotheses:**
  1. **True Thin-Deck + Airborne Split With Single-Shader Fusion (`ONE-WATER.md:19` + `round23/3-tricks.md` Trick 1):** Run `eng_ocean::basin` 2D SWE on a **10 cm sub-grid** (with exact sub-cell wall openness bytes for thin hatch rims/scuppers, killing the 20 cm dry strip!) strictly for lying deck water (`~0.2–0.4 ms` CPU, smooth 2 mm receding thin aprons!), and reserve 2L/4L CPU pieces + **unleashed GPU ballistic spray ring buffer (16k–24k drops, zero `FARTHEST` leash, `round25/ADDENDUM`)** strictly for airborne arcs/falls/holds, with exact integer-mL handover and **one** shared depth/thickness buffer so the sea shader colors both seamlessly.
  2. **1/3-Res `skin.wgsl` + Skip-Lying-Water + `lit.wesl` Sail-Loop/Ripple Diet (`water-rightsize-and-look-audit.md`):** Enable `Spares::coarse` (1/3-res skin, measured `-1.9 to -2.9 ms` card in Job 81), skip `even` where `lies > 0.9` (`-1.5 ms`), drop `lit.wesl`'s per-pixel `MOST_FLATS` sail ray-intersection loop on frothy deck water, and fold `aboard_film.wesl` (`0.6 ms`) into `surface.wesl`'s 2-lookup 3D `Tank::wet()` texture (`net -2.5 to -4 ms` GPU while fixing dry bulwarks & cellophane murk!).
  3. **Atomic-Free Gather-FLIP / Macro-Slaved GPU Fluid (`round24/4-rescue-notes-for-claude.md` §1) OR 16-Node NEON CK-PB-MPM (§3):** Job 48 proved GPU simulation was only slow due to **21.6M contended global integer atomics** (`6.75 ms` vs `0.51 ms` for 393k cells!). Replacing scatter atomics with cell-sorted gather or threadgroup reduction cuts 60k-particle GPU fluid to `~1.0–1.5 ms`, while slaving macro-cell momentum to a 500-cell CPU deck solver preserves `ADR-010` determinism.
  4. **Force-Group ("Water-Bone") Skinning Strictly for Airborne Plumes & Open-Sea Breakers:** Keep `@saaf1`'s affine force globs (`~200–500` globs on CPU, `<0.15 ms`) for open-sea breaking crests, bow plumes, and cannonball columns (where no fixed 25 cm ship grid exists!) while using the 10 cm SWE/FLIP grid on confined decks.

---

### R2. Planar Ocean Mirror (`water/mirror.rs`) vs Hi-Z SSR / Dual-Source Reflections / Proxy-Only Mirror
- **(a) Original Proposal:** `collab/gemini-face-and-perf-catches.md` Catch 6 (`L3` half-res Hi-Z SSR vs planar mirror); `water-rendering-tricks.md` §1.5 (half-res reflections + Wronski gloss-weighted bilateral upsample + AMD/Stachowiak dual-source temporal reprojection); `SPEED-IDEAS.md` Idea 9 & audit table (redraw mirror every 2nd frame, skip in storms, `300`-tri proxy).
- **(b) Exact Pushback Recorded:** `SPEED-IDEAS.md:34,269,280`: Mirror cost was measured at `~0.4–0.9 ms` in breeze/deck views ("near the noise" in Bucket 4, partly hidden because `gputime.rs` leaked it into Bucket 4 until 2026-12-28!). However, `ROUND10`/`ROUND11`/`ROUND13` code audits found `water/mirror.rs:382` draws **80 unculled draws / 145,208 triangles** for 4 ships (running EVEN when `without_sea` is on!), calls `create_bind_group` per frame, and costs `1.40–2.42 ms` in 4-ship / raft-open-sea tests (`5/part-2`, `3/part-2`), PLUS `water.wesl:1875-1884` pays a **5-tap blur** costing up to `2.84 ms` in storm (`6/part-3`)! Meanwhile `gleam.wesl` (wet-deck SSR) costs **`1.05–1.86 ms`** (`round19/1-what-a-ship-costs.md`) using `WAYS=3` × `13–28` depth steps = `45–102` depth fetches/px and STILL cannot reflect off-screen sails (`SPEED-IDEAS.md` Round 14)!
- **(c) Where We AGREE:** Pure screen-space reflections (SSR) alone fail on tall masts/sails outside the top of the screen and on near-hull underside reflections in calm harbor water, so deleting the planar mirror in calm/breeze hurts lookdev.
- **(d) Concrete RESCUE Hypotheses:**
  1. **Storm-Roughness Mirror Cutoff + Frustum/Distance-Culled 300-Tri Silhouette Proxy + 30 Hz Reprojection:** Above Beaufort 6 (when wave slope variance dissolves coherent ship silhouettes into blurred dark streaks), smoothly fade planar mirror off (`0 ms` in storms!). In calm–moderate seas, render only **LOD2/3 hull+sail silhouette proxies** (zero crew, zero ropes, zero surface noise, zero shadows — `80 draws → 4–10 instanced draws`) into `water/mirror.rs` at 30 Hz, and in `water.wesl` split the 5-tap mirror blur across **2×2 quads (`1 tap/lane` via `quadBroadcast`)** (`ROUND13` #4).
  2. **Replace `gleam.wesl` 3-Ray Full-Res Wet-Deck SSR (`1.05–1.86 ms`) With 1-Ray Stochastic Temporal SSR + Analytic Sail-Quad List:** Cut `WAYS 3 → 1` using `join`'s TAAU to converge (`-1.0 ms`), discard dry/sky pixels via stencil/in-place alpha blend (killing the `26.2 MB` HDR full-screen copy!), and use `SPEED-IDEAS.md` Round 14's **10-rectangle flat sail list** (`cinema/flats.rs`, already partially wired!) so wet decks mirror overhead sails that SSR never sees!

---

### R3. Froxel Fog Box (`128×64×64` `box_fill.wesl` / `box_gather.wesl`) & Unifying `beams.wesl` / `haze.wesl` / Mist
- **(a) Original Proposal:** `SKY-PLAN.md` §4 & `docs/atmosphere-clouds-fog-brainstorm`: One `128×64×64` frustum-aligned froxel volume (`a664a93b`) unifying fog banks, sunbeams, god rays, lantern glow, and indoor shafts so every opaque, water, sail, spray, and smoke shader reads air in 1 trilinear tap, retiring `beams.wesl`, `mist`, `low_clouds`, and far-rain grey.
- **(b) Exact Pushback Recorded:**
  - `SKY-PLAN.md:103-106,213,229-240` & `docs/review-light-and-fog-box`:
    - `beams.wesl` (16-step half-res sunbeam marcher, 6.55M shadow reads/frame) and `haze.wesl` mist/low_clouds (152 3D hashes/px, `0.54–1.36 ms`) are **still running beside the froxel box** (double-paying!).
    - Each froxel cell is `~13` screen pixels wide and thicker than a plank at 10 m, so sharp indoor grating/window sunbeams go soft.
    - `box_fill.wesl` runs `fog_at`, `irradiance_volume_light`, `cloud_shade`, CSM shadows, and 4 lamp cubemap shadows on **every slice strictly behind opaque walls/hulls** (`max_solid_in_cell <= start`)!
    - Temporal blend `NEW = 0.08` trails moving doors, swinging lanterns, and rolling masts for ~0.2 s.
    - Sampling a single jittered depth pixel in `box_fill` lets thin ropes hijack whole 10×12-px fog cells.
    - Uses `view_transmission_texture` slot, blocking `specular_transmission` glass materials in foggy scenes.
- **(c) Where We AGREE:** Agreed that a single uniform `0.1 m–2 km` 64-slice grid blurs 5 cm cabin grating shafts and wastes massive compute shading slices behind solid hulls/walls.
- **(d) Concrete RESCUE Hypotheses:**
  1. **Conservative Hi-Z Max-Depth Froxel Early-Out + Indirect Active-Slice Dispatch:** Compute a tiny `128×64` conservative max-depth (furthest solid depth per froxel column, immune to 1-px rope hijacking!) during depth downsample; in `box_fill.wesl`, **immediately `return` for any slice `start > max_solid_depth`** (or terminate `box_gather` front-to-back march at `max_solid_depth`), eliminating 40–70% of hidden-behind-hull/wall froxel compute on decks and indoors!
  2. **Velocity-Weighted / Variance-Clamped Temporal Blend + Dual-Zone Z Distribution:** Replace fixed `NEW = 0.08` with neighborhood AABB clamping + dynamic `NEW` boost when `irradiance_volume` or door-aperture dirty bits flip (curing 0.2 s door/lamp trails!). Retire `haze.wesl` 4-layer `through_mist` (`152` hashes) into the froxel box AND bake static `low_clouds` into a `512×64` load-time horizon strip (`-0.5 to -1.2 ms`). Keep high-freq grating beams only via a tight 4-step analytical shadow-mask modulation inside rooms (replacing 16-step `beams.wesl`).

---

### R4. Volumetric Dome Clouds & `Neural Clouds` (194-Parameter Multiple-Scattering MLP)
- **(a) Original Proposal:** `SKY-PLAN.md` Step 4 (Ghost of Tsushima 1024² directional dome amortized over 60 frames, storing 3 light shares instead of colors) + `docs/references/neural-clouds.md` (12→8→8→2 ReLU MLP = 194 floats = 10 `mat4`s replacing Wrenninge heuristics) + `docs/references/raysynapse.md` (high-altitude 2D cirrus/altocumulus ice-cloud sheets & solar halo).
- **(b) Exact Pushback Recorded:**
  - `SKY-PLAN.md:219`: Live volumetric dome painter was built and **lost 2 blind comparisons against photographed HDRI skies** (photos won noon 65%, evening 65%; rain 55% tie; painted won morning 75% & later won morning 88% and night 85%/78% offline). Diagnosed visual flaw: **hard, lumpy edges and flat grey undersides** (insufficient multiple scattering). Live runtime cloud marching was **STOPPED** in favor of offline-cooked `sky-cooker` skies blended across 12 baked sun elevations.
  - `docs/references/neural-clouds.md:24-30`: Kyle McDonald's MIT weights rely on 6 pre-baked static 3D grid features (`sunBlur.rg`, `sdf_proximity`, coarse 3D gradient/thickness) that do not directly exist for dynamically morphing wind-driven clouds.
- **(c) Where We AGREE:** Agreed that screen-space 4×4 temporal clouds smear ship rigging on a rolling deck, and that 1-bounce / simple Beer-Powder clouds lose blind tests against real HDRI photos at noon/evening.
- **(d) Concrete RESCUE Hypotheses:**
  1. **Offline-Trained 194-Param Pure-ALU Multi-Scattering MLP for Dynamic Procedural Features (`SKY-PLAN.md:219` + `neural-clouds.md`):** Train our own 194-float (`10 mat4`) `f16` MLP offline in PyTorch against Monte Carlo path-traced outputs of `tools/sky-cooker/src/painted.rs` using **live cheap procedural inputs** (2-scale sun optical depth, coarse density finite-diff slope, height, phase angle, sun elevation) — outputting `(sun_share, sky_sea_share)`. Directly fixes the "flat grey undersides" blind-test failure for `~0.1 ms` extra inside an amortized dome (or makes `sky-cooker` offline bakes photo-grade!).
  2. **Hybrid Baked-Core + Live High-Altitude Ice-Cloud Layer & Sun-Disc Occlusion Glare (`raysynapse.md` + `neural-clouds.md:19`):** Keep the near-zero-cost 12-elevation baked cloud dome (`SKY-PLAN.md:221-227`) as the base cumulus deck, overlay a **`0.05 ms` analytic 2D cirrus/altocumulus ice-cloud & solar halo layer** drifting independently at upper-troposphere wind speed (breaking the "clouds rotate with sun / static shape" tell!), and sample a tiny sun-centered mip (`finish.glsl` trick) to dim solar glare smoothly whenever a cloud edge passes over the sun disc!

---

### R5. Surface 3D Noise (`128³` `surface/noise.rs`, `surface.wesl` 5–20 Taps) vs `64³` RGBA8 / Lazy Baked Surface / `FastAtlas`
- **(a) Original Proposal:** `SPEED-IDEAS.md` Idea 3 & Round 2 (`64³` RGBA8 packed 4-scale texture, baking broad weathering); `round19/1-what-a-ship-costs.md` #5 (`64³` RGBA8 + `dpdx`/`dpdy` sail `folds()`, cutting 12 `block` taps → 3); `ROUND14.md` #4 (`1024²` BC7 2D fBm/drip/chip atlas + `192×48×48` 1.69 MB ship macro volume + skip on `flat_rope > 0.5`); `ROUND5-UNBOUNDED.md` Breakthrough E (lazy-bake static `surface.wesl` terms once into a paged texture cache).
- **(b) Exact Pushback Recorded:**
  - `SPEED-IDEAS.md`: `128³` 3D noise texture was already built (`surface/noise.rs`), dropping surface noise from `8–11 ms` to **`0.83–0.90 ms`** (`round19/1-what-a-ship-costs.md`, Jobs 15 & 26) — `1.2–2.4 ms` in 4-ship/quiet scenes. `SPEED-IDEAS.md:221` cautioned that lazy baking requires VRAM for every visible surface. `SPEED-IDEAS.md:88` warned a `64³` tile repeats every 12.8 m on a long hull.
- **(c) Where We AGREE:** Full dynamic `FastAtlas` UV-repacking (`1.5 ms` overhead!) costs *more* than the `0.83–0.90 ms` it tries to save on our current scenes — DO NOT build `FastAtlas` just to replace `0.9 ms` of noise!
- **(d) Concrete RESCUE Hypotheses:**
  1. **Zero-Architecture-Churn `64³` 4-Channel Packed `RGBA8` (`1 MB` vs `2×2.1 MB`) + Analytical `folds()` + Rope/Weather Compile-Time Pruning (`round19` #5 + `ROUND14` #4):** Shrink `block`/`rough` from two `128³` textures (`4.2 MB`, thrashing L1/L2 texture cache across 5–20 trilinear 3D fetches!) into **one `64³` `RGBA8` (`1 MB`, 4 octaves/scales in R/G/B/A)** rotated by a prime 3×3 matrix across octaves (kills 12.8 m tiling!). Replace 4-tap × 3-noise = **12 3D taps** in sail `folds()` (`surface.wesl:423-428`) with a single baked `512²` normal map or `dpdx`/`dpdy` (`3 taps → 1 tap`). Early-out all weathering noise on `flat_rope > 0.5` and compile-out wet/puddle/rain-ring noise in dry looks! Target: cut `0.83–1.3 ms → ~0.2–0.3 ms` + save `3.2 MB` VRAM.
  2. **4-Channel Offline Weathering Mask (`docs/references/asset-qa-and-weathering.md`) + Power-Sharpened Height Blend (`gta6-ground-and-surfaces.md`):** Bake static crevice/edge/ground/runoff masks once per ship class (`512²–1024²` BC7/ASTC 6×6, `~0.5–1.3 MB`) instead of computing them dynamically per pixel, cutting `surface.wesl` ALU while dramatically upgrading weathering realism.

---

### R6. Crowd Scaling (400 → 3,200 Men): Bone-Palette VAT / EA Pose-History BAT, 2D Continuum Crowds, Capsule Shadows, Ship-Local Static Physics (`a_eff`), & Off-Sync Sim
- **(a) Original Proposal:** `SWINGS.md` #6/#7, `ROUND12` #4, `ROUND14` #4, `SPEED-IDEAS.md` ("Three depths for crew"), `LATER.md:83` (`@saaf1`'s off-sync crew sim idea for 3,200 men).
- **(b) Exact Pushback Recorded:**
  - `SPEED-IDEAS.md` Job 16: After adding coarser far men LODs, **400 men cost only `1.3 ms` frame / `1.9 ms` card**, so VAT was explicitly deprioritized (*"worth 1.3 ms at most for now, not next. They come back when the card gets below 11 ms, or with thousands of men"*).
  - **HOWEVER, with 3,200 men (four 57 m ships, 800 men each — Jobs 53, 66, 72, 79, 83, 87, 94):** Even *after* `rest.rs`, `walls.rs`, `skins.rs`, `aside.rs`, and 1.4× coarser LODs, **Job 94 measured `23.9 ms` median / `92.8 ms` p99 / `116 ms` worst (28.9 fps)** with **simulation thread stalling `+37 to +65 ms`** and Job 87 measured **`30.4 ms` frame / `27.0 ms` main thread / `23.2 ms` card**! Main thread is STILL bottlenecked by joints (`15.9 ms` poses + `10.6 ms` transform propagation) and `extract_skins` (`11 ms` single-core stop-the-world)! And `world.rs` steps all awake `CharacterVirtual`s serially on 1 core (`~0.035 ms` each: half wall-sliding, quarter floor-finding).
  - `SPEED-IDEAS.md:64`: Any crowd simplification in `eng-sim` MUST NOT depend on camera direction (`ADR-010`).
- **(c) Where We AGREE:** Agreed that for 100–400 men, VAT is low priority relative to sea/post/shadows, and that sim tiers must depend strictly on player distance / interaction radius (never camera look).
- **(d) Concrete RESCUE Hypotheses (Huge ≥ 2×–10× Scale Unlock for 3,200+ Men!):**
  1. **Single-Draw Bone-Palette / Pose-History VAT for Men `> 12–15 m` (`SPEED-IDEAS.md:327` left out only because ">1 hour"):** Eliminates BOTH the 60-bone CPU hierarchy propagation (`10.6–45 ms` at 3,200 men!) AND single-core `extract_skins` (`11 ms`!) AND GPU skinning + multi-draw overhead for 90%+ of visible crew — dropping 3,200-man main thread from `27 ms → < 8 ms`! Pair with 32-bit per-instance DNA seed (height, build, coat/hat dye LUT) so 3,200 men look diverse in 1 draw call.
  2. **Deterministic Staggered / Multi-Core 2D Deck-Local Continuum Crew (`LATER.md:83` + `SWINGS` #7 + `ROUND12` #4):** Inside `eng-physics`/`eng-sim`, keep full Jolt `CharacterVirtual` ONLY within `~15 m` of any player, active projectile, or deck breach (camera-independent, `ADR-010`-safe!). Step remaining awake crew in **ship-local 2D deck coordinates** (carrying them rigidly with the deck transform, zero Jolt wall-slide/floor-raycasts, partitioned deterministically per ship across P-cores, or updated round-robin every 2–4 ticks with fixed-order deterministic reduction). Breaks the `Job 94` `+37–65 ms` simulation stall permanently!
  3. **Ship-Local Static Physics Frame (`a_eff`) for Deck Crates & Props (`ROUND4` #8):** Fixes why `world.rs` currently requires `VELOCITY_STEPS = 20` (2× Jolt default), `manifold_reduction = false` on all compounds, and `keep_passengers_awake()`!

---

### R7. MetalFX Temporal Scaling (`MTLFXTemporalScaler`) & Frame Interpolation (`MTLFXFrameInterpolator`) vs Custom `join.wesl` / Open SGSR v2
- **(a) Original Proposal:** `SPEED-IDEAS.md` Ideas 1 & 10; `ROUND11` Q2 (`objc2-metal-fx 0.3.2` already matches pinned `wgpu-hal 30.0.2` + `objc2-metal 0.3.2` in `Cargo.lock`!); `ROUND12` #5 (Mode C HUD-free `MTLFXFrameInterpolator` with `fg_inflight_drawables <= 1`); `ROUND13` #2 (open BSD-3-Clause 2-pass Fragment SGSR v2 + split-path sky/water bypass).
- **(b) Exact Pushback Recorded:**
  - `SPEED-IDEAS.md:69,876-878`: `bevy_metalfx` 0.5.0 refused 2-camera scenes (planar mirror) and `MetalFX` cost on M1 Pro is **still unmeasured**!
  - `SPEED-IDEAS.md:134-138,223` & Round 12 verdict: Frame interpolation adds `≥ 0.5` drawn-frame input latency, may cost 11–18 ms (unverified iPhone forum anecdote; M5 Pro 1080p was `~2.4 ms`), smears ropes/foam/rain, and requires steady 30+ real fps first ("last resort, switch only").
  - `SKY-PLAN.md:19`: MetalFX is still not built in (`bin/eng-view.rs:118`), so our custom `join.wesl` currently pays **`2.10–2.90 ms`** GPU (`99.5M` fetches/f, `27` fetches + `12 exp()`/px, `88.5 MB` 3-MRT writes, `~41` live `f32` regs).
- **(c) Where We AGREE:** Agreed that Frame Interpolation is strictly a late optional toggle (not a substitute for real 60 fps), and that `bevy_metalfx` wrapper incompatibilities shouldn't block cross-platform rendering.
- **(d) Concrete RESCUE Hypotheses:**
  1. **Direct 120-Line `objc2-metal-fx` (`wgpu::as_hal::<Metal>`) Temporal Scaler Hook on the Main Camera Only (`ROUND11` Q2):** Bypass `bevy_metalfx`'s two-camera restriction completely by encoding `MTLFXTemporalScaler` directly via `wgpu::as_hal` on the main 3D target only (leaving `water/mirror.rs` untouched!), passing our existing `alpha > 1.5` restless-water mask as `reactiveMaskTexture`. Frees `~118 MB` of `join` buffers and replaces `2.9 ms` `join.wesl` with Apple's hardware-tuned temporal scaler!
  2. **Cross-Platform Open Replacement — Split-Path Fragment SGSR v2 + `8×8` Perceptual `V_tile` Classifier (`ROUND13` #2 + `ROUND14` #3 + `round17/1-end-of-picture.md`):** On `join.wesl` itself (zero closed SDKs, works on Linux/Windows/Mac):
     - Fix 3 immediate bugs in `join.wesl`: (i) guard 5-tap Catmull-Rom `before()` on `trust > 0`, (ii) remove 2 redundant `picture` reloads at line 189, (iii) replace 3×3 (`9` loads + `12 exp()`) with 5-tap `+` cross (the 4 diagonal corners have `< 0.01–10%` weight at 1.5×!) + polynomial `max(1 - k·r², 0)²` (`0 exp()`!).
     - Move `@location(2) nearest` (`Rg32Float`, `59 MB/frame`!) to small-res `8×8` compute (`13.1 MB`), emit an `8×8` `R8Uint` tile tier (`Tier 0` sky/heavy-haze/smooth = 1-tap jitter-subtracted bilinear; `Tier 2` `alpha = 3.0` rope/face lock = full temporal). Keep Fragment `RenderAttachment` output (NOT compute `STORAGE_BINDING`) to preserve **Apple7 lossless framebuffer compression** (proved `2×` faster by Qualcomm SGSR v2 on TBDR!).

---

### R8. Post-Processing / "End of Picture" Fusion (`OneLastStep` Revert vs True Register/Tile Optimization)
- **(a) Original Proposal:** `SPEED-IDEAS.md` Idea 8 & Round 14 ("one shader that joins, adds haze and rain, sets tones and sharpens, and writes the screen once"), `ROUND10` #3, `ROUND13` #2, `round17/1-end-of-picture.md`.
- **(b) Exact Pushback Recorded:**
  - `SPEED-IDEAS.md` Jobs 17, 18, 45: `OneLastStep` (`cinema/last.rs`) saved `0.4–1.2 ms` GPU but made **wall-clock frames `0.5–1.4 ms` SLOWER**, leading `SPEED-IDEAS.md` to conclude *"Bytes are not what limits the end of the picture"* and drop pass fusion.
  - **CRITICAL FORENSIC DISCOVERY (`round17/1-end-of-picture.md:14,25-44`):** `OneLastStep` failed ONLY because of two implementation bugs: (1) `last.wesl:65-73` evaluated full `tone_mapping()` (`6 pow()` + 3D LUT) **3 times per pixel** (`18 pow()`, 3 LUT fetches!) to sharpen in post-tonemap space; (2) writing directly to swapchain stalled drawable acquisition! Meanwhile, real Bucket 5 bottlenecks are **ALU/SFU/register spills**, not just bytes:
    - `veil_before` (`0.86–0.92 ms`): `var<private> codes: array<f32, 9>` + `var each = codes` spills registers across all `3.69M` `join` pixels!
    - `draw_rain` (`0.51–0.66 ms`): `uncovered()` runs **2 `mat4×vec4` + 9 `textureLoad(depth)`** per raindrop fragment!
    - `Bloom::NATURAL` (`0.50–0.60 ms` GPU / `0.8–1.0 ms` frame): 16 render passes, `71%` of all fetches in the full-res 9-tap final upsample!
    - `Tonemapping` (`0.35 ms` GPU / `0.7 ms` frame): **`12 pow()`/px (24 SFU ops!)** including `6 pow()` for `DEBAND_DITHER` into `Rgba16Float` (which cannot band and is immediately followed by `finish.wesl` film grain!).
- **(c) Where We AGREE:** Agreed that blindly merging passes while tripling tonemapping ALU or blowing register count hurts Apple7 occupancy and swapchain pacing.
- **(d) Concrete RESCUE Hypotheses:**
  1. **Surgical Register/SFU/Tap Diet Without Swapchain Stalls (`round17/1-end-of-picture.md` — `~2.0–2.8 ms` savings!):**
     - Pass `(center, nearest, farthest)` scalars to `veil_before` (delete `codes[9]`/`each[9]` register spill; replace `steady()`/`towards()` `3 mat4` with 2D jitter sub + vertex ray) → reclaims most of `0.86–0.92 ms`.
     - Cut `draw_rain`'s `uncovered()` from 9 depth loads + 2 `mat4` to **1 depth tap** (or hardware Early-Z on 44% depth buffer + bright-sky vertex collapse per `ROUND11` #2) → reclaims `0.4–0.5 ms`.
     - Set `DebandDither::Disabled` on `Rgba16Float` (`cinema/join.rs:200`, kills 6 `pow()`/px immediately!) + `Bloom` `max_mip_dimension: 256` & 1-tap bilinear final upsample (`-0.3 to -0.5 ms`) + `finish.wesl` 1 hash / 1 scalar `sqrt(luma)`.
  2. **44%-Res Bloom Before `join` + Analytical AgX + Single-Pass `tonemap+finish` (1 tonemap/px, NOT 3×!):** Run 4-mip Dual-Kawase bloom at 44% HDR before upscaling, and fuse `tonemap + vignette + grain` (keeping RCAS sharpen in linear/log space *before* tonemap, or using Lanczos in `join`) writing to the normal offscreen target (avoiding `last.rs`'s swapchain-hold bug).

---

### R9. Apple7 TBDR Hardware Exploits: Single-Pass On-Chip Tile Memory, Zero-Prepass HSR, Lossless Framebuffer Compression & `MTLRasterizationRateMap` (VRR)
- **(a) Original Proposal:** `SWINGS.md` #1 & #2, `ROUND4` #7, `ROUND10` #1/#4, `ROUND12` #1, `ROUND13` #3 (`MTLStorageModeMemoryless`, Programmable Blending / Imageblocks, dropping opaque `DepthPrepass`/`NormalPrepass`/`MotionVectorPrepass`, stripping unused `STORAGE_BINDING` / `view_formats` to restore Apple5+ lossless framebuffer compression, `MTLRasterizationRateMap` VRR, persistent triple-buffered UMA staging ring, XNU `TASK_OVERRIDE_QOS_POLICY` P-core unlock).
- **(b) Exact Pushback Recorded:**
  - `SPEED-IDEAS.md:158,202-203,873`: Tile shaders, imageblocks, and `MTLRasterizationRateMap` are **not exposed in `wgpu` 30** (require macOS-only `wgpu::as_hal` Metal hooks); dropping the early depth pass breaks SSAO, haze, motion vectors, and mirror (`7/part-5` saw `-1.05 ms` prepass / `+2.29 ms` main from naive sea removal); `SPEED-IDEAS.md:211` noted only `motion` prepass texture had `STORAGE_BINDING` (needs full Bevy render-graph audit).
  - `ROUND13` #3 cited `praxis#45` showing M4 Pro HSR degrades past `> 0.36M` triangles or back-to-front `discard`.
  - **PATENT BLOCK (`ROUND2-DIG.md`):** Valve US Patent `US10311540B2` (Active to 2037) blocks checkered radial-density stencil masking — NEVER use it!
- **(c) Where We AGREE:** Agreed that rewriting Bevy's entire Forward+ renderer into a custom Metal Imageblock Visibility Buffer is massive maintenance debt, and that blind zero-prepass hurts when `discard` shaders and high triangle counts exceed HSR's depth-only advantage.
- **(d) Concrete RESCUE Hypotheses:**
  1. **Zero-`as_hal` Prepass Surgery (`ROUND13` #3 Guaranteed Half — works in pure Bevy/wgpu!):** Keep a lean **depth-only** prepass for hulls/men (0 color MRTs, no fragment shader on opaques, no `prepass/node.rs:235` depth copy!), **drop `NormalPrepass` and `MotionVectorPrepass`** (emit motion vectors via main-pass MRT `@location(1)`, reconstruct normals from depth in `corners.wesl`), and set `StoreOp::Discard` on transient depth after the final pass. Directly attacks the **`5.0–6.35 ms` resolution-invariant `depth & normals` pass**!
  2. **Pure-wgpu Lossless Compression + `wgpu` Staging-Buffer Audit (`ROUND12` #1):** Audit EVERY `TextureUsages` in `eng-bevy` (`join.rs`, `fog.rs`, `beads/`, `cinema/`, `water/`) and Bevy's `ViewTarget` to strip unnecessary `STORAGE_BINDING` (`MTLTextureUsageShaderWrite`) and cross-class `view_formats` on 1440p RTs (`-23%` to `-50%` DRAM bandwidth for free on Apple7!). Also eliminate per-frame `Assets<Image>` mutations (`water/mod.rs:622-631`) and `UniformBuffer`/`BindGroup` allocations (`view_grid.rs:452`) to stop `wgpu 30.0.2`'s 220–875 staging `MTLBuffer`/frame storm (`wgpu#9123`)!
  3. **Targeted `as_hal` VRR (`MTLRasterizationRateMap`) for Main Pass & Shadows (`SWINGS` #2):** A focused ~150-line macOS-only `wgpu::as_hal` opt-in setting `MTLRenderPassDescriptor.rasterizationRateMap` (1.0× center horizon/ship band, 0.5× upper storm sky & outer corners) cuts 35–40% of fragment & shadow work cleanly in Apple7 hardware with zero Valve-patent conflict.

---

### R10. Smoke: Live Air / Vorticle Simulation vs Recorded 6-Way Puffs + Reverse-Cost Occlusion Culling (`z_opaque`)
- **(a) Original Proposal:** `round26/1-own-ideas.md` (A: fixed air box, B: growing cloud-fitted air box, C: 300 Lagrangian whirls/vortices, D: recorded 3D); `round19/2-smoke.md` (3-tier: 384 near 6-way + 128 far 1-fetch + `256²×2` wind blanket + `128×72×48` froxel inside-cloud); `ROUND13` #6 (`64×36` `z_opaque` pre-pass for **reverse-cost occlusion culling** + `128²` 4-moment MBOIT smoke shadows).
- **(b) Exact Pushback Recorded:**
  - `round26/3-plan.md`: Live air boxes were dropped as too dear and unproven visually; **recorded 6-way puffs shipped** (`1.53 ms` measured Job 93, `crates/eng-bevy/src/smoke/`).
  - `LATER.md:80` & `round26/3-plan.md`: Known remaining weaknesses — smoke lit from the front by low sun looks like cotton, leaves **no shadow or reflection on sea and ship**, two clouds pass through each other without swirling, and sails/hulls don't deflect puffs.
- **(c) Where We AGREE:** Agreed that running a 3D Eulerian Navier-Stokes fluid box per cannon blast blows the 1.5 ms M1 Pro budget.
- **(d) Concrete RESCUE Hypotheses:**
  1. **Reverse-Cost Occlusion Culling (`64×36` `z_opaque` Map, `ROUND13` #6 + `ROUND14` Q4):** Thick broadside smoke currently *adds* `1.53 ms` on top of drawing everything hidden behind it! A tiny `64×36` (`4.6 KB`) conservative transmittance pass (`T < 0.015`) — or CPU-mirrored `128×128` smoke-blanket footprint — can **cull hidden ships, men, shadows, mirror draws, rain-veil depth, and sea spokes behind thick smoke**, making a 40-gun battle *faster* as smoke builds!
  2. **Zero-Grid Air Deflection via `4 KB` *Ghost of Tsushima* Vorticles (`128` vortices) + Existing Ship SDF (`ROUND12` #11 + `round26/1-own-ideas.md` Way C):** Keep the `1.53 ms` recorded 6-way puffs, and upgrade their `"how does the air move here?"` hook (`round26/3-plan.md`) with ~32–128 analytical swirling vorticles + tangential deflection along the ship's existing wall map (`eng-sim/src/solid.rs`!) — solving sail/hull wrap and swirling curls in `< 0.1 ms` CPU/GPU with zero 3D fluid grid!
  3. **Ultra-Cheap Smoke Shadows (`128²` 4-Moment MBOIT or Sun-Projected Puff Shadow into Existing `clouds.wesl` Map) + Wet-Deck Reflection (`round19/2-smoke.md`):** Stamp smoke puff footprints into a `128²` channel alongside `cinema/clouds.rs`'s existing `512²` cloud-shadow map (`~0.1 ms`!) so smoke automatically casts soft moving shadows onto decks, sails, sea, and froxel fog with ZERO new shader bindings!

---

### R11. Room Bounce Light (`eng-light`) on Continuously Rolling Ships + Near-Bounce in `corners.wesl`
- **(a) Original Proposal:** `LIGHT-PLAN.md`, `docs/research/light/2-cheaply-on-a-mac.md` (CPU per-room share lattices, room-network radiosity, plus reusing `corners.wesl` GTAO horizon taps to return bent normal + close-range 1-bounce color for `+0.15–0.9 ms`, and directional horizon-cone specular occlusion from `gta6-ground-and-surfaces.md`).
- **(b) Exact Pushback Recorded:**
  - `origin/mac/speed-results:notes.txt` Jobs 95–97: Room light cost `0.85–1.25 ms` on M1 Pro (`~0.94–0.98 ms` in main pass), AND a **single 3-second house tilt took `0.7 s` for first new light and `3.3–7.1 s` to finish** on half the CPU cores! The Mac runner explicitly warned: *"a ship in a sea never stops tilting... A room below deck in a storm would show whether the light ever catches up, and what working on it all the time does to the battle's simulation."*
  - `LIGHT-PLAN.md:97-103`: Open doorway seam mixing, 4-opening share cap, and 33%+ error near narrow windows remain risks.
- **(c) Where We AGREE:** Agreed that re-tracing probe rays whenever a ship rolls/tilts defeats the entire "share-based relighting" advantage and will starve the battle simulation thread!
- **(d) Concrete RESCUE Hypotheses:**
  1. **Pure-Basis Opening Relighting (Zero Ray Retracing on Ship Roll!):** A rolling ship's *interior walls and openings do NOT move in ship-local space* — only the **incoming sky/sea/sun direction through each opening** rotates! Store per-probe visibility shares to openings + directional sky/sun SH basis once in ship-local space (`light/2-cheaply-on-a-mac.md` Idea A); on every roll step, ONLY recompute each opening's incoming radiance (20 openings × sky lookup = `< 0.01 ms`!) and multiply-add into probes (`14,400 × 4 × 6 × 3` FMAs = `~0.01 ms` GPU or `< 0.1 ms` NEON!). Retrace rays ONLY when a door moves or a plank breaks — cutting continuous rolling-ship tilt lag from **`3.3–7.1 s` to `0.000 s` (instant 60 Hz)**!
  2. **Piggyback Directional Specular Occlusion + Close Bounce onto Existing `corners.wesl` Taps (`gta6-ground-and-surfaces.md` §4 + `light/2-cheaply-on-a-mac.md` §7):** `corners.wesl` already spends `0.8–1.4 ms` sampling nearby depth horizons and discarding directionality to 1 scalar. Outputting the tilted open-sky visibility cone (bent normal + aperture) and optionally sampling previous-frame color at hit horizons adds directional wet-wood specular occlusion and close-range color bleed (including outdoors/forests where there are no rooms!) for a fraction of a millisecond.

---

### R12. Sea Shading Cost (`water.wesl` 3-Tier Non-Branching Rings, `f16`, Vertex-Hoisted `corners.rs`, Toroidal `O(1)` Wake Clipmap & Post-Upscale Glints)
- **(a) Original Proposal:** `docs/research/water-rendering-tricks.md`, `ROUND11` #1 & #2, `ROUND13` #1/#4/#5, `ONE-WATER.md:92`.
- **(b) Exact Pushback Recorded:**
  - `SPEED-IDEAS.md` Jobs 6, 10, 42, 45, 82: Sea is STILL the single largest GPU subsystem in wide-water views (`7.95–15.1 ms` in breeze-from-above / big-wave / storm-shore; `4.7–5.6 ms` in 4-ship storm). Job 6 broke down breeze sea (`12.5 ms`): **ship trails `3.0 ms`** (walks 24 path segments/ship/px), water shape `2.3 ms`, small waves `1.5 ms`, foam `1.0 ms`, shore/SSS `0.9 ms`, mirror `0.9 ms`, inside-hull check `0.8 ms`, shadows `0.6 ms`, light/air `0.6 ms`.
  - `SPEED-IDEAS.md` Round 11 verdict: Rejected 2 sliding ripple tiles from a mast (visible wallpaper sliding) and noted `corners.rs` already reads finished points (though `ROUND13` #1 proved `water.wesl` fragments STILL re-run `place_in_grid()` binary search + 12 `Point` loads + `gusts` noise instead of passing varyings!).
  - `SPEED-IDEAS.md` Round 13 verdict: Deferred `enable f16;` and `enable subgroups;` because `wesl 0.6.0` / `naga 30.0.2` toolchain support wasn't verified yet.
- **(c) Where We AGREE:** Agreed that naive 2-tile scrolling ripples slide noticeably from a 20 m masthead unless warped/multi-scale, and that `wesl`/`naga` `f16`/subgroup emission must be verified by a 15-minute `shader-check` test first.
- **(d) Concrete RESCUE Hypotheses (Highest Direct GPU ROI — `~3–6 ms` on Sea!):**
  1. **3-Tier Non-Branching Ocean Ring Pipelines + `f16` Fragment Math + Opaque Open-Sea HSR (`water-rendering-tricks.md` §1.1–1.3 + `ROUND13` #1):** Split `water.wesl` uber-shader (whose worst-case registers push Apple7 over the 104-half-reg occupancy cliff → 2.67× thread loss!) into Near (`0–60 m`), Mid (`60–300 m`, no refraction/POM/hull-check), and Far (`>300 m`, Bruneton analytical BRDF + Dupuy-Bruneton moment whitecaps, ~2 taps), draw open-sea rings `AlphaMode::Opaque` (zero `discard`, stencil/collar-only hull cutout), and verify `enable f16;` in `naga 30.0.2`.
  2. **`O(1)` Toroidal Wake/Disturbance Clipmap (`ROUND11` #1) + Vertex-Hoisted `corners.rs` (`ROUND13` #1):** Replace per-pixel 24-segment ship trail loop (`3.0 ms` in breeze, `O(N_ships)` scaling!) with 1–2 bilinear reads from a `512²` camera-centered toroidal clipmap (`R`=fresh foam, `G`=lacy foam/bubbles, `B`=unified `capillary_scale` for dark wake centerline + rain flattening + gusts, `A`=age), stamped at 15–30 Hz by all ships + cannonballs (`O(1)` for 1 or 20 ships!). Pass `long_slope`, `long_hidden`, `long_crest`, `gusts` as vertex varyings from `corner()` instead of re-running 13-step binary search in every fragment!
  3. **Dedicated Lean `f16` Ocean BRDF + `128×32` Anisotropic Sky LUT + 1-Tap Wave Self-Shadowing (`water-rendering-tricks.md` §4.2 + `ROUND13` #1):** Drop Bevy's generic `apply_pbr_lighting()` + `F_AB` undo hack + duplicate `shine_through()` shadow fetch on water; replace with a 25-op `f16` Fresnel/GGX/glint BRDF + 1-tap upwind height self-shadow (plunges storm troughs dark navy for 1 texture read!).
  4. **Native-1440p Post-Upscale Glint Injection (`ROUND11` #2) + `RESTLESS` Blend Tuning (`ROUND13` #5):** Raise `RESTLESS_BLEND_RATE` from `0.35 → 0.65–0.75` (curing temporal water smear) and inject crisp sub-pixel Deliot-Belcour glints after `join` gated by `nearest == farthest` depth equality.

---

### R13. Breaking Waves (Open Sea & Shore): Recorded 3-Track Fluid Clips / Horizon VDM Cross-Sections vs Live Mesh
- **(a) Original Proposal:** `ROUND7-RECORDED-FLUID.md` (16 offline tank clips in `11.5 MB`: Track A delta-displacement core, Track B 16 B ballistic droplet birth records, Track C bubble/foam density, with 6 seam-killers & 10 anti-clone tricks); `water-rendering-tricks.md` §5.1 (*Horizon Forbidden West* baked 1D cross-section VDM + analytic derivatives + UV-compensation); `round17/2-breaking-sea.md` (`256 KB` toroidal foam-age map + leeward Jacobian trigger + visual crest pitch).
- **(b) Exact Pushback Recorded:**
  - `SPEED-IDEAS.md:252`: Fixed-topology Track-A meshes can curl over but cannot tear and rejoin without shader cutout holes; `1,200` vertices may look faceted up close; `200,000` 1–3 px drops need a custom compute splat pass.
  - `deep-water/IDEAS.md` #44: Baked splashes were ruled out for **on-deck** loose water because they can't balance the integer-mL ledger or interact with arbitrary deck obstacles/hatches.
  - `LATER.md:76`: Water polish is currently parked until a much cleaner/cheaper model is ready ("80–90% of look for 10% of cost").
- **(c) Where We AGREE:** Agreed that recorded clips must NEVER be used for deck flooding, hatches, or jagged rocky obstacles (where topology is interactive).
- **(d) Concrete RESCUE Hypotheses:**
  1. **Apply *Horizon Forbidden West* 1D Cross-Section VDM Strictly to Open-Sea & Smooth-Beach Curls (`breaker.wesl` + Top 20–40 Open-Sea Breakers):** One tiny 3-texture 2D cross-section lookup (`Position offset`, `Analytic partial derivatives`, `UV stretch compensation`) gives smooth, non-faceted overhanging curls with exact analytical normals and zero stretching — upgrading `breaker.wesl` (`round18/1-shore.md` #3 faceted steps) AND adding open-sea curling lips (`SPEED-IDEAS.md:241`) for `< 0.3 ms`!
  2. **Compute-Shader Point Splatting for `<= 2 px` Droplets (`water-rendering-tricks.md` §6.1):** Instead of rasterizing 5,000+ tiny spray triangles (suffering the 75% 2×2 pixel-quad helper-lane tax + alpha overdraw), project Track-B / detached ballistic droplets directly in compute, test depth once, and `atomicAdd` glint energy into a screen-space spray buffer (`100k+` crisp backlit droplets in `~0.2–0.4 ms`!).

---

### R14. Idle Silicon Offload: Apple Neural Engine (ANE) & CPU/AMX (`vDSP`) Zero-Copy Co-Processing
- **(a) Original Proposal:** `ROUND1-WILD.md` #33/#45, `SWINGS.md` #8 (`vDSP` AMX 256×256 FFT in `0.15–0.3 ms` into zero-copy `MTLStorageModeShared`), `ROUND6-PARADIGM-SHIFT.md` §2 (3-processor CPU+GPU+ANE engine), `ROUND12` #5 (zero-copy `IOSurface` `CVPixelBuffer` → `MLMultiArray` → `MTLTexture`, respecting ANE's exact `<= 2 MB` SRAM ceiling & `0.37 pJ/FLOP` 3×3 conv sweet spot via `arXiv:2606.22283v2`).
- **(b) Exact Pushback Recorded:**
  - `ROUND2-DIG.md` Candidate 8 & `SCRAPS.md`: `Orion` (Mar 2026) killed **direct private-API ANE offload for small per-frame jobs** due to private frameworks, `~2.3 ms` IOSurface round-trip overhead, and 32 MB SRAM cliffs.
  - `SPEED-IDEAS.md:234`: Noted ANE shares unified memory bandwidth with the GPU, `wgpu` cannot reach it, and nothing slow today is a neural conv workload.
- **(c) Where We AGREE:** Agreed that private ANE APIs and small per-frame synchronous ANE round-trips are a trap, and that unified memory bandwidth is shared (so ANE offload only wins on **compute-bound** low-bandwidth kernels, not bandwidth-bound full-res passes!).
- **(d) Concrete RESCUE Hypotheses:**
  1. **Public-API `vDSP` / AMX + Idle P-Core Zero-Copy Ocean & Acoustic Offload (`SWINGS` #8):** Unlike ANE, Apple `Accelerate`/`vDSP` is 100% public, deterministic-controllable for visual ripples, zero-copy via `MTLStorageModeShared`, and runs a `256×256` 2D FFT in `~0.15–0.3 ms` (replacing `water/mod.rs:733-764`'s 10 scalar CPU FFTs that currently `block_on` the main thread!).
  2. **1-Frame-Pipelined Async ANE Strictly via Public CoreML / Metal 4 `MTL4MachineLearningCommandEncoder` for Low-Res (`128²`) Compute-Heavy Work (`ROUND12` #5):** A `128×128` `< 1.5 MB` FP16 U-Net (e.g., neural atmospheric/indirect radiance denoiser or cloud multi-scatter dome tile evaluator) uses `< 0.1%` of DRAM bandwidth (fitting 100% in ANE's 2 MB SRAM!) and executes asynchronously across frame `N → N+1` (zero stall!) — worth a 1-hour Instruments falsification test on M1 Pro once `MTL4MachineLearningCommandEncoder` is reachable.

---

### R15. Dynamic Shadows on Sunny Rolling Ships (4th Face Cascade, Main-Pass Shadow Read Tax, 1-Pass Screen-Space Mask & Ship SDF)
- **(a) Original Proposal:** `SPEED-IDEAS.md` Idea 7 & Round 3 #2 (amortized cascades, cached hull shadows); `ROUND10` #2 (`1 MB` ship-local 3D SDF replacing shadow maps + 6-step contact shadows); `ROUND14` #1 (kill 4th close-up cascade to fit 3 cascades inside M1 Pro's `24 MB` SLC, strip redundant shadow reads in `skin.wesl` 3× / sails 2× / `water.wesl` 2× / `drops`/`film`/`wet`/`mirror`, set `overlap_proportion = 0.0`, compute cascade PCF once into a `1.6 MB` `R8Unorm` 44%-res screen-space shadow mask, and temporally amortize Cascades 1–2).
- **(b) Exact Pushback Recorded:**
  - `SPEED-IDEAS.md` Jobs 2b/3/17: Overcast shadow maps WERE successfully turned off (`-5.0 ms` on 4 ships!). For **sunny** scenes, `SPEED-IDEAS.md:118` noted ships and sails always roll, so naive static shadow caches lag; `ROUND14` #1 proved prebaked 2-angle hull shadow LUTs either blur masts (SH) or jump/bloat VRAM (>256 MB) and horizon maps fail overhangs.
  - `SPEED-IDEAS.md:71` (`Round 14` summary) prematurely lumped *"shadow maps drawn in turns, fewer shadow samples"* as "next to nothing" — **ONLY because earlier tests ran in `Overcast` or with empty maps where `main`'s shadow-reading tax (`2.9 ms`) and 64 MB 4-cascade SLC overflow weren't yet diagnosed!**
- **(c) Where We AGREE:** Agreed that naive 2-angle baked shadow LUTs fail sharp sunny mast shadows on rolling decks, and that overcast shadows are already solved.
- **(d) Concrete RESCUE Hypotheses (Targets Sunny Scenes: `live_sunset`, `noon`, `morning`, `target_storm`!):**
  1. **Immediate Zero-Visual-Loss Sunny Shadow Diet (`ROUND14` #1 Step 2 — `~1.5–2.5 ms` + `-16 to -32 MB` VRAM):**
     - Remove the 4th close-up `0.3–2 m` face cascade (`cinema/mod.rs:257-259`, saves `16 MB` VRAM + 1 Metal pass, bringing 3 cascades inside M1 Pro's **`24 MB` System Level Cache** via `Depth16Unorm` or `1536²`!), replacing close-up face/boot grounding with 6-step sun-only `ContactShadows` (`0.12 m` length, `gta6-ground-and-surfaces.md` §3).
     - Kill redundant `fetch_directional_shadow` calls: `skin.wesl:66,73-74` (**3× → 1×**), `water.wesl:1923` + `shine_through:1734` (**2× → 1×**, gated strictly to hull shadow footprints!), strip `SHADOW_RECEIVER_BIT` on `drops`/`film`/`wet`/`mirror`, and set `overlap_proportion = 0.0` (eliminating 20% double-cascade PCF!).
  2. **44%-Res `1.6 MB` `R8Unorm` Screen-Space Shadow Mask + Ship-Frame-Locked Cascade 0:** Evaluate directional PCF once per drawn pixel into `R8Unorm` (allowing every mega-shader — `surface`, `water`, `skin`, `fog` — to do a single `textureLoad` instead of binding the 50 MB depth array and stalling on shadow hazards!), and lock Cascade 0 to the hero ship's local frame while temporally amortizing Cascades 1–2 at 30 Hz with 3-frame motion-vector blending.

---

### R16. Buoyancy & Multi-Ship CPU Physics (`buoyancy.rs` 3× Wave Sums, Strip Theory / 6-DOF RAOs, `Contacts` Heap Allocs, Single-Threaded Jolt)
- **(a) Original Proposal:** `collab/gemini-face-and-perf-catches.md` Catches 4 & 5; `ROUND4-1000X.md` §1.1; `SWINGS.md` #8; `ROUND12` #4 (warm-started 1-solve per column, 6-DOF RAO transfer functions for non-boarding ships `> 60 m`, `Contacts::update` scratch-buffer reuse, multi-threaded Jolt / adaptive `VELOCITY_STEPS`).
- **(b) Exact Pushback Recorded:**
  - `SPEED-IDEAS.md:165,208`: Early note dismissed physics as "1.2 ms on one core", then corrected itself (`SPEED-IDEAS.md:185`): `battle_four_ships` takes **`8.7 ms/step`** on 1 core (half is hull buoyancy), and confirmed Gemini's Catch 4 (**each hull column evaluates the full wave sum 3× per step**, `buoyancy.rs:27-44`).
  - `origin/mac/speed-results` Job 94: With 3,200 men + 4 loose-water ships, the **simulation thread stalled rendering by `+37 to +65 ms`** on worst frames!
  - `round17/4-physics-mistakes.md` & `round19/3-capsize.md`: Exposed 8 real physics bugs (plunging-deck glue, 90° 1D-column buoyancy snap, 180° capsize whip/yaw flip, dry-hold buoyancy/phantom splash, unbounded explicit drag blowup, submerged sail thrust/drag, cross-machine `libm` leaks).
- **(c) Where We AGREE:** Agreed that pure linear 6-DOF RAOs alone can't replace panel buoyancy during boarding, grounding, or M5 hull flooding, and that physics changes must preserve `ADR-010` bit-exact determinism.
- **(d) Concrete RESCUE Hypotheses:**
  1. **1-Solve Warm-Started `buoyancy.rs` + Upright Single-Sample + `1e-4 m` Newton Tolerance (`2.5–3×` instant buoyancy speedup, 0% accuracy loss!):** Evaluate the wave height + slope **once** per upright column (`|top.xz - bottom.xz| < 0.05 m`), warm-start `particle_above()` from last tick's `(u, v)` with `1e-4 m` (`0.1 mm`) tolerance instead of `1e-9 m` (`1 nm`!), skip short `chop` wavelengths `< L_hull / 8` on 30–60 m hulls, and fix the 90° capsize snap simultaneously via column width projection.
  2. **Zero-Allocation `Contacts::update` + Multi-Ship Rayon Determinism + Far-Ship RAO Tier:** Eliminate the 5 per-tick heap `HashMap`/`Vec` allocations in `eng-physics/src/{world.rs,contacts.rs}`, parallelize independent per-ship buoyancy/loose-water/deck-crowd solves with fixed ship-ID force reduction order, and switch distant non-boarding/unflooded ships (`> 100 m` from any player, camera-independent!) to cook-time calibrated 6-DOF RAOs (`~4,000×` fewer wave sums) with smooth PD handoff on approach or hull breach.

---

## 4. Catalog of Prior Brainstorm Themes (Deduplication Checklist)

**Instructions for Domain Idea Generators:** Scan the relevant section below BEFORE naming/tagging an idea.
- If the mechanism is **`[IMPLEMENTED]`** → **DO NOT propose it** unless proposing a strictly new evolutionary layer (`[PRIOR-EVOLVED]`).
- If **`[KILLED/PATENT]`** → **DO NOT propose** unless explicitly overcoming the recorded blocker (`[RESCUED]`).
- If **`[SHELVED/RESCUABLE]`** or **`[UNTRIED-PRIOR]`** → You MAY build on it, but MUST tag `[PRIOR-EVOLVED]` or `[RESCUED]` and add a **concrete, stronger mechanism** beyond what was already written!
- Anything NOT in this catalog earns `[NEW-CODE-AUDIT]`, `[NEW-LITERATURE]`, or `[NEW-CROSS-DOMAIN]`.

### 4.1 Ocean, Waves, Shore & Water Optics
| Prior Idea / Mechanism | Origin | Status |
|---|---|---|
| Mesh sea (`corners.rs` + `once` color-once + `kept` wave cache) replacing raymarching | `SPEED-IDEAS`, `night/speed` | `[IMPLEMENTED]` |
| Sea index strips of 8; shore-free shader split; deep-shore `once` + beach corner kill | `SPEED-IDEAS` Jobs 59/64 | `[IMPLEMENTED]` |
| 3-tier non-branching ocean ring pipelines (Near/Mid/Far) + `f16` fragment math | `water-rendering-tricks` §1.1–1.2, `R13` #1 | `[UNTRIED-PRIOR]` |
| Opaque open-sea HSR (stencil hull cap or collar-only `AlphaMode::Mask`, zero `discard` on open sea) | `face-and-perf` #2, `R6-Sea`, `R12` #1, `R14` #2 | `[UNTRIED-PRIOR]` |
| Vertex-hoist `corners.rs` varyings (`long_slope`, `hidden`, `crest`, `gusts`) out of fragment binary search | `R13` #1 | `[UNTRIED-PRIOR]` |
| Fix `corners.rs` 4-ship Cartesian explosion (`rings*spokes` cap + 800-vert local ship collars, kill `whole_water`) | `R14` #2 | `[UNTRIED-PRIOR]` |
| `O(1)` 3-ring toroidal wake/disturbance clipmap + `capillary_scale` channel (cat's paws, wake scar, rain flat, ice) | `SPEED-IDEAS` R2, `R8`–`R9`, `R11` #1 | `[UNTRIED-PRIOR]` |
| Screen-space GPU-lofted wake ribbons OR `1 MB` Eulerian Water Surface Wavelets (`128²×16`) | `R11` Q1 | `[UNTRIED-PRIOR]` |
| Lagrangian Wave Particles (`Yuksel 2007`) / Dispersive Wave Packets (`Jeschke 2017`) for wakes, rings & negative dents | `R2` #3, `SWINGS` #9, `R6-Sea` #3, `r23/3-tricks` #4 | `[UNTRIED-PRIOR]` |
| Co-moving dispersion-locked `Chop` FFTs (1–2 Hz Cubic Hermite) + static 2 cm LEADR ripple tiles + `Rgba8Snorm` array | `R11` #1 & Q4, `R13` #5 | `[UNTRIED-PRIOR]` |
| Direct `vDSP`/AMX zero-copy `256×256` ocean FFT (`0.15 ms`) / WaveWorks 2.2 MIT reference | `R2` #5, `SWINGS` #8, `R4` §1.2 | `[UNTRIED-PRIOR]` |
| Bruneton Geometry→Normal→BRDF collapse + Dupuy-Bruneton moment-filtered whitecaps + TNDF shutter-blur NDF | `water-rendering-tricks` §2.1–2.3 | `[UNTRIED-PRIOR]` |
| Dedicated ~25-op `f16` Ocean BRDF (drop `apply_pbr_lighting`) + `128×32` elevation-prefiltered sky LUT + Depth LUT | `water-rendering-tricks` §1.4, `R11` #1, `R13` #1 | `[UNTRIED-PRIOR]` |
| 1-tap upwind height wave self-shadowing + trough sky AO + 4-line backlit emerald crest SSS | `water-rendering-tricks` §4.1–4.2, `R8` Cue D | `[UNTRIED-PRIOR]` |
| Chermain GGAA / Deliot-Belcour Binomial glints + Kneiphof-Klein 2-band overcast IBL glints + Tokuyoshi 6-line Spec AA | `water-rendering-tricks` §3.1, `R8`, `R11` #1, `R13` #5 | `[UNTRIED-PRIOR]` |
| Convergent 2×2 quad work-sharing (`enable subgroups;` `quadBroadcast` for ripples, 5-tap mirror, 8-tap PCF) + slope unsharp faceting | `R13` #4 | `[UNTRIED-PRIOR]` |
| Half-res opaque refraction copy + depth-rejection guard; half-res Wronski gloss-bilateral + AMD dual-source reflections | `water-rendering-tricks` §1.3, §1.5 | `[UNTRIED-PRIOR]` |
| Planar mirror: storm cutoff, 300-tri silhouette proxy, 30 Hz reprojection, or Hi-Z SSR A/B | `face-and-perf` #6, `SPEED-IDEAS` #9, `SCRAPS` #51 | `[SHELVED/RESCUABLE]` |
| Inline GPU Laplacian foam blending (`arXiv:2502.13945`), Mikkelsen Hex-tiling, 3-ch RGB foam ramp, phase-jittered flowmaps | `water-rendering-tricks` §3.2–3.3 | `[UNTRIED-PRIOR]` |
| 3-stage whitewater (Stage A crest boil + Stage B lacy web + 2-tap refracted submerged turquoise bubbles) + Langmuir windrows + 256 KB toroidal foam-age map | `R8` Cue C, `r17/2-breaking-sea`, `r23/3-tricks` #6 | `[UNTRIED-PRIOR]` |
| Horizon Forbidden West 1D cross-section VDM curls + Coulomb-field splash bake + Jacobian-triggered overturning lip ribbons | `water-rendering-tricks` §5.1, `R12` #7–#8 | `[UNTRIED-PRIOR]` |
| Recorded 3-track fluid clips (delta mesh + 16 B droplet births + bubble density; 6 seam-killers + 10 anti-clone tricks) | `R7-RECORDED-FLUID` | `[SHELVED/RESCUABLE]` |
| Upward water-to-hull caustic bounce (`16 KB` mipped Voronoi) + Wallace `dpdx/dpdy` shallow caustics + 3-param bio-optical water + Vanderbei lantern columns + refracted Earth curvature (`R_eff = 7/6 R`) + Snell's window + night bioluminescence + wave groups (`c_g = ½ c_p`) + Gabor non-tiling heterogeneous sea + tide rips | `R8` Part 3, `R9`, `R12` #6, `water-rendering-tricks` §4.3 | `[UNTRIED-PRIOR]` |
| Dual-layer receding-mirror wet beach swash (`rough 0.03`, cobble menisci, world-pinned bed foam) + shore `ShoreWaterDepth` dual-depth `once` | `r17/3-shore`, `r18/1-shore`, `R12` #9 | `[UNTRIED-PRIOR]` (deep shore `once` landed) |
| Comanche 1D column-horizon compute ocean; whole ocean as 280 sculpted 3D meshes; 1/4-rate temporal sea history; low-rank 120 s PCA looping ocean tensor; 1 Hz ocean sheet; Intertidal 4 tweaks (Worley/streaks/tilt/capillary) | `R6-Sea` #2/#4/#5, `SCRAPS`, `r23/1`, `LATER.md:82` | `[KILLED/REJECTED]` |

### 4.2 Loose Water, Splashes, Spray & Wetness
| Prior Idea / Mechanism | Origin | Status |
|---|---|---|
| CPU 2L FLIP pieces + GPU passive beads + integer-mL ledger + `rise.rs` climbing wave + `damp.rs` | `ONE-WATER`, `deep-water/DESIGN` | `[IMPLEMENTED]` (parked w/ faults) |
| Active-tile-only bead smoothing, skip `even` on level water, quarter-work rail mist | `2c12464a`, `2cfef0a9`, `cf89729b` | `[IMPLEMENTED]` |
| 1/3-res `beads` skin (`Spares::coarse`, `-1.9 to -2.9 ms` card) + drop `TAPS 6→3–4` | `water-rightsize-audit` #2 | `[BUILT-OFF]` |
| Retire legacy `splashes`/`spray`/`spouts` in `--loose` (`-9.7 ms` big wave!) + fold `aboard_film` (`0.6 ms`) into `surface.wesl` 2-lookup 3D `Tank::wet()` | `water-rightsize-audit` #1/#4, `r25/ANSWER` §4 | `[SHELVED/RESCUABLE]` |
| Unleashed 16k–24k zero-atomic GPU ballistic spray ring buffer + `lit.wesl` sail-loop/ripple cuts + raise `LIES 0.2→0.75` + `from_edge` rail spawn | `r25/ADDENDUM`, `night/liquid` `1c929100` | `[SHELVED/RESCUABLE]` |
| 10 cm `eng_ocean::basin` 2D SWE on deck + 3D pieces strictly in air + unified single-shader screen-space fusion | `ONE-WATER.md:19`, `r23/3-tricks` #1 | `[SHELVED/RESCUABLE]` |
| Compute-shader point splatting for `≤ 2 px` droplets (kills 75% 2×2 quad tax) + 3-tier droplet LOD (1-tri crystal spheres, 20-drop cluster cards, additive glint specks) + shutter-length streaks | `water-rendering-tricks` §6.1–6.6 | `[UNTRIED-PRIOR]` |
| Closed-form analytical drag-sorted spray arcs (Gamma drop sizes, Weber/Villermaux breakup) in vertex shader | `r23/2-critique` §5, `r23/3-tricks` #2 | `[UNTRIED-PRIOR]` |
| Force-Group / "Water-Bone" affine fluid skinning (100–2k CPU globs skinning 50k–100k GPU molecules) | `r24/4-rescue` §9 (`@saaf1`) | `[SHELVED/RESCUABLE]` |
| Atomic-free GPU Gather-FLIP (macro-slaved to CPU grid), 16-node NEON CK-PB-MPM, multi-core CPU fine FLIP, Free-Surface LBM (`2,329 MLUPs/s` M1 Pro), camera-centered nested grids, THINC VOF, close-range bilevel meshlets / airborne ribbons | `r24/2-ideas`, `r24/4-rescue` §1–8 | `[SHELVED/RESCUABLE]` |
| Naval `2D+t` transverse bow-wave slicing (`250×` fewer cells); Chentanez-Müller restricted tall cells; coastal mass-weighted damping collar; curl-noise spindrift eddies | `r23/3-tricks` #7–#10 | `[UNTRIED-PRIOR]` |
| Naive 4-substep MLS-MPM (21.6M contended global atomics = `6.75–9 ms` Job 48); 100k–200k PBF; camera-woken physics `Liquid`; `Loose layer` 5 Hz/30 Hz middleman grid; depth-based 27 L merging on 15 cm grid | `r23/2-critique`, `r24/1-answer`, `deep-water/IDEAS` | `[KILLED/REJECTED]` |

### 4.3 Lighting, Shadows, GI, Atmosphere & Fog
| Prior Idea / Mechanism | Origin | Status |
|---|---|---|
| Per-room share-based light grids (`eng-light`), dimmed reflections, sea-glitter upward bounce, sail bounce, room dust | `LIGHT-PLAN`, `5d61e9c7`..`8987efab` | `[IMPLEMENTED]` |
| Single sky (`one_sky` `-3 ms`), overcast without shadow maps (`-5 ms`), SSAO sea/sky skip + 1-dir, cloud shadows in `shadows.wesl`, lightning as temporary sun/moon | `SPEED-IDEAS`, `SKY-PLAN`, `5ce26375`, `84e90937` | `[IMPLEMENTED]` |
| `128×64×64` froxel fog box (`box_fill`/`box_gather`) + exposure-ratio fix + un-smoothed flashes | `SKY-PLAN` Step 3, `a664a93b`, `5fbd7873` | `[IMPLEMENTED]` (partial — `beams`/mist not folded in) |
| Froxel box: conservative max-depth hidden-behind-wall early-out, door/lamp temporal clamp, fold `beams.wesl` & `haze.wesl` mist into box | `review-light-and-fog-box`, `r19/1` #2 | `[SHELVED/RESCUABLE]` |
| Pure-basis opening relighting on rolling ships (0 rays traced on roll!), CPU room-network radiosity (Barringer), ship-local fixed-lamp shadow byte grid | `light/2-cheaply-on-a-mac` §6, Job 96–97 | `[SHELVED/RESCUABLE]` |
| Piggyback directional horizon-cone specular occlusion + close-range 1-bounce color onto existing `corners.wesl` GTAO | `light/2-cheaply` §7, `gta6-ground` §4 | `[UNTRIED-PRIOR]` |
| Sunny shadow diet: kill 4th face cascade (fit 3 in 24 MB SLC), cut duplicate `skin`/`water`/`sail`/`film` fetches, `overlap=0.0`, `1.6 MB` 44% `R8Unorm` shadow mask, ship-frame Cascade 0 + 30 Hz blended Cascades 1–2 | `R14` #1, `R10` #2 | `[SHELVED/RESCUABLE]` |
| `1 MB` ship-local 3D SDF soft self-shadows (0 shadow passes!) + `Crosslight Hull` / Virtual Shadow Maps (VSM) | `R6-Paradigm` §3, `R10` #2 | `[UNTRIED-PRIOR]` |
| Neural Irradiance Volume (`NIV`, `<2 MB` hash-grid + `f16` MLP), Split Radiance Cascades (`SRC`), AMD Neural Visibility Cache / `Neural DI` (`59k` lights), `Lightcuts` / FMM light clustering | `R4` #1, `R6-Paradigm` §5 | `[UNTRIED-PRIOR]` |
| Local exposure fusion (Ghost of Tsushima / Unreal) + RaySynapse EV100 metering & multi-view isolation + Purkinje night shift | `light/1-best-games` §6, `raysynapse`, `R12` #6 | `[UNTRIED-PRIOR]` |
| 194-param pure-ALU `Neural Clouds` MLP + sun-disc occlusion glare + RaySynapse 2D cirrus/altocumulus ice-cloud layer + 12-elevation baked soft-hour sky blending | `SKY-PLAN`, `neural-clouds`, `raysynapse` | `[SHELVED/RESCUABLE]` |
| Sun-only depth-buffer contact shadows (`0.12 m`, plus optional GTA VI signed parallax height offset) | `gta6-ground` §3, `R14` #1 | `[SHELVED/RESCUABLE]` (naive Bevy deck trial dropped) |
| Live Hillaire/Bevy `Atmosphere` every frame; Bevy `VolumetricFog` (64 steps/px); Bevy `IrradianceVolume` (no tilt, leaks, kills sky); 4×4 screen-space temporal clouds (smears ropes); prebaked 2-angle sunny ship shadow LUTs | `SKY-PLAN` §2–3, `LIGHT-PLAN`, `R14` #1 | `[KILLED/REJECTED]` |

### 4.4 Smoke, Fire, Rain & Particles
| Prior Idea / Mechanism | Origin | Status |
|---|---|---|
| Recorded 6-way smoke puffs (`smoke/`) + custom `VolumeFlash` list (no Bevy `PointLight`s) | `round26/3-plan`, `75e3310e`, `97ce1186` | `[IMPLEMENTED]` (`1.53 ms` Job 93) |
| Reverse-cost smoke occlusion culling (`64×36` `z_opaque` or CPU `128²` grid culling hidden ships/men/shadows/rain/sea) | `R13` #6, `R14` Q4 | `[UNTRIED-PRIOR]` |
| `128²` 4-moment MBOIT (or cloud-map channel) smoke shadows + `gleam.wesl` 1-tap smoke/flash deck reflection | `r19/2-smoke`, `R13` #6 | `[UNTRIED-PRIOR]` |
| 3-regime smoke (6-way port stamps → `256²×2` wind blanket w/ 3×3 flash diffusion → `320×180` inside-cloud) OR `4 KB` *Ghost of Tsushima* 128-vorticle field + SDF wrap | `r19/2-smoke`, `R12` #11, `R13` #6, `r26/1` | `[SHELVED/RESCUABLE]` |
| Real-Time Neural Six-Way Lightmaps (`arXiv:2604.03748v1`) + `Smolder` MBI | `R4` #6 | `[UNTRIED-PRIOR]` |
| Contrast-gated non-fullscreen rain (vertex-collapse drops over bright sky via `54×30` bloom luma map + hardware Early-Z `R8` mask) / camera-locked concentric rain cylinders against `roofs.rs` | `SWINGS` #10, `R11` #2 | `[UNTRIED-PRIOR]` |
| Unified GPU particle & radix-sort compute pipeline (65k spray/splinters/sparks/embers, zero Jolt bodies, 2.5D deck bounce) | `SPEED-IDEAS` R15, `R5` #C1, `R12` #11, `raysynapse` #4 | `[UNTRIED-PRIOR]` |

### 4.5 Characters, Crowds, Animation, Skin & Hair
| Prior Idea / Mechanism | Origin | Status |
|---|---|---|
| Coarser far men + 1.4× earlier LOD, standing-still physics `rest.rs`, frustum & behind-planks `walls.rs` resting, `aside.rs` joint/mesh detach, `skins.rs` used-bone compaction, 30/15 Hz small-men anim, lamp-reach wakeup fix | `night/speed`, `76dd73ee` | `[IMPLEMENTED]` |
| 1-draw GPU Bone-Palette / EA Pose-History VAT (`~0.5–1.5 MB` `f16`) + 32-bit DNA combinatorial variety (height/build/dyes/hats) + analytical capsule contact shadows | `SWINGS` #6, `R4` #9, `R6` §6, `R12` #4, `SPEED-IDEAS:327` | `[SHELVED/RESCUABLE]` |
| 3-tier crowd (Tier A `<12 m` rigged; Tier B `12–90 m` 1.2k-tri solid-hair VAT + 2D deck continuum; Tier C `>90 m` baked into ship parallax cards / timer-only gun crew) | `SPEED-IDEAS:62`, `R12` #4 | `[UNTRIED-PRIOR]` |
| `CurveCodec 2` skeleton-agnostic animation compression (`0.22–0.37×` ACL); `Nobody` cheap WGSL eye/skin tricks; Penner pre-integrated skin SSS + 3-layer beard cards + `AlphaToCoverage` mip-cutoff fix; Hashed Alpha Testing (Wyman 2017) + prepass-only `discard` (`DepthCompare::Equal` main pass for `hair`/`strand`) | `R4` #9, `face-and-perf`, `R12` #1, `SWINGS` #11, `characters-and-motion` | `[UNTRIED-PRIOR]` |
| Fix `person.rs` / `scene.rs` `O(N²)` name scans + `gaze.rs` descendant walks/allocs + `Model::load_person` `RENDER_WORLD`-only UMA dedup | `R4` §1.1, `R12` §0/#4/#12 | `[UNTRIED-PRIOR]` (verify on `HEAD`) |

### 4.6 Geometry, Materials, Destruction, Rigging & Open Worlds
| Prior Idea / Mechanism | Origin | Status |
|---|---|---|
| Load-time vertex cache reordering (`reuse.rs`), CPU draw grouping `NoIndirectDrawing` (`draws.rs`), `128³` 3D noise tex, `16×4×16` wet-place binning | `night/speed` | `[IMPLEMENTED]` |
| `64³` RGBA8 packed 4-scale 3D noise + analytical `folds()` + rope skip + weather-specialized micro-shaders + 4-ch weathering masks + GTA VI power-sharpened height blend & SPX/PXM parallax | `r19/1` #5, `R5` #E, `R14` #4, `gta6-ground`, `asset-qa` | `[SHELVED/RESCUABLE]` |
| `#[bindless]` `Surface` + `ASTC 5×5 / 6×6 / 8×8` fix (`scene.rs:203` BC7 bypass!) + shared `Texture2DArray` + Base/Hero NVMe `F_NOCACHE` streaming (`5.5 GB → 1.0 GB` for 10 unique ships) | `R4` #7, `R11` #3, `R12` #12 | `[UNTRIED-PRIOR]` |
| Round-robin live-cached 2.5D parallax ship cards (`24 MB` shared atlas, 1 ship/frame) + `360°` 10 Hz Horizon Cyclorama + `SmartImposter` / `RiLoD` reshadable octahedral impostors + `Interior Mapping` cardboard windows | `SWINGS` #5/#6, `R5` #D, `R11` #3 | `[UNTRIED-PRIOR]` |
| `12-byte` quantized vertices (`u16×3` pos + `snorm8×2` oct normal + `f16×2` UV); GPU-driven `clusterlod` meshlet DAG (`s8` cone cull + run-merged `multi_draw_indirect`); `Aokana` shallow `256³` SVDAG + GPU procedural foliage scatter; `ALICE-SDF` recipe worlds; Quake room `PVS` bitsets | `R4` #2, `R5` #G, `R6-Paradigm` §1/3/4 | `[UNTRIED-PRIOR]` |
| Distance-adaptive rigging collapse (10-op `f16` ribbon `<25 m`, 48-tri alpha-blended shroud cards `>25 m`, excluded from mirror/far shadows) + 1-draw 4–6 mode PCA/Fourier cloth sails + `u64` tear bitmask + 2-capsule mast projection | `SWINGS` #12, `R11` Q3, `R12` #10 | `[UNTRIED-PRIOR]` |
| Destruction: merged-hull `u64`/UV breach bitmask + local 2 m fracture cluster / *Breaking Good* fracture modes + `SmallVec` lazy orthotropic scars + analytical Kelvinlets (`O(1)` dent/bend) + 16-mode modal subspaces (driving physics + sound!) + rigid-cluster welding + `O(1)` load-bearing connectivity graph + pre-baked impulse-warped shatter micro-library | `SWINGS` #12, `R4` #4, `R5` #C, `R12` #11, `r18/2-breaking` | `[UNTRIED-PRIOR]` |
| `FastAtlas` dynamic UV repacking; raw 3D Gaussian Splatting (248 B + 9-pass sort + baked SH); NVIDIA NTC / generalized neural texture upscaling (license/ALU caution); Apple7 HW Mesh ICB (unsupported on Apple7/8); Bevy `MeshletPlugin` (`TEXTURE_INT64_ATOMIC` missing on Apple7) | `R2`, `R11` Q3, `R12` §0, `SCRAPS` | `[KILLED/NARROWED]` |

### 4.7 Post-Processing, Upscaling, AA & Apple7 TBDR Hardware
| Prior Idea / Mechanism | Origin | Status |
|---|---|---|
| 44% internal pixel share + `join.rs` temporal enlarger; full-screen `MostDots::WINDOW` Retina cap; `glow.wesl` & `smooth.wesl` swaps | `night/speed`, `5ed7bf31` | `[IMPLEMENTED]` |
| `join.wesl` surgical fixes (`trust>0`, 5-tap `+`, 0 `exp()`, drop 2 redundant loads, drop `59 MB` `nearest` MRT, delete `veil_before` `codes[9]` spill, `DebandDither::Disabled`, Bloom `max_mip 256` + 1-tap final up, `finish` 1-hash/1-sqrt) | `r17/1-end-of-picture`, `R14` #3 | `[UNTRIED-PRIOR]` |
| Split-path Fragment SGSR v2 + `8×8` `V_tile` perceptual classifier (`alpha=3.0` rope/face lock) + 44% Dual-Kawase bloom + analytical AgX + direct-to-swapchain (`CAMetalLayer` Direct-to-Display) | `R13` #2, `R14` #3 & Q5 | `[UNTRIED-PRIOR]` |
| Direct `objc2-metal-fx` `MTLFXTemporalScaler` (main camera only) + optional `MTLFXFrameInterpolator` (Mode C, `inflight<=1`) | `SPEED-IDEAS` #1/#10, `R11` Q2, `R12` #5 | `[SHELVED/RESCUABLE]` |
| Strip unused `STORAGE_BINDING` / `view_formats` (Apple7 lossless compression `+18–41%`), fix `wgpu#9123` staging `MTLBuffer` storm, XNU `TASK_OVERRIDE_QOS_POLICY`, depth-only prepass (drop `Normal`/`Motion` prepasses & depth copy), `StoreOp::Discard` depth, Metal `MTLRasterizationRateMap` (VRR) | `R4` #7, `R10`, `R12` #1, `R13` #3, `SWINGS` #1–#2 | `[SHELVED/RESCUABLE]` |
| Valve checkered radial-density stencil masking (`US10311540B2` patent); 2× MSAA checkerboard; 1D horizontal anamorphic; `YCbCr 4:2:0` forward shading; naive 3×-tonemap `OneLastStep` | `R2`, `R13` Q3, `SCRAPS`, `r17/1` | `[KILLED/PATENT]` |

### 4.8 Physics, Simulation, Audio, AI & Perceptual Governors
| Prior Idea / Mechanism | Origin | Status |
|---|---|---|
| Background async sim thread (`ahead.rs`); standing-still crew `rest.rs` | `night/speed` | `[IMPLEMENTED]` |
| `buoyancy.rs` 1-solve warm-start + upright single-sample + `1e-4 m` Newton + skip short chop + naval strip-theory / 6-DOF RAO far tier | `face-and-perf` #4, `R4` §1.1, `SWINGS` #8, `R12` #4 | `[UNTRIED-PRIOR]` |
| Static ship-local physics frames (`a_eff`, unlocks `VELOCITY_STEPS=10` & `manifold_reduction=true`) + 2D Continuum Crowds + on-demand Jolt promotion + Bubble of Truth + 5-clock / 0 Hz event-driven min-heap scheduler + `u64` bitboard cellular sim + 4-layer 2.5D world stack (generalizing `roofs.rs`) | `SWINGS` #7, `R4` #8, `R5` #A/#C, `UNIFY` | `[UNTRIED-PRIOR]` |
| `Contacts::update` scratch-buffer reuse (kills 5 heap allocs/step) + multi-core deterministic Jolt/crew stepping + off-sync crew stepping (`LATER.md:83`) + Koopman/POD/Gautschi exponential integrators + Cyclic Reality Memoization | `face-and-perf` #5, `R6-Paradigm` §3/5, `LATER.md:83` | `[UNTRIED-PRIOR]` |
| Reciprocal Wave-Field Acoustics (`Triton` + `O(portals)` dynamic breaches = **free `O(1)` AI geodesic pathfinding!**) + MP3 Psychoacoustic Masking Culler & Source Clustering (`Tsingos RR-4734`) + `BubbleGym` / `WaveBlender` physics sound surrogates | `R4` #5, `R5` #B3 | `[UNTRIED-PRIOR]` |
| Squad-as-One-Brain tactical AI + Statistical Off-Screen World stock-flow sim | `R5` #F1, `SPEED-IDEAS:62` | `[UNTRIED-PRIOR]` |
| `PercepTune` (`ΔJOD/Δms`) offline AI shader superoptimizer + Live `L14` MCKP Perceptual Frame Governor (`StelaCSF` haze/velocity/luminance/flash masking + hysteresis) + `Cantory 2026` phase-shifted peripheral Gabor noise + Change-Blindness Flash GC + Audio-Leads-Vision cross-modal masking + Whole-Game LTO | `SWINGS` #4/#5, `R4` #3, `R5` #B2/#G2, `R6` §6–7, `R12` #2 | `[UNTRIED-PRIOR]` |
| `Single-Field` sparse SDF/material brick replacing 7 duplicate worlds; `eng-neural-shader` (`Apple7 simdgroup_matrix` + DX12 SM 6.10 MMA); 3-processor async ANE offload (`<=2 MB` SRAM) | `R4` #3, `R6-Paradigm` §1–2, `R12` #5 | `[SHELVED/RESCUABLE]` |
