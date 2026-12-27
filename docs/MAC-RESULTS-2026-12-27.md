# Speed test 2 on a real Mac, 27 December 2026

An M1 **Pro** with 16 GB. Our targets are for a plain M1, which has a smaller graphics chip.

| Scene | Quality | Size | Pictures a second | Goal |
|---|---|---|---|---|
| Ship with people | Medium | 2560 x 1600 | 31 | 30 |
| Detailed ship | Medium | 2560 x 1600 | 27 | 30 |
| Ship with people | Low | 1920 x 1080 | 55 | 60 at 2560 x 1600 |

Where the time goes, in milliseconds of about 22 for a picture at 1920 x 1080:
- **Noise on the surfaces of the detailed ship: 4.7 to 6.2.** The largest single cost that can be cut.
- Sky light, worked out again for every picture: 4.2 to 4.7. It could be worked out less often.
- The sea: 4 to 5 on deck, up to 19 when it fills the view.
- Physics is no problem: 1.2 ms of 16.7 for a ship with 100 loose crates, on one core.

Too many triangles and draws for our own budgets in every scene with the detailed ship or people.

## The report as it came
```
Speed test 2

physics, on 1 of 10 processor cores. A step has 16.7 ms at 60 steps per second
  each step right after the last. In a game the processor rests in between, and may be slower
  ship at sea, 10 crates, contacts unmerged: median 0.30 ms, 95% 0.33, worst 0.45, 16490 steps, 10 crates still aboard
  ship at sea, 10 crates, contacts merged: median 0.24 ms, 95% 0.26, worst 0.39, 20402 steps, 10 crates still aboard
  ship at sea, 100 crates, contacts unmerged: median 1.67 ms, 95% 1.77, worst 2.02, 2986 steps, 100 crates still aboard
  ship at sea, 100 crates, contacts merged: median 1.20 ms, 95% 1.28, worst 1.45, 4146 steps, 100 crates still aboard
  ship at sea, 10 crates, contacts unmerged, like the first: median 0.30 ms, 95% 0.33, worst 0.47, 16544 steps, 10 crates still aboard
  20 driven bodies of 12 parts, walking on the spot, held at the hips: median 1.56 ms, 95% 1.67, worst 1.86, 3169 steps, 20 still upright
  50 driven bodies of 12 parts, walking on the spot, held at the hips: median 3.98 ms, 95% 4.33, worst 4.77, 1242 steps, 50 still upright

Benchmark 3
scene: benchmark-people.scenario.ron, real simulation
models missing, drawn as collision shapes: none
commit: 089296662393609e06fe9b7d6dc02bbd431fcd71
system: macOS 27.2.1 aarch64
chip: Apple M1 Pro, 10 cores
memory: 16.0 GiB
graphics: Apple M1 Pro (metal, IntegratedGpu)
power: charger
screen: 3456 x 2234 at 120 Hz, scale 2
picture: 1920 x 1080, Medium, Noon, waiting for the screen: asked not to
upscaler: Off
Milestone 2's speed gate is for 2560 x 1600 in Beautiful and Smooth. This can't judge it.
small textures: BC and ASTC

camera deck: 46.3 FPS on average, 371 frames
  whole frame: median 21.5 ms, 95% 24.9, 99% 26.7, worst 37.1
  graphics card: 22.43 ms, median of 130 pictures
      5.64 choosing what to draw, shadows
      0.83 depth and normals
      1.92 sky light, reflections, corner shading
     13.42 ships, things, sea and sky
      0.95 glow, tones, smooth edges
      4.58 of all that is the sea
  note: frames never got steady in 20 s before this
  triangles 754636 + 764730 in shadows, draws 133 + 220, textures 170.5 MB
  kinds of passes Bevy names: 22
  pixels shaded in those: this card doesn't count them. Shadows, tones, smooth edges and the last copy aren't in it
  OVER BUDGET: 1519366 triangles, budget 650000; 353 draws, budget 200

camera deck again, in Medium. Each line changes one thing against the first:
  1920 x 1080: frame 22.1 ms, graphics card 20.10 ms, its parts 4.96 1.00 1.92 11.66 0.96
  2560 x 1600: frame 32.2 ms (+10.1), graphics card 28.62 ms (+8.52), its parts 4.72 1.26 3.76 17.72 1.45
  without people in the picture (they still move, and keep their close-up shadow map): frame 20.0 ms (-2.1), graphics card 18.40 ms (-1.71), its parts 4.53 1.07 1.93 10.44 1.01
  with one of the people in the picture: frame 20.7 ms (-1.4), graphics card 19.66 ms (-0.45), its parts 4.70 1.07 1.92 11.71 0.95
  like the first again: frame 22.5 ms (+0.4), graphics card 20.58 ms (+0.48), its parts 4.85 1.02 1.93 11.93 0.96

Benchmark 3
scene: benchmark-detailed.scenario.ron, real simulation
models missing, drawn as collision shapes: none
commit: 089296662393609e06fe9b7d6dc02bbd431fcd71
system: macOS 27.2.1 aarch64
chip: Apple M1 Pro, 10 cores
memory: 16.0 GiB
graphics: Apple M1 Pro (metal, IntegratedGpu)
power: charger
screen: 3456 x 2234 at 120 Hz, scale 2
picture: 1920 x 1080, Medium, Noon, waiting for the screen: asked not to
upscaler: Off
Milestone 2's speed gate is for 2560 x 1600 in Beautiful and Smooth. This can't judge it.
small textures: BC and ASTC

camera deck: 46.0 FPS on average, 369 frames
  whole frame: median 21.5 ms, 95% 25.0, 99% 27.5, worst 35.0
  graphics card: 22.18 ms, median of 133 pictures
      4.33 choosing what to draw, shadows
      1.01 depth and normals
      0.21 sky light, reflections, corner shading
     15.37 ships, things, sea and sky
      0.94 glow, tones, smooth edges
      3.82 of all that is the sea
  triangles 616173 + 264866 in shadows, draws 137 + 117, textures 84.6 MB
  kinds of passes Bevy names: 22
  pixels shaded in those: this card doesn't count them. Shadows, tones, smooth edges and the last copy aren't in it
  OVER BUDGET: 881039 triangles, budget 650000; 254 draws, budget 200

camera deck again, in Medium. Each line changes one thing against the first:
  1920 x 1080: frame 22.0 ms, graphics card 22.28 ms, its parts 4.28 0.96 0.08 15.78 0.97
  2560 x 1600: frame 36.5 ms (+14.5), graphics card 35.32 ms (+13.04), its parts 4.22 1.16 0.12 27.86 1.48
  surfaces without their noise: frame 17.3 ms (-4.7), graphics card 16.05 ms (-6.23), its parts 4.34 1.02 0.48 9.24 0.97
  without shadows: frame 20.9 ms (-1.1), graphics card 20.91 ms (-1.37), its parts 3.55 1.21 1.93 13.14 1.04
  like the first again: frame 22.2 ms (+0.1), graphics card 23.09 ms (+0.81), its parts 4.30 1.01 0.10 16.11 1.01

Benchmark 3
scene: benchmark.scenario.ron, real simulation
models missing, drawn as collision shapes: none
commit: 089296662393609e06fe9b7d6dc02bbd431fcd71
system: macOS 27.2.1 aarch64
chip: Apple M1 Pro, 10 cores
memory: 16.0 GiB
graphics: Apple M1 Pro (metal, IntegratedGpu)
power: charger
screen: 3456 x 2234 at 120 Hz, scale 2
picture: 1920 x 1080, Low, Noon, waiting for the screen: asked not to
upscaler: Off
Milestone 2's speed gate is for 2560 x 1600 in Beautiful and Smooth. This can't judge it.
small textures: BC and ASTC

camera water: 64.1 FPS on average, 513 frames
  whole frame: median 15.5 ms, 95% 19.2, 99% 20.7, worst 22.1
  graphics card: 17.17 ms, median of 171 pictures
      3.79 choosing what to draw, shadows
      0.74 depth and normals
      0.06 sky light, reflections, corner shading
     12.02 ships, things, sea and sky
      0.31 glow, tones, smooth edges
      9.92 of all that is the sea
  triangles 235534 + 50384 in shadows, draws 38 + 38, textures 4.6 MB
  kinds of passes Bevy names: 21
  pixels shaded in those: this card doesn't count them. Shadows, tones, smooth edges and the last copy aren't in it
  within budget

camera deck: 80.2 FPS on average, 642 frames
  whole frame: median 12.2 ms, 95% 16.9, 99% 19.0, worst 28.3
  graphics card: 15.12 ms, median of 197 pictures
      4.14 choosing what to draw, shadows
      0.73 depth and normals
      0.07 sky light, reflections, corner shading
      9.68 ships, things, sea and sky
      0.30 glow, tones, smooth edges
      7.51 of all that is the sea
  triangles 232918 + 66416 in shadows, draws 36 + 38, textures 4.6 MB
  kinds of passes Bevy names: 21
  pixels shaded in those: this card doesn't count them. Shadows, tones, smooth edges and the last copy aren't in it
  within budget

camera both: 39.1 FPS on average, 314 frames
  whole frame: median 25.4 ms, 95% 31.0, 99% 31.9, worst 33.1
  MAYBE HELD BACK: this fits the screen's 120 Hz. The machine may be faster
  graphics card: 26.35 ms, median of 112 pictures
      4.05 choosing what to draw, shadows
      0.87 depth and normals
      0.07 sky light, reflections, corner shading
     20.81 ships, things, sea and sky
      0.31 glow, tones, smooth edges
     19.31 of all that is the sea
  triangles 235534 + 47512 in shadows, draws 38 + 25, textures 4.6 MB
  kinds of passes Bevy names: 21
  pixels shaded in those: this card doesn't count them. Shadows, tones, smooth edges and the last copy aren't in it
  within budget

camera sea: 60.1 FPS on average, 482 frames
  whole frame: median 16.5 ms, 95% 20.2, 99% 21.3, worst 24.5
  MAYBE HELD BACK: this fits the screen's 120 Hz. The machine may be faster
  graphics card: 17.72 ms, median of 166 pictures
      4.25 choosing what to draw, shadows
      0.69 depth and normals
      0.05 sky light, reflections, corner shading
     12.26 ships, things, sea and sky
      0.31 glow, tones, smooth edges
     11.09 of all that is the sea
  triangles 175792 + 42328 in shadows, draws 3 + 24, textures 4.6 MB
  kinds of passes Bevy names: 21
  pixels shaded in those: this card doesn't count them. Shadows, tones, smooth edges and the last copy aren't in it
  within budget

camera deck again, in Medium. Each line changes one thing against the first:
  1920 x 1080: frame 15.3 ms, graphics card 15.68 ms, its parts 4.29 0.72 0.05 9.51 0.90
  2560 x 1600: frame 20.8 ms (+5.4), graphics card 25.47 ms (+9.80), its parts 4.00 1.03 0.06 16.43 1.42
  without corner shading (SSAO) and without the depth pass it needs: frame 12.5 ms (-2.9), graphics card 15.91 ms (+0.23), its parts 4.25 0.07 0.18 10.14 0.89
  without smooth edges (SMAA): frame 14.8 ms (-0.5), graphics card 16.17 ms (+0.50), its parts 4.26 0.74 0.06 10.20 0.68
  without sky light: frame 10.6 ms (-4.7), graphics card 11.46 ms (-4.21), its parts 1.07 0.62 0.02 8.77 0.88
  without shadows: frame 13.2 ms (-2.1), graphics card 17.26 ms (+1.59), its parts 3.51 1.22 1.93 10.10 0.89
  sea without discard: frame 13.7 ms (-1.7), graphics card 15.84 ms (+0.16), its parts 4.26 0.57 0.05 9.79 0.89
  like the first again: frame 15.5 ms (+0.2), graphics card 15.90 ms (+0.22), its parts 4.28 0.77 0.06 9.31 0.90

EXTRA: people on Low
Benchmark 3
scene: benchmark-people.scenario.ron, real simulation
models missing, drawn as collision shapes: none
commit: 089296662393609e06fe9b7d6dc02bbd431fcd71
system: macOS 27.2.1 aarch64
chip: Apple M1 Pro, 10 cores
memory: 16.0 GiB
graphics: Apple M1 Pro (metal, IntegratedGpu)
power: charger
screen: 3456 x 2234 at 120 Hz, scale 2
picture: 1920 x 1080, Low, Noon, waiting for the screen: asked not to
upscaler: Off
Milestone 2's speed gate is for 2560 x 1600 in Beautiful and Smooth. This can't judge it.
small textures: BC and ASTC

camera deck: 55.0 FPS on average, 440 frames
  whole frame: median 18.2 ms, 95% 21.7, 99% 24.4, worst 43.4
  graphics card: 18.82 ms, median of 154 pictures
      3.45 choosing what to draw, shadows
      1.09 depth and normals
      0.55 sky light, reflections, corner shading
     13.36 ships, things, sea and sky
      0.35 glow, tones, smooth edges
      4.73 of all that is the sea
  triangles 754636 + 248212 in shadows, draws 133 + 107, textures 170.5 MB
  kinds of passes Bevy names: 22
  pixels shaded in those: this card doesn't count them. Shadows, tones, smooth edges and the last copy aren't in it
  OVER BUDGET: 1002848 triangles, budget 400000; 240 draws, budget 150

camera deck again, in Medium. Each line changes one thing against the first:
  1920 x 1080: frame 21.9 ms, graphics card 20.10 ms, its parts 4.87 0.99 1.93 11.46 0.96
  2560 x 1600: frame 31.1 ms (+9.2), graphics card 28.55 ms (+8.45), its parts 4.80 1.24 3.76 17.70 1.46
  without people in the picture (they still move, and keep their close-up shadow map): frame 18.9 ms (-3.0), graphics card 19.56 ms (-0.54), its parts 4.47 1.06 1.92 11.52 1.02
  with one of the people in the picture: frame 20.4 ms (-1.5), graphics card 19.79 ms (-0.31), its parts 4.77 1.05 1.93 11.78 0.95
  like the first again: frame 22.1 ms (+0.2), graphics card 20.56 ms (+0.45), its parts 4.83 1.01 1.93 12.06 0.96
main part ended with 0
extra part ended with 0
```
