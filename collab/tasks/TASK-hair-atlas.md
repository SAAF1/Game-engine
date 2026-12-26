# TASK: Hair and beard cards from real strands

- **Status:** OPEN
- **Owner:** `@gemini`, branch `gemini/hair-atlas`
- **Reviewer:** the Characters lane
- **Milestone / gate:** 2, people
- **Crates touched:** none. Only the new folder `tools/hair-atlas/`
- **Depends on:** nothing

## Goal
`strand_picture()` in `tools/characters/man/hair.py` draws hairs as flat grey lines. Replace the picture, not the code: grow real 3D strands in headless Blender and render them flat from the front onto one picture that fits the same cards.

## What to deliver
- `make.py`: one command, `bpy==5.3.1` as in `tools/characters`, CPU only, no downloads.
- Two sets, `head` and `beard`. The `beard` set has coarser, curlier hairs with uneven tips. Copy the look from the pictures in G06 and G07 on the picture branch, `claude/relaxed-mccarthy-flg182`.
- It grows its own strands, and also accepts strands from a file: `.npz` with `points` (strands × points × 3, meters, root first) and `radius` (strands × points, meters). The public man's own strands are ready to use: `characters/bakeoff/strands/public_man_hair.npz` and `public_man_beard.npz` on branch `m1/evidence`. 81,963 hairs with 7 points and 9,725 with 4. He faces +X, y is up. They also hold a linear color for each point.
- For each set, a **shade** picture in exactly the layout of `strand_picture()`: 2048 × 1024, eight columns from dense to a single hair, roots at the top, grey shade in RGB, cover in alpha, 4 clear pixels at each column's sides.
- For each set, a second picture of the same layout: hair direction in red and green, darkness between roots in blue, a number per strand in alpha.

## Done when
- [ ] The same seed gives the same pixels twice, in under 10 minutes on a cloud machine
- [ ] Measured in the picture, hairs in the first seven columns are 0.06 to 0.1 mm wide on a 2.5 mm card, beard hairs up to 0.15 mm. The last column is one hair for a narrower card: keep its width as it is now
- [ ] The share covered in each column is within 10 points of the current picture, so hair doesn't get thinner or thicker
- [ ] One image shows, in the same light: 3D strands, the new cards, the old cards, and the photo from G06 or G07
- [ ] No more than 6 MB committed

The Characters lane plugs it into the workshop. Don't edit `tools/characters`.

## Review of #79 at adcbedb: fix first
Right as it is: layout, cover down to mip 4, direction signs, widths of the head's hairs, the same bytes twice, nothing copied. The head set can be tried now. The beard looks like cut pipes.

- [ ] **Hairs are squashed flat against the card's edges** (`make.py:312`, and `:554` for `--npz`): `np.clip` turns them into straight upright bars. 8 of 92 beard hairs; with the public man's own strands 24 of 140 and 28 of 156. Let them bend back, or leave them out.
- [ ] **Beard roots are flat-cut ends** about 10 px wide, up to a quarter of the way down the card (`:327`, 0.80 against 0.48 for the head), with smooth, even shafts. Narrower roots, some variation in width.
- [ ] **Root darkness is applied up to three times:** a painted ramp in the shade (`:743`), baked light (`:686`), and the recipe's own `root`. Bake only what neighboring hairs really shade. In `*_data`, blue is mostly a painted ramp too (`:810`): the lone hair in column 7 has 0.49 at its root with nothing beside it.
- [ ] **The tests don't look at the pictures:** all 7 still pass with the sideways direction flipped, a flat grey shade, a shade 4 times too dark, or three identical columns. Each of these four must fail.
- [ ] **`compare.jpg` favors the new cards:** only they get the extra darkening (`:1442`). Same treatment for both.
- [ ] Blue is grainy (1 ray, `:804`); the README's packages lack `numba`; missing photos silently become grey panels (`:1477`).
- [ ] Say in the README that `*_shade.png` is sRGB, while the workshop's own `strand_picture()` returns linear grey.
