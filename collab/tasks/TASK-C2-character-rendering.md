# C2: Skin, eyes, hair and cloth rendering

- **Status:** OPEN
- **Owner:** Characters lane, same thread as C1
- **Gates:** None. This test runs beside Milestone 1 and doesn't block it
- **Owns:** `crates/eng-bevy/src/character/`
- **Depends on:** R1, and a head from C1. Write the shaders against the public man if the sailor isn't ready

## Goal
Characters that look right in any light, for any game.

## Build
- **Skin:** light that sinks in and comes out red at ears, nose and shadow edges, two layers of shine, and pore detail that holds up close.
- **Eyes:** a clear front surface with the iris behind it, a wet edge and soft shadow from the lids.
- **Hair:** a shine that runs along the strands, light passing through, soft edges, and sorting that doesn't flicker.
- **Cloth:** weave detail, soft fuzz at the edges, and light through thin fabric.
- Cheaper versions for the Low tier and for men far away.
- A `character_portrait` scenario with four fixed lights: low morning sun, noon, overcast, lantern.

## Done when
- [ ] The portrait renders in all four lights from the same files, with no per-light changes
- [ ] Before and after pictures for each of the four materials
- [ ] Cost reported per character at each detail level. Speed on a real M1 is **not measured**
- [ ] One sheet in chat: the sailor in morning, noon and lantern light beside the target photo. **`@saaf1` decides if we make more**

## Known facts
- Bevy 0.20.1 has clearcoat, anisotropy and diffuse transmission. No built-in skin scattering or hair shading was found, so expect to write both. Check the pinned source first.
- Bevy doesn't make mipmaps for PNG textures, and hair sparkles without them. `AlphaToCoverage` looked slightly better than `Mask` for hair.
- Never put pictures of the sailor or the photo in this public repo. Send them in chat.

## Progress and result
*(keep this current: what is done, what is next, PR link, evidence)*
