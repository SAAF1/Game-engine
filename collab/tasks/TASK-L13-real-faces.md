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

## Next, in this order
1. Head hair as single strands within the budget: about 150,000 triangles now, so the committed man still has cards there. The scalp shows through black hair.
2. Eyes: a wet lid edge and a clear highlight. Stiff stares.
3. Cloth from the G10 pictures, creases, a pose that isn't stiff.
4. A blind review on deck, not against a blank wall.
5. Inputs for Gemini: hands, clothes, and `close.png` for each man.
6. Follow-ups of #35, from the coordinator's review.

**To start again:** recipes and scripts of the other men are on `m1/evidence`, `characters/bakeoff/crew/`. Their photos are on `gemini/photos`, G04.
