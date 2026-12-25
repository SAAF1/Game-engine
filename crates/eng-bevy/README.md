# eng-bevy
Draws `Frame`s in Bevy 0.20.1. Reads the simulation and never changes it.

```sh
cargo xtask shot scenarios/fake.scenario.ron --fake   # pictures and shots.json in out/shot
cargo xtask shaders                                   # our shaders through this system's own compiler
```

- `scene`: entities, cameras and `Origin`. Convert world positions with `to_render`, because Bevy only has `f32`.
- `capture`: pictures without a window. `shaders`: writes our shaders as the pipelines used them.
- `water` belongs to the Ocean lane and `character` to the Characters lane.
- `character` gives skin, eyes, hair and cloth their own materials. Load a man from `tools/characters` like any glTF scene: his materials say in their extras what they are, and are swapped as he is spawned. `CharacterDetail` picks high, low or Bevy's plain material. It reads the scene's lights, so nothing about him is set per light.
- Shaders are WESL files embedded in the crate. `shaders` fails if `fake.scenario.ron` leaves one of them unused, so add new ones to that scene.
- Feature `dev` adds Bevy Remote Protocol. Never in a build people play.
- Models aren't loaded yet; collision shapes are drawn instead.
