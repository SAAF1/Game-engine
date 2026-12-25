# L13: Faces that look real

<<<<<<< HEAD
- **Status:** IN PROGRESS, branch `m2/paint-back`, on top of `m2/l12-people`
=======
- **Status:** IN PROGRESS, first PR from `m1/real-faces`; the newest work is on `m2/paint-back`
>>>>>>> origin/m1/real-faces
- **Owner:** Characters lane
- **Owns:** `crates/eng-bevy/src/character/`, `tools/characters/`, `sandboxes/portrait/`

## Done
- **Skin from photos** (`[skin] photos` in a recipe): we render a bald man, an image AI turns the renders into photos, and the workshop lays them back on his head with the same cameras. Close pictures win over far ones, tones are matched, and pores get their depth from a rule per region, not from how dark the photo is.
- **Hair as single strands** (`strands` in `[hair]`, `[beard]`, `[brows]`, `[lashes]`): each card also becomes a bundle of single hairs for the closest detail level. New material kind `strands` in `eng-bevy`. Farther off he keeps cards.
- **Irises from a photo** (`photo` and `box` in `[eyes]`).
- The cheek in five lamps gave no relief: after alignment, opposite lamps darken the same spots. Don't repeat it.

## Open
- **Not good enough yet.** The third blind review said "computer picture" for all three views (93 to 98% sure). Skin is the strongest part: 7 of 10 close up, 5 from farther off. Worst: cloth 1 to 2 (holes and facets in the collar), brows 2 to 3, eyes 3 (cloudy, plain whites), hair 2 to 3 (noisy outline, scalp showing), stubble 3.
<<<<<<< HEAD
- The recipe with photos isn't in the repo yet, because its pictures lie on `gemini/photos`. They need a row in `assets/CREDITS.md`.
- Strands ignore face shapes (`smile`, `jaw_open`), and there are 1.6 million triangles of them. Speed on an M1 isn't measured.
- `cargo xtask check --all` and `cargo xtask shaders` haven't been run on this branch.
- **Many men work.** Four men (man01, man03, man05, man07) were built from Gemini's G04 sheets in 52 to 73 seconds each, plus one sheet of pictures per man. Picture, recipes and scripts: branch `m1/evidence`, `characters/bakeoff/crew/` (the paths in them are from the cloud machine). Not reviewed blind.

## Next, in this order
1. The color of the plain cape gets onto the men's necks: leave out what the cape hid when the photos are laid on.
2. Eyes: irises from G09, a wet lid edge, a reflection of the real sky. Whites are flat and grey.
3. Brows and stubble after G12: denser in the middle, overlapping, fanning out at the inner end.
4. Hair budget: at most 100,000 triangles for the nearest man, 300,000 for five. Strands only for outline, hairline, brows and stubble, over Gemini's baked cards. Now it is 1.1 to 1.7 million.
5. Cloth from G10, and the holes in the collar.
6. A blind review on deck, not against a blank wall.
7. Inputs for Gemini: hands, clothes, and `close.png` for each man.
8. Follow-ups of #35, from the coordinator's review.
=======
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
>>>>>>> origin/m1/real-faces
