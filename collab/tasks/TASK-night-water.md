# TASK: water, rain and air that look real

- **Status:** The water is closed, 2026-12-28: `@saaf1` calls it good enough and moves on to [smoke and fire](TASK-smoke-and-fire.md). Water aboard is [paused](../../docs/specs/ONE-WATER.md). Only the job "Speed" still runs. Left for later: spray could be better, and glints in calm light distract a little.
- **Lead:** the planning session, on `claude/relaxed-mccarthy-flg182`. It merges the jobs there, since they stand on the live sunset scene, and builds the version for the Mac. What goes into `main`, and how, comes after.
- **Everything else stays paused**, except the job "Faster checks" below.

## What `@saaf1` said
- Waves on land: "F- minus". Waves against the hull: "C-". No sea foam, water without texture, no splash from boxes, no curl, nothing gets wet from waves, "more like cloth which is moving". The details are in [`REQ-storm-water.md`](../requests/REQ-storm-water.md).
- "rain is unconvincing". The rain so far is streaks laid over the picture (`drizzle` in `cinema/haze.wesl`).
- The goal: [`target.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-sunset-target/target.jpg), an invented picture. The same moment in the engine: [`engine-now.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-sunset-target/engine-now.jpg).
- Gemini compared a storm picture of the engine with an invented photo of it. Its five points are in the jobs, marked G1 to G5. They are a guess from pictures: find the cause in the code first.

## Jobs
Each has its own thread and branch, cut from `claude/relaxed-mccarthy-flg182`.

| Job | Branch | Goal | Owns |
|---|---|---|---|
| **Shore** | `night/shore` | No wall of water in any wind (first, with a test at 5, 10 and 20 m/s). Then breakers that rise, thin out green at the crest, curl over near the camera, fall and run up as lacy foam over dark wet stones (G3) | `water/shore.rs`; `swash` and `ashore` in `water.wesl`; new files for breakers |
| **Splash** | `night/splash` | One thing, "something met the water here, this hard, this wide", from crates, balls and the whole hull. It throws drops, leaves a ring of foam, and wets what the drops reach, the deck too, which then dries | `water/spray.rs`, `film.rs`, `hulls.rs`; the spray part of `water.wesl`; new files |
| **Rain** | `night/rain` | Drops in the world: near ones streak with the wind, far ones become veils, lit by the sky and the sun. Rings on the water, little splashes on deck. Wet wood gets darker, reflects the sky, and holds puddles (G2). First find out why the deck stays matte grey at `wetness` 1 | `drizzle` in `cinema/haze.*`; `surface/`; new files |
| **Look** | `night/look` | The picture next to the target. Fog that leaves the ship and near water clear and deep, and swallows the distance (G1). Dark slate-green troughs, crisp ripples, foam with thickness and soft edges, a dark line where hull meets sea (G4). Darkness in corners, damp sailcloth with seams (G5). Look at `m2/l8d-sharp-water` and `m2/l7e-chop` before starting on ripples | `haze.*` except `drizzle`; `assets/looks/`; `surface`, `foam` and the open-sea shading in `water.wesl`; `cinema/` |
| **Speed** | `night/speed` | Many more pictures a second at `Max`, looking the same. See "Speed" below | Upscaling, quality levels, levels of detail and shadows of people, measuring; `rough_noise` in `surface.wesl`, in small steps agreed with "Rain" |
| **Faster checks** | `night/faster-ci`, from `main` | [`TASK-faster-ci.md`](TASK-faster-ci.md), and the rules for saving usage into `main` | `ci.yml`, `xtask/` for that |

The lead has the tour and the Mac build.

## Fog, found on 2026-12-27 (job "Look")
[`fog-now.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-sunset-target/fog-now.jpg) is the engine on a Mac with "Warm sunset", "Thick fog" and a strong wind; [`fog-target.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-sunset-target/fog-target.jpg) is an invented picture of the same moment. From reading the code, not reproduced yet:

1. **A straight, hard edge across the open water, near the shore.** Water over the shore's sea floor leaves itself out of the depth picture (`see_through` in `water.wesl`), and `haze.wesl` takes the distance from there. So it gets the haze of the sea floor behind it, which is further away, and the step is where the floor's data begins. Where nothing but sky is behind, as on top of the far wave, it gets no haze at all and stays dark. The haze has to know where that water is.
2. **A black band along the waterline.** The wet film on the hull is drawn after the haze and has none. `haze.rs` says that would be "a tenth at most" within 300 m. In thick fog that isn't so. Spray has the same fault.
3. **The fog lies on the ship as thickly as on the sea behind her.** Even "thick fog" should leave the nearest ship and the water around the camera dark and strong, and close up behind them. Keep one simple setting for it.
4. **A path of sun glitter** towards the sun, on crisp small ripples. Today that side of the sea is plain.

## Speed
`@saaf1` asked to use the Mac's numbers for strong optimizations. The numbers: [`MAC-RESULTS-2026-12-27.md`](../../docs/MAC-RESULTS-2026-12-27.md), and [the note from the Mac](https://github.com/SAAF1/Game-engine/blob/collab/mac-runner-note/collab/messages/2026-12-27-mac-crowd-battle-numbers-and-go.md). Read off the screen on the M1 Pro at 2560×1440, `Max`: 42 to 61 ms on the graphics card, and 1 sailor instead of 100 changed almost nothing in one pair (60.8 and 60.4 ms).

The goal is under "How far to aim". Order, unless measuring says otherwise:
1. **Know what costs what at `Max`:** sea, mirror, corner shading, surface noise, haze, smoothing, shadows. One line each, from one command that also runs on a Mac.
2. **Draw fewer pixels and enlarge them well** (MetalFX on the Mac). `m2/l2-fewer-pixels` has a start.
3. **Surface noise:** 4.7 to 6.2 ms on the detailed ship. Slow, broad layers into a texture, and no fine layers where they are smaller than a pixel.
4. **People:** coarser models in shadows and further away. #136 may have part of it.
5. What the full-screen passes waste: work at full size that could be done at half, or for pixels nobody sees.

**The scene to win: the full battle.** `@saaf1` wants all of it at once at `Max` on that Mac: two ships firing, smoke, a hundred people, everything moving, a storm, rain, and waves that crash over the ship and leave water behind. Smoke and the new water don't exist yet or are being made tonight, so measure "Everything" from the Mac's note until they do, and leave room: a budget in milliseconds for each part, with smoke, spray and rain in it from the start.

**How far to aim.** `@saaf1`: **60 pictures a second with a huge, complex battle on screen, at `Max`, 2560×1440.** That is 16.7 ms for everything, so plan for about 14 on the graphics card. Nobody cares about more than 60, or about a simple scene that runs fast. Once a scene holds 60, spend what is left on more: more ships, people, smoke, drops, foam and rigging, at the same quality. 33 ms is a step on the way.

They want to aim for 100x and find 10x too small. So ask of every pass and effect: how would this be done in a hundredth of the time? Work that is stored, shared or skipped can get there, and polishing the same code can't. Ask it before tuning anything, and report how much can be on screen at 60, not only the time of one scene.

Write down what was measured, never the aim. The owner's Mac is asleep tonight, so times come from GitHub's Macs until the morning.

**Many tricks, not one.** Savings multiply: three that each halve the time make eight. Keep a table in your notes: idea, what it could save, what it did save, what it costs in looks, kept or dropped and why. Dropped ideas stay in it. The lead has ideas collected from other games and engines in [`docs/SPEED-IDEAS.md`](../../docs/SPEED-IDEAS.md).

**The bigger goal: spend nothing on what a player can't see.** `@saaf1` wants ten times, and says anything a human playing can't tell is fair game. Take 10x as the number to chase, not to promise. Go through all of these, write down for each what it could save here, then build the best first:
- **Pixels in space:** a quarter of the pixels, enlarged over time.
- **Pixels in time:** in-between pictures (MetalFX frame interpolation; find out from Apple's documentation which chips have it, and what delay it adds). Count these apart: "drawn" and "shown" are two numbers, never one. How fast it reacts to a hand counts as much as how smooth it looks.
- **Shading where it matters:** coarser in dark, blurred, foggy, fast or flat areas and at the edges of the screen. Fog, mirror, corner shading and glow at half or quarter size.
- **Work reused:** what hardly changes between pictures (sky light, far shadows, still things, slow wave layers) at a lower rate, or worked out once and stored.
- **Things far away:** flat pictures of far ships and people, one mesh for far rigging, waves by distance, nothing drawn behind something else, fewer and larger draws.
- **Shadows:** coarse models, far ones refreshed in turn.
- **The fixed part.** From two sizes in speed test 2, the detailed ship took roughly 9 ms that didn't depend on the number of pixels. That alone caps what fewer pixels can give, so triangles, draws and shadows count too.

Judge in motion, not only in stills: shimmer, trails behind the ship, rigging that crawls and foam that boils are what players do notice.

An optimization counts only with a time before and after from the same machine and scene, and a pair of pictures where a strict eye finds no difference at normal size. Times from GitHub's Macs show the direction, not the milliseconds of an M1 Pro. A lower default quality is not an optimization.

## Rules for each job
1. **Look first, then change, then look again.** Reproduce the fault in a picture, at 1280×720 or less. Compare in pairs from the same moment and camera. Be as strict as `@saaf1`: would they still call it cloth?
2. **Touch only what your job owns.** Need a hook elsewhere? Make it a few lines, and name it in your note.
3. **Speed counts.** `Max` runs at about 20 pictures a second on an M1 Pro at 2560×1440, and doubling the people changes almost nothing: the full-screen work is what costs. Every new effect gets an off switch through the quality levels, costs nothing when it isn't in the scene, and says what it should cost.
4. **Ships float on what is drawn.** Don't change heights that the simulation uses, or change both sides together.
5. **Push a step as soon as it is better than before**, with tests, `cargo xtask check` and the lint of `eng-bevy` passing. Then tell the lead once: branch, commit, what changed, what is still bad, and where the pictures are. After that go on with the next step. The lead has graphics reviewed by a fresh agent.
6. **No wide merges.** Merge `claude/relaxed-mccarthy-flg182` into your branch when the lead says so, or before a step is handed over.
7. **Pictures** go to `docs/pictures/2026-12-27-night/<job>/` on your branch: at most four per step, JPEG, under 400 KB each.
8. [Saving usage](../PROTOCOL.md#saving-usage) applies. Start slow builds first and do something else meanwhile. No questions to `@saaf1` at night: take the better option, and note it.
9. Nothing here may loosen a check, a budget or a golden picture. No game words in `crates/`, and no files from private repos.

## Set up a machine
2C in [`docs/LIVE-SCENE.md`](../../docs/LIVE-SCENE.md#2c-build-it-here) and `.github/workflows/live-scene.yml` show how to make the ship, shore and man in `out/`. For stills: `cargo xtask shot`, with a small scenario of your own in `scenarios/` if needed. Lavapipe draws without a graphics card, so a picture takes a while and shaders build slowly at first: a mesh that is missing in the first pictures may only be late.

## Notes per job
Each job adds its own part here when it ends a step: done, left, tried without success.

### Speed
**Times are from the owner's M1 Pro** (`docs/mac-speed-hour/` on `mac/speed-results`), at 2560×1440 and `Max`, unless a row says that something was only counted. `eng-view <scenario> --mac-test <letter>` measures one group of parts, `--benchmark file --costs` one line per part.

| Idea | Could save (guess, of ~51 ms at 1440p) | Did save | Costs in looks | State |
|---|---|---|---|---|
| One line per part: `eng-view <scenario> --benchmark file --costs`, some lines only with `--only word,word` | nothing itself | – | none | kept |
| Follow each ray to the sea once, starting where the depth pass ended | – | the second of two searches along each ray on open sea | none | kept |
| Store the added-up waves, on the open sea and near a shore | 3–5 ms on deck, >10 where the sea fills the view | 25–29× fewer wave sums in the storm. **One stray reading on a virtual Mac had it slower: open** | at most 0.82 pixels and 1 cm beside a hull | kept, to be measured |
| – the same with the first, coarser settings | a little more | – | up to 1.64 pixels through a narrow lens and 11 cm beside a distant hull; three tests failed | dropped |
| Lightest men (2,800 triangles, not 9,900) for crowds and shadows | 5–8 ms with idea 7 | crowd: 2.59 → 1.11 million triangles | none seen | kept |
| Far men (458 triangles in one part, no pictures) for the two widest shadow maps and for men under 14 pixels | shadows' share of the ~20 ms that don't depend on pixels | crowd in the widest map: 2,755 → 458 triangles and 11 → 1 draws a man | 0.08 of 255 on average seen from above the deck, 0.004 from 250 m; nothing seen | kept |
| Small men in one part with one material: 2,409 triangles below 0.2 of the picture's height, 782 below 0.08 | – | `battle` from outside the ship (`ship`): view 1,418,480 → 1,221,180 triangles, 135 → 125 draws; shadows the same, 428,646 in 138. From the deck: view 1,367,777 → 1,352,887, 175 → 176 draws; shadows 1,196,865 → 1,112,026, 257 → 247. Beside a man: view the same, shadows 962,773 → 929,424, 153 → 143 | hair a bit smoother; no pop seen in a moving film ([pictures](https://github.com/SAAF1/Game-engine/tree/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/men)) | kept, to be measured |
| – what is left from the deck | – | – | all men together: 446,000 triangles in view and 707,000 in the shadow maps. Probably mostly those within a few metres (10,000 to 58,000 each), not counted one by one. `LessInShadows` is ready for the shadows, off | open |
| Men who share a model look different (`character/looks.rs`), by numbers for each man and not by more models | – | `battle` from the deck: 221 → 228 draws, 1,586,295 → 1,605,554 triangles | [the crew walking](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/men/8-everyone-at-his-own-pace.jpg), each at a pace of his own (`tools/battle.py`); light over dark clothes or dark over light, hats and caps, skin, hair, height, build and bearing differ; one face, hair cut and cut of clothes for all | kept, not timed on a real graphics card |
| – draw the widest shadow maps in turn | – | – | shadows on a moving ship would jump by about 2 pixels, and with far men little is left in those maps | dropped |
| – leave ships outside the picture out of the mirror | 72,604 triangles in 40 draws | – | – | dropped, too small |
| – ropes that keep more or less of their width | – | – | ropes kept 63% (slow turn) to 68% (slow pan), against 68% now; more or less error by view | dropped |
| Joined picture: distance in 8 bytes a pixel, not 16 | 59 MB of memory traffic a picture at 1440p | counted, not timed | none: 45 of 45 pictures the same | kept |
| – sharpening, tones and the last copy in one pass | ~0.2 ms | – | – | later |
| – sketchier man from the third level, earlier | – | – | gaps in his shirt and spiky hair at 420 pixels | dropped, a level in between instead |
| – sew the edges of the lightest shirt together | – | – | changed nothing | dropped |
| Wear and dirt from a small stored block | 5–8 ms | this noise is read, no longer worked out per pixel. **One stray reading had it slower: open** | marks sit elsewhere, same kind | kept, to be measured |
| `Max` draws 44% of the pixels, built up over time and sharpened | 12–21 ms | 56% of the pixels | small ties and finest foam a bit softer at 2×; 68% of ropes kept against 75% (slow pan); no trails seen | kept, off with "every pixel" |
| – 59% of the pixels (0.77 of each side) | 8–14 ms | 41% of the pixels | error 3.89 against 4.27 at 44% and 3.11 at all pixels | dropped, too little for its price |
| – a quarter of the pixels (half of each side) | 18–28 ms | 75% of the pixels | 36% of the thin rope pixels break up, against 23% at 44% of the pixels and 14% at all of them | **open again:** in rain most of it was the far rain, and in dry air ropes that were too narrow (see below). Counted again in dry sunset light with the ship rolling, all lines, seams of the sails too: 19% against 14%. Films: `12-ropes-25-against-44.mp4` before, `13-ropes-25-against-44-after.mp4` after the row about thin ropes below |
| **The open sea is a mesh, not a ray followed for each pixel** | – | the reason why the four-ship storm draws in 34 ms at all; the sea is now 5.7 of 33 ms on the card | none found: within gate 5's limits, which @saaf1 loosened for far water | kept, default. `--sea-rays` brings rays back |
| – also through a spyglass, with up to 3.6 million corners | rays took **250 ms of 304** in a storm at 5°, and the card hung once (job 22) | whole picture **304 → 38 ms** (job 27), of which the sea is about 30: 11 for the points, 13 for the corners, 5 for the color | none seen: gate 5 passes at 2.5° and 5°, in the storm too | kept, `--sea-rays` brings rays back |
| – its waves kept through a lens too (`water/kept.rs`) | the first mark of a spyglass is **11.6 ms** on the Mac, 3.0 in an ordinary storm (job 28) | counted, not timed: per picture at 15° 1,080,000 points and 1023 moments of tiles, 8.2 million wave sums, not 242 million; at 5° 1,055,000 points, 1718 moments, 14 million, not 236. Views of 28 and 40° had run out of room in a storm and added everything up as well: 10 million, not 261 | gate 5 passes: at most 90% of the limit at 2.5° (88% before), 83% at 5° or more in a wind. Through lenses under 8.6° the moments are up to twice as close. `spyglass-kept-waves.jpg`: before above, after below, 0.4 of 255 apart | kept, to be measured |
| – each pixel of the water gets its color once (`water/once.rs`) | part of 18 ms in the breeze seen from above | **4.4 ms of 29.3** (24.7–25.8 left) | same contrast as with rays (16.50 against 16.49 of 255) | kept, `color_on_mesh` brings the old way back |
| – the same mesh and one color a pixel at a shore too | the sea is 10–15 of 32 ms in `target_storm`, 6.5 of 17.6 in `live_sunset` (job 37) | **1.9 ms** in `live_sunset`: 17.6 → 15.6 (job 40), sea now 3–4 ms on the card. Only 0.8 in `target_storm`, still 30: there the color costs 7–12 | none seen in stills or a full turn past the land; water is within gate 5 where it wasn't checked before. `shore-coarse-above-fine-below.jpg` | kept, `--coarse-shore` brings the old mesh back |
| – what grows in a storm: `--mac-test u` | the breeze goes from 16 to 21 ms on the card about 170 s in | measures only: without water on deck, wet hulls, spray, wakes or foam's pattern, round after round until `--minutes` is over | – | run (job 40): it is the water on deck, 0.2 ms at first and 3–4 at the end. That is being built again |
| – pixels look only at the pieces of a wake that matter there | – | to be timed | none | kept, `whole_wakes` |
| – mesh left out of the depth pass, nothing past 1.5 km, no holes, one shadow sample | 1–2 ms | nothing certain | – | dropped |
| No sorting of lamps on the card (`--no-card-clusters`) | its passes run in every picture, also without a lamp | to be timed | none expected; scenes with lanterns need it | a switch until timed |
| One sky instead of a searched array of them | 3 ms: sky light costs 3.2–3.8 ms | **2.8 ms** in the battle: 27.4 → 24.5, in parts measured one after the other | none | kept, `--many-skies` brings the array back |
| Simulation beside the picture, hulls side by side | – | the frame no longer waits for it; ~10 ms remain on the main thread | input is felt up to 6 steps later in a view that plays by itself | kept, `--in-line` |
| Corner shading: one direction per picture, 6 samples and not 18 | 2–4 ms | two thirds of the samples | 0.6 of 255 on average, equally bright, 4% more change between pictures | kept |
| – 4 samples (`Low`) | 3–5 ms | – | lighter by 0.9 of 255 and coarser | dropped |
| Marks on planks from one stored picture, read once, not once for each size | – | sea-less parts of the picture: main pass of the battle 1.4 ms shorter; whole surface noise 2.8 → 0.8 ms in the calm | marks sit elsewhere, same kind | kept, `SurfaceNoise` brings the old ways back |
| The same stored block for wet hulls and the color of thrown water (`lumps.wesl`) | – | to be timed; one read where eight numbers were worked out | storm: at most 0.004 of 255 on average. In a splash the white sits elsewhere, same kind and same outline: with the old way kept inside the block's range the picture was the same | kept |
| Exact water beside hulls: one round of corrections, not three | – | **4.4 ms** with four ships (depth pass 8.2 → 5.3) | none, gate 5's tests pass | kept |
| Under a grey sky, roofs keep the light from above off, not shadow maps | – | **3.9 ms** of the frame with four ships, 1.5 in the battle (job 22, roofs included) | deck 2.4 of 255 brighter; below deck the same, because the maps come on while the eye is there | kept, `--overhead shadowed` brings the maps back. Men seen under a roof from outside still get the light |
| Rain falls while the picture is joined, not in a step of its own | – | battle: 1.69 ms on the card left, 2.01 of the frame. 2.5 before | none | kept |
| – glow, tones and sharpness in one step too | 1–2 ms | at first the **frame was 0.5–1.4 ms longer** in all six scenes. Timed again with the rest cheaper (job 22): 0.1–0.4 ms shorter, which is noise | none | replaced by the next row |
| – glow and tones while joining (`--last-steps in-join`), and sharpness also straight to the screen (`to-screen`) | part of 5.5 ms at 3456×1944 (job 39) | not timed on a real card. Full-size steps after the small picture: 5 before (joining, glow, tones, sharpness, copy), then 3, then 2. It reads each stored table once a pixel, where the last try read it three times | [side by side](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/men/11-fewer-last-steps.jpg): 0.05 to 0.13 of 255 on average. Only single raindrops differ more. Glow comes one picture late | off until timed: judge whole frames, the last mark isn't comparable |
| The grey of far rain goes over each sample before joining, not over the joined picture | – | not timed; nine depth reads fewer at edges, up to five more powers elsewhere | [ropes before and after](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/men/10-ropes-before-after.jpg): it had cut dark ropes along the small pixels. 41% of the sky shone through them at 25% of the dots, now 2.4% (test `far_rain_does_not_cut_ropes`). 44% is better too | kept |
| Thin ropes 1.4 small pixels wide with a soft edge, where small pictures are joined | – | not timed: a few sums for each rope pixel and each of the 6 samples, up to 8 more reads where nothing but ropes is around | the thinnest ropes have three sides, so they looked as narrow as 0.74 small pixels and got gaps up to 12 pixels long. Test: holes in **8.1% → 0.1%** of the rows. Film at 25%, thin ropes before the sky: holes 11.0 → 9.7%, broken 12.0 → 10.7%, flicker 0.214 → 0.183. In front of sails and in the crowded shrouds no real change (all thin ropes broken 18.2 → 18.3%), and at 44% about even (13.2 → 13.7%), though gaps and dark dots are gone there too. Thin ropes are paler and wider than with four times the pixels. A looser limit on the old picture helped nothing. `14-thin-ropes-before-after.png` | kept |
| – joining reads each picture less often | part of 2.3 ms | counted, not timed: 10 reads a pixel, not 20. Four gathers give all nine depths; colors come from the sample itself, its sides and the near corner | [before and after](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/men/9-joining-before-after.jpg): 0.25 of 255 on average, 10 or less in 99.9% of pixels, at ropes and edges. In a film of a second 1% more change between pictures. Nothing seen | kept, to be timed |
| – glow spread with 4 reads a pixel, not 9 (`cinema/glow.wesl`) | part of 1.5 ms | counted, not timed | with the row below: 0.75 of 255 on average, 6 at most. Nothing seen | kept, to be timed |
| – glow from 256 pixels of height, not 512 | – | – | worked out from two pictures with small lights added: small lights flicker 2 to 3 times as much | dropped |
| – Bevy's own step against bands (`DebandDither`) off, because the grain does the same | part of 1.5 ms | 6 powers a pixel, not timed | the grain is now at least one step of 8 bits, in dark tones too | kept, to be timed |
| – a cheaper join | 1 ms | nothing | – | dropped |
| Corner shading skips the sea and the sky (`cinema/corners.wesl`) | part of 0.48–1.35 ms, now timed in its own column | not timed on a real card | none: 0 pixels differ in the test without smoothing over frames | kept, `Without.dry_corners` turns it off |
| Haze is skipped where it covers less than 0.02%, and asks for the horizon's color once | part of 0.54–1.36 ms | not timed on a real card | battle and sunset: 6 of 255 at most, as between two runs of the same program | kept, `Without.sparing_haze` turns it off |
| Roofs and rings of drops | up to 0.75 ms each | looked into only: [why there is little to win](../../docs/SPEED-IDEAS.md#nineteenth-round-what-a-ship-costs-checked-in-the-code) | – | nothing changed |
| The spyglass's shader is made ready on a triangle outside the picture | – | one picture of 330–422 ms at the start | none | kept. The old way hung the card in 4 of 27 starts of rough scenes, the new way in 0 of 33 (jobs 19 to 23): likely the cause, not proven (chance 1 in 20). A wind's sea no longer needs that shader at all |

**Measured frames** (2560×1440, `Max`, wet, ms):

| Scene | Frame | When |
|---|---|---|
| Battle, two ships, 100 men | 19.1 (18.6–19.9) | c11d93f5 |
| Four ships, 400 men | 21.2 (20.5–22.3) | c11d93f5 |
| Storm, one ship | 19.2 (24.8 before tonight's last steps) | 0d4929f7 |
| Sunset at a shore | 18.4 (20.2 in the morning) | 0d4929f7 |
| Breeze | 16.4 | 537a352b |
| Calm | 14.4 | 0d4929f7 |

The others with one last step, which is off since. So 60 pictures a second (16.7 ms) hold in the calm and the breeze, not yet in a battle.

**Mac job 34 hung the owner's Mac.** Part `j` lets the waves stand still right after rays. Rays leave no corners behind, so the mesh's list of corners ran to 4 billion entries (103 GB asked for at once, seen here too). Only the measuring program can let waves stand still. Fixed, with a test. The program now also ends itself above 8 GB of memory, when the Mac has to put 4 GB more away than at the start, or when a picture takes over 30 seconds, and it waits while no window shows its pictures.

**A budget for the full battle:** 14 ms on the card at 2560×1440, `Max`. A plan, not a measurement; the last column says what makes the part fit.

| Part | ms | What makes it fit |
|---|---|---|
| Depth and shadows | 2.0 | light men and ships, far men in the wide maps |
| Ships and people | 3.0 | 44% of the pixels, stored noise |
| Sea with mirror | 2.5 | stored waves, foam read and not worked out |
| Water on deck, waves crashing over it | 1.0 | thin layers, nothing where it is dry |
| Smoke, spray and rain | 2.5 | all in **one** picture at half size or less |
| Corner shading, haze, glow | 1.5 | half size, built up over time |
| Building up, sharpening, tones | 1.0 | one pass where possible |
| Left over | 0.5 | |

**In files of others:** `water.wesl` (following the ray, start of `fragment`), the drizzle hook, `noise()` in `surface.wesl` with bindings 101 and 102, one word (`occlusion: OverFrames`) in `golden.look.ron`, `cinema/` (join, sharpness, corner shading), the levels in `show.rs`.

**Left:** Mac times; men in the middle distance (about half of all triangles on deck are their single hairs); fewer tile stores; drawing size that follows the time; MetalFX.
### Splash
**Step 1, done: things that fall into the sea splash.** Pictures: [`splash/`](https://github.com/SAAF1/Game-engine/tree/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/splash), from `scenarios/splash.scenario.ron`.
- The simulation reports what meets the water (`Frame::splashes`: where, how fast, how wide, how much energy the water took), and a test holds that it does so the same every time. `Trails` keeps the last 40 s, and everything drawn follows from that and the time.
- A splash is as large as the water that energy can lift: a 130 kg crate from 6 m makes about 0.9 m, a cannonball at 400 m/s about 2.7 m with a jet 9 m high.
- `water/splash.rs`, `drops.wesl`: a torn crown, then beads, then the jet from the middle. `splash.wesl`: the foam ring that spreads and fades, milky water, and rings of waves in the slopes only. No height changes.
- **Hooks in files of others:** in `water.wesl` one import, two fields at the end of `struct Sea` and one loop after `wakes(...)` in `fragment`. In `play.rs` the memory of splashes.
- **Off switch:** the resource `NoSplashes`. `Low` draws 40% of the cards. **Cost:** nothing in the scene, nothing drawn. The largest splash is 1,600 small cards, the foam one loop over at most 12 marks for each water pixel. I expect 0.2 to 0.4 ms at 2560×1440 on an M1 Pro with a splash near the camera, but nobody measured it on a graphics card. Lavapipe shows no difference.
- **Left:** drops don't show in the mirror. Things thrown from a deck have only been tried from a raft.
- **Tried without success:** visible mist (looked like brown smoke at sunset, so only a trace is left), one picture for sheets and drops (looked like torn paper: drops now change over into round beads), light per corner (the lights can't be read there in Bevy 0.20).

**Step 2, done: waves that hit the hull throw water up along it.** Pictures: `splash/3-side-before.jpg` and `3-side-after.jpg`, the same moment of the live ship sailing into the waves.
- `water/blows.rs` asks the simulation's sea and the recorded trail, ten times a second, how fast water and planks meet at ten places along each side and at the stern. Only water that stands above its calm level counts, so the weather side is struck and the lee side hardly at all. Tests hold that, that a calm sea gives nothing, and that the same moment always gives the same blows.
- What it throws up uses the drops of step 1: a sheet that climbs the planks, torn along its top. Nothing flies through the planks, and above the rail the wind carries it across the deck. The hardest hits in a fresh wind go 2 to 3 m up, most only half a metre.
- **Hooks in files of others:** none. **Off switch:** `NoSplashes`, as before. **Cost:** at most 32 splashes at once instead of 16, hidden when unused. For the processor, the sea is worked out at 7 more moments every half second for each ship. Neither was measured on a real machine.
- **Left:** a hit doesn't leave foam of its own on the water. In a following sea there is little to see at the stern. The old spray from breaking crests (`spray.rs`) can look like small upright squares in the distance.
- **Tried without success:** counting every meeting of water and hull (the lee side got as much spray as the weather side), one brightness for a whole sheet (a flat, tan patch at the bow).

**Step 3, done: what the drops reach gets wet, and dries again.** Pictures: `splash/4-deck-before.jpg` and `4-deck-after.jpg`, the live ship in 14 m/s of wind.
- `water/aboard.rs` keeps a map of 8 by 32 squares for each of the nearest 8 ships, seen from above. Hits on the hull, seas over the rail and splashes beside her wet the squares their drops come down on, with the wind. After 34 s they are dry again. Everything follows from the hits and the time, so the same moment is always equally wet. Rooms below the deck stay dry.
- Splashes also raise the wet edge of the planks outside, which `film.rs` already drew.
- **Joined with Rain's surfaces** (`splash/8-wet-deck.jpg`): wherever water comes down on a ship within 150 m, `aboard.rs` writes one `MakeWet` for each patch, and more while water runs on. So her own planks turn dark and glossy and dry in Rain's four minutes. On such ships `aboard_film.wesl` draws only running water. On models without those surfaces it still draws the wetness too, and there `wetness_at` works as before.
- Rain remembers 32 places for all ships together. In a long storm with several ships close by, the driest are forgotten.
- **Hooks in files of others:** `scenarios/fake.scenario.ron` drops its second ball beside the ship, so `cargo xtask shaders` also draws the wet deck. **Off switch:** `NoSplashes`. **Cost:** dry ships draw nothing. A wet one draws her deck a second time without depth or shadow passes: I expect 0.3 to 0.5 ms at 2560×1440 on an M1 Pro when the deck fills the picture. Not measured there.
- **When merging:** the files on wet decks are called `aboard.*`, because the shore has `wet.*`. The rock in `fake.scenario.ron` is the same change as on `night/rain`: without it `cargo xtask shaders` fails on the shore's `wet.wesl`. But ground anywhere in a scene puts the whole sea on the coarser mesh (`ViewGrid` is off), and two tests in `tests/wind.rs` then fail by up to 29 cm. So `Studio` in `water/tests.rs` leaves the rock out: take that change along with the rock.
- **Left:** in a strong wind the wet places run together and the whole deck is dark. Sails and masts don't show in the pools.
- **Tried without success:** the same film everywhere (a blue deck, not a wet one), and water that lands as far in as its highest drops (the lee half got the wettest).

**Step 4, done: waves that hit the hull leave foam beside it.** Pictures: `splash/5-foam-before.jpg` and `5-foam-after.jpg`, the lee side of a ship lying still in 14 m/s of wind.
- The harder the hit, the wider the band of foam along the planks. It drifts outward and fades like the ring of a splash. Under sail it adds little, because the wake is already there.
- In `water.wesl` the cards of the old crest spray have softer edges when they are small and far away. In the one pair I compared, I couldn't see a difference.
- **Hooks in files of others:** the length of `marks` in `struct Sea` of `water.wesl`, 24 instead of 12. **Off switch:** `NoSplashes`. **Cost:** the loop over the foam marks can be twice as long for each water pixel, but it skips marks that are out of reach. Not measured on a graphics card.

**Step 5, done: water that comes aboard runs over the deck and drains.** Pictures: `splash/6-aboard-before.jpg` and `6-aboard-after.jpg`, looking to the bow in 21 m/s of wind, half a second after a hard hit there.
- Where the sea stands above the rail, or a hit throws more than a metre of water over it, a sheet of water with foam lands on the planks. It runs to whichever side is low, as she really rolled since, stops at the rail, thins out, and is gone after 14 s. What it ran over stays wet and dries like the rest. It uses the sea's own foam pattern.
- The top of a sea that stands above the rail also tips over it in the air. That adds little: with this ship the sea stands at most 0.4 m above the rail, only at the bow, and the thrown water of step 2 hides most of it.
- `wetness_at` for Rain is unchanged. `water_at` in the same file also says how much water runs there.
- **Also repaired from step 3:** water without `SurfacePlugin` couldn't load the film's vertex shader. Four tests found it.
- **Hooks in files of others:** one line in `water/mod.rs`, which hands on the foam pattern. **Off switch:** `NoSplashes`. **Cost:** nothing on dry ships. The map is 34 KB for all ships, sent only while something is wet, and planks under running water take four more texture reads. Not measured on a graphics card.
- **Left:** the water has no thickness, so it doesn't stand against the rail or part around the mast, hatches and guns. The deck counts as flat apart from how she lies.
- **Tried without success:** foam made from noise (looked woven, like bricks), and foam that covers most of the water (looked like snow).

**Step 6, done: harder bow hits, and water pours out of the scuppers.** Pictures: `splash/7-bow-before.jpg` and `7-bow-after.jpg`, `7-scupper-before.jpg` and `7-scupper-after.jpg`, the same moments of a ship in 21 m/s of wind.
- A bow that falls onto a wave throws more water than a wave that only passes along the side: how fast the bow itself comes down now counts. The torn sheet and the drops are finer.
- What runs over the deck leaves through the scuppers on the low side, as streams down the planks, as long as water stands there.
- Water on the deck is clearer: you see dark planks through it, with broken foam on top. The furry white fringe at the waterline of the hull is gone.
- When more splashes are remembered than fit, the faintest goes, not the oldest, and it has faded out before. Many small ones no longer push out a large one.
- **Hooks in files of others:** in `play.rs`, which splash is forgotten. **Off switch:** `NoSplashes`; `Low` draws 40% of the cards. **Cost:** far splashes use fewer cards (an eighth at the least), so I expect less than before. Not measured on a graphics card.
- **Left:** spray reaches the rail but rarely flies high over it. Some sheets still look like smooth tan tongues in low sun. Water on the deck still doesn't part around masts and guns.
**Repairs after the review.** They change what it costs, not how it looks.
- A ship whose rail stays under water used to find a new hit at every look, about 8,000 in all. Now the sea comes aboard while it rises over the rail, where it stands highest and when it goes down again. More than 2 m under counts as swamped, and nothing comes aboard. In a test over 40 s a ship held 0.3 m under counts 821 at 21 places, 1 m under 702, 3 m under none. The map of wet squares works out what is the same for all squares once.
- Mist that nobody can see is no longer drawn. A splash without a hull had some that hid 0.7% of what is behind it at most: it is gone. Mist at a hull goes as soon as it hides less than 0.4%.
- A window works out 3 moments of the sea per picture at most, the newest first (`Moments`), so a cut to another ship doesn't stop it. Stills still get everything at once.
- Only the 24 patches of foam that are kept are traced back to calm water.
- `NoSplashes` now also stops the search for hits and wet places. `Low` keeps 8 patches of foam and draws no water on deck.
- Streams from scuppers reach the sea from up to 15 m instead of 4 m.
- **Hooks in files of others:** one line in `view.rs` for `Moments`.

**Step 7, done: water on deck has depth, and spray is whiter and finer.** Pictures: `splash/9-deck-before.jpg` and `9-deck-after.jpg`, `9-bow-before.jpg` and `9-bow-after.jpg`, the same moments of a ship in 21 m/s of wind.
- Water on deck is now worked out on a small height map per ship (16 by 64 squares, `pools.rs`). It pools behind the bulwark, sloshes as she rolls, parts around masts, hatches and guns, and leaves through the scuppers.
- It is clear, so the wet planks show through. Foam is torn and thins out, and stays a second or two where the water lies still.
- A bow that falls onto a wave now throws its water up to 30% faster, so over the rail and onto the deck, and the burst starts as one dense white mass. Drops are finer and there are more of them, with froth low along the planks and large pieces only in the first moment. Dense water is white from the side too, not only against the sun.
- **For Rain:** `MakeWet` with an amount near 1 leaves puddles on the narrow top of a rail, which look like snow or a mirror with a hard edge. Splash now asks for 0.55 at most.
- **Hooks in files of others:** none. **Off switch:** `NoSplashes`; `Low` draws no water on deck. **Cost:** four ships that are all hit every two seconds take 0.37 ms of processor time a picture together, 99% of the pictures stay under 0.62 ms and the worst took 0.96 ms, in a release build on the shared cloud machine (`four_wet_ships_cost_little` prints it). Not measured on a Mac. The film reads the foam pattern six times instead of four. Not measured on a graphics card.
- **After the review:** a hit is remembered for as long as its water shows, the picture no longer mixes with a dry deck while water is still being worked out, runs that aren't shown wait their turn, and small boats hold less water so it stays calm. The divisions in `drops.wesl` can't be by zero any more.
- **Left:** drops within a few metres of the camera still look like small balls, and a few flakes stay at the rail. The water doesn't mirror sails and masts. The stream from a scupper is drops, not clear strands.

**Step 8, done: drops look like drops, and any source can pour water on a ship.** Pictures: `splash/10-deck-before.jpg` and `10-deck-after.jpg`, `10-cannonball-before.jpg` and `10-cannonball-after.jpg`, the same moments.
- Fast drops are drawn out along their way and fall in strings, so spray near the camera no longer looks like sand. Drops that hang in the air stay round.
- What strikes fast and narrow, such as a cannonball, throws a white core with torn mist and single drops around it. A crate still lifts a clear, glassy crown.
- `eng_bevy::water::Poured`: any source lists `Pour`s under its own name, with the ship, place, size, depth, speed and time. That water runs, foams and drains like a wave's. It is only the water on deck, not its way through the air.
- **Hooks in files of others:** one line in `water/mod.rs` (`pub use`). **Off switch:** `NoSplashes`; `Low` as before. **Cost:** as many cards and texture reads as before, but up to three in sixteen of a cannonball's cards are now mist, which is larger, so near splashes fill more pixels. Not measured on a graphics card. `Poured` costs nothing while it is empty.
- **Left:** a few flakes stay at the rail. The water on deck doesn't mirror sails and masts. The stream from a scupper is drops, not clear strands. The hull outside dries in 35 s, the deck in four minutes.

**Step 9, done: wind takes the tops off breaking waves, and anything can throw water up.** Pictures: `splash/11-crest-before.jpg` and `11-crest-after.jpg`, `11-bow-before.jpg` and `11-bow-after.jpg`, the same moments of a ship in 21 m/s of wind.
- The before picture is from before Look's new sea, so foam and distance differ for that reason too.
- Torn wisps of mist and drops lie along the wind on the crests that break, out to about 150 m. They were a few round flakes within 50 m. The bow's bursts use the same picture of drops as the splashes.
- **For Shore:** `eng_bevy::water::Tossed` takes a list of `Toss`es under a name of your own: time, place, half the length of the line, which way, how fast up, how the water moves, how much (0 to 1), seed. Put one for each stretch where a curl lands, about 4 to 7 m/s, for as long as `Tossed::LASTS` seconds after it. The wind is the scene's. Tried on open water only, not yet at a beach. It throws drops with little mist, and shares the room for 32 splashes with hulls and cannonballs.
- The crash in `aboard_film.wesl` was a fault in Mesa's software driver: with several samples per pixel it runs a loop for hidden pixels without ever storing which table the camera is in. The shader now looks at the camera before the loop. Test: `a_wet_deck_behind_something_can_be_drawn`. A Mac doesn't use that driver.
- **Hooks in files of others:** `water.wesl` (spray part only), three lines in `water/mod.rs`. **Cost:** 5184 cards for crests, those behind the camera left out at once, one more texture read for each spray pixel. Not measured on a graphics card. **Off switch:** `NoSplashes`; `Low` draws only the crests within 50 m. `Tossed` costs nothing while it is empty.
- **Left:** mist close to the camera is still a little patchy. The wisps are thin, so in a flat light they hardly show.

**Gemini's round 16:** three of its mistakes were in my files, all true, now fixed and each with a test: a ship on her side had no direction to throw water in, marks of fallen things vanished at once when the table was full, water on deck lost its up when a ship was turned over within one step. A fourth, in `gleam.wesl`, wasn't the zero it named, but the floor's slope was wrong along the picture's edge; fixed too.

**Step 10, done: wet decks mirror the sails.** Pictures: `splash/12-deck-before.jpg` and `12-deck-after.jpg`, the same moment, to lay beside Gemini's `a/05-deck-wet-3.jpg`.
- The mirror on wet wood only found what the picture shows, and 20 m away at most, so looking down on deck it never found a sail. Now the 12 nearest large flat things within 60 m are in a list (`cinema/flats.rs`), and each wet pixel asks where its ray meets them. Water that stands on deck uses the same list.
- **For everyone:** sails are found by themselves, once per ship, when something first gets wet: cloth that light shines through, nearly flat, 6 m² or more. Anything else joins by getting the component `eng_bevy::cinema::Flats`: four corners, a color, how much light goes through.
- **Cost, counted and not measured:** 12 plane tests without any texture read, then at most 4 reads where a ray hits. The search in the picture got shorter in return, from 13 steps to 11 for a film and from 28 to 23 for a puddle, each a depth read, three times per pixel. More pixels take part, though: wet wood seen from above mirrors 0.4% or more of what is over it and used to be skipped. Please time it on the Mac. **Off switch:** `wet_mirror: false`.
- **Hooks in files of others:** `gleam.rs` and `gleam.wesl` (the lead gave me this step), `sky_light` split off in `through_air.wesl`, one word in `roofs.rs`, a few lines in `cinema/mod.rs`.
- **Left:** a sail is mirrored as a flat sheet of one color where the picture doesn't show it, without its seams and shadows.

**Step 11, done: wet wood is brown, no mirror on the rail.** Pictures: `splash/12-wood-before.jpg` and `12-wood-after.jpg`, a moment after a sea came aboard; `12-deck-after.jpg` shows it too.
- Measured beside Gemini's picture, our wet deck was as dark already, but bluer and with half the contrast. Soaked wood now shows its brown, is a bit darker, and water lies in its grain in long threads: a glint here, a dull stretch beside it. Other wet things keep their color.
- **The white patches on the rail were puddles.** Splash asks for 0.55 at most, which leaves none, but wet places add up. Many small splashes now add up to 0.7 and no more, wet through without puddles. One that brings more by itself, and rain, leave puddles as before.
- **For Rain:** the lead let me change this in your `surface/surface.wesl` (`splashed` and the wet part) and `surface/wet.rs` (`SOAKED`). It costs no texture read. Rain wets the same wood, so a deck in rain is browner too.
- **Left:** the threads fade out some 15 m away. The dull part of the rail still sparkles in single pixels.
- **Checks of steps 10 and 11:** of the 258 tests of `eng-bevy` 251 pass, 6 are always left out unless asked for, and 1 fails: `no_crest_is_skipped_in_a_wind`, as on the shared branch; `night/speed` repairs it. `cargo xtask shaders` stopped at `rain.wesl … never used by this scene` before the merge, which Rain repairs; all 77 shaders load when checked by hand.

**Step 12, done: the bow wave no longer covers its own spray.** Pictures: `splash/13-bow-before.jpg` and `13-bow-after.jpg`, the same moment.
- A blue strip lay across the spray at the bow: the curl of the bow wave was drawn after the drops in front of it. Now the curl comes first, then spray, then splashes (`AFTER_WATER` in `water/spray.rs`). Costs nothing.
- **Tried and taken back:** thicker mist blown off the crests far away. In low sun it grew tan patches, and at one crest a white lens floated free of the water.

**Step 13, done: the wet mirror looks one way per pixel, not three.** Pictures: `splash/14-mirror-before.jpg` (three ways) and `14-mirror-after.jpg` (one), the same moment, joined over time.
- Each picture looks another way and joining averages them. In this still the two can't be told apart: they differ by 0.3% on average. I haven't watched it in motion, where joining has less to average. A single picture, not joined, still looks three ways.
- **Off switches:** `Without.one_mirror_ray` goes back to three, `Without.wet_mirror` leaves the mirror out. In the studio: `--off one_mirror_ray` and `--off wet_mirror`.
- **The copy stays.** A shader can't read the picture it is writing, and the mirror reads it wherever it finds something on screen. The wet pixels could go to a second picture and be blended in, but that loads and stores the whole picture too, so I expect no gain. Dry pixels already stop after one read.
- **For the Mac:** please time "three rays for that, not one" beside the wet mirror itself. Nothing here is measured on a graphics card.

**Step 14, done: the color of the wood.** Pictures: `splash/15-deck-before.jpg` and `15-deck-after.jpg`, `15-ship-before.jpg` and `15-ship-after.jpg`, the same moments at noon. Chosen by eye beside Gemini's `j/01` to `j/03`, at noon, at sunset and in rain.
- **To see it, make the ship again:** `npm run detailed-ship` in `tools/cooker`, about two minutes. The boathouse and beach use the same spar wood: `npm run shore`. I haven't looked at those.
- Masts, yards, rail and hatch were orange and shiny; now they are gray-brown and dull. The band along the hull is oak, no longer honey. Tarred ropes are nearly black. Spars darken more when wet.
- Old wood went peach where it should go gray. It now grays plank by plank and in streaks along the grain, planks differ more in color and in gloss, and black tar lies in the seams of deck, bulwark and hull.
- Gemini's numbers made masts and rail pink, and my second try made them green. What is in the files lies between.
- **Where:** `spar` and `deck` in `assets/surfaces/`, the tints in `tools/cooker/src/detail.mjs`, the wood lines in `surface/surface.wesl`. Tone, contrast, exposure and clouds are untouched. No texture read more than before, so I expect no cost. No off switch: it is the color of the material.
- **Left:** in low sun the red bulwark still glows orange; most of that is the light. A mast close by is smoother than a real one, without cracks. Worn paths wait, as agreed.

**Step 15, the water aboard is one body ([`WATER-ABOARD`](../../docs/specs/WATER-ABOARD.md), A1 and A2: done).** Pictures: [`splash/20-one-body-of-water.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/splash/20-one-body-of-water.jpg), the storm at 27.5, 29.5, 25.9 and 33.5 s. Deck draws the surface.
- `eng_ocean::basin` holds and moves it, `water/held.rs` steps it with each hull, `water/floors.rs` finds floor, masts, rail, open ports, scuppers and hatches in the hull's mesh. How it works is in the [water README](../../crates/eng-bevy/src/water/README.md).
- **In and out only at edges:** the rail, the sills of open ports, the scuppers (by depth and by the sea outside), hatches with the height of their frames, and what a wave throws over that burst against the side. 0.3 mm/s soaks into the planks, so squares run really dry.
- **Storm, measured from 11 to 45 s:** three big seas bring 9.3, 5.4 and 8.2 m³ aboard, 0.6 to 1.2 m deep on the low side, and 0.6 to 0.7 m³/s runs off.
- **The old thin pools are gone** (`pools.rs`, and most of `aboard_film.wesl`). Planks get wet and scuppers run from the same water. `Poured` works as before.
- **A mistake on the way:** what ran out over a rail or into a hatch also stayed in the solid square behind it, was drawn there and only seeped away. `a_wall_with_openings_that_is_a_square_thick_keeps_nothing` holds it.
- **For A4:** `Below` says for each hatch and stairway how much runs down now and how much did in all.
- **Hooks in files of others:** in Deck's `aboard_surface.rs` an unused function removed, one lint allowed, and `DeckWater` renamed `LooseWater`, because `cargo xtask check` allows no such word in a public name. **Off switch:** `NoSplashes`; `Low` doesn't draw it. **Cost:** nothing on a dry hull. 35 by 125 squares with 15 m³ take 0.32 ms a step on the shared cloud machine, 1 step in 100 above 0.57. Not measured on a Mac.
- **Left:** A3 waits for the lead. The sea that comes over an edge follows the simulation's sea, without the pile-up against the side.

**Steps 16 and 17, UNFINISHED, paused by the lead.**
- **Works, the flood (16):** water from a blow is what the bow really pushes above the rail, and a wave that strikes the same place again within 0.9 s counts only for the time since. Films stopped early: breeze to 122 s, at most 0.92 m³ aboard (156 before); storm to 87 s, 22.7 m³ came, at most 13.9 aboard, 0.93 m deep at that moment.
- **Works, on deck (17):** `Basin::catch` and `Spills` in `eng_ocean::basin::trade` turn lumps into water aboard and back. `water/falling.rs` plays them with each hull: `Falling` is what falls off it, `Flung` takes water in the air from any source. Nobody draws or fills them yet.
- **One test is red:** `what_flies_in_lands_runs_and_falls_out_again` wants 80 % to fall out again, 64 % did (1.30 of 2.04 m³). Probably the planks soak up the rest, as in the test with poured water (0.71 m³). Not checked. The other 5 of `water::held` pass.
- **Not run on this state:** `cargo xtask check`, lint, step time, pictures. After a minute 9 % of the water is still aboard in the box test, not 1 %.
- **Next, if the plan stands:** settle that test, checks and step time, let blows throw lumps instead of `Pour`s, share lumps with Swell, then A3.
- **Why the great wave costs 10 ms of splashes, and what is done about it.** Job 82 on the Mac: `storm_loose --loose` from `port`, second 70, 29.9 ms, 10.0 less without splashes. Counted here at 960×540 (llvmpipe), how often each pixel is worked out at 69.2 s, the heaviest moment:

  | | before | now |
  |---|---|---|
  | mist, nothing or next to nothing to see | 33.4 | 2.1, and 1.1 that stop after one texture |
  | mist that shows | 1.6 | 0.15 |
  | sheets and drops, nothing to see | 6.0 | 5.2 |
  | sheets and drops that show | 0.6 | 0.6 |
  | **all** | **41.6** | **9.2** |

  - So it was mist at the rail: up to 1,600 cards a splash, up to 32 splashes, each hiding 1% or less. **Nothing of splashes or spray is nearer than 3 m there.** The pale soft patches near the camera (on the steps and the planks) are the loose water's own drawing, not this.
  - Now there are fewer cards of mist and each hides more, with single drops in it. Each card is cut to what can be seen on it, what is too faint isn't drawn, and a texture is read only where it is used. The number and size of sheets and drops is as before.
  - Found with it: after a fifth of its life mist took its thickness from the picture of drops, so it was made of soft balls. Now it keeps its own shape and gets speckled.
  - [69](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-28-near-spray/69s-left-before-right-after.jpg), [70](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-28-near-spray/70s-left-before-right-after.jpg) and [71 s](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-28-near-spray/71s-left-before-right-after.jpg). The spray is crisper. The grey film in front of the bulwark is a little weaker at 70 s. If that is missed, raise `SPARSE` in `drops.wesl`.
  - **Milliseconds are not measured yet.** If the time goes with the count, 10 ms become 2 to 3. `--mac-test i` has the line "splashes on whole cards, as before", which takes all of it back.

### Rain (`night/rain`)
**Step 1, rain in the world: done.** The streaks over the picture are gone from `haze.*`. How it works is in the [README of `eng-bevy`](../../crates/eng-bevy/README.md#the-new-look), pictures are in `docs/pictures/2026-12-27-night/rain/`.
- **Use it:** `Rain(0.0..=1.0)`, `--rain 0.7` for `shot`, `snap` and the viewer, `rain:` for a light in a look file. The old name `drizzle:` still works there, so no look file changed. `xtask snap` also takes `--wet`.
- **Cost:** nothing when dry. With rain, one full-screen pass (the veil: 6 to 12 noise lookups made in the shader, nine reads of the depth, one of the sky) and up to 96,000 small streaks (36,000 before the review). I expect 1 ms at 2560×1440 on an M1 Pro. **Not measured**, there is no GPU here.
- **Off switch:** `rain: Off`, `Few` or `Full` in each quality step of a look. Left out, `low` has `Few` (a third of the drops) and `medium` has `Full`.
- **Hooks elsewhere:** `cinema/mod.rs` (`make_rain`, `Rainy` in `dress_cameras`), `cinema/file.rs`, `options.rs`, `view.rs`, `capture.rs`, `snapshot.rs`, `studio.rs`, `eng-shot.rs` and `xtask/src/visual/` for the options.
- **After the review:** near and far rain read the depth of the finished picture; whether the eye is in the water follows the real ground; roofs cost nothing in dry scenes and those of removed things go; drops no longer jump when the rain changes. Tests now cover all but the depth, sheltering in the shader too. Hooks for it: `water/shore.rs` (`Floor::depth`), `water/mod.rs` (`EyeInWater`), and `visibility_km` 3.5 instead of 2 for the overcast light in `assets/looks/`, because the rain's veil now adds to the haze. Measuring a roof is **not timed**.
- **Left:** slanting rain doesn't blow in through doors or under a deck's edge. Only looked at in still pictures, not in a film. The wind is that of the whole scene, without gusts.
- **Tried without success:** following the slant up to the roof. Without walls in the height picture it rained inside the boathouse.

**Step 2, wet things: done.** Pictures in the same folder: [`2-deck-before-after.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/rain/2-deck-before-after.jpg) and [`2-shore-before-after.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/rain/2-shore-before-after.jpg) (`--wet 1`, the left halves are from before Look's fog), [`2-deck-rain.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/rain/2-deck-rain.jpg), [`2-low-sun.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/rain/2-low-sun.jpg).
- **The rain on deck:** nearly three times as many drops, most of them across the deck. Few catch the light well, most hardly do, and no two are as long or thick. So they no longer look like scratches.
- **Why the deck stayed matte grey:** three things at once. The wet color was about six times too dark, so only the reflection was left to see. One puddle covered nearly the whole deck. And nothing but the plain sky was mirrored in it, which looks like grey paint.
- **Now:** wet wood keeps half its light and more of its color, no two boards shine alike, puddles fill shallow hollows from the seams, and stone, sailcloth, rope and earth each get wet in their own way (`surface/surface.wesl`). Wet floors also mirror what stands on them: the new pass `cinema/gleam.*` looks for it in the picture.
- **Rain wets by itself**, a drizzle too: `how_wet` in `surface/mod.rs`. So the overcast light of the looks, which has always asked for a drizzle of 0.35, now has a wet deck. `wetness:` still sets the least. The deck gets wet within 15 s and dries within four minutes (`HowWet` in `surface/wet.rs`).
- **Also fixed from step 1:** in rain, a hard-edged piece of sea was missing at the shore. Rain now reads the depth of the finished picture, because the early one leaves out shallow water.
- **Cost:** the surface shader costs the same when dry, and a little more noise when wet. `gleam` is one full-screen pass that only runs while something is wet. It stops at once on dry pixels and reads the depth about 30 times on wet ones. I expect at most 1 ms at 2560×1440 on an M1 Pro. **Not measured.**
- **Off switch:** `wet_mirror: false` in a quality step. Left out, only `medium` has it.
- **Hooks elsewhere:** `character/` (one number, `wet`, for clothes, hair and skin), `cinema/mod.rs`, `cinema/file.rs`, and `draw` in `cinema/haze.rs` is visible to `gleam`, which must come before it.
- **Left:** the mirror only knows what the picture shows, so things beyond its edge are missing in it. Clothes get wet all over at once, also under a roof. Straight down in overcast light, a puddle shows a highlight of the light that stands for the clouds.
- **Tried without success:** shifting the steps of each pixel, which turned the edges of reflections into dots, and longer steps, which jumped over the bulwark.

**Step 3, where drops land: done.** Pictures: [`3-rings.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/rain/3-rings.jpg), [`3-beach.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/rain/3-beach.jpg), [`3-man.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/rain/3-man.jpg).
- **For Splash, "this place is wet":** write the message `eng_bevy::surface::MakeWet { on, at, radius, amount }`. `on` is the entity that gets wet, `at` where the water lands now in Bevy's world, `radius` in metres, `amount` from 0 to 1 (0.3 damp, 1 with puddles). Write one for every splash, there is nothing to clean up. How it behaves is in [`surface/README.md`](../../crates/eng-bevy/src/surface/README.md).
- **Splashes** (`cinema/rain.*`): a small crown with droplets, within 14 m of the eye, on decks, roofs, sea and beach, up to 4,800 at a time. Farther away there are white spots.
- **Rings** (`drops.*`) on the sea and in puddles. Too far away to be seen one by one, they only make the water rougher.
- **Cost:** rings are four random numbers and some waves in each pixel of water or upward surface within about 20 m. I expect up to 1 ms at 2560×1440 on an M1 Pro when water fills the picture. A wet place costs each pixel one distance. **Not measured.**
- **Off switch:** `rain: Few` has no rings and a third of the splashes, `rain: Off` has neither.
- **Hooks elsewhere:** `water/water.wesl` (five lines, "fallen") and `water/mod.rs`.
- **Left:** rings also show on water inside the boathouse. What the wet deck mirrors besides the sky isn't rippled. Water beside a ship gets splashes even where her side leans out over it. A splash and a ring don't start in the same spot.
- **Tried without success:** rings as fine as real ones. From a man's height they were thinner than a pixel, so they are now larger and steeper than in nature.

**After the review of steps 2 and 3:** the mirror looks three ways at once and ends softly, puddles cover about a tenth of a level floor, near drops are thinner and fainter, and splashes are dimmer and no two alike. The material's binding 103 holds rain, time and all wet places (layout in `surface.wesl`); 101 and 102 stay free for Speed. New tests: `reflections_in_a_film_end_softly`, `drops_ring_and_burst_on_a_wet_floor`. Hooks since the merge: haze in Shore's `water/wet.*`, `shore::parts` in `water/mod.rs`, and a rock in `scenarios/fake.scenario.ron`, because `cargo xtask shaders` failed on the lead's branch: no scene used `water/wet.wesl`. Ground anywhere puts the whole sea on the coarser mesh, so `Studio` in `water/tests.rs` leaves the rock out (the same change as on `night/splash`): two tests in `tests/wind.rs` measure the exact grid of the open sea.

**Step 4, drips and soaked sails.** Pictures: [`4-sail-before-after.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/rain/4-sail-before-after.jpg) (a drizzle, `--rain 0.2`), [`4-drips.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/rain/4-drips.jpg) (the drips are the upright streaks).
- **Drips** (`cinema/drips.rs`, `drip` in `cinema/rain.wesl`) hang and fall from the undersides of yards, ropes and rails and from the feet of sails, wherever rain gets to and there is a fall below. One place in twelve pours. They let go of the ship's movement, go with the wind, and go on after the rain until things are dry.
- **Sails** soak from the head down in 90 s, in some lines faster than in others, and dry the same way (`Sails` in `surface/wet.rs`). A sail that the cooker cut into several meshes still counts as one. A drizzle never reaches the foot. `surface/sails.rs` works out how far down its sail each corner is and keeps it in the vertex color, so no model needs to be cooked again.
- **Cost:** at most 5,000 drips for each of the four nearest objects, each a small streak that is thrown away when dry, far or sheltered. Sails cost one more noise. I expect 0.2 ms at 2560×1440 on an M1 Pro. **Not measured.** Finding the places happens once for each object, together with its roof, and is **not timed**.
- **Off switch:** `rain:` again. `Few` has a third of the drips.
- **Left:** places are found in the model as it stands, so sails that move in the shader or are set anew drip from where they were. Rain does not feed Splash's `Wash` yet: that is only on `night/splash`, and best joined there or once both are merged. In `aboard.rs`, `follow` can add standing water to `runs` of the squares on the low side (`downhill`), as much as `Rain` says.

**Step 5, softer puddles and curtains of rain.** Pictures, both the same camera before and after: [`5-puddles.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/rain/5-puddles.jpg), [`5-curtains.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/rain/5-curtains.jpg).
- **Puddles** are round pools, longer along the boards, and get deeper over about a hand's width. Reflections grow with that depth, are blurred, and fade with the distance to what they mirror, so a red bulwark no longer looks like spilled blood.
- **Curtains** of heavy showers a kilometre off: taken out again in step 6.
- **Cost:** in puddles the mirror now looks along three ways with 28 steps instead of one, up to 84 reads of the depth, on about a tenth of a level floor. **Not measured.**
- **Off switch:** as before, `wet_mirror: false`.
- **Left:** puddles don't know the deck's camber, only that a place is level. The blur of a reflection is always the same, it doesn't follow single rings.

**Step 6, far rain is an even, pale veil.** `@saaf1`: "Rain hangs in the sky like dark curtains." Pictures, before on the left: [`6-calm.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/rain/6-calm.jpg) (rain 1, then drizzle), [`6-elsewhere.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/rain/6-elsewhere.jpg) (storm, shore, low sun, deck).
- **Gone:** the curtains, the long streaks in the veils, and the shade that made far rain darker than the sky.
- **Now** far rain has exactly the light of the blurred sky behind it, hides more with every metre, and is at most 30% thicker or thinner over a few hundred metres (`UNEVEN` and `SHOWERS` in `cinema/rain.rs`).
- **Cheaper far rain:** its light and thickness are worked out in a picture of 144 lines. A full-size pixel reads that once and works out how much of it is before its depth. Before, each pixel also looked up the sky, the glow of the sun and three matrices.
- **Cheaper drops:** four corners each instead of six, those beside the picture stop before they look for a roof or the sky, and a pixel of a streak reads no depths where it is too faint to see. Tried and taken back: four depths instead of nine made drops flicker beside ropes.
- **In a commit of its own, so it can be measured alone:** the join hands the veil three depths (own, nearest, farthest) instead of a copy of nine. Only pixels at an edge read the others again.
- **Test:** `far_rain_is_as_bright_as_the_sky_and_hides_more_with_distance` fails with the old curtains.
- **Hook in Join's file:** `cinema/join.rs` loads `rain.wesl` itself. It was loaded in dry scenes too since the grey moved into the join, and `cargo xtask shaders` failed for it.
- **Not measured on a Mac.** The tests of the grey and the drops that job 26 ran show what it saves. `rain: Few` is evenly thick, `Off` draws nothing.
- **Still bad:** hard rain hides the clouds, so the sky above it is plain. The pictures were taken before the merge with the newer calm sea, which no longer has the bright band below the horizon.

**NIGHT, first round.** `@saaf1`: "the night version of this looked terrible". What makes a night at sea believable:
1. The moon is the only strong light: its path glitters on the water, clouds near it have silver edges, and everything away from it is nearly black and slightly blue-grey.
2. Dark, but shapes stay readable: hull, sails and horizon stand out against each other, and moonlit planks are cold and pale, not brown as by day.
3. Lanterns are small, warm and close: they light the wood and the sail beside them and draw long broken gold paths on the water. A day sky made dark has none of this.

Pictures: [`ship.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/moon/ship.jpg), [`deck.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/moon/deck.jpg), [`sea.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/moon/sea.jpg). Above: overcast, the darkest light until now. Below: night, the same moment and camera.
- **`Light::Night`** can be picked like noon: `--light night`, key L, `light: Night` in scenes, two new stops in the tour. Moon 19 degrees high, where the sunset's sun is, so its path lies behind the ship.
- **The sky is computed, not a scan** (`tools/sky-cooker/src/night.rs`): moon with a halo, clouds with silver edges, 2,600 faint stars. Nobody else's picture is in it. 4.1 MB, as heavy as the others. Moon 1 lux, about four times a real full moon, and the sky 0.06 lux, set by eye so that the deck stays readable.
- **`lamps` in a scenario:** see the [README](../../crates/eng-bevy/README.md#lamps). They burn only at night unless told otherwise, so no day changes. `live_sunset` has two, at the stern and at the foremast, because the ship's model has none. New camera `astern`.
- **Noon, sunset, morning and overcast did not change:** open sea and deck in each, eight pairs before and after at 640x360 without smoothing over time, not one pixel differs. Taken before the last change, which only makes water load a shader file itself.
- **Cost, counted, not measured on a Mac:** without lamps nothing. A lamp without shadows is one light and seven small things, and the sea works out one more highlight per pixel within its reach. **The foremast's shadows are dear:** at 30 s from the deck 1.77 million triangles and 375 draws more (320,000 to 2.09 million in shadow maps), from astern 0.67 million and 200 draws. A shorter reach saved nothing.
- **Off:** `shadows: true` away from the lamp, quality `low` or `--off shadows` for its shadows, no `lamps` for all of it.
- **Flicker:** two films of 2 seconds, 30 pictures a second, 480x270, from the deck and from astern. Stars, lamps, planks and sails hold still. Only the glitter and thin ropes change from picture to picture, by 4.2 of 255 on the water, less than at sunset (5.1). Longer films were not made.
- **Hooks elsewhere:** `water.wesl` (one import, one line after the sea's lighting, not in Look's lines), `scene.rs` (only lamps *with* shadows keep unseen people drawn), `character/mod.rs` (`load_lamps`, so that water can read lamps without people). `cinema/file.rs` allows an exposure down to -4, was 0, because a night is darker than that range reached.
- **Left:** the moon's path is pure white nearby and has a gap in the calm sea. The stern's planks look like slats under the lamp beside them. Lanterns don't flicker or swing, hang on nothing, and are not mirrored as things in the water. The other scenes have no lamps yet.

**NIGHT, second round: a darker sky, a brighter moon, cheaper lantern shadows.** Pictures: [`night.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-28-night/night.jpg) (from the top: before, after, target).
- **Sky:** slate grey and darker overhead, a little lighter at the horizon, with a softer halo round the moon (`tools/sky-cooker/src/night.rs`, 0.036 lux instead of 0.06).
- **Look:** more contrast, and dim parts lose a third of their color, as eyes do at night: `dim_saturation` in a look's grade, 1 (off) unless given. Only the Night light of our looks has it.
- **Lanterns:** `hangs` puts a lamp on a rope and an arm, upright while the ship heels. Their paths on the water are longer and more broken, and rain near one is lit by it (the two nearest). The lantern at the stern now hangs clear of the planks.
- **Shadow cost, counted:** the foremast's lantern now draws 92,000 triangles a picture from the deck, before it was 1.77 million. It draws only the coarsest detail, and no parts over 5,000 triangles or shared by every detail level (`lamplit` in `models.rs`). So ironwork and the inside of the hull cast no shadows by lamplight.
- **Hooks elsewhere:** `models.rs`, `cinema/file.rs`, `cinema/mod.rs`, `Lamp` in `eng-sim`.
- **Daylight is unchanged as far as can be told:** live_sunset at sunset (deck), noon (astern) and overcast (man), against 9c9f86ec with its own files. At sunset 911 of 129,600 pixels differ, by at most 19 of 255. Two pictures of the *old* version differ as much from each other (927 pixels, at most 20). At noon it is 72 pixels, by 1. Overcast: about 4,000 to 4,700 pixels, at most 73, and three pictures of the old version differ from each other by 3,600 to 4,700, at most 73.
- **Checks:** `cargo xtask check`, clippy, tests of `eng-sim` and `sky-cooker`, and the 228 of `eng-bevy` outside `water::tests` pass. The slow `water::tests` were **not run** on this version. `cargo xtask shaders` fails because `fake.scenario.ron` never uses `aboard_surface.wesl`. It fails the same way at 9c9f86ec.
- **Still bad:** hard white specks on the sea toward the moon (Look has them). The foremast's lantern lights less of the deck, and less golden, than in the target and before this round. Lanterns don't swing.

### Look
**Step 1, fog.** Pictures: [`fog.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/look/fog.jpg), [`thick-fog.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/look/thick-fog.jpg), [`storm.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/look/storm.jpg). They were taken just before the last change, so they still show a faint line at the horizon that should be gone now.
- Haze grows with the distance cubed. The one setting is still `visibility_km`. A look with a small number, like the game's own, gets clear air around the ship without being changed. New and optional: `haze_glow`, the sun's color in the haze.
- The hard edge near shore came from the depth it read: that one leaves out shallow water. It now reads the finished depth.
- The black bands were the wet film, drawn after the haze. Film and spray now work out the same haze: a few lines in `film.rs`, `film.wesl`, `water/mod.rs` and the ends of the spray shader in `water.wesl` (Splash's files).
- Our looks have smaller `visibility_km`, since the same number now means clearer air nearby, and half the `glare`, which greyed the blacks.
- `smoothing_forgets_restless_water_sooner` settled the picture *before* it turned the camera, which starts smoothing afresh, so it measured 6 frames after a cut. It now settles after that, on a board that isn't grey, and its limits are stricter: still parts under 0.005 (was 0.05), water over 0.02. Without the rule for water it still fails.
- Cost: a few multiplications per pixel in a pass that was there already. Not measured on a Mac.
- Tried without success: distance squared (greys the ship or leaves the distance too clear), a second, low layer of haze (not needed), taking the haze's color closer to the horizon (gets the sea's dark blue).

**Step 2, the sea.** Pictures: [`sea.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/look/sea.jpg) (before, after, target), [`sea-storm.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/look/sea-storm.jpg), [`sea-near.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/look/sea-near.jpg) (the side, and toward the sun).
- Dark slate troughs: Bevy's mirror curve for rough surfaces is nearly level at the low angles a sea is seen from, so every side of a wave looked alike. The sea now has the curve of water (`water_mirrors`). Hollows between ripples see less sky, and the water itself is a little darker.
- Crisp ripples: they run across the wind in long crests instead of all ways, the two shortest layers are steeper, and less of them is blurred away before smoothing. The glitter toward the sun comes from the same ripples, no extra light.
- Foam: thick strands are white, thin ones let water through, with a veil of fine bubbles around them. The hull has a dark line at the water. Beside her the foam now lies in patches with dark water between, no longer as an even speckle.
- The mirrored ship reaches further down the waves. Her mirror picture shows twice the height for that, squeezed into the same number of pixels.
- A thin straight line in the water behind the stern is gone: the waves of the wake jumped where two pieces of the ship's path meet.
- Outside this job's files: two lines in `surface/surface.wesl` (Rain's directory) make sailcloth darker and its seams clearer.
- Cost: some arithmetic per water pixel. No new textures or lookups. Not measured on a Mac.
- The two scenarios are rebuilt: the ship now stands off the shore as in the owner's picture, with the sun where they saw it (`assets/looks/golden-left.look.ron`, which is `golden-behind` with the sky turned). Step 1's pictures show the older view.
- The pictures of this step are taken without smoothing over time, before and after alike, because it takes minutes per picture here.
- Left: far water is darker than the target's, which has more white caps and haze; the hull's plank seams are too faint; no gusts on the water.
- Tried without success: a mirror picture with twice the pixels (a test holds its size, rightly), hollows from all four ripple layers (moss), foam strands twice as large (leopard spots, flat from nearby), ripples that run all ways alike (fur).

**Step 3, dark corners, seams, worn sails and warm haze.** Pictures: [`corners.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/look/corners.jpg) (before, after, target), [`corners-side.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/look/corners-side.jpg), [`corners-storm.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/look/corners-storm.jpg), [`sails.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/look/sails.jpg) (only the cloth differs). All without smoothing over time.
- Corners: shade between things only took away light from the sky, so in low sun the deck and the inside of the rail glowed. It now takes away 70% of its square from sunlight too (`CORNERS_IN_SUN`).
- Plank seams stay visible from further away. Once a gap is thinner than a pixel, the plank edges beside it darken instead.
- Sails: streaks washed down by rain, folds and uneven threads now darken the cloth itself, not only the light that comes through it.
- Haze: two new, optional numbers in a look. `haze_tint` is multiplied with its color, `haze_band` says how many degrees of the low sky it covers. Looks without them are unchanged. The evening of all `golden` looks uses them, also in `golden.look.ron`.
- Outside this job's files: all of the shading above is in `surface/surface.wesl` (Rain's directory). It changes every wooden or solid thing drawn with that material, on land too.
- Cost: some multiplications per pixel. The corner shade and the noise were computed already. Quality levels without that corner shade lose the first effect. Not measured on a Mac.
- Left: the hills are still greener than the target's, which comes from the grass picture of the test shore. The lower hull is an even olive where the target has weathered, warm wood. Far water is still too dark.
- Tried without success: `warmth` in the grade (turns the whole picture pink).

**Step 4, far sea, dry hills and drifting mist.** Pictures: [`far.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/look/far.jpg) (before, after, target), [`far-storm.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/look/far-storm.jpg), [`far-ship.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/look/far-ship.jpg) (a ship 300 m away, in the mist). All without smoothing over time.
- Far sea: paler, with the shape of the swell kept, and with more and crisper white caps. `FAR_LIGHT` and `CAPS` in `water.wesl` are chosen by eye to match the target, not measured from nature.
- Hills: scanned grass is lawn green, so most of it is now dried, in broad patches of straw and olive.
- Air: evening and overcast in the `golden` looks see 2 km far, so a ship 1 km away keeps about 70% of her contrast. The thick 0.6 km evening is a look of its own, `misty-sunset.look.ron`. It isn't in any package yet (`xtask/src/visual/package.rs` lists only `golden`).
- `mist` in a look, from 0 to 1, hangs patches of haze over far land from some metres up. They drift at 3 m/s and stay in place when the render origin moves (`mist_stays_in_place_when_the_origin_moves`: 66% of the light changed without that, under 2% now).
- Also new: `clear_m` has to be less than the visibility. Where there is no light from the sky, spray and wet film get no haze instead of black haze. Cameras that get haze later can read the depth too.
- Cost: on Lavapipe at 1024 × 1024, with mist over the whole picture, 4 to 20 ms on top of 175 ms, so up to a tenth. Not measured on a Mac.
- Off switch: `mist: 0` costs nothing, the lowest quality has none, and the speed test uses no look, so it has none either.
- Outside this job's files: the dry hills are in `surface/surface.wesl` (Rain's directory), for ground with `untile`. Their colors are fixed in the shader and belong in the surface's own file one day.
- Left: close to the ship, storm foam has more contrast than the target's.
- Tried without success: only tinting the grass, which left it green.

**Step 5, weathered hull.** Picture: [`hull.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/look/hull.jpg) (before, after, target), without smoothing over time.
- Dark wood that stands upright has lost its tar in long patches, some planks before others, down to warm brown wood. In between the tar is darker, and dull: smooth tar mirrored the low sun in one even olive.
- Old grey wood is a little warmer, on decks and rails too.
- Outside this job's files: all of it is in `surface/surface.wesl` (Rain's directory). It changes every dark wooden wall drawn with that material, on land too.
- Cost: one more noise per pixel, only on dark wood. Not measured on a Mac. No switch of its own; surfaces with no `grain` don't pay for it.
- Tried without success: stripping light planks too, which bleached the upper side and the red bulwark. Only darkening the tar, which changed nothing, since what one saw was the sun in it.

**Step 6a, storm foam.** Picture: [`foam.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/look/foam.jpg), without smoothing over time.
- Patches thin out into lace instead of ending at an outline, strands have softer edges, and thin foam lets more water through.
- The foam pattern's larger copy is drawn out four times along the wind (`foam_grid` in `water/mod.rs`), so foam tears into streaks. Without a wind it lies as before.
- As much foam in all as before at 18 to 20 m/s. In a breeze up to a tenth less (worked out, not counted in pictures).
- Cost: none expected. It reads the same pictures as often as before. Not measured on a Mac.
- Left: foam far off to the right still lies in pale, flat stripes.

**Step 6b, damp planks.** Picture: [`hull-damp.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/look/hull-damp.jpg). It was taken with the band at 0.5; it is 0.65 now, a little darker.
- Splash's film already knows how high the water has reached lately. Above that edge it now darkens the planks for another metre, less and less.
- Outside this job's files: two lines in `water/film.wesl` (`damp`).
- Cost: one `smoothstep` per pixel of film. It goes away with the film.

**Step 6c, clouds low over the horizon.** Picture: [`clouds.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/look/clouds.jpg) (before, after, target), without smoothing over time.
- `low_clouds` in a look, from 0 to 1, paints rows of small clouds with flat feet that get closer toward the horizon, lit from the sun's side. The evening of all `golden` looks has them, with a narrower `haze_band` of 3 degrees so that they show.
- They are part of the haze's pass, so the sea doesn't mirror them, and they stand still.
- Cost: on Lavapipe at 1024 × 1024, looking at them, about 10 ms on top of 245 ms, which is within what the runs differ by. Not measured on a Mac.
- Off switch: `low_clouds: 0` costs nothing, and the lowest quality has none.
- A second try made them rounder, with softer edges and more golden light. The picture shows that one.
- Left: their warm colors are chosen for the evening; at noon they look dirty.

**Step 6d, darker storm water, fewer caps far off.** Pictures: [`dark-sea.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/look/dark-sea.jpg) (before, after, target) and [`glitter.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/look/glitter.jpg) (towards the sun), without smoothing over time.
- The brown, mossy speckles near the ship were the sun: Bevy's curve for rough surfaces has long tails, so a low sun shone faintly where it can't be mirrored. Slopes of water follow a bell curve. `glint_shape` in `water.wesl` corrects the sun by that. Its bright path stays.
- Caps far away have a narrow edge, because no lace fills a wide one there, and in a gale only the higher crests turn white (`FAR_CAPS`). Smaller winds keep their number.
- The veil of fine bubbles around foam is thinner.
- Cost: one `exp` and about 20 multiplications per pixel of water in a wind, no new texture reads. Not timed here, not measured on a Mac. No switch of its own: it only corrects light that is worked out anyway, and a sea without wind skips it.
- Left: the caps nearest to the ship are still larger and whiter in the storm than the target's, which shows a smaller wind.

**Step 6e, foam with holes from further away, paler middle distance, dimmer mirror of the ship.** Picture: [`far-sea.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/look/far-sea.jpg) (before, after, target), without smoothing over time.
- Holes in the foam that would be smaller than a pixel blurred to gray. There the pattern is now read at twice the size (`WIDE_LACE_TILE`).
- Water some 40 to 150 m away was darker than the target's (56/73/79 now, 50/66/71 before, 76/90/96 in the target). It mirrors more sky (`FAR_LIGHT`), starting nearer. The water beside the ship is unchanged. This is chosen by eye, not physics. At 2.1 instead of 1.8 an overcast sea looked milky.
- The ship's mirror follows the ripples fully instead of a flattened surface, so lit sails leave torn, dimmer streaks and no ochre smear.
- Cost: one more texture read, only where foam lies in the narrow band between the two sizes, and one `normalize` less. Not timed here, not measured on a Mac. No switch of its own.
- Storm caps stay as they are: 20 m/s of wind really makes that much foam, and the target shows about half that wind.
- Left: at noon the sun's glitter is a dull, sandy patch instead of white sparks. Bevy's own curve does the same, so it is older than this night. The middle distance is still a bit darker than the target's.
- Storm pictures with the ship crash the software graphics driver at medium quality, from the second picture on. The cause is in the light of `aboard_film.wesl` (Splash). These pictures were taken with that film switched off.

**Step 6f, golden mist on the hills.** Picture: [`golden-mist.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/look/golden-mist.jpg) (before, after, target, and the storm).
- Only numbers in `golden-left` and `still-golden-left`: `visibility_km` 1.4, `mist` 1, `haze_glow` 0.8. Hills and horizon sink into warm air, the ship and the water beside her stay clear. No cost.
- The other `golden` looks are unchanged: they belong to other reference pictures, and I haven't looked at them with these numbers.
- Left: the target's far headland and its rocky slopes are shapes that our shore doesn't have.

**The five weathers, where we stand.** No change to the sea. Pictures of everything joined (acef9725), one sheet per weather with Gemini's beside ours: [`five-calm.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/look/five-calm.jpg), [`five-breeze.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/look/five-breeze.jpg), [`five-strong.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/look/five-strong.jpg), [`five-storm.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/look/five-storm.jpg), [`five-shore.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/look/five-shore.jpg). A closer look by light, from this branch alone: [`weathers-out.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/look/weathers-out.jpg) (eye 4 m above the water, beside Gemini's `d/`), [`weathers-down.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/look/weathers-down.jpg) (the same place, looking down), [`weathers-deck.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/look/weathers-deck.jpg) (from the deck, and along the shore).
- New: `scenarios/seas_calm`, `seas_breeze`, `seas_strong` and `seas_storm`, the same ship and cameras in four winds. The shore is `target.scenario.ron` with `--view=54,2.5,52,46,1.1,32,50`, `51.5,4.5,50.5,49.6,0,46.8,50` and `52.59,2.5,55.09,77.59,2.7,42.38,50`. All at 30 s, 640x360, look `golden-left`, `--wet 0.2`.
- Fine detail under the overcast sky (spread of brightness after taking away a 2 pixel blur), Gemini's and ours, looking out: calm 4.7 and 3.6, breeze 12.3 and 5.5, strong 17.1 and 13.1, storm 19.8 and 14.3. Looking down: 7.2 and 2.7, 14.8 and 6.9, 18.1 and 8.3, 22.6 and 15.5.
- What is worst, largest first: small waves are soft smudges instead of sharp faces, in every wind; a storm looks hardly higher than a strong wind; foam lies in even white patches without holes, threads and grey; the calm sea is choppy where it should be smooth with a soft mirror, and has a pale and a dark bar at the horizon; the low sun's glitter is a sheet far away; rain hangs in the sky as dark curtains.
- Seen joined for the first time: from outside, the ship with her spray and wake in a low sun is the best of it, and the beach is close. Under an overcast sky near water shows soft grey blobs, worst in a strong wind. In the calm there are still white specks on the water away from the ship.
- Looking down our water is half as bright as Gemini's (median 57 and 116 in a breeze).

**Step 7, small sharp waves.** Pictures: [`small-waves-out.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/look/small-waves-out.jpg) and [`small-waves-down.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/look/small-waves-down.jpg) (four winds: before, after, Gemini's), [`small-waves-ship.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/look/small-waves-ship.jpg).
- **Cause of the grey blobs:** not the averaging and not the smoothing over time, but `HOLLOW`: it darkened round patches of about 1 m where the water bunches up least. It is gone.
- Now the side of each small wave that faces the eye is darker, and the other paler (`FACES`). That draws waves as long, narrow, sharp lines, up to where a pixel is larger than they are. It grows with the wind up to 10 m/s (`rough_share`), so a calm stays soft.
- New ripples of 2 to 9 cm near the eye (`finest`): the smallest pattern once more, five times smaller and turned. Only where a pixel covers less than 3 cm.
- Water under an overcast sky is slate instead of green (`SLATE`, and what comes up from the deep). In sun it is hardly different.
- Fine detail (spread of brightness after taking away a 2 pixel blur, 640x360, the lower part of the picture), before, after, Gemini's. Looking out: calm 2.3, 2.5, 4.6. Breeze 6.5, 12.2, 12.3. Strong 14.7, 20.6, 17.2. Storm 17.5, 23.4, 20.1. Looking down: calm 0.6, 0.7, 3.3. Breeze 5.8, 8.7, 13.6. Strong 5.0, 7.3, 21.9. Storm 11.6, 12.9, 24.6.
- Joined with Swell's calm, storm and foam. The "before" of both sheets is their water, seen in the same scenes at the same moment, where `HOLLOW` was already rounded off. Swell's `HIDES` now keeps the bars off a calm horizon, so `rough_share` only scales `FACES`. The finest ripples lie still in a lull too.
- Motion: clips of 1.5 s at 30 pictures a second with the ship sailing, drawn at 44% with smoothing on. The new waves stay sharp and move with the water. Their jumps from picture to picture are as large compared with their detail as before (1.60 and 1.61 in the middle of the picture), so they flicker no more than the old ones.
- Cost: one more texture read per pixel near the eye. Not measured on a Mac. **Off:** at `Quality::Low`, and "water without the finest ripples near the eye" in the measured parts (`SeaPiece::Finest`). `FACES` is one multiplication and replaces `HOLLOW`.
- Hooks outside my files: `water/mod.rs` (quality, `SeaPiece::Finest`; the pieces' bits no longer fit 16, so `without` has 32), one line in `bench/extra/parts.rs`.
- **Tried without success:** letting a pixel reach at most 3 times as far along the view as it is wide. It hardly sharpened anything, and made comb-like rows on far wave sides.
- Left: looking down in a strong wind foam's threads are missing, and Gemini's water is twice as bright. In a calm there are no smooth streaks and patches of wind yet. Near the eye, looking straight down, ripples look a little like stone.

**Step 8, the sun in single points.** Pictures: [`glitter-points.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/look/glitter-points.jpg) (deck and open sea in three winds, before and after), [`glitter-moving.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/look/glitter-moving.jpg) (out of a clip, smoothed).
- **Points:** ripples smaller than a pixel only blurred the sun, so its path was one bright sheet. Now 85% of what they tilt (`GLINTS`) leans one way in one pixel and another way in the next, so each pixel either catches the sun or stays dark (`small_leans`). It is the pattern of the short ripples, drawn about two pixels large at any distance. The average brightness is the same.
- **The path reaches the horizon.** It ended about 80 m away. There ripples hide those of their sides that lean away, so the surface shown leans to the eye by more than a low sun stands high, and Bevy gives it no sun at all. The glitter now uses the slope without that lean, and `far_glitter` adds what Bevy leaves out, with the shadows of ships.
- Noon and the side away from the sun hardly change. Near water loses its few bright specks at noon.
- Motion, strong wind, 1.6 s with the ship sailing, 44% of the pixels, smoothed. Jumps from picture to picture compared with detail, before and after: at the horizon 0.65 and 0.77, below it 1.19 and 1.29, in the middle 1.76 and 1.67, near 2.56 and 2.33. So far points twinkle a little, and near ones flicker less.
- Cost: three texture reads for each pixel in the sun's path, none elsewhere, and one more look at the shadow where Bevy gives no sun. Not measured on a Mac. **Off:** at `Quality::Low`, and "water without the sun in single points" in the measured parts (`SeaPiece::Glints`).
- Hooks outside my files: `water/mod.rs` (`SeaPiece::Glints`), one line in `bench/extra/parts.rs`.
- To make such pictures: `cargo xtask snap` with a studio on `scenarios/seas_<calm|breeze|strong|storm>.scenario.ron` and `assets/looks/golden-left.look.ron`, `--camera <out|down|deck|ship> --light <overcast|noon|sunset> --at 30 --size 1280x720 --rain 0 --wet 0.2`.
- Left: `FAR_GLITTER` was chosen by eye to go on from Bevy's light, not worked out.

**Step 9, clean low clouds.** Picture: [`clouds-clean.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/look/clouds-clean.jpg) (breeze under an overcast sky with `golden`, and the target scene at sunset; left before, right after).
- Under a closed grey sky the low clouds had yellow heads and purple bellies, like stickers: their colors were fixed numbers made for the evening. Now only sunlight in the air (`glow`) gives warm heads. Without it they are grey rags, a little darker than the sky behind.
- In the evening the bellies were the warm horizon times a dark blue, so pink-brown. Now they take only its brightness and are cool. The lit heads are as before, a little less yellow.
- `low_clouds()` in `haze.wesl` only: no change to the tone, the exposure or the sky. Test: `low_clouds_are_only_warm_when_the_sun_is_out`. The clouds were 1.34 times as warm as the overcast sky, now 0.99.
- Cost: none, no new lookups. **Off:** as before, `low_clouds: 0` in a look, or `Quality::Low`.
- Tried without success: weaker heads (1.95, 1.72, 1.45) made the evening's clouds pale.

**Step 10, dry overcast in light winds.** Picture: [`dry-breeze.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/look/dry-breeze.jpg) (deck of `breeze`, left with the drizzle, right without).
- `flat_calm`, `breeze` and `breeze_from_above` now use the new `golden-dry.look.ron`: `golden.look.ron` without its `drizzle: 0.35`. The sky gets its shape back, and the deck and sails their colors. All else, such as the slight damp, is the same.
- Storm, battles and `m2_overcast` keep the rain, and so do all other looks. Why a second file: rain belongs to a look, not to a scene, and eleven storm scenes share `golden`.
- **These scenes are for measuring**, so their times no longer compare with older ones: the rain was about 1.5 ms on the Mac by the lead's numbers. For the old scene: `--look assets/looks/golden.look.ron`.
- `cargo xtask snap --rain 0` replaces a look's rain, so the sheets of the four seas were dry all along.

**Step 11, no hard dots in the light's path.** Picture: [`path-no-dots.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/look/path-no-dots.jpg) (`seas_storm`, deck, 30 s, moon and sunset; the last pair is out of a film at 640 pixels of width, stretched).
- Cause: step 8 let 85% of the unseen ripples lean alike in every pixel, also where a pixel holds many square metres of sea, so one pixel was up to seven times as bright as the average. In a storm the path is wide, and its thin edge became dots over the whole sea. They were as hard at 1920x1080.
- Now that share falls with the water a pixel holds: 85% for a speck, about half at 15 cm, 12% far away (`GLINTS_FAR`, `HOLDS_MANY`). The rest widens the path. It also falls to nothing away from the middle of the path (`GLINTS_END`, 8 before, now 3). The average brightness is the same. It works for light 0, sun or moon.
- Motion, moon, 3 s at 44% of 960x540, smoothed, jumps from picture to picture before and after: at the horizon 13.8 and 8.8, below it 15.4 and 11.4, in the middle 13.5 and 12.9, near 12.3 and 13.0.
- Cost: no new lookups, and fewer pixels make the three of step 8. **Off:** as in step 8.
- Left: at so few pixels a film still has some grain near the ship. The far path in a strong wind is closer to a solid sheet again than after step 8, but still has grain. Not looked at: calm and breeze by moonlight (Rain checks all four seas).
- **Not started:** calm from above is blurry, breeze's glints from above look like scratches, green light through crests at sunset, crests that shade the trough behind them.

**A rock in the test scene hid the open sea from two tests.** `far_water_and_waterlines_are_right_in_a_wind` and `water_beside_a_hull_is_exact_in_a_wind` failed (0.17 and 0.29 m off, 0.05 allowed) since `c82d80a4` put a rock into `fake.scenario.ron`. With any ground, a wind's sea is drawn on its coarser mesh, a gap that [`REQ-gate-5-water.md`](../requests/REQ-gate-5-water.md) knows. The two tests now leave the ground out, as before the rock, with the same limits, and are 0.01 m off. The gap itself is still there: in a scene with a shore, the sea at a hull can be 0.29 m off the simulation's.

### Swell
**A, the calm: done.** Picture: [`calm.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/swell/calm.jpg) (before and after, 960x540, 30 s, `golden-left` without its drizzle, `--wet 0.2`).
- **Cause of the bars:** not the mesh. With `--sea-rays` they were the same. Far away, `surface` in `water.wesl` darkens troughs and lights crests, and it measured crests against the sea's own steepness. So the calm's swell, which tilts by one degree, was shaded like a storm's waves, from 0.4 to 2.8 times the sky. Below a steepness of 0.25 (`HIDES`) the effect now shrinks with the waves. A breeze has 0.27. The extra light of far water (`FAR_LIGHT`) shrinks in the same way.
- **Glassy patches:** ripples shorter than 2.2 m, and the roughness nobody sees, only rise where the gust is above 1.4 m/s, and fully from 2.6 (`LULL`). From about 7 m/s up no place is below that. In the calm they make up 84% of the measured slope variance, so its mean is now below Cox and Munk's. The tiles themselves are unchanged, and so are their tests.
- **No whitecaps below 3.5 m/s.** The calm had some, from its swell.
- `seas_calm.sea.ron` has a second swell, 0.45 m at 4 s from another side: at 2 m/s the wind itself raises nothing longer than a few metres.
- **Cost:** no texture reads, no loops. Per pixel two `smoothstep` or `mix` and a few multiplications. Not timed on a real card.
- **Other seas:** breeze and strong wind differ by at most 2 of 255 in any pixel, 0.004 on average.
- **Checked:** 11 tests of `water::ripples`, `water::sea`, the light wind and the foam streaks pass, clippy is clean. The slow water tests have **not** been run.
- **Left:** under the overcast sky the calm has little contrast, and its ruffled patches are soft smudges (the ripples' sharpness belongs to night/look). Gemini's calm has clearer lumps of 5 to 10 m.

**B, the storm: done.** Picture: [`storm.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/swell/storm.jpg) (before and after, drawn like `calm.jpg`, overcast).
- **`seas_storm.sea.ron` now has 330 km of wind instead of 150.** Significant wave heights measured in the simulation, swell included: calm 0.5 m (before its second swell), breeze 1.6, strong 3.5, storm 5.3 before and 7.9 now. The highest wave in the sample is 12.8 m, the highest crest 6.9 m above the mean. 600 km would give 10.9 m, not 8.
- **Nothing in the code keeps large waves down** below about 690 km at 20 m/s, where the wind can raise them no further.
- **Two new cameras in all four `seas_*` scenes:** `low` (3 m above the ship's height, on open water, 30 s) and `beside` (62 m from the ship, 31 s). In both, the new storm's crests stand above the horizon.
- **The ship, `cargo xtask sim --soak` (10 minutes), old storm and new:** worst heel 33.7 and 30.6 degrees, worst error in height 3.4 and 5.8 m, 2.2 ms a step in both, the man stays aboard.
- **Other scenes, only observed:** temporary copies of `storm`, `battle` and `target_storm` with 330 km of wind. The scenes themselves keep their seas, and no physics was changed.

| Scene | Worst heel, as it is | In the high sea | Water over the rail | Water over the deck's edge |
|---|---|---|---|---|
| `storm`, 600 s | 25° | 32° | 4 and 7 times | 31 and 26 times |
| `battle`, 420 s, first ship | 26° | 24° | 5 and 5 times | 25 and 28 times |
| `battle`, second ship | 28° | 23° | 6 and 7 times | 34 and 21 times |
| `target_storm`, its own 60 s | 8° | 12° | never | not measured |
| `target_storm`, run on to 180 s | 20° | **118°, she goes over** | 0 and 9 times | 1 and 9 times |

  Every man (100 in `battle`) and all 40 crates stay on board. In `target_storm` she reaches the shallows at about 85 s in both seas. In the high one waves throw her onto the shore and she lies on her side from 130 s. The same sea without the shore heels her 25° at most. Two things the simulation leaves out: water that comes aboard has no weight, and it doesn't wash men away.
- **Accuracy (gate 5):** the new test `open_water_in_a_high_storm_is_right` uses this sea: at worst 86% of the limit, the same as `storm.sea.ron`. That one and `drawn_height_matches_in_other_winds` pass too.
- **Cost:** no shader change. The picture has slightly fewer triangles than before (`low` 711,000 against 738,000, `out` 674,000 against 695,000), but these scenes were and are over the budget of 650,000. Not timed on a real card.
- **Also run:** clippy on `eng-bevy` and `eng-ocean`, `cargo xtask check` (without `--all`) and `cargo xtask sim` on the four scenes. **Not run:** the other slow water tests. The new test adds a few minutes to them.
- **Left:** single high waves show, but few long rows of them. Foam lies in even white patches, spray hangs as small pale puffs, and dark soft smudges show between the crests.

**Foam of the open sea: done.** `docs/pictures/2026-12-27-night/swell/foam.jpg`, before on the left.
- **Three ages:** thick white foam where a crest breaks now, torn lace behind it, and grey streaks along the wind from 7 m/s on. A crest leaves its foam where it broke and runs on, so how high and how steep the long waves are here tells how long ago one passed. No new texture: the lace and the streak pattern were there already. Beach, breakers, wakes and hulls get the same foam as before.
- **Dark smudges: gone.** Ripples darken the hollows between them, and in strong wind that grew without limit. It is now rounded off. That line (`hollow` in `surface`) is also in shore water.
- **How much is white,** seen from 94 m above at 960 × 540 (before, after; last strength of the streaks not included): breeze 0.58% and 0.62%, strong 2.23% and 2.35%, storm 2.80% and 3.01%. From 20 m above, a much smaller piece of sea, there is 11 to 18% less white than before. The new test `foam_of_three_ages_is_as_white_as_measured` draws a gale of 18 m/s from 60 m above at three moments: 4.3% white with one age, 5.0% with three, and 6.3% and 9.1% grey. It allows a quarter more or less white, and checks that a calm has none.
- **No crawling:** two pictures from above, the camera 2 m further on in the second, differ by 1.1 (strong) and 1.6 (storm) of 255 steps once shifted by those 2 m, unshifted by 12 and 15. Only at one height and only two pictures; no video.
- **Cost per pixel:** a few multiplications. Pixels in a grey streak without white foam now also do the lookup foam always did: 2 or 3 texture reads and two `noise`. That is more of the water in a storm, none in a breeze. Not timed on a real card. `SeaPiece::Ages` turns it off, and `--mac-test l` has a line for it ("water with foam of one age").
- **Run:** the foam tests (beach among them), `water_holds_still_in_a_wind`, the ripple and sea tests, clippy, `cargo xtask check` without `--all`. **Not run:** the other slow water tests. The water's shape is unchanged.
- **Left:** seen from low down the grey streaks hardly show in the strong wind, and in the breeze the torn lace is thin. Seen from high above the streaks lie in rafts 5 to 10 m wide rather than in single long lines.

**Light and shade in thick foam: done.** `docs/pictures/2026-12-27-night/swell/foam-shade.jpg`, before on the left.
- **What:** a cap is white on its lumps and gray-blue in the hollows, its lumps catch the light more, and it closes a little less. No new texture or texture read: the pattern was read already. About ten more multiplications per pixel of white foam at sea, not timed on a real card. Beach, breakers and wakes are as before. `SeaPiece::Ages` turns it off too.
- **White share:** the first try was darker and `foam_of_three_ages_is_as_white_as_measured` failed: 3.1% white where 4.3% is measured. Now 3.8% (5.0% before the shading), so storms are a little less white from far away.
- **Left:** the hollows show near the camera. Flat caps on the horizon and the middle of the largest patch beside the ship are still mostly white.

**Long rows of high waves: a trial, off.** `docs/pictures/2026-12-27-night/swell/rows.jpg`, as it is on the left. Its foam is from just before the last change of the shading, the same on both sides.
- **How:** `rows: 1.0` next to `sharpness` in a sea file, from 0 (as now, and when left out) to 1. It moves only the longest waves, from 0.31 times the main length up and fully from 0.7, towards the narrow peak and the 9° spread of swell. That is more even than waves are measured to be in the wind that raises them. All shorter waves stay exactly the same. No scene uses it.
- **Rows:** heights stay alike over 2 to 2.5 times the distance along a crest: 40 and 80 m in the strong wind, 80 and 204 m in the storm (0 and 1). At 0.5 it is 60 and 132 m.
- **Pictures:** the maps of the heights show the rows plainly. From 20 m up hardly anything of it is seen at one moment, and from low down it is mostly another wave that happens to pass. The films below show them moving.
- **Heights:** the significant height is kept on purpose, or the sharper peak would raise it: 3.5 m strong and 7.9 m storm with and without. Highest wave in the sample 16.2 m without, 15.0 m with rows in the storm, 7.3 and 7.5 m in the strong wind.
- **Ship, worst heel with rows 0, 0.5, 1:** storm (600 s) 30.6, 25.2, 27.5°; the two ships of the battle in this storm (200 s) 24.2 and 22.7, 24.2 and 24.7, 18.6 and 19.0°; strong (300 s) 17.6° at 0 and 12.9° at 1. Time over 20° in the storm: 1.0, 0.9, 1.2%. One seed each, so small differences mean nothing. Nobody and no crate went overboard.
- **Gate 5** in the storm through 2.5° (the kept waves) and 20°: at most 80% of the limit with rows, 86% without. `open_water_in_a_high_storm_is_right` now measures both. Not measured with rows: the strong wind, 0.5, and water beside a hull.
- **Films:** `rows-storm-deck.mp4`, `rows-storm-eight.mp4`, `rows-strong-deck.mp4` and `rows-strong-eight.mp4` in `docs/pictures/2026-12-27-night/swell/`: rows 0, 0.6 and 1.0 side by side at the same moments, 12 s each at 10 pictures a second, 3.5 MB together. `eight` stays in one place 8 m above the water. They were drawn before the sharper small waves and the new spray came in.

**Spray off the crests: done.** `docs/pictures/2026-12-27-night/swell/spray.jpg`, before on the left.
- **What:** the pale puffs are gone. A strong wind now tears thin, ragged sheets off a breaking crest. Each starts on the crest's line, as fast as the wave, and the wind makes it faster and draws it out. It lies low, is gone after 0.8 to 1.4 s, is soft where it meets the water and lights up against the sun. None below 11 m/s of wind, all of it from 13.5.
- **Where the line is:** the shader looks for a breaking place as before, then climbs from there to the top of the long waves (`lip` in `water.wesl`).
- **Way of the wind:** the shader doesn't know it, so spray flies the way the waves run, all together. With a strong swell from another side that is a little off.
- **Cost:** the same number of cards. Pixels shaded for everything see-through, `low` at 640 × 360, mean of the last 14 readings of a 16 s film: storm 1,398 before and 1,429 now, strong 519 and 355. The worst reading in the storm rose from 5,090 to 8,874, of 230,400. Each flying card adds up the waves about twice more, and in less than 11 m/s away from a shore none is worked out at all. Not timed on a real card.
- **Bow and surf:** bow spray keeps its own code. The surf's mist has the new shape too, and three pictures of `c_shore` look the same as before.
- **Left:** in the storm a few sheets still read as separate soft patches rather than one torn veil. Against the sun it is faint. From the deck hardly any shows at the moment pictured, before or now. Seen in still pictures and a few frames of a film only.
- **Also mended:** the water aboard did not draw after two branches were joined, because the foam had got one more field.

### Shore
**Step 1, no wall of water: done.**
- **Cause:** not `run_up` alone, as the ticket guessed. `swash` let a wave be `0.55 · depth + run_up` high, so at the edge, and on all land beyond it, a full wave could stand in no water at all. Now a wave is never higher than its water allows, and what reaches the beach is a separate thin tongue that slows down, stops and drains.
- **Waves break further out when they are high.** The picture used to leave the simulated waves in 4.5 m of water whatever the wind. Now it does so where waves of this height feel the ground, in at most 9 m.
- **Foam slides with the tongue as one.** Each place used to have its own time, which tore the foam into streaks. The water's edge was also a staircase of 1 m steps, which showed as zigzags.
- **Test:** `no_wall_of_water_stands_on_the_beach`, with an unbroken slope of 15%. Water on dry ground, with the old shader and with the new one:

| Wind | Waves | Before | After | Allowed |
|---|---|---|---|---|
| 5 m/s | 0.63 m | 0.24 m | 0.09 m | 0.13 m |
| 10 m/s | 1.24 m | 0.56 m | 0.19 m | 0.25 m |
| 20 m/s | 2.33 m | 0.88 m | 0.31 m | 0.47 m |

- **Cost:** four more reads of the floor for each pixel of water near a shore. Nothing elsewhere.
- **Hook outside my files:** in `water/mod.rs`, water is not blended while a test measures its depth. The soft edge mixed the markers with the ground.
- **Pictures:** `docs/pictures/2026-12-27-night/shore/`, `1-…` before and after at 20 m/s, without smoothing over time.
- **Left:** the wet band on the ground above the water (`film.wesl`) has its own estimate of the run-up, not yet compared with this one.

**Step 2, waves that curl over: done.**
- **How:** within 26 m of the camera, squares with a fine mesh lie over the strip where waves break. There the water is also moved towards the beach: it stands up, throws a clear sheet over, the sheet's edge tears to foam, and it falls into a rolling heap (`breaker.wesl`). Ships still float on the same heights.
- **Test:** `waves_curl_over_near_the_camera_without_holes`. Seen from the beach, water is further away under a curl than above it. In six pictures that is so at 0 pixels at low quality, and at 395 at medium. It also found cracks where the fine mesh met the sea's, so the squares' rim now follows the sea's own triangles.
- **Cost:** at most 90,000 triangles in view, checked by `no_view_shows_more_triangles_than_promised`. Nothing without a beach. **Off:** `Quality::Low`.
- **Hooks outside my files:** `mod.rs` spawns the squares and shows those in view, `grid.rs` makes their mesh. In `water.wesl` the vertex shader, `covered_by_patch` and `sea_surface` know the squares, and the main shader takes the sheet's slope, foam and thickness from `falling`.
- **Tried without success:** foam looked up where the water rests. On the stretched sheet it became a fringed curtain, so it is now looked up along the sheet. Turned normals on the sheet's back: they made bright specks on the lip.
- **Pictures:** `2-…` in the same folder, at 20 m/s from `--view 52,2.2,50,64,0.8,32,55`, without smoothing over time. Above without the breakers (that is low quality), below with them.
- **Left:** a small yellow-green sliver beside the end of the curl (`2-curl.jpg`), cause not found: it is no hole, no mirror picture and no back face. The spray there looks like flat pale blobs (Splash's). Foam near the water's edge is torn into level streaks, that is step 3.

**Step 3, lacy foam over dark wet stones: done.**
- **Causes:** foam slides up the beach by metres. Its direction was looked up node by node and turned at every rock, so neighbouring bits slid apart and the foam tore into level streaks. The wet band on the ground had its own guess of how far waves reach.
- **Fix:** `shore.rs` smooths the way up the beach once at the start and packs it into the same nodes. The water and the ground now share one formula for each wave's run-up (`swash.wesl`). The ground remembers the last six waves (`wet.rs`): dark where they came, shiny where one has just left, a last thread of foam where it turned back. The water's edge comes in tongues.
- **Tests:** `foam_slides_up_a_rocky_beach_without_tearing` (at rocks the way turned by up to 1.97 per metre, now 0.016), `both_ways_fit_into_one_node`, `the_beach_is_wet_as_far_as_the_waves_came` (99% of the ground that water has just left is dark, 20% of the rest).
- **Cost:** water does four fewer reads of the floor per pixel at a shore. The ground's film covers only the strip that waves reach, not the whole ground as before, but each of its pixels looks at six waves. Not measured on a real GPU. **Off:** at `Quality::Low` the strip is evenly damp and looks at no waves.
- **Hooks outside my files:** `film.rs` and `film.wesl` no longer draw the ground, that moved to `wet.*`. `mod.rs` creates the material. In `water.wesl`, `noise` and `random` moved to `swash.wesl`.
- **When merging with the look branch:** its haze on `wet_ground` in `film.wesl` must move to the last line of `wet.wesl`, or wet stones far away stay clear in fog.
- **Tried without success:** smoothing the way up the beach over ground that nobody measured. The missing ground counted as open sea and turned the waves along the land's edge. Now only known ground counts. Thick last foam painted whole stones white, now it is thin threads.
- **Pictures:** `3-running-up.jpg` and `3-running-back.jpg` (`--camera shore`), `3-lace.jpg` (view as in step 2), at 20 m/s without smoothing over time. Above before, below after.
- **Left:** the water's edge is hard, and in places it follows the straight sides of the water's squares (step 4). Spray still looks like flat pale blobs (Splash's).

**Step 4, a soft water's edge: done.**
- **Causes:** the water covers the film that makes the ground wet, so stones under thin water looked dry beside wet ones. The water's coarse mesh cut its edge out of the ground. Foam at the edge was pure white up to the last pixel.
- **Fix** (`water.wesl` only): ground under shore water is as dark as `wet.wesl` makes it. The mesh lies up to 5 cm higher where the water is thin, and each pixel finds the edge from the wave's own formula. Thin water follows the pebbles like the wet film, and foam fades out in the last 3 cm of depth.
- **Tests:** `no_line_is_drawn_along_the_waters_edge` (brightness jumped by 0.5 across the edge, now 0.06). Pictures of depth leave out what lies past the edge.
- **Cost:** two more noise reads for each pixel of water under 10 cm deep, and a strip of discarded pixels past the edge. Not measured on a real GPU. No switch of its own: it only corrects how the shore is drawn, and costs nothing without one.
- **Pictures:** `4-running-up.jpg`, `4-running-back.jpg` (`--camera shore`, 20 m/s). Above step 3, below step 4. Also looked at 5 and 10 m/s.
- **Tried without success:** fading the whole film of water out towards its edge. Its reflection went too, and a dull brown band ran along the edge.
- **Left:** the lip of a curl ends in a thin needle for a moment, clearest at 5 and 10 m/s.

**Step 5, a green crest, and no seam between two waves: done.**
- **Causes:** the water's own colour was lit like a dull solid. A front turned away from the low sun got no light at all, and the ends of a curl, turned towards it, shone as yellow slivers. The seam: where a new wave takes over, the run-up of the last one stopped at once, so the height and the foam jumped.
- **Fix** (`water.wesl` only): `spread_in` makes the light from within shore water depend mostly on how high the sun stands, and hardly on where the face is turned. Near the top of a steep wave the water turns lighter and green. The tilt along the crest at the ends of a curl is mostly left out of the light. `tongue_at` lets the last run-up and the next one overlap.
- **Tests:** `a_rising_wave_is_light_and_green_at_its_top` (the top is 2.3 times as light as the foot and 5% greener. It was 1.6 times, and less green than the foot).
- **Cost:** one more look into the shadow map for each pixel at the shore, and three more noise reads each time a height is worked out near where two waves meet. Not measured on a real GPU. No switch of its own: it only corrects how the shore is drawn, and costs nothing without one.
- **Pictures:** `5-green-crest.jpg` (20 m/s, 38.8 s) and `5-no-seam.jpg` (37.6 s, a part enlarged twice. Both halves have the new green). Also looked at 10 m/s.
- **Tried without success:** a test for the seam that looks for steps in the depth picture. The mesh rounds the step off, so it passed with the seam too, and it is gone again. The seam was only checked by eye.
- **Left:** the needle at the end of the lip, and a faint glint where a curl begins.
- **After merging Rain:** its rock in `scenarios/fake.scenario.ron` made three tests in `water/tests.rs` fail, because they hold the open sea against the simulation and don't draw ground. They take the rock out of their own scene now. No limit changed.

**Step 6, a curl lands cleanly: done.**
- **Causes:** the edge of the falling sheet rose again as soon as it had landed, while the sheet beside it was still falling, so the landing place stuck out as a needle. And a corner of the mesh just over half a cell from the edge stayed where it was, which left a tooth in the edge.
- **Fix:** in `breaker.wesl` the hollow closes first, and its water comes out from under the edge as a low toe of foam. Only then does the heap swell. In `water.wesl`, `onto_lip` moves corners from a little further away, and corrects their place once more.
- **Tests:** none of its own, the needle and the tooth were judged by eye. `waves_curl_over_near_the_camera_without_holes` covers the new shape.
- **Cost:** one more height worked out for each corner that moves onto the edge, only on the squares near the camera. Not measured on a real GPU. **Off:** as for all curls, at `Quality::Low`.
- **Pictures:** `6-clean-lip.jpg` (20 m/s, 39.2 s) and `6-landing.jpg` (10 m/s, 34.2 s, through a long lens). Also looked at 5 m/s.
- **Left:** through a long lens the end of the edge still looks cut and not torn, and a faint glint where a curl begins.

**Step 7, a torn lip: done.** Pictures, both the same moment and camera before and after: [`7-torn-lip.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/shore/7-torn-lip.jpg), [`7-torn-lip-near.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/shore/7-torn-lip-near.jpg).
- The falling edge ends in fingers of foam instead of a straight hem, and its inside is dark up to the edge. The fingers close as it comes down.
- No more pale wedge where a curl begins: the wall's end mirrored the bright horizon.
- Cost: three noise lookups for pixels on a curl, none elsewhere. Not timed on a real GPU.
- Left: the edge is torn only in the picture, not in its shape. Nothing splashes up where it lands. Yellow glints at the fold where a curl begins.
- Tried without success: real gaps between the fingers. Their outline is the best of all, but from the beach one looks up through them into the empty inside of the wave and sees sky. Gaps that stay open until the edge lands: a black band on the bright beach.

**Step 8, white water where a curl lands: done.** Pictures, the same moment and camera before and after: [`8-boil.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/shore/8-boil.jpg), [`8-boil-near.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/shore/8-boil-near.jpg).
- Where the falling edge strikes, the water now bursts up again in lumps (`boil` in `breaker.wesl`), not everywhere at once and not equally high, and rolls on as white foam. Before it lay down as a smooth ramp. The foam's pattern is laid by where the lumps are and runs on down their sides, so it is hardly drawn out into threads.
- Hooks outside my files: none. Look's `foam` is called a second time, unchanged.
- Cost: only on the squares near the camera, and only for the part of a wave that is falling: four noise lookups for each corner of the mesh, and a second look at the foam's pattern for each pixel. Not timed on a real GPU. **Off:** as for all curls, at `Quality::Low`.
- Also looked at 5 and 10 m/s.
- Left: no mist or drops above it. Seen close, a few steep spots still show short threads.
- Tried without success: 900 spray cards that burst up along the landing line (flat beige patches, some floating in the air). A second thin sheet standing up there (a picket fence). The same with real holes (one sees brown beach through the wave).

**Step 9, a white edge and clear gaps on the beach: done.** Pictures, the same moment and camera before and after: [`9-white-edge.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/shore/9-white-edge.jpg), [`9-clear-gaps.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/shore/9-clear-gaps.jpg).
- The same thin foam lay over the whole beach, under a veil of fine bubbles, and looked like grey haze. Now it lies in patches that move with the water and shrink, and between them one sees the dark stones. The patches last three times as long.
- Water climbs the beach behind a thick, round roll of foam. While it runs back only a thread is left, and between the stones it lies smooth and mirrors the sky.
- `water.wesl` only, and only its part for the shore: Look's `foam` is unchanged, its veil is taken away afterwards near a beach.
- Test: `foam_on_the_beach_has_a_white_edge_and_clear_gaps`. The whitest squares of the beach are 6.5 times as light as the clearest, before 3.4 times. The climbing edge is 2.8 times as light as before.
- Cost: three more noise lookups for each pixel of water at a shore. Not timed on a real GPU. No switch of its own: it only corrects how the shore is drawn, and costs nothing without one.
- Also looked at 5 and 10 m/s.
- Left: water between the patches looks a little milky further out. The wet ground above the water mirrored too little (step 10).

**Step 10, a thin mirror running back: done.** Pictures, the same moment and camera before and after: [`10-running-back.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/shore/10-running-back.jpg), [`10-mirror.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/shore/10-mirror.jpg).
- Where a wave has just left, a film still fills the gaps between the stones in patches. There the ground now lies smooth and mirrors the sky, with dark pebbles sticking out, and dries as before. It used to be one dull grey-brown.
- The last film of water has the same patches (`filled_at` in `swash.wesl`), follows the slope of the ground, and wind no longer ripples it. So it passes into the wet ground without a step.
- `swash.wesl`, `wet.wesl` and the shore part of `water.wesl`. Hooks outside my files: none.
- Test: `ground_that_the_water_just_left_mirrors_the_sky_in_patches`. The brightest quarter beside the water is twice as light as before (0.020, was 0.010), and the darkest stays dark (0.002).
- Cost: two more noise lookups for each pixel of wet ground and of thin water. Not timed on a real GPU. **Off:** at `Quality::Low` the ground doesn't follow single waves, so it doesn't mirror.
- Also looked at 5 and 10 m/s.
- Left: that film and ground meet without a step was only checked by eye. A test would need water without foam.
- Tried without success: the ground's own formula for the film's reflection. It makes a dark film with a hard edge, because the sea's shader also turns its reflectance down for the sun's glitter.

**Pieces, the truth of [One water](../../docs/specs/ONE-WATER.md): `eng_ocean::pieces`, in a hull if a scenario says `loose: ()`, drawn by nobody yet.** What it does, its tests and its limits: [README of eng-ocean](../../crates/eng-ocean/README.md). The unfinished wiring of `lumps` stays in commit 05e891a5.
- Tests 3, 6 (weight of still water only, no man) and 7 of the table pass. For 5, ten minutes give `da088a529e89c2aa` on a server with an x86 processor: `cargo test -p eng-ocean --test pieces -- --include-ignored`. `--mac-test y` rolls 5 m³ for ten minutes too: `4d48501e735b2156` on the Mac and on the server, so test 5 is met (job 55).
- Test 2 on that server, ms a step: 2.4 for 9,400 pieces in a tray, 6.4 for 60 m³ in a room (goal 5), 2.5 to 2.7 for four trays at once. With cells of 25 cm and pieces of 4 l the room takes 3.3. A room also comes to rest with 30 steps a second, which halves it again.
- Tried and left out: larger pieces deep down. Such rooms are only 3 to 4 cells deep, so few pieces would go, and coarse cells do the same without splitting and joining.
- Found by a test: a hole let through only a third to two thirds of its water, for the still faces of the wall around it held it up. The dam's floor rubbed twice as much as planks do.
- The dam is checked against Ritter's solution. The measurements of Martin and Moyce 1952 couldn't be read from here.
- **Test 2 is met on the Mac** (job 54), ms a step: tray 1.89 (goal 3.5), full room 4.74 (5), four trays 1.88, four rooms 4.94 (6). With 25 cm cells 0.98 and 2.42. With stretch and spin (job 55) the room took 5.09, just over. Now cells with only full ones around, which nobody can see, have none (`Water::deep`): on the server 6.2 instead of 6.4, the same check numbers, not timed on the Mac yet.
- **In a real hull** (`Object::loose` in [eng-sim](../../crates/eng-sim/README.md), off by default). On the test ship: 5 m³ in the hold weigh 50.2 kN, which is exact, and press her down 2.6 cm. Let go with the rail under water she takes 7 m³. `storm` throws 0.8 m³ on board in a minute, `seas_storm` 4.7 m³. Without water she moves the same to the last bit as without the setting. `buoyancy.rs` needed no change.
- **How much a storm throws over** was set by running today's `held.rs` over the same two runs for a minute each: 2.1 and 2.2 m³. Only roughly the same, and matched to today's look, not to a measured ship. It is sensitive: a sixth more push (`PRESSES` in eng-sim's `loose.rs`) gives 1.6 to 2.3 times the water.
- **The detailed ship with the new ride.** Her 12 gun ports and 18 scuppers are in her model file now, found by the cooker (`tools/cooker/src/holes.mjs`). Hatches are open in her shape. The water piled up against her side also in a breeze (1.1 m³ on deck, 2.0 in `target`), so now water that is stopped slowly runs off round her: `RUNS_OFF`, one number for all seas. In a minute, most on deck at once and what lies in the hold at its end, m³:

  | scene | deck | hold |
  |---|---|---|
  | `seas_breeze` | 0.3 | 0.0 |
  | `breeze` | 0.4 | 0.1 |
  | `target`, a fresh wind | 0.8 | 0.3 |
  | `target_storm` | 4.2 (12.5 in the second minute at open sea, today's water at most 11.8) | 0.8 |
  | `seas_storm` | 8.6 | 3.7 |

- **Two minutes of `seas_storm`,** m³. She heels up to 16.5 degrees, and 19.2 without the water:

  | second | 10 | 20 | 35 | 50 | 65 | 80 | 95 | 105 | 120 |
  |---|---|---|---|---|---|---|---|---|---|
  | on deck | 3.9 | 1.5 | 4.9 | 2.5 | 0.6 | 0.6 | 1.3 | 3.8 | 1.5 |
  | in the hold | 0.1 | 1.0 | 1.9 | 3.2 | 3.5 | 3.6 | 4.2 | 4.6 | 5.8 |

  - 39 m³ came in, 32 ran out again through ports and scuppers, 1.5 lie on deck.
  - **The hold fills, about 3 m³ a minute,** through the open hatches. `loose: (pump: 50)` takes 50 l/s out, off by default: after a minute 1.0 m³ is left instead of 3.7, with 100 l/s none. From 90 s on more waves come over in this storm and both rise again, to 6.7 and 4.5 m³ at 120 s. How much comes in then differs from run to run with the smallest change. **Lower:** by 4 cm, worked out from the 2.6 cm that 5 m³ sink her in calm water; in these waves it can't be measured. **Heel:** no steady one. Over the two minutes it is 0.1 degrees with the water and 0.2 without.
  - **Time,** the whole simulation of the first 60 s of `seas_storm` on a server, ms a step: 1.95 without the water, 4.3 with it before, **3.3 now**. So all of the loose water costs 1.4, not 2.3 (goal: 1.5). The sea is looked at once for openings that lie together, every fourth step, and goes on in between as it did. For the Mac: `eng-view scenarios/seas_storm.scenario.ron --mac-test y`.
  - **Water falls through a hatch as it should.** A plain edge passes 75 to 95% of what the textbook says (1.7 h^1.5), and as much hangs in the air as falls freely (`an_edge_is_a_free_fall`). In the box of the pictures the wave gets to the hatch at 2.1 s; from 2.4 s on 500 to 1,000 l/s fall through it, with 140 to 210 l in the air below. A picture at 2.13 s is too early to judge it.
  - Near the shore breakers come over the rail: `target_storm` has 20 m³ on deck and 14 in the hold after 105 to 120 s, when she gets there. At open sea the same waves leave 6 in the hold.
- **The joint at the rail** (test 4): one truth now. The simulation lists what comes in (`Sim::came`), and the spray that pours over a rail is made from that list (`crossed.rs`). Before, each side guessed for itself. `storm_loose`, 120 s:
  - The guess of the picture had 8 waves with 6 m³. Four of them, at 26 to 26.8 s (2.8 m³), were wrong: the sea stood 0.5 to 0.7 m below the rail and met her at 0.1 to 1 m/s. It piled up the whole of a long swell and took her place from points half a second apart, 0.15 to 0.5 m off.
  - The simulation was right about when and where, but threw water up her side into the ports and scuppers, 42 m³ in 120 s. That is gone. It also set down what leapt over the rail just outside the top of the side, so most fell back at once. Now it lands inside.
  - The wave at 8 s puts 1.6 m³ on deck at most, before 2.9 (mostly through the ports). At 27.5 s nothing is on its way and nothing is drawn. The great waves are at 66 to 70 s (14 m³ over the rail, 10.7 on deck at once) and from 95 s on. After 120 s 3.7 m³ lie on deck and 11.5 in the hold.
  - `seas_storm`, 60 s: 6.3 m³ on deck at most, 2.4 in the hold. The tables above are older.
  - Looked at with `--loose` on a server: 7.25 to 9, 27.25 to 29 (no burst any more) and [68.3 to 70 s](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-28-night/new-water/over-the-rail-one-truth.jpg). Not yet seen moving, nor on the Mac.
  - Clear green rags hung over the rail at 68 to 70 s: the old drawn sheet over the tank's own water. For what the simulation lists only the drops are drawn now. Test 4 as it stands is in [ONE-WATER](../../docs/specs/ONE-WATER.md).
  - Upright edges in the spray at the rail, and spray leaving in blocks: the list was put together in stretches of 2.5 m and 0.5 s, each evenly full. Now each entry is shared between the two nearest middles (3.5 m and 0.8 s apart), and each splash thins out to the next one's middle. A test checks that the shares are exactly the simulation's litres. As before, splashes under 5 litres throw no drops.
  - Found with it: 47 to 49 splashes were there at once with room for 32, so 20 to 30 % of the drops were faded away, before this change too. With the larger pieces it is 7 to 11 %.
  - The spray up her side outside stays as it was. Fine drops of it that the wind carries over the rail are only drawn, not in the tank.
- **What today's water aboard does that the pieces don't yet**, before the old files can go:
  - the floor is the drawn planks; the pieces' floor is up to 10 cm off
  - what leaves is drawn as drops (`trade.rs`); the pieces' `Sim::flying` has them, drawn by nobody yet
  - thin water soaks into the planks and vanishes, and leaves them wet (`Damp`); the pieces keep a `wet` map that nobody draws
  - only the four nearest hulls within 300 m are worked out; every object with `loose` always is
  - time can jump back and the deck is emptied; a `Tank` can be cloned for that, but nobody keeps old ones
- **Where the drawing stopped** (28 December, 14:45 UTC, on the lead's word), see [the beads' README](../../crates/eng-bevy/src/water/beads/README.md):
  - Done ([before left, after right](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-28-night/new-water/hatch-sheets-before-left-after-right.jpg), 69.5 and 70 against 69.55 and 69.8 s, both without the solid rim): guns and panes stay whole. Pieces that fall side by side are one clear sheet that thins out and tears to strings. The dark patches in the spray were beads that counted as decimetres of water because they are drawn large; they count what they hold now.
  - With the solid rim much less falls into the hatch at 70 s: water comes in at the ladder's head and along the starboard side. So the falling sheet was looked at mostly without the rim. A strip of deck one cell wide is left inside the starboard rim in the simulation; water that rests there is drawn as going over.
  - Not measured: what `sheets.rs` costs the processor, and all of this on the Mac.
  - Open: thin water on the planks is a gray haze instead of a clear film with a sharp edge; straight-edged dry spots in calm water; dark dotted lines along steep edges of deep water; a lone falling piece is still a white ball. Then the 4 to 5 ms of the passes (Mac job 81: color and evening out are the two large ones).
