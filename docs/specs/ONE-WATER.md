# One water: the trial

**State: switched on for good.** `@saaf1`, 2026-12-28: "the new version of the water should be accepted as is, but it should be merged into the main engine ... I didn't intend that we should go back to the old way of doing things". So this is the water aboard, with its known faults, and [the old one](./WATER-ABOARD.md) goes once the new one is timed on the Mac. No more work on its looks for now.

Every ship whose scenario says `loose: ()` has it. Only the nearest ship's is drawn so far. An earlier note here said the new water was "not good enough to replace anything"; that was the agent's reading, not `@saaf1`'s decision.

`@saaf1`: "make this real water particles in a single not hodge podge system ... we don't want to end up back where we are with unreal water and hodge podge of systems duct taped together". Also: "looks like a curtain, not like liquid, especially around the hatch".

Two searches that didn't know of each other came to the same answer: [ours](../research/deep-water/DESIGN.md), with a small prototype and [pictures](https://github.com/SAAF1/Game-engine/tree/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-28-one-water), and [Gemini's](../research/round24/1-answer.md).

## Known faults, for whoever takes it up again
What `@saaf1` saw: water that clumps and slides about as white puddles, a straight dry edge beside the hatch, water that appears from nowhere on deck, none that spreads, thins out and leaves wet wood behind. The cause is the choice of method, not its tuning:
- **A piece of 2 litres can't become thin water.** It is a ball of 16 cm, and a puddle of 5 mm would need thousands of far smaller ones. Everything tried in the drawing only hid that.
- **The cells of 20 cm are coarser than the wood.** The dry strip beside the hatch is most likely wall in the simulation, because the rim's cells are taken as solid all the way out. Not proven: look at `Tank::kind` beside the rim. Two rules of the drawing can add to it: narrow floors get no level (`beads/field.rs`), and `lit.wesl` leaves out lying water without a floor straight below.
- **It is born a little inside the edge.** A repair (`from_edge`) is on branch `night/liquid`, commit `1c929100`, not merged: it changes the same lines as the wave that climbs the side. Not looked at in motion.

Speed was not the reason: moving and drawing it cost 3.5 ms of the card and 1.9 ms of the frame on the Mac (job 87, part 8).

**Try next time:** one thin layer on deck that runs downhill, thins out, drains and leaves the wood wet (`eng_ocean::basin` solves those equations already, on squares of 20 cm; it needs about 10 cm and a new drawing), and pieces only in the air, with one exact handover between the two. Say first to `@saaf1` that this is two kinds of water and not one. Of the drawing, `level.wgsl` (smooth surface, ragged thin edge, streaks along the flow) needs only height, depth, air and speed for each square, which `basin` has. Drying and the way onto wood can stay too. `level.rs`, which guesses floors and shores, goes. Untried.

**Worth keeping as it is:** the sea that climbs a side (`water/rise.rs`, only with loose water so far), wet wood that dries (`beads/damp.rs`), and the exact book. The last work (`--no-splashes` to compare, and what was found with it) is on the same branch, up to `516b6b66`, with a list of open faults in its `TASK-night-water.md`: falling water needs neighbouring pieces drawn as one sheet, larger pieces only made larger clumps.

## The idea
**All loose water is one kind of thing: pieces of a few litres. The processor moves them, and they are the only truth. The card only draws them.** A millilitre is in exactly one of three forms:

| Form | What | Where |
|---|---|---|
| **Sea** | The wave formula ships float on, with dents and rings where water left or came back | `eng-ocean`, as today |
| **Pieces** | Everything loose: over the rail, in the air, on deck, down a hatch, in the hold, out of a scupper | New, in `eng-ocean`. Knows neither Bevy, ships nor weather |
| **Wet** | What sticks to wood, cloth and skin | `film.rs`, fed by pieces only |

**Beads** are how a piece is drawn: 2 to 64 each, by distance. They hold no water, decide nothing, are read by nobody and stay within 50 cm of their piece. So they aren't a fourth form.

**Why it is cheap:** the first liquid got its pressure from springiness and touched every piece 4 times a picture, with 27 cells each. On the Mac pieces are dear, cells nearly free. Here pressure is worked out in the cells, once a step, and each piece is touched once, with 8 cells.

**The handover:** what stands above a sill, or is thrown by a hit or a breaking crest, leaves the sea as pieces with the same amount and speed, and the sea gets a dent. A piece that is under the sea and outside a hull gives its amount and push back as a ring. One function, `move(millilitres, from, to)`, is the only way water changes its form. Whole numbers.

## What we decided between the two
| | Choice | Why |
|---|---|---|
| Cells and pieces | 20 cm and 2 l to start, both plain settings. Try 25 cm and 4 l | The first is tried, the second is half as dear |
| Pressure | "No cell fuller than full, never pull", as in the prototype, then a second round for crowding | The book balanced over 150 s and 72 m³; a longer run (216 s) didn't blow up, but its book was not checked |
| Merging pieces | Only in flooded holds, 8 l, by place, never by camera. Later | Gemini tried it for the whole ship and dropped it: a deck wave has no deep water |
| Beads | Set on the water level read from the cells where water lies; carried by the cells' speed where it flies | The first turned pebbles into water in our pictures. The second is Gemini's cure for upright streaks |
| **Groups that carry drops** (`@saaf1`'s idea, [written up by Gemini](../research/round24/4-rescue-notes-for-claude.md), section 9) | Taken for how water moves in detail: a piece also carries its **stretch and spin** (3 × 3 numbers the cells give for nearly nothing), its beads ride on them and on the pieces around it, as skin rides on bones, and **let go** when it is pulled too far, hits hard or meets the wind. In open air and at sea a piece may be far bigger | One shared speed per piece made the upright streaks. Not taken: a few hundred big groups on deck too. They can't lie level as a puddle, part round a mast or run through a scupper; there water must press on water, which the cells do |
| Tearing | From where the pieces are. **No cut-out pattern** over a finished sheet until everything else has failed | A pattern of holes is the old fault again: paint instead of water |
| More cores | Several for one ship only if one is too slow | Simpler |

## Tests, most doubtful first
| # | Test | Go if | Who |
|---|---|---|---|
| 1 | **Look and drawing cost.** A recorded run drawn in the engine: deck wave and hatch fall from 1 m, 150,000 beads, all passes | At most 2.5 ms on the Mac. No curtain, balls, jelly or cut-out holes | Drawing |
| 2 | **The processor on the Mac.** 10,000 pieces; 60 m³ in a hold; four ships at once | At most 3.5, 5 and 6 ms a step | Pieces |
| 3 | **Rest and book.** 10 minutes rolling, then still | 0 ml lost, level within 2 cm, no jitter | Pieces |
| 4 | **The joint at the rail**, with the real sea and hull | Nobody can point to it | Both |
| 5 | **Same answer** on Mac and server, 10 minutes | Same check number | Pieces |
| 6 | **Push on hull and men** | Weight within 5% of amount times density | Pieces |
| 7 | **Steep**: 60 degrees, then over | No leaks, level stays flat | Pieces |
| 8 | **Swap and delete**, storm and battle | At most 3 ms net, the old files gone, `@saaf1` has seen the film | Lead |

**Where it stands, 05:45 UTC 28 December** (Mac jobs 52 to 54):
- **2: passed on the Mac.** Deck 1.89 ms, full hold 4.74, four decks 1.88, four full holds 4.94. With stretch and spin 1.98, 5.09 (just over), 2.04, 5.40.
- **3: passed on the server.** 10 minutes of rolling, 0 ml lost, level again within 2 cm. A broken dam lets through 88 to 105% of Ritter's solution.
- **5: passed.** Same bits on Mac and server after 10 minutes.
- **7, the water's part: passed on the server** at 60, 120 and 180 degrees.
- **1: fast enough, not good enough yet.** Drawing with at most 150,000 beads near by went from 16.3 to 3.0 ms on the Mac, 2.4 to 2.8 with 75,000 at the hardest moment, under 2.1 when most of it lies. The card now hides covered beads, and lying water is drawn from the level. The sea's own color is still missing and will cost more. Looks: falling water is gray smoke, drops are soap bubbles.

**Test 4, as it stands, 10:30 UTC 28 December** (`storm_loose`, 120 s, on the server; the details are in the [task](../../collab/tasks/TASK-night-water.md)): **the handover works, the test is not passed yet.**
- Works: one truth. The simulation lists what comes in (`Sim::came`: time, place, amount, speed, width), and the spray over the rail is made from that list alone. No burst without water aboard: the four at 26 to 26.8 s are gone. A test checks that the list is all that came in.
- Works: at 66 to 70 s 14 m³ come over the rail, with 10.7 on deck at once, and run round the mast and down the hatch. In 120 s 43.5 m³ come over the rail and 6.5 through holes. 4.3 ms a step on the server.
- Mended: clear green rags hung up to a metre over the rail. That was the old drawn sheet, on top of the same water from the tank. Now the list gives only drops: [before above, after below](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-28-night/new-water/rail-close-before-above-after-below.jpg).
- Open: between the sea outside and the water inside there are only drops, no body of water that bends over the rail. In a very high wave that will show.
- Mended: the spray ended in upright edges and left in blocks, because the list was put together in pieces of 2.5 m and half a second. Now the pieces overlap and thin out toward each other: [before left, after right](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-28-night/new-water/rail-edges-before-left-after-right.jpg).
- Most likely not a fault: square drops close up. The same drops are [square at 5 pictures a second and slanted flecks at 24](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-28-night/new-water/rail-drops-5-a-second-left-24-right.jpg): the smoothing over time has too little to go by in slow films from the server. To be looked at on the Mac.
- Open: fine drops of the spray outside that the wind carries over the rail are only drawn, not in the tank.
- Open: the Mac has played it only with the rags still there (job 75). `@saaf1` and the Mac decide whether anybody can point to the joint.

If 1 fails after honest tuning, draw the falling part from a small 3D grid of density; the truth stays as it is. If 2 fails by more than two times, stop and think again.

## Rules
- **Three forms.** A new water file that is none of them is refused.
- Every drawn drop names its piece. Foam is air a piece carries: hits add it, time takes it away. Curtains, crowns, puddles and drips have no code of their own.
- Plain inputs: walls, openings, pull and turning, wind, water put in (place, amount, speed, time). A cannonball, a waterfall or a giant uses the same.
- Weight, depth, speed and push are known on the processor in every step, the same on every machine. Nothing is read back from the card.
- Off by default. **What it replaces goes in the same change that replaces it:** `basin`, `lumps`, `held`, `aboard*`, `splash`, `drops`, `spray`, `spouts`, `pools`, the drawn half of `blows`, `liquid/`. About 7,000 lines.

## Kept from before
**Not merged, waiting:** `night/swell` a1578322 (take the fix in cf145b1f: crests missed after time was set back), `night/splash` 05e891a5, `night/deck` fb786779 (take the shader check in 954f6ceb), `night/liquid` 3ec27ae9 (its walls as distances and its one skin may serve again).

**A fault to mend here:** in rain, water in the air vanishes before the sky. Far rain goes by depth and see-through water writes none.

**For the sea, separately:** waves that shade each other, near, middle and far sea as separate programs, half-size numbers in the coloring. From Gemini's [drawing tricks](../research/water-rendering-tricks.md).
