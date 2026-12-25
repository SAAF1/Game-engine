# eng-bevy
Draws `Frame`s in Bevy 0.20.1. Reads the simulation and never changes it.

```sh
cargo xtask shot scenarios/fake.scenario.ron --fake   # pictures and shots.json in out/shot
cargo xtask view scenarios/fake.scenario.ron --fake   # a window with a free camera
cargo xtask shaders                                   # our shaders through this system's own compiler
cargo xtask external                                  # a separate project that uses the last commit through git
```
`shot` and `view` take `--quality low|medium` and `--light noon|morning|sunset|overcast`.
For a first look, add `--quick` (640 x 360) and `--camera <name>` to `shot`. It prints where the time went.

| Module | Does |
|---|---|
| `scene` | Entities, cameras, `Origin`, marks where something was hit |
| `play` | Steps a simulation and blends between steps |
| `models` | glTF files, detail levels, and `SceneStatus`: when everything has loaded |
| `look` | Sun, sky, haze, exposure and the quality presets |
| `cinema` | The new look: scanned skies, smoothing over frames, film. [Below](#the-new-look) |
| `capture`, `stats`, `view` | Pictures without a window, what they cost, and a window |

`water` belongs to the Ocean lane and `character` to the Characters lane.

## The new look
A scenario asks for it with `look: "../assets/looks/sea.look.ron"`, or you with `--look <file>`. Without either, `cinema` does
nothing and pictures stay as they were. `scenarios/look.scenario.ron` shows it.

- **Every number is in the look file:** a sky and an exposure for each light, film, haze, and what each quality step
  pays for. A mistake or a missing sky is an error. Morning has no sky yet.
- **Skies** come from [`tools/sky-cooker`](../../tools/sky-cooker/README.md). Background, light and reflections are one
  sky, so the sea mirrors what is above it. Its sun must be as high as the one in `look.rs`.
- **Order of effects:** scene, haze, smoothing over frames, glare, tone mapping, then `finish` (sharpness, corners, grain).
  An upscaler takes the place of the smoothing. Glare and everything after it then run at the size of the screen. Grain
  before an upscaler would be blown up or taken for detail.
- **Smoothing over frames needs motion from everything that moves.** Bevy does that for ships and people. A material that
  moves corners in its own shader must write it too, as `water.wesl` does.
- **Pictures lead up to each shot** with 32 frames of real motion, so they take about five times as long. Only the first of
  several shots at the same moment gets that motion. Use `--camera` to judge smearing.
- Contrast isn't Bevy's own, which cuts dark colors off to black.
- **Not here:** light bounced between surfaces, clouds that move, rays of light, and shadows from clouds.

## Good to know
- **Positions:** Bevy only has `f32`, so (0, 0, 0) moves with the camera in whole kilometres. Convert with
  `to_render(world, &origin)` in `SceneSet::Draw`, every frame. The camera is at `Eye`, not at `Origin`.
- **Plugins:** start from `bevy_plugins()`, not `DefaultPlugins`, or models outside `assets/` won't load. It lets files
  refer to any path (`UnapprovedPathMode::Allow`). A game needs a stricter setting before it loads mods or downloads.
- **Without a scenario:** insert a `Look`, spawn a camera with `SceneCamera` and move `Eye`. Put a `Model` on any entity.
- **Light is physical:** sunlight is about 100,000 lux, so emissive colors need large values. Nothing reflects or fills in
  shadows except the sky itself.
- **Opaque water must take part in the depth prepass**, moved by the same waves. With `enable_prepass` off, reflections
  break and the hull shows through. Known flaw: ambient occlusion draws faint specks on water near the horizon.
- **Nothing is replaced silently.** A missing model, texture or camera target fails. Only `--stand-ins` or `--fake`
  draws collision shapes instead of missing models, and `shots.json` lists them.
- **Quality:** without a look, both presets use SMAA. With one, Medium smooths over several frames. Medium has no screen-space reflections, which Bevy only offers with deferred rendering, and no
  volumetric fog.
- **Shadows of small things**, such as a nose, need a fine shadow map more than a small bias. On Medium, the first map
  therefore covers only 2 m while the camera is within 1.5 m of one of the scenario's characters.
- **Shaders** are WESL files embedded in the crate. `shaders` fails if `fake.scenario.ron` leaves one of them unused,
  so add new ones to that scene.
- Feature `dev` adds Bevy Remote Protocol. Never in a build people play.
