# One water: the recommended design

Every number is marked **[measured Mac]** (the project's own Mac runs), **[measured here]** (my prototype, one core of a 2.6 GHz server, not a Mac), **[worked out]** or **[guess]**. Links are in SOURCES.md.

## 1. The answer in short

**All loose water is one kind of thing: pieces of about two litres. The processor moves them, and they are the only truth. The graphics card only draws them, each as a small swarm of beads.**

There are three forms, and any millilitre is in exactly one:

1. **Sea**: the wave formula ships already float on.
2. **Pieces**: everything loose. Coming over the rail, flying, lying on deck, pouring down a hatch, filling the hold, running out of a scupper.
3. **Wet**: the thin layer that stuck to wood, cloth and skin.

**Why it is so much cheaper.** Today's liquid gets its pressure from springiness, which needs 240 steps a second, and every step touches every piece. The Mac shows pieces are dear and cells nearly free (393,120 cells: 0.51 ms; 50,000 pieces: 7.57 ms [measured Mac]). So pressure is worked out in the cells, and each piece is moved once. Far fewer pieces are then needed, because the look comes from beads that nobody pushes.

### Is ONE-WATER.md truly one system?
Not yet. It has one receipt book, which is right, but Basin, Lump, Pieces and Liquid are four descriptions of the same loose water, each with its own rules. Liquid is also a second picture that nothing listens to: the book says one thing and the eye sees another. It is the next hodge podge with better names. Keep its book, its "one skin" rule and its Sheet. Replace the other forms by one.

## 2. What I tested
A slice of deck, 7 m wide and 6 m long, rolling 12 degrees each way in 7 s, with rail, mast, raised hatch, room below and scuppers. One sea of 14.4 m³ comes over the rail. Cells of 20 cm, pieces of 2 litres, 60 steps a second.

| Question | Result [measured here] |
|---|---|
| Pieces needed | 7,182 at most for 14.4 m³ |
| Does the book balance? | Yes, to the 6 decimals printed, at every step of a 150 s run: five seas, 71.8 m³ taken aboard, up to 21,020 pieces. Ten minutes was the aim and is still to do |
| Does it stay sane? | No blow-up in 216 s and eight seas (a second run, cut off by my time limit). The hold filled to 61 m³ |
| Does crowding lose volume? | Second solve cut the worst cell from 4.5 to 2.5 times full; usually about 1.5. Good, not finished |
| Cost, plain unoptimised code | 4.4 ms a step for 6,000 pieces and 1,750 full cells; 8.8 ms for 11,900 and 3,300. About 450 ns a piece, 1 µs a cell |
| Cost of the piece loops when laid out well | 85 ns a piece. A separate bench with simplified weights, so a target, not a result |
| 30 steps a second | Holds together; more crowding, foam needs retuning |
| 8-litre pieces | 1,794 pieces. Fine in deep water, lumpy in thin water |
| 10 beads a piece instead of 32 | Nearly the same from 3 m |

**What I saw** ([pictures](https://github.com/SAAF1/Game-engine/tree/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-28-one-water)): the sea folds over the rail, runs white across the deck, splits round the mast and climbs it, wraps the hatch, pours in, piles up on the low side, goes dark and clear, and drains back leaving wet planks. No rule was written for any of those. **Not good enough yet:** water falling through the hatch reads as torn water, but it still has some upright streaks and its top follows the square hatch too neatly. The sheet leaving the rail is too busy. Foam is flat white. These are rough still pictures at 640x360 with crude light.

**Not tested:** anything on the Mac's graphics card, the joint with the real sea, push on hull and men, heel beyond 12 degrees, being upside down, a curved hull, equal answers on two machines.

## 3. How it works

### One step, 60 times a second, per ship, on the processor
1. **Take from the sea.** At each rail or opening cell: how far the sea stands above the sill, times its speed relative to the ship. The amount is added up in whole millilitres until it makes a piece.
2. **Give to the cells.** Each piece gives its amount and speed to the 8 nearest cell points.
3. **Pull.** Gravity and the ship's own turning, in the ship's axes. Wind drags on water not resting on anything.
4. **Pressure.** Cells may not get fuller than full. Pressure only pushes, never sucks, so water tears. A part-full bottom cell counts its fill as its depth, so thin water runs downhill.
5. **Room.** Pieces that crowded are moved apart without gaining speed.
6. **Move the pieces once.** Walls stop them. Free pieces simply fly.
7. **Wet and give back.** Pieces leave a little on what they touch. Pieces outside the hull and under the sea return to it.

Pieces are 2 litres on decks and in the air, 8 litres in deep or flooded places. That depends on the place, **never on the camera**. Two pieces become one, or one becomes two, with the same total amount, middle and speed.

### The exact handovers
One function, `move(millilitres, from, to)`, is the only way water changes form. Amounts are whole numbers, so nothing is lost to rounding.

| From, to | When | Kept | Why nobody sees it |
|---|---|---|---|
| Sea to Piece | Sea stands above rail or sill, or is thrown by a hit | amount, speed; the sea gets a dent of the same size | Born in a 40 cm band outside the rail, under the sea's skin, already moving with it. Birth times scattered inside the step, so no rows |
| Piece to Sea | Middle of the piece is under the sea, outside a hull | amount, push (as a ring wave), air (as sea foam) | Beads sink under the skin before they vanish |
| Piece to Wet | It touches a dry-enough surface | amount, up to about 0.2 l/m² [guess] | The surface goes dark and shiny where water went |
| Wet to Piece | Enough has gathered at an edge | amount | It is a drip |
| Wet to nothing | Drying | booked as dried | Slow |

**Why this is not duct tape.** Sea is the same water where nothing pulls it apart; Wet is water too thin to flow. Everything a person would call loose water has one form and one rule. Bead and piece aren't two forms: beads hold no water, decide nothing and are never read. They are how a piece is drawn. A limit makes that true: a bead may be at most 50 cm from its piece.

**The book:** came aboard = in pieces + in wet + given back + dried, checked every step in whole millilitres.

### Pushing ship and men, the same on every machine
The pressure on each wall cell times its area gives push and turn on the hull. It is used in the next ship step, always exactly one step later, so nobody waits. Men, barrels and guns ask the same cells for depth and speed. To give equal answers: one task per ship, fixed order, plain add, multiply, divide and square root, no system sine, no reading from the card. This is not tested yet; test 6 decides.

### Becoming one skin
1. Each piece has a set of beads with fixed home places in its shape. Lying water: wide and flat. Falling: long. Beads near the eye: 32 to 64 a piece; at a distance 10; far 2 to 4.
2. Beads that lie are set **on the water level read from the cells**. This single step turned pebbles into water in my pictures.
3. Beads are drawn as soft, stretched blobs that join, then smoothed without crossing real edges.
4. The result goes into the depth picture the sea already uses, and the sea's own shader colours both.

**Foam** is air carried by pieces: impacts add it, time removes it. **Wetness and residue** are the Wet form. **Curtains, crowns, streams, puddles and drips** have no code.

## 4. One storm sea
| Moment | Worked out | Seen |
|---|---|---|
| Crest above the rail | Flow per rail cell; pieces born in the band | The crest leans in, no joint |
| Falls inboard | Pieces fly free, dragged by wind | A thick torn sheet, dark inside, ragged ahead |
| Hits deck | Cells overfull, pressure throws water sideways, air goes in | White burst and a fast white front |
| Crosses | One layer of cells acting as shallow water | Front thins, dark clear water behind |
| Round the mast | Solid cells; pressure climbs in front | It rises, splits, leaves a gap behind |
| Down the hatch | Bottom drops away, resting weight goes to zero | Smooth lip, then tearing threads |
| In the hold | Same pieces, same rule; weight on hull | A mound, then a spreading, sloshing level |
| Ship rolls back | Pull turns; level follows | Water slides, piles on the low side |
| Scuppers | Openings in wall cells | Jets outboard, joining the sea |
| After | Wet dries; still water sleeps | Dark planks, shine in patches, drips |

## 5. Ledger

### Graphics card, worst moment: 15,000 pieces in view, up to 150,000 beads, 1707x960
| Pass, every picture | ms | From |
|---|---|---|
| Copy pieces and cells (about 1 MB) | 0.05 | [guess] |
| Move 150,000 beads: one parent, one speed lookup, one wall lookup | 0.3 to 0.6 | [worked out] 2 to 4 ns each, against 35 ns for a full piece step today |
| Draw beads, twice, soft, at half size | 0.5 to 1.0 | [worked out] plain balls cost about 0.46 at this count [measured Mac]; soft ones overlap more |
| Smooth, 3 rounds, half size, wet pixels only | 0.2 to 0.4 | [guess] |
| Edge and colour in the sea's shader | 0.2 to 0.5 | [guess] |
| **Sum** | **1.25 to 2.55** | |
| Given back by deleted passes | about 0.5 to 2 | [measured Mac], noisy |
| **Net** | **about 0 to 2; at most 2.55 if nothing comes back** | |

If it runs over: 75,000 beads (about -0.5 ms), then a tighter near ring. Both change drawing only.

### Processor, per ship, on worker threads
| Step | Now, plain code | Target |
|---|---|---|
| 10,000 pieces, give and take | 4.5 ms [worked out from measured here] | 1.0 to 1.5 ms [worked out from bench] |
| 2,500 full cells, both solves | 2.5 ms [worked out from measured here] | 1.0 to 2.0 ms [guess] |
| **A step** | **7 ms** | **2.0 to 3.5 ms** |

It replaces a basin of about 0.3 ms. Four ships are four tasks side by side. No Mac processor time is claimed. This does **not** add to the 3 ms of picture time as long as it ends inside the 16.7 ms beside other work; test 1 checks that. **The sorest case is a flooded hold:** 60 m³ is 30,000 pieces at 2 litres, so 8-litre pieces and sleeping are needed, not optional.

## 6. Complete designs compared
| | D1 Pieces + beads (chosen) | D2 Columns + pieces | D3 FLIP on the card, basin as truth | D4 Today's liquid, trimmed |
|---|---|---|---|---|
| How | This document | Lying water in columns, the rest as pieces, one shared pressure, same beads | 50,000 to 100,000 fine pieces, pressure in cells; processor keeps Basin and Lumps | MLS-MPM, fewer and softer steps |
| One truth | Yes | Yes | **No**: seen water has no weight | **No** |
| One rule | Yes | Nearly: two, joined at each edge | No | No |
| One look | Yes | Yes | Yes near, change of look far | Same |
| Changing fineness | Two sizes, same thing | Turns form at each splash | Hard edge round the close-up | Same |
| From 1 m | Good lying, fair falling | Best lying, fair falling | Best falling | Jelly or curtain |
| Card time | 1.25 to 2.55 ms [worked out] | About the same | 1.5 to 3.5 ms [worked out] | 7 to 9 ms for 50,000 [measured Mac] at 4 steps; about 2 to 2.5 at 1 step [worked out] |
| Main risk | Falling water; flooded hold | Edges pop | Two waters disagree | Too dear or too squashy |
| To build | Medium | Medium to large | Large | Small |
| Later uses | Best | Good | Poor: the game can't ask it anything | Poor |

D1 wins because it alone passes all five points. D2 is the fallback if thin water stays lumpy. If beads fall short in falling water, a 3D density grid can replace their drawing, with no change to the truth.

**Hooks:** `throw(place, amount, speed, time)`, `openings`, `solid(place)`, `depth_and_speed(place)`, `push_on(body)`. A cannonball, waterfall, sea creature, breached hull or capsize uses these with no new water code. Any box can hold cells, not only a ship.

## 7. What goes
**Deleted**, in `crates/eng-bevy/src/water/`: `spray.rs`, `splash.rs`, `splash.wesl`, `drops.wesl`, `aboard.rs`, `aboard.wesl`, `aboard_surface.rs`, `aboard_surface.wesl`, `aboard_film.wesl`, `held.rs`, `spouts.rs`, `pools.rs`, all of `liquid/`; the drawn half of `blows.rs`. In `crates/eng-ocean/src/`: `basin.rs`, `basin/`, `lumps.rs`. Roughly 7,000 lines.
**Kept and fed by pieces:** `film.rs` and `film.wesl` (become Wet), `floors.rs` (gives the solid cells), the measuring half of `blows.rs`, the sea. Basin's opening rules and book tests move over.
**Count:** ONE-WATER's six forms become three; about nine drawn water systems become the sea's skin, beads and wet. Each old one is deleted in the same change that replaces it.

## 8. How it could fail
| # | Failure | First sign | Cheap test | Way out, same system |
|---|---|---|---|---|
| 1 | Falling water still a curtain or balls | Even upright lines in one still | Hatch pour from 1 m, shown to the owner | More beads there, sideways spread from tearing; then density-grid drawing |
| 2 | Joint at the rail shows | A line of birth, or a step in colour | Film the rail from inside, slow | Wider band; draw pieces under the sea's skin longer |
| 3 | Processor too slow with flooded holds or four ships | A step over 5 ms | 60 m³ in a hold, on the Mac | 8-litre pieces, sleep, 30 steps/s |
| 4 | Water crowds, creeps or never settles | Cells over 1.3 full at rest; level off by over 2 cm | Tank at rest and rolling, 10 minutes | More solve rounds; APIC; then D2 for lying water |
| 5 | Somebody adds an effect "just for the bow" | A new water file, or a water picture not backed by pieces | A check: only `move` changes amounts; every drawn drop names its piece | Give the pieces a better throw |

Also watch: the drawn level uses the ship's own up. Steep heel and upside down need the axis nearest to the pull.

## 9. Order of tests, one day or less each
| # | Test | Go if |
|---|---|---|
| 1 | **Draw cost and look on the Mac.** 150,000 soft beads from a recorded run, all passes, no sea | At most 2.5 ms, and stills read as water |
| 2 | **Falling water.** Hatch pour from 1 m, short clip | The owner calls it water, not curtain or balls |
| 3 | **Processor cost on the Mac.** Tidy the loops: 10,000 pieces; 60 m³ hold; four ships | At most 3.5, 5 and 6 ms a step |
| 4 | **Rail joint.** Real sea, real rail | Owner can't point to the joint; book exact |
| 5 | **Rest and hours.** One hour rolling, then still | 0 ml lost; level within 2 cm; sleeps |
| 6 | **Same answer.** Mac and server, 10 minutes | Same check number |
| 7 | **Ship and men.** 20 m³ on the low side | Weight within 5% of volume times density, no jitter |
| 8 | **Steep.** 60 degrees, then over | No leaks, level stays flat |
| 9 | **Swap and delete.** Storm and battle scenes | At most 3 ms net; old files gone |

If 1 or 2 fails after one day of tuning, try density-grid drawing before anything else is built. If 3 fails by more than 2 times, stop and rethink.

## 10. Confidence
**About 70%** that this looks like real liquid at 1 m within 3 ms net on the M1 Pro [guess]. About 85% for water crossing and lying on deck, about 60% for falling water close up. It hangs on three things: the Mac's cost of soft beads, falling water, and the joint at the rail.

## 11. For whoever builds it
**Falling water, in this order:** 1. Scatter a piece's birth, and its crossing of a hatch's edge, inside the step; the prototype does so at the rail only. 2. Give beads the speed differences around their parent, so that a sheet spreads and tears: now they share one speed, probably the cause of the upright streaks. 3. Join less as water thins: sheet, threads, drops. 4. Real hatch edges: cells of 20 cm make the pour square. 5. Only then a density grid.

**Fragile in the prototype:**
- Air is gained per step, not per second: at 30 steps everything turned white. Mend this first.
- Resting weight starts at half full and rises 2.5 times as fast as the fill. It decides lying or falling, so errors pop.
- "Full" starts at 0.25, with 30 rounds of pressure and 15 of room; the room push is at most 0.4 of a cell. Fewer rounds of room are untested.
- 97% FLIP is lively but settles slowly: the tank was not level after 12 s.
- Without home places beads bunch up and holes open. Spread (1.5 to 1.6) and join limit (0.28 to 0.40) belong together.
- Smoothing over 12 to 14 cm: more smears edges, less shows pebbles.
- "Up" is the ship's own up, tried to 12 degrees only.
