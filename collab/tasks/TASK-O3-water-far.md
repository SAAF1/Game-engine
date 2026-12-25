# O3: Far water

- **Status:** IN REVIEW
- **Owner:** Ocean lane
- **Gates:** 5
- **Owns:** `crates/eng-bevy/src/water/`
- **Depends on:** O2

## Goal
Water that still matches the simulation far away and through a spyglass, above all beside ships.

## Done when
- [x] Mesh detail follows size on screen, with the current field of view
- [x] A fine patch of water around each visible floating hull, covering its waterline and near wake
- [x] A test and a picture of a ship at 1 km through a ten times narrower view
- [x] Triangles reported against the Low budget
- [ ] Gate 5 on open water beyond 150 m. The gate has no distance limit; the owner decides

## Progress and result
Branch `m1/O3-water-far`, stacked on O2. How it works is in the [water README](../../crates/eng-bevy/src/water/README.md). Worst errors, measured in 640 x 360 pictures:

| Where | Before | Now |
|---|---|---|
| Beside a ship at 1 km, 5° lens | 1.1 m | 2 mm |
| Up to 150 m, 50° lens | 40 mm | 21 mm |
| 150 to 1000 m, 50° lens | 0.7 pixels | 0.3 pixels, except one crest seen edge-on at 0.9 |
| 150 to 1000 m, 5° lens | 6.7 pixels, 1.6 m | 1.8 pixels, 0.4 m |
| 1 to 3 km, 5° lens | 6.7 pixels | 2.9 pixels |

- **Triangles:** 114,016 for the sea, always, and 7,680 for each floating ship in view, at most 8. Two ships make 129,376, a third of the Low budget of 400,000. Eight make 175,456. O2 used 118,016.
- No pixel is empty where a patch meets the sea or another patch: 0 in 15 views, with two overlapping ships.
- To bring all open water within 5 cm would take many times more triangles.
- Speed on a real GPU is not measured.
