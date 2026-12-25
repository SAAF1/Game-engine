# ADR-009: The look comes first, on one world for every machine

- **Status:** Accepted by `@saaf1` on 2026-12-25. Asked "Do you approve the new plan, with the gorgeous ship and shore scene next?", they answered "Yes execute everything"
- **Date:** 2026-12-25
- **Deciders:** `@saaf1`

## Summary
The next milestone is one breathtaking scene. The same scene, materials and waves run on an M1 and a 4090, at different quality. If that scene doesn't impress `@saaf1`, we compare with Unreal before building more on Bevy.

## Context
`@saaf1` wants photoreal pictures that scale from a plain M1 MacBook Pro to an RTX 4090, and worries about a "2010" look. The old roadmap put features first and had no gate for beauty. Evidence is in [the look plan](../specs/LOOK-PLAN.md).

## Decision
1. **Beauty is a gate.** `@saaf1`'s yes is required, after a blind comparison with photos by a reviewer who didn't make the picture.
2. **Two tracks.** Look and systems run side by side, so the renderer doesn't block everything else.
3. **One world.** Precomputed sky visibility with live relighting on every machine. No scene, material or gameplay may need ray tracing. Bevy's own (Solari) is only a trial after the decision point: in 0.20.1 it sees standard materials on unskinned meshes, so our water, wet hull, skin and hair would be missing. Quality steps never change the waves that ships float on.
4. **Temporal upscaling is part of the design:** MetalFX on Macs, DLSS on NVIDIA. Every moving surface provides motion data.
5. **Each effect is a ladder** with a measured cost, controlled by a governor. The plain M1 is designed for first, with a 30 fps "Beautiful" and a 60 fps "Smooth" mode.
6. **Windows uses Vulkan.** In Bevy 0.20.1, DLSS needs it, and GPU culling doesn't work on DirectX 12.
7. **Forward drawing, with a planar reflection for the sea.** Screen-space reflections need deferred drawing, where Bevy calls occlusion culling "unspecified behavior".
8. **The decision point** comes after at most 30 jobs. If the first combined picture disappoints, we compare with Unreal 5. No Unreal work before that.

This replaces the quality tiers' silence on upscaling, their Ocean and reflections rows for work after Milestone 1, and the order of the roadmap after Milestone 1. All other tier budgets stay in force.

## Alternatives considered
- **Continue features first:** the look would be fixed last, when changing it costs most.
- **Switch to Unreal now:** a higher ceiling on the 4090. But Nanite excludes the M1, binary scenes are hard for agents to read and merge ([ADR-001](./ADR-001-bevy-and-portable-sim-crates.md)), and light, materials and art would still be our work.
- **Our own `wgpu` renderer:** full control, but it rebuilds what Bevy already does well before the first good picture.
- **Aim only at the 4090, cut down later:** it rarely ends well for the smaller machine.
- **One simple look for both:** wastes the 4090 and still needs all the light work.

## Consequences
- **Good:** we learn early whether this can be gorgeous.
- **Cost:** about 60 jobs if smooth, more likely 90 to 150, before the first storm or broken mast.
- **Risk:** no agent has a real GPU. Speed stays unknown until `@saaf1` runs the benchmark.

## Revisit if
The decision point fails, Bevy gains bounced light for older GPUs, or the M1 stops being a target.
