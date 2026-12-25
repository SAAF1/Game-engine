# L3: Trial, mirror and upscaler

- **Status:** IN REVIEW. The look plan (#19) is accepted. Next: textures and people in the mirror, in [L8a](./TASK-L8a-living-water.md)
- **Owner:** Ocean lane
- **Owns:** `crates/eng-bevy/src/water/`
- **Depends on:** O3

## Question
Can the sea show the ship mirrored while MetalFX is on?

## Answer
**Works with MetalFX: unknown, but the known obstacle is gone.** The mirror needs no second camera, so no patch of `bevy_metalfx` is needed for that. Only a real Mac can show the two running together.

- `bevy_metalfx` 0.5.0 does refuse: `metalfx_upscale` in `src/node.rs` counts everything with `ExtractedCamera`, `ViewTarget` and `Camera3d`, and stops at two. Offscreen cameras count. Its license is MIT or Apache-2.0.
- Our mirror is an extra pass inside the main camera's own schedule (`mirror.rs`). A test runs the same query: **1 view with the mirror, 2 with an ordinary reflection camera**.
- The same test runs the mirror the way MetalFX makes the scene run: drawn at two thirds of the size, shifted a little each frame, with motion vectors. It draws without errors.

## How it works
Before the main pass, the ship is drawn upside down at half size, with the main view's own sun, sky and shadow maps. The water follows each reflected ray to about where the ship is and looks up that point in the mirror picture, so waves bend and break it up. The waves themselves don't change: a test finds every water pixel in exactly the same place with the mirror on and off.

To see it: `cargo xtask shot ... --mirror`. It is off otherwise.

## What it adds
| | Test ship, 1920 x 1080 |
|---|---|
| Passes | 1, color and depth |
| Triangles | 16,032: the ship once more. She has no coarser detail level; with one, the mirror uses the coarsest |
| Draws | 8 |
| Pixels | 960 x 540 |
| Memory | About 4 MB for color. Depth isn't kept, about 2 MB |
| In the water shader | 5 more texture reads per pixel, wherever a ship is in view |

Pictures, in `ocean/` on `m1/evidence`: `l3-mirror.png` (noon and sunset, before and after), `l3-mirror-calm.png` (calm sea, where the masts show in the right place) and `l3-mirror-large.png`.

## Only a real Mac can settle
- That MetalFX really stays on with the mirror, and that it says so in its status.
- Trails: MetalFX expects motion vectors, and ours treat the water as standing still. The reflection moves differently from the water that shows it.
- What it costs in milliseconds, with and without MetalFX.

## Known gaps, for L8a
- No textures in the mirror, only each material's color. The test ship has none.
- Moving people and anything with a skeleton aren't mirrored.
- Mirrored things are chosen by distance only, up to 3 km, not by whether the water can show them.
- Only ships with a patch of fine water are mirrored, so at most 8.
- **Two ships close together:** water nearer to the near ship stops showing the far one, which cuts a hard-edged band out of her reflection. To be cured, with a two-ship test, before anything turns the mirror on.
- The mirror is off by default, except while `cargo xtask shaders` collects our shaders
