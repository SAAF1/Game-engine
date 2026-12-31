# The 500 efficiency ideas, all sorted

All 500 ideas in [`efficiency-500/`](https://github.com/SAAF1/Game-engine/tree/docs/efficiency-500/docs/research/efficiency-500) (pull request 155), each in exactly one group. It goes on from the [first review](./efficiency-500-review.md), which named about ten to build first.

| Group | Ideas | Meaning |
|---|---|---|
| Do now | 85 | The waste is real, and the picture stays the same or gets better |
| Test on the Mac | 144 | May help, but only a measurement or a comparison of pictures can tell |
| Later | 169 | Good, but for another kind of game, for much larger worlds, or for something that isn't short today |
| Duplicate | 61 | The same as another one here, or a rival of a better one |
| Built or measured | 23 | Already in the engine, or tried and not faster |
| No | 18 | Not worth it, with the reason |

**So 229 of the 500 are still worth work or a test for this engine, not ten.** What was tried, and how it came out: [Measured since](#measured-since). 169 more are worth keeping.

## How sure this is

- **Read:** the title of every idea, with the main part of its problem, its way and its claimed gain. Not every word of every entry.
- **Checked in the code:** the main claim of the ideas under "Do now". The waste is there. Many have three or four parts, and not each part was checked. Of the other groups only a few were checked.
- **Nothing was timed for the first version of this list.** What was timed since is [below](#measured-since). "Large", "medium" and "small" are guesses: large may save more than a millisecond in some scene, medium some tenths, small less or only at loading or in rare moments. A picture has 16.7 milliseconds at 60 a second.
- The gains Gemini writes are mostly estimates too, and they can't be added up: many save the same time.

"Do now" has 41 medium and 44 small ones and none that is surely large. The large ones are all tests: E002, E051, E053, E103, E106, E132, E259, E267, E322, E378, E406, E451, E456, E471. So the small repairs won't bring 60 pictures a second by themselves. They need some of the large ones to work.

## Where the first review was wrong

**Too strict:**
- E054, E068, E103, E353, E354, E355, E404, E451 and E468 were refused or put off. Each deserves a test. E451 may be large. E068 was tried since and is small.
- E152 (1.3 ms measured) and E470 (0.8 ms measured) are waits of the processor, which is what limits a huge battle. Both were missing.
- E254 and E205 are likely stutters at a hit and at the first shot. Average times never show those.
- E481, E485, E487, E488, E493 and E498 are sound and loading. They don't raise the picture rate, but the waste is real.

**Too kind:**
- E222: its worst waste went away with E228, so now it is a test.
- E405: its gain was a guess, the water would come one step late and all recorded runs would change. In recorded runs, physics already runs beside the picture (E451 is that step for play). So measure first.

**Right:** joining the last steps (E365, E368) and leaving things out of the sun's shadow maps (E077) or drawing those maps in turns (E071) were measured and don't help.

## Where Gemini was wrong

- E056: the search for close obstacles no longer runs on the open deck, so its main gain is already there.
- E409: 3 of 12 sums are wasted, but the costly part before them is needed.
- E201, E228 and E251 were right and are fixed since.
- E227, E229, E337, E385, E386, E387 and E399 save time by a worse picture or sound where people are thought not to notice. That is against the goal of best quality.

## Changed after Gemini's second round

From [its answer](https://github.com/SAAF1/Game-engine/blob/docs/efficiency-500/docs/research/efficiency-500-round2.md), checked against the code at e9ac3d9c:

- **E052** goes from "later" to a test. We had called it memory only, but 33 MB may be too big for the card's cache.
- **E055** goes from "do now" to built: `last_spot` in `indoors/volume.wesl` keeps the room.
- **E353:** enlarging doesn't read the directions. The sea and corner shading do.
- **E256 stays a test.** Gemini calls the search for roofs wasted work at sunset, noon and night. It isn't: the count of roofs is only set under an overcast sky (`surface/wet.rs`, `LitFromAbove::by_roofs`), so the search is skipped otherwise.
- **E056 stays built.** Gemini sees it leak onto the open deck at night. The test compares room light with the sky's own light, so darkness alone shouldn't start it. Not measured.

## Measured since

**Read this before you propose an idea.** What stands here was built and timed. Don't propose it again, unless you change what is named as open, or have a reason why it would come out differently now.

### The speed round (job 109)

29 December, M1 Pro, on the charger, 2560×1440, `Medium`: [reports](https://github.com/SAAF1/Game-engine/tree/mac/speed-results/docs/mac-speed-hour/109-speed-round), [notes](https://github.com/SAAF1/Game-engine/blob/mac/speed-results/docs/mac-speed-hour/notes.txt), [pictures](https://github.com/SAAF1/Game-engine/blob/mac/speed-results/docs/mac-speed-hour/109-fewer-dots-below.jpg). The code is merge `31fce545`, one commit for each idea.

**In short: drawing fewer dots works. Everything else together brought no gain that can be seen in the picture rate.**

**Three with a switch, all off.** Each was timed against the same picture without it. Saved on the graphics card / of the whole picture, in ms; minus means slower:

| Idea | How it was built | Below deck | Deck at night | Verdict |
|---|---|---|---|---|
| Fewer dots (first half of E378) | `--share 0.5625`: 32% of the dots are drawn instead of 44%, then joined over time as before | **5.4 / 4.4** | **5.1 / 6.3** | **Works.** Edges of steps and wet patches a little rougher. Ropes go jagged, so it stays an option and not the default (`@saaf1`, 2026-12-30) |
| Room light worked out for fewer dots (no number) | `--saving rooms`: one dot of nine instead of one of four. Neighbours are used only at the same depth and facing the same way, or light leaks round edges | 0.7 / 0.5 | **-2.0** / 0.0 | Not worth it. Room light still costs 6.5 ms below deck and 4.4 at night, so the cost isn't mainly in the number of dots |
| Lamps' shadows kept longer (E068) | `--saving lamps`: drawn again only when something near moved 4 cm, or `area_changed()` is called | 0.9 / 0.4 | 0.9 / 1.9 | Small. Shadows while something moves nearby were not looked at |

In a window below deck, all three together: 35.9 → 43.0 pictures a second (27.3 → 22.8 ms). By the table, nearly all of it is fewer dots.

**Seven that are always on.** They have no switch, so none was timed alone. The picture looks the same.

| Idea | How it was built | Result |
|---|---|---|
| E031, fog | The box of air skips slices above the highest bank | **Its own part got cheaper:** 2.28 → 0.31 ms below deck (job 106), 2.10 → 0.38 at night (job 108). The whole picture didn't |
| E070, sea's mirror | Ships behind the camera are left out | Battle: 85 → 22 draws, counted in the cloud. No gain in time seen |
| E007, haze · E261, surfaces · E072, lanterns · E066, room light | See their lines [below](#all-500) | No gain seen |
| E455, compiler settings | `cargo xtask package --dist`, takes about 24 minutes to build in the cloud | **Not timed.** The Mac's jobs use the ordinary build |

All seven together, in a window: below deck 38.2 (job 106), 36.5 (108, without them, on battery), 35.9 pictures a second (109). From beside the ship 37.1, 34.9, 35.1.

**How sure this is:** other programs kept the Mac busy during job 109, so differences under about 1 ms don't count, and no gain seen doesn't prove that there is none. The battle's numbers are useless: the same picture took 23.3 ms at first and 51.2 at the end. Flicker and ropes weren't judged on the Mac.

**What follows for new ideas:** small repairs of waste don't move the picture rate here. What helped was less work for every dot. Still dear below deck, by leaving it out: room light 6.5 ms, lamps 6.1, all shadows 4.8, the sea 4.4 (these overlap).

### Before that

**Far men (E301, E302, E303): from "test" to "later".** [Mac job 107](https://github.com/SAAF1/Game-engine/blob/mac/speed-results/docs/mac-speed-hour/107-far-men/part-1.txt), huge battle from the deck, middle of 3 rounds:

| | Whole picture | Graphics card | Main thread |
|---|---|---|---|
| Everything | 22.6 ms | 22.3 ms | 18.7 ms |
| Men beyond 15 m stand still, one shared shape | 0.1 ms more | 0.4 ms more | 4.3 ms less |
| No men beyond 15 m | 2.4 ms less | 0.9 ms less | 5.5 ms less |
| No men at all | 1.4 ms less | 1.9 ms less | 7.9 ms less |

The graphics card is the limit, so the time that the processor gains isn't seen. Look at these again when the card needs less than about 18 ms here, or when the main thread is the limit again.

**Room light in boxes twice as large (E052): not faster.** [Mac job 106](https://github.com/SAAF1/Game-engine/tree/mac/speed-results/docs/mac-speed-hour/106-hidden): the graphics card needs 0.4 ms more below deck and the same on deck at night. The size of this picture isn't the problem.

**What walls hide (E267): the sea is the part worth building first.** Same job, below deck: without the sea, the picture takes 3.2 ms less and the graphics card 4.5 ms less. Leaving out the outer hull, masts, sails, people and the sea together saved only 0.5 and 2.0 ms. That can't be the most there is to gain, as the sea alone saves more. Perhaps what comes into sight when the walls are gone costs time of its own. So the gain of the rest is still open.

## All 500

The guess in brackets is how much it may save.


### Air: haze, fog, clouds, rain

- E001: **Test on the Mac** (medium). Work rain's grey veil out in the small picture, before enlarging. Only helps in rain.
- E002: **Test on the Mac** (large). One system for all air (haze, mist, sun beams, fog) instead of three on top of each other.
- E003: **Test on the Mac** (medium). Read the clouds' pattern from a stored picture instead of calculating it at every dot.
- E004: Built or measured. Built: fog asks a room once what light it has. Timed in job 108: fog cost the same as before (2.10 ms, was 2.16).
- E005: Duplicate or rival of E001, which is better.
- E006: **Do now** (small). Clear sky works out sunlit mist and then throws it away.
- E007: Built or measured. Built: no haze is worked out for see-through things too near to have any. No gain seen. [Tried](#the-speed-round-job-109).
- E008: **Test on the Mac** (small). Leave out rain streaks that don't stand out from what is behind them.
- E009: **Test on the Mac** (medium). Skip raindrops outside the picture before drawing starts.
- E010: **Test on the Mac** (small). Fewer, better chosen raindrops; the thinnest join the veil.
- E011: **Test on the Mac** (medium). Boxes of the fog grid shaped like the picture, stored smaller.
- E012: **Do now** (small). Haze repeats sums that are the same for the whole picture.
- E013: **Test on the Mac** (small). Low clouds at the horizon from a stored strip.
- E014: Duplicate or rival of E003, which is better.
- E015: No. Swaps the sky's light for a simple formula. Loses detail for a very small gain.
- E016: **Test on the Mac** (medium). Skip fog boxes that lie behind walls.
- E017: **Test on the Mac** (small). A better kind of noise for fog and beams: less grain for the same work.
- E018: **Do now** (small). Lamps without shadows still take six steps through the air. One sum gives the same.
- E019: Duplicate or rival of E034, which is better.
- E020: Duplicate or rival of E016, E031, which is better.
- E021: Later. Pack sky pictures tighter. Saves memory, which isn't short.
- E022: Later. Mix a whole day's sky from a few stored ones. For a game with a running clock.
- E023: Duplicate or rival of E022, which is better.
- E024: Later. One weather for haze, clouds, fog and rain that changes while you play.
- E025: Later. Glowing air around 32 to 64 lanterns instead of 4. For lantern-lit streets.
- E026: No. Splits fog into brightness and color to save memory traffic. Much work for little.
- E027: **Test on the Mac** (medium). Sun beams in a quarter of the dots, with clean edges.
- E028: Duplicate or rival of E002, which is better.
- E029: **Test on the Mac** (medium). Fill half of the fog boxes in each picture, in turns.
- E030: No. Shades less behind fog. It would blur things and saves little.
- E031: Built or measured. Built: the box of air skips all slices above the highest bank of fog. Fog went from about 2.1 to 0.4 ms. [Tried](#the-speed-round-job-109).
- E032: **Test on the Mac** (small). Far fog in one sum instead of many steps.
- E033: Duplicate or rival of E034, which is better.
- E034: **Test on the Mac** (small). Read the mist's pattern from a stored block instead of calculating it.
- E035: Duplicate or rival of E003, E034, which is better.
- E036: Duplicate or rival of E003, which is better.
- E037: Duplicate or rival of E031, which is better.
- E038: **Test on the Mac** (small). Fog reacts faster when a door opens and smears less.
- E039: **Do now** (small). Collecting the fog repeats the same heavy sums for each of 64 layers.
- E040: Later. Rain curtains seen from afar, moving over the sea.
- E041: Later. A sky worked out from the air itself, at little cost, for any planet or hour.
- E042: Later. A tidier place to store fog. Useful once other see-through effects need that place.
- E043: Later. Cloud shadows that never repeat, updated only at their edges.
- E044: **Do now** (small). A moving sky is painted over the still one, which is drawn for nothing.
- E045: Duplicate or rival of E022, which is better.
- E046: Duplicate or rival of E027, which is better.
- E047: Later. Clouds lit by a tiny trained network. For flying through clouds.
- E048: Duplicate or rival of E047, which is better.
- E049: Later. Smarter steps through live clouds. For flying through them.
- E050: Later. Live clouds redrawn over 90 pictures. For changing weather.

### Light and shadow

- E051: **Test on the Mac** (large). Store room light split by where it comes from, so it follows at once when the ship rolls.
- E052: Built or measured. Tighter storage for room light. The ship's is 33 MB, but a coarser one was measured and is not faster.
- E053: **Test on the Mac** (large). Work out the sun's shadows once per dot in the small picture and let everything reuse them.
- E054: **Test on the Mac** (medium). Darkening in corners at half size, with sharp edges. Its smoothing already costs little.
- E055: Built or measured. Its main part is there: the room is looked up once and remembered for what is mirrored.
- E056: Built or measured. Its main part is there: the search for close obstacles now only runs indoors.
- E057: Later. A ship's rooms needn't be redone because something on land changed.
- E058: **Test on the Mac** (small). A simpler look for what the sea mirrors.
- E059: **Test on the Mac** (medium). Steadier mirror image in the sea, with fewer looks into it.
- E060: **Test on the Mac** (medium). Reflections on wet planks at half size.
- E061: **Test on the Mac** (small). Wet planks needn't copy the whole picture first.
- E062: **Test on the Mac** (medium). Three sun shadow maps instead of four.
- E063: **Test on the Mac** (medium). Guess the last bounces of room light by formula. Rooms are ready sooner.
- E064: Built or measured. The steps for corner darkening that this fixes were already reworked.
- E065: Duplicate or rival of E017, which is better.
- E066: Built or measured. Built: walls are placed once, not for each bounce. No gain seen in the picture; how soon light follows a door wasn't compared. [Tried](#the-speed-round-job-109).
- E067: **Do now** (small). Finding rooms asks for memory hundreds of thousands of times. A door reacts sooner without it.
- E068: Built or measured. Built, off (`--saving lamps`): a lamp's shadows are kept until something near it moves 4 cm. Saves under 1 ms. [Tried](#the-speed-round-job-109).
- E069: **Test on the Mac** (medium). No mirror image of ships in a storm, where the waves break it up anyway.
- E070: Built or measured. Built: the mirror leaves out ships behind the camera. 85 → 22 draws in the battle, no gain seen in time. [Tried](#the-speed-round-job-109).
- E071: Built or measured. Far sun shadows in turns: measured, saves next to nothing.
- E072: Built or measured. Built: lanterns share shapes and materials. No gain seen. [Tried](#the-speed-round-job-109).
- E073: Duplicate or rival of E063, which is better.
- E074: Later. Only redo the light near a fresh hole. For ships that break.
- E075: Later. A cleverer way to split a building into rooms. Today's works.
- E076: **Do now** (small). Under full cloud the sun's shadows are still looked up.
- E077: Built or measured. Measured: leaving things out of the sun's shadow maps saves nothing.
- E078: Built or measured. Built: no lamp shadow lookups on water where no light can arrive.
- E079: Built or measured. Built: lamps take turns with their shadows. The second step, fewer sides, is still open.
- E080: Later. Better sorting of many lamps. For towns with hundreds.
- E081: No. Another order in memory for room light. Tiny gain, in the background only.
- E082: Later. Light from a few of very many lamps, chosen by chance. For hundreds of lamps.
- E083: Duplicate or rival of E082, which is better.
- E084: **Test on the Mac** (medium). Read a room's light with 2 looks instead of 6.
- E085: Duplicate or rival of E084, which is better.
- E086: Later. A map of distances to walls, for shadows and light everywhere. A large new base for later.
- E087: Later. Steadier wet mirrors on a rolling deck. Goes with 60.
- E088: **Do now** (small). Corner darkening uses 6 of its 32 steps. Using all makes it finer for free. A better look, not speed.
- E089: Later. Fewer places to work room light out. Loading and memory.
- E090: Later. Work out what sky and sea send into rooms when the game is built. Loading only.
- E091: **Test on the Mac** (medium). The sky's soft light from nine numbers instead of a picture.
- E092: Later. All lamp shadows on one sheet. Large; try 68 first.
- E093: Duplicate or rival of E053, E062, which is better.
- E094: No. Only helps without our way of building the picture up over time.
- E095: Later. Soft light from windows and hatches as real areas. Beautiful, but costs time.
- E096: Duplicate or rival of E086, which is better.
- E097: Duplicate or rival of E082, which is better.
- E098: Duplicate or rival of E089, which is better.
- E099: Later. Soft darkness between ships side by side under grey sky. A look.
- E100: Later. Very sharp sun shadows over huge worlds. For big open lands.

### The sea

- E101: **Test on the Mac** (medium). A better order for the sea's wave table, so waves add up faster.
- E102: **Do now** (medium). Far water repeats rounds that change nothing there.
- E103: **Test on the Mac** (large). A leaner light sum for the open sea. At the least, the sea shouldn't ask for room light.
- E104: **Do now** (small). Surf asks for the depth of the ground up to three times per dot.
- E105: **Test on the Mac** (small). Skip sky and empty tiles in the sea's second pass.
- E106: **Test on the Mac** (large). Three versions of the sea: near, middle, far. Far water leaves out most work.
- E107: **Do now** (medium). Sea dots ask up to four times whether the sun reaches them. Once is enough.
- E108: Later. Sea without stored meshes. Frees memory, which isn't short.
- E109: Later. Wave tables only as large as needed. Memory only.
- E110: **Test on the Mac** (medium). Far waves count as roughness instead of shapes.
- E111: **Do now** (medium). The sea makes new buffers for each picture instead of keeping them.
- E112: Later. Another base for the sea in wide views. Ours works, and changing it is large.
- E113: Later. Wakes and splashes kept on a map instead of summed. Makes any number of wakes possible.
- E114: **Test on the Mac** (small). Plain sea patches around far ships.
- E115: **Test on the Mac** (small). Skip the seabed where the surface hides it.
- E116: **Test on the Mac** (medium). Work waves out with multiplications instead of sines.
- E117: **Test on the Mac** (medium). The smallest waves worked out by the graphics card instead of the processor.
- E118: Later. One map of how far waves run up a beach.
- E119: **Test on the Mac** (medium). Skip fine ripples where haze hides them.
- E120: **Do now** (medium). The wave store checks a whole circle around you, even through a narrow spyglass.
- E121: **Test on the Mac** (small). Pack the ripple pictures so one look reads several.
- E122: **Do now** (medium). Every sea dot measures its distance to every ship just to know whether it is inside one.
- E123: **Test on the Mac** (small). Read the seabed from a picture, which smooths by itself.
- E124: Duplicate or rival of E101, which is better.
- E125: **Test on the Mac** (small). A better order for stored wave tiles.
- E126: Later. Glitter as single sparks on water and snow. A look.
- E127: **Do now** (small). Foam calculates its fine drift even where it is smaller than a dot.
- E128: Later. Breaking waves shaped from sculpted curls. A look.
- E129: **Test on the Mac** (medium). Skip wave points nobody sees.
- E130: **Test on the Mac** (medium). Leave out waves too small to see at each distance, keeping their glitter.
- E131: No. Replaces wind streaks we like by a formula.
- E132: **Test on the Mac** (large). Through the spyglass, update far waves in turns.
- E133: **Test on the Mac** (medium). Simpler breakers far away.
- E134: Duplicate or rival of E121, which is better.
- E135: Later. Seabed for many islands over large areas.
- E136: Later. Long light trails on the water under 200 lanterns.
- E137: **Do now** (medium). Water climbing the hulls is rebuilt as a new mesh for every picture.
- E138: Later. Waves from cannonballs and hulls that run on and bounce back.
- E139: **Do now** (small). Wakes calculate the same pattern three times per dot.
- E140: Later. One way for wakes, rings and waves that bend around islands.
- E141: Duplicate or rival of E113, which is better.
- E142: Later. Calmer water in sheltered bays.
- E143: Duplicate or rival of E121, which is better.
- E144: **Test on the Mac** (small). Foam whose pattern never repeats.
- E145: Later. Waves that shade each other and glow green when lit from behind.
- E146: **Test on the Mac** (medium). Know whether water is inside a hull from two heights instead of many triangles.
- E147: Later. The view from under water. For diving.
- E148: **Test on the Mac** (small). Bend the horizon properly over the curve of the earth. Mostly a look.
- E149: Later. Large bow plumes from recordings.
- E150: Later. Light patterns on the seabed. For clear shallow water.

### Loose water, spray, wetness

- E151: Built or measured. Built: loose water at a third of the size.
- E152: **Do now** (medium). Working out how wet the hulls are took 1.3 ms of the processor (measured). It copies and samples far more than it needs.
- E153: Later. A thin sheet for water on deck and loose pieces only in the air. A large change.
- E154: **Test on the Mac** (medium). Spray handled by the card alone, free to fly farther.
- E155: **Test on the Mac** (medium). Stop pressing water once it is still, and do several ships at once.
- E156: Later. One budget for loose water across all ships.
- E157: **Test on the Mac** (medium). Fuse the smoothing steps of loose water into one.
- E158: Later. Another order for water pieces. Only with far more of them.
- E159: Later. A cheaper way for deep water in a flooded hold.
- E160: **Do now** (medium). Loose water keeps 40 full copies of itself. About 12 would do.
- E161: **Test on the Mac** (medium). Wetness on hulls and shore drawn with the surface instead of on top.
- E162: **Do now** (medium). Skip loose water on ships that are dry or still.
- E163: **Test on the Mac** (medium). A leaner light sum for loose water. Changes its look a little, so it needs pictures.
- E164: **Test on the Mac** (medium). Rain rings from stored pictures instead of calculated.
- E165: **Test on the Mac** (medium). Skip spray outside the picture and light it more simply.
- E166: **Test on the Mac** (small). Light in mist from a table.
- E167: Later. Thin rivulets that creep over planks. A look for close-ups.
- E168: **Do now** (small). Catching up on loose water hands work to the card in many small parcels instead of one.
- E169: Duplicate or rival of E157, which is better.
- E170: **Do now** (medium). Smoothing loose water uses a costly function up to 24 times per dot. A simple one does.
- E171: Duplicate or rival of E170, which is better.
- E172: Later. Store water only where there is some. For much larger places.
- E173: Later. Water in the air moved in groups that hold together and tear apart. Your own vision of the water.
- E174: Later. How such groups break. Goes with 173.
- E175: Duplicate or rival of E170, which is better.
- E176: **Test on the Mac** (medium). Loose water on far ships at half the pace.
- E177: **Test on the Mac** (medium). Don't draw empty drops.
- E178: **Do now** (medium). Water beads are also made to the left and right of what the camera sees.
- E179: **Test on the Mac** (small). Smaller storage for loose water's passes.
- E180: **Do now** (medium). Loose water clears a table for the whole ship though only a little of it is wet.
- E181: **Do now** (small). In rain, a whole list is sent again for each picture only because the time changed.
- E182: **Test on the Mac** (small). Waves that climb the rail come over it in one arc.
- E183: **Test on the Mac** (small). Puddles from the wood's own heights instead of calculated noise.
- E184: **Do now** (medium). Once bow and stern have been wet, the whole ship's dampness is sent each time.
- E185: **Do now** (medium). Loose water copies the whole picture twice, though little of it is wet.
- E186: Later. Fewer spray cards.
- E187: Duplicate or rival of E192, which is better.
- E188: Duplicate or rival of E159, which is better.
- E189: Duplicate or rival of E159, which is better.
- E190: **Do now** (medium). Sheets of flying water are searched for among all water, also what lies still.
- E191: Later. Wetness worked out by the card.
- E192: **Test on the Mac** (small). Water beads find walls from a small stored map.
- E193: Later. Men who wade and push water aside.
- E194: Later. Drops that break up as real ones do.
- E195: Later. Bow waves and cannonball columns as groups of water. Goes with 173.
- E196: Later. Very fine water close to you. Large.
- E197: Duplicate or rival of E153, which is better.
- E198: Duplicate or rival of E153, which is better.
- E199: Duplicate or rival of E153, which is better.
- E200: Duplicate or rival of E159, which is better.

### Smoke, flashes, sparks

- E201: Built or measured. Built: flashes now know their rooms.
- E202: **Test on the Mac** (medium). Don't draw what thick smoke hides.
- E203: **Test on the Mac** (medium). Smoke's own shadow from a small map instead of asking every puff. That shadow was three quarters of smoke's cost.
- E204: Duplicate or rival of E203, which is better.
- E205: **Do now** (medium). The first shot unpacks all smoke pictures on the spot, which can stutter. Prepare them ahead.
- E206: No. Hides worse shading behind smoke, on a guess about what eyes miss.
- E207: Duplicate or rival of E203, which is better.
- E208: Duplicate or rival of E203, which is better.
- E209: Later. Many flashes at once, sorted by place on the picture.
- E210: **Do now** (medium). Skip smoke outside the picture before working it out.
- E211: Later. Smoke that lights smoke from within, on a grid.
- E212: **Test on the Mac** (small). Simpler shapes for far puffs.
- E213: Duplicate or rival of E212, which is better.
- E214: **Test on the Mac** (medium). Fewer, stretched puffs that look like more.
- E215: Later. Old smoke as one long plume over miles.
- E216: Later. Three kinds of smoke, from fresh to an old bank.
- E217: Later. Rain that washes smoke away.
- E218: **Do now** (small). Smoke asks for the sun's shadow even when there is no sun.
- E219: **Do now** (small). A muzzle flash is worked out on every dot, even miles away.
- E220: **Test on the Mac** (medium). When you stand in smoke, limit how many puffs lie on top of each other.
- E221: **Test on the Mac** (medium). Join old puffs into larger ones.
- E222: **Test on the Mac** (medium). Dust in beams as real specks instead of a search. Its worst waste is already fixed.
- E223: Later. Old smoke, fire and fog in one system.
- E224: Later. The card itself skips hidden puffs.
- E225: Duplicate or rival of E211, which is better.
- E226: Later. Smoke made wholly by the card. For very many guns.
- E227: No. Draws less right after a flash, on a guess about blinding.
- E228: Built or measured. Built: the search for dust stops where nothing can be.
- E229: No. Worse smoke at the edges, on a guess about where you look.
- E230: Later. Sparks, splinters and spray in one system.
- E231: Later. Millions of tiny sparks.
- E232: Duplicate or rival of E230, which is better.
- E233: Later. Splinters that stay lying on deck, 65,000 of them.
- E234: **Test on the Mac** (small). Simpler joining of smoke and picture.
- E235: Duplicate or rival of E246, which is better.
- E236: **Test on the Mac** (small). Light a puff once instead of at each corner.
- E237: **Do now** (small). Smoke's lists are copied three times for each picture.
- E238: **Do now** (medium). Smoke reads its pictures before checking whether a wall hides it.
- E239: **Test on the Mac** (medium). Smoke that throws shadows on sea, sails and deck. A better look, nearly free if it shares 203's map.
- E240: Later. Fewer smoke pictures, blended by motion. Memory only.
- E241: Later. Smoking trails behind shots and burning fuses.
- E242: Later. Smoke that swirls around masts and passing shots.
- E243: Later. Flames shaped by a formula.
- E244: Later. Smoke light from a trained network.
- E245: Later. Finer smoke from fewer stored pictures.
- E246: **Do now** (small). Joining smoke goes over the whole picture, however small the smoke is.
- E247: Later. A simpler way to stack thin smoke. For very many layers.
- E248: Later. Plainer smoke far away.
- E249: Later. Smoke and flashes mirrored in wet decks.
- E250: Duplicate or rival of E224, which is better.

### Ships, land, surfaces

- E251: Built or measured. Built: under full cloud, no detail is kept for shadow maps that aren't drawn.
- E252: Later. Tighter pictures on all surfaces. Memory and loading.
- E253: **Test on the Mac** (medium). Many wood colors share one material, so more is drawn at once.
- E254: **Do now** (medium). Each hit searches every triangle of the ship while the game waits. A likely stutter in a broadside.
- E255: **Do now** (medium). What can be seen from where on a ship is worked out again at each start. Store it once.
- E256: **Test on the Mac** (small). A smaller, faster map of roofs.
- E257: Later. Surfaces shared between ships. For many different ships.
- E258: Later. Fine detail repeated over coarser pictures. Memory.
- E259: **Test on the Mac** (large). A leaner version of the surface code for each kind of thing, so stone doesn't carry the work of sails.
- E260: **Test on the Mac** (medium). Plank edges by shading instead of extra triangles.
- E261: Built or measured. Built: patterns that count for nothing are not read. No gain seen. [Tried](#the-speed-round-job-109).
- E262: **Test on the Mac** (medium). One stored pattern instead of several looks per dot.
- E263: **Test on the Mac** (medium). Creases in cloth from a stored picture instead of 12 looks.
- E264: **Do now** (small). Triangle lists take twice the space they need.
- E265: **Test on the Mac** (medium). Sort all triangles for the card when models are prepared. Half is built, at load.
- E266: **Test on the Mac** (medium). Pack ship and land corners into 16 bytes.
- E267: **Test on the Mac** (large). Don't draw what walls hide. Start with the sea when a room hides it: 3.2 ms of the picture below deck. The sea is built and [parked](../SAVINGS.md#ships-land-and-walls).
- E268: **Test on the Mac** (small). Better small versions of pictures: crisper far wood.
- E269: **Test on the Mac** (small). Less glitter on far rough things.
- E270: **Test on the Mac** (medium). Spend less picture smoothing where nobody sees it.
- E271: **Test on the Mac** (medium). Thinner ropes and masts get fewer triangles.
- E272: **Test on the Mac** (medium). Ground that doesn't repeat, with half the looks.
- E273: Later. Cannons and lids drawn in groups. For large fleets.
- E274: Later. One big list of materials. For very many kinds.
- E275: **Test on the Mac** (medium). Ropes thinner than a dot fade as real ones do.
- E276: **Test on the Mac** (small). Leaves and nets with softer cut-outs.
- E277: **Test on the Mac** (medium). Ropes as flat strips that always face you.
- E278: **Do now** (small). Each surface dot fetches its object's placement again.
- E279: Later. Many marks and holes in one list.
- E280: **Test on the Mac** (medium). Shrouds and ratlines on far ships as nets instead of threads.
- E281: Later. Far ships as pictures that update. For fleets.
- E282: Later. Far trees, forts and ships as pictures that take new light.
- E283: Later. Land with fewer triangles where it is flat.
- E284: **Test on the Mac** (medium). Land in tiles, so what is behind you isn't drawn.
- E285: **Test on the Mac** (medium). Weathering stored once per ship instead of calculated per dot.
- E286: Later. Holes shot into ships without cutting the mesh.
- E287: Later. Beams and ribs built from repeated parts that can break.
- E288: Later. Sails that flutter, all in one draw.
- E289: Later. Stones and weeds scattered along a coast.
- E290: Later. Detail falls by itself when the card is busy.
- E291: Later. Windows that seem to have rooms behind them. For towns.
- E292: Later. Simpler versions of bought models, made automatically.
- E293: **Test on the Mac** (small). Fine relief left out where dark or fog hides it.
- E294: Later. Cloth that shines as woven cloth does. A look.
- E295: **Test on the Mac** (medium). Draw sails once instead of both sides.
- E296: Later. Draw only the small parts of a model you can see. A large new base.
- E297: Later. First find what each dot shows, then light it. A very large rebuild.
- E298: Later. Pictures packed by small networks.
- E299: Duplicate or rival of E298, which is better.
- E300: Duplicate or rival of E298, which is better.

### People

- E301: Later. Store the poses of far men and draw them in one go. Measured: saves nothing while the graphics card is the limit.
- E302: Later, for the same reason as E301. Keep full bodies only for the 24 to 48 men nearest to you.
- E303: Later, for the same reason as E301. Far men move in turns, not each man in each picture.
- E304: **Do now** (medium). Tiny far men still move about 55 bones, fingers included. 16 would do.
- E305: **Do now** (medium). Whether a man is hidden is looked up slowly, ship by ship.
- E306: Duplicate or rival of E301, E302, E313, which is better.
- E307: Later. The card itself skips hidden men.
- E308: **Do now** (medium). Hats that a man doesn't wear still move along with him, unseen.
- E309: **Do now** (medium). Close skin works out sun and lamps three times.
- E310: **Do now** (medium). Hair is fully prepared before its empty parts are thrown away.
- E311: Later. A fixed budget for people that goes to those who matter most.
- E312: Later. Groups that think as one. For crowds of thousands.
- E313: Later. Men beyond 70 m as small moving pictures.
- E314: **Do now** (medium). Names of all men are sorted into new lists for each picture.
- E315: **Test on the Mac** (medium). Work out all bones on several cores.
- E316: **Test on the Mac** (medium). Men who rest don't follow every roll of the ship bone by bone.
- E317: **Test on the Mac** (medium). Men farther off share 48 poses.
- E318: **Test on the Mac** (small). Hats and beards in the same draw as the man.
- E319: **Test on the Mac** (medium). Hide hair behind hair sooner.
- E320: Later. Hair as a sculpted shell with a few loose strands.
- E321: Later. Bend each man once for all passes.
- E322: **Test on the Mac** (large). A man's 19 parts become 5 or 6. Fewer draws for the same man.
- E323: **Do now** (small). Each man's notes are read from text three times when he appears.
- E324: **Test on the Mac** (medium). A simpler first pass for far men.
- E325: **Test on the Mac** (medium). Fewer, thicker hairs as you step back.
- E326: Duplicate or rival of E325, which is better.
- E327: Later. Softer shadows in hair.
- E328: Later. Hats and buckles fixed to one bone.
- E329: **Test on the Mac** (small). Work out the dye of clothes per corner instead of per dot.
- E330: **Test on the Mac** (medium). Faces stop moving in detail beyond about 7 m.
- E331: Later. Bones stored in 16 bytes.
- E332: Later. A new way to bend bodies in one draw.
- E333: Later. Smaller corners for crowds.
- E334: Later. Crowds sorted by place.
- E335: No. Simple blobs for the shadows of far men. The maps they replace cost nearly nothing.
- E336: Later. Finer eyes and skin tones. A look.
- E337: No. Worse men in fog and rain, on a guess about eyes.
- E338: **Do now** (medium). The eyes of all men are searched and moved each picture, whether seen or not.
- E339: **Do now** (small). Skin reads one of its pictures twice.
- E340: Later. Skin glow from a stored table.
- E341: **Do now** (medium). When rain begins, every material of every man is rebuilt.
- E342: Later. Only the parts of a face that move. For talking faces.
- E343: Later. Many expressions packed into a few. For talking faces.
- E344: Later. Smaller stored movements. For many of them.
- E345: **Do now** (small). Each man builds a new movement plan when he starts or stops walking.
- E346: Duplicate or rival of E301, which is better.
- E347: Duplicate or rival of E301, which is better.
- E348: Later. Limits on many men on top of each other.
- E349: Later. Better hair cards.
- E350: Later. Hair that blows in the wind.

### The end of the picture: sharpness, glow, pace

- E351: Later. Our enlarging for the lowest quality too. For the plain M1 and M2.
- E352: Later. Change sharpness on the fly without a hitch. For steady 60.
- E353: **Test on the Mac** (medium). Leave out a stored layer of directions. The sea and corner shading read it, so it is real work.
- E354: **Test on the Mac** (medium). Work out movement in the main pass instead of an earlier one.
- E355: **Test on the Mac** (medium). Apple's own enlarging instead of ours.
- E356: **Test on the Mac** (medium). Another known way to enlarge, with care for ropes.
- E357: **Do now** (small). The viewer with mouse control draws a third, needless camera.
- E358: Later. One switch for the enlargers of all makers. For PCs.
- E359: **Test on the Mac** (medium). Smaller numbers in the shaders. Apple's chips are fast with them.
- E360: **Test on the Mac** (medium). Mark ropes, water and smoke, so enlarging treats each right.
- E361: **Test on the Mac** (medium). Slightly softer pictures on surfaces: less flicker, fewer reads.
- E362: **Do now** (small). Building the picture up reads the last one even where it won't be used.
- E363: **Do now** (small). A lighter clock for the card, so tests disturb less. A tool.
- E364: Later. A governor that foresees heavy moments.
- E365: Built or measured. Joining the last steps: tried three times, not faster.
- E366: **Test on the Mac** (medium). Glow worked out in the small picture.
- E367: No. Packs the last steps tighter. Measured: size isn't their limit.
- E368: Built or measured. Same as 365 in Apple's own way: tried, not faster.
- E369: **Test on the Mac** (small). One copy less when building up the picture.
- E370: **Test on the Mac** (medium). Send the picture straight to the screen.
- E371: Duplicate or rival of E364, which is better.
- E372: Later. Steady speed over ten minutes as the machine warms up.
- E373: **Test on the Mac** (medium). Search for the nearest edges in the small picture, once.
- E374: Duplicate or rival of E373, which is better.
- E375: Later. Another smoothing for edges without our build-up.
- E376: Duplicate or rival of E356, which is better.
- E377: **Test on the Mac** (medium). Ropes hold still: thin things keep their history longer.
- E378: **Test on the Mac** (large). Fewer dots are built, off (`--share 0.5625`), and are the largest gain so far: 5 ms. **Still open:** redraw thin ropes sharply at full size, as they go jagged. [Tried](#the-speed-round-job-109).
- E379: Later. Coarser shading where nothing moves. For Nvidia cards.
- E380: **Do now** (small). A camera that draws nothing still gets its own depth picture.
- E381: **Test on the Mac** (medium). Start work just in time, so controls feel quicker.
- E382: Later. All small versions of the picture in one go. Mostly for PCs.
- E383: Duplicate or rival of E367, which is better.
- E384: **Test on the Mac** (small). Enlarging uses a costly function 12 times per dot. A simple curve would do, but may change sharpness.
- E385: No. Fewer dots in fog, on a guess about eyes.
- E386: No. A worse picture while you turn, on a guess about eyes.
- E387: No. A worse picture at night, where you look hardest.
- E388: **Test on the Mac** (small). All color steps in one table. Must match today's colors exactly.
- E389: Duplicate or rival of E388, which is better.
- E390: Later. A program that searches for cheaper shaders by itself. A tool.
- E391: Duplicate or rival of E366, which is better.
- E392: Later. Bright and dark parts balanced as eyes do. A look.
- E393: Later. Fixes for a mode we don't use.
- E394: Later. A small double step, in the lowest quality only.
- E395: Later. Hide changes of quality at camera cuts.
- E396: Duplicate or rival of E367, which is better.
- E397: **Test on the Mac** (medium). Fewer dots shaded in the picture's outer corners.
- E398: Later. Apple's in-between pictures, for 60 to feel like 120. Needs a newer system.
- E399: No. A worse picture when a loud sound plays.
- E400: No. Invents detail in the corners.

### Physics

- E401: Later. Very simple bodies for far men, for thousands more.
- E402: **Do now** (medium). Every walking man builds a new shape at every step. Build it once and keep it.
- E403: **Test on the Mac** (medium). Exact lift from boxes instead of slices, also when a ship capsizes.
- E404: **Test on the Mac** (medium). Each slice of a hull sums up all waves again, up to 5 times.
- E405: **Test on the Mac** (medium). Loose water at the same time as the other physics.
- E406: **Test on the Mac** (large). Let men walk on several cores at once, always with the same result.
- E407: **Do now** (medium). What a man touches is asked and copied again and again within one step.
- E408: **Test on the Mac** (medium). Things that lie on a moving deck may rest.
- E409: **Do now** (small). Three of the twelve wave sums for hulls are worked out and never used.
- E410: **Do now** (small). The game runs a check for each flying ball that only the tests need.
- E411: **Test on the Mac** (medium). Resting men in a group of their own, so nobody else has to look at them.
- E412: Later. Ships that break into parts without a hitch.
- E413: **Do now** (small). Each drop that leaves a ship asks for the height of the sea with all waves.
- E414: **Do now** (small). Saving builds millions of tiny texts, one for each byte.
- E415: **Test on the Mac** (medium). Simpler steps for far men.
- E416: **Do now** (medium). The bridge to the physics checks for special floors we don't have.
- E417: Later. Men who live in the ship's own frame.
- E418: **Test on the Mac** (medium). Start each wave search from the last answer.
- E419: **Do now** (small). Each man is fetched three times per step.
- E420: Later. Resting men checked only when something happens.
- E421: **Do now** (medium). Resting men sort their surroundings into new lists at every step.
- E422: Later. Cannonballs by formula until they come near something.
- E423: Later. The physics itself on several cores. For very many loose things.
- E424: **Do now** (small). A yes-or-no look for sound collects and sorts every hit first.
- E425: Later. Full truth near you, simpler truth far away.
- E426: Later. Far ships that move by formula.
- E427: **Do now** (medium). The small waves ask for 1.5 MB of new memory at every step.
- E428: Later. A fixed order for sums on several cores.
- E429: Duplicate or rival of E403, which is better.
- E430: **Test on the Mac** (small). Our own faster sines with the same result everywhere.
- E431: Later. Bodies that fall and hang as real ones do.
- E432: **Test on the Mac** (medium). The small waves' sum with the chip's wide steps.
- E433: **Test on the Mac** (medium). Planks in one plane count as one floor.
- E434: Later. Faster lists of bodies. For many that come and go.
- E435: Later. Steadier sums for simple floating things.
- E436: **Test on the Mac** (medium). Slow swells updated less often than small waves.
- E437: **Test on the Mac** (medium). Large hulls ignore ripples.
- E438: **Do now** (small). Reading the small waves divides 20 times per place, though a simple step would do.
- E439: **Test on the Mac** (small). The fading of waves with depth in groups.
- E440: Later. Wind that swirls behind sails and hulls.
- E441: Later. A stored map of the distance to a hull, for bodies and splinters.
- E442: **Do now** (medium). Whether a place is inside a ship is tested against every triangle of its mask.
- E443: **Do now** (small). Our tests find the nearest box in 40 steps. Tests only.
- E444: Later. Cheaper gusts of wind.
- E445: Duplicate or rival of E403, which is better.
- E446: Later. Crowds that push like a stream.
- E447: Later. Ropes that hang, hold and snap.
- E448: Later. Wind for many things at once.
- E449: Duplicate or rival of E426, which is better.
- E450: Later. Masts and beams that bend and break.

### The engine underneath, loading, sound

- E451: **Test on the Mac** (large). Physics on its own core also while someone plays. Today only recorded runs have it.
- E452: **Do now** (medium). Waves and wetness are handed to the card by a slow road that copies them.
- E453: **Test on the Mac** (medium). Keep the card's buffers instead of making new ones for each picture.
- E454: **Do now** (medium). Things are found by name, with thousands of names copied for each picture.
- E455: Built or measured. Built: `cargo xtask package --dist`. **Not timed:** job 109 didn't use it. [Tried](#the-speed-round-job-109).
- E456: **Test on the Mac** (large). Preparing the picture on 8 cores in a better order.
- E457: **Do now** (small). Model files are read and checked twice at the start.
- E458: **Do now** (medium). Footsteps compare each man with every other. For 3,200 men that is millions.
- E459: Duplicate or rival of E315, which is better.
- E460: Later. Drop second copies of models. Memory only.
- E461: Later. Land for the physics loaded in tiles.
- E462: **Test on the Mac** (medium). Choose detail on several cores.
- E463: **Do now** (medium). Lists are copied anew at each step instead of being reused.
- E464: Later. Sound that finds its way through rooms and doors.
- E465: Later. Check what muffles a sound less often.
- E466: **Do now** (small). Sounds too quiet to hear still check for walls.
- E467: **Test on the Mac** (medium). Sort things by what changes often.
- E468: **Test on the Mac** (medium). Keep helpers ready instead of starting new ones 120 times a second.
- E469: **Test on the Mac** (medium). Tell the Mac which work is urgent.
- E470: **Do now** (medium). The game waited 0.8 ms for the smallest waves (measured). Start them a picture early.
- E471: **Test on the Mac** (large). Write the card's orders on several cores.
- E472: Later. Load detail as you come near. For 10 or more different ships.
- E473: Later. Store equal parts of different ships once.
- E474: **Do now** (small). After loading, the game still asks for each man whether he has loaded.
- E475: **Do now** (medium). Things that never move are moved for each picture.
- E476: Later. Another way to group small things.
- E477: **Test on the Mac** (medium). A steady beat with the screen, and the view turning at 120.
- E478: Later. Worlds larger than memory.
- E479: **Test on the Mac** (small). Reuse the memory of passing pictures.
- E480: Later. Step back when the Mac runs low on memory.
- E481: **Do now** (small). The volume limiter sums 192 numbers for every sample. Two are enough.
- E482: Later. Sounds close together count as one.
- E483: Later. 250 battle sounds in 32 voices.
- E484: Later. Leave out sounds that others drown.
- E485: **Do now** (small). Working out a solid's sides tries every set of three corners. Loading.
- E486: **Do now** (medium). For each man, each ship's position is turned around again. Once per ship is enough.
- E487: **Do now** (small). Mixing divides three times per sample for each voice.
- E488: **Do now** (small). Making our sounds at the start uses slow sums throughout.
- E489: Later. Four voices at once.
- E490: Later. Sound from all around for crowds, surf and rain.
- E491: Later. Smaller sounds in memory.
- E492: **Do now** (small). Choosing detail walks up each model's family tree, which also blocks other work.
- E493: **Do now** (small). The sound thread asks for memory, a known cause of clicks.
- E494: Later. Rooms that echo: one shared echo for each room.
- E495: Later. Each room's echo from its own size and walls. We know them already from the light.
- E496: Later. Creaks and knocks made live from the thing that was hit.
- E497: Later. Wind, rain and surf made live.
- E498: **Do now** (small). In dry wind, the sound of rain is still worked out.
- E499: No. Worse sound for muffled voices. Tiny gain.
- E500: Duplicate or rival of E464, which is better.
