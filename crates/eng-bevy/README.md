# eng-bevy
Draws `Frame`s in Bevy 0.20.1. Reads the simulation and never changes it.

**Before you change how people move, act, look or get hurt, or how things are hit and break:** read [LATER.md](../../docs/LATER.md), the wishes this must leave possible.

**Making this faster, or building on it:** see the proposed savings in [SAVINGS.md](../../docs/SAVINGS.md). Optional.

```sh
cargo xtask shot scenarios/fake.scenario.ron --fake   # pictures and shots.json in out/shot
cargo xtask view scenarios/fake.scenario.ron --fake   # a window with a free camera
cargo xtask shaders                                   # our shaders through this system's own compiler
cargo xtask external                                  # a separate project that uses the last commit through git
```
`shot` and `view` take `--quality low|medium` and `--light noon|morning|sunset|overcast|night`.
For a first look, add `--quick` (640 x 360) and `--camera <name>` to `shot`. It prints where the time went.

| Module | Does |
|---|---|
| `scene` | Entities, cameras, `Origin`, marks where something was hit |
| `walls` | Which people the planks of a ship hide, so that they rest until a hatch, a gun port or the camera shows them |
| `skins` | Gives each mesh of a man only the bones that it hangs on |
| `nets` | Cloth and other nets of points that move, with shadow and motion. [Below](#nets) |
| `play` | Steps a simulation and blends between steps |
| `controls` | Keys, mouse and gamepads become commands of people, whatever the picture rate. [Below](#playing-and-filming-it) |
| `eyes` | Where a player's eyes are in every picture |
| `replayed` | Writes what a player did to a file, and plays such a file again |
| `models` | glTF files, detail levels, and `SceneStatus`: when everything has loaded |
| `holes` | Pieces that are gone from a model. [Below](#pieces-that-are-gone) |
| `look` | Sun, sky, haze, exposure and the quality presets |
| `lamps` | Lights with a glass that glows, from the `lamps` of a scenario. [Below](#lamps) |
| `cinema` | The new look: scanned skies, smoothing over frames, film. [Below](#the-new-look) |
| `capture`, `stats`, `view` | Pictures without a window, what they cost, and a window |
| `heard` | Listens to a simulation while it is filmed, or plays it aloud. [Below](#sound-in-videos) |
| `bench` | Frame times of every camera, as a text report. `pace` only tells how many steps of the screen each picture took |

`water` belongs to the Ocean lane and `character` to the Characters lane.

`character` gives skin, eyes, hair and cloth their own materials. Load a man from `tools/characters` like any glTF scene: his materials say in their extras what they are, and are swapped as he is spawned. `CharacterDetail` picks high, low or Bevy's plain material. It reads the scene's lights, so nothing about him is set per light. What darkens a nostril is his own baked sheet, not the shading found in the picture, which would turn whole feet beside a deck dark red ([before and after](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/men/5-feet-before-after.jpg)).

People of a scenario who share a model get `Looks`: height, build, bearing, step, a hat, a cap or neither, and the colours of skin, hair and clothes, all from the man's name, so he is the same man near, far and after a jump in time ([before and after](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/men/6-many-men-before-after.jpg), [the same five men at four levels](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/men/7-same-men-at-four-levels.jpg)). What there is to choose from stands in the model's materials (`add_hats` and `add_dyes` in [`tools/characters`](../../tools/characters/README.md)). His number travels in the `MeshTag` of his meshes, so all share their materials and are drawn together. A hat is one more part on his head, hidden on men without one (`NotWorn`). Whoever has a model of his own stays as it was made. Faces are still the same.

## Pieces that are gone
A model [made of pieces](../../tools/cooker/README.md#models-made-of-pieces) is melted together by surface and region. Put `Missing`, the numbers of the pieces that are gone, beside its `Model`, and they are no longer drawn, at any detail level. It may change at any time, and a piece that comes back is drawn again.

- **Only what changes is copied:** a mesh with a missing piece gets a copy without it. All others keep the mesh that models of a kind share.
- **The sides it covered appear,** as one more draw for each surface and region with a hole. They look unworn and a little dirty.
- **To look at a hole without breaking anything:** `--without stone/57` in `shot` and `view`, or `--without wall:stone/57` for the object `wall` alone. More names go after commas.

Nothing fills `Missing` from a simulation yet: that comes with Breaking.

## Lamps
```ron
lamps: [
    (name: "stern", follow: FollowPose("ship"), position: (0.0, 3.7, 16.9), lumens: 300.0, size: 0.34, reach: 60.0,
        hangs: (rope: 0.45, arm: (0.0, 3.35, 15.9))),
]
```
Any scenario can have them, standing in the world or carried by an object. They burn only at `Night`, unless `burns` lists other lights.
The sea shows each as a broken path of light (`water/lamplight.wesl`), because the water's own highlight is shaped to fit the sun alone.
With `hangs` a lamp stays upright on a rope of so many metres while the ship heels, and a bar goes from `arm` to the rope's upper end. It doesn't swing.
`shadows: true` draws whatever is within `reach` again in up to six directions: on the deck of the detailed ship, 92,000 triangles a picture. To keep it at that, lamps
draw the coarsest detail only, and nothing for parts with more than 5,000 triangles or parts that every detail level shares (`lamplit` in `models.rs`). Quality `low` has no lamp shadows.
Shadows of lamps and the light in rooms are remembered. Whatever breaks a wall, adds a thing or takes one away calls [`area_changed`](./src/changed.rs).

## Playing, and filming it
```sh
cargo xtask view scenarios/yard.scenario.ron --play walker --record /tmp/walk.ron    # keys and mouse, seen through the walker's eyes
cargo xtask view scenarios/yard.scenario.ron --replay /tmp/walk.ron                  # again
cargo xtask video scenarios/yard.scenario.ron --replay /tmp/walk.ron                 # as a film
```
- The file is written every 10 s and when the window closes. One that is finished ends with a fingerprint, and a replay that doesn't end the same is an error.
- A recording belongs to its scenario. Where somebody stands or looks comes from the simulation, so nothing of the camera is in the file.
- The player's own body isn't drawn, and so casts no shadow. The view doesn't bob.
- Crouching and standing up take a single step, in the simulation and so in the view. Stairs are as sudden.
- Whoever is played stops doing what the scenario tells them.

## Sound in videos
```sh
cargo xtask video sandboxes/land/scene/land.scenario.ron --stand-ins --camera eyes --ears walker --sounds sandboxes/land/scene
```
The folder holds a `*.sounds.ron`, and maybe a `*.surfaces.ron` (what each object is made of) and a `*.weather.ron`: see [`eng-audio`](../eng-audio/README.md). Without weather the air is still.

- The ears are at the camera, whose own speed makes no wind, or with `--ears <person>` on that person's head, turned the way the camera looks.
- `Heard` wraps a `Sim` and listens after each step. It changes nothing: the simulation ends with the same bits. Wrong names are errors before the film begins.
- Not with `--fake`, which has no physics to hear.
- While its last picture shows, a film is silent: nothing after that moment is played.
- `cargo test -p eng-bevy --test heard` measures time, side and walls without drawing. With `-- --ignored` it does so again from finished videos, which takes a graphics card, `ffmpeg` and a few minutes.

## Sound in the window
```sh
cargo xtask view sandboxes/land/scene/land.scenario.ron --stand-ins --sounds sandboxes/land/scene
```
- The same folder. It goes with `--play` and `--replay` too, where the ears are those of whoever is played. Otherwise they are where the picture is seen from, also while flying.
- Speakers are the build feature `speakers`, which `xtask` turns on for `--sounds`. On Linux it needs `libasound2-dev`.
- Without a sound card, or about a second after it goes away, one line says so and the window goes on in silence. It doesn't look for another card: open the window again. Linux itself may print more lines.
- `Aloud` wraps what is played. It plays in line, not ahead of the picture, and the simulation ends with the same bits whatever the card does.

## Nets
Give an entity a `DrawnNet` and a material. Whenever its points have moved, call `show`. Where they are comes from [`eng-cloth`](../eng-cloth/README.md) or anywhere else.

Each point is a bone of Bevy's skinning, turned the way the net faces there. So every material, shadow and smoothing that works for people works for a net. It has two sides, so its material needs `double_sided` and no `cull_mode`. A normal map works with `StandardMaterial` and `SurfaceMaterial`; on any other material a net has no tangents. The places are in the world, whatever the net is a child of. A net of N points costs N bones of the same room that people share.

Moving nets cost the main thread 2.4 ms for 50 and 11.9 ms for 500, against 1.3 with none (m).

`cargo run --release -p eng-bevy --example nets -- <folder>` films a strip against the exact curve, and a flag, each beside an ordinary model of its shape. Nothing in a scene is drawn this way yet.

## Ropes
Every rope among a scenario's `joints` is drawn in the curve it hangs in (`ropes.rs`), straight when it is tight.

## What breaks and lets go
- `torn.rs` draws the splintered ends of a snapped stick from its note alone.
- `let_go.rs` bends what bears a load and lets it swing when the load goes. It also draws the ends that stay on both sides of a break. Nothing of it reaches the simulation.
- Not yet: the ends swing like a pendulum and go through floors until [thin things](../../docs/specs/WIND-AND-CLOTH.md#a4b-thin-things-that-hang-lie-and-whip-after-a4) are in. The speed they spring back at isn't drawn either. Things with a model of their own show no bends and no tears.

## The new look
A scenario asks for it with `look: "../assets/looks/sea.look.ron"`, or you with `--look <file>`. Without either, `cinema` does
nothing and pictures stay as they were. `scenarios/look.scenario.ron` shows it.

- **Time can go by:** `day.look.ron` has a sky for every hour, and a scenario's `day: (hour: 5, hours_per_minute: 2)` says when it is and how fast
  time runs. Sun, moon, stars, lamps, rooms, haze and exposure follow. A program sets the time with `Clock`, and reads the light from `Daylight`.
- **Every number is in the look file:** a sky and an exposure for each light, film, haze, and what each quality step
  pays for. A mistake or a missing sky is an error. `golden.look.ron` differs from
  `sea.look.ron` only in its evening: warmer, with broken clouds.
- **Skies** come from [`tools/sky-cooker`](../../tools/sky-cooker/README.md). Background, light and reflections are one
  sky, so the sea mirrors what is above it. Its sun must be as high as the one in `look.rs`.
- **Each light may have its own `grade`**, in place of the film's. Under cloud, glare and haze lift blacks most, because all of
  the sky is bright: 3% of it already turns black into dark gray.
- **Corners** darken from what the picture shows, so nothing outside it counts. `corners.thickness` matters more than its reach.
- **Haze** takes the color of the sky at the horizon in each direction, so far water and ships sink into it. It is one pass
  over the solid parts of the picture and the sea, not Bevy's fog, which knows only one color. It reads the depth of what is
  drawn, not the one drawn first, in which shallow water is missing. Rain does the same. Spray and the wet film are drawn after it and work out the
  same haze themselves, with `through_air.wesl`. Glass and hair get none. That is right nearby. A big pane kilometres away would look too clear.
  Pixels that less than 0.02% of haze would cover are skipped: near things, and the sky above its low clouds.
- **`visibility_km` is the one number for how thick the haze is.** It grows with the distance cubed: at a tenth of the
  visibility 0.3% covers a thing, at half of it 31%. So the ship and the water around her keep their blacks and colors even in
  thick fog. `haze_glow` lets it take the sun's color, and `haze_tint` warms or cools it on its own. The lowest degrees of
  the sky blend into it, or a line would show where the sea ends. `haze_band` says how far up, in degrees.
  What rain hides comes on top, so a light with rain needs a larger `visibility_km` than without.
- **`fog: Some((sight_m, height_m, cover))`** lays banks of fog on the ground that drift with the wind. Sun and lamps light them, and
  things throw shadows into them (`cinema/fog.rs`). Anything drawn after the haze reads them with `through_air.wesl`.
- **`mist`** hangs patches of haze over far land, from some metres up, so the sea below stays clear. They are four soft layers
  around the eye that take their shape from places in the world, so they pass by as one sails, and drift with the time. It
  doesn't know the land: hills far higher than 60 m stand out of it. 0 costs nothing, and the lowest quality leaves it out.
- **Rain, wetness and `clear_m`** belong to a light, and are the least there is: `--rain` and `--wet`, or the resources `Rain` and
  `Wetness`, add to them. Wetness never makes a scene drier than it asks to be.
- **Rain is one number**, from 0 to 1 (`cinema/rain.rs`): 0.2 is a light drizzle, 1 a heavy storm. It sets how many drops there are, how large they
  are and how fast they fall. Drops have places in the world, so a moving camera passes them, and streaks are as long as a
  drop moves past the camera while a shutter is open. Farther than about 60 m they are an even veil, as bright as the sky behind it. Both take their light from the sky
  behind them and from the sun. Dry, under water, or with `rain: Off` in a quality step, it draws nothing.
- **Where drops land** they splash: within 14 m of the eye on decks, roofs, sea and beach. They also leave rings on water and in puddles (`drops.wesl`), and farther out
  small white spots. Clothes, hair and skin get as wet as everything else. Only `rain: Full` has the rings.
- **Drips** (`cinema/drips.rs`) fall from yards, ropes, rails and the feet of sails that rain gets to, and go on until things are dry.
- **Roofs** (`cinema/roofs.rs`) keep drops out: a picture of each object's highest surfaces, taken once from its triangles when it first rains. Only what is straight
  above counts, because nothing knows where walls are. Land and anything longer than 150 m is no roof, nor is what is narrower than 0.8 m. At most 4 objects count at a time, the nearest.
- **A still picture averages its frames evenly** after a cut, so the first one doesn't stay visible (`smooth.wesl`).
- **Wet floors mirror what stands on them** (`cinema/gleam.rs`), as far as the picture shows it. The surfaces themselves only
  mirror the sky. It draws nothing while nothing is wet, or with `wet_mirror: false` in a quality step.
- **Large flat things are in a list** (`cinema/flats.rs`), so wet floors mirror them where the picture doesn't show them too. Sails are found by themselves,
  once per ship when something first gets wet. Put `Flats` on anything else that should join. The nearest 12 within 60 m count.
- **Order of effects:** solid things, mirrors on wet floors, haze, see-through things, smoothing over frames, rain, glare, tone mapping, then `finish` (sharpness, corners, grain).
  An upscaler takes the place of the smoothing. Glare and everything after it then run at the size of the screen. Grain
  before an upscaler would be blown up or taken for detail.
- **Smoothing over frames needs motion from everything that moves.** Bevy does that for ships and people. A material that
  moves corners in its own shader must write it too, as `water.wesl` does.
- **Shading that moves on its own**, such as ripples running over the waves, can't be followed that way and gets smeared. It
  writes alpha 2 while `view.mip_bias` is below 0, and `smooth.wesl` then keeps less history for it. That file replaces Bevy's
  `taa.wesl`: when Bevy's version changes, start again from its new one.
- **Pictures lead up to each shot** with 32 frames of real motion, so they take about five times as long. `shots.json` says if some of them
  stood still, because the scenario hadn't begun. To judge smearing, film
  `look-motion.scenario.ron` with `cargo xtask video`.
- **Known gaps:** smoothing starts over when the origin moves, every kilometre, so one picture there has rougher edges. A walking person's step depends on the pictures before (`character/person.rs`). Another quality in the studio keeps the
  texture samples it started with.
- Contrast isn't Bevy's own, which cuts dark colors off to black.

## Good to know
- **Splashes, spray on the hull and wet decks** need nothing from you: `water` draws them from `Frame::splashes` and the recorded
  trails, as functions of time. Insert `NoSplashes` to turn all of it off. Where an object holds loose water that is drawn,
  what pours over its edge follows `Sim::came`, not a guess from the waves (`water/crossed.rs`).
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
- **Shadows of small things**, such as a nose, need a fine shadow map more than a small bias. On Medium, one more map
  therefore covers the nearest 2 m while the camera is within 3 m of one of the scenario's characters. The others don't
  change, and it depends on the distance alone, so a view looks the same whatever was drawn before.
- **A new detail level waits for one picture.** In the first picture of a person's mesh Bevy takes another mesh's bones for its
  last ones, and smoothing over frames then leaves dark lines round him. So `change` in `models.rs` first only keeps it up to date.
- **Shadow maps draw simpler models than the camera.** For ships, the map for close-ups uses the finest detail level, those up to
  100 m the second (25 m on Low), and further ones the third, but never a finer one than the camera sees. A model needs
  detail levels for this. People use the second level in the map for close-ups and the coarsest in all others, or the one
  before it within 20 m if the coarsest is for specks of men. `shadow_level` in `models.rs` decides.
- **Shaders** are WESL files embedded in the crate. `shaders` fails if `fake.scenario.ron` leaves one of them unused,
  so add new ones to that scene.

## Tools for agents (feature `dev`)
Never in a build people play: `cargo xtask package` fails if it finds them.

- **Studio:** the quickest way to try something out. A new picture takes about 2 s without a GPU, a new light 5 s.

```sh
cargo xtask studio scenarios/fake.scenario.ron --fake &     # wait for "the studio is ready"
cargo xtask snap out/a.png --camera deck --at 3 --size 640x360
cargo xtask snap out/b.png --light sunset --focus sailor    # the rest stays as it was
cargo xtask snap out/c.png --paint sailor --color 0.1,0.3,0.9 --roughness 0.4
cargo xtask snap out/d.png --only hull --off shadows,occlusion
cargo xtask snap --close
```
  `--paint` only changes plain materials, not our own shaders. Use `shot` for pictures in a PR.
- **F9** in `view` silently saves a picture and a `.snapshot.ron` in `out/snapshots`. Check it with
  `cargo xtask reopen <file>`, or look around from there with `cargo xtask view <file>`.
- **Remote access** to a running `view`, from the same machine only and with the token it writes when it starts:

```sh
ask() { curl -s localhost:15712 -H "Authorization: Bearer $(cat out/remote-15712.token)" -d "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"$1\",\"params\":$2}"; }
ask world.get_resources '{"resource":"eng_bevy::scene::Eye"}'     # where the camera is
ask world.mutate_resources '{"resource":"eng_bevy::scene::ActiveCamera","path":".0","value":"deck"}'
ask world.query '{"data":{"components":["bevy_transform::components::transform::Transform"]}}'
```

## Measuring speed
`cargo xtask package` makes a folder to unpack and double-click. With `--dist` the compiler takes much longer and tries hardest. Its `benchmark` takes about three minutes, the speed test's (`--speed-test`) about six, and writes one text file to paste in chat. Nothing in it says whose machine it was.
[`--saving`](./src/saving.rs) switches on ways to draw faster that may be seen; none is on by itself.

- Whole frames are timed first, with nothing extra going on except Bevy's own light timers.
- Then the graphics card's work is timed [part by part](./src/gputime.rs), with the sea and without it. This works on Macs, where Bevy's own timers don't. It keeps the card from overlapping work, so the sum can be more than a whole frame.
- Not in the card's time: the last copy to the screen. Cards from Apple don't count shaded pixels, so that number comes from a PC.
- `--upscaler metalfx` is a placeholder. It fails, instead of measuring without it.
