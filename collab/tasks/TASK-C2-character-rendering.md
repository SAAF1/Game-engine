# C2: Skin, eyes, hair and cloth rendering

- **Status:** IN REVIEW
- **Owner:** Characters lane, same thread as C1
- **Gates:** None. This test runs beside Milestone 1 and doesn't block it
- **Owns:** `crates/eng-bevy/src/character/`, `sandboxes/portrait/`
- **Depends on:** R1, and a head from C1. Write the shaders against the public man if the sailor isn't ready

## Goal
Characters that look right in any light, for any game.

## Build
- **Skin:** light that sinks in and comes out red at ears, nose and shadow edges, two layers of shine, and pore detail that holds up close.
- **Eyes:** a clear front surface with the iris behind it, a wet edge and soft shadow from the lids.
- **Hair:** a shine that runs along the strands, light passing through, soft edges, and sorting that doesn't flicker.
- **Cloth:** weave detail, soft fuzz at the edges, and light through thin fabric.
- Quick pictures without a GPU, using the tools from R1 and R2: many looks from one loaded man, small or cropped.
- Cheaper versions for the Low tier and for men far away.
- `sandboxes/portrait/`: loads one man, plays any clip, sets a face expression, and renders fixed cameras headless in four lights: low morning sun, noon, overcast, lantern. It needs no scenario or simulation, so no interface changes.

## Done when
- [x] The portrait renders in all four lights from the same files, with no per-light changes
- [x] Before and after pictures for each of the four materials, on the public man
- [x] Cost reported per character at each detail level. Speed on a real M1 is **not measured**
- [ ] (sheet sent 2026-12-25, waiting for the answer) One sheet in your own chat with `@saaf1`: the sailor in morning, noon and lantern light beside the target photo. **`@saaf1` decides if we make more**

## Known facts
- Bevy 0.20.1 has clearcoat, anisotropy and diffuse transmission. No built-in skin scattering or hair shading was found, so expect to write both. Check the pinned source first.
- Bevy doesn't make mipmaps for PNG textures, and hair sparkles without them. `AlphaToCoverage` looked slightly better than `Mask` for hair.
- Never put pictures of the sailor or the photo in this public repo or its PRs. Show them in chat.

## Progress and result
*(keep this current: what is done, what is next, PR link, evidence)*

**2026-12-25.** All four materials work on both men, in all four lights, from the same files.

| | What it does |
|---|---|
| Skin | Light creeps round curves and past shadow edges, red farthest. Thin places such as ears let light through. A dull and a sharp shine. Repeating pores |
| Eyes | The iris lies behind a clear front and light bends on its way in. Lids shade the ball. Wet line and lashes |
| Hair | Two shines along the strand, each hair its own, light from behind. A card fills as much of a pixel as its hairs cover, so cards add up without sorting. The depth pass, the shadows and the picture use one rule. Works with one sample (as the game draws) and with four |
| Cloth | Threads up close, fuzz at the edges, some light through thin cloth |

**Cost of one man** (the public man)

| Level | Triangles | Face shapes in memory |
|---|---|---|
| 0 | 126k | 4.0 MB |
| 1 | 43k | 0.9 MB |
| 2 | 12k | none |

His textures are 18.0 MB as BC7, shared by all levels.

**Cost.** One frame of his face, 720 x 960, on a cloud machine without a GPU. Repeated runs differ by 15 to 25 ms.

| | ms |
|---|---|
| Bevy's plain material | 434 |
| High | 515 |
| High, without light sinking into skin | 486 |
| High, with TAA instead of SMAA | 544 |
| High, with four samples and no ambient occlusion | 620 |

Turning off pores, grease, eye depth, hair's white shine, cloth threads or thin cloth, one at a time, saved less than the runs differ by. The sinking light is the only single effect worth switching off here: it asks for each light's shadow twice more. Speed on a real M1 is **not measured**.

**The dots in hair** come from drawing with one sample and nothing to average it. Bevy's TAA takes them away, and turning him 1 and 4 degrees a frame showed no smearing. Pictures: `characters/c2/dots.png` on `m1/evidence`. The game needs TAA on its camera, which needs motion vectors for water first (Render). Four samples cure it too, but Bevy can't combine them with ambient occlusion.

**Known limits**
- The shirt is very wide. Its armpit opens with the arms up (C1).
- Skin scatters light by a formula per point, not by blurring across the screen. Fine at these distances, not tried closer.
- Mipmaps are made while loading if a file has none. Cooked files bring their own.
- The cooked public man is 24 MB, so only his raw file (9.6 MB) is in the repo.
- `Low` isn't tied to the engine's quality tiers yet: Render owns those.

**Follow-ups, worst first** (from the coordinator's look at the public man)
1. Fringe: a row of same-sized wedges. Vary clump size, length and direction, and add stray hairs.
2. Brows look a little drawn on: finer hairs, varied in length and direction, denser in the middle.
3. Hair is nearly black with a gray sheen at noon. Warm it and soften the second shine.
4. Eyes: whites too even, stare too fixed. Darker towards lids and corners, a wet line on the lower lid, gaze slightly off the camera.
5. Skin is one orange tone. Redder nose, cheeks and ears, cooler jaw, less saturation.
6. Kerchief ends are ragged.

**Next:** those follow-ups, and `@saaf1`'s answer about making more men.
