# Evening pictures (unfinished)

- **Status:** STOPPED on 2026-12-26, 23:20 UTC, to save the work. `m2/evening-pictures` joins many lanes' unfinished branches for pictures only. **Never merge it.**
- **Owner:** Sim lane

## Done, in `sim/evening/` on `m1/evidence`
`a-golden`, `a-overcast` (both also beside the target), `man-golden` and `deck-golden`. The `quick-*` ones are small first tries.

## Left
- View C (`c_shore`, at 5 s, a calm moment between waves) at full size, and the deck with `still-golden-behind`.
- The water near the camera looks too soft. It isn't the smoothing over frames, nor the mesh that a shore needs: both were switched off in tests, with almost the same result. The cause isn't found.
- The man: his right sleeve has a tear at the shoulder, and his right hand is stiff.
- Bow spray looks like torn paper, and single tufts of it stand on far waves.

## How the pictures were made
1. `tools/cooker`: `npm ci`, `npm run detailed-ship`, `npm run shore`.
2. The man with his hand on the rail: in `tools/characters`, `python -m man.add_clip ../../assets/cooked/public_man/public_man.glb ../../out/man/public_man.glb beside_rail`, then copy `public_man.model.ron` beside it. It needs numpy, scipy, numba, opencv-python-headless and pillow.
3. `eng-shot scenarios/<scene>.scenario.ron --width 3840 --height 2160 --camera <camera> --mirror --light <light> --look assets/looks/<look>.look.ron --out <folder>`, then scaled down to 1920 x 1080. About 8 minutes each.

| Picture | Scene | Camera | Light | Look |
|---|---|---|---|---|
| a-golden | `m2_detailed` | `a_ship` | sunset | `still-golden-behind` |
| a-overcast | `m2_overcast` | `a_ship` | overcast | `still-golden` |
| man-golden | `m2_detailed` | `man` | sunset | `still-golden-side` |
| deck-golden | `m2_detailed` | `b_deck` | sunset | `still-golden` |

## Worth keeping for `main`, each as its own pull request
- `Object::push`: a constant force such as sails, in `eng-sim`.
- `Person::stands`: the clip someone stands with.
- The movement `beside_rail` in `tools/characters/man/moves.py`, and `add_clip.py`.
- The scenes `m2_detailed`, `m2_detailed_shore` and `m2_overcast`. They are written by hand here and should come from a test, as the `m1` scenes do.
