# Milestone 2: One breathtaking scene

- **Status:** Accepted. Part 1 is under way, part 2 waits for `@saaf1` at the decision point. Revised after [`@gemini`'s review](../../collab/messages/2026-12-25-claude-gemini-review-of-the-look-plan.md)
- **Track:** Look. Runs beside [Milestone 3](./SPEC-M3-any-game.md)
- **Why:** [the look plan](./LOOK-PLAN.md)
- **Goal:** "ship and shore": one small scene that makes people say wow, running well on a plain M1 and better on a 4090.

## The scene
A two-masted ship under way in late sun and a fresh breeze, close to a pebble shore, with a sailor standing at mid-distance. Three fixed views, each in low sun, noon and overcast:

| View | Proves |
|---|---|
| **A. The ship from the water** | Sea, sky, reflection, hull, wake, scale. The main view for the decision |
| **B. On deck, at eye level** | Wood, rope, iron, wet planks, light through sails, bounced light |
| **C. The shore: a stone boathouse**, no ship in sight | The same tools without a ship, shallow water, shoreline foam |

The public scene uses the generated ship, CC0 scans and the public man. The real ships and the sailor use the same recipe privately, shown only in chat.

## How to read the job counts
"Smooth" is the count if every first try works. Look work rarely does: expect **1.5 to 2.5 times** as many. The decision point therefore has a limit: we look after **30 jobs**, whatever is finished. If time runs short, these give way first: wear and wetness in L10, the bow wave in L8a, grain and glare in L13.

## Part 1: up to the decision, about 29 jobs if smooth

| Job | Builds | Waits for | Smooth |
|---|---|---|---|
| **L1 Real numbers** | One benchmark: double-click, 90 seconds, one text file. GPU time on Metal, which Bevy can't measure. Runs with and without MetalFX | | 4 |
| **L2 Quick wins** | A scanned CC0 sky for background, light and reflections. Smoothing over several frames, better filtering, sharper shadows, close-range darkening on deck details | | 2 |
| **L3 Trial: mirror and upscaler** | Planar reflection and MetalFX running together, see [below](#two-traps) | | 2 |
| **L4 Drawing order** | Forward drawing is the default. A short check that nothing we need is lost, then an ADR | L3 | 1 |
| **L7 Spectral sea** | A real wind-sea spectrum in several sizes, on the GPU for pictures and in `f64` on the CPU for physics. Still a pure function of seed and time | O3 | 7 |
| **L8a Living water** | The ship mirrored in the sea, foam that lingers, wake and bow wave | L3, L7 | 4 |
| **L10 Real surfaces** | A small CC0 library with one naming rule. Detail up close, wear, wetness. Shared between models and compressed. Text files | L2 | 4 |
| **L11a One detailed corner** | A few metres of ship with real plank edges, rail, bolts, rope and a gun. The rest of the side facing view A gets L10's surfaces, and view A is framed on the detailed part | L10 | 3 |
| **L13 The camera** | Exposure, film-like contrast, glare, a little grain. Starts on the sky picture. Effects run before upscaling where they must | L2 | 2 |

**Decision point.** Judged mainly on **view A**. View B has no bounced light yet, so it uses sky light plus darkening in corners, and its caption says so. What follows from a yes or a no is in [the look plan](./LOOK-PLAN.md#the-decision-point).

## Part 2: after a yes, about 32 jobs if smooth

| Job | Builds | Waits for | Smooth |
|---|---|---|---|
| **L5 Bounced light** | Fixed probes that store how much sky each spot sees, relit live. Sails block light as they move. Captured reflections for everything but the sea. Starts with a 2-job trial on a moving ship *(also under consideration, not decided: [interior bounce, volumetric shafts & dust](../../collab/tasks/TASK-L5-L18-volumetric-indirect-dust.md))* | Decision | 8 |
| **L8b Richer water** | Light through crests, spray, wet hull line, shallow water and shoreline foam | L8a | 4 |
| **L11b The set** | The rest of the ship, light through sails, boathouse and shore, detail levels | L11a | 3 |
| **L12 People** | The sailor at mid-distance: skin, eyes, hair and cloth that hold up there. Continues C2 | L5, C2 | 8 to 10 |
| **L3b Upscaling** | MetalFX on Macs, DLSS on NVIDIA, one switch. No trails behind water, ropes or people | L3 | 3 |
| **L14 Fits any machine** | Quality steps, a governor that holds the frame rate, texture and geometry limits per machine | L1 | 3 |
| **L17 Rounds** | Fix the worst thing in the picture, judge again | All | 2 or more |

**First slice: about 60 jobs if smooth, more likely 90 to 150.**

## Later, only after this passes
Volumetric clouds (L9), a boathouse interior, people up close, longer views and denser sea on the 4090, and a trial of Bevy's ray tracing (Solari). About 45 more jobs if smooth.

**L18 Lamps, fog and night**, a rough guess of 8 to 10 jobs more: lanterns and lit windows, their light in fog and on the water, fog banks, moon and stars, exposure for the dark. Pictures to aim at: plates 4 and 8 of the [look-dev plates](../LOOKDEV_BRIG_SUBSYSTEMS.md).

**Under consideration (not decided yet):** expanding L5 and L18 (plus interiors like the boathouse and below-decks) to add warm interior indirect sun-bounce, volumetric light shafts through windows/ports/hatches, and visible dust in suspension. This is a candidate to discuss and assess—not committed yet: [TASK-L5-L18-volumetric-indirect-dust.md](../../collab/tasks/TASK-L5-L18-volumetric-indirect-dust.md).

## Two traps
1. **The mirror can switch the upscaler off.** `bevy_metalfx` 0.5.0 refuses to run when it finds two 3D cameras, and it counts offscreen ones too. An ordinary reflection camera is a second one. L3 tries drawing the reflection in our own view without a camera, and patching the crate if that fails. L3b and L8a aren't planned further until this is settled.
2. **Quality must never change the sea.** Ships float on the simulated waves, and every machine must use the same ones ([ADR-009](../decisions/ADR-009-the-look-comes-first.md)). Low settings may drop only small ripples that physics doesn't feel.

## Gates

| # | Gate | Pass means |
|---|---|---|
| 1 | **Wow** | `@saaf1` says yes to all three views, in motion. Only their yes counts |
| 2 | Blind look | Before `@saaf1` is asked: a fresh reviewer sees each picture beside three photos of the same subject and light, scores light, materials, water or skin, scale and detail from 1 to 5, and names the worst fault. No score under 4 |
| 3 | M1 speed | On `@saaf1`'s plain M1, shown at 2560 × 1600: at least 30 fps in Beautiful and 60 in Smooth, for 99% of frames, still true after ten minutes of heat. **Not measured** until it is run there |
| 4 | 4090 speed | At least 60 fps at 4K at higher quality with DLSS. Same rule |
| 5 | Scaling | When the load doubles, the governor recovers the frame rate within one second, without visible jumps |
| 6 | Steady picture | No trails, flicker, popping or crawling edges in a slow 20 s move. Measured between frames, then judged |
| 7 | One world | The same scene, materials and waves on every machine. Only quality steps differ |
| 8 | Physics still true | Milestone 1's gates pass with the spectral sea, including drawn against simulated height |
| 9 | Not only ships | View C passes gates 1 and 2 too |

## Working rules
- **Agents can't measure milliseconds.** Each job reports triangles, draws, passes, texture memory and pixels shaded. Real milliseconds come from the M1 at three batched checkpoints: at the decision, in the middle of part 2, and at the end.
- Every look change shows before, after and the reference photo. No effect is added because it exists: it has to win a comparison.
- Reference photos need a license that allows storing them here. Otherwise link to them.
- Private ships, the sailor and his photos never enter this repo or its CI.

## Risks

| Risk | Answer |
|---|---|
| A plain M1 can't carry everything at once | [The budget](./LOOK-PLAN.md#starting-budgets) says what gives way first. The scene is composed for what fits |
| No plain M1 number exists for `bevy_metalfx` | Its author tested much faster chips. L1 measures ours with and without it, and we must be able to go without |
| Fixed probes and a moving ship don't mix | The trial at the start of L5 |
| People stay uncanny | Mid-distance only. The scene must work without a close-up |
