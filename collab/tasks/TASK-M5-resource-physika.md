# Resource: Physika (candidate offline tool for Milestone 5)

- **Status:** REFERENCE / CANDIDATE TO EVALUATE AT MILESTONE 5 (not adopted; do not integrate during M2/M3).
- **Source:** https://github.com/voyager-so/physika (checked 2026-12-28)
- **License:** C++ engine, CLI, Python API and docs are dual-licensed **MIT OR Apache-2.0** (Blender add-on in `blender/physika/` is **GPL-3.0-or-later**; keep engine/CLI separate from GPL add-on if ever used).
- **Relevant milestone:** [Milestone 5: Breaking things and crew](../../docs/specs/OUTLINE-M4-M6.md#5-breaking-things-and-crew) (also cross-ref `PR #137` / `TASK-D1-breaking.md` and [Plate 5: Broadside Action](../../docs/LOOKDEV_BRIG_SUBSYSTEMS.md#plate-5--broadside-action-hdr-muzzle-flashes-volumetric-gunsmoke-smog--shockwaves)).

## What it is (and what it is NOT)
Physika is a C++ **offline physics baker** built for AI agents and Blender/Python (rigid bodies, Voronoi fracture, smoke/fire, liquids, cloth, particles). It bakes caches, meshes, VATs, and flipbook sprite sheets offline.

- **PASS for runtime simulation:** It is **not** a live 60–120 Hz interactive game physics engine and does **not** replace `oxijolt` (`eng-physics`), `eng-ocean`, or runtime `eng-cloth` for dynamic sails reacting to live wind/rigging.
- **PASS for M2 / M3:** No overlap with current look, water, lighting, or M3 systems work.

## Two Milestone 5 uses worth evaluating when M5 starts
1. **Offline Voronoi fracture & bond graphs (`physika_engine --fracture` — runs on CPU):**
   - Reads `WOOD`, `CONCRETE`, or `GLASS` style, site count, seed, and source mesh on stdin; outputs connected shard meshes (`piece id volume vertex_count`) plus shared-face adjacency (`bond a b area x y z`).
   - Maps directly onto our planned offline fracture data format ([OUTLINE-M4-M6.md](../../docs/specs/OUTLINE-M4-M6.md#5-breaking-things-and-crew), [AAA_ENGINE_ENCYCLOPEDIA.md](../../docs/AAA_ENGINE_ENCYCLOPEDIA.md#7-destruction-fracture-cloth-ropes--soft-bodies)) as a possible feeder for [`tools/cooker/`](../../tools/cooker/README.md) while `oxijolt` handles live breaking at runtime.
2. **Offline smoke, fire, and impact-dust flipbooks (`physika export ... --flipbook`):**
   - Bakes smoke/fire/dust and exports linear PNG sprite atlases (`beauty`, `normal`, `motion` flow vectors, optional `depth` and `temperature`) plus `flipbook.json`.
   - Maps directly onto M5 cannon smoke, gun flashes, and fire ([Plate 5](../../docs/LOOKDEV_BRIG_SUBSYSTEMS.md#plate-5--broadside-action-hdr-muzzle-flashes-volumetric-gunsmoke-smog--shockwaves)) so smoke blends smoothly and relights dynamically at low M1 GPU cost.
   - **Hardware caveat:** Gas/smoke flipbook baking requires a Metal (Apple Silicon) or CUDA/Vulkan GPU plus Blender 4.5+ (headless CPU-only cloud VMs skip gas bakes, so flipbooks would be baked once on Mac/4090 or a GPU runner and shipped as compressed textures).

## To check before adopting in M5
- Verify MIT/Apache-2.0 standalone engine build (without touching the GPL Blender add-on) and third-party notices in `engine/NOTICE`.
- Check determinism and shard quality of `physika_engine --fracture` against our cooker tolerances and `oxijolt` convex-hull limits.
- Evaluate whether baked smoke/fire flipbooks (beauty + normal + motion + temperature) meet Plate 5's look bar on M1 and 4090.
