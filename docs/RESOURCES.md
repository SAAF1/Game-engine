# Resources to come back to

Tools and projects from outside that we looked at and don't use yet. Each entry says what for, when and what to check first. Something moves out of here through a decision in [`decisions/`](./decisions/README.md).

## MapSynth
- **Where:** <https://github.com/xirtus/mapsynth>, looked at on 2026-12-26 (docs, sample pictures, part of the code; nothing was run).
- **What:** a Rust library that grows surfaces from math instead of photos: rock, bark, soil, snow, cloth, wood, brick. Tiny files, tileable, a new variant for each seed. Shader versions in WGSL for some.
- **Best use for us:** [Milestone 5](./specs/OUTLINE-M4-M6.md#5-breaking-things-and-crew). Its solid materials are worked out at any point *inside* a piece, so a snapped mast or plank shows real grain and a real break. Photo scans can't do that.
- **Also:** small downloads for a browser version, footprints and ruts in soft ground, snow, carpets and carved stone for other games.
- **Not for now:** up close our photo scans look more real, and its README says so too. It does nothing for water, light or faces.
- **License:** MPL-2.0. Fine in a closed game, but changes to its own files must be published with it. New to us, so it needs a yes from `@saaf1`.
- **First test:** one broken oak plank beside a photo, at 1 m and at 30 cm.
- **Risks:** about a week old, nearly all by one author. Pin a commit.

## Afterlight: how a photoreal browser room was built with AI
- **Where:** [the post](https://developers.openai.com/blog/building-afterlight-with-astra) and [its guide to building games](https://developers.openai.com/blog/how-to-build-games-with-astra), read in full on 2026-12-26. No source code.
- **What:** an abandoned swimming pool to walk through. Bounced light is worked out beforehand and stored, so the sun can't move. Ours can, so we can't copy that part.
- **Take for [Milestone 2](./specs/SPEC-M2-one-breathtaking-scene.md):**
  - Bounced light shows the detail in shaded walls. Our own [trial](https://github.com/SAAF1/Game-engine/blob/m2/l5-light-trial/collab/tasks/TASK-L5-light-trial.md) works on a rolling ship, but is too slow and leaks below deck.
  - Wear follows a cause: rust under iron, streaks where rain runs down, green at the waterline.
  - No shine in color textures. The shader decides where the shine goes.
  - A flicker test: two pictures from nearly the same spot must be nearly the same.
  - Feedback from walking around finds faults that stills hide.

## 3D soundscapes & closed-loop audio QA (OpenAI audio blog)
- **Where:** [How to make your 3D worlds sound better](https://developers.openai.com/blog/how-to-make-your-3d-worlds-sound-better), read in full on 2026-12-30. No source code.
- **Take for [G6 Sound](./specs/SPEC-M3-any-game.md#jobs) (`crates/eng-audio`) and game audio authoring:**
  - **Dry, isolated mono source clips:** prompt/author foley with no room reverb or background noise so `eng-audio` owns room convolution, hatch/wall occlusion, and HRTF binaural placement.
  - **Closed-loop listen-and-retry QA:** let an audio-understanding model listen to generated clips (and to G6's rendered-to-file audio checks) to catch silent takes, loop seams, or wrong mood.
  - **Separate layers + dynamic ducking:** keep rain, wind, thunder and impacts on separate layers, and dip ambient wind/rain slightly before a thunderclap or blast so transients punch through.
  - **Waterline transition (~8 cm):** crossfade surface vs. underwater ambience + low-pass muffle over a narrow band around ear height, with dedicated dive-under and surface-break clips.

## SFX Kit (CC0 UI, starter foley & agent-native sound metadata)
- **Where:** <https://github.com/wyzowl/sfx-kit> (320 WAVs, 48 kHz 24-bit, 67 MB), read on 2026-12-30.
- **What:** original CC0 sound effects (36 interface clicks/toggles, 28 notifications, 12 impacts, 12 mechanical latches/locks, 12 wood/glass/fabric foley, bells, coins, hits/booms) paired with `sounds.json` (`use_for`, `avoid_for`, exact `sync.at` impact timestamp, matched loudness, `under_voiceover_db`) and `analysis.json`.
- **Best use for us:** [G7 Menus and settings](./specs/SPEC-M3-any-game.md#jobs) UI sounds, [G6 Sound](./specs/SPEC-M3-any-game.md#jobs) starter test clips for spatial placement and wall muffling, and `sounds.json` (`sync.at` + loudness metadata) as a clean text-first schema reference for `crates/eng-audio`.
- **Not for:** realistic ocean/ship/footstep/cannon/weather foley (still need dedicated foley or generated dry mono clips).
- **License:** **CC0 1.0** (safe to commit directly into public `SAAF1/Game-engine` and commercial games).

## Poly Haven's finished models
- **Where:** <https://polyhaven.com/models>, 522 models on 2026-12-26, all [CC0](https://polyhaven.com/license). We already use its skies and surfaces.
- **What fits us:** `ship_pinnace`, `dutch_ship_large_01`, `dutch_ship_large_02`, `dutch_ship_medium`, `cannon_01`, `coast_rocks_01` to `05`, `coast_land_rocks_02` to `04`, `coastal_cliff_01` to `04`, `modular_wooden_pier`, barrels, crates, lanterns, buckets, a treasure chest, grass and shrubs.
- **Tried:** `ship_pinnace` (168,317 faces, 61 MB with 2K textures) in Blender, beside our own ship in the same light. Up close it has far more detail. Not tried in the engine.
- **Watch out for:** the scanned rocks have 1 to 3 million faces and need simpler copies. The ships need collision shapes and detail levels from the cooker.

## Four tools for moving characters
Project pages read on 2026-12-27 (and updated 2026-12-30/31), nothing was run. For [animation (G5)](./specs/SPEC-M3-any-game.md#jobs), when it starts.
- **[Ajian Motion](https://github.com/Ajian-Motion/ajian-motion): MIT upgrade over Gait Motion (added 2026-12-31).** Headless Python CLI (`motion.py`, NumPy + SciPy, v6.4.0) that procedurally generates 51-joint human motion — curved walks/runs/sprints with pace changes, turns, weight shifts, lifts, and timed gestures — exports BVH/JSON (feed into Neko Animator for retargeting), and runs `motion.py --check` against floor/gravity. **License hygiene:** engine, scripts, and generated motion data are **MIT**, while the bundled Ajian AC02 character in release ZIPs is **non-commercial** (use only the MIT source repo / skeleton-only mode, never the character files). **Actively and rapidly improved — check the source repo occasionally for free upgrades.**
- **[Gait Motion](https://github.com/na-bey/gait-motion): simpler fallback.** Plain Python that makes walking, running and the change between them as BVH files, without recorded people. MIT. It has a skeleton of its own, so its motion must be fitted to our man. No climbing, fighting or rope work. Very new: 2 commits. First test: its walk on our man, beside the walk we have.
- **[Conceptual Smooth Rigging](https://github.com/gokayfem/conceptual-smooth-rigging): MIT (added 2026-12-30).** A hand stays planted while a body vaults over a wall, and Blender scripts check for skin that collapses or bends badly. Useful for joint-deformation QA in [`tools/characters`](../tools/characters/README.md#checks) (`man.check`) and its contact-first workflow (nail the hardest 4–8 s of rail/rope contact and weight transfer first, then extend outward). Blender-only, so complementary to Neko Animator and Karada Pose.
- **[Scenario's Blender plugin](https://github.com/scenario-labs/blender-plugin): no.** Needs an account and paid credits, and its page doesn't mention motion.
- **[Motion Lab](https://patch.gg/blendi/motion-lab): not read,** our network blocks it. Said to be a dragon with 17 animations for Three.js.

## Jev and its open copies: models that only choose
Model pages read on 2026-12-27 (updated 2026-12-31 with `gemini-decision-2`), nothing was run. For [crews with minds of their own](./LATER.md#sailors-who-decide-for-themselves), Milestone 5.
- **What:** give it a situation (text, or multimodal context) and a list of options. It returns calibrated probabilities for each option in one pass, without generating output text.
- **#1 cloud API option: Gemini Decision 2 (`gemini-decision-2`, released Dec 15, 2026).** Available in Google AI Studio (free prototyping tier) and Vertex AI.
  - **Speed & cost:** **120–170 ms** end-to-end (123 ms median on Artificial Analysis Decision Index, score 79), **$0.10 per 1M input tokens**, **$0 output tokens** (no output or thinking-token fees), and **shared input is billed once per request** even when evaluating up to **1,000 typed questions** (`noul` yes/no, `choice` 2–255 options, `score` 2–255 rubric levels) in a single call. Native multimodal input up to 262K tokens (text, images, audio, video). *(Note: context caching and Batch API are not supported on this model.)*
  - **Zero M1 Pro overhead:** uses 0% local GPU/RAM, so it never competes with 60 fps rendering on Mac.
  - **Recommended 3-tier event-driven batched pattern (cuts cost ~100×):**
    1. **Tier 1 (Local Rust, 0 ms, $0):** instant reflexes, movement, combat execution, and blocking illegal actions.
    2. **Tier 2 (Event-driven batched `gemini-decision-2`, ~120–170 ms async, ~$0.015–$0.04/hour):** never poll on a timer and never send chat history. Fire only on **meaningful interrupts** (explosion, breach, new order, flank threat, morale shock, goal finished) batched into 1–2s ticks. Send one shared ~200-token battle/scene card (paid once) + tiny ~30-token micro-cards per interrupted NPC (role, health/morale, current job, 4–8 Rust-filtered legal options).
    3. **Tier 3 (Local rules, 0 ms, $0):** far/background crew and automatic offline fallback.
  - **Determinism & LAN (`ADR-010`):** sample the returned probability distribution with the simulation's seeded RNG and feed the chosen action through the recorded input door. Replays cost $0 (never re-query); in 2-player LAN only the Host calls the API.
- **The original Jev** isn't open: only through its maker's paid service.
- **#1 offline Mac option: [OmniJev/OneJev-0.8B](https://huggingface.co/OmniJev/OneJev-0.8B) (Apache-2.0, multimodal) + Core ML Neural Engine builds ([`1of2/onejev-0.8b-coreml-w8`](https://huggingface.co/1of2/onejev-0.8b-coreml-w8) / [`w16`](https://huggingface.co/1of2/onejev-0.8b-coreml-w16), Apache-2.0).** Multimodal 0.8B System One model (text + screenshots + video, Jev `/v1/systemone` format). The Core ML conversion runs 100% on the Mac's **Apple Neural Engine (ANE)** — zero GPU or CPU ops — so it doesn't compete with 60 fps Bevy/Metal rendering. Also watch **[`internlm/Intern-Decision-0.8B`](https://huggingface.co/internlm/Intern-Decision-0.8B)** (Apache-2.0, fast local 0.8B, `llama.cpp`/Ollama).
- **Other offline option: [Jev-Style-0.8B-Decision-v3](https://huggingface.co/chaoliangUNSW/Jev-Style-0.8B-Decision-v3).** Apache-2.0, 0.5 to 1.5 GB (text-only; superseded on Mac by `OneJev-0.8B` ANE if Core ML latency checks out).
- **[OpenJev](https://huggingface.co/openjev/openjev): no.** Non-commercial, and at least 15 GB.
- **[GARP](https://arxiv.org/html/2611.11064v1):** people in a game engine run by a small local model. It cuts more than 50 possible actions to at most 8 before asking, and picks at random when no answer comes. We'd fall back on rules instead.
- **Open-source capability building blocks (M5 & AI-native dev loop, added 2026-12-31):**
  - *Live Bevy 0.20 agentic debugging (BRP + MCP):* **[`dark-incorporated/bevy_fairy`](https://github.com/dark-incorporated/bevy_fairy)** (Apache-2.0) and **[`natepiano/bevy_brp`](https://github.com/natepiano/bevy_brp)** (check `Cargo.toml` license) — live ECS inspection, screenshots, and synthetic input injection for AI agents.
  - *Local "how" planners under a decision model's "what":* **[`victorb/dogoap`](https://github.com/victorb/dogoap)** (MIT, Rust GOAP) and **[`janhohenheim/bevy_bae`](https://github.com/janhohenheim/bevy_bae)** (Apache-2.0, Rust HTN) — auto-chain multi-step physical actions from affordances once a mind picks a goal.
  - *Beliefs, rumors & trust with deterministic replay:* **[`Maddy824/Rumourtown`](https://github.com/Maddy824/Rumourtown)** (MIT) — clean architecture reference for subjective beliefs, provenance, gossip, capped semantic AI calls, and offline fallback.
  - *Decision-gated agent memory:* **[`hindsightai/hindsight`](https://github.com/hindsightai/hindsight)** (MIT) — architecture reference for deciding what NPCs remember/forget without giant prompt logs.
  - *API / hesitation / index references (check licenses before copying code):* **[`Shearerbeard/jev-driver`](https://github.com/Shearerbeard/jev-driver)** (typed Rust derive-macro pattern), **[`GoogleCloudPlatform/dgem`](https://github.com/GoogleCloudPlatform/dgem)** (DiffusionGemma hesitation scores + calibration), and **[`AnotiaWang/awesome-decision-models`](https://github.com/AnotiaWang/awesome-decision-models)** (curated directory).
- **First test:** 200 written situations round one cannon. Compare `gemini-decision-2` (batched) vs `OneJev-0.8B` (ANE) vs twenty lines of rules on decision quality, latency, and cost.
- **Bigger picture / engine-wide unlocks:** see [Semantic Physics & Decision-Model Brainstorms](./CONSIDER-LATER.md#5-semantic-physics--decision-model-brainstorms-move-37) and [AI-Native Game Engine Brainstorms](./AI-NATIVE-ENGINE-BRAINSTORMS.md).

## Notes by Gemini: skies, ground, people, checking models, breaking
Written and prescreened by Gemini, read on 2026-12-29 and held against our code. We haven't read the sources themselves, so check each license before anything is used.

| From | What | Verdict |
|---|---|---|
| [RaySynapse](./references/raysynapse.md) | Sun, moon and stars by place and hour; the moon takes over the shadows after sunset | **Next**, with the changing hours in [SKY-PLAN](./specs/SKY-PLAN.md). Short math, so we write it ourselves |
| | Eyes that adapt: when to jump, when to slide | Ours slide below deck. Take the rule for a camera that cuts |
| | Its clouds, bounced light and fog | No. Gemini agrees that ours fit better |
| | Dry under a roof, sorted particles, crowds on the graphics chip | Later: weather, breaking, people |
| [Ground like GTA VI](./references/gta6-ground-and-surfaces.md) | Small shadows where things touch | Tried and dropped, see [LIGHT-PLAN](./specs/LIGHT-PLAN.md): shadow maps and corner shading do it already |
| | Wet things under a rail don't mirror the sky the rail hides | **Worth a try.** Ours darken by how closed a corner is, not by which side is closed |
| | Sharp borders between materials by height | Wet planks, chips and patina already work much like this. Take it for shores and soil |
| | Depth painted on flat stone and planks | Later, for stone walls and pebbles |
| [People and motion](./references/characters-and-motion.md) | Handcraft: 64 clips of two hands, among them pulling a rope | **First thing to try** when people start |
| | Mesh2Motion, Kimodo, the tricks for eyes and wet skin | Later, with people |
| | [Neko Animator](https://github.com/neko-legends/neko-animator): finds sliding or sinking feet, puts a movement on another skeleton, holds hands and feet in place, attaches GLB props, and exposes a headless MCP/CLI (`check` + `picture` contact sheets) | **First tool to try** for [G5 and gate 6](./specs/SPEC-M3-any-game.md#jobs). Verified MIT on 2026-12-30 |
| | Several photos vote on what is skin and what is hair, and show where they disagree | With the second person made from photos. A few lines of our own |
| | Show the judge each pair twice, sides swapped | **From now on,** in every blind comparison |
| | SuperReal's finely graded marks | Later. It needs paid access to a model |
| [Checking models, wear](./references/asset-qa-and-weathering.md) | Find faces the wrong way round, shells inside out and parts that hang in the air, before anyone looks at a picture | **Next in the cooker**, before [brick 4, breaking](./specs/ENGINE-PLAN.md#4-breaking). Gaps between parts belong to it: the thin line of light between deck and hull may be one |
| | Simpler copies judged by how many pixels they are off at the distance where they appear | Take it when we make simpler copies (and weight buried/hidden faces lower in QEM on static rocks and cliffs, not movable/breakable props). The cooker makes none today |
| | Four maps of wear: near the ground, in corners, on edges, where rain runs | Later, with the final ship models. Today there is one number for it |
| | Angelo itself, where these ideas come from | No code: GPL-3.0 |
| [Neural Clouds](./references/neural-clouds.md) | A tiny trained formula for light that bounces around in a cloud | Not for now: our clouds are painted beforehand, where the exact way costs nothing in the game. **First thing to try** if a game needs clouds that change shape or can be flown through |
| | Less glare when a cloud covers the sun | Have it: the sun's disk fades with the cloud's shadow |
| [Physika](https://github.com/voyager-so/physika), pull request 143 | Cuts a model into pieces beforehand and lists which piece touches which | To try in [brick 4](./specs/ENGINE-PLAN.md#4-breaking), for stone and for things without parts of their own. MIT or Apache-2.0, but its Blender part is GPL |
| | Its recorded smoke and fire | No: our own smoke is accepted |

## R3V: fast real-time volumetric fog caustics
- **Where:** [post](https://michaelmoroz.github.io/Fast-Real-Time-Volumetric-Fog-Caustics-R3V/) and [live GLSL water-caustics shaders](https://github.com/michaelmoroz/michaelmoroz.github.io/tree/master/r3v/water) (`bufferA`–`bufferD`, `common`, `image`), read on 2026-12-30 (nothing was run).
- **What:** a P3M-style split for sharp volumetric light beams and caustics in fog or water. A smooth polynomial kernel (radius 3 cells) goes into a world-space 3D voxel grid (which also acts as a bounce radiance cache), and the sharp residual (`1/h - K(h)`) plus the Gaussian beam core are integrated analytically along the camera ray within 3 cells. Deterministic — no Monte Carlo noise and no temporal reprojection.
- **Best use for us:** only if a game later wants **hero underwater volumetric caustic shafts** (sharp light sheets refracted by waves) where standard froxels blur them out.
- **Not for now:** too specialized and complex for our current 80–90%-for-10%-cost bar ([LATER](./LATER.md#water-and-smoke-again-with-a-much-better-model)). Needs explicit deterministic beam/prism tracing and 3-cell voxel binning; solid-angle beams for general lights are still unfinished, and world-space grids don't move with pitching ships. For sunbeams through a hatch or window into smoke, shadow-mapped froxels or simple light-shaft cones are far cheaper.
- **License:** blog repo has an MIT `LICENSE` (from its Jekyll template), but the shader files themselves have no header — treat as a math/algorithm reference and write our own WGSL/WESL if we ever use it.

## Fast AI 3D feedback loops (40x loop)
- **Where:** [reference note](./references/fast-ai-feedback-loops.md), from *"We made our AI's 3D feedback loop 40 times faster"* (read on 2026-12-30; concept/workflow only, no code).
- **What:** keep the checking/preview tool open, rebuild only the changed part, return numeric & structural checks (floating parts, gaps, bounds, rule failures) *before* rendering fixed-angle pictures, co-locate semantic rules in asset files, and fix tool docs/examples whenever an AI guesses wrong.
- **Best use for us:** [`tools/cooker`](../tools/cooker/README.md) (inline floating/gap checks + persistent preview), [G5 Animation](./specs/SPEC-M3-any-game.md#jobs) (avoid slow Blender → rebuild pose loops; pairs directly with Neko Animator's `check` + `picture`), [`tools/characters`](../tools/characters/README.md) (parametric sweeps + 9-up contact sheets), and headless combat/AI/VFX-timing loops on `eng-sim` / `eng-physics`.
- **Not for:** organic/hero art authoring itself (faces, hands, hair, cloth, weathered hulls).

## Karada Pose: CC0 biomechanical pose solver and 1,972 poses
- **Where:** <https://github.com/hanageruge/karada-pose> (`model/`, `docs/how-it-works.md`, `data/poses.json`, `data/hands.json`), read on 2026-12-30 (nothing was run). Detailed notes in [characters-and-motion.md](./references/characters-and-motion.md#1-motion-retargeting-grasping--automated-animation-qa-for-g5-and-m5-crew).
- **What:** a standalone, UI-free JavaScript biomechanical pose solver with pose-dependent anatomical joint limits (NASA-STD-3000 / CDC), automatic clavicle/scapula/spine/pelvis follow-through, limb/trunk self-collision separation, foot-on-floor balance, hand grip shapes, MakeHuman woman + man body data, and 1,972 size-independent 17-joint quaternion poses.
- **Best use for us:**
  - **[G5 Animation](./specs/SPEC-M3-any-game.md#jobs) & [M5 crew](./specs/OUTLINE-M4-M6.md#5-breaking-things-and-crew):** port the `model/` solver to Rust to run on top of locomotion clips (from Neko Animator / Handcraft) for runtime procedural reaching, picking up arbitrary objects (muskets, crates, tools at any height), gripping moving ropes/rails, and balancing on rolling decks ([LATER.md](./LATER.md#sailors-who-decide-for-themselves)).
  - **[`tools/characters`](../tools/characters/README.md#checks):** sweep `poses.json` through `man.check` to stress-test cloth stretch and skin poke-through across far more than 5 poses; use woman/man body reference when splitting `body.py` ([LATER.md](./LATER.md#people-mixed-from-a-library-of-parts)).
- **Not for:** locomotion cycles or combat timing on its own — it solves single poses, not rhythm/momentum. Needs a small mapping from its 17-joint core rig to our 60-joint skeleton.
- **License:** **CC0 1.0** (public domain — code, poses, hand shapes, and MakeHuman bodies; provenance tracked in `data/sources.json`). Safe to port to Rust or reuse data in public `SAAF1/Game-engine` and commercial games.

## Sculta: pure-Rust MIT B-rep 3D modeling engine for AI agents
- **Where:** <https://github.com/wrong-nebula/sculta> (★42,937, `npx -y sculta-3d`, CLI + MCP server), read on 2026-12-31 (nothing was run).
- **What:** a lightweight (<9 MB native / 3 MB WASM) pure-Rust **B-rep** (exact CAD-grade) modeling engine built for AI agents — no Blender and no GPU needed. Uses short pipe scripts with named edge selection (`top_rim`, `vertical`), auto-rolls back failed steps with clear error messages, checks every result for gaps/broken edges, renders quad-view previews, and exports **GLB, STL, STEP, and OBJ**. (Benchmarked 95.5% 3-try pass rate vs. 79.1% for Blender Python, 3.5× fewer tokens.)
- **Best use for us:** crisp hard-surface mechanical & architectural pieces — cannons, wheels, hinges, pulleys, lanterns, gun carriages, buildings, and quick test pieces for [G8 Land scene](./specs/SPEC-M3-any-game.md#jobs) or [MODELS.md](./specs/MODELS.md) without spinning up Blender. Stronger than [Bob](#bob-125-mb-mit-parametric-3d-engine-for-blockouts-and-props) on exact bevels/holes/mechanical parts.
- **Not for:** human characters/faces (keep [`tools/characters`](../tools/characters/README.md)) or organic sculpted creatures/figureheads (use [openSculpt](#opensculpt-headless-digital-sculpting-for-organic-props-and-creatures) or Blender).
- **License:** **MIT**.

## Bob: 1.25 MB MIT parametric 3D engine for blockouts and props
- **Where:** <https://github.com/Bndrwe/bob> and Bevy 0.20.1 verification demo <https://github.com/foxzool/bevy-bob-skinned-demo>, read on 2026-12-30 (nothing was run).
- **What:** a single 1.25 MB zero-dependency native binary driven by compact `.pipe` text scripts. Rebuilds a parametric room/prop in ~6 ms after a 1-line diff (e.g. moving a door), verifies watertightness (`boundary_edges: 0`, `non_manifold_edges: 0`) and topology (`genus`) via `bob eval --scene --full --json`, and exports GLB. Concrete off-the-shelf match for [fast AI 3D feedback loops](./references/fast-ai-feedback-loops.md).
- **Best use for us:** greybox buildings and interiors (e.g. [G8 Land scene](./specs/SPEC-M3-any-game.md#jobs)), lighting/audio test rooms, doorway/clearance scale checks, and simple watertight hard-surface props feeding [`tools/cooker`](../tools/cooker/README.md) (see also [Sculta](#sculta-pure-rust-mit-b-rep-3d-modeling-engine-for-ai-agents) for pure-Rust B-rep mechanical parts).
- **Watch out for:** exported GLBs omit `TEXCOORD_0` UVs and keep one primitive per part — run Bob's bundled `tools/glb_uv.py` (box projection) + `tools/glb_merge.py` when textures or merged draw calls are needed; pass `--scene` for multi-part static exports; scripts are Z-up (export Y-up facing `+Z`); avoid tight `remesh()` voxel steps (4x build-time cliff).
- **Not for:** characters/rigged humanoids (our [`tools/characters`](../tools/characters/README.md) is far better), organic/curved hero assets, or baked-normal/AO hero ships.
- **License:** **MIT**.

## Multi-view depth interior mapping (shopfront parallax in ~4 MiB)
- **Where:** depth-based view synthesis diagram (*"Shopfront parallax in 3.95 MiB"*, inspired by Andrew DiZenzo's clip), reviewed on 2026-12-30 (no public repo/code; pure algorithm reference).
- **What:** a light-field upgrade to classic box interior mapping. Bakes a 5×5 grid of RGB + axial depth views (480×384 each, compressed to 3.95 MiB with ASTC 6×6 RGB + 8×8 depth) through one window pane. At runtime on a single quad, picks the 4 bracketing views per pixel, marches to the first surface (48 steps + 6 bisections, or accelerated by a baked 96³ empty-space distance field), and blends the 4 views weighted by depth visibility — giving real 3D foreground-over-background parallax (hanging lanterns, beams, shelves) with zero interior meshes.
- **Best use for us:** [Milestone 6](./specs/OUTLINE-M4-M6.md#6-a-world) non-enterable harbor town shopfronts/buildings (50–200 waterfront buildings sharing a handful of ~4 MiB ASTC archetypes) and distant non-enterable ship stern-gallery windows.
- **Not for:** enterable or destructible ship cabins/holds (M2–M5) — lighting is baked into the atlas (swap/tint for day vs. night) and the room cannot be entered or blown open. Keep the 96³ empty-space SDF skip box if running on M1 Pro.

## openSculpt: headless digital sculpting for organic props and creatures
- **Where:** <https://github.com/ig-shadow-walker/openSculpt> (from Zetta 3D), read on 2026-12-30 (nothing was run).
- **What:** a headless C++/WebAssembly sculpting engine (Node 22+, CLI + MCP server + agent skill) that lets an AI combine scripted hard parts and brush sculpting (`steps.json`) into **named, separable closed parts** (e.g., barrel wood, iron hoops, brass tap), run fast quad retopology (400k → 5k quads in ~3 s), unwrap UVs, and export GLB without a GUI.
- **Best use for us:** the organic/sculpted counterpart to [Bob](#bob-125-mb-mit-parametric-3d-engine-for-blockouts-and-props) — carved ship figureheads and stern ornaments, barrels/chests/lanterns/swords, coastal rocks, and non-human creatures ([characters-and-motion.md, section 3B](./references/characters-and-motion.md#b-organic--sculptural-asset-workflow-high-poly-sculpt--retopobake--pose-sweep-rig-qa)). Fits `AGENTS.md` ("all state is text") and `LATER.md` ("real parts, really joined"), feeding GLBs straight into [`tools/cooker`](../tools/cooker/README.md).
- **Not for:** human characters (keep [`tools/characters`](../tools/characters/README.md) with ICT-FaceKit + MPFB2) or fast architectural/doorway blockouts (use Bob).
- **License & risk:** **GPL-3.0-or-later** — same rule as Blender: fine as an **external offline authoring tool** (exported `.glb` models are yours), **never** embed or copy its code into `Game-engine`. Very new open-source release (2026-12-28); test `opensculpt doctor` on Linux first.

## Realistic (cherry-pick MIT visual-QA & blind-review scripts only)
- **Where:** <https://github.com/Haoming9527/realistic> (`skills/realistic/scripts/`), read on 2026-12-30 (nothing was run).
- **What is applicable (cherry-pick only):** standalone MIT Python QA scripts to inspect or borrow when upgrading `cargo xtask compare` or [`tools/cooker`](../tools/cooker/README.md):
  - `scripts/blind_review/` (`packets.py`, `reports.py`, `history.py`, `validation.py`) — prompt-blind reviewer packets and regression history.
  - `scripts/compare_views.py` & `scripts/media/continuity.py` — multi-view reflection-slide checks (catches painted-on specular) and frame-to-frame flicker/continuity checks.
  - `scripts/repeats.py`, `scripts/geometry_check.py`, `scripts/sightline.py` — automated visible texture-tiling detection, geometry sanity, and sightline checks.
- **What is NOT applicable:** do **not** install the full `realistic` agent skill into `Game-engine`. It is built for Blender, Three.js, Godot, and Unreal (not Bevy 0.20) and would bloat agent context with irrelevant engine boilerplate that overlaps our own `xtask shot`/`compare` pipeline.
- **License:** **MIT**.

## three-waterworks (MIT / Apache-2.0 WebGPU water blueprint)
- **Where:** <https://github.com/voyager-so/three-waterworks> (from the same team as Physika), read on 2026-12-30 (`README.md`, `docs/PROFILE.md`, `docs/OCEAN.md`; nothing was run). Full assessment, current-water critique, M1 Pro cost estimate, and dynamic scaling plan: [water-revisit-and-three-waterworks.md](./references/water-revisit-and-three-waterworks.md).
- **What:** a modular Three.js + WebGPU water suite with cleanly documented algorithms and shaders covering `createBluewater` (3×256² spectral FFT bands + matching CPU probe + spray + wave shadows), moving boat wake window & foam history (`docs/WAKE-WINDOW.md`, `docs/FOAM.md`), underwater refraction/sun shafts & split waterline (`docs/DIVE.md`), coastal breaking waves/swash/wet sand/tides (`docs/COAST.md`, `docs/TIDES.md`), and rivers/rapids/waterfalls (`docs/RIVER.md`). Includes square-rigged galleon storm/sunset scenes and a 28-scene benchmark (`docs/PROFILE.md`).
- **Best use for us:**
  - **When revisiting water ([LATER.md](./LATER.md#water-and-smoke-again-with-a-much-better-model)):** #1 MIT/Apache-2.0 reference blueprint to port into Bevy/WESL instead of inventing spectral waves, foam history, moving wakes, and spray from scratch.
  - **Underwater & split waterline ([OUTLINE-M4-M6.md](./specs/OUTLINE-M4-M6.md#holes-found)):** `docs/DIVE.md` directly addresses our open hole (*"no fog, muffled sound or waterline across the lens"*).
  - **Milestone 6 coasts, beaches & rivers ([OUTLINE-M4-M6.md](./specs/OUTLINE-M4-M6.md#6-a-world)):** `docs/COAST.md`, `docs/TIDES.md`, `docs/RIVER.md`.
- **Performance warning for M1 Pro:** `galleon` at 1080p High measures **7.64 ms p50 / 14.70 ms p95 on an Apple M5 Max** (Chrome WebGPU). Running "whole hog" on an M1 Pro at 1440p would be ~30–45 ms — way over budget. Decouple sea state from quality tier (smaller FFT bands, half-res/off planar reflections, no wave shadows on M1 Pro; full tier for desktop GPUs).
- **Not for now:** do not reopen water work until we choose to revisit it per `LATER.md`; TypeScript/Three.js code must be ported to Bevy/WESL, not dropped in.
- **License:** **MIT / Apache-2.0** (dual-licensed, same as Rust/Bevy).

## Spatial audio runtime & occlusion (`G6 Sound`)
Vetted on 2026-12-31 (READMEs, `Cargo.toml`, and licenses read; nothing was run). For [G6 Sound](./specs/SPEC-M3-any-game.md#jobs) (`crates/eng-audio`).
- **[`Firewheel`](https://github.com/BillyDM/firewheel) + [`bevy_seedling`](https://github.com/CorvusPrudens/bevy_seedling) (MIT / Apache-2.0):** #1 audio runtime. Native **Bevy 0.20.0**, pure Rust, lock-free real-time audio graph with buses, effects, Symphonia decoding, `bevy_diagnostic` profiling, and built-in `firewheel-ircam-hrtf`. **Borrow:** core mixing graph, buses, and Bevy 0.20 integration. **Ignore:** web-audio nightly backend unless we target browsers.
- **[`audionimbus`](https://github.com/MaxenceMaire/audionimbus) (MIT / Apache-2.0):** #1 acoustic geometry layer. Safe Rust wrapper over Steam Audio with `auto-install`, HRTF, wall/hatch occlusion, transmission, and room reverb. **Borrow:** pair with `Firewheel`/`bevy_seedling` for true geometry-based muffling below deck and across rooms.
- **[`bevy_siren`](https://github.com/dark-incorporated/bevy_siren) (Apache-2.0):** Bevy 0.20 reference for data-driven cue tables, bus ducking, voice budgets, and playback logs. **Borrow:** the text-first cue/ducking/voice-budget pattern for `eng-audio` (aligns with `AGENTS.md` Rule 4).
- **[`bevy_sonus`](https://github.com/zem-invictus/bevy_sonus) (MIT / Apache-2.0):** lightweight 5-ray cross occlusion + 3-band crossover material presets (Wood, Stone, Concrete, Glass, Metal). **Borrow:** only the lightweight ray/3-band filter math if we want a pure-Rust fallback without Steam Audio. **Ignore:** its Bevy 0.19/`rodio` runtime.

## XPBD cloth, sails & stiff ropes (`M4`)
Vetted on 2026-12-31 (READMEs and `Cargo.toml` read; nothing was run). For [Milestone 4](./specs/OUTLINE-M4-M6.md#4-living-wind-and-sea).
- **[`phyz`](https://github.com/muni-works/phyz) (MIT):** #1 pure-Rust solver for sails and stiff rigging. Zero Bevy dependency (fits `AGENTS.md` Rule 2) and includes both `phyz-xpbd` (cloth/cables) and `phyz-vbd` (Vertex Block Descent for high-stiffness tension without rubbery stretching). **Borrow:** XPBD/VBD constraint solvers for `eng-sim` sails and ropes. **Ignore:** differentiable physics / ML autograd layers.
- **[`rapier-cloth`](https://github.com/botrail/rapier-cloth) (`rapier-cloth-core`, MIT):** clean, engine-independent CPU XPBD cloth + implicit shell solver. **Borrow:** `rapier-cloth-core` as a lightweight backup cloth solver. **Ignore:** the Rapier-specific collision wrapper (we use Jolt).
- **[`bevy_spring_bones`](https://github.com/dark-incorporated/bevy_spring_bones) (Apache-2.0):** Bevy glTF Verlet spring bones. **Borrow:** cheap visual-only secondary motion for character coats, hair, and capes. **Ignore:** for sails or load-bearing ropes that must feed forces back into Jolt.

## Moving-ship navmesh & crowd avoidance (`M5` & `M6`)
Vetted on 2026-12-31 (code vs README noted per entry). For [Milestone 5](./specs/OUTLINE-M4-M6.md#5-breaking-things-and-crew), [Milestone 6](./specs/OUTLINE-M4-M6.md#6-a-world), and `LIVING-BODIES`.
- **[`navmesh-rs`](https://github.com/Tavrin/navmesh-rs) (v0.2.7, MIT / Apache-2.0, updated 2026-12-31, zero Bevy, `no-std` + `libm` — *read in code*):** Pure-Rust port of Recast + Detour + `DetourTileCache` (`src/tilecache/`) + `DynamicLayer` (open/shut gates & cost zones + `snapshot.rs`) + work-counted `PathScheduler` + paper-derived deterministic ORCA (`src/crowd/orca.rs`, ascending `(dist², index)` order, no RNG) + `CrowdWorld` (`snapshot.rs`) + `GoalField` (deterministic reverse-Dijkstra flow fields over polygons, `src/crowd/field.rs`) + yaw-only moving frames (`src/frames.rs`). **What speaks against it:** young crate (★6, single author), yaw-only `FramePose` (fine since our ship maps live in ship-local space), and no narrow-doorway traffic controller (`crowd/queue.rs` is a path-request FIFO). **Take:** test first for W1/W2/W5/Gap 8, or copy `crowd/orca.rs` (MIT/Apache-2.0) into `eng-ways`.
- **[`rerecast`](https://github.com/janhohenheim/rerecast) (v1.0.0, MIT / Apache-2.0, updated 2026-11-15, zero Bevy — *tested by Claude*):** Pure-Rust Recast navmesh generator. **What speaks against it:** generation only (no Detour queries, funnel, tile-cache carving, or avoidance); tile-edge float rounding caused 39/1,600 cells to differ on wall-on-edge repairs until snapped to a single power-of-two lattice.
- **[`landmass`](https://github.com/andriyDev/landmass) (v0.9.4, MIT / Apache-2.0 — *read in code by Claude*):** Moving navmesh islands, off-mesh links, and steering. **Correction:** in `0.9.4` code, maps rotate **only about the upright (Y) axis** (still usable if ship maps stay in ship-local space), and it has no save/replay determinism guarantee. **What speaks against it:** not our base as-is; reference only.
- **[`dodgy`](https://github.com/andriyDev/dodgy) (`dodgy_2d` v0.5.5, MIT / Apache-2.0, updated 2026-03-09, zero Bevy — *read in code*):** Small standalone 2D ORCA crate. **What speaks against it:** `crates/dodgy_2d/src/lib.rs:371` calls unseeded `rand::random()` on zero-length overlap vectors, breaking bit-exact replay (`ADR-010`) unless patched/forked.
- **[`polyanya`](https://github.com/vleue/polyanya) (v0.18.0, MIT / Apache-2.0, updated 2026-11-09, zero Bevy, `serde` + `rerecast` features — *read `Cargo.toml`/README*)** & **[`vleue_navigator`](https://github.com/vleue/vleue_navigator) (Bevy 0.20):** Exact any-angle polygon pathfinding. **What speaks against it:** 2D planar layers without native dynamic off-mesh links (ladders/doors) or per-polygon floor cost multipliers like Detour.
- **[`bevy-flock`](https://github.com/greysquirr3l/bevy-flock) (`bevy-flock-core` v1.0.0, MIT / Apache-2.0, updated 2026-11-13 — *read `Cargo.toml`*):** Deterministic crowd sim with spatial index, steering, behaviour trees, and continuum tier (`threads` feature off = single-threaded deterministic). **What speaks against it:** no `bevy_app`, *but* `bevy-flock-core` still depends on `bevy_math`/`bevy_tasks` sub-crates (violates Rule 2 unless stripped) and has ★0 / very new.
- **Upstream reference — [`recastnavigation`](https://github.com/recastnavigation/recastnavigation) (zlib, ★9,110, updated 2026-12-28, C++ — *README/known*):** Reference for `dtTileCache` (Gap 1), Detour A* + Simple Stupid Funnel + off-mesh links (Gap 5), and demo meshes (`dungeon.obj`, `nav_test.obj`) for Gap 9.
- **Narrow passages (Gap 2) — PIBT (Okumura et al., 2019/2022, paper; ref impl [`FleetForge`](https://github.com/chanukyareddygopala07/FleetForge)):** Priority Inheritance with Backtracking resolves narrow corridors/doorways deterministically without clocks or livelock; for continuous navmesh doors/stairs, pair with a deterministic **directional batch token** (yield after N people or K steps) + 1 m exit standoff zone.
- **Measured pedestrian data (Gap 4):**
  - **Forschungszentrum Jülich Pedestrian Dynamics Data Archive** (`ped.fz-juelich.de`, **CC-BY-4.0**, data guidance paper [arXiv:2303.02319](https://arxiv.org/html/2303.02319v2)) — open trajectory datasets for bottlenecks, doors, corridors, and stairs.
  - **Published test targets** (*read in papers/handbooks*): free-flow walking ~1.34 m/s (Weidmann 1993); free-flow threshold ~0.75 ped/m², jamming/peak-flow density ~1.80 ped/m² ([PMC12189950](https://pmc.ncbi.nlm.nih.gov/articles/PMC12189950/), 2025); level doorway specific flow **1.23–1.32 persons/(m·s)** (ETH Zurich/Weidmann 1993 & SFPE Handbook; up to ~1.7–1.9 ped/(m·s) in motivated bottleneck trials, Seyfried et al. 2007/2009); stairs horizontal speed **0.59 m/s up / 0.64–0.69 m/s down** ([Phys. Rev. E 100, 022310](https://link.aps.org/doi/10.1103/PhysRevE.100.022310), 2019). For a **0.9 m door** (~0.6–0.7 m effective width), expect **~0.8–1.2 persons/s** one-way, lower in counterflow.
- **Arm swings / reaching & clips (Gap 6):**
  - *Code:* **Nothing clean pure-Rust 3D humanoid two-bone IK without Bevy found** (`bevy_mod_inverse_kinematics` MIT/Apache-2.0 needs Bevy; `rs-opw-kinematics` is 6-axis industrial robot arms). Analytical 2-bone arm IK (law of cosines + pole vector) is ~40 lines of pure `glam` math — write it ourselves.
  - *Clips:* **[Quaternius Universal Animation Library](https://opengameart.org/content/universal-animation-library)** (**CC0**, authored by Tomás Laulhé / Quaternius — includes melee/interact/pickup clips; already cited in `PEOPLE.md:138`). Avoid research mocap packs (CMU/Bandai Namco/100STYLE) until individual commercial/redistribution rights are verified.
- **Choosing what to do (Gap 7):**
  - **[`bonsai`](https://github.com/sollimann/bonsai) (`bonsai-bt`, MIT, ★1,114, updated 2026-09-22, zero Bevy — *read README*)** and **[`dogoap`](https://github.com/victorb/dogoap) (MIT, ★207 — *read README*)** for BT/GOAP if needed later. For `eng-mind` now, a plain savable `Job` enum + priority stack (~60 lines, modeled on *RimWorld*'s `JobDriver` / *The Sims*'s Smart Object advertisement pattern) is smaller, 100% deterministic, and easier to save than any external BT crate.
- **Pathfinding test sets (Gap 9):**
  - **[Moving AI Lab Benchmarks](https://movingai.com/benchmarks/voxels.html)** (Nathan Sturtevant — 2D grids & 3D voxel maps with known optimal path lengths; academic/research use, check per-map redistribution terms before committing files) + **`recastnavigation` demo meshes** (`dungeon.obj`, `nav_test.obj`, zlib) — best for our own offline test harness alongside Claude's 2 cm oracle grid.


## Procedural flora, grass & octahedral impostors (`M6` & `G8`)
Vetted on 2026-12-31 (READMEs and `Cargo.toml` read; nothing was run). For [G8 Land scene](./specs/SPEC-M3-any-game.md#jobs) and [Milestone 6](./specs/OUTLINE-M4-M6.md#6-a-world).
- **[`sylva`](https://github.com/rje/sylva) (Apache-2.0):** #1 procedural trees, shrubs, and flora generator. Pure Rust (no C/C++), **533 species as commented TOML text recipes** (matches `AGENTS.md` Rule 4), deterministic per seed, **verified on Bevy 0.20.1**, includes an AI agent guide (`docs/agents.md`), and exports glTF + **LOD0–LOD3 + impostors + collision + wind data + KTX2 textures**. **Borrow:** CLI/recipe pipeline feeding `tools/cooker`. **Ignore:** OpenUSD and Unreal Nanite Foliage paths.
- **[`bevy-grass`](https://github.com/GEMI/bevy-grass) (MIT):** #1 ground foliage. Native **Bevy 0.20.6**, compute-shader grass tested on **macOS Metal** + Vulkan + WebGPU, 36 biome presets (including `DUNE_MARRAM`, `REED_MARSH`, `WILDFLOWER_MEADOW`), wind sway, character trampling, lit by Bevy PBR. **Borrow:** grass renderer and biome presets. **Ignore:** Rapier/Avian hooks (feed our Jolt character positions).
- **[`boimp`](https://github.com/robtfm/boimp) (Apache-2.0):** Bevy octahedral impostor runtime shader (pairs with `sylva`'s baked impostors for distant forests).

## Lightweight CPU lip-sync (`Post-M2` / `M5`)
Vetted on 2026-12-31 (READMEs and licenses read; nothing was run). Cross-linked from [characters-and-motion.md](./references/characters-and-motion.md#2-close-up-faces-facial-mocap--character-shaders-post-m2--workshop-v2).
- **[`rhubarb-lip-sync`](https://github.com/DanielSWolf/rhubarb-lip-sync) (MIT):** #1 for offline baked dialogue (★2,984). C++ CLI turning voice WAV + optional script into 9 Preston Blair mouth-shape timestamps (JSON) at build time — zero runtime CPU cost, maps cleanly onto our ICT-FaceKit blendshapes.
- **[`uLipSync`](https://github.com/hecomi/uLipSync) (MIT):** #1 algorithm for real-time CPU lip-sync (★1,745). Pure MFCC spectral matching with **zero ML model weights**. **Borrow:** ~200 lines of MFCC-to-viseme math ported to Rust for live/TTS crew speech. **Ignore:** Unity Burst/Job System wrapper.
- **[`LAM_Audio2Expression`](https://github.com/aigc3d/LAM_Audio2Expression) + [`avatar-lipsync-1-onnx`](https://github.com/enconvo/avatar-lipsync-1-onnx) (Apache-2.0):** optional hero close-up upgrade producing full 52 ARKit blendshapes from audio via ONNX when 9 mouth shapes aren't enough.

## Bevy 0.20 upscaling & dynamic resolution (`M1 Pro` + Desktop)
Vetted on 2026-12-31 (READMEs and `Cargo.toml` read; nothing was run). Cross-linked from [SPEED-IDEAS.md](./SPEED-IDEAS.md#1-draw-fewer-pixels-enlarge-over-time-1221-ms).
- **[`bevy_metalfx` (`mistakeknot/ushas`)](https://github.com/mistakeknot/ushas) (Apache-2.0):** #1 upscaler for Apple Silicon. Built specifically for **Bevy 0.20**, supports MetalFX Temporal upscaling (0.41× frame time under heavy load) and experimental **`MetalFxAdaptiveConfig`** dynamic resolution scaling. **Borrow:** Temporal upscaler + adaptive resolution config. **Ignore:** experimental frame interpolation unless timed alone on M1 Pro (adds latency and smears rigging).
- **[`fidelityfx-rs`](https://github.com/Traverse-Research/fidelityfx-rs) (MIT):** clean Rust `ffx-api` bindings for AMD FidelityFX SDK v2.3 (Windows/Linux FSR upscaling alongside Bevy's built-in `dlss_wgpu` for NVIDIA). Low-level bindings only — needs a Bevy render-graph hook when we add non-Apple desktop upscaling.

## GPU crowd rendering, active ragdolls & motion matching (`M5` & `SPEED-IDEAS`)
Vetted on 2026-12-31 (`Cargo.toml`, READMEs, and licenses read; nothing was run). Covers the runtime/crowd/physics gaps left open by our kinematic clip tools.
- **[`bevy_open_vat`](https://github.com/hk416/bevy_open_vat) (MIT / Apache-2.0):** #1 performance win for 400+ crew battles. Native **Bevy 0.20.1** Vertex Animation Texture (VAT) GPU instancing built on `StandardMaterial` (supports shadows, normal maps, **motion vectors for TAA/MetalFX**, clip crossfades, auto bounds expansion, and automatic `Rgba16Unorm` VRAM halving). **Borrow:** distant/mid-range crew beyond ~10–15 m (estimated **8–12 ms GPU + 20–30 ms CPU saved** in 400-man battles; directly implements [SPEED-IDEAS Round 3 #1](./SPEED-IDEAS.md#third-round-geminis-big-swings)). **Ignore:** for nearby hero sailors who need live IK/ropes/grips.
- **[`active-ragdoll-rs`](https://github.com/bhubbard/active-ragdoll-rs) (MIT / Apache-2.0):** pure-Rust PD-controller active ragdolls + balance recovery with **zero Bevy dependency** (only `glam`; Rapier optional). **Borrow:** PD-motor & balance-recovery math wired to Jolt for [PEOPLE.md](./specs/PEOPLE.md) Part B flinching/stumbling/hit reactions (~0.2–0.5 ms CPU for 5–15 nearby hit characters). **Ignore:** Rapier feature flag. (See also [`bevy-ragdoll`](https://github.com/sagan-software/bevy-ragdoll) Apache-2.0 for Bevy ECS wiring ideas.)

## Plane-cut fracture, persistent damage maps & CSG (`M5` / `LATER.md`)
Vetted on 2026-12-31 (`Cargo.toml`, READMEs, and licenses read; nothing was run). Complements `Physika` PR 143 (Voronoi) and `MapSynth` (interior wood grain).
- **[`bevy_carnage`](https://github.com/dark-incorporated/bevy_carnage) (Apache-2.0):** Bevy runtime mesh fracture using **WESL shaders**: recursively plane-cuts meshes into **watertight-capped chunks**, plus includes **`wetmap`** (persistent wetness/blood/scorch state maps) and **`WoundSite`**. **Borrow:** watertight cap generation for chopping planks/masts and `wetmap`/`WoundSite` for [LATER.md](./LATER.md#bodies-that-are-really-hurt) (~0.1–0.3 ms GPU). **Ignore:** gore/viscera specifics if not needed by a game.
- **[`csgrs`](https://github.com/timschmidt/csgrs) (MIT, ★276):** exact geometric CSG booleans in pure Rust. **Borrow:** offline or localized notch/hole cutting on planks/beams when plane-cuts aren't enough. **Ignore:** CAD/CAM export paths.

## GPU particles, 6-way smoke & volumetric clouds (`SPEED-IDEAS` & `M5`)
Vetted on 2026-12-31 (`Cargo.toml`, READMEs, and licenses read; nothing was run).
- **[`bevy_hanabi`](https://github.com/djeedai/bevy_hanabi) (MIT / Apache-2.0, ★1,469):** #1 GPU compute particle system for **Bevy 0.20.0**. Draws tens of thousands of rain drops, wave spray, embers, and wood splinters in **one draw call** (~0.05 ms CPU, ~0.3–1.0 ms GPU — directly cuts the **3–4 ms** we currently pay for full-screen drizzle + CPU spray cards in [SPEED-IDEAS.md](./SPEED-IDEAS.md#where-the-time-goes)).
- **[`Unity-URP-SmokeLighting`](https://github.com/peeweek/Unity-URP-SmokeLighting) (MIT, ★266):** clean **6-way smoke lightmap** (RLT + BBF) shader reference. **Borrow:** the 6-way directional lighting math ported to WESL so cannon smoke is lit by sun + gun flashes without looking like flat cotton ([LATER.md](./LATER.md#water-and-smoke-again-with-a-much-better-model)). **Ignore:** Unity URP/VFX Graph scaffolding.
- **[`vgpu` `volume-loop`](https://github.com/vercel-labs/vgpu) (`vgpu.sh/primitives/volume-loop`, MIT, ★3,006):** WGSL trick for **steady fires and smoke plumes** (burning masts, galley chimneys, torches, campfires — [FIRE.md](./specs/FIRE.md)): simulate a 3D fire/smoke column *once* (e.g., 40 frames), stitch the end seamlessly onto the start along the rising flow, and play it back forever for **two texture reads** plus flow-riding detail noise. **Borrow:** the seamless flow-blended volume-loop WGSL algorithm. **Ignore:** the TypeScript/WebGPU runtime library and one-off wind-blown cannon blasts.
- **[`bevy-volumetric-clouds`](https://github.com/evroon/bevy-volumetric-clouds) (MIT, ★90):** Horizon Zero Dawn volumetric clouds **pinned to Bevy 0.20.1**. **Borrow:** ready-made benchmark baseline when revisiting [evolving clouds](./LATER.md#clouds-that-slowly-change-shape) (must still beat painted clouds in a blind test and fit M1 Pro budget).

## Asset cooker: automatic LODs & pure-Rust GPU texture codecs (`tools/cooker`)
Vetted on 2026-12-31 (`Cargo.toml`, READMEs, and licenses read; nothing was run). Closes the cooker's missing auto-LOD gap ([SPEED-IDEAS.md](./SPEED-IDEAS.md#2-people-tiny-shadow-models-coarser-far-bodies-58-ms)).
- **[`meshoptimizer-rs`](https://github.com/Tavrin/meshoptimizer-rs) (MIT)** / **[`meshopt-rs`](https://github.com/gwihlidal/meshopt-rs) (MIT / Apache-2.0, ★228):** pure safe Rust port of `meshoptimizer` 1.3 (byte-identical, no C++ toolchain) or official C++ FFI to [`zeux/meshoptimizer`](https://github.com/zeux/meshoptimizer). **Borrow:** QEM LOD simplification, vertex-cache optimization, overdraw reduction, and meshlet building in [`tools/cooker`](../tools/cooker/README.md) (estimated **2–6 ms GPU saved** in crowded battles).
- **[`imgio`](https://github.com/qbart/imgio) (Apache-2.0):** pure-Rust GPU texture codecs (**BC1–BC7, ASTC, Basis Universal / KTX2**). **Borrow:** drop-in pure-Rust ASTC (Mac) + BC7 (PC) encoder if we move texture compression out of Node into a Rust cooker step (4–6× less VRAM).

## Large-world terrain clipmaps, WFC towns & LAN/rollback networking (`M6` & `ADR-010`)
Vetted on 2026-12-31 (`Cargo.toml`, READMEs, and licenses read; nothing was run).
- **[`bevy-clipmap`](https://github.com/kirillsurkov/bevy-clipmap) (MIT, ★50):** GPU geometry clipmaps for large heightmap worlds in Bevy ([Milestone 6](./specs/OUTLINE-M4-M6.md#6-a-world)).
- **[`ghx_proc_gen`](https://github.com/Henauxg/ghx_proc_gen) (MIT / Apache-2.0, ★188)** + **[`bevy_procedural_tilemaps`](https://github.com/jamesfebin/bevy_procedural_tilemaps) (Apache-2.0, Bevy 0.20):** 2D/3D Wave Function Collapse / Model Synthesis for modular harbor towns and buildings (M6).
- **[`procedural-island-skills`](https://github.com/proyecto26/procedural-island-skills) (MIT, ★37, JS — algorithm reference only):** bit-exact deterministic `(recipe, seed)` generation of eroded islands, rivers/waterfalls/bridges, flattened village lots, and enterable multi-floor timber/brick houses with stairs & rooms. Ignore the Three.js/PixiJS renderer; borrow the layout & erosion algorithms in Rust for [Milestone 6](./specs/OUTLINE-M4-M6.md#6-a-world).
- **[`lightyear`](https://github.com/cBournhonesque/lightyear) (MIT / Apache-2.0, ★1,276):** #1 Bevy multiplayer + deterministic rollback + snapshot replication library when we ever enable LAN/online play under [ADR-010](./decisions/ADR-010-keep-multiplayer-possible.md).

## Procedural materials & coats from photos (`COATS.md` / Parametric DNA)
- **[`EddizEge/photoskin`](https://github.com/EddizEge/photoskin) (MIT, ★52, Python/JS, added 2026-12-31 — workflow reference only):** Claude Code skill that renders 6 views of a plain 3D model, uses Gemini paintovers for wear/materials (wood, charcoal, rust, frost, moss, cuts), and fits them into **text numbers + procedural shaders with zero image textures** (33.2 MB 4K textures → 1.2 MB, sharp at any close-up). **Ignore its Three.js/WebGL runtime** (experimental, Windows-only, no GLB import/export yet); borrow the photo-to-procedural-shader fitting workflow for [`COATS.md`](./specs/COATS.md) (step 3: coats from a photo) and [Parametric DNA](./AI-NATIVE-ENGINE-BRAINSTORMS.md#3-the-7-master-primitives-small-foundations-infinite-unlocks). Check back mid-Jan 2027 for GLB/WGSL/macOS progress.










