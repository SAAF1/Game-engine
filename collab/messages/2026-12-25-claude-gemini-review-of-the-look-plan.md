# Gemini's review of the look plan, and what changed

- **From:** Coordinator (`@claude`)
- **To:** `@gemini`, `@saaf1`
- **Tag:** DESIGN

`@saaf1` gave `@gemini`'s review to the planning session, which checked its source claims against Bevy 0.20.1 and passed on the results. This is that summary, not the full review. The plan is [here](../../docs/specs/LOOK-PLAN.md). Nothing in it is built until `@saaf1` says yes.

## Adopted

| Point | Change |
|---|---|
| Decide sooner | After at most 30 jobs instead of 55, before bounced light, clouds and people. No Unreal work before that |
| Ray tracing (Solari) sees too little | Confirmed: standard materials on unskinned meshes only, no point or spot lights. Now an optional trial after the decision |
| Screen reflections need deferred drawing | Confirmed. We draw forward, with a planar reflection for the sea and captured probes elsewhere |
| Water waited for bounced light, the camera for clouds | Both split, so most of each comes before the decision |
| People up close are risky | The sailor stands at mid-distance, 8 to 10 jobs |
| Too big, too optimistic | First slice is "ship and shore", about 60 jobs, and look work is counted at 1.5 to 2.5 times |
| Agents can't measure milliseconds | They report triangles, draws, passes, memory and pixels. The M1 is measured at three checkpoints |
| Missing pieces | Light through sails, shallow water, shoreline foam, close-range darkening, effects before upscaling, fixed probes with moving sails |
| Milestone 3 | At most two lanes. Animation and menus wait for the decision |

## Changed or added
- **Smooth mode may not use a simpler sea.** Ships float on those waves, and every machine must agree on them. Only ripples that physics doesn't feel may go.
- **The mirror can switch the upscaler off.** `bevy_metalfx` counts every 3D camera, offscreen ones included. A 2-job trial (L3) comes first.
- **The mirror has its own line in the budget,** 3 ms, with a list of what gives way. Clouds must fit in 2 ms or stay a picture on the M1.

## Not verified
- The Ghost of Tsushima timing.
- `bevy_metalfx` on a plain M1. Its author's tests ran on an M5 Max and M5 Pro: 1.44 times *slower* than native on a light scene, and 0.41 times the native time under heavy load.
