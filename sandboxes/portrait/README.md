# Portrait
One man in one light, from fixed cameras, to PNG. No window and no simulation. For the Characters lane.

```sh
cargo run -p portrait -- assets/cooked/public_man/public_man_lod0.glb --light morning --views bust,eyes
```

- Lights: `morning`, `noon`, `overcast`, `lantern`, and `flat` (colours alone). The man's files are the same in all of them.
- `--clip walk --at 0.4` poses him, if his file has clips. `--shape smile=0.6` moves his face.
- `--detail plain` draws him with Bevy's own material, to compare. It prints the time of a frame, which only compares pictures from one machine.
- `--help` lists the cameras.
