# eng-bevy
Draws `Frame`s in Bevy 0.20.1. Reads the simulation and never changes it.

```sh
cargo xtask shot scenarios/fake.scenario.ron --fake   # pictures and shots.json in out/shot
cargo xtask view scenarios/fake.scenario.ron --fake   # a window with a free camera
cargo xtask shaders                                   # our shaders through this system's own compiler
cargo xtask external                                  # a separate project that uses the last commit through git
```
`shot` and `view` take `--quality low|medium` and `--light noon|morning|sunset|overcast`.

| Module | Does |
|---|---|
| `scene` | Entities, cameras, `Origin`, marks where something was hit |
| `play` | Steps a simulation and blends between steps |
| `models` | glTF files, detail levels, and `SceneStatus`: when everything has loaded |
| `look` | Sun, sky, haze, exposure and the quality presets |
| `capture`, `stats`, `view` | Pictures without a window, what they cost, and a window |

`water` belongs to the Ocean lane and `character` to the Characters lane.

## Good to know
- **Positions:** Bevy only has `f32`, so (0, 0, 0) moves with the camera in whole kilometres. Convert with
  `to_render(world, &origin)` in `SceneSet::Draw`, every frame. The camera is at `Eye`, not at `Origin`.
- **Plugins:** start from `bevy_plugins()`, not `DefaultPlugins`, or models outside `assets/` won't load.
- **Without a scenario:** insert a `Look`, spawn a camera with `SceneCamera` and move `Eye`. Put a `Model` on any entity.
- **Light is physical:** sunlight is about 100,000 lux, so emissive colors need large values. Nothing reflects or fills in
  shadows except the sky itself.
- **Opaque water must take part in the depth prepass**, moved by the same waves. With `enable_prepass` off, reflections
  break and the hull shows through. Known flaw: ambient occlusion draws faint specks on water near the horizon.
- **Shaders** are WESL files embedded in the crate. `shaders` fails if `fake.scenario.ron` leaves one of them unused,
  so add new ones to that scene.
- Feature `dev` adds Bevy Remote Protocol. Never in a build people play.
