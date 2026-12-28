# One water: a trial

**State:** trial, begun 2026-12-28. Nothing here replaces [WATER-ABOARD](./WATER-ABOARD.md) until the trial has been measured on the Mac, seen in motion and accepted by `@saaf1`.

`@saaf1`, 2026-12-28: "It feels like the water is a mishmash of different systems that haven't been well integrated. I expected a giant vat of individual pieces of liquid that can be pulled apart, in which case they start acting like individual particles: turned into foam or spray, or residue on walls or rocks or deck, thrown in the air when the forces of nature dictate that. Instead: a sheet that moves up and down, some of its pixels turned white, then another system slapped on for occasional spray. The foam is not even 3D."

That is what the code does. Sea, foam's pattern, spray, sheet over the rail, water on deck and wet film each decide alone what to show. They only look at the same waves.

## The idea
**Water is one stuff with an amount, a speed and some air in it. It changes its form, it is never made up.** What enters one form has left another, with its speed. One book is kept for all of it.

`@saaf1`, the same day: "Calculate when forces would cause particles to separate from the sheet and render just those? Dynamically add and subtract from the sheet? ... mega molecules that dynamically break into those thousand pieces when visible ... mega batch calculations ... alter how often you calculate different parts ... predictions, work done seconds in advance in batches."

[Chentanez and Müller (2010)](https://matthias-research.github.io/pages/publications/hfFluid.pdf) did the first part in real time: what a sheet can't show (breaking waves, waterfalls, splashes) turns into pieces, and both sides trade mass and momentum.

| Size | What it is | Worked out |
|---|---|---|
| **Sheet** | All water that hangs together: the sea, and the water on a deck (`Basin`) | By formula (sea), in fixed steps (deck) |
| **Patch** | A map laid over the sheet near things that matter: how much the level is changed (dents and rings), how thick the foam lies, how much air is below. It is part of the sheet, not a second one | A few times a second far off, 30 near |
| **Lump** | 0.01 to 1 m³ torn off at once, with one path, how it is stretched, one amount of air. **The truth**, with the sheet: the same whether somebody looks or not | A few hundred at most, in one batch |
| **Pieces** | What a lump looks like up close. First a torn sheet, then threads, then drops and mist, by the wind it meets and its age. They always add up to their lump and end where a hull, mast or rail is in their way | On the graphics card, from the lump and the time alone. Nothing kept |
| **Liquid** | Pieces that push on each other, in the ship's own frame. **A close-up of the truth, never a second truth:** the sheet on deck and the lumps tell it how much water there is and how fast it runs, it adds how that looks where it folds, piles up and falls. Nothing is read back from it | Only in blocks of about 1 m that are awake: dense water that is no longer a sheet, near the eye (over the rail, against a mast, down a hatch) |
| **Film** | What is too thin for any of these | On surfaces |

### When water tears off
Never "because it's windy". Each has a number behind it:
- **A crest breaks** when water at its top runs at over about 0.85 of the crest's own speed ([Barthelemy and others](https://arxiv.org/abs/1508.06002), measured for deep water).
- **It is thrown** when a hull, rock or falling thing meets the surface faster than the water can get out of the way. How much: the water that was in the way.
- **It falls** when there is nothing under it: past a rail, a hatch's edge, a scupper.
- **Wind takes it** off a thin crest when its push beats the pull of the surface.

What tears off is **taken out of the sheet**: the crest is lower there, by a dent laid over the waves. The dent rides along with its crest and widens into a ring that carries the same amount, so it is never faded out by hand. Where it lands, the sheet gets it back, with a ring, and its air becomes foam. The dent of open sea may fill up by itself within seconds; on a deck every liter is counted.

### Why it can be cheap
1. **Water in the air needs no calculation of its pushes.** Drops hardly touch each other, so a lump's path is worked out once, when it is born, and the card finds any moment of it from a formula.
2. **We know the sea ahead.** Its waves are formulas, so where and when crests will break can be found seconds early, a bit in each picture. For ships about a second ahead (`blows.rs` does this today), corrected as they move.
3. **Everything sleeps** until something tears.
4. **Each at its own pace.** Lumps are born at 30 looks a second and drawn at every picture. Patch far off: 5 a second. Pushing pieces: 30, with formulas in between. Deck water: 30 when shallow and slow, if one sees no difference. The big sheet gains little from this: on the Mac its cost is coloring it, not moving it.
5. **Finer only where seen.** Pieces and liquid follow the camera. Lumps, amounts and pushes never do, or a man would be knocked over only when somebody looks.

### One look
All water that hangs together (sea, lump in its first moments, liquid, water on deck) is drawn into **one** set of buffers: depth, direction, thickness, air. One function then colors it, once for each pixel. Only fine drops and mist are see-through layers, at half size and with a limit on how many lie over each other. Foam has a height: it stands up over the water, shades itself, and lets the water through where it is thin.

### What we took from Gemini
[Its own design, and its attack on this plan](../research/round23) (round 23): one look, the ship's frame, dents that ride along, tearing in stages, one map less. Its strongest objection was that liquid woken by the camera would be a second truth; hence "a close-up of the truth". Not taken: pushing pieces **instead of** `Basin`. Weight aboard and push on a man are needed on the processor at every step, the same on every machine, and `Basin` gives them for 0.3 ms.

### Drawing it cheaply
From Gemini's [list of drawing tricks](../research/water-rendering-tricks.md), checked against what the sea already does. Its times are guesses until the Mac has measured them.

| Take | What | Who |
|---|---|---|
| **Waves shade each other** | Today no crest keeps the sun from the trough behind it. One or two looks at the sea's height towards a low sun do that | Look |
| **Drops of a pixel or two without triangles** | Added straight to a picture of light by a small program. The card shades four pixels for a triangle that covers one | Liquid |
| **One card, many drops** | Farther than 8 m. Streaks as long as a drop flies in one picture | Swell, Splash |
| **Pieces joined to one skin** | Their depth and thickness at half size, smoothed without mixing near and far, colored once. Sharp single drops over it | Liquid |
| **Near, middle and far sea as separate programs** | Each only with what one sees at that distance, with a soft border | Speed |
| **Numbers of half the size** | In the sea's coloring, never for places | Speed |

**Already there:** waves too small to see as roughness and tilt, the right share of foam at any distance, light through thin crests, foam that hides less where thin. **Not taken:** drops drawn only by adding light (gone before a bright sky, and white specks at night are a fault we have), a second set of baked breaking waves beside our own curl.

## Paused, 2026-12-28
`@saaf1` asked for a deep search for one cheaper system before more is built. Everything below waits for its result. Saved, unfinished and **not** merged:

| Branch | What | Merge? |
|---|---|---|
| `night/liquid` 3ec27ae9 | Wave over the rail as pushing pieces, with one skin | Its new test never ran. Falling water has upright streaks |
| `night/swell` a1578322 | One breaking crest with loose water and foam | Off by default. Take the fix in cf145b1f (crests missed after time was set back) in any case |
| `night/splash` 05e891a5 | Lumps land on decks and leave them | One new test is red: 64% runs out again, 80% wanted |
| `night/deck` fb786779 | A sheet for water over the rail, in place of the older one | Wait: still a system for one effect. Take the repaired shader check in 954f6ceb |

**Fault to mend whatever we build:** in rain, water in the air vanishes before the sky. Far rain goes by depth and see-through water writes none, so it is veiled like the sky itself. Drops and thrown sheets (`splash.rs`, `drops.wesl`) still have this.

**Measured on the Mac:** pieces are what costs, not cells: about 0.14 ms for each 1,000, and 0.51 for 393,000 cells alone ([job 48](https://github.com/SAAF1/Game-engine/tree/mac/speed-results/docs/mac-speed-hour/48-loose-water)).

## Who builds what
One plain struct joins them, written first: **`Lump`** (place, speed, stretch, amount, air, born when, from what). It belongs to `eng-ocean`, which doesn't know Bevy.

| | Thread | First result |
|---|---|---|
| **Tearing, landing and the book** | Swell | A crest that breaks at sea: water leaves the sheet, flies, lands and leaves foam. With a test that the book balances |
| **Close up** | Liquid | The box of pushing pieces, as begun. Then only the blocks that are awake, following lumps and the water on deck |
| **On deck** | Splash, after the flood | `Basin` takes lumps in, and gives them out at rails, hatches and scuppers |
| **What stays behind** | Deck | The film, fed by all of these |

**The same rules everywhere:** today's spray, splashes, bow wave, sheet over the rail and foam's pattern each go out as this takes their place. No sixth system beside five others.

## The trial: one crest and one wave
Storm. A crest breaks beside the ship, and a wave comes over the rail, crosses the deck round the mast, and pours down the hatch. 10 s, one film.

**On the Mac:** the whole of it, and pushing pieces alone at 25,000, 50,000, 100,000 and 200,000.

**Accepted if:** it costs at most 3 ms at 2560 × 1440 on the M1 Pro after taking away what it replaces, holds for 10 minutes without gaining or losing water on deck, and `@saaf1` sees the film and finds it liquid. **If pushing pieces cost too much,** lumps with their pieces go on without them.

## Rules
- Plain inputs: walls, sea level and speed at the border, pull and turning, water poured in. It knows neither ship nor weather. A waterfall, a bucket or a giant's splash uses the same thing.
- What physics and the game need to know (weight aboard, push on a man) may not wait for the graphics card. It comes from `Basin` and the lumps.
- Off by default. Nothing that works today is removed before the decision.
