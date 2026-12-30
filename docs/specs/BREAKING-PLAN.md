# Build plan: a world that can break

- **Status:** `@saaf1` approved building steps 1 and 2 (2026-12-30). **Steps 3 and on are not approved:** they need more brainstorming and planning together with `@saaf1` before anyone builds them. It says how to build [the engine plan's](./ENGINE-PLAN.md#the-bricks-in-order) bricks 1 to 5. That plan says why.
- **Asked for by `@saaf1`:** a build plan that agents can work through without anyone at hand, useful at sea first but for any game, and "a gigantic ship handmade all with individual joints out of individual pieces of wood that have real breakability, but you don't pay for any of that until you actually use it".
- **M and W numbers** are ideas sorted in `docs/specs/next-systems/` and `docs/specs/world-systems/`. Those pages are still on the branch `claude/world-systems-500-review`. Read only the ideas a step names.

## The scene it all leads to
A ball brings down a mast and holes the hull. The sea comes in, she leans, and people walk round the hole. Before that, the same code knocks down a wall on land.

## The idea in one paragraph
A thing made of 20,000 pieces is **one solid body plus a list of which piece holds which**. The list costs memory, not time. A hit wakes only the pieces it reaches: it weakens them, cuts what holds them, and looks for what no longer hangs on to anything. That comes loose as a body of its own. Only what is meant to move, such as a gun port, a wheel or a rudder, has a real joint. [Measured](./ENGINE-PLAN.md#not-sure-yet): about 3 ms in all for a hit on a body of 20,000 parts, 0.01 ms for the same body at rest.

## Settled before any code
One owner and one form each. A step may not make a second one.

| # | Shared thing | The rule | From |
|---|---|---|---|
| 1 | **Names** | Every object and every piece has a name that is never used again, also after it is gone. [Two kinds](./COME-AND-GO.md#the-design): made with the world, or born later. Nothing outside physics uses a place in a list | M153, M202, M401 |
| 2 | **Order in a step** | Orders, physics, hits, damage, what is loose, new pieces, removals, facts out. Loops go by [sequence number](./COME-AND-GO.md#the-design), new pieces are born by the parent's sequence, then their lowest piece number. A new piece can't break before the next step | M406 |
| 3 | **What changed** | One [record](./COME-AND-GO.md#the-design) per world of everything that differs from how it was made: gone, moved, damaged, open. Whatever writes it also puts it among the step's facts (8). It begins as the list of what is gone. Later uses, such as craters and felled trees, join it | W091, M408, M456 |
| 4 | **Saving** | The scenario, the time, the list of changes and the physics state. Each system adds a named part to one file. Load rebuilds in a fixed order | M351, M408 |
| 5 | **A blow** | Which piece, where, which way, energy, width, sharpness, both materials. No weapon names. Resting weight is not a blow | M402, M403, M055 |
| 6 | **Materials** | One text file each, read by breaking, weight, sound, marks and later fire. Eight numbers to begin with. Add one only when a rule reads it | M404 |
| 7 | **Holes** | The simulation keeps the walls and a list of openings: where, which way, how big. The hit writes it. Water, light, sound and people only read it, and each finds its own rooms ([the three rules](../LATER.md)) | M451, M452 |
| 8 | **Facts and orders** | One sorted list of what happened comes out of each step. A player, a script or a mind gives orders through one door, and orders are recorded | M203, M201, W482 |

## The steps
Every step has its proof on land first, then on the ship **with no new code in `crates/`**.

### 1. Things come and go
**Design first:** [its own page](./COME-AND-GO.md) settles names, states and order, and what the speed work must leave open.
- **Build, in five parts:** guards, names and the register, add and remove, away and back, the record and saving. [What each is, and when it is done](./COME-AND-GO.md#how-hard-it-is).
- **Proof:** a thousand crates come and go in a minute. Memory and step time end where they began. Save in the middle, load, same ending, twice over.
- **At sea:** a boat is put into the water, cargo goes overboard and floats.
- **Stop if:** renaming changes any old scenario's result. Find out why before going on.

### 2. Joints
- **Write:** two objects, a place, a kind (hinge, slider, ball, fixed, rope as a longest distance), limits, strength.
- **Build:** saving first (M351: `eng-physics/src/exact.rs` refuses joints today), then one door for five kinds (M352), no pushing between neighbours (M356), breaking when pulled too hard (M357), and the rope drawn as a hanging curve (M364). M354 for a jointed body that changes shape: take the joints off, change it, put them back.
- **Proof:** a yard. A gate swings and is stopped by a crate. A cart rolls downhill and over a stone. A weight hangs from the moving cart. Too much weight tears a hinge off. 500 kg on a thin rope doesn't stretch it like rubber. Saved in the middle, same ending.
- **At sea:** a cannon on a carriage rolls back when fired and is stopped by its rope. A gun port and a rudder swing.
- **Stop if:** a world with joints can't be saved exactly after an honest try. Then joints get a save of their own that is only close, and `@saaf1` hears it, because replays and playing over a network need exactness.

### 3. Materials and one blow
- **Write:** `oak.material.ron` and three more: stone, steel, cloth or sack.
- **Build:** lasting names for pieces inside a body (M401: they are all zero in `eng-physics/src/shape.rs`), hits that say which piece and how fast (M402: `contacts.rs` throws the piece away), one form for ball and body hits (M403), and what is left of a piece's thickness as 32 numbers, only for pieces that were hit (M413).
- **Proof:** the same ball on oak, stone, steel and a sack: four answers, and no code that names any of them. One plank, ten blows from an axe: it gets thinner and then snaps.
- **At sea:** a ball sticks in thick oak, goes through thin (M415) and bounces off iron.

### 4. Breaking
- **Before it:** the cooker refuses a model with a piece that is inside out, hangs in the air or touches nothing it claims to hold (M410, M411, W293). Each piece is named where the model is made, with a simple solid of its own.
- **Build:** the list of what holds what, made from pieces that touch (M353, M410 are one list). Pieces in groups of 64. After a hit: weaken, cut, search for what is loose, give each loose lump its own body with the motion it had. Then the load rule: what still stands carries what is above it, and a last pillar gives way (M418, a trial). At most about 200 loose bodies. Beyond that the smallest settle first.
- **Drawing:** each corner of the model knows its piece. A small table says which pieces are gone, so nothing is rebuilt. A loose lump draws the same triangles in its new place.
- **Proof:** a wall loses the stones that were hit, then those they carried. A plank is knocked off a rolling cart and the wheels stay on. A tower on four pillars loses three. A tree tips on its last strip of wood (M440). **Then** a mast goes the same way and takes its ropes with it.
- **Cost:** untouched, no more than the same model unbroken, in time per step and per picture. A hit: under 4 ms here, spread over steps if need be.
- **Stop if:** walls fall for no reason anyone can see. Then "hangs together with the ground" alone is the rule, and the load rule goes to [LATER.md](../LATER.md).

### 5. What follows
- **Build:** a lost piece in a wall writes an opening (M451, M452). Light and people read it first, then water: one level for each room, water runs through holes by height difference (M455), and is counted once (M453). Lost and gained weight moves the balance (M460).
- **Proof:** walk through the hole in the wall, and daylight falls in. The same hole under the waterline: she fills, leans and goes down, or doesn't if the hole is small.

### Beside them: sound and controls in the window
`eng-input` and `eng-audio` are built, but the window (`eng-view`) uses neither. Sound reads the step's list of facts (W245) from where the camera is (W246), with a limit for many equal hits (W207). Keys and sticks become the same recorded orders that a script gives (W482). The camera stops at walls (W461), but not at rubble (W464).
- **Proof:** a recorded walk plays back the same. A clip with sound: a crate falls, and the bang comes later from farther away (W221).

### Beside them: feet
[Pull request 100](https://github.com/SAAF1/Game-engine/pull/100) is a start. First a test that measures sliding in the pose as drawn (M004), then one counter for the stride (M001) with notes from each recording (M023), then feet that stay on what is under them, each by itself (M002).
- **Proof:** someone crosses a moving cart and a rolling deck, and no planted foot slides more than 1 cm.

### After joints: hands on things
A gate, a rudder and a gun port need someone to move them. A text file says how a thing is used and where hands go (M151). A player, a script or a mind asks through the same door (M152). The action runs in steps: go, line up, hold, do, let go (M154). A small thing that is carried stops being a body of its own (M160).
- **Proof:** someone opens the gate and pushes the cart through. At sea the same code turns the wheel and opens a gun port.

### With breaking: chips and marks
A hit asks for chips and dust with one plain record (W418), and leaves a mark on the list of what changed (W404).

## Who does what, in what order
Two builders at most, and a reviewer who built neither. More would wait for the same files and the same computer.

| Round | First builder | Second builder |
|---|---|---|
| First | One round of speed, see below | |
| A | 1. Things come and go | Sound and controls, then feet: the test and the stride |
| B | 2. Joints | Materials files, names of pieces, model checks (3, 4) |
| C | 3. One blow, then 4. Breaking | Hands on things; feet that stay put; drawing pieces that are gone; chips and marks |
| D | 4. The mast | A small ship cooked from single pieces |
| E | 5. What follows | The large ship from single pieces |

- `eng-sim/src/sim.rs` and `lib.rs` belong to the first builder. The second asks for changes there.
- Each step is its own pull request into `main`, reviewed by a fresh agent, merged when green. A round of checks takes about 50 minutes, so write the next step meanwhile.
- **Each step ends with** the proof as a test, a short clip or three pictures, its numbers beside the old ones, and this page updated. All of it runs in the cloud. Costs on the real card are measured later and hold nothing up.
- **Speed is part of done:** old scenes may not get slower by more than 0.1 ms a step.
- **Stuck** means two honest tries at the same fault. Then write down what was tried, leave it out or behind a switch, and go on with the next step that doesn't need it.

## The round of speed
**First half done.** The seven to build, fewer dots, smaller room light and E068 are built and timed: [results](../research/efficiency-500-sorted.md#the-speed-round-job-109). Not tried yet: sharp ropes (rest of E378), E103, E259, E054, E353 with E354.

Then on with the steps, whatever it gives. The base is Gemini's stack for below deck ([second round](https://github.com/SAAF1/Game-engine/blob/docs/efficiency-500/docs/research/efficiency-500-round2.md), part 1A) and [for four ships](https://github.com/SAAF1/Game-engine/blob/docs/efficiency-500/docs/research/efficiency-500/TOP-50-BIG-SWINGS.md) (Roadmap A). **Read an idea's full entry before building it**, not only its line in [the sorted list](../research/efficiency-500-sorted.md).

- **Build, as the picture should stay the same:** E031, E007, E072, E070, E261, E066, E455.
- **Try, each behind a switch of its own:** fewer dots with sharp ropes (E378, stays off until `@saaf1` has seen it), room light worked out in a smaller picture, shadows of lanterns remembered (E068) against a simple ship that only casts shadows, a leaner sea (E103), leaner surface code (E259), corner shading at half size (E054), less work in the step before the picture (E353 with E354).
- **Leave open:** whatever remembers light or shadows needs a way to hear "this area changed" ([why](./COME-AND-GO.md#how-the-speed-work-touches-it)).
- **After that:** Apple's own enlarging (E355), then sharpness that adjusts itself (E352).

**What to expect below deck.** Mac job 106 measured 26.0 ms on the graphics card. What is left of Gemini's stack adds up to 9.4 to 13.2 ms, all guessed or worked out, none measured. All of it would give 13 to 17 ms, half of it about 20.

## Known in the way
- **10,000 tonnes** is the most one body can weigh (`KG_PER_UNIT` in `eng-physics/src/units.rs`). Enough for a first-rate ship of 3,500, not for a steel liner.
- **Water that is already aboard** finds its walls from the ship's shape when a scene starts. Step 5 must tell it when a wall goes.
- **The current ship is not made of pieces.** She keeps working as she is, and only the new one breaks.

## Not in this plan
Cuts at any angle through one piece, splinter wounds, fire, cloth that tears, people falling limp, land that loads as you move, traffic. Nothing here may shut them out: [LATER.md](../LATER.md).
