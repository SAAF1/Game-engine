# L13: Faces that look real

- **Status:** IN PROGRESS, branch `m2/paint-back`, on top of `m2/l12-people`
- **Owner:** Characters lane
- **Owns:** `crates/eng-bevy/src/character/`, `tools/characters/`, `sandboxes/portrait/`

## Done
- **Skin from photos** (`[skin] photos` in a recipe): we render a bald man, an image AI turns the renders into photos, and the workshop lays them back on his head with the same cameras. Close pictures win over far ones, tones are matched, and pores get their depth from a rule per region, not from how dark the photo is.
- **Hair as single strands** (`strands` in `[hair]`, `[beard]`, `[brows]`, `[lashes]`): each card also becomes a bundle of single hairs for the closest detail level. New material kind `strands` in `eng-bevy`. Farther off he keeps cards.
- **Irises from a photo** (`photo` and `box` in `[eyes]`).
- The cheek in five lamps gave no relief: after alignment, opposite lamps darken the same spots. Don't repeat it.

## Open
- **Not good enough yet.** A blind review of the version before the close-up photos said "computer picture" with 96 to 97% certainty. Worst first: hair, brows and stubble, then eyes and cloth. The present version hasn't been reviewed.
- The recipe with photos isn't in the repo yet, because its pictures lie on `gemini/photos`. They need a row in `assets/CREDITS.md`.
- Strands ignore face shapes (`smile`, `jaw_open`), and there are about a million triangles of them. Speed on an M1 isn't measured.
- `cargo xtask check --all` and `cargo xtask shaders` haven't been run on this branch.
- Next: a second man from his G04 sheet, with minutes counted.
