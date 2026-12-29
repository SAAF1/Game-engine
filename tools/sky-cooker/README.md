# Sky cooker
Turns skies, scanned or painted by itself, into what `eng-bevy`'s `cinema` draws, mirrors and lights with.

```sh
cargo run --release -p sky-cooker                  # every sky in skies.ron. Says what to download first
cargo run --release -p sky-cooker -- --only noon
```

For each sky it writes to `assets/skies/`:

| File | Holds |
|---|---|
| `.background.ktx2` | What the camera sees: six faces of 1024 x 1024, BC6H, 8 MB in graphics memory |
| `.reflections.ktx2` | Ever blurrier versions for ever rougher surfaces, 2 MB. Bevy would otherwise make these on the graphics card in every frame |
| `.diffuse.ktx2` | The light on matte surfaces |
| `.sky.ron` | The sun's height, strength and color, and the color of the horizon |

- **The sun becomes a light** that casts shadows, and leaves the reflections and the diffuse light, or it would count twice.
- **The sky is stretched** so that its sun is as high as ours, by 16 degrees at most. The horizon stays put.
- **How bright** a sky is comes from `skies.ron`, because cameras clip the sun and pictures have no scale.
- **`cloud_contrast`, `color` and `tint`** develop a scan that came out flat or tinted, like a raw photo. That is taste, not
  measurement. Leave them out for a sky that is right as it is.
- **Below the horizon** it paints the sea, which lights ships from below. The lowest degrees become haze, because the scans have
  painted-in streaks there.
- **BC6H** works on Macs, Windows and Linux computers, not on phones.
- **A night is computed,** not scanned: `night: (..)` in `skies.ron` in place of a `source` gives moon, stars and a thin sheet of clouds (`src/night.rs`).
- **Clouds can be painted:** `painted: (..)` gives a whole day sky, or beside `night` the clouds before moon and stars (`src/painted.rs`). They are
  real volumes in real air, so sun, dust, cover and size can be chosen freely. Its weak spot is hard, lumpy edges: compare with a scan.
- **A whole day** (`day: (..)`, `src/day.rs`) is one set of painted clouds under many heights of the sun, for a look in which time goes by. The game mixes
  the two nearest and draws sun, moon and stars itself. Cooking it takes about ten minutes and gives 33 MB, so change it rarely.
- **To add a sky:** choose one from Poly Haven whose name ends in `puresky`, add it to `skies.ron` and to
  [`assets/CREDITS.md`](../../assets/CREDITS.md), and cook it. Keep files under 10 MB.
