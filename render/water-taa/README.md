# Sharper water near the camera
From `m2/water-taa` with the change to `water.wesl` in [water.patch](./water.patch), on top of `m2/together`. Software rendering.

- [Near water in the full scene](./near.jpg), 1280 x 800, enlarged twice
- [Film, 10 s, before and after](./before-after.mp4): a panning camera, a ship under way, foam, sun on the water
- [One moment of the pan](./pan.jpg) beside a perfect picture and one without smoothing

**Cause:** smoothing over frames averages several positions of each ripple. In almost frozen water it loses no detail. In moving water it loses a third.

**Cure:** water keeps less history (35% of each picture is new, not 10%) and rejects history sooner, and its ripples are drawn finer.

Against pictures of 16 times the pixels, 640 x 360, 30 pictures a second, `sea.scenario` seen from 2 m up:

| Near water | Fine detail left | Error | Flicker that isn't real |
|---|---|---|---|
| No smoothing | 69% | 8.2 | 5.8 |
| Before | 45% | 7.6 | 5.4 |
| Less history only | 58% | 7.1 | 5.2 |
| **Less history and finer ripples (chosen)** | **70%** | **4.1** | **3.8** |
| The same with half of each picture new | 82% | 3.8 | 3.5 |

The last row measures best near the camera, but flickers more farther out, so it wasn't chosen.

In the pan, against 9 times the pixels: error on open water 4.3 before, 1.6 now. Foam and reflection 6.7, now 5.1. Sky and masts didn't change.

**What remains**
- Thin ropes in front of water are up to 5% paler than in a perfect picture. Before they were up to 2% paler.
- Every picture from one frame blurs ripples more than a pixel would, so 30% of the detail is still missing.
- The water shader works out more ripples per pixel than before. Its cost on a real graphics card isn't measured.
- The real man's hair wasn't drawn. It can't trigger the change, because its alpha never exceeds 1.
