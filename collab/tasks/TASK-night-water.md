# TASK: water, rain and air that look real

- **Status:** Running since 2026-12-27. `@saaf1` asked to keep iterating on these overnight.
- **Lead:** the planning session, on `claude/relaxed-mccarthy-flg182`. It merges the jobs there, since they stand on the live sunset scene, and builds the version for the Mac. What goes into `main`, and how, comes after.
- **Everything else stays paused**, except the job "Faster checks" below.

## What `@saaf1` said
- Waves on land: "F- minus". Waves against the hull: "C-". No sea foam, water without texture, no splash from boxes, no curl, nothing gets wet from waves, "more like cloth which is moving". The details are in [`REQ-storm-water.md`](../requests/REQ-storm-water.md).
- "rain is unconvincing". The rain so far is streaks laid over the picture (`drizzle` in `cinema/haze.wesl`).
- The goal: [`target.jpg`](../../docs/pictures/2026-12-27-sunset-target/target.jpg), an invented picture. The same moment in the engine: [`engine-now.jpg`](../../docs/pictures/2026-12-27-sunset-target/engine-now.jpg).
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
[`fog-now.jpg`](../../docs/pictures/2026-12-27-sunset-target/fog-now.jpg) is the engine on a Mac with "Warm sunset", "Thick fog" and a strong wind; [`fog-target.jpg`](../../docs/pictures/2026-12-27-sunset-target/fog-target.jpg) is an invented picture of the same moment. From reading the code, not reproduced yet:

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
**No time below comes from a graphics card yet.** Two runs got no Mac from GitHub and one stopped early, so "saved" says what was counted. The command that measures all of it is in the first row.

| Idea | Could save (guess, of ~51 ms at 1440p) | Did save | Costs in looks | State |
|---|---|---|---|---|
| One line per part: `eng-view <scenario> --benchmark file --costs`, some lines only with `--only word,word` | nothing itself | – | none | kept |
| Follow each ray to the sea once, starting where the depth pass ended | – | the second of two searches along each ray on open sea | none | kept |
| Store the added-up waves, on the open sea and near a shore | 3–5 ms on deck, >10 where the sea fills the view | 25–29× fewer wave sums in the storm. **One stray reading on a virtual Mac had it slower: open** | at most 0.82 pixels and 1 cm beside a hull | kept, to be measured |
| – the same with the first, coarser settings | a little more | – | up to 1.64 pixels through a narrow lens and 11 cm beside a distant hull; three tests failed | dropped |
| Lightest men (2,800 triangles, not 9,900) for crowds and shadows | 5–8 ms with idea 7 | crowd: 2.59 → 1.11 million triangles | none seen | kept |
| Far men (458 triangles in one part, no pictures) for the two widest shadow maps and for men under 14 pixels | shadows' share of the ~20 ms that don't depend on pixels | crowd in the widest map: 2,755 → 458 triangles and 11 → 1 draws a man | 0.08 of 255 on average seen from above the deck, 0.004 from 250 m; nothing seen | kept |
| Small men in one part with one material: 2,409 triangles below 0.2 of the picture's height, 782 below 0.08 | – | `battle` from outside the ship (`ship`): view 1,418,480 → 1,221,180 triangles, 135 → 125 draws; shadows the same, 428,646 in 138. From the deck: view 1,367,777 → 1,352,887, 175 → 176 draws; shadows 1,196,865 → 1,112,026, 257 → 247. Beside a man: view the same, shadows 962,773 → 929,424, 153 → 143 | hair a bit smoother; no pop seen in a moving film ([pictures](../../docs/pictures/2026-12-27-night/men/)) | kept, to be measured |
| – what is left from the deck | – | – | all men together: 446,000 triangles in view and 707,000 in the shadow maps. Probably mostly those within a few metres (10,000 to 58,000 each), not counted one by one. `LessInShadows` is ready for the shadows, off | open |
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
| – a quarter of the pixels (half of each side) | 18–28 ms | 75% of the pixels | 36% of the thin rope pixels break up, against 23% at 44% of the pixels and 14% at all of them | dropped until the rigging is widened to a drawn pixel |
| Corner shading: one direction per picture, 6 samples and not 18 | 2–4 ms | two thirds of the samples | 0.6 of 255 on average, equally bright, 4% more change between pictures | kept |
| – 4 samples (`Low`) | 3–5 ms | – | lighter by 0.9 of 255 and coarser | dropped |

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
- **Left:** the water's edge is hard, and in places it follows the straight sides of the water's squares. Spray still looks like flat pale blobs (Splash's). Only looked at in detail at 20 m/s.
