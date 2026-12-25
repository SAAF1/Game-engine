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
| Hair | Two shines along the strand, light from behind, soft edges without sorting. Far away, thin hair turns partly transparent instead of vanishing |
| Cloth | Threads up close, fuzz at the edges, some light through thin cloth |

**Cost of one man**

| Level | Triangles, sailor / public man | Textures as BC7 | Face shapes in memory |
|---|---|---|---|
| 0 | 304k / 165k | 55.8 / 16.6 MB | 29.6 / 5.9 MB |
| 1 | 114k / 60k | 13.9 / 4.1 MB | 11.5 / 2.2 MB |
| 2 | 29k / 15k | 0.9 / 0.3 MB | none |

He is drawn in 15 parts. High skin and hair ask for shadows again themselves: skin twice more per light, hair once. One frame of the public man's face at level 0 on a cloud machine without a GPU: 637 ms high, 502 ms low, 493 ms with Bevy's plain material. That only says high costs about a quarter more there. Speed on a real M1 is **not measured**.

**Known limits**
- Hair still reads as clumps up close, most of all when it is very dark. More and finer cards would help and cost triangles.
- The shirt is smoother and roomier than in the target.
- Skin scatters light by a formula per point, not by blurring across the screen. Fine at these distances, not tried closer.
- Mipmaps are made while loading if a file has none. Cooked files bring their own.
- `Low` isn't tied to the engine's quality tiers yet: R1 owns those.

**Next:** `@saaf1`'s answer, then whatever it asks for.
