# L13: Faces that look real

- **Status:** IN PROGRESS, PR #96 from `m1/real-faces` holds the newest work
- **Owner:** Characters lane
- **Owns:** `crates/eng-bevy/src/character/`, `tools/characters/`, `sandboxes/portrait/`

## Done
- **Skin from photos** (`[skin] photos` in a recipe): we render a bald man, an image AI turns the renders into photos, and the workshop lays them back on his head with the same cameras. Close pictures win over far ones, tones are matched, and pores get their depth from a rule per region, not from how dark the photo is.
- **Hair as single strands** (`strands` in `[hair]`, `[beard]`, `[brows]`, `[lashes]`): each card also becomes a bundle of single hairs for the closest detail level. New material kind `strands` in `eng-bevy`. Farther off he keeps cards.
- **Irises from a photo** (`photo` and `box` in `[eyes]`).
- The cheek in five lamps gave no relief: after alignment, opposite lamps darken the same spots. Don't repeat it.

## Open
- **Not good enough yet.** The third blind review said "computer picture" for all three views (93 to 98% sure). Skin is the strongest part: 7 of 10 close up, 5 from farther off. Worst: cloth 1 to 2 (holes and facets in the collar), brows 2 to 3, eyes 3 (cloudy, plain whites), hair 2 to 3 (noisy outline, scalp showing), stubble 3.
- The scalp under the hair is dark and shaded now. At the forehead the soft painted edge still shows close up.
- `CharacterDetail::Low` doesn't make single hairs cheaper: about 21 lit see-through layers at 2.5 m. Let Low draw cards from the start, before the second Mac test.
- `cargo xtask shaders` can't see a `vertex_index` or `instance_index` read from a copied struct, which goes wrong on DirectX (naga #2416). For Render.
- Speed on an M1 isn't measured.
- **Many men work.** Four men (man01, man03, man05, man07) were built from Gemini's G04 sheets in 52 to 73 seconds each, plus one sheet of pictures per man. Picture, recipes and scripts: branch `m1/evidence`, `characters/bakeoff/crew/` (the paths in them are from the cloud machine). Not reviewed blind.

## Detail levels
97,000 triangles for the nearest man; 60,000 a little farther; 33,000 across the deck; 10,000 far off and in far shadows. The first three have single hairs on the head, fewer and thicker each time. They are stored as lines, and the engine makes ribbons of them, which keeps his file at 9.8 MB. The 259,000 version for a face that fills the picture isn't in the file: the engine's levels end at 1, a man from head to foot. An M1 hasn't drawn any of this.

## Clothes
The shirt is draped with cells of 0.95 cm instead of 1.65, and the solver remembers which side of each other two layers lie on (`Sides` in `drape.py`), so sleeve and body no longer cut into each other. The mesh is thinned out afterwards. Open: three tiny holes at the hem on his right, frayed bits in the scarf's ends, a small bump on his right shoulder.

**Restart note (paused 2026-12-26 22:45 UTC, waiting for the coordinator):** #130 (`m1/fuller-hair`) got FIX FIRST. The fixes are on `m1/hairline`, unfinished, and his built files there are still the old ones: rebuild with `./build recipes/public_man.toml`. Done there: the flap on his right shoulder (shirt cut 58 cm wide instead of 74), hair right up to the hairline, triangle share by cell size so other men keep theirs, tucked-in end cut off.
Left for #130: one small hole at the hem on his right; fit the `rope` grip to a drawn rope of stated thickness; hands sink 1 to 2.5 cm into a round rail; correct the PR text ("small bump", "no longer cut into each other"). Also open: #138 (`at_rest`), and `m1/nearest-man`, which has no PR yet.

## Fourth blind review
Four of our pictures, all "computer picture" (90 to 98% sure); the photo-like target passed (90%). Best: the close-up, skin 7 of 10. Worst everywhere: hair (speckled, painted scalp), eyes (whites too bright, no lid shadow, dry), speckled brows and stubble. Waxy: yes on the dark-skinned man and the public man from farther off. The blank backdrop and flat light count against all of them.

## Next, in this order
1. Judge him on deck in real light. The blank wall spoils every picture.
2. Fuller hair, without going over the file and triangle limits. (The speckle is gone.)
3. Eyes: darker whites under the upper lid, a wet edge, eyes that look at something, lids that follow.
4. Skin shine on dark skin: broken up, not one soft patch.
5. Creases, and a pose that isn't stiff. A jagged scarf edge under man01's collar.
6. Inputs for Gemini: hands, clothes, and `close.png` for each man.
7. Follow-ups of #35, from the coordinator's review.

**To start again:** recipes and scripts of the other men are on `m1/evidence`, `characters/bakeoff/crew/`. Their photos are on `gemini/photos`, G04.
