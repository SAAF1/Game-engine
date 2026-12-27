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

The goal is 33 ms or less in the storm at 2560×1440, `Max`, on that Mac, and less in calmer scenes. Order, unless measuring says otherwise:
1. **Know what costs what at `Max`:** sea, mirror, corner shading, surface noise, haze, smoothing, shadows. One line each, from one command that also runs on a Mac.
2. **Draw fewer pixels and enlarge them well** (MetalFX on the Mac). `m2/l2-fewer-pixels` has a start.
3. **Surface noise:** 4.7 to 6.2 ms on the detailed ship. Slow, broad layers into a texture, and no fine layers where they are smaller than a pixel.
4. **People:** coarser models in shadows and further away. #136 may have part of it.
5. What the full-screen passes waste: work at full size that could be done at half, or for pixels nobody sees.

**The bigger goal: spend nothing on what a player can't see.** `@saaf1` wants ten times, and says anything a human playing can't tell is fair game. Take 10x as the number to chase, not to promise. Go through all of these, write down for each what it could save here, then build the best first:
- **Pixels in space:** a quarter of the pixels, enlarged over time.
- **Pixels in time:** in-between pictures (MetalFX frame interpolation; find out from Apple's documentation which chips have it, and what delay it adds). Count these apart: "drawn" and "shown" are two numbers, never one. How fast it reacts to a hand counts as much as how smooth it looks.
- **Shading where it matters:** coarser in dark, blurred, foggy, fast or flat areas and at the edges of the screen. Fog, mirror, corner shading and glow at half or quarter size.
- **Work reused:** what hardly changes between pictures (sky light, far shadows, still things, slow wave layers) at a lower rate, or worked out once and stored.
- **Things far away:** flat pictures of far ships and people, one mesh for far rigging, waves by distance, nothing drawn behind something else, fewer and larger draws.
- **Shadows:** coarse models, far ones refreshed in turn.
- **The fixed part.** From two sizes in speed test 2, the detailed ship took roughly 9 ms that didn't depend on the number of pixels. That alone caps what fewer pixels can give, so triangles, draws and shadows count too.

Judge in motion, not only in stills: shimmer, trails behind the ship, rigging that crawls and foam that boils are what players do notice. Part of the time saved may go back into a better picture, once 30 is safe.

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

### Look
**Step 1, fog.** Pictures: [`fog.jpg`](../../docs/pictures/2026-12-27-night/look/fog.jpg), [`thick-fog.jpg`](../../docs/pictures/2026-12-27-night/look/thick-fog.jpg), [`storm.jpg`](../../docs/pictures/2026-12-27-night/look/storm.jpg). They were taken just before the last change, so they still show a faint line at the horizon that should be gone now.
- Haze grows with the distance cubed. The one setting is still `visibility_km`. A look with a small number, like the game's own, gets clear air around the ship without being changed. New and optional: `haze_glow`, the sun's color in the haze.
- The hard edge near shore came from the depth it read: that one leaves out shallow water. It now reads the finished depth.
- The black bands were the wet film, drawn after the haze. Film and spray now work out the same haze: a few lines in `film.rs`, `film.wesl`, `water/mod.rs` and the ends of the spray shader in `water.wesl` (Splash's files).
- Our looks have smaller `visibility_km`, since the same number now means clearer air nearby, and half the `glare`, which greyed the blacks.
- `smoothing_forgets_restless_water_sooner` settled the picture *before* it turned the camera, which starts smoothing afresh, so it measured 6 frames after a cut. It now settles after that, on a board that isn't grey, and its limits are stricter: still parts under 0.005 (was 0.05), water over 0.02. Without the rule for water it still fails.
- Cost: a few multiplications per pixel in a pass that was there already. Not measured on a Mac.
- Tried without success: distance squared (greys the ship or leaves the distance too clear), a second, low layer of haze (not needed), taking the haze's color closer to the horizon (gets the sea's dark blue).

**Step 2, the sea.** Pictures: [`sea.jpg`](../../docs/pictures/2026-12-27-night/look/sea.jpg) (before, after, target), [`sea-storm.jpg`](../../docs/pictures/2026-12-27-night/look/sea-storm.jpg), [`sea-near.jpg`](../../docs/pictures/2026-12-27-night/look/sea-near.jpg) (the side, and toward the sun).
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

**Step 3, dark corners, seams, worn sails and warm haze.** Pictures: [`corners.jpg`](../../docs/pictures/2026-12-27-night/look/corners.jpg) (before, after, target), [`corners-side.jpg`](../../docs/pictures/2026-12-27-night/look/corners-side.jpg), [`corners-storm.jpg`](../../docs/pictures/2026-12-27-night/look/corners-storm.jpg), [`sails.jpg`](../../docs/pictures/2026-12-27-night/look/sails.jpg) (only the cloth differs). All without smoothing over time.
- Corners: shade between things only took away light from the sky, so in low sun the deck and the inside of the rail glowed. It now takes away 70% of its square from sunlight too (`CORNERS_IN_SUN`).
- Plank seams stay visible from further away. Once a gap is thinner than a pixel, the plank edges beside it darken instead.
- Sails: streaks washed down by rain, folds and uneven threads now darken the cloth itself, not only the light that comes through it.
- Haze: two new, optional numbers in a look. `haze_tint` is multiplied with its color, `haze_band` says how many degrees of the low sky it covers. Looks without them are unchanged. The evening of all `golden` looks uses them, also in `golden.look.ron`.
- Outside this job's files: all of the shading above is in `surface/surface.wesl` (Rain's directory). It changes every wooden or solid thing drawn with that material, on land too.
- Cost: some multiplications per pixel. The corner shade and the noise were computed already. Quality levels without that corner shade lose the first effect. Not measured on a Mac.
- Left: the hills are still greener than the target's, which comes from the grass picture of the test shore. The lower hull is an even olive where the target has weathered, warm wood. Far water is still too dark.
- Tried without success: `warmth` in the grade (turns the whole picture pink).
