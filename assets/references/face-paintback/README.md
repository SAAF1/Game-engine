# Paint-back: photo skin for our own head
A trial for the face bake-off. We draw our public man from a known camera, an image AI turns that picture into a photo without moving him, and the photo is projected back onto the 3D head.

| File | What |
|---|---|
| `public_front_photo1.webp`, `public_front_photo2.webp` | Two separate conversions of `characters/bakeoff/public_front.png` (branch `m1/evidence`). An invented man |
| `public_front.json` | The camera of that picture |
| `paint_back_trial.py` | The quick test in Blender: `public_man_lod0.glb` as `man.glb`, `photo2` as `photo.png` |

**Measured at 1024 pixels:** eyes, nose, mouth, ears, collar and hair stay within 0 to 2 pixels of our picture. The two photos agree on broad color (r 0.95 to 0.99) and blotches (0.79 to 0.91), but not on cheek pores (0.31 to 0.38). What our picture shows is kept, what it lacks is invented anew each time. So convert one view, project it, and let the next view fill only what is missing.
