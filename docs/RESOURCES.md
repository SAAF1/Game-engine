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

## Poly Haven's finished models
- **Where:** <https://polyhaven.com/models>, 522 models on 2026-12-26, all [CC0](https://polyhaven.com/license). We already use its skies and surfaces.
- **What fits us:** `ship_pinnace`, `dutch_ship_large_01`, `dutch_ship_large_02`, `dutch_ship_medium`, `cannon_01`, `coast_rocks_01` to `05`, `coast_land_rocks_02` to `04`, `coastal_cliff_01` to `04`, `modular_wooden_pier`, barrels, crates, lanterns, buckets, a treasure chest, grass and shrubs.
- **Tried:** `ship_pinnace` (168,317 faces, 61 MB with 2K textures) in Blender, beside our own ship in the same light. Up close it has far more detail. Not tried in the engine.
- **Watch out for:** the scanned rocks have 1 to 3 million faces and need simpler copies. The ships need collision shapes and detail levels from the cooker.
