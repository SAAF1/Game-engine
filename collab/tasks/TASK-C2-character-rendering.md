# C2: Skin, eyes, hair and cloth rendering

- **Status:** OPEN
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
- [ ] The portrait renders in all four lights from the same files, with no per-light changes
- [ ] Before and after pictures for each of the four materials, on the public man
- [ ] Cost reported per character at each detail level. Speed on a real M1 is **not measured**
- [ ] One sheet in your own chat with `@saaf1`: the sailor in morning, noon and lantern light beside the target photo. **`@saaf1` decides if we make more**

## Known facts
- Bevy 0.20.1 has clearcoat, anisotropy and diffuse transmission. No built-in skin scattering or hair shading was found, so expect to write both. Check the pinned source first.
- Bevy doesn't make mipmaps for PNG textures, and hair sparkles without them. `AlphaToCoverage` looked slightly better than `Mask` for hair.
- Never put pictures of the sailor or the photo in this public repo or its PRs. Show them in chat.

## Progress and result
*(keep this current: what is done, what is next, PR link, evidence)*
