# ADR-003: Dedicated Repo (`SAAF1/Game-engine`), Protecting `Abraham` & `Dragon-Rider`, and Asset Compatibility

- **Status:** Accepted
- **Date:** 2026-12-24
- **Deciders:** `@saaf1`, `@gemini`

## Plain-English Summary
We are building the custom engine inside its own clean repository (`SAAF1/Game-engine`) while leaving **`SAAF1/Abraham` (`hms-victory`)** and **`SAAF1/Dragon-Rider` (`DragonSky`)** completely untouched as standalone Three.js games—and designing our engine to directly load all their 3D models, textures, facial expressions, and motion clips with zero re-modeling.

## Context
Both existing games were inspected in depth before writing any code:
- **`SAAF1/Abraham` (`hms-victory`)**: Massive 150-file Three.js/JS sailing game across 6 active branches (`claude/laughing-gauss-aiherg`, `abraham-everywhere`, `abraham-hulls`, `abraham-interiors`, `abraham-sailors`, `gemini-photos`) with 11 ship classes, walkable decks, 800-man crew, Blender scripts, and Kimodo mocap clips.
- **`SAAF1/Dragon-Rider` (`DragonSky`)**: Active Three.js `WebGPURenderer` + TypeScript open-sky dragon game (`1695fee`) with ~60 bespoke `three/tsl` shaders, 46 `.glb` models, 30+ facial morph targets, and pure-TS flight math (`stepFlight()`).

Porting either live game wholesale onto a new native engine would require rewriting ~80–85% of their Three.js/TSL/DOM code and carries high visual regression risk on hard-won polish.

## Decision
1. **Clean Dedicated Repo:** Build the reusable Rust engine solely in **`SAAF1/Game-engine`**. Never mix Rust engine crates into `SAAF1/Abraham` or modify `SAAF1/Dragon-Rider`.
2. **Strict Separation of Game & Engine:** All `crates/eng-*` crates remain 100% game-agnostic; maritime and aerial/dragon testbeds live only under `sandboxes/` (`maritime-slice`, `aerial-slice`, `physics-lab`).
3. **First-Class Asset Compatibility Contract:** Our engine natively supports every format already used by your Blender / `TRELLIS.2` / `Kimodo` art pipelines:
   - **glTF 2.0 (`.glb` / `.glb.gz`)** with **`EXT_meshopt_compression`**, **`KHR_mesh_quantization`**, and **`KHR_texture_basisu` (KTX2)**.
   - **Skeletal Skinning (DQS) + 30+ Morph Targets (Blend Shapes)** for living facial expressions and speech (learned from `Dragon-Rider`'s `face.ts`).
   - **Kimodo `.npz` / glTF animation ingestion** + Foot/Hand IK so flat-ground mocap clips work cleanly on pitching ship decks (learned from `Abraham`).
   - **Pure Simulation Portability:** Aerodynamics (`eng-aero`) cleanly supports both ship sails *and* `Dragon-Rider`-style wing/glider flight (`stepFlight()`).

## Alternatives Considered
- **Building the Rust engine inside `SAAF1/Abraham`:** Rejected—causes severe branch collisions with 6 active Three.js branches and bloats git history with old web/photo assets.
- **Rewriting `DragonSky` or `hms-victory` immediately:** Rejected—high regression risk against already-playable games; better to prove the native engine first on `victory.glb` & `vael.glb` sandboxes, then build next-gen titles (or migrate selectively once the native vertical slice beats the web version).

## Trade-offs & Consequences
- **Wins:** Zero regression risk to existing playable games; 100% reuse of your `.glb` ships, dragons, sailors, textures, audio, and `TRELLIS.2`/`Kimodo` workflows; proves cross-game reusability from Phase 2 onward.
- **Costs / Risks:** Existing Three.js gameplay code doesn't run automatically in Rust. **Mitigation:** Treat `Abraham` and `Dragon-Rider` as reference blueprints when building new native games or sandboxes.

## When to Revisit
Once Phase 7's `maritime-slice` and `aerial-slice` outperform the browser games on M1 and RTX 4080, decide whether to port `hms-victory` gameplay onto `Game-engine` or launch a clean next-gen sequel natively.
