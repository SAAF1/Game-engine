# Land
Someone walks over rolling ground into a house, past a few crates, with no sea. It plays from text files and has sound.

```sh
cargo test -p land                                                       # the walk, the walls, the sounds
cargo run -p land -- out/land.wav                                        # what the walker hears, 33 s
cargo xtask shot sandboxes/land/scene/land.scenario.ron --stand-ins      # three pictures
cargo xtask video sandboxes/land/scene/land.scenario.ron --stand-ins --camera eyes   # through the walker's eyes, silent
```

| File in [`scene/`](./scene) | Holds |
|---|---|
| `land.scenario.ron`, `land.model.ron`, `land.ground.png` | The scene, the house, and the hills as a picture. Written from [`src/scene.rs`](./src/scene.rs): change them there, then run `cargo test -p land --test files -- --ignored` |
| `land.weather.ron` | The wind, for `eng-env` |
| `land.sounds.ron` | Every sound, for `eng-audio` |

- [`src/sound.rs`](./src/sound.rs) shows how a game turns a step of the simulation into sound: a footstep every 0.75 m, contacts between things, and the wind past the ears.
- Nothing here uses Bevy. The pictures come from `cargo xtask`, and no water plugin is loaded.
- To put sound on the video: `ffmpeg -i out/video.mp4 -i out/land.wav -c:v copy -c:a aac out/land.mp4`. The scene is quiet, so add `-af volume=20dB` for a phone.
- Placeholders: there are no models, so everything is drawn as its collision shape in one colour, and people are red capsules.
- House and hills are one body, so `sound.rs` tells wood from grass by the place. A game with more materials needs them from its models.
