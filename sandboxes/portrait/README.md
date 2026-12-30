# Portrait
One man in one light, from fixed cameras, to PNG. No window and no simulation. For the Characters lane.

```sh
cargo run -p portrait -- assets/cooked/public_man/public_man.glb --light morning --views bust,eyes
```

- Takes a `.glb` from `tools/characters` or the `.model.ron` the cooker makes of it.
- Lights: `morning`, `evening`, `noon`, `overcast`, `lantern`, and `flat` (colours alone). His files are the same in all of them. The sun's shadow bias is 2 mm; Bevy's 2 cm lets light through a nose.
- Drawn as the game draws: one sample, SMAA, ambient occlusion. `--samples taa` averages frames with Bevy's TAA instead of SMAA, which takes the grain out of hair. `--samples four` takes four samples, without ambient occlusion.
- `--views=-46@2` looks at his head from 46 degrees to his right and 2 m away, with the game's opening of 50 degrees; `-46@2@24` with 24.
- `--look=-20,3` turns his eyes 20 degrees to his right and 3 up; his lids follow.
- `--quick` makes small pictures. `--views face` keeps to the face. `--off pores,sink` turns effects off by name. `--level 2` shows a lower detail level. `--detail plain` uses Bevy's own material.
- `--like 7` draws him as one of the men who share his model: other height, build, colours and bearing for every number.
- `--clip walk --at 0.4` poses him, if his file has clips. `--shape smile=0.6` moves his face.
- Prints seconds for start-up, loading and drawing. `--time 10` also times 10 frames, which only compares pictures from one machine.
- A broken shader ends the run with an error. All of them run on the cloud machines' software renderer.

## Keep him loaded
With `--live` he stays, and orders come from standard input, one line at a time. A new picture then takes a few seconds.

```sh
mkfifo orders; cargo run -p portrait -- man.glb --views face --live <orders &
exec 3>orders                                            # keeps him waiting for more
echo "set hair_shine=0.2; shoot dull" >&3                # dull_noon_face.png
echo "light lantern; views eyes,hair; shoot" >&3
echo quit >&3
```

Orders: `light <name>`, `views <a,b>`, `pose <clip> <second>`, `shape <name>=<n>`, `set <value>=<n>`, `look <left> <up>`, `detail high|low`, `samples game|taa|four`, `spin <degrees a frame>`, `time <frames>`, `shoot [name]`, `quit`. A wrong value name lists them all; they are the fields of `CharacterLook` in `eng-bevy`.
