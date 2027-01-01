# Speed ideas

Every kind of sea, not only the storm: [OCEAN.md](OCEAN.md).

Ways to draw the full battle many times faster on an M1 Pro without a player noticing. For the agents who build it. The job, its goal (60 pictures a second at `Max`, 2560×1440) and its rules are in [TASK-night-water](../collab/tasks/TASK-night-water.md#speed).

**Proposing an idea? First read [what was already tried](./research/efficiency-500-sorted.md#measured-since)** and how it came out. Below, much was built or timed since it was written; the later sections say so.

**A saving here is an estimate unless it says "measured".** Marks: † = the page couldn't be opened from here, so only a search result or excerpt was read. *Memory* = no source looked up. *Guess* = just that.

## Where the time goes
Measured: "Everything, Max" took 37.3 ms on the graphics card at 1920×1080 ([note from the Mac](https://github.com/SAAF1/Game-engine/blob/collab/mac-runner-note/collab/messages/2026-12-27-mac-crowd-battle-numbers-and-go.md)). In a window at 2560×1440 it took about 51 ms (one reading, 42 to 61 seen). Other times are from [speed test 2](MAC-RESULTS-2026-12-27.md).

A line through the two sizes gives **about 31 ms that grow with the pixels and 20 ms that don't**. The two readings come from different runs, so this split is rough. All savings below start from it.

| Part at 1440p | Now, about | From |
|---|---|---|
| Surface noise | 8–11 ms | 6.2 ms at 1080p, times 1.78 for the pixels; less where sea or sky fills the picture |
| Sea, seen from the deck | 7–8 ms | 3.8 to 4.6 ms at 1080p. Up to 19 ms at 1080p when it fills the view |
| Corner shading, `Ultra` | 6–9 ms | `High` took 1.9 ms at 1080p, and `Ultra` takes 3 times the samples. Never timed |
| People, mostly in shadows | up to 10 ms | 100 men added 8 ms at `Medium`, with 4 M more triangles: 2 ms per million. But 1 man instead of 100 changed nothing in one pair at `Max` (60.8 and 60.4 ms). **Settle this first** |

The parts overlap and come from different scenes, so they don't add up to 51.

**The storm battle on a real M1 Pro, 2026-12-27** (`battle`, `--quality medium` at 2560×1440 with 44% of the pixels drawn, which the viewer calls "max", middle of 3 rounds; reports on the branch `mac/speed-results`):

| ms | Every pixel follows a ray to the sea (part 4) | The sea is a mesh (part 7) |
|---|---|---|
| Whole picture | 141 | **26.8** |
| Graphics card | 139 | 26.6 |
| Depth and normals | 69 | 3.5 |
| Ships, things, sea, sky | 51 | 12.0 |
| Glow, tones, smooth edges | 7 | 7.0 |
| Shadows | 5.3 | 4.4 |

The mesh also shows none of the black squares. With it, leaving one thing out saves: the sea 4 to 6, shadows 4, people 3, haze and drizzle 2 to 3, surface noise 2 to 3, building up to full size about 5. The mirror, corner shading and ropes: nothing that can be told from noise. For 60 pictures a second 10 ms are left to find.

**Four ships and 400 men in the same storm** (parts 6 and 8): 225 ms with rays, **47.6 ms** with the mesh. Now the processor holds it up: a picture with a quarter of the pixels takes just as long, while the graphics card needs 37.4 ms. Drawing the 400 men costs the picture about 12 ms, drawing the ships nothing. 34 ms stay with a single man in the picture. Our guess: in that package the simulation runs in line with the pictures, and the slower the picture, the more steps it owes. **The guess was right:** with the simulation beside the picture and unseen men standing still, the same battle takes [36.1 ms](https://github.com/SAAF1/Game-engine/blob/mac/speed-results/docs/mac-speed-hour/1-open-sea/part-2.txt) (card 33.8, main thread 9.9), and the graphics card is what holds it up again. Both numbers are with the mesh that fails gate 5, see below.

**The switch in the build itself** (2026-12-27, 09:55 on the Mac, [part 1 of `1-open-sea`](https://github.com/SAAF1/Game-engine/blob/mac/speed-results/docs/mac-speed-hour/1-open-sea/part-1.txt), two ships and 100 men in a storm, graphics card only):

| | Whole card | Waves and shadows | Depth | Ships, sea, sky | Full-screen end |
|---|---|---|---|---|---|
| Rays | 141.9 ms | 6.0 | 70.9 | 54.4 | 7.1 |
| Mesh | 28.0 ms | 4.4 | 3.5 | 13.1 | 7.0 |
| Mesh, waves standing still | 26.1 ms | 2.4 | 3.7 | 12.5 | 7.0 |
| No sea at all | 23.5 ms | 4.3 | 1.5 | 10.7 | 7.1 |

So the sea now costs about 4.5 ms, near the 4 ms that round 7 aims at, plus 2 ms for its waves, which go on in the line without a sea. **The other 21 ms are the next target:** ships and men, the full-screen end, shadows.

**Not the normal way yet.** This mesh fails gate 5: within 150 m the drawn water is 34 to 41 cm off the water the ships float on (5 cm allowed), and further out up to 2.8 pixels (1 allowed), because the small waves are only shaded, not in its shape. Views narrower than 45° also still follow rays. Pictures from the deck look the same, so comparing pictures doesn't show it. The speed job is building a mesh whose corners take the exact water, which costs something these numbers don't hold yet.

**The mesh as the normal way, commit 01a870a4** (2026-12-27, 12:20 to 12:30 on the Mac, [parts 1 to 6 of `7-fast-sea`](https://github.com/SAAF1/Game-engine/tree/mac/speed-results/docs/mac-speed-hour/7-fast-sea), graphics card only). This is the mesh whose corners take the exact water, so it keeps to gate 5:

| | Mesh | Rays | No sea | The sea costs |
|---|---|---|---|---|
| `battle`, storm, two ships, 100 men | **26.0 ms** | 167.7 | 22.5 | 3.6 |
| `breeze_from_above`, one ship, mostly water | **31.2 ms** | 101.6 | 16.0 | 15.1 |

- **In the breeze the mesh is no gain yet.** Job 6 took 27.2 ms in the same scene with an older commit, 12 of them the sea. Why is open. 13 of the 15 ms are the color of the water, not its shape.
- **End of the picture, 7.1 ms:** fine rain 2.9 to 3.5, building up to full size about 3.5. Glow, tones, sharpness and the empty pass: nothing that can be told from noise. The fine rain works on every full-size pixel before it knows whether a drop is there, so it is the cheapest thing to fix.
- **In the storm the shape of the sea has nothing left to give** (part 5). Leaving it out of the depth pass, ending it at 1.5 km, or letting the waves stand still saves nothing that can be told from noise. One flat color saves about 2 ms, no sea at all 4.6 of the frame. So leave the mesh as it is.
- **What pixels of one ship cost** (part 6): light from the sky saves 3.4 ms when left out, surface noise 1 to 3, ships about 2 to 3. Sky, wet film, spray, corner shading and softer shadows: nothing that can be told from noise. The light from the sky can't go, but why reading two small maps costs so much is worth a look.
- **The battle on a tiny picture** still takes 19.3 of 26.5 ms. 7 of them are the end of the picture, which keeps its size. **The men cost about 4, in triangles and not in pixels.** With men and small things as coarse as they get, 3 are saved: they are drawn finer than their size on the screen needs.

## The ten best
Savings are for each idea **alone, on today's 51 ms**. Together they give less: see "What multiplies".

### 1. Draw fewer pixels, enlarge over time: 12–21 ms
Draw at two thirds or half the width and height, shift each picture by part of a pixel, and let MetalFX build the full picture from many.
- **Where:** `Smoothing` in `cinema/mod.rs`, in place of `TemporalAntiAliasing`. The main passes already accept a smaller size (`MainPassResolutionOverride`), and so does the mirror (`copy_resolution` in `water/mirror.rs`). [`bevy_metalfx`](https://github.com/mistakeknot/ushas) (Bevy 0.20, Apache-2.0 — also adds experimental `MetalFxAdaptiveConfig` dynamic resolution; see [RESOURCES.md](./RESOURCES.md#bevy-020-upscaling--dynamic-resolution-m1-pro--desktop)) wraps it. wgpu itself has no MetalFX, but its `as_hal` gives access to Metal. Our own enlarger is on `m2/l2-fewer-pixels` as a fallback.
- **Works here:** temporal scaling needs [Apple7](https://developer.apple.com/metal/Metal-Feature-Set-Tables.pdf), which is the M1 family, and [macOS 13](https://developer.apple.com/documentation/metalfx/mtlfxtemporalscalerdescriptor.md).
- **Needs:** shifted colour, depth, motion, the right exposure, and a [reactive mask](https://developer.apple.com/videos/play/wwdc2025/211/) for spray, smoke and foam. Run it before glare and tone. Set the texture bias to [log2(drawn / shown) − 1](https://developer.apple.com/videos/play/wwdc2022/10103/). Water now writes alpha 2 to make our smoothing forget faster (`WaterMaterial::specialize`): turn that into the mask.
- **Number:** two thirds leaves 44% of the pixels: 31 × 0.56 = 17 ms. Half leaves 25%: 23 ms. Minus 1.5 to 3 ms for MetalFX and full-size finishing (*guess*: Apple gives no times for this chip).
- **Risk:** thin ropes. Our own enlarger kept only 39% of them at half size, against 58% for full-size smoothing. Never draw ropes thinner than a drawn pixel: widen and fade them. Epic needed [special care for thin things](https://dev.epicgames.com/documentation/en-us/unreal-engine/thin-geometry-detection-with-temporal-super-resolution) too. The author of `bevy_metalfx` measured 1.44 times the time in a light scene and 0.41 under heavy load, on a much faster chip.
- **Test:** full size, two thirds and half, with a slow pan over the rigging and a fast one over the sea. Start with two thirds.

### 2. People: tiny shadow models, coarser far bodies: 5–8 ms
Each man casts his shadow with about 10,000 triangles in every map. Give him one closed shadow mesh of 500 to 1,000. Add a body of 1,500 to 2,500 triangles in one or two parts for men beyond about 15 m.
- **Where:** `shadow_level` and `choose_levels` in `models.rs`, and new levels in the asset. Merging a man's 17 parts also cuts draws.
- **Number:** 3.7 M shadow triangles become about 0.4 M, and 1.3 M seen ones about 0.7 M. That is 4 M fewer at 2 ms per million. It saves close to nothing if the pair at `Max` was right.
- **Notice:** nothing if the outline fits. Men near the camera keep their level 1 shadow.
- **Test:** the shadows of 100 men on deck, side by side, at 1, 3 and 10 m.
- **Source:** AC Unity swapped [coarse and fine people](https://www.gdcvault.com/play/1022141/Massive-Crowd-on-Assassin-s)† in huge crowds.

### 3. Surface noise from a texture: 5–8 ms
`noise` in `surface.wesl` works out 8 corners per layer with maths, many times per pixel. Read one small 3D texture instead (64³, 256 KB). Then go further: bake the slow, broad layers into each model's own textures, so that only wetness is worked out live.
- **Where:** `rough_noise` and `folds` in `surface/surface.wesl`. The texture version exists as `tex3d_skip` on `gemini/surface-noise`.
- **Number:** 8 to 11 ms is all there is. The faster hash and the early skip were already in when that was measured. A texture may save two thirds of it, and baking most of the rest.
- **Notice:** the pattern repeats every 64 cells. Turn and shift the layers against each other. One layer repeats at 12.8 m, which shows on a long hull.
- **Test:** `tex3d_skip` on a real M1. So far only a software renderer has judged it, and that one is bad at textures.

### 4. The sea: store the waves instead of adding them up: 3–5 ms on deck, over 10 when it fills the view
With a shore in the scene, every sea pixel adds up about 112 waves, each with sin, cos and exp. Add them up **once per picture** into a few square textures around the eye, each for its own range of wave lengths, and let points and pixels read those.
- **Where:** the `@if(!GRID)` loop in `surface()` (`water.wesl:1081`) and `raise()` (273), which does the same for each point of 120,000 triangles, in two passes, twice where motion is needed. Our `view_grid.rs` solves this for open sea, but a shore turns it off (`water/mod.rs:433`). Either teach the grid the shore, or use textures.
- **Number:** 112 waves × about 30 steps × 1.8 M sea pixels = 6 billion steps, or 2 to 5 ms on this chip (*guess*). The points add some of the fixed 20 ms.
- **Notice:** soft wave crests if the textures are too coarse. **Ships float on the simulation's waves**: use the same waves, and hold gate 5's limits.
- **Test:** height error against the exact sum, then pairs from deck, masthead and water level.
- **Source:** [Crest](https://crest.readthedocs.io/en/4.23.0/user/system-notes.html)† does this. [Sea of Thieves](https://history.siggraph.org/wp-content/uploads/2022/09/2018-Talks-Ang_The-Technical-Art-of-Sea-of-Thieves.pdf)† and [NVIDIA](https://developer.download.nvidia.com/assets/gamedev/files/sdk/11/OceanCS_Slides.pdf)† make their waves with an FFT, also into textures.

### 5. Corner shading at half size, spread over time: 4–7 ms
`Ultra` takes 54 samples for every pixel at full size, sea and sky included. Take 4 to 8 at half size, turn the pattern each picture, let the smoothing add them up, and enlarge by depth.
- **Where:** `ScreenSpaceAmbientOcclusion` in `cinema/mod.rs`. Bevy's has no half size, so this needs our own pass. **Quick win:** compare `Ultra` with `High` (18 samples). If nobody sees a difference, that alone may save 4 ms.
- **Number:** 6 to 9 ms become about 1.5 to 2.
- **Notice:** halos around ropes, and boiling in corners when the camera turns fast.
- **Source:** Intel's [XeGTAO](https://github.com/GameTechDev/XeGTAO) uses 18 samples for its *High*, half precision for 5 to 20% more, and suggests half size. The [original](https://www.iryoku.com/downloads/Practical-Realtime-Strategies-for-Accurate-Indirect-Occlusion.pdf)† took 0.5 ms on a PlayStation 4 at 1080p.

### 6. Smoke, rain and spray in one small picture: keeps 5–15 ms away
Twenty layers of smoke redraw the screen twenty times. Draw all of it into one half-size picture (a quarter for big soft smoke) against a small depth picture, then lay it over once.
- **Where:** before smoke is written. Also `spray.rs` (about 5,000 blended cards at full size) and `drizzle` in `cinema/haze.wesl` (5 layers and 9 depth reads for each pixel of the screen).
- **Also:** trim cards to the smoke's outline, light smoke per corner and not per pixel, and swap far clouds for one flat picture.
- **Number:** 10 to 20 layers at 0.5 to 0.8 ms each (*guess*) against 2 to 3 ms in all. Today's scene gains about 1 ms, from spray and drizzle.
- **Notice:** blocky edges where smoke meets ropes. Enlarge by nearest depth and fill edges at full size. Keep single bright drops at full size.
- **Source:** [GPU Gems 3, chapter 23](https://developer.nvidia.com/gpugems/gpugems3/part-iv-image-effects/chapter-23-high-speed-screen-particles)†, [NVIDIA's opacity mapping](https://developer.download.nvidia.com/assets/gamedev/files/sdk/11/OpacityMappingSDKWhitePaper.pdf)† (smoke lit per corner of finely cut cards).

### 7. Far shadows in turn: 1–3 ms
Redraw the near map every picture, the middle one every second, the far one every fourth. Keep still things (shore, houses) in a stored map.
- **Where:** `spread` in `cinema/mod.rs`, `pick_levels` in `models.rs`. Bevy redraws every map every picture, so this needs a hook in the render graph.
- **Number:** what is left of the shadow part after idea 2, times about half.
- **Notice:** far shadows lag behind a rolling ship. **All ships and sails always move**, so far less can be kept than on land. Spread the maps so that every picture costs the same, or the motion stutters.
- **Source:** Insomniac [scrolls stored maps](https://advances.realtimerendering.com/s2012/insomniac/Acton-CSM_Scrolling(Siggraph2012).pdf)†, [Cyberpunk](https://history.siggraph.org/wp-content/uploads/2022/06/2021-Talks-Dybisz_Shadows-Optimizations-in-Cyberpunk-2077.pdf)† limits maps per picture, [CryEngine](https://cryengine.com/docs/static/engines/cryengine-3/categories/1114113/pages/21267738)† stores far maps without moving things.

### 8. Stop moving pictures in and out of the chip: 2–4 ms
The chip draws in small tiles in its own fast memory. Each new pass on the same picture writes it out and reads it back.
- **Where:** work out haze at the end of the surface and water shaders and drop its pass (`draw_with` in `cinema/haze.rs`). Join finishing passes. Don't store depth after the last pass that needs it. Use `f16` in water, surface and finishing (we have none).
- **Number:** a 1440p picture is 29.5 MB, so one write and read is 59 MB, or 0.3 ms at the chip's [200 GB/s](https://www.apple.com/newsroom/2021/10/introducing-m1-pro-and-m1-max-the-most-powerful-chips-apple-has-ever-built/). Three to five of them: 1 to 1.5 ms. `f16`: 5 to 10% of the heavy shaders (*guess*).
- **Notice:** nothing. Keep positions, depth and wave angles at full precision, or the sea will jitter far from the origin.
- **Source:** Apple: loads and stores take [most of an app's bandwidth](https://developer.apple.com/videos/play/wwdc2020/10632/), and 16-bit numbers are faster and need less room.

### 9. Shade the sea and the mirror more coarsely where it can't be seen: 1–3 ms
Beyond about 150 m, and in thick haze, work out foam and wakes at half size and keep only the sun's glitter at full size. Redraw the mirror every second picture, shifted along with the ship.
- **Where:** `foam`, `wakes`, `swash` and `mirrored_ship` in `water.wesl`, and `draw` in `mirror.rs`. The chip's own [rate maps](https://developer.apple.com/documentation/metal/rendering-with-a-rasterization-rate-map.md) aren't reachable through wgpu, so do it by hand.
- **Number:** a third to a half of the sea's non-wave work. In Gears, coarser shading gave [up to 14%](https://devblogs.microsoft.com/directx/gears-vrs-tier2/)†.
- **Notice:** glitter that swims, and a mirrored ship that lags in a fast turn.

### 10. In-between pictures: 0 ms saved, up to twice the pictures shown
MetalFX makes a picture between two drawn ones.
- **Works here:** the [feature table](https://developer.apple.com/metal/Metal-Feature-Set-Tables.pdf) lists it from Apple5, and it needs [macOS 26](https://developer.apple.com/documentation/metalfx/interpolating-frames-with-metalfx.md). The Mac has 27.2.
- **Cost:** unknown on an M1 Pro. One developer saw [11 to 18 ms on an iPhone 17](https://developer.apple.com/forums/thread/853871). That much would eat the gain. **Time it alone before building anything.**
- **Notice:** the hand feels it. A finished picture has to wait for the next, so delay grows by at least half a drawn picture (*reasoning*, Apple gives no figure). Apple asks for [at least 30 drawn pictures a second](https://developer.apple.com/videos/play/wwdc2025/211/) first. Foam, rain and flags may smear. Do it last, as a switch.

## Other ideas

| Idea | Verdict |
|---|---|
| `High` corner shading, 8 texture samples, 2048 shadow maps at `Max` | Only if a strict eye finds no difference. Otherwise it is lower quality, not speed |
| Drawing size that follows the load | **Yes, after 1.** Holds 60 in the worst second. MetalFX accepts a changing size |
| Skip what is hidden with the graphics card (`OcclusionCulling`) | Try it: Bevy has it, we don't use it. Good below deck, little on deck. Check that it runs on Metal |
| Merge still parts of a ship per material | Yes. Fewer draws in every pass, shadows included. Helps the processor most |
| Flat pictures of men beyond about 60 m, whole ships beyond about 800 m | Yes, for bigger battles. No gain with two ships close by |
| Animate each pose once, share it among many men ([GPU Gems 3](https://developer.nvidia.com/gpugems/GPUGems3/gpugems3_ch02.html)†) | Yes, from several hundred men. Move them in time so that it doesn't show |
| Far men's animation at 15 a second | Yes. Saves processor time, not the graphics card's |
| Far rigging as one mesh, or ropes drawn as lines in a shader | Yes. Also protects ropes in idea 1 |
| Mask for water inside a hull instead of testing triangles per pixel (`is_inside`) | Yes, small. [Crest](https://crest.readthedocs.io/en/4.20.1/user/clipping.html)† cuts water out with simple shapes |
| Water on deck as a small height map per ship | Yes. The way to afford waves that wash over |
| Spray and drops moved by the graphics card, in one draw | Yes. Many drops for almost no processor time (native Bevy 0.20 option: [`bevy_hanabi`](./RESOURCES.md#gpu-particles-6-way-smoke--volumetric-clouds-speed-ideas--m5)) |
| Checkerboard drawing | No. Idea 1 does the same better. It gave [Dark Souls 25%](https://www.slideshare.net/slideshow/checkerboardrendering-in-dark-souls-remastered/148444255)† |
| Keep last picture's shading and only redo changed parts | Not now. Sea, ship and light all move. Idea 1 already reuses pictures |
| Shift the last picture with the mouse just before showing it | Interesting against delay from idea 10. Leaves holes at the edges. Hard in Bevy |
| Drop the early depth pass | Not alone: corner shading, haze, motion and the mirror need it. Apple says it isn't needed [for speed](https://developer.apple.com/videos/play/wwdc2020/10632/) |
| Small triangle groups and mesh shaders | Not now. Apple7 has mesh shaders, but wgpu calls them experimental. Coarser models are simpler |
| MetalFX spatial scaling | No. Same saving as temporal, worse ropes |
| MetalFX scaling that also removes noise, lossy render targets | Can't: they need [Apple9 and Apple8](https://developer.apple.com/metal/Metal-Feature-Set-Tables.pdf). The M1 Pro is Apple7 |
| Remove only `discard` from the sea | No. Measured: no gain (+0.16 ms) |
| Sky light | No. Already 0.02 ms in this look |
| Shadows off | No. Only 1.4 ms on the detailed ship, and it would show |
| Physics | No. 1.2 ms on one processor core |

## Second round: how often is everything worked out?
On 27 December the code of `night/speed` (d1fde807) was read with one question: how fast does each thing really change, and can its last result be used again? **All milliseconds are estimates from counted reads and points, nothing was timed.** For 2560×1440 with 44% of the pixels drawn. They overlap: together 3 to 6 ms in a storm on the open sea. Paths are in `crates/eng-bevy/src/`.

| Idea | Now → instead | Might save, ms | Cheapest test |
|---|---|---|---|
| Follow the ray to the sea coarsely, finish exactly (`water/water.wesl`, `trace`) | 24 reads a step → 2 while high above the water | 1–2.5 with sea in half the view, none near a shore | 1 round of correction instead of 3, compare depths |
| End the sea's grid where haze hides it (`water/view_grid.rs`) | 40 km, 776,000 points → 1.5 km, 262,000 | 0.5–1, whatever the number of pixels. Little in clear air | a limit from the haze |
| The wake in a map around each ship (`wakes`) | every pixel tests up to 24 pieces of path per ship → one read, map renewed 10–20 times a second | 0.3–0.9 | no wake at all: the most it can save |
| Four noises in one texture, with smaller versions (`surface/surface.wesl`) | 20–44 reads a pixel, each for one value | 0.3–0.8 | surface noise off: the most it can save |
| Join: one `exp`, tones once for each small pixel, one target fewer (`cinema/join.wesl`) | 27 of each for every full pixel | 0.3–0.7 | `SkipEmptyPass` first |
| Filter ripples less at a slant (`water/ripples.rs`) | 8 samples everywhere → 2 to 4 | 0.3–0.6 | 2 instead of 8, slow pan |
| Noise only where it does something: `ragged` near a hull, gusts for each grid point | every pixel of the sea | 0.2–0.35 | pictures must stay the same |
| Shadows on the sea only where a ship can cast them | 8–16 reads within 200 m | 0.1–0.3 | the sea without shadows |
| The shore's noise, which never changes, in a texture (`water/swash.wesl`) | about 8 noises, 3 to 6 times a pixel | 0.3–0.8 at a beach | constants instead |
| The shore's sea mesh worked out once a picture | 3 times | 0.2–0.4 at a beach | half as many points |

**Redesigns, weeks each:** all of the sea worked out once a picture and read by every pass (maybe 2–4 ms); wear, dirt and corner shading stored on the ship, where they never change (1–2 ms); shaders written for each material at build time (10–25% of the main pass).

**Two things the reading had wrong or didn't know:** it took shadows for 1.4 ms (speed test 2, one ship), but on GitHub's Mac they are the largest part of the battle. It took the simulation for 1.2 ms, but `battle_four_ships` takes 8.7 ms a step on one core of our Linux machine, so spare processor cores do help there.

## Third round: Gemini's big swings
Gemini was asked for [wild ideas](../collab/gemini/SPEED-BRAINSTORM.md) and handed in [twelve](https://github.com/SAAF1/Game-engine/blob/gemini/speed-brainstorm/docs/research/speed-brainstorm/SWINGS.md), read on 2026-12-27. The main sources exist. **Every saving in it is a guess,** many overlap with each other and with what is built, so they must not be added up.

**Tested first, in this order:**
1. **Men with stored poses.** All poses are worked out at build time and kept in one small texture. All but the nearest men are then drawn together, without bones (native Bevy 0.20.1 VAT plugin: [`bevy_open_vat`](./RESOURCES.md#gpu-crowd-rendering-active-ragdolls--motion-matching-m5--speed-ideas)). It removes three costs at once: the main thread's work on bones (found the same day: about half of 71 ms a picture with 400 men, on a slow machine), the bending of skins, and one draw per mesh. Killed if a man at 12 m looks stiff or jumps when he changes to the full model.
2. **Ships keep their own shadows.** A hull's shadow on herself changes only as the sun turns, seen from her. Draw it again after a small turn, not in every picture. Sails, men and other ships stay live. First find out, here and without a Mac: after how many degrees does a reused shadow show?
3. **A storm that hides work.** Haze, rain and smoke decide smoothly how much is spent behind them. First step: the sea ends where haze hides it.

**Next, if the Mac's numbers point there:** far sky, sea and ships drawn about 10 times a second and turned with the camera; big steps through a pyramid of wave heights in place of up to 600 small ones; hulls floating on 16 slices; crews simulated on a deck that stands still.

**Waits for a Mac that is often free:** a program that tries thousands of shader variants and keeps the fastest that looks the same ([paper](https://arxiv.org/abs/2612.40376)).

**For Milestone 5:** smoke with stored light from four sides, and holes punched into a merged hull with loose planks only there.

**Doubts:**
- One pass inside the chip's tile memory is said to save 11 to 17 ms. Our own sum gives 0.3 ms for writing and reading one full-size picture, so the traffic can't explain that much, and it means replacing much of Bevy's renderer.
- Drawing the screen's edges coarser needs changes to wgpu. We draw 44% of the pixels already, so it saves a share of what is left.
- The saving for men counts shadow triangles that lighter men have removed since.

## Fourth round: Gemini reads our code
[A list of bigger changes](https://github.com/SAAF1/Game-engine/blob/gemini/speed-brainstorm/docs/research/speed-brainstorm/ROUND4-1000X.md) for the whole engine, and seven findings in our code. We checked four against the source on 2026-12-27:
- **True, and worth doing now:** each column of a hull asks for the full sum of waves three times a step. Its two ends lie almost above each other, so one sum with its slope could serve both. Hulls are about half of the simulation.
- **True, small, easy:** every man is looked up by name twice a picture, among all men. That grows with the square of the crew.
- **True, but known:** patterns on surfaces are worked out for every pixel. The stored block that replaces most of that work is in the current Mac test. "300 to 400 a pixel" is too high, because lumps smaller than a pixel are skipped.
- **Small:** textures that shaders may write to can lose Apple's compression. Of the prepass textures only the one for motion is marked so.

The "1000x" in its title is a guess. Light, smoke, sound and crowds from the list belong to later milestones, and each needs its own small test first. NVIDIA's ocean library WaveWorks 2.2 [is reported to be under MIT now](https://www.tomshw.it/hardware/nvidia-rende-open-source-waveworks-22-con-licenza-mit). NVIDIA's own pages we found still name the older licence, so check the licence file before using anything.

## Fifth round: Gemini drops the maths
Judged from [ROUND5-UNBOUNDED.md](https://github.com/SAAF1/Game-engine/blob/gemini/speed-brainstorm/docs/research/speed-brainstorm/ROUND5-UNBOUNDED.md). Its big totals multiply savings that belong to different parts of a picture. Those only add up: a part that takes 5 ms can never save more than 5.

- **Take, with the fighting:** a few splinter bursts worked out beforehand and turned to fit each hit, with only the two to four big pieces as real bodies. Small splinters that fly by formula and bounce once on a height map. Planks welded together until something hits them.
- **Take, with the crowds:** one brain per gun crew or watch, not per man.
- **Take, when sound gets there:** drop sounds that a cannon drowns out before any ray is cast for them.
- **Try:** work out a surface's age, grime and paint once and keep the result. The most it can save is what surface noise costs: 4.7 to 6.2 ms at 1920×1080 in [speed test 2](MAC-RESULTS-2026-12-27.md). Needs memory for every surface in view, so less useful than stored noise until proven.
- **Later:** far islands and fleets drawn once every few pictures. Rooms behind ship windows as one flat drawing.
- **Last resort:** in-between pictures (idea 10). They add delay and look wrong around rigging, and they need a steady 30 first.
- **On our list already:** slower clocks for slow things, waves as formulas, changing the size with the load.

## Sixth round: Gemini starts from nothing
Judged from [ROUND6-PARADIGM-SHIFT.md](https://github.com/SAAF1/Game-engine/blob/gemini/speed-brainstorm/docs/research/speed-brainstorm/ROUND6-PARADIGM-SHIFT.md). Most of it is about later milestones, and nearly all of its factors are marked as guesses.

- **Take, soon:** a number per man that sets his height, build, cloth colors, dirt, hat and scars, on one shared body drawn in one go. Our hundred men look alike today, and this fits the stored poses.
- **Take, cheap:** swap detail levels and clear wreckage while a cannon flash, lightning or a fast turn hides it.
- **Take, with the fighting:** a hit feels heavy through sound, a very short stop, dust and a small jolt of the camera, not through more physics.
- **Later:** a list per room of what can be seen from it, for below decks and towns. Sails bent by a few stored shapes in place of full cloth.
- **Test first:** one rough distance field per hull for smoke, spray and water inside. Not in place of Jolt, the meshes and the shadows, as Gemini wants: too coarse for deck, stairs and guns.
- **Doubtful:** work for the Neural Engine. It shares its memory traffic with the graphics chip, wgpu can't reach it, and nothing slow today is of that kind.
- **Known already:** shadows drawn again only where something moved (third round), and a machine that searches for faster shaders. That one now needs a Mac that is often free.

## Seventh round: Gemini's stormy sea in 4 ms
Judged from [ROUND6-SEA-4MS.md](https://github.com/SAAF1/Game-engine/blob/gemini/speed-brainstorm/docs/research/speed-brainstorm/ROUND6-SEA-4MS.md). Five ways to draw the sea, and Gemini throws most of them out itself. It started from 114 ms for the sea. With the mesh it is 3.5 to 6 ms already, so what is left to win here is about 3 ms.

- **Measure, one switch each:** work out the mesh once a picture for depth and color; draw ships first and cut the inside of the hulls out of the sea, so that no sea pixel needs a depth of its own or the search through hull triangles; a lean shader for water in place of the full lighting.
- **Take, for the look:** real curling lips, small meshes on the 20 to 40 crests near the camera that are breaking. Foam hides their seams.
- **Take, for the look:** water on deck that stays, sloshes and parts around the guns. A small height map per deck may do it better than Gemini's blobs, which can look like mercury.
- **No:** columns of the screen from front to back (a rolling camera breaks it), a sea made of repeated 3D waves (seams, and ships would float wrong), a quarter of the sea per picture (smears, and we build pictures up over time already).

**Real water in a box, for a tenth of the cost.** `@saaf1` found a clip by @mogmek on X: 8 million particles, drawn as a volume, "105 fps" on a machine that isn't named. It is a small tank, and its curl, white burst and falling threads are what our storm lacks. Two ways to get that look, cheapest first:
1. **Work it out once, play it back.** Run such a tank slowly in the cloud, store a breaking crest, a bow burst and a wave over the rail as moving meshes with drops and foam, and place them where our own waves break or hit. In the game it costs what a small mesh and some spray cost. Several versions, turned, scaled and blended, so nobody sees a repeat.
2. **A small live tank around the player's ship only,** with a few hundred thousand particles or fewer, for what a recording can't know: water that sloshes on this deck and parts around that gun. Only if the height map per deck isn't enough.

Gemini's answer to the same clip is [round 7](https://github.com/SAAF1/Game-engine/blob/gemini/speed-brainstorm/docs/research/speed-brainstorm/ROUND7-RECORDED-FLUID.md), and it lands on the first way too. Its times are guesses.
- **Taken for the trial:** store how far the water is from the resting surface, falling to zero at the rim, and lay that on our moving wave, so it meets the sea without a step. Shade it with the sea's own shader. Lay foam under it in a wider patch than the recording. Leave the foam behind when it ends. For drops, store only where, when and how fast each one leaves, and let the wind of the moment carry it. Our splashes already work that way.
- **Against repeats:** a splash that is larger also plays slower, by the square root of its size, as real water does. Mirror, bend and stretch each one, mix the water of one recording with the drops of another, and never show the same one twice close together.
- **Doubted:** a mesh with fixed triangles can curl over but not tear and join again, so the tearing has to come from holes in the shader, foam and drops. 1,200 corners may be too coarse near the camera. 200,000 drops of one to three pixels need a pass of their own, so only once they are measured against what we draw now.
- **Its two tests are good and come first:** can one find the seam in a still picture, and can one spot twelve copies of a single recording?

## Does each part of the sea pull its weight?
`@saaf1` asked on 2026-12-27 for an audit of every part: looking good counts for more than being exact, and a change nobody notices is welcome if it saves much. **Measured** = on the Mac, two ships in a storm, seen from the deck, sea as a mesh ([part 1 of `1-open-sea`](https://github.com/SAAF1/Game-engine/blob/mac/speed-results/docs/mac-speed-hour/1-open-sea/part-1.txt)). *Guess* = counted or judged from the code, not timed.

**In all:** 6.4 of the picture's 28 ms: waves 1.9, sea in the depth pass 2.0, sea in color 2.4 (measured, by leaving out). With rays it was about 120.

| Part | Costs | Does a player notice? | Verdict |
|---|---|---|---|
| Finding the exact water for each pixel (rays) | 114 ms more than the mesh, measured | No. Pictures from the deck differ by 0.8 of 255 on average | **Drop**, also in views narrower than 45°, which still do it |
| The sea in the depth pass, before the color | 2.0, measured | Only through what reads it: smoothing, haze, corner shading | **Test without**, or work the corners out once for both passes |
| 112 waves, added up anew for every point and picture | 1.9, measured | Near by, yes. Far away, hardly | **Cheapen:** stop where haze hides the sea (now 40 km; *guess* 0.5 to 1), and work out far points every second picture |
| Short waves in the shape beyond about 50 m, where nothing floats | the reason why the mesh isn't allowed yet | No | **Cheapen:** `@saaf1` allowed it, see [gate 5](specs/SPEC-M1-sea-legs-and-iron.md#gate-5-water-agreement) |
| Color of the sea: foam, ripples, noise, wakes, light, shadow | 2.4 together, measured. Single parts unknown | Yes, this is what people call water | **Keep near by. Skip far away** what is smaller than a pixel: wake and hull tests, foam pattern, noise |
| Search through the hull's triangles for each sea pixel | *guess* 0.1 to 0.5 | Only when it is missing | **Cheapen:** only pixels inside a ship's box, or a mask drawn by the ship |
| Shadows on the sea | *guess* 0.1 to 0.3 | Beside the ship, yes | Only where a ship can cast one |
| Ships mirrored in the sea | 0.4, near the noise, measured | In calm water a lot, in a storm no | Keep in calm, **leave out in a storm** |
| Foam, spray, curling crests, wake, water on deck | no number yet | **Most of all.** Nearly all complaints were about these | **Spend here** what the rest saves |

**Most of a picture's time doesn't follow the pixels.** Four ships and 400 men ([part 1 of `2b`](https://github.com/SAAF1/Game-engine/blob/mac/speed-results/docs/mac-speed-hour/2b-beside-the-picture/part-1.txt)): 32.2 ms on the card at 2560×1440, and still 24.8 with a quarter of the pixels. Ships, men and sea in color only fall from 15.3 to 12.4. So triangles and draws are the likely cost there (*guess*), and cheaper shading of the sea alone will save little from the deck. It counts more where the sea fills the view. The 400 men cost 3.5 ms of the card and 4.8 of the frame.

**The simulation beside the picture** instead of in line with it takes the main thread from 22.7 to 10.2 ms in the same scene ([part 2](https://github.com/SAAF1/Game-engine/blob/mac/speed-results/docs/mac-speed-hour/2b-beside-the-picture/part-2.txt)). The picture is no faster yet (34.4 and 34.0 ms), because it waits for the card. At 60 pictures a second it would have waited for the processor.

**Even fewer pixels** ([part 3](https://github.com/SAAF1/Game-engine/blob/mac/speed-results/docs/mac-speed-hour/2b-beside-the-picture/part-3.txt), two ships and 100 men, 27.0 ms a picture): drawing 25% of them, not 44%, saves 2 to 3 ms, and 33% saves 1 to 2. Fewer corner shading samples and no empty pass save nothing. Not taken: too little for a softer picture.

**Leaving things out of the shadow maps saves nothing** ([part 4](https://github.com/SAAF1/Game-engine/blob/mac/speed-results/docs/mac-speed-hour/2b-beside-the-picture/part-4.txt), two ships): not what can't be seen casting, not lighter men, not small things, not all three. Without any shadows a picture is 3.5 ms faster. So the cost must sit in the maps themselves or in reading them, which part c takes apart. **Part c** ([two ships, only two rounds, so rough](https://github.com/SAAF1/Game-engine/blob/mac/speed-results/docs/mac-speed-hour/3-what-is-left/part-1.txt)): without shadows a picture is 5.0 ms faster, but with all maps empty and still read only 0.1. Smaller maps save 0.8, one sample instead of eight 0.7. So what is drawn into the maps isn't the cost. Having them is: three passes that start and end, and the reading.

**Four ships and 400 men taken apart** ([part b](https://github.com/SAAF1/Game-engine/blob/mac/speed-results/docs/mac-speed-hour/3-what-is-left/part-2.txt), 33.9 ms a picture). Leaving one thing out saves, in ms of the whole picture: building up to full size 5.7, sea 5.1, shadows 5.0, men 4.7, haze and drizzle 2.6 (half of the full-screen end), surface noise 1.2, glow 1.0. Mirror, corner shading, ropes: nothing sure. No single part is the culprit any more: 17 ms have to come from five of them.

**More ships and men hardly cost more** ([part d](https://github.com/SAAF1/Game-engine/blob/mac/speed-results/docs/mac-speed-hour/3-what-is-left/part-3.txt), seen from the deck). In ms a picture: 4 ships and 400 men 33.7, 200 men 33.3, 100 men 32.6, 1 man 29.5; one ship instead of four, no difference. So the first ship with its sea, shadows and full-screen end is nearly the whole cost, and the crowd rides along. **The target is this fixed part.** Counts limit us again only once it is gone.

**Every kind of sea** ([job 4](https://github.com/SAAF1/Game-engine/tree/mac/speed-results/docs/mac-speed-hour/4-every-kind-of-sea), one ship at Max, 2560 x 1440, 60 pictures a second need 16.7 ms):

| Scene | Now | The sea as a mesh | Without the sea |
|---|---|---|---|
| Sunset, breeze, near land, from the deck | 18.7 | is one already | about 13 |
| Shore | 18.1 | is one already | 11.6 |
| Storm on open water | 129 | 23.3 | 20.0 |
| Milestone 1's test sea, three plain waves | 27.9 | no change | 12.8 |

- Rays make *any* wind's sea without land slow, not only a storm. The mesh ends that: a whole storm costs 3 ms.
- Near land the sea costs twice that. It draws an older, coarser mesh with the ground below, worth moving to the new one.
- The old test sea without wind costs 15 ms, all of it in shading. Games won't use it, but gates and benchmarks do.
- **Water that fills the view is dear, mesh or not** ([job 5](https://github.com/SAAF1/Game-engine/tree/mac/speed-results/docs/mac-speed-hour/5-only-sea), a bare raft, without the new look, so at full size): 40 ms, and 10.6 without the sea. With 44% of the pixels still 22. Nothing else we can leave out matters there. So the color of each water pixel seemed to be what costs, not its shape. **The table below takes that apart:** no single effect is it, ship trails come first. From a deck little water is in view. Looking down from the rail or a mast it all is.
- Without any sea, one ship still takes 12 to 20 ms. So the fixed part is the next target in every weather.

**Next:** one part of the benchmark that leaves these out one at a time, once from the deck and once with the sea filling the view.

### What each piece of the sea costs
Measured on the M1 Pro on 2026-12-27 ([job 6](https://github.com/SAAF1/Game-engine/tree/mac/speed-results/docs/mac-speed-hour/6-sea-piece-by-piece)): one ship, 2560×1440 with 44% of the pixels, **the sea still drawn with rays**. Graphics card, ms.

Breeze seen from above, water in most of the picture. Pieces taken away one after the other, 3 rounds:

| Piece | ms |
|---|---|
| Ship trails (each pixel goes along the ship's last 36 seconds) | **3.0** |
| Finding the water's shape | 2.3 |
| Small waves | 1.5 |
| Foam | 1.0 |
| Shore and shine through crests, though there is no shore | 0.9 |
| Mirrored ships | 0.9 |
| Leaving the water out inside ships | 0.8 |
| Shadows on the water | 0.6 |
| Light and air | 0.6 |
| The rest of the color | 0.6 |
| Mirrored sky | 0.4 |
| Gusts | about 0 |
| **The whole sea** | **12.5 of 27.2** |

| Scene, 2 rounds | Whole picture | Whole sea | Waves standing still saves | Full-screen end | Picture without a sea |
|---|---|---|---|---|---|
| Breeze from above | 27.2 | 12.4 | 1.6 | 7.4 | 14.8 |
| Storm from the deck | 23.7 | 4.9 | 1.5 (3.6 of the frame) | 7.2 | 19.8 |
| Sunset | 19.2 | 5.5 | 0.9 | 3.6 | 14.5 |

In the storm and at sunset single pieces are smaller than the noise. The full-screen end is half as long without rain, so drizzle may be the other half: job 7 times it alone.

## Eighth round: Gemini looks for what our sea lacks
Judged from [ROUND8-SEA-STATES-AND-PHENOMENA.md](https://github.com/SAAF1/Game-engine/blob/gemini/speed-brainstorm/docs/research/speed-brainstorm/ROUND8-SEA-STATES-AND-PHENOMENA.md). This one is about looks, and it is good. It compares our shader with pictures of eight kinds of sea. All its times (0.45 ms together) are guesses.
- **Take first:** dark troughs and light shining green through thin crests; foam of three kinds (fresh and thick, old and lacy, bubbles under the surface) with old foam in rows along the wind; heavy rain that flattens the ripples; a smooth dark strip behind a moving ship.
- **Take later:** single glints of the sun, spray blown off crests, glowing water at night.
- **Fits the audit:** in a hurricane the sea ends in spray at 100 to 200 m, so it also needs fewer waves.
- **Not right:** our ripples aren't the same everywhere, `surface()` already makes gusty patches. Waves that come in sets need no extra factor: a sum of many waves makes them by itself, and one only in the picture would part it from the water ships float on.

## Ninth round: Gemini on calm and unusual water
Judged from [ROUND9-UNUSUAL-WATER-OPTICS.md](https://github.com/SAAF1/Game-engine/blob/gemini/speed-brainstorm/docs/research/speed-brainstorm/ROUND9-UNUSUAL-WATER-OPTICS.md). Also about looks, and its times are guesses too.
- **Take, after the storm's troughs and foam:** sunlight thrown up by the waves, moving over the shaded side of the hull. One small repeating texture on wood near the water, strong in sun and calm water, nothing in a storm.
- **Take the idea behind it:** one number for each place says how strong the small ripples are. Rain, the smooth strip behind a ship, gusts and calm patches all change that number, so they cost one read together.
- **Later:** lanterns stretched over dark water with the night light, the view from under water, light patterns on a shallow bottom, muddy river mouths.
- **Two swells that cross** belong in the simulation's list of waves, not in the picture alone, or ships would float on other water than one sees.

## Eleventh round: Gemini on what we measured
Judged from [ROUND11.md](https://github.com/SAAF1/Game-engine/blob/gemini/speed-brainstorm/docs/research/speed-brainstorm/ROUND11.md) against the code of `night/speed`. Its best round: most of it starts from our own numbers. It gives no promise of a time, and neither do we. (Round ten went straight to the speed job.)
- **Right, and it changes our numbers:** the lines "without the sea" only hide the sea's mesh. The waves are still worked out (`work_out` in `view_grid.rs`) and the mirror still drawn (`mirror.rs`). So ship, men and end of picture cost less than the 14 to 20 ms we wrote down, and the sea more.
- **Take first, ship trails:** one picture of the sea from above that remembers foam, bubbles and calmed ripples for all ships. Each pixel reads it once instead of walking along each ship's path. The same picture can hold the rings of cannonballs and foam that is minutes old. Test it against one small picture per ship.
- **Take, rain:** no drizzle over the whole picture, only over what is dark. Against a bright sky real rain can't be seen.
- **Try, sharper and cheaper at once:** the smoothing over pictures wipes away ripples, because it can't follow them. Put the finest ripples and glints in after it, at full size. Then the rest could be drawn smaller still. Nobody knows yet what the extra light on the water costs there.
- **Try, waves worked out less often:** long ones once or twice a second, short ones a few times, with a smooth curve between.
- **For ten ships that differ:** `Surface` in `surface/mod.rs` isn't `#[bindless]`, so each material is bound by itself. Dirt and wear baked into pictures once. Far ships as flat pictures with depth, one renewed at a time.
- **Not right:** the mesh that adds up all waves for each point is the old one, `corners.rs` reads finished points. Two ripple pictures that slide over each other show from a mast, so first work ours out less often. Taking away the light we add to far water is a question of looks, not of speed.

## Twelfth round: Gemini digs deeper
[ROUND12-DEEP-IDEATION](https://github.com/SAAF1/Game-engine/blob/gemini/speed-brainstorm/docs/research/speed-brainstorm/ROUND12-DEEP-IDEATION.md), checked against the code and the Mac's numbers on 2026-12-27. Its papers weren't checked.

- **Take now: sailors far away.** Right, and it explains a number of ours. The coarsest man still has 9,854 triangles in 17 pieces, 4,808 of them hair, beard and brows, however small he is. 100 men cost about 4 ms, in triangles. A job of its own is on it (`night/men`).
- **Take next:** the shared 256 × 256 map of cloud shadows, squalls and fog banks. It is mostly a gain in looks: sunlit patches drifting over a dark sea. The fog volume belongs to smoke and cannons later.
- **Take later:** simple motion for ships far away, one shared set of wood and cloth textures for many different ships, holes in sails from a mask, broken hulls from pieces cut beforehand. All of these matter with ten different ships, not with two.
- **Look, worth a try:** water color from what floats in it, light thrown up from the sea onto the hull, lanterns drawn out over the water at night, the sea curving away so that far ships sink behind it.
- **Try last: pictures made up between two real ones** (MetalFX). It would show 60 for every 30 we draw, but ropes and spray may smear, and steering would still feel like 30. It is no replacement for a faster picture.
- **Wrong or already measured:** holes in the sea cost nothing we can measure (0.2 ms, part 5 of `7-fast-sea`). `gaze.rs` doesn't search through every man for each picture, it finds the eyes once. Loading ASTC instead of BC7 alone saves no memory, as both take one byte per pixel here. Only bigger ASTC blocks would.
- **Leave:** shaders bred by a program over night, and work for the chip's neural part. Both are big projects, and nothing we measured points at them.

## Each pixel of the sea colored once
On the Mac at 2560×1440, best quality ([part 1 of `10-one-color-a-pixel`](https://github.com/SAAF1/Game-engine/blob/mac/speed-results/docs/mac-speed-hour/10-one-color-a-pixel/part-1.txt), version `2d36f6f3`), the breeze seen from above, middle of three rounds:

| | Whole picture |
|---|---|
| Before (job 9) | 30.2 ms |
| Now | **25.3 ms** |
| Now, with the old way switched on | 29.3 ms |
| Now, without the sea | 16.6 ms |

- The sea takes 9.1 ms here instead of 15.4. Water of one color takes 6 of them away, so its color is still the largest part. Waves standing still save 2.8.
- The sea's own first pass for depth is worth keeping: without it the picture takes 4 ms longer.
- The end of the picture still takes 7.5 ms, with the old rain in it. The cheaper rain isn't in this version yet.

## Where a quiet picture's time goes

Job 10 ([numbers](https://github.com/SAAF1/Game-engine/tree/mac/speed-results/docs/mac-speed-hour/10-one-color-a-pixel)), one version (2d36f6f3) on the Mac, 2560×1440, best quality, middle of the rounds:

| Scene | Whole picture | Without the sea |
|---|---|---|
| Sunset near land | 20.5 ms | 15.3 |
| Calm, one ship | 21.9 ms | 20.6 |
| Breeze, one ship | 23.0 ms | 21.0 |
| Breeze from above | 24.7 ms | 15.9 |
| Two ships, 100 men | 27.4 ms | |
| The same with `--one-sky` | 24.5 ms | 22.5 |

- **From a deck the sea is no longer what costs most.** Calm, breeze and battle spend about 20 ms on the rest.
- **It drizzles in every `Overcast` scene** (`drizzle: 0.35` in the look), also in the calm one. The fine rain costs 3.7 ms in the battle, and the end of the picture is as dear in the calm (7.5 ms against 3.6 at sunset). So a dry grey day is that much faster already, and the cheaper rain helps all of these scenes.
- **The light of the sky, 3 ms:** two ships, clean pair in job 11: 27.4 ms with many skies, 24.4 with one (`--one-sky`). It becomes the default.
- **With the cheaper rain as well** ([job 13](https://github.com/SAAF1/Game-engine/tree/mac/speed-results/docs/mac-speed-hour/13-cheaper-rain-one-sky), 3def1d62): **battle 23.3 ms, breeze 19.7, calm sea 17.6** (21.9 before; **15.5** since, job 15, 8c697dc5)**.** The rain now costs about 1.5 to 2, what wet things mirror 1.4 to 2.1.
- **What is left without rain and with one sky,** by earlier tests: building up to full size 3.5, shadows 2 to 3.5, surface noise 2.4, the depth pass 1. The rest, 5 to 6 ms, hasn't been taken apart yet: job 13.

## Not a lighter version: not at all

`@saaf1`, 2026-12-27: what nobody can see shouldn't be worked out, as long as the battle and its effects go on. "Gun X fired" can be enough, without the men who fire it. Where we stand:

| | Today | Wanted |
|---|---|---|
| Drawing what is beside or behind the camera | Skipped, but it may still cast shadows into the picture | The same |
| Drawing what is hidden behind a hull, a deck or thick smoke | **Prepared all the same,** though its hidden pixels are mostly not colored | Skipped: try Bevy's `OcclusionCulling`, check it on Metal |
| Far men | Lighter ones, soon a single mesh | None at all once smaller than a pixel or two, or below deck |
| Simulating men | **All in full, every step, seen or not** | Three depths, see below |
| A ship far off | Full forces of the sea on her hull | Fewer points on her hull, later her course alone |

**Three depths for crew:** near a player, a full body that collides and can be pushed. Farther, a stored movement that follows the deck. Out of reach, no man at all: one gun crew is a timer and a few numbers (men left, loaded, aimed at what), and it sends the same "gun fired" as the full one. So ball, flash, smoke, sound and damage don't know the difference.

**Rules that keep it honest:** depth follows the distance to any player and what can touch what, **never where a camera looks**: turning round mustn't change a battle, and saves, replays and two players depend on it ([ADR-010](decisions/ADR-010-keep-multiplayer-possible.md)). Numbers carry over in both directions: three men lost far away are missing when one comes near. A ship close enough to be boarded or watched through a spyglass has her men back before one can see it.

**What does follow the look** (`@saaf1`, the same day): everything that exists only for the picture. Look away and a man, a ship or a wave keeps only its place and what it is doing. Look back and it is there in the same picture, because a pose is a function of the clock: nothing has to catch up. This holds for every lens, so a spyglass drops all that lies outside it. Checked in the code of `night/speed` (3def1d62):

| | Outside the view |
|---|---|
| Meshes, and the points of the sea | Not drawn. The sea's points cover only the view |
| A man's bones | Rest, unless his shadow can fall into the view (`place_things` in `scene.rs`). Since 28 December also behind planks |
| **The same, with a lamp in the scene** | **All men are kept moving:** one lamp anywhere turns the rule off. To do before cannons flash |
| Shadows into the view | Drawn, as they must be |
| The mirror on the water | Has its own view. Whether a resting man is missing from it isn't checked |

**What it gives:** drawing, at most what men cost now, 2 to 7 ms a picture, and more once smoke hides whole ships. Simulating runs beside the picture, so there it buys larger battles rather than a faster picture. Crew logic belongs to the game, the switch between depths to the engine. The hidden things come first, the crew's depths with the fighting.

## Thirteenth round: Gemini on what never goes away
[ROUND13](https://github.com/SAAF1/Game-engine/blob/gemini/speed-brainstorm/docs/research/speed-brainstorm/ROUND13.md), checked against our code, Bevy's source and the Mac's numbers on 2026-12-27. Its papers weren't checked. It names no single change that makes all five parts cheaper, and neither do we know one.

- **Try now: no lamp sorting without lamps.** True: the graphics card runs several extra passes for each picture to sort lamps into places, though most of our scenes have none. Nobody has measured what they cost. It is one switch.
- **Try now, for the look:** each new picture is only 35% of what is seen of moving water, the rest is older pictures (`smooth.wesl`). That may be a good part of why the water looks smeared in motion. It costs nothing to change, but too much of it flickers.
- **Done before it arrived:** a water shader that knows no shore (1.8 ms in the breeze), no ragged foam worked out far from hulls, each pixel of the sea colored once.
- **Take next:** water that doesn't look up its older pictures while being built up to full size, the three pictures of small waves in one smaller one.
- **Big, test before building:** depth only in the first pass, with everything else written by the main pass. The first pass takes about 6 ms with four ships, so there is something to win. And one shader for building up, tones and sharpness instead of a chain of passes.
- **Smoke, the best part of the round:** two flat maps of smoke that drift with the wind, one on the water up to about 18 m and a thinner one above it, instead of a full volume. The topmasts stand clear above it. Smoke right at the gun is a separate short effect that ends up in these maps. Thick smoke also hides ships and sea, which then needn't be drawn. Its "3 ms" is a goal, not a measurement.
- **Leave for now:** neighboring pixels sharing their work through special chip commands, and half-precision numbers. Both depend on tools we haven't tested, and the easier gains come first.
- **Pictures:** all six are in [`round13/`](https://github.com/SAAF1/Game-engine/tree/gemini/speed-brainstorm/docs/research/speed-brainstorm/round13): good targets for the light and the layers. Three things in them not to copy: jets of fire that run along the hull instead of straight out of the gun, most splinters flying out of the ship (a ball that comes in throws most of them inward), and turquoise smoke. The ball in the water shows what our spray lacks today: a thick white core, soft mist above it and sharp single drops, all at once.

## Four ships and 400 men, on the Mac
### Where the time goes, and how to 60 a second
Goal: 16.7 ms, all 400 men, 2560×1440, best quality. Now **19.5** ([job 59](https://github.com/SAAF1/Game-engine/tree/mac/speed-results/docs/mac-speed-hour/59-four-ships-points) and [job 61, part 2](https://github.com/SAAF1/Game-engine/tree/mac/speed-results/docs/mac-speed-hour/61-resting-men), middle of three rounds). It was 22.1 before the two savings below:

| | ms | What we know of it |
|---|---|---|
| **Graphics card** | **18.7** | At 1280×720 still 15.8, so pixels are the small part |
| Ships, men, sea, sky | 8.3 | The new water on deck is in here. In `breeze` this step goes from 5 or 6 dry to 10 with 19 m³ |
| Depth and normals | 5.0 | Working out the waves is in here |
| The end: glow, tones, smooth edges, joining, far rain | 3.5 | 1.5 at 1280×720 |
| Sky light, reflections, corner shading | 1.1 | |
| Choosing what is drawn, shadows | 1.1 | |
| **Main thread** | **14.1** | 9.6 without men. It was 11.5 in job 42. What grew is below |

What goes away with a part left out: the sea 5.3 (waves alone about 3), all men 1.7, rain, haze and glow about 0.7 each. The main thread runs beside the card, so it only counts once the card gets below 15.

**Two savings that keep the picture: 22.1 → 19.6 ms** ([job 59](https://github.com/SAAF1/Game-engine/tree/mac/speed-results/docs/mac-speed-hour/59-four-ships-points)). `--mac-test r` takes each back and then all, with the beach's two below. A card remembers the last few points it worked out, and a triangle that shares them is cheaper:
1. **The sea's triangles in strips of 8**, not in whole rings of 600 and more: 1.1 ms of the picture, 0.8 of the card. Counted with a memory of 16 points: each is worked out 1.1 times, not twice.
2. **Triangles of models in a better order** (`reuse.rs`, done while loading): 1.8 and 1.2 ms. The points of the sailor's face were worked out 4.2 times each, now 1.3. The ship keeps its own order: it would save little, and other drops would fall from it.

Tried and taken out: no waves for the sea mesh's spare corners. It saved nothing, if anything it cost 0.5 ms.

Checked here at 30 s from three cameras: old and new differ only where two runs of the old one do, in the moving sea.

**Two more for water near a beach.** In `target_storm` that water costs 8.7 ms ([job 49, part 3](https://github.com/SAAF1/Game-engine/tree/mac/speed-results/docs/mac-speed-hour/49-does-it-stay-fast)), only 4.3 of it color. The open sea already has a program of its own without any shore, in the same picture (saves 1.9). What was left:
1. **The depth pass drew the beach's water only to leave out each of its pixels,** with all of its waves. Now those triangles end at their corners.
2. **Every point of the whole sea looked for shallow water around it, seven times.** Now each spot of the sea floor's map knows how far shallow water is, so most points look once.

Three views at the beach, old against new: water at most 3 of 255 apart, dry land no further apart than two runs of the old one. [Job 64](https://github.com/SAAF1/Game-engine/tree/mac/speed-results/docs/mac-speed-hour/64-two-savings-at-the-beach), 26 to 31 ms near the beach: the first saves 0.3 to 0.8 ms, the second nothing one can see in the picture. The better order of the models' triangles doesn't show there either, with one ship.

**The main thread of four ships: 11.5 → 14.1 ms between jobs 42 and 61.** Both versions here with time marks on every system (this machine is slow and plays more steps a picture, so only shares count):
- **New by name: the loose water aboard.** Moving it 1.5 ms, its surface 1.0. Looking for what is wet aboard fell from 1.3 to nothing. Everything else differs by less than two runs do.
- **Largest, then and now: the joints of people**, about 13 of 50 ms: 6.7 for their poses, 4.6 for where each joint then is, 1 to 2 for marking what moved.

**Small men take turns** (`character/moves.rs`): a man under a twentieth of the picture's height moves 30 times a second, one under a fiftieth 15 times. He still goes along with his ship in every picture. A hand skips a pixel or two at 1440 lines. Here the poses take 4.4 ms, not 6.7, at the share of turns that 60 pictures a second would give. Where each joint is must still be worked out, because the ships never lie still. On the Mac ([job 70](https://github.com/SAAF1/Game-engine/tree/mac/speed-results/docs/mac-speed-hour/70-four-ships-what-the-main-thread-does)) that is worth 0.4 ms. Nobody has watched it in a film yet.

Each `--mac-test` now also says what the main thread did, stage by stage, and what our own systems took. `h` has the line for small men.

**A shorter main thread hardly helps four ships now: the picture waits for the graphics card.** Job 70: 19.6 ms, main thread 13.9, card 17.9. Without men the main thread needs 4.2 ms less and the picture only 0.7. In all six lines the picture takes 1.2 to 2.4 ms longer than the card says, whether it is large or small. Whether the card stands idle then, or copies the picture to the window, isn't known. Each `--mac-test` now says how long the card has nothing of a picture to do between two of them, and what the render thread did, with its wait for the window.

**Four ships of 57 m with 800 men each** ([job 66](https://github.com/SAAF1/Game-engine/tree/mac/speed-results/docs/mac-speed-hour/66-four-large-ships-800-men-each)): 85 ms, main thread 60; with the men hidden 36 and 28.5. There the processor holds it up. Looked at here with time marks:
- **Not the simulation's steps.** About five go into a picture of 85 ms, but they run in a thread of their own. Taking one over costs the main thread 0.2 ms. A picture plays 0.1 s at most, so below 10 pictures a second the game slows down instead of piling up steps.
- **Joints**: 89 of 155 ms (poses 34, marking 10, where each is 45).
- **Handing the joints to the render thread** (`extract_skins`): 11 ms on one core while both threads wait. No table showed it until now.
- **Hidden men still cost**: their boxes and what is seen are worked out for every level of detail of all 3,200.

**Wet places: nothing left to win by looking at fewer.** Each pixel already asks only the places in its own box of the ship (16×4×16). Asking all of them costs 0.6 ms more at most. The 1.1 to 2 ms that go away without wet places are the look of wet wood itself: film, puddles, gloss, mirror.

**Where it stands, 2026-12-28.** Everything joined ([job 37](https://github.com/SAAF1/Game-engine/tree/mac/speed-results/docs/mac-speed-hour/37-everything-joined), [job 38](https://github.com/SAAF1/Game-engine/tree/mac/speed-results/docs/mac-speed-hour/38-newest-foam-and-full-screen)), best quality, whole picture. 60 a second needs 16.7 ms.

| Scene | Yesterday morning | Now | As wide as the screen, 3456×1944 |
|---|---|---|---|
| `battle_four_ships`, 400 men | 37.1 ms | **19.5** | 26.5 (29.7 before the join) |
| `storm`, one ship | 24.8 | **16.9** | not measured |
| `breeze` | 23.0 | **14.3 to 15.1** | 21.8 (24.7 before) |
| `live_sunset`, near a shore | 20.5 | **15.6**, 3.9 of it the sea | not measured |
| `target_storm`, a storm at a beach | not measured | **30.1**, 18.4 of it the sea | not measured |

- **Full screen with fewer dots drawn** ([job 39](https://github.com/SAAF1/Game-engine/tree/mac/speed-results/docs/mac-speed-hour/39-full-screen-stretched)): 25% drawn and built up, not 44%, takes four ships from 26.0 to 22.5 ms and `breeze` from 21.5 to 17.2; with four corner shading samples too, 21.1 and 16.2. Still pictures look the same but for thin ropes, which get a stepped edge. The last steps (glow, tones, smooth edges) take 5.4 ms at this width whatever is drawn: the next thing to make cheaper.
- The new sea foam costs nothing one can measure (storm 16.8 before, 16.9 after).
- **The same fine sea at a shore** ([job 40](https://github.com/SAAF1/Game-engine/tree/mac/speed-results/docs/mac-speed-hour/40-fine-sea-at-the-shore)): the coarse mesh took 1.9 ms more in `live_sunset`, 0.8 in `target_storm`. In `target_storm` 11.8 ms are the coloring of the sea's pixels, so that comes next.
- **The sea of four ships, piece by piece** ([job 42](https://github.com/SAAF1/Game-engine/tree/mac/speed-results/docs/mac-speed-hour/42-four-ships-and-their-sea), 3 rounds): without it the picture takes 5.3 ms less. Waves standing still save 2.9, half of that in the depth pass; one flat color 2.1; no holes under the ships 0.5. So what a wave costs for each point of the mesh comes first, then its color. The switch "nothing beyond 1.5 km" drew a gray sheet: its times mean nothing.
- **The new water on deck** ([job 43](https://github.com/SAAF1/Game-engine/tree/mac/speed-results/docs/mac-speed-hour/43-new-water-on-deck)): times still climb over five minutes, from 14.0 to 19.7 ms in `breeze` and from 16.3 to 20.2 in `storm`. Leaving out the old wet film gives back 1.3 and 2.3 of it, so most of the climb has another cause: the new surface or damp planks. Splash has since taken out the old pools and made water that left really go away. To be timed again.
- **Job 44 measured almost nothing**: after a merge one water shader was refused, so whatever left a piece out never got ready. Draw one picture and look for refused shaders before sending a job.
- **The beach with water on deck** ([job 45](https://github.com/SAAF1/Game-engine/tree/mac/speed-results/docs/mac-speed-hour/45-cheaper-last-steps)): 23.0 ms at first, 33.9 as the ship nears the land. Foam takes 1.6 to 1.9, light shining through crests up to 2.2, any light 1.8, air 1, everything else under 0.7. The whole sea in one color saves 8.7. Joining or skipping the last steps of finishing the picture is slower here, so both go.
- **It still climbs** ([job 46](https://github.com/SAAF1/Game-engine/tree/mac/speed-results/docs/mac-speed-hour/46-does-it-still-climb)): over six minutes `breeze` goes from 14.2 to 18.9 ms and `storm` from 17.1 to 19.2. Leaving out deck water, wet hulls, spray, wakes or foam doesn't change that. In the same runs the deck fills with water that shouldn't be there.
- **A likely cause of the climb: wet places.** Each splash on a ship leaves one that dries in 240 s, and every pixel of ships, men and sails asked all of them. Counted: `breeze` 3 at 10 s, 22 at 50 s, 32 (the most) from 130 to 330 s; `target_storm` 12, 29, 32; four ships 32 from the start. Now each pixel asks only those near it, and the picture stays the same. On the Mac (jobs 49 and 50) that saves 0.6 to 0.8 ms, but the climb is still there.
- **The rest of the climb: probably the new water on deck.** In job 50 the pass with ships, things and sea grows from 6.2 to about 8.7 ms, and water comes aboard at the same time. "Without water on deck" saved nothing only because that switch hid the old thin film and left the new surface in the picture. It hides both now, and each line says how many m³ lie on deck. Found on the way: its mesh covers the whole deck, and dry places went through all of its light, foam and mirrors before turning out invisible. They stop early now, with the same picture. Not yet timed.
- **The last steps at full width** (same job, `breeze` at 3456×1944): 21.9 ms in all. Glow, tones and sharpness in one step save 0.2 (0.8 of the card), small pictures only stretched and not joined 2.2 (3.1 of the card), no last steps at all 7.0. Joining the pictures is the largest piece.
- **The last steps with four ships** (same job, 21.4 ms in all): doing glow and tones while joining the small pictures is 0.37 ms slower, sharpness too 0.89 slower. Leaving out every last step saves only 1.97, so there is little to win here.
- **What made a picture slower with the minutes:** the old water on deck, 0.6 to 5 ms in a storm, 0 to 4.7 in a breeze (jobs 40 and 42). Nothing else grows. The new water replaces it.
- **Why `breeze` gets slower while it runs:** the old water on deck. It costs 0.0 to 0.5 ms in the first minutes and 4.7 after about five, as much as the whole picture loses (13.9 to 18.7). Wet hulls, spray, wakes and foam don't grow. It is being replaced ([WATER-ABOARD](specs/WATER-ABOARD.md)); what replaces it may cost only what one can see of it.

**Correction: this was not the new, fast sea.** The scene had one far rock in it, any fixed ground counts as a shore, and a shore switches the whole sea to the old, coarser mesh. What the sea costs here, and the whole picture's time, have to be measured again without the rock (`battle_four_ships`). The other scenes on this page that ran without the rock aren't affected.

**With one sky and the cheaper rain** ([job 13, part 4](https://github.com/SAAF1/Game-engine/blob/mac/speed-results/docs/mac-speed-hour/13-cheaper-rain-one-sky/part-4.txt)): **30.8 ms** instead of 37.1. The sea takes 6 to 8 of them, with two ships about 3. Shading, holes for hulls and standing waves are not the reason: each saves 1 ms or nothing.

**Was thought to be the number of corners:** `CornerTerms::new` in `water/corners.rs` packs whole rings and whole spokes closer together for each ship. They cross all over the sea, not only at the ships, with room for up to 1.8 million corners. Wanted: fine water only on each ship's own patch. Counted since: 330,000 here, 187,000 without ships, so the count alone is not it. See the [fourteenth round](#fourteenth-round-and-every-idea-read-again).

**Measured again without the rock** ([job 11, part 1](https://github.com/SAAF1/Game-engine/blob/mac/speed-results/docs/mac-speed-hour/11-four-ships-fast-sea/part-1.txt), wet decks, old rain): **37.1 ms, no better than the old sea.** Left out one at a time: men 7.3, the sea 6.9, shadows 5.8, rain 5.3, haze 1.6, surface noise 1.3. The sea costs 5.1 ms of the first pass here, against about 1.5 with two ships, so something in it grows with the ships. First suspect: cutting the sea out of every hull, for each pixel. The lines below are from the old sea.

A large battle in a storm, seen from a deck at 2560×1440, best quality. On battery; the second run below had the charger and was as fast. Middle of three rounds:

| | Whole picture | Graphics chip |
|---|---|---|
| Everything | 34.4 ms | 33.3 ms |
| 1 ship instead of 4 | no less | 1.6 less |
| 100 men instead of 400 | 2.4 less | 2.6 less |
| 1 man instead of 400 | 5.2 less | 5.5 less |
| 2 ships and 100 men | 4.2 less | 4.0 less |
| 1920×1080 | 4.3 less | 3.9 less |
| 1280×720 | 8.8 less | 7.7 less |

- **More ships and men cost little.** Two more ships and 300 more men add about 4 ms, so a larger battle is not what stands in the way.
- **About 20 ms stay however few ships and men there are.** The same battle with one thing left out at a time (33.9 ms with everything) says where they go:

| Left out | Whole picture | Graphics chip |
|---|---|---|
| Building up from 44% of the pixels, and finer corner shading | 6.0 less | 6.2 less |
| The sea | 5.4 less | 5.7 less |
| Shadows | 5.2 less | 4.0 less |
| All 400 men | 4.9 less | 4.8 less |
| Haze and drizzle | 3.3 less | 5.6 less |
| Surface noise | 1.5 less | 3.6 less |
| Glow | 1.1 less | 0.4 less |
| Corner shading | 0.1 less | 2.1 less |
| Mirror, ropes | nothing | nothing sure |

No single part is the culprit any more: five parts take 3 to 6 ms each, and 60 pictures a second needs about 17 ms gone in all.

**Three more scenes, same evening, on the charger** ([parts 3 to 5 of `9-many-ships`](https://github.com/SAAF1/Game-engine/tree/mac/speed-results/docs/mac-speed-hour/9-many-ships), commit 01a870a4, 2560×1440, best quality):

| Scene | Whole picture | A second |
|---|---|---|
| `live_sunset`, one ship, shore near | **19.6 ms** | 51 |
| `battle`, two ships, 100 men, storm | 27.0 ms | 37 |
| `breeze_from_above`, one ship, mostly water | 30.2 ms | 33 |

- **Why the breeze got slower than in job 6.** Taking the water's light apart one piece after the other, 07055ad8 against 01a870a4: everything 27.0 / 30.2, without foam 26.7 / 27.7, and wakes 23.0 / 25.3, and gusts 22.8 / 24.7, and small waves 21.6 / 23.0, **and without leaving water out inside ships 20.8 / 20.8**. From there on both are the same. So the 3 ms hang on that one step, which throws pixels away in the shader. A chip of this kind then can't know in advance which wave is in front, and probably colors water that another wave hides. *Not tested yet:* throw them away only in the depth pass, and color only what passed it.
- **After that, wakes (about 2.5 ms) and foam (about 2) are the dearest pieces of breezy water,** then small waves (1.6).
- **The fine rain falls in every overcast picture**, also in this breeze: the end of the picture takes 7.5 ms there and 3.6 at sunset, where none falls. The new rain doesn't draw when it is dry.
- **Shadows in the storm battle: 4 ms, and no single part of them** (map, size, men, ships) saves anything sure. Only two rounds, and they differ a lot.

## Four larger ships of different kinds
Would a battle of four different ships of the line (about 57×16 m, 800 men each) hurt? Tried with our own ship: `eng-view --benchmark` takes `--own-models` (each ship with files of its own, so nothing is shared), `--stretch 1.78` (57 m long, own files too) and `--people-each 800` (most on two floors below deck). The table was counted here without a graphics card.

**On the Mac** ([job 53](https://github.com/SAAF1/Game-engine/tree/mac/speed-results/docs/mac-speed-hour/53-climb-and-larger-ships)): 22.1 ms as today, 22.4 with own files, 22.3 at 57 m: larger and different ships cost nothing one can see. With 800 men each **351 ms**, and the battle runs at 0.29 of real speed: the main thread needs 333, all of it for moving the men. The card takes 41.

| `battle_four_ships` | Today, 32 m, 400 men in all | Own files | And 57 m long | And 800 men each |
|---|---|---|---|---|
| One step of the simulation, middle (60 a second leave 16.7 ms) | 7.4 ms | as today | 6.5 | **70** |
| Triangles seen from the deck | 3.1 M | 3.1 M | 3.3 M | 5.9 M |
| Draws seen from the deck | 267 | 291 | 287 | 285 |
| Pictures on the surfaces | 203 MB | 454 | 454 | 454 |
| Memory of the graphics card, all in all | 1.3 GB | 1.9 | 1.7 | 2.0 |

The simulation ran on one core of a slower machine than the Mac, without anything beside it. Only the ratios carry over.

- **The men stop it first, not the hulls.** Each costs about 0.02 ms a step, one after another on one core, seen or not: 800 in all take 15 ms here, 3,200 take 70. Then the battle runs in slow motion, however fast the pictures are. They also add 2.6 M triangles to the view from the deck.
- **Men who stand still now rest** (`eng-physics/src/rest.rs`), so they cost next to nothing. One whole step of the storm battle, middle of 300, on a machine about 1.5 times slower than the one of the table:

  | | Before | A tenth walk | All stand still |
  |---|---|---|---|
  | 400 men | 11.6 ms | 4.5 | 3.7 |
  | 3,200 men | 105 | 19 to 21 | 9.8 |

  The ships alone take 2.4 to 3.5 of that. On the machine of the table that should be about 13 and 3 ms with a tenth walking (worked out, not measured). The goal was 8 and 2.5. What is left is the men who walk, about 0.035 ms each here: half of it is sliding along walls, a quarter finding the floor. Next would be to share them between cores, which needs changes in our copy of `oxijolt`. **Not yet timed on the Mac**: `--people-each 800` again, against the 351 ms of job 53.
- **The benchmark used to put about 150 of 3,200 men where they don't fit**, in gaps narrower than a man, where they shook by 15 cm. Now it tries each place first. One man still ends up wedged and is pushed out through the hull.
- **The larger ships of job 61 turned over within 5 seconds**, so its numbers with 800 men each say nothing: the ship file had got `slices` and `holes`, which nobody made larger. Now they are, a new field no longer compiles until someone has thought about it, and a test holds the larger ships upright in the storm for a minute. The table above was measured with the ship file from before, whose ships leaned by 14 degrees at most. With the new file, middle of 300 steps on the same slower machine: 3,200 men 17 to 18 ms with a tenth walking (2,828 rest) and 8.2 with all standing still; 400 men 4.7 and 4.2. The larger ships lean by 15.5 degrees at most.
- **Different ships cost memory, hardly any draws.** Four sets of pictures are 250 MB more, the whole battle about 500 MB.
- **Larger hulls alone cost next to nothing** in triangles, draws or simulation. What a longer hull adds is work for each square: 0.2 m squares of floors and basins on deck (`water/floors.rs`), about 3 times as many; the mesh of the water on deck (0.12 m, `water/aboard_surface.rs`), the same. The rest has a fixed size, so it gets coarser and not slower: roofs and light from above (256 across, four ships at most), wet film (32 places along), the hull's lists for leaving out the sea inside it (48 squares along), squares of loose water in `water/aboard.rs` (16 by 64).
- **More than eight hulls don't fit** (`MAX_HULLS`): the nearest eight in view are used, the others get sea inside, no foam and no spray of their own.

**The larger ships again, now that they stay upright** ([job 72](https://github.com/SAAF1/Game-engine/tree/mac/speed-results/docs/mac-speed-hour/72-large-ships-where-the-time-goes)): 88 ms a picture, main thread 62, card 34. A quarter of the pixels saves only 3, so this one waits for the processor. The men cost 32.6 of the main thread's 62: 15.9 for their poses, 10.6 for where everything then is, 6.1 for the rest. The loose water costs 9.6.

**Men behind planks rest** (`walls.rs`). Most of the 3,200 stand on two floors inside the hulls, where nobody sees them, yet 2,847 of them moved. Now a man rests if planks lie between him and the camera, and between him and any light that could throw his shadow into the picture. Nobody marks rooms: rays through the ship's own finest triangles say how far one sees from each half metre where a man stands, so an open hatch or gun port counts as what it is.

| Camera, larger ships | Men who moved | Now |
|---|---|---|
| Beside a ship | 799 | 132 |
| On deck, a hatch in view | 2,847 | 806 |
| From a man's eyes, last of six pictures | 1,735 | 438 |

- [The pictures are the same](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/speed/men-behind-planks.jpg) (left before, right now) but for a few hundred dots of sea and rain, no more than differ anyway. The men seen down the hatch are there in both.
- **What it can miss:** in 18,000 looks from outside at men below deck, 499 truly showed some part of a man. 4 of those were missed: a sliver of him, through a small opening far from him.
- Until a man's place is worked out, beside the pictures, he moves. A place lasts, and all ships of one model share it.
- **It was far too slow at first:** on the Mac 2,527 of 3,200 men still moved at the start and 1,625 after 77 seconds. The larger ships need 2,281 places, because `--stretch` gives each ship files of its own, so nothing is shared. One place took 55 ms, and each batch waited for the next picture. Now it takes 23 ms with the same answers (boxes around the triangles are chosen by how much work they leave a ray), on threads of its own that never wait, half of all cores, and everyone aboard is asked for as soon as a ship is loaded. All 2,281 took 27 seconds here on two threads, with the card's work on the same four cores. **Not timed on the Mac yet.**
- It doesn't hold while a lamp shines, like the rule for men outside the view.

**No meshes for men nobody sees** (`choose_levels` in `models.rs`). Bevy went on keeping boxes and visibility for every mesh of a hidden man. Now they are all put aside, and are back in the picture in which he comes into sight, at the detail level for where he is by then.

**On the Mac** ([job 79](https://github.com/SAAF1/Game-engine/tree/mac/speed-results/docs/mac-speed-hour/79-big-ships-and-men-out-of-sight-rest)), larger ships: 62 ms a picture (46 to 73, fewer men move as the test goes on) against 88, main thread 47 against 62, card 27 against 34. Resting behind planks saves 10 to 31 of that, putting meshes aside 1.4 to 1.8. The ordinary four ships: 19.3 against 19.7, about the same. There resting saves 0.3 to 0.4, and putting meshes aside looks 0.7 to 1.2 slower, not understood yet.

**Only the bones that a mesh hangs on** (`skins.rs`). A man's file gives each of his meshes all 60 bones. The finest man has 18 meshes, so 1,080 matrices a picture, of which 134 are used. Now each mesh keeps only its own and its vertices are renumbered when the file loads. Middle of 20 pictures of `battle_four_ships` here:

| | All bones | Only its own |
|---|---|---|
| `extract_skins` | 1.71 ms | 0.89 |
| `prepare_skins` | 0.81 | 0.31 |

Films from the deck before and after differ less than two films of the same program do. `--mac-test h` has a line for it, **not run on the Mac yet**.

### Where the time still goes, and one batch of savings (28 December)
**On the Mac before this batch** (job 83, `Max` at 2560×1440, milliseconds, frame / card):

| Scene | Everything | 100 men | No men |
|---|---|---|---|
| Four 57 m ships, 3,200 men (62 before) | 35.3 / 26.8 | 26.6 / 22.2 | 25.5 / 20.2 |
| Four ordinary ships, 400 men | 19.4 / 19.1 | 19.0 / 17.3 | 18.6 / 17.3 |
| The same, drawn tiny | 14.8 / 14.8 | – | 11.6 / 11.4 |

- **Bones:** keeping only those used saves 3.5 of the frame on the large ships, 0.4 on the ordinary ones.
- **Shown on the screen,** one ship: 77% of pictures come after one step of 16.7 ms and 23% after two. Not waiting for the screen: 18.2 in the middle, the slowest 1% from 27.6.
- **Don't trust the split of the tiny picture:** the card starts "depth and normals" while still in "choosing, shadows", so time moves between the two. Added up, men take about 1.1 there, not 2.7, and the sea 1.2, not 2.8. Men take another 2.1 in the main pass.
- **Coarsest men** save only 1.4 of the 3.4 that men cost the card, so more than half of it isn't triangles.

**What makes the large ships slow without any men:** the render thread prepares for 17 ms, against 4 to 5.5 on ordinary ships. In a trace here most of that was Bevy preparing for the card to put meshes into groups. It does so once for each surface, in each pass and each shadow map, and each large ship has surfaces of its own.

| Change | Way back | What is known so far |
|---|---|---|
| The processor groups what is drawn (`draws.rs`) | `--mac-test x` | Large ships **here**: preparing takes 12 ms, not 24 to 41. The card's share isn't known |
| The sea's points beyond 54 m may be 0.95 pixels off in a wide view, not 0.65 (`view_grid.rs`). Spyglasses stay as they were | `x` | Only the Mac can say |
| Loose water that lies level isn't evened out | `i` | Only the Mac can say |
| Froth on deck has only the largest ripples and mirrors no sails | `i` | Only the Mac can say |
| Joints of hidden men are put aside | `x` | See below |
| Men below deck on other ships need more than a few dots or a shadow to count as seen | `x` | See below |

**Built but off,** because each needs a number first. Above zero in `x` is what it would save:
- **Glow of half the height.** No visible difference under clouds. Glints in the sun could flicker, not tried.
- **Beads at a third of the size** was there already (`i`).

[Before on the left, now on the right](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/speed/batch-28-before-left-after-right.jpg): single dots of sea and froth differ, nothing else.

**After it** (job 87, milliseconds, frame / main thread / card, 2560×1440, 44% of the dots drawn):

| Scene | Before | After |
|---|---|---|
| Four ordinary ships, 400 men | 19.4 / – / 19.1 | 17.8 / 11.7 / 17.8 |
| Four 57 m ships, 3,200 men | 35.3 / – / 26.8 | 30.4 / 27.0 / 23.2 |

- **Men's coarser levels from 1.4 times the size** saved another 3.0 / – / 2.3 on the large ships. At 1440 lines nothing can be told apart at real size from `man`, and from `deck` only a small sleeve fold on one man, so it is on now ([before left, after right](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/speed/men-coarser-before-left-after-right.jpg)). Way back: `x`.
- **Glow of half the height** saves the card 0.9 and the frame nothing, so it stays off. Shadows cost the frame nothing.
- **The windows of jobs 87 and 88 drew every dot,** because their lines had no `--share`. With 44% a window is as fast as the test: 17.8 (job 89). A window for people and `--pace` now take 44% by themselves, and the line `picture:` in each report says how many dots the cameras really draw.
- **Full screen, 3456×2168:** 25.4 with 44%, against 17.8 in the window (job 89). So a window for people now draws no more dots than 2560×1440 has, and a Mac's screen stretches the picture (`cinema/most_dots.rs`, in a benchmark `--capped`). **Not run on a Mac yet.** On other systems only the scene gets fewer dots.

**Tried and taken out:** men are kept moving a little outside the view. A narrower margin, and none for shadows that are too far to be drawn, changed nothing (803 and 782 men moved).

**Men nobody can see,** added the same day. Counted from the deck in the large battle, 806 of 3,200 men moved, but only 320 of them stand on open deck. The others:

| Below deck | Men | Now |
|---|---|---|
| Other ships, only because sunlight gets to them, so that they throw a shadow in there | 231 | Left out while a metre is less than 40 dots |
| Other ships, through a port or hatch | 108 | 58. Left out if less than 8 dots of them can show (at 1440 lines; a spyglass brings them back) |
| Own ship, down the hatch or by sunlight | 147 | As before. Looking exactly who shows down there is a job of its own |

So 525 move, not 806. And whoever is hidden has his sixty joints put aside, because Bevy goes through every joint there is in each picture, moving or not (`character/aside.rs`). He gets them back in the same picture in which he comes into sight. Both have a line in `--mac-test x`. What that saves is **not known**: here the joints took 22 to 35 ms in lines that don't touch them, so only the Mac can say. Pictures from the deck before and after differ no more than two runs of the old program do.

**Left out, each more than an hour:** far men as one mesh with few bones, drawn together; `aboard_film.wesl` inside the ships' own shader; the large ships' surfaces shared among ships.

**Not measured on a real card yet.** Lines for the Mac:

```
scenarios/battle_four_ships.scenario.ron --stretch 1.78 --people-each 800 --quality medium --mirror --size 2560x1440 --minutes 9 --mac-test x
scenarios/battle_four_ships.scenario.ron --quality medium --mirror --size 2560x1440 --minutes 9 --mac-test x
scenarios/storm_loose.scenario.ron --from 66 --quality medium --mirror --size 2560x1440 --minutes 9 --mac-test i
```

## Pictures of 17 to 22 ms on a 120 Hz screen
A proposal. Only the switch to measure it is built. The question: the hatch in `storm_loose` takes 17.5 ms a picture in the benchmark, which doesn't wait for the screen, but the filmed game showed 39.

**What there is on macOS**, read in the pinned sources (Bevy 0.20.1, wgpu-hal 30.0.2):

| | What it does |
|---|---|
| Waiting (`Fifo`) | Bevy's default, so what the game uses. A picture appears at a step of the screen, every 8.3 ms. |
| Not waiting (`Immediate`) | The only other mode on Metal (`metal/adapter.rs`). It switches `displaySyncEnabled` off. The benchmark uses it, through `AutoNoVsync` (`view.rs`). |
| `Mailbox` | Doesn't exist on Metal. |
| `desired_maximum_frame_latency` | 2 by default, and Metal takes 1 or 2. It means three pictures in turn, the most there are. 1 would show input sooner, but leave less room for a late picture. |
| Variable refresh | wgpu has nothing for it: it hands a picture over without a time. Apple's own way, `presentDrawable:afterMinimumDuration:`, needs a changed wgpu. [Apple says](https://developer.apple.com/videos/play/wwdc2021/10147/) that Adaptive-Sync screens need a full-screen window, and says nothing there about a MacBook's own screen. |

**What follows, worked out and not measured.** With three pictures in turn, waiting shouldn't cost much on average: pictures of 17.5 ms should still come about 57 times a second. But they would be uneven, most after 16.7 ms and some after 25. At 22 ms about a third come after 16.7 and the rest after 25. So waiting alone doesn't explain 39 ms. The recording may, or a main and a render thread that hold each other up. Nobody knows yet.

**Recommendation: keep waiting for the screen, with 2, and get pictures under 16.7 ms.** Then each one lasts exactly two steps, which looks calmer than a mix. Not waiting may tear in full screen; whether it does in a window I couldn't find out. A changed wgpu only pays if the measurement below shows that evenness is the problem.

**To measure first**, the hatch in `storm_loose`, a minute each and **without recording**. The switch is `eng-view --pace` (`bench/pace.rs`). Its last line gives the middle, the slowest 1 % and how many pictures took 1, 2, 3, 4 or more steps of the screen. **Not run on the Mac yet;** here only that it runs and writes its line.
```
scenarios/storm_loose.scenario.ron --from 40 --camera hatch --quality medium --mirror --share 0.667 --size 2560x1440 --seconds 60 --pace --wait-for-screen
scenarios/storm_loose.scenario.ron --from 40 --camera hatch --quality medium --mirror --share 0.667 --size 2560x1440 --seconds 60 --pace
scenarios/storm_loose.scenario.ron --from 40 --camera hatch --quality medium --mirror --share 0.46 --seconds 60 --pace --wait-for-screen --full-screen
scenarios/storm_loose.scenario.ron --from 40 --camera hatch --quality medium --mirror --share 0.46 --seconds 60 --pace --full-screen
```
- If line 1 shows about 17.5, the 39 came from recording. Line 2 says what waiting costs in a window.
- If line 3 is more even than line 1, the game should start in full screen. In line 4, look for tearing.
- Full screen is 3456 x 2234 on this Mac. `--share 0.46` draws as many pixels there as 0.667 does in the window (1.63 and 1.64 million), but the last steps still run at the screen's full size. So compare 1 with 2 and 3 with 4 for the time, and window with full screen only for evenness.
- Steps are counted from one picture handed over to the next. When the screen really showed it, wgpu doesn't tell.

The Mac could also print the shortest and longest time that its screen allows (`NSScreen.minimumRefreshInterval` and `maximumRefreshInterval`), which isn't built. If they are equal, there is no variable refresh to use.

## Fourteenth round, and every idea read again
`@saaf1`, 2026-12-27: go through all of Gemini's ideas again with what we know now. Its [fourteenth round](https://github.com/SAAF1/Game-engine/blob/gemini/speed-brainstorm/docs/research/speed-brainstorm/ROUND14.md) and the sixteen files before it were read in full by three readers, each with the Mac's numbers beside them. Claims about our code were checked in `night/speed` (3def1d62).

**First, what the newest numbers say** (Mac job 14, `battle_four_ships`, wet, 30.9 ms for the picture, 28.8 for the card):

| | Card | Picture |
|---|---|---|
| A quarter of the pixels (1280×720) | 6.5 less | 7.9 less |
| 1 man, not 400 | 3.9 less | 4.6 less |
| No shadows at all | 2.0 less | 4.3 less |
| 1 ship drawn, not 4 | 1.4 less | 0.9 less |

So with four ships **about 20 of the card's 29 ms have nothing to do with pixels** (6.5 is three quarters of what pixels cost, so all pixels cost about 9). They go to points and triangles, or to work done for each of them: the sea's and the men's. Ideas that make a pixel cheaper can't win more than that 9. Leaving out three ships saves next to nothing, because that line only hides them: the sea stays fine around all four.

**Counted since:** this scene's sea has 330,000 corners, 187,000 without ships. So the limit of 1.83 million isn't reached, and the number of corners alone doesn't explain what ships add. Each corner near a far ship added up all waves six times; since 8c697dc5 once. **On the Mac (job 15): 30.8 → 26.4 ms for the picture, 29.1 → 24.6 for the card;** the depth pass, where the sea is, 8.1 → 5.3. So most of what ships added was that. The sea still costs 4.3 here against about 2 with two ships, so finer patches for each ship may still pay. The cheaper joining of pictures changed nothing: 5.2 ms before and after.

**What deserves more than we gave it, best first.** "At most" is what we measured for that part; all of it is never won.

| Idea | From | What it hits | At most | First test |
|---|---|---|---|---|
| **Overcast shade from the map of roofs.** Under clouds the only light that casts shadows is one we made up, straight overhead. It asks "is there a deck above me?", and `cinema/roofs.rs` has stored that for the rain already | 2, 4, 5, 10, 14. All three readers put it first | Shadows in every storm and battle | 2 ms of the card, 4.3 of the picture | Light times the roof map, no shadow maps; look at the open deck, below deck and a man's feet |
| **Men played from a stored table of poses,** each with his own height, coat and hat | 4, 6, 12, 14 | Men, 4 to 5 ms with 400; main thread, 3 ms; and all men looking alike | 4.6 ms | 400 men without bones: what is left is the ceiling |
| **A list of flat sails for wet decks to mirror** | 1, and our readers | The mirror on wet wood finds only what is on the screen and fades out from 8 to 20 m (`gleam.wesl`), so it can **never** show a sail | Looks. Perhaps part of 1.3 to 2.1 ms | One ship, ten rectangles |
| **Moving water kept fresher** when pictures are joined | 13 | Smeared water. Near a shore the sea isn't marked as restless at all | Looks | Mark it there too, `MOST_ON_WATER` 1.5 → 0.5, a clip |
| **Fine ripples and single glints added after joining,** at full size | 1, 11, 13, SWINGS 5 | Smeared water; glitter as a white sheet | Looks; costs a little | A clip with and without |
| **Wood's color at its sources** | 14 | Too orange and clean. "Silver" wood is peach, wet wood is raised to a power, spars are tinted twice | Looks, free | Change the values; four skies, dry and wet |
| **Crests that break in open water,** with the shore's curl on the steepest ones | 6, 7, 12 | The storm never breaks | Looks; costs a little | One curl on one crest |

**Simpler men far away: four ships 26.8 → 24.1 ms** ([job 16](https://github.com/SAAF1/Game-engine/tree/mac/speed-results/docs/mac-speed-hour/16-simpler-far-men), c4ebf283, same run, 400 men; the card 25.4 → 24.1, the main thread 13.2 → 11.3). All 400 men together now cost 1.3 of the picture and 1.9 of the card. **So men from stored poses are worth 1.3 ms at most for now, not 4.6: not next.** They come back when the card gets below the main thread's 11 ms, or with thousands of men. What is left with four ships: main pass 9.7, end 5.2, choosing and shadows 4.8, depth 4.0. Two ships, 100 men: 22.1.

**The end of the picture is now the largest single part: 5 ms in every scene** ([job 15](https://github.com/SAAF1/Game-engine/tree/mac/speed-results/docs/mac-speed-hour/15-cheaper-noise-joining-far-water), 8c697dc5). Calm sea, one ship: 15.5 in all, and even with everything before the end drawn as a tiny picture still 9.2, of which 5.2 are the end, 2.1 shadows and choosing, 1.2 the main pass. So the end depends only on the size of the screen. Taken away one at a time, rain is worth 1.2 to 1.9, glow under 1, the empty pass nothing to speak of. Rain, wet mirror, haze, glow, tones, sharpness and the empty pass **all together: 4.2 ms with two ships, 5.9 in the breeze** (job 13). A chain of full-size steps, each cheap, each reading and writing the whole picture. So: **one shader that joins, adds haze and rain, sets tones and sharpens, and writes the screen once.** At most 4 to 6 ms, in every scene.

**The end of the picture taken apart in the breeze** (job 16 part 5, c4ebf283, one round, so about ±0.5): everything 17.5 ms. Saved from the picture without: joining small pictures 2.3, rain 2.0, the wet mirror 1.8, glow 0.8, tones 0.7, the empty pass 0.4, haze 0.3; all of them 6.5; and nothing built up to full size 8.4. Joining first, then rain: they go into one pass.

**The card gives no times** in the battle with this same test (job 15 part 3, job 16 part 4), from the first line on. Found by the AI on the Mac ([its notes](https://github.com/SAAF1/Game-engine/blob/mac/speed-results/docs/mac-speed-hour/notes.txt)): the graphics card hangs twice within half a second, about a second after the first pictures, and then macOS ignores all further work. At least eight good runs had one such hang, so it is probably older than this branch and can freeze the viewer too. Job 18 part 3 (four ships) froze too. **Main suspect:** the first ten pictures draw the whole sea with the spyglass's slow shader, so that it is ready before anyone zooms in (`SPYGLASS_FIRST` in `water/mod.rs`). Four hangs with an exact time (job 15 and 16) lie within those ten pictures, two more (job 17) are in the same second, and only rough seas hang, where that shader takes most steps. **Not proven:** [job 19](https://github.com/SAAF1/Game-engine/tree/mac/speed-results/docs/mac-speed-hour/19-does-the-card-still-hang) (537a352b) started two ships and the storm nine times the old way and nine times the new way, and nothing hung either way. What it does show: the old way's first picture takes the card 330 to 422 ms every time, the new way never has one. Perhaps the hang needs shaders that macOS hasn't prepared yet; to test that, each start must get new ones. Nothing from `night/speed` is merged before this is settled.

**What hangs the card: rays over the whole picture** ([jobs 19 to 23](https://github.com/SAAF1/Game-engine/tree/mac/speed-results/docs/mac-speed-hour), macOS's own log). The first ten pictures traced the whole sea, to have the spyglass's shader ready. That old way hung in 4 of 33 starts, and once for good. Since 537a352b nothing of it is on the screen: no hang in 33 starts and 6 longer runs, also when it goes first (job 23). By chance alone that would come out about 1 time in 20. Job 22 fits: a storm **through the spyglass**, which still uses rays, takes 304 ms a picture (card 269: depth and normals 153, main pass 100) and hung once while measuring. Zooming in with the viewer gets there too. So the lens needs the mesh before anyone gets a new version.

**Job 18** (0d4929f7, frame / card, 2560 × 1440): sunset 18.4 / 17.0 ms (20.2 in job 13), storm with one ship 19.2 / 18.0 ms (24.8 in job 13). Each last step by itself is quicker than one step here too, by 1.4 and 0.7 ms.

**Overcast without shadow maps: four ships 24.1 → 21.2 ms, two ships 22.1 → 19.5, breeze 17.5 → 16.4, calm 15.5 → 14.4** ([job 17](https://github.com/SAAF1/Game-engine/tree/mac/speed-results/docs/mac-speed-hour/17-one-last-step), 0d4929f7, 2560×1440 at `Medium`, all six parts valid). Taking the savings back one at a time in the same run, in ms of the frame, the middle of three rounds:
| | Four ships | Two ships | Breeze | Calm |
|---|---|---|---|---|
| Shadow maps for the light from above | **+5.0** | **+2.6** | **+1.7** | **+1.6** |
| Glow, tones and sharpness each in a step of its own, as before | -0.8 | -1.2 | -0.5 | -0.5 |
| No light from above at all | -1.0 | -0.9 | -0.6 | -0.2 |

So the shadow maps were the saving. One last step instead of several moves about a quarter of the bytes and the card works 0.4 to 1.2 ms less, but pictures come *later* in all four scenes. **Bytes are not what limits the end of the picture.** The several steps came back in c11d93f5; there the difference is 0.1 to 0.4 ms, which is noise (job 22). Dropped. Still to do for the light without shadows: closed rooms below deck.

**Everything joined in one version** ([job 24](https://github.com/SAAF1/Game-engine/tree/mac/speed-results/docs/mac-speed-hour/24-everything-joined), e58d8c4e, 2560 x 1440, medium, one round each): four ships with a wet deck 21.8 ms, two ships 18.8, flat calm 14.9, sunset by the shore 18.1, storm 19.6. Joining cost nothing that can be measured. **A storm by the shore takes 31.1 ms**, measured for the first time, about 10 of them the sea: where something fixed stands in the water the sea is still the old coarse mesh with every hidden pixel colored too. The sunset pays 6 ms for that, open water 1 to 3. So the new mesh over ground comes next, right after the spyglass. The breeze ended early: Bevy set up the window again while pictures were still being sent to the card, and quit. Uploads go first now.

**The breeze again, with crews that differ** ([job 25](https://github.com/SAAF1/Game-engine/tree/mac/speed-results/docs/mac-speed-hour/25-new-crew-and-breeze-again), same settings): breeze 16.9 ms, breeze from above 20.8 (27 to 31 before), four ships 22.3 (21.8 in job 24, about the usual difference between runs). None of three starts of the breeze quit. **The storm by the shore starts at 24 ms and is at 32 to 34 after half a minute, for good.** Other scenes right after it were as quick as ever, so it's the scene and not heat. **Without rain the end of the picture takes 3.5 ms instead of 5.0,** in open water only. Job 26 shows what that is: the grey of far rain 0.5 to 0.9 ms and the falling drops 0.6 to 0.8, both drawn over the whole picture while it is joined. Not the mirror on wet decks, as first thought.

**The spyglass is eight times as fast** ([job 27](https://github.com/SAAF1/Game-engine/tree/mac/speed-results/docs/mac-speed-hour/27-spyglass-on-the-mesh)): storm through a lens of 5 degrees 38 ms, 304 before, and nothing hung. Without the sea 19. The sea's 19 are mostly working out and drawing its corners. The lens of 15 degrees wasn't measured: the viewer quit at the start.

**Job 28, the spyglass of 15°:** 30.0 ms. Of it 11.6 ms are in the first mark ("choosing what to draw, shadows") and stay there without shadows and without the sea. The lens of 5° has the same 11.5 ms. Most likely the kept waves are worked out even when no sea is drawn, so "without the sea" has hidden that cost. In ordinary views that mark is 3.0 ms in a storm and 0.9 in a calm. Speed looks into it.

**The crash at the start is fixed** (jobs 28 and 29): 34 starts out of 34 ended well, half of them in breeze and the wide spyglass, which had quit with "Failed to wait for GPU to come idle".

**Spray off the crests costs nothing one can measure** ([job 26](https://github.com/SAAF1/Game-engine/tree/mac/speed-results/docs/mac-speed-hour/26-spray-off-the-crests)): storm 19.6 ms (19.6 before), four ships 22.4 (22.3), breeze 16.9 (16.9).

**Round 16 of Gemini** ([texts](https://github.com/SAAF1/Game-engine/tree/gemini/round-16/docs/research/round16)):
- **Smoke of a battle,** the design to start from when the ocean is done: up to 512 soft pictures of smoke, lit from six sides, for the first 4 seconds; then a map of 256 x 256 of drifting haze with two heights, moved by the wind; and a small box of haze round the eye for when he stands in it. Drawn at half size, with a limit for each part of the picture. It takes plain inputs: where, how much, how fast, how hot, what color, how long. **One change:** it drops the soft pictures beyond 350 m, and ships fight at that distance. A simpler puff must stay there. Its 2 ms is a guess.
- **Spyglass:** 300,000 to 550,000 points should do, if rings are laid only where the picture is. Also a list of what stops too near for a lens: the mirror at 3 km, water on hulls at 300 m, roofs at 70 m. With the speed thread.
- **Mistakes in the code:** nine, sent to the threads to be checked.

**Round 15 of Gemini** ([texts](https://github.com/SAAF1/Game-engine/tree/gemini/round-15/docs/research/round15), [parts](https://github.com/SAAF1/Game-engine/tree/gemini/pictures/docs/research/pictures/f)), checked against the code:
- **Bugs in the night branches:** of nine, one is wrong (the "certain" crash of an empty table: `encase` always writes one element) and one was fixed already. Real, and sent to the threads: looking up from under water uses the wrong side of the surface, a loop in `corners.rs` without an end for very odd windows, roughness counted twice where kept waves are missing, and at the shore a `smoothstep` of no width and light below zero.
- **The end of the picture:** a careful count of bytes, promising 519 → 110 MB for each picture. Job 17 says bytes aren't the limit there, so not next.
- **Four hundred men:** stored poses again, worth 1.3 ms at most (job 16), so not now. Its order of what tells men apart at 30 m is used: light and dark clothes first, then hats and height, then not moving in step.
- **What was forgotten:** in [the outline of Milestones 4 to 6](specs/OUTLINE-M4-M6.md#holes-found).
- **Parts:** smoke in 64 steps lit from six sides, gunfire in 16, foam in four ages that wear into each other, oak dry and wet. Smoke and gunfire are good enough to start the fighting with. All made by its own code, so free of rights.

**Overcast, tried in pictures:** [with the overhead light above, without it below](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/lead/overcast-overhead-light-above-without-below.jpg) (`m2_overcast`, `overhead_lux` 3500 and 0). On deck and from outside the two are nearly the same: without it the deck is a little darker and the soft shade under the shrouds and the man is gone. A closed deck below wasn't looked at. So the shadow maps can go in overcast, and little has to be put back.

**To build in from the start of the fighting:**
- Everything that flies (spray, splinters, sparks) is one kind of thing: when, where, how fast, how large, what. The card works out its flight.
- Smoke, fire and mist go into one small picture like the rain's. Each puff is stored lit from several sides, so a flash costs next to nothing.
- Flashes are a short list of our own numbers, not Bevy's lamps: one lamp today makes every unseen man move again (`place_things` in `scene.rs`).
- A shot-away plank is one bit. The points of that plank fold away before drawing, so no pixel has to be thrown out, and the roof map gets a hole there too: light, rain and water then follow by themselves.
- That map is worth widening: wet, burnt, holed and shaded, one picture for each ship.

**Wrong or dead in round 14:** the mist is not drawn at full size; the noise is no longer worked out 192 times a pixel; there are three shadow maps and a fourth only near a man; throwing sea pixels out (`discard`) costs 0.2 to 1 ms and isn't the culprit. From before: the far world as a picture, waves worked out less often, shadow maps drawn in turns, fewer shadow samples, all timed and next to nothing; rate maps and tile memory can't be reached from here.

**The pictures** ([78 of them](https://github.com/SAAF1/Game-engine/tree/gemini/pictures/docs/research/pictures), all invented) give targets: the same grey sea in five weathers, our own pictures improved one step at a time, and usable patterns for foam in four ages, smoke, spray and wood. What they show and ours lacks: water is dark, foam is mostly grey and full of holes, every slope has ripples of a few centimetres, wet wood is dark and mirrors the sails, and smoke glows orange from inside.

## Nineteenth round: what a ship costs, checked in the code
[Gemini's list](research/round19/1-what-a-ship-costs.md) says where the 7 to 9 ms of "ships, things, sea and sky" go that stay without a sea.

**Which column a pass lands in** (`gputime.rs`):

| Column | What it holds |
|---|---|
| Shadows, or depth | also the waves worked out for the mesh |
| Corner shading and mirror | since 2026-12-28 really both. Before, most of their time landed one column further on, in "ships, things, sea and sky", though not in every run |
| Ships, things, sea and sky | also gleam (what wet things mirror), haze, the wet film, spray, hair and glass |
| Glow, tones, smooth edges | also far rain, joining the pictures, and the finish |

So **these two columns can't be compared with runs from before that day**, only their sum.

| Its number | In the code | Done |
|---|---|---|
| 4, corner shading | Right: wrong column, and it ran for sea and sky, which never show it | Both are skipped. "corner shading on sea and sky too" times it |
| 2, haze | Right: the sky's color at the horizon was worked out up to three times. It also blended nothing over near things and most of the sky | Once, and pixels with less than 0.02% of haze are skipped. "haze also where nobody sees it" times it. Low clouds are untouched |
| 6, light under roofs | 0.38 to 0.75 ms is too much. The whole test for roofs takes about 0.2 ms ([job 22](https://github.com/SAAF1/Game-engine/tree/mac/speed-results/docs/mac-speed-hour/22-roofs-and-spyglass): 0.22 and 0.19, single rounds -0.64 to 0.63). The second lighting only runs where something is overhead | Nothing: a cheaper test could save a part of 0.2 ms, which can't be measured |
| 7, rings of drops | They already end where a pixel is 3 cm wide. The small ones can't be seen from 1.8 cm on, but that is about 26 m away at the Mac's size, farther than one's own deck reaches | Nothing. Built, and taken out again unmeasured |

No saving here was timed on a real graphics card yet.

## Twentieth round: playing at full screen
At 3456×1944 glow, tones, smooth edges and sharpness take 5.4 to 5.5 ms, whatever share of the dots is drawn ([job 39](https://github.com/SAAF1/Game-engine/tree/mac/speed-results/docs/mac-speed-hour)).

- **Fewer full-size steps** (`--last-steps`): `apart` has five (joining, glow, tones, sharpness, copy), `in-join` three, `to-screen` two. One is not possible, because sharpness needs the finished colors of the pixels around it. Glow is made from the last joined picture and so comes one picture late.
- **Measure whole frames.** Straight to the screen, waiting for the screen lands in the last mark. An interface drawn on the same camera would be lost with `to-screen`; there is none yet.
- **Bench:** parts R (`in-join`) and S (`to-screen`).
- **Stepped ropes at 25% of the dots** came from far rain, not from the pattern of shifts. The [table of the night task](../collab/tasks/TASK-night-water.md) has numbers and pictures. With every dot drawn, far rain still eats a little of their edges.

## What multiplies, what overlaps
- **Ideas 3, 4, 5, 8 and 9 shrink when idea 1 is in.** At half size, 8 ms of noise are 2 ms, and only those 2 can still be saved.
- **Ideas 2 and 7 don't shrink with pixels.** Idea 1 alone can't get below about 20 ms. So **do 1 and 2 first**.
- The two halves multiply inside themselves: fewer pixels × cheaper pixels, and fewer triangles × fewer maps.

| All estimates, ms | Now | Two thirds | Half | Half, everything goes well |
|---|---|---|---|---|
| Doesn't grow with pixels (2, 4, 7) | 20 | 7 | 7 | 5 |
| Grows with pixels (3, 4, 5, 8, 9: about 0.55 left) | 31 | 7.5 | 4.5 | 3.5 |
| MetalFX and full-size finishing | in the above | 2.5 | 2.5 | 1.5 |
| Smoke, rain, waves on deck (new) | – | 3 | 3 | 2 |
| **Drawn picture** | **51** | **20** | **17** | **12** |
| **Pictures drawn a second** | **20** | **50** | **59** | **83** |

- **Drawn: about 2.5 to 3 times as many, with more on screen than today.** Allow 14 to 27 ms, because the split into 31 and 20 is weak. The 60 is within reach, but only if most of this works. It isn't safe.
- **Shown:** at best 80 to 100 a second with idea 10, if it costs 3 ms or less. If it costs 10, leave it out. The hand still feels the drawn number, minus the delay.
- **10 times drawn is 5 ms. These numbers don't give it for the whole picture.** The parts nobody has made cheap yet, such as 7 ms of fixed work and 2.5 ms of finishing, are already more than that.
- **Single parts do reach 10 times or more:** wave sums per pixel (112 to a few reads), shadow triangles per man (30 times fewer), corner samples per shown pixel (54 to about 1 or 2). So the scene can grow much more than the time shrinks: with 2 and animated pictures for far men, several hundred should cost what 100 do now.
- **The processor comes next.** At 16.7 ms it must also be ready, and it was never timed with 100 men and 500 draws.

**Order:** time the parts at `Max` → `Ultra` against `High` → 1 at two thirds → 2 → 3 → 5 → 4 → 6 with the smoke → 7, 8, 9 → size that follows the load → 10.

## What the chip does badly and we do today
Paths are in `crates/eng-bevy/src/` unless they start with `bevy_`. Those are in the pinned 0.20.1.

| What | Where | Why it hurts |
|---|---|---|
| Sea writes its own depth (open sea, spyglass) | `water/water.wesl:1558`, `1760`, `1812` | The shader has to run [before the chip knows what is hidden](https://developer.apple.com/documentation/metal/calculating-primitive-visibility-using-depth-testing.md). Water behind the hull is paid for |
| Sea throws pixels away | `water/water.wesl:1591`, `1601`, `1776`, `1788`; also `water/film.wesl:62`, `102`, `character/hair.wesl:27`, `strand.wesl:70` | Same. Bevy does draw these after solid things, [as Apple asks](https://developer.apple.com/videos/play/wwdc2020/10632/). Measured on the sea: no gain without it |
| The ray to the water is followed twice (open sea) | trace calls in both `fragment`s, `water/water.wesl:1563` and `1765` | Up to 600 steps each (`577`). The second could start from the stored depth |
| About 112 waves per point and per pixel (with a shore) | `water/water.wesl:273`, `1081` | Pure maths, the largest avoidable part of the sea |
| Haze is a pass of its own | `cinema/haze.rs:198` | Whole picture out to memory and back |
| Drizzle is another one, at full size | `cinema/haze.rs:191`, `haze.wesl:69` | Same, plus 45 depth compares per pixel |
| Depth is always stored | `bevy_core_pipeline` `main_opaque_pass_3d_node.rs`, `main_transparent_pass_3d_node.rs` (`StoreOp::Store`) | 14.7 MB per pass that nobody reads after the last one. The mirror does it right (`water/mirror.rs:382`) |
| No 16-bit numbers | every `.wesl` | More registers, so fewer pixels at once |
| Up to 32 corner hashes per noise call (4 sizes of 8), many calls per pixel | `surface/surface.wesl:45`, `53` | Texture units idle while the maths units are full |
| 54 corner samples per pixel, at full size | `bevy_pbr` `ssao/mod.rs:155` | Texture reads across the whole picture |
| 10,000 triangles per man in far maps | `models.rs:69` | All points are worked out and sorted into tiles before anything is drawn |
| The mirror draws mesh by mesh, without leaving out what it can't see | `water/mirror.rs:382` | Points for nothing, and one draw each |

Not reachable from our shaders today: a promise to the chip that written depth only goes one way (naga doesn't write it for Metal), tile shaders and rate maps (not in wgpu). Memory that exists only inside a tile is reachable (`TRANSIENT_ATTACHMENT`).

## Not known
- What MetalFX costs on an M1 Pro, for scaling and for in-between pictures. Decides ideas 1 and 10.
- What each part costs in "Everything, Max". Apple's chips only let us time whole passes, and timing makes them wait for each other.
- Whether `bevy_metalfx` 0.5.0 runs with our mirror, water and an M1 Pro. An [earlier review](../collab/messages/2026-12-25-gemini-brig-lookdev-and-review.md) says that it is made for Bevy 0.20.
- What `view_grid` costs on a Mac: up to 1.4 million points × 112 waves, twice per picture.

## From the list of 500 ideas (PR #155)
**Newer:** the [sorted list](./research/efficiency-500-sorted.md) of all 500, and [SAVINGS.md](./SAVINGS.md), the best ones by part of the engine. Where they differ from this section, they win.

All 500 index rows and about 35 full entries were read and checked against the code, by reading only. **Every gain here is a guess**, in ms of the graphics card unless it says otherwise. E-numbers are those of the PR. Paths are inside `crates/eng-bevy/src/` unless they start with a crate.

**What to expect:** together perhaps 4–10 of the 37.5 ms below deck. That is not 60 pictures a second. Without rooms, lamps, beams, fog, cloud shadows and rain, below deck still takes 17.5 ms and the deck at night 18.2 ([job 101](https://github.com/SAAF1/Game-engine/tree/mac/speed-results/docs/mac-speed-hour/101-closed-walls)), so the plain picture must get cheaper too.

### Small bugs first
| What | Where | Gain |
|---|---|---|
| **Fixed, not timed yet:** overcast kept detail levels for shadow maps that aren't drawn (E251) | `models.rs:411` | 0.5–2 of the processor in the huge battle |
| **Fixed, not timed yet:** dust was searched for behind the wall (E228) | `cinema/beams.wesl:193-208` | 0.3–1 below deck |
| `Foley::listen` compares everybody with everybody (E458) | `crates/eng-audio/src/foley.rs:124-127` | None today; fix before crowds make sounds |
| `Low` draws 100% of the pixels, `Medium` 44% (E351) | `cinema/mod.rs:535` | None at the best quality |

### Then build, in this order
1. **Ask for a lamp's shadow only where its light can arrive** (near E078): within its reach, on surfaces that face it. **Built, not timed yet.** Then try 4 reads, not 8. `cinema/shadows.wesl`, ~10 lines. **1–3.** Check sails and skin.
2. **Draw lamps' shadow maps less** (E079): redraw only if something near moved, and leave out other closed rooms. `lamps/turns.rs`, up to 200 lines. **1.5–3.** Time sides of 1024 (now), 512 and 256 first.
3. **Shade of clouds once per pixel in the sea too** (part of E107). `cloud_shade` keeps its last answer already; the sea asks at several places. `water/water.wesl`, ~15 lines, same picture. **Under 0.5.**
4. **Dust as small drawn specks** (E222), only if beams still cost over 2 ms after the bug fix. ~200 lines. **0.5–2.** Time beams without dust first.
5. **Ask for room light less often** (E004, E056). `cinema/box_fill.wesl:53`, `indoors/volume.wesl`, 30–80 lines. **1–2.** Can bring leaks back: check a closed room, a doorway and a hatch. Fix the test first (below).
6. **Log each step of the battle:** men, hulls, loose water, Jolt, how many are awake. ~40 lines. Decides 7, 8 and 10.
7. **Cheaper footing for walking men** (E402). `crates/eng-physics/src/character.rs`, ~60 lines. **10–20% of the men's time.**
8. **Walking men on several cores** (E406, E416). `crates/eng-physics/src/world.rs`, 300+ lines and a change to our copy of `oxijolt`, so ask first. **The men's part 2–3 times faster.** Runs must stay repeatable.
9. **Release settings** (E455): thin LTO, one codegen unit. **Built** (`cargo xtask package --dist`), not timed. Guess: **2–8% of the processor.**
10. **Loose water beside Jolt, not after it** (E405). `crates/eng-sim/src/sim.rs`, ~80 lines. **1–2 a step.** Recorded runs change once.

**Second round, asked of the author:** stored poses for far men (E301, since [measured and parked](./SAVINGS.md#people-as-they-are-drawn); people cost 12 ms of the frame with 3,200 men, job 87), far men stepped less often (E303), leaving out what thick smoke hides (E202), one way to shade smoke (E203), rain before enlarging (E001), the sea grid's sum in a wide view (E101), overcast roofs (E256).

### Refused
**No longer refused, now worth a test:** E054, E068, E103, E353, E354, E355, E404, E451, E468. The reasons below are the old ones.
- **MetalFX (E355):** idea 1 above; our own enlarging exists.
- **New systems for lamp shadows (E068, E092):** large; try 1 and 2 first. E068 was [tried since](./research/efficiency-500-sorted.md#the-speed-round-job-109): small.
- **Loose water at a third of the size (E151):** built; saves 0.56 (job 101).
- **Less in the sun's shadow maps (E077):** built; saves nothing.
- **The sun's shadow maps in turns (E071):** timed; next to nothing.
- **Corners at half size (E054):** idea 5 above; later, for below deck.
- **End steps in one (E365, E368):** tried in jobs 17 and 22, dropped.
- **One wave sum per column of a hull (E404):** hulls already run side by side; wait for the log.
- **The sea's own light formula (E103):** changes the look of the sea.
- **Depth without normals or motion (E353, E354):** the sea, corners and enlarging read them.
- **Threads kept alive (E468):** small; do it with 8.
- **Live bounce light with rays (E096, E097):** already refused in the light plan.
- **Visibility buffer, neural clouds, Koopman (E297, E047, E449):** research projects.
- **Taking detail away (E206, E385–E387):** against the best quality.
- **Small sound savings (E481–E500):** hundredths of a millisecond.
- **Running ahead in a steered game (E451):** it can't take input ahead of time.

### Two of our own measurements mislead (job 101)
- **"Without light for rooms" below deck, 16.8 ms, is not room light alone.** The switch also stops the eye from opening indoors, and that hides faint lamps and dust. Room light is probably 2–5 there (*guess*). The deck at night is cleaner: 4.99 card, 4.87 frame. **Fixed:** the test's switch now leaves eye, lamps and dust as they are (`IndoorLight::Unlit`).
- **"Without shadows", 16.1 below and 22.9 on deck, is too high.** The scene gets heavier late in each round, when a broadside throws 39,000 loose pieces of water. Against the line just before it, shadows cost about 10.6 and 10.5. **Fix:** stop before the broadside, or time the same seconds each time.

**Open question:** room light costs about ten times more per pixel on the ship than in [job 97](https://github.com/SAAF1/Game-engine/tree/mac/speed-results/docs/mac-speed-hour/97-room-light)'s small room. Try a coarser grid: the 3D picture is about 33 MB and may not fit the card's cache.
