# ADR-007: The dragon game is not part of this engine

- **Status:** Accepted
- **Date:** 2026-12-24
- **Deciders:** `@saaf1`
- **Changes:** the parts of [ADR-001](./ADR-001-bevy-and-portable-sim-crates.md) and [ADR-003](./ADR-003-dedicated-repo-and-game-reuse.md) about `SAAF1/Dragon-Rider`. The rest of both still stands.

## Summary
`SAAF1/Dragon-Rider` stays a separate game with its own technology. The engine doesn't use its files, support its formats or plan for its features. The naval game is the only customer.

## Decision
1. No task, test or milestone uses anything from Dragon-Rider.
2. The flight milestone is dropped. Volumetric clouds move to Milestone 5.
3. **`kael.glb` is replaced as a test file** by a small character generated in code. It has a skin, animations, face shapes, several detail levels and the same mesh compression as our ships, so public CI needs no download.
4. **Basis Universal textures (`KHR_texture_basisu`) are no longer required.** The naval ships don't use them. The game's textures are separate WebP files.
5. **Sailors arrive as standard rigged glTF.** The browser game packs its crew in its own format, which Bevy can't read. The game side exports glTF from the original Blender sources, and the engine doesn't learn the packed format.

## Evidence (2026-12-24)
The naval game's `victory.glb.gz` and its interior file need only mesh decompression and dequantization. Both converted, and the exterior loaded and rendered correctly in Bevy 0.20.1: 587,739 vertices, about 9 seconds for one 1280 × 720 picture. Rigging and surface textures were missing, because the browser game adds those in code.

The earlier `kael.glb` test still counts as proof that skins, animations and face shapes survive the cooker.

## When to revisit
If `@saaf1` wants another game on this engine.
