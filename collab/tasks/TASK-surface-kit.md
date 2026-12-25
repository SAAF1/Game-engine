# TASK: Photos become surfaces

- **Status:** OPEN
- **Owner:** `@gemini`, branch `gemini/surface-kit`, new folder `tools/surface-kit/`
- **Reviewer:** the Assets lane
- **Milestone / gate:** 2, L10 surfaces and L12 people
- **Crates touched:** none that exist on `main`

## Goal
One command turns a flat photo from `gemini/photos` into the three pictures our cooker already reads, so that sails, planks, rope and clothes finally look like the real thing.

## Makes
From one photo: `<name>_diff.webp` (color), `<name>_nor.webp` (bumps), `<name>_arm.webp` (shade, roughness, metal), and a `<name>.surface.json`. The format is in [`assets/surfaces/README.md`](../../assets/surfaces/README.md); compare with the files there, bit depth and the direction of green in the bumps included.

## Known facts
- Python with `numpy`, `opencv-python-headless` and `Pillow`, and `bpy==5.3.1` for the comparison picture. Nothing else.
- Inputs: G10 (six cloths, 10 × 10 cm), G15 (eight ship materials, sizes in `REQUESTS.md`), later G16.
- A photo has light and shade in it. Take slow changes in brightness out of the color, or the repeat shows from afar.
- Bumps from one photo are a guess. For woven things use the known structure: threads are round, the gaps are deep. Dark stains are not holes.
- Seams, reef bands and patches must not repeat every meter. Make them separate pictures with a mask, to be laid on where a sail really has them.
- For planks give the place of each board (`boards`, 0 to 1), as `deck.surface.json` does.

## Done when
- [ ] One command makes the same bytes twice, on Linux with a CPU only
- [ ] Repeats without a visible edge: the step across the edge is no larger than between neighbors inside, measured
- [ ] A 4 × 4 repeat seen from afar shows no pattern. Picture in the pull request
- [ ] `cook-surfaces.mjs` accepts every surface. Masked pictures are extra files; a request in `collab/requests/` says what the cooker and shader would need
- [ ] Before and after in Blender: a sphere and a flat piece in low sun, today's `canvas`, `rope`, `deck` and `tarred` beside the new ones
- [ ] At most 10 MB committed. The rows for `assets/CREDITS.md` stand in the pull request's text
