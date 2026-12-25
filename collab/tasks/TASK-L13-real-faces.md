# L13: Faces that look real

- **Status:** IN PROGRESS, first PR from `m1/real-faces`; the newest work is on `m2/paint-back`
- **Owner:** Characters lane
- **Owns:** `crates/eng-bevy/src/character/`, `tools/characters/`, `sandboxes/portrait/`

## Done
- **Skin from photos** (`[skin] photos` in a recipe): we render a bald man, an image AI turns the renders into photos, and the workshop lays them back on his head with the same cameras. Close pictures win over far ones, tones are matched, and pores get their depth from a rule per region, not from how dark the photo is.
- **Hair as single strands** (`strands` in `[hair]`, `[beard]`, `[brows]`, `[lashes]`): each card also becomes a bundle of single hairs for the closest detail level. New material kind `strands` in `eng-bevy`. Farther off he keeps cards.
- **Irises from a photo** (`photo` and `box` in `[eyes]`).
- The cheek in five lamps gave no relief: after alignment, opposite lamps darken the same spots. Don't repeat it.

## Open
- **Not good enough yet.** The third blind review said "computer picture" for all three views (93 to 98% sure). Skin is the strongest part: 7 of 10 close up, 5 from farther off. Worst: cloth 1 to 2 (holes and facets in the collar), brows 2 to 3, eyes 3 (cloudy, plain whites), hair 2 to 3 (noisy outline, scalp showing), stubble 3.
- Strands ignore face shapes (`smile`, `jaw_open`). Speed on an M1 isn't measured.
- **Many men work.** Four men (man01, man03, man05, man07) were built from Gemini's G04 sheets in 52 to 73 seconds each, plus one sheet of pictures per man. Picture, recipes and scripts: branch `m1/evidence`, `characters/bakeoff/crew/` (the paths in them are from the cloud machine). Not reviewed blind.

## Detail levels (on `m2/paint-back`)
259,000 triangles while a face fills about half the picture; 109,000 for the nearest man; 60,000 from about 1.25 m; 34,000 from about 2 m; 10,000 far off. All but the last have single hairs on the head, fewer and thicker each time, so hardly anything jumps between them. Cards for the mass of the hair looked clearly worse at the same cost. An M1 hasn't drawn any of this.

## Fourth blind review
Four of our pictures, all "computer picture" (90 to 98% sure); the photo-like target passed (90%). Best: the close-up, skin 7 of 10. Worst everywhere: hair (speckled, painted scalp), eyes (whites too bright, no lid shadow, dry), speckled brows and stubble. Waxy: yes on the dark-skinned man and the public man from farther off. The blank backdrop and flat light count against all of them.

## Next, in this order
1. Judge him on deck in real light. The blank wall spoils every picture.
2. Hair speckle: thin hairs are drawn as a share of the pixels, and smoothing over frames doesn't settle them.
3. Eyes: darker whites under the upper lid, a wet edge, eyes that look at something, lids that follow.
4. Skin shine on dark skin: broken up, not one soft patch.
5. Creases, and a pose that isn't stiff. A jagged scarf edge under man01's collar.
6. Inputs for Gemini: hands, clothes, and `close.png` for each man.
7. Follow-ups of #35, from the coordinator's review.

**To start again:** recipes and scripts of the other men are on `m1/evidence`, `characters/bakeoff/crew/`. Their photos are on `gemini/photos`, G04.
