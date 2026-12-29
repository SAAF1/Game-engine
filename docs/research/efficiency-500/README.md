# 500 Critic-Vetted Engine Efficiency Ideas (`E001`–`E500`)

> **Baseline:** `claude/relaxed-mccarthy-flg182` (`543499b7`) · **Real Mac Ground Truth:** Apple M1 Pro (16 GPU cores, Apple7 TBDR, 200 GB/s, 16 GiB UMA, `2560×1440` drawn at `1707×960` / 44%, Jobs 1–97) & RTX 4090 (4K 60+ fps) · **Stack:** Rust 1.97.1, Bevy `=0.20.1`, `wgpu`/`naga` `=30.0.2`, `oxijolt =2.0.1+jolt-5.7.0`.

This research tree delivers **500 non-overlapping, source-grounded, Fresh-Critic-vetted efficiency optimizations (`E001`–`E500`)** spanning every active runtime subsystem of the engine — designed for **progressive disclosure** so both `@saaf1` and AI implementation agents can scan in minutes and load only the exact subsystem file they need.

---

## Executive Scorecard (100% Machine-Verified)

| Metric | Count | Share / Notes |
|---|---:|---|
| **Total Raw Candidates Evaluated** | **722** | 700 initial (70 × 10 domains) + 22 targeted replenishment |
| **Final Critic-Approved Ideas (`E001`–`E500`)** | **500** | **`200` `SURVIVE` (40.0%)** + **`300` `SALVAGE` (60.0%)** — every salvage fix merged directly into its entry |
| **Fresh-Critic Rejected (`GRAVEYARD.md` §1)** | **120** | 16.6% killed for false premises, hardware limits, Apple7 dead ends, or empirical falsification (e.g., SVD on `ahead.webp`) |
| **Cross-Domain Alternatives (`ALTERNATIVE-OPTIONS-AND-COMPETING-GROUPS.md`)** | **65** | Preserved side-by-side with canonical `E###` owners (plus 21 intra-domain competing-technique menus inside `E001`–`E500`) so different techniques for the same goal can be benchmarked without double-counting |
| **Verified Reserve Bench (`GRAVEYARD.md` §3)** | **37** | Critic-approved overflow kept available if engineers want extra options |
| **Provenance Mix (within 500)** | — | **`159` `[NEW-CODE-AUDIT]`** · **`116` `[NEW-LITERATURE]`** · **`112` `[NEW-CROSS-DOMAIN]`** · **`73` `[PRIOR-EVOLVED]`** · **`40` `[RESCUED]`** |
| **Confidence Tiers (within 500)** | — | **`278` Proven / Safe** · **`170` Strong Bet** · **`52` Big Swing (Experimental)** (every Big Swing has a 1-day falsification test) |
| **ADR Compliance (within 500)** | — | **483 (96.6%) 100% ADR-compliant** · **`17` (3.4%) `[ADR-CHALLENGE]`** indexed in [`ADR-CHALLENGES.md`](./ADR-CHALLENGES.md) |
| **Bonus Future M4–M6 & Tooling Ideas** | **40** | Separate non-counted [`FUTURE-M4-M6-AND-TOOLING.md`](./FUTURE-M4-M6-AND-TOOLING.md) (`F01`–`F40`) |

---

## Progressive Reading Guide (Start Here)

Do **not** load all 10 domain files into context at once (~1.7 MB total). Follow this 3-tier progressive path:

| Step | File | Read Time / Size | Purpose |
|---:|---|---|---|
| **1** | **[`TOP-50-BIG-SWINGS.md`](./TOP-50-BIG-SWINGS.md)** | 5 min (~16 KB) | **Start here:** Top 25 immediate wins, Top 25 unorthodox Big Swings, `@saaf1` blob-fluid rescue synthesis, & 5 non-double-counted M1 Pro / 4090 / UMA roadmaps |
| **2** | **[`INDEX.md`](./INDEX.md)** | Skim/Grep (~115 KB) | Complete 500-row compact table (`E001`–`E500`) with clickable links directly to each entry's `#anchor` |
| **3** | **[`domains/01`–`10`](./INDEX.md#jump-by-domain)** | Load 1 file (~160 KB) | Open ONLY the domain you are implementing; each starts with a 50-row table + Competing Groups so you never double-count |
| **Ref** | **[`00-ENGINE-AUDIT.md`](./00-ENGINE-AUDIT.md)** | Reference (47 KB) | Forensic 10-subsystem source-code audit of live `claude/relaxed-mccarthy-flg182` bottlenecks & verified bugs |
| **Ref** | **[`PRIOR-AUDIT-AND-RESCUES.md`](./PRIOR-AUDIT-AND-RESCUES.md)** | Reference (92 KB) | Audit of all prior brainstorms (`SPEED-IDEAS.md`, `ROUND1–26`, PRs `#44`–`#153`), 27 already-landed items, 9 dead ends, & 16 rescue blueprints |
| **Ref** | **[`ALTERNATIVE-OPTIONS-AND-COMPETING-GROUPS.md`](./ALTERNATIVE-OPTIONS-AND-COMPETING-GROUPS.md)** | Reference (~34 KB) | Side-by-side **Competing Technique Menus** (21 intra-domain groups inside `E001`–`E500` + 65 preserved cross-domain fallback angles + 6 shared primitives), explicitly labeled *likely duplicative — benchmark & pick one* |
| **Ref** | **[`CROSS-DISCIPLINARY-INDEX.md`](./CROSS-DISCIPLINARY-INDEX.md)** | Reference (~30 KB) | All **112 `[NEW-CROSS-DOMAIN]`** techniques grouped across 9 non-gaming scientific & engineering disciplines |
| **Ref** | **[`ADR-CHALLENGES.md`](./ADR-CHALLENGES.md)** | Reference (~14 KB) | All **17 `[ADR-CHALLENGE]`** proposals with exact clauses challenged and safe guardrails for `@saaf1` review |
| **Ref** | **[`GRAVEYARD.md`](./GRAVEYARD.md)** | Reference (67 KB) | All **120 Critic-killed** dead ends (+ 37 verified reserve overflow) so nobody repeats disproved ideas |
| **Ref** | **[`METHODOLOGY.md`](./METHODOLOGY.md)** | Reference (13 KB) | Hardware baselines, M1 Pro Jobs 80–97 ceilings, notable efficiency bar, `[M]`/`[P]`/`[G]` labels, and Fresh-Critic protocol |
| **Bonus** | **[`FUTURE-M4-M6-AND-TOOLING.md`](./FUTURE-M4-M6-AND-TOOLING.md)** | Reference (~18 KB) | 40 non-counted future M4–M6 milestone & cooker/CI/Lavapipe efficiency ideas (`F01`–`F40`) |

---

## The 10 Runtime Domain Catalogs (`10 × 50 = 500`)

| Domain | Range | Catalog File | SURV / SALV | Standout Wins & Big Swings |
|---|---|---|---|---|
| **D01** — Atmosphere, Sky, Clouds & Fog | `E001–E050` | [`01-atmosphere-sky-clouds-fog.md`](./domains/01-atmosphere-sky-clouds-fog.md) | 22 / 28 | Rain-fog LUT (`E001`), froxel unification (`E002`), `512²` periodic cloud tile (`E003`), Radon exact `O(1)` ray integral (`E014`), Neural Clouds MLP (`E047`) |
| **D02** — Lighting, Shadows, GI & Reflections | `E051–E100` | [`02-lighting-shadows-gi-reflections.md`](./domains/02-lighting-shadows-gi-reflections.md) | 19 / 31 | 60 Hz rolling-ship basis GI (`E051`), `-85%` GI Y-padding (`E052`), 44% shadow mask (`E053`), Chandrasekhar `8→2` bounces (`E063`), 2-texel YCoCg probes (`E084`), SRC (`E096`), ReSTIR DI (`E097`) |
| **D03** — Ocean, Waves, Shore & Water Optics | `E101–E150` | [`03-ocean-waves-shore-optics.md`](./domains/03-ocean-waves-shore-optics.md) | 14 / 36 | Ring-major `ViewGrid` (`E101`), 25-op ocean BRDF (`E103`), `water.wesl` 4→1 shadow dedup (`E107`), `-288 MB` procedural ocean strips (`E108`), Crest clipmaps (`E112`), Wavelets (`E140`), JCGT 2026 Newton refractions (`E150`) |
| **D04** — Loose Water, Splashes & Wetness | `E151–E200` | [`04-loose-water-splashes-wetness.md`](./domains/04-loose-water-splashes-wetness.md) | 23 / 27 | 1/3-res edge-repaired skin (`E151`), 8-station `film.rs:soak` (`E152`), 12.5 cm SWE + airborne fusion (`E153`), 24k GPU spray (`E154`), Water-Bones (`E173`), Cosserat clumps (`E174`), Microfluidics PDE (`E167`), POD-MOR (`E189`) |
| **D05** — Smoke, Fire, Particles & Volumetrics | `E201–E250` | [`05-smoke-fire-particles-volumetrics.md`](./domains/05-smoke-fire-particles-volumetrics.md) | 12 / 38 | `flashes.rs:50` `spare` bug fix (`E201`), reverse-cost `64×36` smoke occlusion (`E202`), 2-pass DOM self-shadow (`E203`), `ASTC 6×6` (`E205`), Barten CSF behind-smoke (`E206`), *Smolder* MBOIT (`E207`), Pasquill-Gifford plumes (`E215`) |
| **D06** — Surfaces, Materials, Geometry & Ships | `E251–E300` | [`06-surfaces-materials-geometry-ships.md`](./domains/06-surfaces-materials-geometry-ships.md) | 21 / 29 | Overcast `shadow_maps_enabled` LOD bug (`E251`), `scene.rs:205` ASTC bypass (`E252`), tint-variant collapse (`E253`), delete `from_above()` double-PBR (`E256`), Wang-tile `untile` (`E272`), Meshlets (`E296`), VisBuffer (`E297`) |
| **D07** — Characters, Faces, Hair & Crowds | `E301–E350` | [`07-characters-faces-hair-crowds.md`](./domains/07-characters-faces-hair-crowds.md) | 25 / 25 | Single-draw ship-local BAT (`E301`), pooled `SkeletonRig` arena (`E302`), staggered kinematics (`E303`), Johansson 16-bone (`E304`), GPU Hi-Z crowd cull (`E307`), Eusocial squads (`E312`), HPG 2026 Tet-Cages (`E347`) |
| **D08** — Upscaling, TAA, Post, TBDR & Governor | `E351–E400` | [`08-upscaling-taa-post-tbdr-governor.md`](./domains/08-upscaling-taa-post-tbdr-governor.md) | 12 / 38 | `Quality::Low` 2.25× bug fix (`E351`), depth-only prepass + MRT MVs (`E353`/`E354`), `MTLFXTemporalScaler` (`E355`), engine-wide `enable f16;` (`E359`), Kalman+MPC ProMotion (`E364`), RC thermal observer (`E372`), VRR + *Cantory 2026* (`E397`/`E400`) |
| **D09** — Physics, Buoyancy, Simulation & Env | `E401–E450` | [`09-physics-buoyancy-sim-env.md`](./domains/09-physics-buoyancy-sim-env.md) | 23 / 27 | Tier-0/1 crew physics (`E401`), cached `Shape` + `touchdown()` (`E402`), 3D box-plane buoyancy & capsize (`E403`), `run_loose` overlap (`E405`), multi-core Jolt walkers (`E406`), `MutableCompound` fracture (`E412`), Remez math (`E430`), Koopman (`E449`), Craig-Bampton FEA (`E450`) |
| **D10** — Audio, Memory, Streaming & Framegraph | `E451–E500` | [`10-audio-memory-streaming-framegraph.md`](./domains/10-audio-memory-streaming-framegraph.md) | 29 / 21 | 1-step live `Ahead` sim (`E451`), `queue.write_texture` (`E452`), `FrameUniformArena` (`E453`), `ThingIndex` (`E454`), `mimalloc`+Thin-LTO (`E455`), Coffman-Graham `SceneSet::Draw` DAG (`E456`), `MAIN_WORLD` eviction (`E460`), `O(1)` limiter (`E481`), Sabine-Eyring RT60 (`E495`) |

---

## Headline Bugs & Hidden Waste Discovered Directly in Live Code

Beyond literature and cross-disciplinary breakthroughs, the code audit + Fresh Critics caught high-impact live bugs already costing milliseconds and hundreds of megabytes on `claude/relaxed-mccarthy-flg182`:

1. **Inverted `Quality::Low` ([`E351`](./domains/08-upscaling-taa-post-tbdr-governor.md#e351-replace-qualitylow-100-res-3-pass-smaa-with-drawnshare067-fast-temporal-lite-upscale-m2-gate-3-60-fps-plain-m1-win)):** `sea.look.ron:25` disables `DrawnShare` on `Low`, shading **2.25× more pixels** than `Medium` (`-3.0 to -5.5 ms` GPU fix!).
2. **Overcast Multi-LOD Bug ([`E251`](./domains/06-surfaces-materials-geometry-ships.md#e251-overcast-shadow_maps_enabled-filter-cascade-intersection-multi-lod-activation-fix)):** `models.rs:411` queries `&CascadeShadowConfig` without checking `DirectionalLight.shadow_maps_enabled`, keeping 3–4 LODs simultaneously active on every ship and 676+ sailors even in Overcast (`-0.8 to -2.2 ms` CPU!).
3. **`smoke/flashes.rs:50` Double-Lighting Bug ([`E201`](./domains/05-smoke-fire-particles-volumetrics.md#e201-fix-flashesrs-spare-zeroing-bug-filter-lamps-out-of-scene-flashes-buffer)):** Hardcoding `f.candelas.extend(0.0)` wipes `spare`, defeating `flash.spare > 0.5` early-outs and double-lighting every surface/froxel with every `PointLight`!
4. **Apple Silicon ASTC Bypass ([`E252`](./domains/06-surfaces-materials-geometry-ships.md#e252-fix-sceners205-astc-bypass-direct-astcenc-mixed-astc-5566-bc5-half-res-orm)):** `scene.rs:205` checks `BC` first (true on Apple Silicon!), skipping `.astc.glb` completely (`-160 to -240 MB` VRAM!).
5. **85% Zero-Padded 3D GI Volumes ([`E052`](./domains/02-lighting-shadows-gi-reflections.md#e052-tight-per-room-gi-shelf-atlas-2-voxel-per-texel-labels-inside-the-single-rgba16float-volume)):** `eng-light/src/lit.rs:547-564` pads 24 rooms of `points.y` to `labels.y`, wasting **`60–110 MB` VRAM per ship**.
6. **Per-Frame Rain Texture/Bind-Group Destruction ([`E452`](./domains/10-audio-memory-streaming-framegraph.md#e452-direct-queuewrite_texture-persistent-buffers-replacing-assetsimage-assetsshaderbuffer-destruction-storms)):** `wet.rs:279` mutates `since = time % 3600.0` every rainy frame, triggering full fleet `SurfaceMaterial` `BindGroup` rebuilds 60×/sec!
7. **`cinema/beams.wesl:206` Unbroken Dust Loop ([`E228`](./domains/05-smoke-fire-particles-volumetrics.md#e228-distance-bounded-loop-early-break-in-indoor-dust-motes-cinemabeamsweslspecks)/[`E222`](./domains/05-smoke-fire-particles-volumetrics.md#e222-replace-full-res-36-step-raymarched-dust-motes-beamsweslspecks-with-instanced-motes)):** Uses `continue` instead of `break` past `solid`, wasting 36-step full-res raymarches.
8. **3× Invariant `beside()` Loop & `384k` Lock/s Poller ([`E407`](./domains/09-physics-buoyancy-sim-env.md#e407-single-snapshot-characterwalk-active-contact-reuse-hoisted-beside-loop-bug-fix-shared-hullupcache), [`E474`](./domains/10-audio-memory-streaming-framegraph.md#e474-gate-modelsrscheck_status-after-ready-u8-bitmask-cached-find_parts-killing-384k-assetserver-lockss)):** `character.rs:653-657` re-evaluates invariant `self.beside(world)?` 3×/tick, and `models.rs:279` polls `AssetServer` forever after `Ready`!
9. **Missing `[profile.release]` LTO ([`E455`](./domains/10-audio-memory-streaming-framegraph.md#e455-lock-free-thread-local-global-allocator-mimalloc-workspace-profilerelease-thin-lto-tuning)):** Root `Cargo.toml` compiles release & Mac benchmark binaries with `lto = false` and uninlined `eng_core::Pose` hot methods (`-0.6 to -1.6 ms` CPU!).
10. **Empirical False-Positive Kills (`GRAVEYARD.md`):** Fresh Critics caught & killed broken proposals before anyone wasted days implementing them — including direct 6×6 SVD on `ahead.webp`/`behind.webp` disproving 3-channel PCA smoke (`D05-59`: only 83.6% variance), proving interactive `gleam` already runs 1 ray/px, catching `shore.rs NEVER=1e6` `f16` overflow, catching `lit.wesl:49` constant `z=0.5` occlusion traps, and respecting Apple7 Job 45's failed swapchain uber-pass!
