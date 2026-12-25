# Milestone 2: One breathtaking scene

- **Status:** Proposed
- **Track:** Look. Runs beside [Milestone 3](./SPEC-M3-any-game.md)
- **Why:** [the look plan](./LOOK-PLAN.md)
- **Goal:** one small scene that makes people say wow, running well on an M1 and better on a 4090.

## The scene
A two-masted ship under way in late sun, broken clouds and a fresh breeze, with a sailor at the rail. Three fixed views, each in low sun, noon and overcast:

| View | Proves |
|---|---|
| **A. The ship from the water** | Sea, sky, clouds, hull, wake, scale |
| **B. On deck, at eye level** | Wood, rope, iron, wet planks, bounced light, a person |
| **C. Ashore: a stone boathouse** on a pebble shore, seen from outside, then from inside looking out | The same tools without a ship, and light through a window |

The public scene uses the generated brig, CC0 scans and the public man. The real ships and the sailor use the same recipe privately, shown only in chat.

## Stage A: measure and choose, about 15 jobs

| Job | Builds | Jobs |
|---|---|---|
| **L1 Real numbers** | GPU time per pass on Metal, which Bevy can't do. One benchmark: double-click, 90 seconds, one text file. Mac and Windows | 4 |
| **L2 Quick wins** | A scanned CC0 sky for background, light and reflections. Smoothing over several frames, better filtering, sharper shadows. No contact shadows: [the experiment](./LOOK-PLAN.md#what-the-look-experiment-showed) showed almost no gain. Before and after pictures | 2 |
| **L3 Upscaling** | MetalFX on Macs and DLSS on NVIDIA behind one switch. Review `bevy_metalfx` for quality and license before adopting it. Moving water and people must leave no trails | 6 |
| **L4 Drawing order** | Test forward against deferred on the scene, then decide by ADR. Deferred gives screen reflections but loses occlusion culling in Bevy | 3 |

## Stage B: the scene, about 89 jobs

| Job | Builds | Waits for | Jobs |
|---|---|---|---|
| **L5 Bounced light** | Sky visibility stored in probes and relit by the live sky. Probes that travel with a ship. Reflections captured from the scene, not only the sky. Baked by our own tool, on a CPU | L4 | 14 |
| **L6 Shadows** | Soft with distance, stable, far enough for a fleet, cached where nothing moves. Cloud shadows | L4 | 6 |
| **L7 Spectral sea** | A real wind-sea spectrum in several sizes, on the GPU for pictures and in `f64` on the CPU for physics. Still a pure function of seed and time | O3 | 8 |
| **L8 Living water** | Light through crests, foam that lingers, wake and bow wave, spray, reflections of ships, wet hull line | L7, L5 | 10 |
| **L9 Sky** | Volumetric clouds that light the scene and cast shadows, haze with shafts of light | L3 | 12 |
| **L10 Real surfaces** | A scanned CC0 library with one naming rule. Detail up close, layers, wear, wetness that darkens and shines. Shared between models and compressed, so a detailed ship fits the M1's memory. Text files | L2 | 8 |
| **L11 The set** | Hulls with real plank edges, rails and bolts instead of a smooth shell. Rigging, blocks, coiled rope, casks, lanterns, the boathouse, shore. Detail levels made by the cooker | L10 | 10 |
| **L12 People** | Skin that lets light in, eyes with depth, hair with a real shine, cloth. Continues C2. Cards on the M1, strands later | L5, C2 | 16 |
| **L13 The camera** | Exposure, film-like contrast, glare, depth of field, a little grain. One look, set in a text file | L9 | 5 |

**Decision point 1** comes when L5, L7, L9 and L10 first stand in one picture. See [the way out](./LOOK-PLAN.md#the-honest-way-out).

## Stage C: scale and polish, about 26 jobs

| Job | Builds | Jobs |
|---|---|---|
| **L14 Fits any machine** | Quality ladders, automatic choice on first start, a governor that holds the frame rate | 6 |
| **L15 The 4090** | Trial of Bevy's ray tracing (Solari) with DLSS, longer shadows and views, denser sea | 8 |
| **L16 Memory** | Texture and geometry budgets enforced per machine. No streaming yet | 4 |
| **L17 Rounds** | Fix the worst thing in the picture, then judge again. At least three rounds | 8 |

Total about **130 jobs**, realistically 110 to 180.

## Gates

| # | Gate | Pass means |
|---|---|---|
| 1 | **Wow** | `@saaf1` says yes to all three views, in motion. Only their yes counts |
| 2 | Blind look | Before `@saaf1` is asked: a fresh reviewer sees each picture beside three photos of the same subject and light, scores light, materials, water or skin, scale and detail from 1 to 5, and names the worst fault. No score under 4 |
| 3 | M1 speed | On `@saaf1`'s Mac, a plain M1, shown at its full 2560 × 1600: at least 30 fps in Beautiful and 60 in Smooth, for 99% of frames, still true after ten minutes of heat. Gate 1 is judged in Beautiful. **Not measured** until it is run there |
| 4 | 4090 speed | At least 60 fps at 4K with the extra effects. Same rule |
| 5 | Scaling | Quality changes while running. When the load doubles, the governor recovers the frame rate within one second, without visible jumps |
| 6 | Steady picture | No trails, flicker, popping or crawling edges in a slow 20 s move. Measured between frames, then judged |
| 7 | One world | The same scene and materials on every machine. Only quality steps differ |
| 8 | Physics still true | Milestone 1's gates pass with the spectral sea, including drawn against simulated height |
| 9 | Not only ships | View C passes gates 1 and 2 too |

## Working rules
- Every look change shows before, after and the reference photo, with its cost.
- Reference photos need a license that allows storing them here. Otherwise link to them.
- Mac pictures of public scenes come from CI's Mac GPU, everything else from our software renderer. Neither says anything about speed.
- Private ships, the sailor and his photos never enter this repo or its CI.
- No effect is added because it exists. It has to win a comparison.

## Risks

| Risk | Answer |
|---|---|
| A plain M1 can't carry every effect at once | Each job states its cost there before it is accepted. The scene is composed for what fits: one ship, one shore, few people |
| We tune blind, without a real GPU | L1 first. One run on each machine. A rented GPU costs money, so only with `@saaf1`'s yes |
| Young crates for upscaling | Wrap them, pin them, and be able to go without |
| Baked light and moving things don't mix | Probes that travel with the ship. Test it first in L5, with a 3-job trial |
| People stay uncanny | They stand at mid-distance until they pass up close. The scene must work without a close-up |
| Everything takes rounds | L17 is planned, and decision point 1 stops us from polishing the wrong thing |
