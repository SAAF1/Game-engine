# One sky: clouds, fog and weather light

*Design study, 29 December 2026. What is built stands under "Steps". No new cost here was measured on the Mac.* *(MIT WGSL reference primitives before writing sky/cloud/fog shader math from scratch: [`vgpu.sh/primitives`](../RESOURCES.md#vgpushprimitives-104-mit-wgsl-shader-primitives-first-stop-shader-shelf) — `Sky-view LUT atmosphere`, `Adaptive cloud layer`, `Froxel volumetric fog`, `Aerial perspective volume`.)*

## In ten lines
1. The sky, haze, reflections and sunlight already come from one picture per hour. That is good, and we keep it.
2. But that sky stands still, clouds shade nothing, and the weather the game computes is never drawn.
3. **First we make cloud shadows drift** over sea, ships, haze and beams together. It is cheap and shows at once.
4. Then the sky itself moves, and one hour passes softly into the next.
5. Then **one coarse box of air** does fog banks, sunbeams, god rays and glows round lanterns, outdoors and in.
6. Then real clouds, **painted slowly into a sky dome** that everything reads. A shipped PlayStation 4 game does this.
7. They must beat our photographed skies in a blind comparison. If not, the moving photographs stay.
8. Last comes night: lanterns, moonlit clouds, lightning.
9. A first version costs about 1.4 to 2.7 ms more, and about 0.7 to 1.1 after tuning (guesses). Old effects go out in return.
10. Every step ends with pictures or a short film. We only go on if it looks better.

**Labels.** **M** = measured by us. **P** = published, on the hardware named. **G** = my guess. Code paths are in `crates/eng-bevy/src/` unless they start elsewhere.

**The machine.** M1 Pro, 16 graphics cores, 200 GB/s, 16 GB (P, Apple). Window 2560x1440, drawn at 1707x960 = 1.64 million dots. MetalFX isn't built in (`bin/eng-view.rs:118`), so nothing here relies on it. Our "medium" allows 200 draws and 512 MB (`look.rs:48-53`).

## 1. What we have today

| Part | How it reaches the screen | One system? |
|---|---|---|
| Sky | One cooked cube picture per hour, 1024² x 6 (`cinema/mod.rs:452`). Seven skies, 41 MB on disk | Yes |
| Sun or moon | One light, made when the look changes (`cinema/mod.rs:310-340`). Overcast has none, only a made-up light from above | Matches the sky, but never changes |
| Sky light, reflections | Smaller copies of the same picture (`:455`). Rooms read a 16x16x6 copy (`indoors/sky.rs:12`) | Yes |
| Haze | One step over the picture. Its color is the sky at the horizon (`cinema/haze.wesl:26,162`) | Yes in color, no in amount |
| Mist, low clouds | Thin layers inside the haze step (`haze.wesl:72,113`). Off at low quality (`cinema/mod.rs:508`) | No |
| Beams | 16 steps over 35 m, half size, sun only (`cinema/beams.wesl:28-29`) | No: no lamps, no clouds, no fog banks |
| Rain | Own step, with its own grey for far rain (`cinema/rain.wesl`) | Its amount comes from the look |
| Sea | Sky picture, mirror and sun shadows (`water/water.wesl:2162`, `water/mirror.rs`) | Yes |
| Spray, smoke, films | Each reads the haze formula itself (`cinema/through_air.wesl:28`) | Partly. Glass and hair get no haze |
| Exposure | One fixed value per hour. Opens up to 7 stops indoors (`indoors/mod.rs:490-496`) | Yes |

**Where the weather and the picture disagree.** `crates/eng-env` works out cloud cover, rain and sight for any place and time (`src/lib.rs:197`). Nothing drawn reads it. Only the land scene's sound does (`sandboxes/land/src/lib.rs:69`).
- **Clouds:** eng-env has a *share* of cover in patches of 1.25 km and up. That isn't a cloud shape. The drawn sky knows nothing of it.
- **Sight:** the land scene says 20 km, the look files 2 to 6 km. The laws differ too: eng-env leaves 2% contrast at that distance (`src/air.rs:7`), the haze 5%.
- **Wind:** mist drifts at 3 m/s, beam dust at 0.8 m/s, low clouds never. The real wind is ignored.
- **Quality:** at low quality the mist is gone, so a player sees further. That breaks our own rule.

**Fix for sight.** Keep our haze curve `light left = exp(-(distance x density)^3)`. Feed it `density = 1.576 / (visibility - clear distance)` instead of today's 1.442. Then exactly 2% is left at eng-env's visibility.

## 2. What Bevy 0.20.1 really offers (source read)

| | `Atmosphere` | `VolumetricFog` |
|---|---|---|
| What it does | Computes a clear blue sky from sun height | Marches light through fog boxes |
| Size | Tables 256x128, 32x32, 400x200 and 32x32x32, all RGBA16F, about 1.2 MB | No tables |
| Work | All tables again **every frame**, then a step over the whole picture. The sky light (128² x 6) is also redone every frame | 64 steps per dot at the **full drawn size**, once per sun and once more for lamps |
| Night | No stars, no glow. A moon is a second sun, and costs like one | Works with any light |
| Below the horizon | Camera is clamped to the ground. After sunset only the scattered light is left | - |
| Clouds | None, and no cloud or object shade in its haze | None |
| See-through things | Not covered. The air table isn't offered to materials | Fogged like whatever is *behind* them |
| Together | "at once is untested, and might not be physically accurate" (`atmosphere/mod.rs:28`) | |
| **Verdict** | **Don't run it live. Borrow its math** for a clear-sky table behind the clouds, redone only when the sun moves | **Leave it.** About 32 times the steps of our beams |

Today only the fallback "plain" look uses `Atmosphere` (`look.rs:183`).

## 3. Which clouds?

| | First version | After tuning | How it gets there | Eye value | Ropes, rolling deck | Sea reflections | Effort |
|---|---|---|---|---|---|---|---|
| **a** Still sky, drifting shadows | 0.1-0.3 ms G | 0.1 G | Smaller map, one read | Good. The sea lives, but the sky stands still | No risk | Sky unchanged | Small to medium |
| **b** Photographed skies that move, blended between hours | a + 0.05-0.1 G | same | Already cheap | Good for slow drift. Clouds don't change shape. Blending shows two skies at once | No risk | Same picture | Small to medium |
| **c** Volume clouds drawn small on screen | 1.5-2.5 G | 0.7-1.2 G | Fewer steps, skip empty sky, skip what is hidden | Best close up, and one can fly through | **Real risk:** ghosts beside ropes and at every roll | Must be drawn again | Large |
| **d** Volume clouds painted slowly into a dome | 0.5-1.0 G | 0.2-0.4 G | Below | Very good from the ground | No risk | Same picture | Large |

Published, for scale: Horizon about 20 ms without reuse, 2 with it, later 1.2 (PS4). Frostbite 0.72 ms at 720p, 1.09 at 900p (Xbox One). Red Dead 2 about 2.6 ms for clouds and fog together (PS4).

**Pick: d, with a and b as steps towards it.**

**Why.** Ropes against the sky are our hardest case, and the deck always rolls. Methods that reuse the last screen smear exactly there. Horizon's own team warns of it for thin things such as trees. Takram's author does too. A dome is stored by *direction*, so a rolling deck changes nothing. Each dot looks the sky up behind its own sharp edge. The sea, haze, rooms and smoke read the same dome. *Ghost of Tsushima* shipped this on a base PS4: 768x768, one picture painted over 60 frames, two older ones scrolled and blended.

**How.**
- 1024x1024 dome, painted in small tiles over 60 frames: 17,500 rays a frame. Frostbite's 0.72 ms was for 14,400 rays.
- Each dot stores three shares, not colors: light from the sun or moon, light from the sky, and what shines through. So dusk or lightning recolors all clouds at once, with no repainting.
- Stars, moon and clear sky are multiplied by what shines through.
- The cloud map of step 1 says where clouds are. So the cloud overhead and the shadow on deck are the same cloud.
- Savings when tuning: long steps in empty air, light only inside cloud, nothing below the horizon, 90 or 120 frames per picture, smaller copies made in turns.

**Weak points.** About 9 dots per degree at the horizon and 4.5 overhead. Today's sky has 9 to 18. A 1536² dome gives 13 and 7, for 28 MB instead of 13. Fast changes blur, and nobody can fly through.

**What would change my mind.** If the dome loses to our photographed skies in a blind comparison, we stay with b. If a game needs flight through clouds, c comes back beside the dome.

## 4. Which fog and air?

**Pick: one coarse box of air.** It is a 3D grid in front of the camera, 128 x 64 x 64 cells, from 10 cm to 100 km. Each slice is about 1.2 times as thick as the last. One pass fills it. Everything drawn then reads it once.

| | Today | Box of air |
|---|---|---|
| Work per frame | Beams: 6.55 million shadow reads | 0.52 million cells, 1/12 |
| Cost | Haze 0.3 M. Beams **unmeasured**. Far-rain grey 0.5-0.9 M | First 0.8-1.2 G, tuned 0.4-0.6 G. Same size on a base PS4: about 0.5 P |
| Haze, fog banks, god rays, lantern glow, beams indoors | Haze, mist and near sunbeams only | All |
| Sails, water, smoke, spray, glass | Haze formula only | The same single read for all |

- **Each cell:** haze + fog bank + dust, times (sun x object shade x **cloud shade** + sky light + up to 8 lamps). God rays through cloud gaps then come by themselves.
- **Indoors** a cell reads the room's light points. This is LIGHT-PLAN's step 3, "no second fog beside it".
- **Sight stays exact.** The box gives color and local fog. The plain haze curve stays per dot, so sight is the same at every quality and the horizon shows no bands.
- **What goes out:** beams, mist layers, the low-cloud layer and most of the far-rain grey. In rain the change may come out near zero (G).
- **Savings when tuning:** half the cells each frame, skip cells behind walls, lamps only where they reach.

**Risks.**
- A cell is 13 dots wide, and thicker than a plank at 10 m. Thin beams through a grating will go soft. So `beams.wesl` stays until the box looks as good side by side. If only near beams lose, it stays for rooms.
- Light may leak through walls. Cells must ask which room they are in.
- Long jobs have hung this card (4 of 33 starts, M). Keep each job short. Metal gives us no work "in the background" either.

**Lantern glow before the box.** It can be added per lamp with plain math. For a lamp at distance `h` from the line of sight, seen from `t0` to `t1` (measured from the point closest to the lamp): `glow = brightness x haze / (4 pi) x (atan(t1/h) - atan(t0/h)) / h`.

## 5. The one contract

Everything reads one small set of plain values, computed once per frame.

```rust
// No Bevy types. Pure: the same seed, place and time give the same answer.
pub struct SkyNow {
    pub sun: Beam,             // at the ground, without clouds
    pub moon: Beam,
    pub sky_light: [Rgb; 3],   // overhead, horizon, and back up from sea or land
    pub cloud_cover: f64,      // 0 to 1
    pub cloud_drift: DVec2,    // m, how far the clouds have moved
    pub haze: Haze,            // visibility_m, clear_m, tint, fog banks
    pub rain_mm_h: f64,
    pub exposure_ev: f64,      // set by the hour. Eyes adapt around it, within limits
}
pub struct Beam { pub towards: DVec3, pub color: Rgb, pub lux: f64 }
pub struct Flash { pub place: DVec3, pub start: f64, pub strength: f64 }

impl Environment {
    pub fn cloud_shade(&self, place: DVec3, towards: DVec3, time: f64) -> f64; // share of light let through
    pub fn flashes(&self, from: f64, to: f64) -> Vec<Flash>;
}
```

| Rule | How |
|---|---|
| No Bevy in simulation crates | `cloud_shade`, haze and flashes live in `eng-env`. `eng-bevy` only copies them to the card |
| Same seed, same weather | No frame counters, no clock, no value read back from the card (ADR-010) |
| Sight doesn't depend on quality | Visibility and fog banks come from `eng-env` at every setting. Quality may only change how fine the box is |
| Works on land | "Back up from sea or land" is a color the scene gives. Nothing names a sea or a ship |
| Look files stay | They choose tint and mood. The weather decides how much |

**Cloud shade.** A new noise pattern in `eng-env` with features of 200 to 800 m, cut off so that its average equals `cloud_cover`. On the card it is a 512 x 512 map over 6.4 km. It slides with the wind, and only new edges are computed: about 600 values a second in a 15 m/s wind. A place `P` reads the map at `P.xz + sun.xz x (cloud height - P.y) / sun.y`. A thick cloud lets 5 to 20% of the sun through. Sky light stays, so shaded places turn blue, not black. Rooms multiply their sun share by the same value. At a very low sun the shift gets huge, so the shade must fade out there.

**The main technical risk.** Shade must reach Bevy's own materials, and they have no free slot for a picture. Bevy's own way is switched off on Metal (`decal/clustered.rs:575`). First try: add the map as one extra layer in the 3D picture our rooms already bind (`indoors/volume.wesl`). Fallback: carry a small changed copy of `bevy_pbr`. The shade itself goes into `fetch_directional_shadow`, swapped as we already swap six Bevy shaders (`cinema/replaced.rs:12-26`). Bevy's materials and our sea both call it.

## 6. Tricks from other games

| Trick | From | For us? |
|---|---|---|
| Clouds painted slowly into a dome, stored as shares | Ghost of Tsushima | **Yes**, the core |
| Box of air with slices that grow, haze curve kept per dot | Ghost of Tsushima | **Yes** |
| One cloud map for shape and shadow | Horizon, Red Dead 2 | **Yes** |
| Long steps in empty air, light only inside cloud | Horizon (22 to 1.2 ms over several steps, PS4, P) | **Yes**, in tuning |
| Cheap fake for light bouncing inside clouds | Frostbite | **Yes**, a few lines |
| Clear sky from tables, redone only when the sun moves | Hillaire | **Yes**, small |
| Clouds on screen, rebuilt from 1 in 16 dots | Horizon, Takram | No: ropes and rolling deck |
| Clouds one can fly through | Later Horizon, Flight Simulator | No |
| A second fog march for far distance | Red Dead 2 (1.31 ms, PS4, P) | No |
| Separate high, thin cloud layer | Horizon | Later: one flat picture in the dome |

## 7. Night

- **Fix first: lamps.** One lamp with a shadow keeps *every* man moving (`scene.rs`, `any_way` in `place_things`). A full crew costs 2 to 7 ms (M, `docs/research/light/2-cheaply-on-a-mac.md`). Only men within reach of the lamp should count.
- **Moon.** It is the one directional light once the sun is down. Never both with shadows.
- **Stars.** Already in the night sky. In the dome they sit behind the clouds, so clouds hide them.
- **Lamps.** Glow from the formula in part 4 first, then from the box. Shadows only for the one or two nearest.
- **Lightning.** Place and time follow from the seed. A flash lights the dome through its stored shares, adds sky light for a moment, and uses the lamp list our smoke already has (`smoke/flashes.wesl`). No shadow map. At most three flashes a second, for people who are sensitive to flicker. Thunder comes later by distance / 340 m/s.

## 8. Memory and time

| Picture | Size and format | MB |
|---|---|---|
| Sky pictures today | 1024² x 6 BC6H, plus reflections | 10 |
| Second sky while hours blend (step 2) | same | +10, for a moment |
| Cloud shade | 512², RG8 (two patterns) | 0.5 |
| Box of air | 128x64x64: two color grids, two older ones, one of density. RG11B10 or RG16F, 2.1 each | 10.5 |
| Cloud dome | 3 x 1024², RG11B10 | 12.6 |
| Cloud noise | 128³ and 32³, one channel | 2.1 |
| Clear-sky tables | as Bevy's | 1.2 |
| **New in all** | without the second sky | **about 27 of 512** |

| Order | Pass | First | Tuned | Label |
|---|---|---|---|---|
| 1 | Cloud shade, new edges only (processor) | under 0.01 | under 0.01 | G |
| 2 | Shadow maps | as today | as today | |
| 3 | Dome tiles and one smaller copy | 0.5-1.0 | 0.2-0.4 | G |
| 4 | Fill the box of air | 0.6-0.9 | 0.3-0.45 | G |
| 5 | Solid things, with cloud shade | 0.1-0.3 | 0.1 | G |
| 6 | Sky and air on the picture (replaces haze, 0.3 M) | 0.2-0.3 | 0.1-0.15 | G |
| 7 | Sea, sails, smoke, spray: one read of the box | in 6 | in 6 | G |
| 8 | Mirror: reads dome and haze curve, no box of its own | 0 | 0 | G |
| 9 | Rain drops, joining, glow, tones | as today | as today | |
| | **New in all** | **1.4-2.5** | **0.7-1.1** | G |

Lamps in the box and lightning add up to 0.2 ms in the first version (G), hence 2.7 in the summary.

**Does it fit?** The limit for new light is 2 ms, and room light uses about 0.4 of the frame (M). Tuned, the rest fits. A first version may not. The frame is already full, so 60 pictures a second in a big battle still needs savings elsewhere. The box replaces work, the dome is spread over frames, and cloud shade is simply cheap.
An RTX 4090 can use the same system with a finer box and a 2048² dome. Nothing else changes.

## Steps

| | Step | You would see | Replaces | Size |
|---|---|---|---|---|
| **1** | **Cloud shadows,** and one weather for all | Sunlit and dark bands drift over sea, ships and haze. Fog as thick as the weather says | Three separate winds, the two rules for sight | Small to medium |
| **2** | **A sky that moves** | Clouds drift with the wind. Hours pass softly | The still sky, the sudden change of light | Small to medium |
| **3** | **Box of air** | Fog banks, god rays through gaps, glowing lanterns, dusty rooms | Beams, mist, low clouds, most far-rain grey | Large |
| **4** | **Clouds in the dome** | Clouds that grow, thin out and catch the evening light | The sliding photographs | Large |
| **5** | **Night and storm** | Moonlit clouds, lamps in fog, lightning | "All men move" for one lamp | Medium |

**Built so far.** Cloud shadows (golden look: sunset, morning, noon). Clouds and mist go with the scene's wind, and land has a breeze of its own until a scene can name one. The haze leaves 2% at `visibility_km`, as `eng-env` says; the numbers in the look files stayed, so those skies are about 9% hazier than before. The photographed clouds drift with the wind (`sky_height` in a look file): around the sun they stand still, and a second picture fades in every 2 km of wind. **Still open:** the clouds in the sky aren't the ones that throw the shadows; reflections and light of the sky stand still; clouds don't drift at night, for the stars would too; the lowest quality has no mist, so one sees a little further there; photographed hours still change at once, because a crossfade between two would show two suns. A day that goes by has painted skies, see *Soft hours* below.

**The box of air (step 3)** holds fog banks, sunlight in them (with shadows of sails, clouds and people) and up to four lamps: 128x64x64 cells, out to 2 km. `eng-env` says where a bank is (`Fog`), a look file how thick (`fog`). A drawn haze step, spray, films of water and smoke all read the same finished box. Checked: black boards at 40, 80 and 160 m, with sight at 160 m, show 27%, 9% and 1% contrast in the finished picture at low and medium quality alike (38%, 14% and 2% before the film curve). **Still open:** `beams.wesl` and the mist aren't moved into it yet; its cost on the Mac is unknown; films of water beyond 600 m miss the far fog; reflections and light of the sky don't know of fog; a material with `specular_transmission` can't be used in a scene with fog, for the box takes the place of its picture.

**Flashes light the fog** too, straight from the list that lights smoke and wood, and outside the smoothing over time, so they are there at once and leave nothing behind. Lightning can use the same list. Nothing throws a shadow in their light.

**Lightning (step 5) is built.** `eng-env` says when and where it strikes (`Storm`, same seed, same strikes), a look file how often and how far (`lightning`, first used in `assets/looks/thunder.look.ron`). For its moment the strike takes the place of the sun or the moon, so it throws real shadows and glitters on the sea at no extra cost. The sky's light rises with it, clouds light up around it, rain and fog catch it, and the bolt is a ribbon of light. Seen by day and by night, at sea, on land and on deck. A flash is held back so that a near strike and a far one still differ. `skies/storm_night` is a painted closed sky for it. **Still open:** the light worked out for rooms doesn't know of it; under a sky without a sun it throws no shadows; the first picture of a strike isn't smoothed and shows a few specks; no thunder yet (a sound for `eng-audio`, late by the distance).

**Clouds in the dome (step 4): stopped, the photographs stay.** A painter of real cloud volumes was built and compared blind, twice, each time by a judge who knew nothing of either. The photographs won noon (65% sure) and evening (65%), rain was a near tie (55%), and the painted sky won the morning (75%). What still gave it away: hard, lumpy edges. So no sky is worked out while the game runs, and clouds drift without changing shape. The painter lives on in `tools/sky-cooker` (`src/painted.rs`), where it costs nothing later. A later, smarter model may try again: the design of parts 1 to 5 still stands. **Soft hours** without it: fade between two cooked skies whose suns were taken out, and draw the sun by itself. **What the painter is good for:** making sky pictures, which cost nothing per frame. A third blind judge preferred its later morning (88% sure, one view) and its moonlit clouds (85% and 78%, two views) to what we had, so `skies/morning` and `skies/night` now come from it. It moves its clouds until none covers the sun or moon. If a game ever needs clouds that change shape, start from [Neural Clouds](../references/neural-clouds.md): a tiny formula, trained on exactly worked out clouds, for the light that bounces around inside. The painted skies need no such short cut. Their flat grey undersides call for more bounces in the painter.

**Soft hours (step 2, second half): built** (`cinema/day.rs`, `daylight.rs`, `mixed_sky.rs`, `assets/looks/day.look.ron`). This replaces both earlier ideas for them.
- *Baked:* the cooker paints one set of clouds under about 12 heights of the sun, from 50 degrees below the horizon to 65 above. After dusk a full moon opposite the sun takes over. The glow of dust around the sun is kept apart in a small picture, without its shape, or a mix of two hours would show two glows. One shared picture says how much shows through the clouds.
- *In the game:* a pass draws the finished sky from the two nearest heights into one cube, and adds glow, sun, moon and stars at their exact places. It only runs when the sun has moved a fiftieth of a degree, every 4 seconds in real time. All that reads the sky today reads this cube, so a still sun costs nothing.
- *Reflections and soft light* are baked for each height too and mixed in the same pass. Rooms work on the processor and mix a tiny copy of the two skies themselves.
- *The clock* is text in a scenario: hour, latitude, day of the year, and how fast time runs. Where the sun stands is plain math in `eng-env`.
- *Exposure* follows the light on flat ground. A look file can shift it, and says how film is developed at night (`night_grade`).
- *A program* can set the time itself (`Clock`), to sleep until morning or to hold an evening.
- **Checks:** at a baked height the sky equals the baked one; brightness never jumps by more than 2% between neighbouring pictures in a film of a whole day; only one sun and one glow show at any time; lamps, rooms, sea, haze and fog follow. **Known limit:** the clouds turn with the sun, which looks like slow drift.

**A review of the box by `@gemini`** (pull request 147, 2026-12-29), checked against the code:

| Point | Verdict |
|---|---|
| Light kept from earlier pictures isn't corrected when the eye adapts | Right. Fixed |
| Flashes would show at 8% and leave a ghost | Right for lightning to come. Gun flashes weren't in the box at all. Both solved as above |
| Light behind moving doors and swinging lamps trails | Right: about 0.2 s at 60 pictures a second. To solve when the beams move into the box |
| Air from beyond 2 km is pulled in | No effect: the box has faded to nothing by 1.9 km |
| Cells behind walls are worked out for nothing | Right, and a good saving. It has to keep what is remembered for when the wall is gone. First the cost on the Mac |
| A thin rope makes the fog around it shimmer | Not so: it only moves where in its cell one picture looks. The fog isn't cut off there |
| Beams should move into the box before it is timed | We time both first, to know what the move has to beat |
| Mac jobs 91 to 94 may have run with Bevy's shaders in place of ours | Possible: glow and corner shading could be Bevy's at some starts until bf896ad. Ours read less, so those speeds are more likely too low than too high. Smoke and the new water are worth one more run |

**Checks, and where we stop.**

1. *Cloud shadows.* First settle the slot risk from part 5. **Checks:** at 20 places the shade on screen equals `cloud_shade` within 5%. Sea, sail and haze at one place darken in the same picture. **Stop:** a 20-second film of noon and the storm break. One flaw will show: the sun still shines in the sky while the deck is in shade. So its glow must dim with the shade at the camera.
2. *Moving sky.* **Checks:** no visible jump in a one-minute film. The brightest point of the sky stays where the light comes from. **Stop:** morning to sunset in 30 seconds.
3. *Box of air.* **Checks:** a black sign at `visibility_m` shows 2% contrast at low and medium quality alike. A closed room beside a sunny one stays dark. The Mac measures it against today's beams, in turns. **Stop:** window beams, sea fog and god rays, old beside new.
4. *Dome.* Begin with one still hour. **Checks:** ropes against bright cloud, on a rolling deck, are as sharp as with a still sky. The cloud over the ship is the one that shades it. **Stop:** a blind comparison with our photographed skies at five hours. The better one stays.
5. *Night.* **Checks:** with one lamp lit, men out of its reach stand still in the counts. The same seed gives the same flashes twice. **Stop:** lantern fog, moonlight, one storm film.

After steps 3 and 4 comes a round of tuning on the Mac, before the next step.

**Proposed savings.** Gemini's ideas for this, to weigh when it is built. Options, not decisions, and none is measured unless it says so. What the numbers mean: [SAVINGS.md](../SAVINGS.md).
- **When beams move into the box of air:** one system for haze, mist, beams and fog instead of three on top of each other (E002). It may be the largest saving here.
- **The box itself:** ask the sky and the room once (E031, E004, both built), skip boxes behind walls (E016), fill half of them in each picture (E029), shape them like the picture (E011).
- **Rain and clouds:** rain's veil before enlarging (E001), the clouds' pattern from a stored picture (E003).
- **If clouds are ever worked out live:** over 90 pictures (E050), with smarter steps (E049), their shadows updated only at the edges (E043).
- **A running clock:** mix a whole day from a few stored skies (E022).
- **Lamps in fog:** glowing air around 32 to 64 lanterns (E025).

## The five best ideas
1. **One cloud map** that shades everything at once, and later shapes the clouds.
2. **Clouds in a dome,** by direction and not by screen. Ropes stay sharp, and the sea reflects them for free.
3. **Store shares of light, not colors.** Dusk, moon and lightning then cost almost nothing.
4. **One box of air** for outdoors and rooms, instead of four effects.
5. **The weather decides, the look only tints.** Sight is the same for every player.

## Cut, or leave for later
- **Cut:** clouds drawn on screen, Bevy's `VolumetricFog`, Bevy's sky tables every frame, extra marching in the mirror.
- **Later:** thin high clouds, rainbows, flight through clouds, visible squall lines, clouds of dust on land.

## What in Gemini's documents is wrong or outdated for us
- **The machine.** They plan for a plain M1: 68 GB/s, 1280x800, 30 pictures a second, MetalFX, 384 MB. None of it holds. "Bandwidth is the limit" isn't what we measured for the end of the picture either (`docs/SPEED-IDEAS.md`, job 17).
- **The box of air.** 160 x 90 x 64 in RGBA16F is 7.4 MB per copy, not 3.5, and it needs two or three. 3D pictures in RGB8 don't exist in our graphics layer.
- **Clouds.** Rebuilding the screen from 1 in 16 dots is praised, but thin ropes are its known weak spot.
- **eng-env "already has cloud patches".** It has only a share of cover, and nothing drawn reads it.
- **Exposure** from 100,000 to 0.25 lux, fully automatic. We chose a set value per hour, and eyes that adapt within limits.
- **"Bit-identical on all machines"** goes beyond ADR-010, which promises seeds and simulated time.
- **Costs** such as 0.1 ms are guesses, as they say themselves.
- **Already built since:** room light, sunbeams, light through sails, lamps on water, flashes in smoke.
- **Good, and kept:** cloud shade for everything, one sky for everything, one read of the air for see-through things, no volume work in the mirror.

## Decision for the person
None is open. The one there was, whether to stop at the photographed skies if computed clouds don't beat them, is settled by the two blind comparisons, see step 4. `@saaf1` has seen the pictures of both and may overrule it.

## Not verified
- All new costs on the Mac, and today's beams, which nobody has measured.
- Whether the extra layer in the room picture works for scenes without rooms.
- What Ghost of Tsushima's clouds cost. The talk gives no figure.
- Flight Simulator: I found no usable source.

## Sources
- **Read:** Schneider, Horizon clouds, SIGGRAPH 2015 and Nubis 2017. Hillaire, Frostbite sky, 2016 and slides 2020. Bauer, Red Dead 2, SIGGRAPH 2019. Patry, Ghost of Tsushima, SIGGRAPH 2021. Wronski, Assassin's Creed 4, SIGGRAPH 2014. Takram `three-geospatial` README. Bevy 0.20.1 source.
- **Ours:** `docs/specs/LIGHT-PLAN.md`, `docs/SPEED-IDEAS.md`, `docs/research/light/`, ADR-009, ADR-010.
