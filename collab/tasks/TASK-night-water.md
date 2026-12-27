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
