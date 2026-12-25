# O3: Far water

- **Status:** DONE, except gate 5 below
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
- [ ] Gate 5 on open water beyond 150 m. Since decided: one pixel at 1080 lines. It fails, see [`REQ-gate-5-water`](../requests/REQ-gate-5-water.md)

## Progress and result
Branch `m1/O3-water-far`. How it works is in the [water README](../../crates/eng-bevy/src/water/README.md). Measured in 640 x 360 pictures. In 1080 lines, count on up to three times as many pixels.

| Where | Worst before | Worst now |
|---|---|---|
| Beside a ship at 1 km, 5° lens | 1.1 m | 2.4 mm |
| Up to 150 m, 50° lens | 40 mm | 23 mm |
| 150 to 1000 m, 50° lens | 0.7 pixels | 0.3 pixels, see below |
| 150 to 1000 m, 5° lens | 6.7 pixels, 1.6 m | 1.9 pixels, 0.4 m |
| 1 to 3 km, 5° lens | 6.7 pixels | 3.0 pixels |
| Tilting or turning by one pixel, 99% of the water moves at most | not measured | 0.03 pixels |

- One pixel of about 230,000 in one view reads 10 m off. It lies on a crest seen exactly edge-on, where the GPU can't tell where along a triangle a pixel is. The tests therefore set limits for 99% and 99.9% of the pixels.
- **Triangles:** 112,112 for the sea, always, and 7,680 for each floating ship in view, at most 8. Two ships make 127,472, a third of the Low budget of 400,000. Eight make 173,552. O2 used 118,016.
- **Found in review:** the rings followed the camera's tilt and height, so distant water twitched in a spyglass: 0.8 pixels for a tilt of one pixel. The rings are now fixed, and only the sectors follow the zoom.
- Left for later: [stripes on the sunset sea through a spyglass](../requests/REQ-spyglass-sunset-stripes.md).
- **The patches** stay within 5 cm up to 5 m from the hull, out to 3 km. Between there and their edge they blend into the open sea, and are off by more than 5 cm from about 300 m on. No pixel is empty at their edge: the review found 2 in 12.3 million, and 0 since the seam is 0.5 m wide.
- To bring all open water within 5 cm would take many times more triangles.
- Speed on a real GPU is not measured.
