# Land
Someone walks over rolling ground into a house, past a few things that fall, with no sea. It plays from text files and has sound.

```sh
cargo test -p land                                                       # the walk, the walls, the sounds
cargo run -p land -- out/land.wav                                        # what the walker hears, 33 s
cargo xtask shot sandboxes/land/scene/land.scenario.ron --stand-ins      # three pictures
cargo xtask video sandboxes/land/scene/land.scenario.ron --stand-ins --camera eyes --ears walker --sounds sandboxes/land/scene   # what the walker sees and hears
```

The files in [`scene/`](./scene) are the source. Change them by hand; nothing writes them.

| File | Holds |
|---|---|
| `land.scenario.ron` | Everything in the scene, the walk and the cameras |
| `hills.model.ron`, `hills.png` | The ground as a grey picture, one pixel per metre |
| `house.model.ron` | Walls and roof |
| `land.surfaces.ron` | What each object is made of |
| `land.sounds.ron` | How hits and footsteps on each material sound |
| `land.weather.ron` | The wind |

- [`src/lib.rs`](./src/lib.rs) is all a game needs to hear a simulation: `Hearing` plays hits, footsteps and the wind past the ears. A name that doesn't exist is refused while loading.
- The camera `eyes` has a path of its own. Change it together with the walk.
- The tests ask what happens, not where, so most numbers can change freely. They fail when the walk no longer leads over the doorstep into the house.
- Nothing here uses Bevy. The pictures come from `cargo xtask`, and no water plugin is loaded.
- The scene is quiet. For a phone, make the video louder: `ffmpeg -i out/video.mp4 -c:v copy -af volume=20dB,alimiter=limit=0.8:level=false out/land.mp4`.
- Placeholders: there are no models, so everything is drawn as its collision shape in one colour, and people are red capsules.
