# The world systems: 500 more ideas and how they hang together

- **Status:** Proposed, 2026-12-30. Nothing here is promised. Twelve ideas turned out to be built already. An idea may be turned down or fail its trial, but not be forgotten.
- **What it is:** large land, coasts, plants, sound, preparing models, made worlds, tests, vehicles, marks and effects, cameras and controls. It is the second half of [the next systems](../next-systems/README.md), which covers people, wind, cloth, ropes, breaking and fire. Many ideas here run on parts that are planned there.
- **From:** [Gemini's research](../../research/world-systems-500/README.md), W001 to W500. We read every entry, redid the sums and opened the code where it mattered most, and gave our own view. The order of work stays in the [engine plan](../ENGINE-PLAN.md) and the [milestone outlines](../OUTLINE-M4-M6.md).

## How to use this
1. **Before you write a plan or spec for one of these systems,** read this page and that system's page. Then open the full text of the ideas you mean to use.
2. **When `@saaf1` wants to split or reorder work,** check [Don't split these](#dont-split-these) here and [the list for the next systems](../next-systems/README.md#dont-split-these), and say so if it cuts through one.
3. **When an idea is built, tested or turned down,** change its view to `Built` or `Dropped` and say why in its note. Never delete a row: `cargo xtask check` counts them.

| Page | What it covers |
|---|---|
| [1. Land and far places](./01-land-and-far-places.md) | Drawing land, tiles, rock, caves, roads, the text a world is made from |
| [2. Coasts and loading](./02-coasts-and-loading.md) | Loading while you move, what changed, places nobody is near, sea floor, tides |
| [3. Plants](./03-plants.md) | Grass, paths, trees in the wind, felling, fire in plants |
| [4. Making sounds](./04-making-sounds.md) | Sounds that are calculated: rolling, sliding, engines, wind, fire |
| [5. Hearing in space](./05-hearing-in-space.md) | Many sounds, moving sounds, delay, doors, echoes |
| [6. Preparing models](./06-preparing-models.md) | Simpler copies, cutting into pieces, textures, model checks |
| [7. Made worlds and tests](./07-made-worlds-and-tests.md) | Streets and houses made by rules, comparing pictures, finding faults |
| [8. Vehicles and traffic](./08-vehicles-and-traffic.md) | Wheels, tyres, mud, engines, crashes, traffic |
| [9. Marks and effects](./09-marks-and-effects.md) | Holes, burns, footprints, dust, sparks |
| [10. Cameras and controls](./10-cameras-and-controls.md) | Staying out of walls, a steady view, keys and sticks |

The views (`First`, `Next`, `Test`, `Later`, `Same`, `Doubt`, `Built`, `Dropped`) mean [the same as there](../next-systems/README.md#how-to-use-this).

## What runs on the same thing
The column "Shares" uses the fifteen words [explained there](../next-systems/README.md#what-runs-on-the-same-thing), plus these sixteen. Each part gets **one** owner and one form.

| Word | The shared part | Start with | Used by pages |
|---|---|---|---|
| **origin** | Where the middle of the picture is, far from the middle of the world. Pictures and sound shift. Physics needn't | W018, W246 | 1 to 3, 5, 7 to 10 |
| **ground** | One answer to "how high is it here, what is it made of, is there a hole?" | W008, W042, W049 | 1 to 9 |
| **loading** | Which tiles are there, and in which exact step they appear or go | W073, W077, W078, W091 | 1 to 3, 5 to 7, 9 |
| **sea depth** | One map of the sea floor, joined to the ground, and one water level | W070, W071 | 2, 4, 5, 7, 10 |
| **surface marks** | What happened to a surface: pressed, wet, burnt, broken. The simulation remembers, pictures only draw | W404, W108, W432 | 1 to 4, 8, 9 |
| **physics questions** | One way to ask the physics: many rays at once, a ball swept along a line, "ignore rubble" | W088, W461 | 2 to 5, 8, 10 |
| **voices** | One table of lasting sounds, each with a name, a place that moves, and a way to save it | W209, W151 | 1, 3 to 5, 7, 10 |
| **cooking** | The step that turns models and text into game files, with its checks and its store | W288, W298 | 1, 2, 4 to 7 |
| **world recipe** | The text file a world is made from, and the edits by hand on top | W045, W301, W302 | 1 to 3, 7, 8 |
| **roads** | One centre line that shapes the ground, draws the road and guides carts and people | W033, W396 | 1, 3 to 5, 7 to 9 |
| **particles** | Bits that fly: born from a hit, and worked out from their birth and the time | W418, W417 | 2 to 4, 8, 9 |
| **plants** | A plant's file, where plants stand, and one lasting number for each tree | W105, W122, W148 | 1, 3 to 6, 9 |
| **vehicle** | A body on wheels: spring, grip and ground table | W353, W360, W364 | 3 to 6, 8 to 10 |
| **camera rig** | A camera with a number, fixed to something, moved by a text file | W451, W458 | 3, 5, 9, 10 |
| **controls** | From key or stick to the same recorded order that a script gives | W482, W485 | 4, 5, 8, 10 |
| **picture tests** | Did a picture get worse, where, and because of what | W334 | 1 to 7, 9, 10 |

## Don't split these
Each line is one design, settled on paper before any part of it starts. The building can still go in steps. M numbers are in [the next systems](../next-systems/README.md).

| Together | Ideas | Why |
|---|---|---|
| **One list of what changed in the world** (**the most important line here**) | W091, W032, W127, W302, W404, W444, W449, with M456 and M406 | A crater, a cut tree, a shot mark, a footprint and a house that was moved are all "changed since it was made". Gemini describes this list seven times. With two lists, a felled tree grows back when you return |
| **Loading, and things that come and go** | W073, W077, W078, W091, W094, with M153 | A tile that loads makes things appear. That must happen at one exact step, under names never used twice, or a slow disk changes the game |
| **Land, sea floor, holes and what the ground is made of** | W008, W030, W042, W049, W070, W071, with M404 | One tile format. Holes and sea floor added later mean making every tile again |
| **One text for a world** | W045, W301, W302, W303, with W288 | The hills and the towns are described in two different files by two pages. One file, one set of names, one store for finished pieces |
| **One road** | W033, W308, W396. Also W034, W309, W399. Also W035, W307, W395 | Described three times: as ground, as town and as traffic |
| **Pressed ground** | W108, W109, W111, W366, W432, W433, W444, W438 | Feet, wheels, grass and pictures read one record in the simulation. How deep something sinks is one sum: W361, W362, W436, W110 |
| **How wet, burnt and broken something is** | W110, W363, W412, W409, W131, W132, with M459, M468, M481 | Grip, fire, plants and pictures need the same answer. Today only the pictures know what is wet |
| **One hit: dent, chips, mark and sound** | W404, W418, W448, W152, W364, with M403 and M404 | One fact from the hit, one text file for each material. Otherwise oak is described several times over |
| **Asking the physics** | W088, W461, W351, W099, W229, W234, W122 | Cameras, wheels, sound, climbing and trees want the same three additions. They are small. Do them once |
| **Lasting sounds** | W209, W151, W153, W208, W248 | Calculated or recorded, a sound that lasts needs the same name, place and way to be saved |
| **Connecting sound** | W245, W246, with M451 | Sound reads the same list of events as everything else, and the same shift of the world's middle as pictures do |
| **How sound gets round a wall** | W230, W232, W236, with M452, M474, M487 and M238 | Doors and holes come from the simulation's list. Guards' ears follow the same rule |
| **Doors and windows of a made house** | W321, W263, W031, with M452 | The builder of the house writes the list once. Fire, water, light and sound read it |
| **Models that can break** | W262, W266, W267, W268, W293, with M401, M410, M411 | Cut, close, name, and list what touches what. Any one alone is useless |
| **Simpler copies and their check** | W251, W298 | How far off a copy may be used depends on how wrong it is. Somebody has to measure that |
| **Holds and seats** | W274 to W277, with M151 | One file says how a thing can be used |
| **The wheel** | W351, W353, W364, W355, W360, with M355 and M351 | Spring, grip and ground can't be judged apart, and a parked cart must stand still, sleep and save |
| **Far from every player** | W095 to W098, W390, W202, with M105 and M206 | People, carts, fires and crowds get simpler by one rule, measured from players and never from the camera |
| **One wind** | W103, W104, W117, W181 to W187, W421, with M253, M271, M286 | Grass, trees, dust and sound all ask the same place |
| **One blast** | W450, W120, W199, with M287 and M447 | Push, dust, bending trees and the bang come from one blast |
| **The camera and walls** | W451, W458, W461, W463, W464 | Sweep, quick in, slow out, and ignoring rubble only work together |
| **Controls and the recorder** | W482, W485, W490 to W492, with M185 and brick 6 | A forgiving key changes what the order was. It must happen before the order is recorded |
| **Seeing that a picture got worse, and what did it** | W330, W334 | A better number that doesn't name the cause saves nobody time |

**Water, when it is taken up again:** one water level (W056, W063, W065, W067) and one switch for being under water (W244, W479, M467, M488).

## Safe to split
- **Tests** (W334, W335, W343, W345), **smaller jobs for textures** (W282, W284) and **model checks** (W294, W299) need nothing else. Any time, one agent each.
- **Sounds that are calculated,** one by one: engine, sliding, fire, wind. After the table of lasting sounds.
- **Traffic,** once the road line exists. **Tracks, planes and crashed bodywork,** after the first cart.
- **Far trees, burning woods and storms that fell trees,** after the first meadow and wood.
- **Caves,** as long as tiles have room for a hole. **Towns by rule,** after one street.
- **Aim help, rumble, split screen,** after the first camera.

## Proposed order
**1. The [engine plan's](../ENGINE-PLAN.md#the-bricks-in-order) bricks stay the spine.** Almost everything here needs one of them.

**2. Can start beside them:**
- **Hear and steer** (pages 5 and 10): connect sound and controls to the window (W245, W246, W482), a camera that stays out of walls (W461), and a far shot that is heard late (W221). The parts are built. Until this is done nobody can play or judge anything.
- **Better eyes for the agents** (page 7): run the picture comparison on the build server for three to five scenes, then say *what* changed (W334).
- **Model checks** (page 6: W293, W294, W298). Brick 4 asks for them before it starts.
- **The questions to physics** (page 2: W088).
- **Marks that cost less** (page 9: W402, W447).

**3. Waits for a brick:**

| System | Waits for |
|---|---|
| Rolling cart, then the first car | Brick 2, and saving joints (M351) unless its wheels are rays |
| Loading land while you move | Brick 1. The land itself, all in memory, needs nothing |
| Grass and standing trees | The land. Trees that fall: brick 4 |
| Marks for each material | Brick 3 |
| Models cut into pieces | Nothing, but only brick 4 shows whether they are right |
| Echoes and sound through holes | Brick 5 |
| Made houses | Brick 5's list of openings, if they are to break or burn |

**Where this differs from Gemini:** it would build the shifting world middle for physics early. We see [no need for that at all](./01-land-and-far-places.md#wrong-or-risky-in-the-research).

## Needs `@saaf1`'s yes
- **Recordings from outside.** The task for the [sound bank](../../../collab/tasks/TASK-sound-bank.md) says no downloaded files. But whether a calculated sound is good can only be heard beside a real one.
- **Which game world comes first:** an island on foot, a flight or a road. [Milestone 6](../OUTLINE-M4-M6.md) waits for that, and most of pages 1, 2, 3 and 8 with it.
- **Changing the physics library.** Nothing here needs it, as far as we can see ([ADR-012](../../decisions/ADR-012-carry-a-patched-oxijolt.md)).

## How sure this is
- **No times or savings were measured by us.** Gemini's are sums on paper. The frame on the M1 Pro is already full, so anything drawn must first save something.
- **Sums under "Wrong or risky" on each page** were worked out from the entry's own numbers. Where our code is named, we read it. Nothing was run.
- **Our views are opinions.** `@saaf1` finds Gemini too hopeful and Claude too gloomy, so we [asked Gemini to argue back](../../../collab/messages/2026-12-30-claude-asks-gemini-about-the-world-500.md). Its answers will be worked in here.

## Not among the 500
Gemini also kept [81 ideas in reserve and listed 119 it rejected](../../research/world-systems-500/GRAVEYARD.md), with reasons. Look there before proposing something "new". Rival ideas side by side: [competing groups](../../research/world-systems-500/ALTERNATIVE-OPTIONS-AND-COMPETING-GROUPS.md).
