# L2 and L13: sky and camera
From branch `m2/l2-l13-sky-camera`, drawn by software rendering (Lavapipe). They say nothing about speed. Left is before, right is after,
at the same moment and with the same models, waves and sun direction.

| | Low sun | Noon | Overcast |
|---|---|---|---|
| Generated test ship | [picture](./test-ship-low-sun.jpg) | [picture](./test-ship-noon.jpg) | [picture](./test-ship-overcast.jpg) |
| Milestone 1 scene (its hull is a box, no model exists) | [picture](./ship-scene-low-sun.jpg) | [picture](./ship-scene-noon.jpg) | [picture](./ship-scene-overcast.jpg) |

## Photos to compare with
**Not looked at by the author:** the cloud machine may not open these sites, so these were chosen by their captions alone. A reviewer must
do the comparison, and replace any that don't fit.
- Low sun: [a tall ship on the ocean at sunset](https://unsplash.com/photos/a-tall-ship-sails-on-the-ocean-at-sunset-NJCEGWjzA38)
- Noon: [a white sailing boat by day](https://unsplash.com/photos/white-sail-boat-on-sea-during-daytime-RiFKBiKx_ps), [the brig Pilgrim under full sail](https://commons.wikimedia.org/wiki/File:Brig_Pilgrim_off_Santa_Barbara.jpg)
- Overcast: [a ship under a grey sky](https://unsplash.com/photos/1uvPTaIUqOQ)

## Does moving water smear?
[Yes, a little](./smear.jpg). Measured over the water in that view, 640 x 360:

| Smoothing | Fine detail left | Crawling from one frame to the next |
|---|---|---|
| None | 100% | 3.3 |
| Edges only (SMAA) | 100% | 2.9 |
| Several frames, water said to stand still, as before | 77% | not measured |
| Several frames, real motion of the waves | 82% | 1.5 |
| **The same with finer ripples (chosen)** | **99%** | **2.3** |

**Corrected after review:** these shares are measured against one frame without smoothing, which is soft itself. Against a picture of nine times the
pixels, the chosen way keeps 67%. [Later work](../water-taa/README.md) improves on that.

Motion data helps less than hoped, because most of what one sees on the water is ripples that slide over the waves and have no motion of
their own. Detail is the average difference between neighbouring pixels. Crawling is the part of the change between two
frames 1/60 s apart that neighbouring pixels don't share, in steps of 255.

## In motion
[Film](./pan.mp4), 5 s: the camera pans 6 degrees a second, a ship sails, two stand-ins for people walk her deck, thumb-thick ropes stand against
the sky, foam runs along her side. [Close-ups of one picture from it](./motion.jpg) at 640 x 360, 30 pictures a second.

How much of an older picture is still there where something has moved, compared with a perfect picture of nine times the pixels:

| | Edge smoothing, 1 / 4 / 8 pictures ago | Over frames, 1 / 4 / 8 pictures ago | Error, edges / over frames |
|---|---|---|---|
| Sky, ropes, masts | 6% / 5% / 2% | 31% / 19% / 10% | 2.1 / **1.7** |
| People and rail | 3% / 5% / 5% | 18% / 13% / 11% | **6.3** / 6.5 |
| Hull and foam | 2% / 0% / 0% | 8% / 2% / 1% | **5.3** / 6.0 |
| Open water | 34% / 27% / 26% | 42% / 27% / 24% | 5.3 / **4.4** |

- **No visible trails** behind masts, ropes, people or the hull. Ropes no longer look like stairs. The share for one picture ago is mostly
  softness: a blurred thin rope overlaps where it just was. Water scores high in both, because nearby ripples look alike.
- **It costs a little sharpness:** far whitecaps and small foam get softer.
- **Not tested:** a real, skinned person (that work isn't in this branch), the ship's reflection in the sea, and an upscaler. A
  reflection moves differently from the water that shows it, so the water's motion can't be right for it. Expect it to be softer.

## Still fake, worst first
1. **The sea.** It has the right colors now, but looks like satin: long soft streaks, few sharp ripples, no ship mirrored in it, hardly any
   foam. That is L7 and L8a.
2. **The ship.** Flat colors and no rigging. The better the sky, the more it shows. That is L10 and L11.
3. **Shade is flat and even.** Nothing bounces, and only a guess darkens the inside of a ship under clouds. That is L5.
4. **The low sun isn't golden.** The scan is a clear, white-yellow evening. The old computed sky was redder, and some will like it better.
5. **Clouds stand still** and cast no shadows on the sea.
6. **The horizon** is a hard line at noon and under clouds.

## Cost, first view, Medium
| | Before | After |
|---|---|---|
| Triangles, seen and in shadows | 135,824 + 46,368 | 135,824 + 48,096 |
| Draws, seen and in shadows | 10 + 22 | 10 + 24 |
| Texture memory | 4.9 MB | 13.5 MB |
| Shadow maps | 3 of 2048 x 2048 | 4 of 2048 x 2048: 16 MB more |
| Whole-screen passes that differ | Edge smoothing (3), the sky computed anew | Smoothing over frames (1), finish (1), a sky picture |

Smoothing over frames also keeps two more pictures the size of the screen. The computed sky and its reflections were made on the graphics card in
every frame. Now they are read from files. Passes were counted in the code, not measured.
