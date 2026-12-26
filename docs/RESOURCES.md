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
