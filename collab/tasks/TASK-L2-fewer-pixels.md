# L2: Draw fewer pixels and join shifted pictures

- **Status:** UNFINISHED TRIAL, saved on 26 December 2026. Don't merge
- **Owner:** Render lane
- **Branch:** `m2/l2-fewer-pixels`

`Smoothing::Fewer(share)` in a look draws the scene smaller, and `cinema/join.wesl` joins the pictures of several frames into a full one.

## State
Film `past` (a ship sails by), error against a film with four times the pixels. Smaller is better. All software drawing; speed on an M1 isn't measured.

| Version | Error | PSNR | Ropes kept | Ropes broken |
|---|---|---|---|---|
| Today's smoothing, full size | 3.53 | 30.8 | 58% | 23% |
| Half size, saved here (`m1`) | 4.83 | 28.3 | 39% | 46% |
| Half size, ropes half as wide (`l1`) | 4.64 | 28.9 | 36% | 49% |

- Sails, hull and water look good in motion. The thinnest ropes still look dotted.
- What helped: water keeps less history; a pixel starts over only if what is there now was hidden before; near samples count more in the color check; the least rope width follows the finished picture (`surface/thin.wesl`).
- What didn't help: trusting what lies behind an edge; longer history at edges.

## Next
1. Two-thirds size, and the film with a moving camera (`pan`). Both were cut off and have no result.
2. Remove the environment knobs `ENG_J`, `ENG_K`, `ENG_M` and `ENG_S` from `join.rs`. The saved version used `ENG_K=2.3 ENG_J=1,1.5,12,0.5 ENG_M=1,1.5,1,3`; without them the defaults are worse.
3. Look at people's hair, then show a still pair and a short film.

The scenes, the look and the scoring script are in `tools/join-trial/`. They hold paths of the machine they ran on. That folder goes before this is finished.
