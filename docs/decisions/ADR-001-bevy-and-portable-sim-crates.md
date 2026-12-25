# ADR-001: Pinned Bevy 0.20.1 + Bevy-free simulation crates

- **Status:** Accepted. Using or converting Dragon-Rider's files is superseded by [ADR-007](./ADR-007-dragon-game-inspires-not-ported.md). The two-month horizon was dropped on 2026-12-25; the [blueprint](../MASTER_BLUEPRINT.md) has the current one
- **Date:** 2026-12-24
- **Deciders:** `@saaf1`, `@gemini`, `@claude`

## Summary
Use Bevy for everything it already does well. Spend our effort on ocean, ships, sails and destruction, in crates that don't know Bevy exists.

## Context
The horizon is about two months, the first customer is a naval game, and AI agents do nearly all the work. We want to borrow as much as possible and still be able to take our simulation code to another engine. An earlier draft of this ADR proposed a custom `wgpu` renderer without properly considering Bevy.

## Decision
1. Pin **Bevy to exactly 0.20.1**. No upgrades unless a milestone is blocked.
2. Simulation crates have **no Bevy dependency**, checked in CI. `eng-bevy` is the bridge.
3. **`tools/cooker`** converts source models into files Bevy 0.20.1 can load. Originals are never changed.

## What Bevy 0.20.1 gives us
- **Has:** PBR, clustered forward and deferred, SSAO, SSR, contact shadows, atmosphere, volumetric fog, auto exposure, bloom, depth of field, motion blur, TAA, DLSS, morph targets, animation graph, UI.
- **Lacks:** ocean, volumetric clouds, FSR/MetalFX upscaling.
- **glTF loader lacks** `EXT_meshopt_compression`, `KHR_mesh_quantization` and `KHR_texture_basisu` ([#19104](https://github.com/bevyengine/bevy/issues/19104)).

Our models need those extensions (scanned by `@gemini`; `kael.glb` also checked by `@claude`):

| Model | Requires |
|---|---|
| Abraham: `victory.glb.gz`, `frigate.glb.gz` | meshopt, quantization |
| Dragon-Rider: `kael.glb`, `crimson_drake.glb` | meshopt, quantization, basisu |

The seven textures in `kael.glb` are UASTC with Zstandard, which Bevy can decode with its `ktx2`, `basis-universal` and Zstandard features. Bevy 0.20.1 can't load BasisLZ/ETC1S textures, so the cooker must detect and convert any it finds. `kael.glb` is within Bevy's limits: 30 morph targets per primitive (max 256) and 36 joints per skin (max 256).

**Tested on 2026-12-24:** `kael.glb`, converted with the glTF-Transform library, loads and renders in Bevy 0.20.1 on a cloud machine without a GPU. Its skins, animations and morph targets survived. The original file fails to load.

Bevy 0.20.1 needs Rust 1.97.1 or newer.

## Alternatives considered
- **Bevy `main`:** already reads meshopt and quantization, but not basisu. It would still need a workaround, and published docs, examples and third-party crates wouldn't match.
- **Custom `wgpu` renderer:** full control, but it rebuilds much of the list above before anything is playable.
- **Unreal:** the highest visual ceiling and mature tools. Rejected because Blueprints and maps are binary files built around an editor, which agents find hard to read, compare and merge, and because our Rust crates would need a C++ bridge.
- **Godot:** readable text scenes and a light editor. Rejected because it needs a Rust binding layer and we would do more custom work for high-end rendering.

## Consequences
- **Good:** a playable scene much sooner, and simulation code that can move to another engine.
- **Cost:** AI agents often remember older Bevy versions. The pin, the "read the source" rule and compiling examples address that.
- **Cost:** a cooking step for every model.

## Revisit if
Cooked files are too large or slow to load, or a Bevy limit blocks a milestone gate.
