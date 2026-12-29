# Water aboard: real water, held in by the ship

**Replaces** the present water on deck (`water/pools.rs`, `aboard_film.wesl`). Owner of the plan: the lead session. Built by two threads, see [Who does what](#who-does-what).

`@saaf1`, 2026-12-28, watching a storm on the laptop: "Once it's inside the ship, it does not behave naturally. The water outside is much better. It gets things wet, tries to mimic what a puddle would look like, and then it just kind of vanishes. With that amount of water, it should be rolling around the ship. You should be calculating water that's inside the ship and is contained by the sides. It still looks like water comes in through the wall, when it should clearly be coming from over. It looks like a projection onto the ship."

## What is wrong
Found by reading the code. Gemini read it on its own and found the same first cause ([round 20](../research/round20/1-water-aboard.md)).

| What one sees | Why |
|---|---|
| Looks projected | The water has no surface. It is a color painted on the planks' own triangles: half a metre of it has no height, no front, and no line where it meets a rail, a gun or a leg |
| Vanishes | `LOSES` takes 9% of all water every second, anywhere on deck. The whole calculation also starts again from a dry deck every 5 s, and the old one is faded out like a picture. Nothing older than about 25 s can exist |
| Doesn't roll around | Only her lean moves it, smoothed and half a second late. Her stopping, dropping and whipping back don't. Drag is heavy, and speed and depth are capped |
| Comes through the wall | It appears in an oval on deck, 1.2 m inside the rail, while the spray in the air is drawn by something else that knows nothing of it. The sea outside is the cause of neither |
| Hits nothing | It has no weight and pushes nobody |

So this isn't tuned further. It is built again.

## What it becomes
**One body of water for each ship.** What came in, less what ran out, is what is there. Always.

1. **Held by the ship.** Bulwarks, masts, guns, hatch edges and steps have real heights. Water stops at them, climbs, and goes over if it is high enough.
2. **Comes in only where the sea stands higher than an edge:** the rail, or the sill of an open gun port. How much follows from how high and how fast the sea is there. Goes out by the same rule at the same places, and through the scuppers. **Nothing else may add or remove any,** except what wets the wood.
3. **Moves by what it feels:** gravity in the ship's own frame, with her speeding up, stopping, heaving, pitching and rolling. In a storm that pushes as hard as her lean does.
4. **Has momentum.** The full shallow-water equations, not the flood model of today, which leaves out the term that makes a rolling front. Squares of about 0.2 m, 60 steps a second.
5. **Remembers.** It goes on for as long as the ship does, worked out in the fixed steps like `Trails`, and is saved and loaded with everything else. This drops "a moment looks the same however one got there" for a deck: a jump in time has to play what lies between, as physics does.
6. **Has a surface of its own:** a mesh as high as the water is, colored and mirrored **by the same code as the sea outside**. Planks show through by how much water one really looks through. A line of foam where it meets things. The painted film stays only for wet wood.
7. **One sheet from sea to deck.** What crosses the rail is drawn from the crest outside, over the cap of the rail, down to where the calculation puts it. Same water, same amount, same moment.
8. **Has weight and force.** Later step: it makes her lean, slows her roll, knocks people off their feet and moves what is loose.

**Plain inputs, so other things can use it:** floor heights, walls, openings with a sill, the level outside each opening, and the pull and turning it feels. It doesn't know what a ship is. A boat being bailed, a flooded hold, a pool, a bucket or a giant's splash are the same thing. `Poured` stays, as one more way in.

## Targets
Pictures: [`l/`](https://github.com/SAAF1/Game-engine/tree/gemini/pictures/docs/research/pictures/l) on `gemini/pictures`, above all `03`, `05`, `11` and `12`. Three bands: a thin clear apron with a white edge, a tumbling white front, and dark clear water behind it. **Never white all over.**

| For a 25 m brig (Gemini, partly guesses) | Strong wind | Storm |
|---|---|---|
| Comes aboard in one wave | 2 to 6 m³ | 12 to 35 m³ |
| Deep at the low side | 0.2 to 0.45 m | 0.6 to 1.1 m |
| Crosses the deck in | 2 to 3 s | 1 to 2 s |
| Deck clear again after | 10 to 20 s | 25 to 45 s |

Cost: at most **0.5 ms** of the main thread for the nearest ship and 0.7 ms of the graphics card with a full deck, on the M1 Pro. Ships far off get larger squares or none. A dry ship costs nothing.

**Proposed savings.** Gemini's ideas for this, to weigh when it is built. Options, not decisions, and none is measured unless it says so. What the numbers mean: [SAVINGS.md](../SAVINGS.md).
- **Today's waste:** 40 copies of the water where 12 would do (E160), work on dry ships (E162).
- **A thin sheet on deck, loose pieces only in the air** (E153). A large change.
- **Flooded holds:** a cheaper way for deep water (E159). One budget for all ships (E156), and water that stopped moving costs nothing (E155).
- **`@saaf1`'s own picture of water in groups** that hold together and tear apart (E173, E174), also for bow waves and splashes of balls (E195).
- **Much larger places:** store water only where there is some (E172).

## Proof, before anyone calls it good
- **The book balances:** in − out − aboard = 0 to a millionth, over 5 minutes of storm.
- **It sloshes at the right pace:** in a closed box, the time of one swing is within 3% of 2 × length ÷ √(g × depth). A burst dam runs as fast as the known answer says, within 10%.
- **At rest it is level,** over uneven floors and at any lean, and stays still.
- **Nothing through the wall:** with the sea below every edge, not a drop comes in.
- **Stop her hard:** the water runs forward, climbs the front bulwark and comes back.
- **A film,** not only stills: 20 s of storm from the deck and from the mast, at the ship's own speed. The lead looks at it as a harsh stranger would, asks "is that water *in* the ship?", and shows `@saaf1`.

## Who does what
| | Files | First result |
|---|---|---|
| **A. The water** (thread Splash) | New `crates/eng-ocean/src/basin.rs`, without Bevy. Then `pools.rs`, `aboard.rs`, `blows.rs`, `spouts.rs` | The solver with its proofs. Then storm water in and out at the edges |
| **B. The surface** (new thread Deck) | New `water/aboard_surface.rs` and `.wesl`, then the sheet over the rail. No solver files | The surface over a made-up slosh, then over A's |

They meet in one plain struct, written first by A and pushed within the hour: the grid's size and place in the ship's space, and for each square floor, depth, foam and speed, for the last two steps, so B can blend between them.

Order: A1 solver, B1 surface → joined and filmed → A2 sea over edges and ports, B2 the sheet → A3 weight and force, behind a value in the scene until the physics gates pass with it → A4 the decks below.

**A4, the decks below** (the owner asked, 2026-12-28). Each deck and the hold is a holder of its own. What goes down a hatch, stairs or a gun port is counted (`flows`) and comes out below: exactly as many cubic metres, so a hold fills only as fast as water gets in, over minutes. It stands level, runs to the low side, rises to the deck above and then comes up through the hatch. Its weight presses her lower and makes her slow to come back, so more comes in: a ship can founder. Pumps and bailing take water out. A deck nobody can look into needs only its amount and its level, not its waves. Needs A3, and item 7 of [REQ-capsize-holds-and-falling-decks](../../collab/requests/REQ-capsize-holds-and-falling-decks.md).
