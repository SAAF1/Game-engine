# Things come and go: the design before the code

- **Status:** Approved by `@saaf1`, 2026-12-30, and built. A few checks are still open in [pull request 162](https://github.com/SAAF1/Game-engine/pull/162). Fourth version, after two reviews: by an agent that didn't write it, and by [Gemini](#what-the-gemini-review-changed). Step 1 of [the build plan](./BREAKING-PLAN.md#1-things-come-and-go).
- **What it rests on:** today's code, Gemini's 1,000 ideas on new systems (searched in full, the roughly 300 that touch this read closely), how other engines do it, and [measurements](#measured). M and W numbers are ideas on the branch `claude/world-systems-500-review`, E numbers are in [the sorted list](../research/efficiency-500-sorted.md).
- **Reviewer:** start with [the questions for you](#questions-for-a-reviewer).

## What it is
Today a scene is a fixed list, complete before the first step. While it runs, an object can vanish, and only cannonballs can appear. After this step anything can appear, change, be put away, come back and go: a crate, a person, a plank that broke off.

## Three ways to do it
Both reviewers looked at the same three and came to the same choice.

| Way | For | Against |
|---|---|---|
| **A. Patch today's lists.** Leave gaps where things went, add at the end | The fewest changes now | About fifteen lists side by side, some with objects and people in one. Each new system adds more, and each is a place to forget something. It can't put things away |
| **B. A small register, and every system keeps its own data** | The register only knows what exists. A system pays only for what uses it. Fixed order, so replays stay exact | Every list in `eng-sim/src/sim.rs` has to change once |
| **C. Let Bevy's own store of things run the simulation** | Ready made, known to many | Bevy uses numbers again after a thing is gone and doesn't promise an order. The simulation would hang on Bevy's releases, which [ADR-001](../decisions/ADR-001-bevy-and-portable-sim-crates.md) rules out |

**B is proposed.** Its rule in one line: *the register says what exists, systems say what it does.*

## The design
**1. The register.** One entry a thing: name, sequence number, state, where it is, who holds it, where it came from, since which step. Nothing about floating, burning or breaking. A thing that doesn't float costs the water nothing. Pieces aren't listed until they come loose, so four ships of 20,000 pieces are four entries. Physics knows its bodies by name *and part*, so one thing may later have several, such as a man who falls or a cart with wheels. Today every part is 0.

**2. Names, never used twice.** One number of 64 bits. Its first 2 bits say which kind it is.
- *Made, in a scenario:* the other 62 bits are worked out from the text name (FNV-1a, as in `save.rs`), so no file and no old recording changes. If two names give the same number, loading refuses and says which two.
- *Made, in a piece of land:* 22 bits for the place where that file lies in the world, 40 for the number written in it. That is never "the fifth in the list", or one more tree would rename all others. Nor is the first half the order of loading, or two players coming from different sides would disagree.
- *Born* during play: the next number of one counter, given out by the simulation alone. Who ordered it gets the name in the answer.
- **A piece keeps its first name for good:** the thing it was made in, and its number there. Plank 7 of the ship is still that when it lies in the sea as part of the mast. The register says which thing holds it once it has left. Nailing it to a house changes who holds it, not its name. **What comes loose is always a born thing that holds pieces, even a single one.** The thing a piece was made in remembers that it left, also when its new holder is gone.
- *A piece cut in two* gives two stretches, numbered under the old piece and never used again: 812.1 and 812.2 ([Breaking, rule 3](./BREAKING.md#3-a-stick-snaps-where-it-was-hit)). Its marks go to the half they are on.
- **Only names leave a system.** Nobody else may keep a physics number (`BodyId`), a place in a list or a Bevy entity, as those change.

**3. Sequence is not name.** Each entry has a sequence number, and every loop goes by it: today's order first (objects as in the file, then people), then whatever is born. Today's results hang on that order. A thing keeps its number while it is listed, also when it is put away and back. Lists stay plain, sorted by it and closed up once a step in one go. Whatever is spread over steps goes by it too, not by the place in the list, or one man's death would shift everyone behind him (`sim.rs`, the water checks). For that, people are counted among people, as today. A name is looked up only where something comes in from outside.

**4. Four states.**

| State | Costs | Example |
|---|---|---|
| **Not listed:** its source knows it, the register doesn't | a few bytes at its source | 500,000 trees nobody is near (W122) |
| **Away:** listed, no body. Keeps its place, in the world or on its holder, and its motion | memory only | a bucket in a hand (M160), stores below deck, a far crew |
| **Solid:** has a body | physics | a crate on deck |
| **Gone** | if made: its name in the record. If born: nothing | a felled tree |

**5. Six things can be done:** add, put away, bring back, change the body under the same name, remove, and forget. Each takes one thing or many. *Change the body* is for a cut mast or a wall with a hole. It happens in place and wakes only what is near the cut, which physics can do (`set_shape_waking_in`). *Forget* sends an untouched thing back to "not listed" and records nothing. Without it, land that unloads would count as destroyed. Only the simulation puts things away, never the picture or its camera.

**6. Orders.** They come through one door, act at the start of a step in the order given, and are recorded.
- An order about a thing that an earlier one removed gets "gone" as its answer. All others happen in turn. An order that can't be done is a fact, never a stop. Only what would be wrong at any time (`Refused`) stops a scenario, as its file is wrong.
- Adding or bringing back is refused when there is no room. Whoever asked may ask again.
- One step takes at most 10,000 comings and goings. [Far beyond that physics ends the whole program](#measured).
- A game's own rules sit between steps, in the simulation's thread. They read the facts and give orders like a player, one step later. What they remember is saved. A replay plays the recorded orders and leaves the rules out.

**7. The rest of the step.** Balls through breakable things, physics, hits of heavy things, damage, what is loose, new pieces, removals, facts out (M406). A hit finds what is left. New pieces are born in the order of the parent's sequence, then the lowest piece number in each, so no two are alike. They move from the next step on.

**8. What is attached hears it twice,** before and after a change of body or a removal.
- *Before:* joints let go, as physics refuses a new shape for a body with a joint, and are made again after.
- Changed in place, a body keeps its physics number, so ladders, people and whatever lies on it stay where they are. Removing it and adding another would delete them (`remove_body`).
- *After:* each one stays, goes along with the new thing, or lets go. **People on the ladder of a falling mast fall with the mast,** and the ladder goes too.
- What a thing holds goes with it when it is removed, unless the order says to drop it. What finds no room stays away, at that place. People standing on it fall. Nothing may hold its own holder.
- Resting things on a changed body didn't land on it. Physics remembers contacts by part number, so new numbers would look like blows and break things.

**9. What changed, written once, kept twice.** One function notes it: came, went, split from what, body changed, damaged, opened.
- *Each step's short list,* for those who remember a result: room light, lantern shadows, sound, paths, pictures. The lists of the last 16 steps are kept. Each reader remembers how far it has read, as a picture may cover several steps and sound reads too. Who is too late, or has just loaded, gets a full list.
- *The lasting record.* In this step only the names of made things that are gone. Damage joins it with breaking, places with large land. Gemini's ideas describe this record about eight times under other names. It is built once.
- **Land that loads again skips every name that is listed or gone.** So a cart that is rolling into the next valley isn't there twice.

**10. Saving.** One file with named parts: the register with its sequence, the record, orders not yet carried out, physics, and one part from each system. A system that can't save can't be added. Physics is rebuilt in its own old order, never by our names. A save waits for the first step in which no body changed shape, as only then it is exact. *Tried in part 3: physics can also be saved exactly in the step of a change, so nothing has to wait.*

**11. Models are announced before they are needed.** Shape and water data must be ready before a thing is added, and the order to add says so if they aren't. The simulation runs in a thread of its own, up to six steps ahead (`ahead.rs`), so if only the picture is late it shows a stand-in and holds nothing up.

## Measured
On our 4-core cloud computer, 2026-12-30, with today's `eng-physics`. **The Mac's times will differ, the proportions shouldn't.** "Tried" is a throwaway change that was taken out again.

| What | Today | Tried |
|---|---|---|
| Add or remove one crate | 0.001 to 0.003 ms | |
| **One crate appears in each step, 3,200 people standing about** | 0.75 → **3.7 ms** a step | 1.5 ms |
| **10,000 crates added one by one: the first step** | **1,041 ms** | 192 ms, after 1.7 ms of sorting |
| 10,000 sleeping crates, each step | 10.0 ms | 4.5 ms |
| 1,000 sleeping crates, each step | 0.48 ms | 0.34 ms |
| 1,000 crates that move on the ground, each step | 8.1 ms | |
| Finding one of 1,000 by text, one after another | 0.001 ms | by number 0.00001 ms |
| 3,200 people and 1,000 things, 6 lists, each step (reviewer's measurement) | 0.07 ms as plain lists | 0.8 to 1.6 ms if every loop looks up names |
| Cutting one part from a deck of 1,000 parts, 200 crates lying on it | 0.6 ms, then **2 to 4 ms** in each step after, as remove and add | 0.5 ms, then **0.1 to 0.2 ms**, in place and waking only what is near. For boxes: see the limits of part 3 |
| The same on a deck that is moving, so all are awake anyway | 2 to 3 ms before and after | no gain |
| Saved and loaded after either, 2 s on | ends exactly the same | the same, except in the step of the change itself |
| 1,000 places in physics, each used 255 times: loading | 0.1 s, exact | |
| **Things that come and go one by one within one step** | at about 40,000 the program ends: "Out of nodes" | with a step between, 254,000 are fine |

What follows:
- **Coming and going is cheap. What surrounds it isn't.** No idea list mentions the three faults at the top. All are in our own code and get repaired in part 2: a new body makes *every* resting person look round, not only those near it (`look_again`). Many bodies are added one at a time, which Jolt's makers warn against. Three places walk through all sleeping bodies in each step.
- **Asleep is not free, away is.** That is why there is a state "away".
- **Changing a body is cheap, waking what lies on it isn't.** Hence in place, and near the cut only.
- **What moves is what costs.** The limit for a battle is how many things move at once, so breaking needs a limit on that. It is set there, with a measurement on the Mac.
- **Physics takes 10,240 bodies at most** unless we ask for more, and then refuses kindly (tried). Whoever adds must cope with a no.

**What our own lists may cost,** checked by a test with 3,200 people and 1,000 things: 0.1 ms a step when nothing comes or goes, 0.5 ms for a step in which 100 come and 100 go, and nothing for things that are away or not listed. A second test does it with real physics: 100 things that come, go, are put away, come back or get another body take at most 2.5 times as long as physics alone takes to add 100. Measured: 1.1 times at most.

## What others learned the hard way
- **Unreal:** in its big worlds, things that were destroyed [come back when the land is loaded again](https://forums.unrealengine.com/t/world-partition-how-to-permanently-destroy-an-actor-at-runtime/2034370), and each game has to keep its own list of what is gone. Here: names that are made, and the record of changes.
- **Skyrim and Fallout** keep [a range of numbers apart for what is born during play](https://en.uesp.net/wiki/Skyrim:Form_ID). Here: the two halves of a name.
- **Unity** collects all adding and removing and does it [at one moment, in a sorted order](https://docs.unity3d.com/Packages/com.unity.entities@1.3/manual/systems-entity-command-buffer-playback.html), so that every run is the same. Here: the order in a step.
- **Jolt** is exact only [when bodies come and go in the same order](https://github.com/jrouwe/JoltPhysics/blob/master/Docs/Architecture.md#deterministic-simulation), and asks for many to be added at once.
- **Teardown** found that sending all that broke to another player is too much, and [sends what caused it instead](https://80.lv/articles/teardown-developer-breaks-down-multiplayer-and-voxel-destruction-tech). Here: recorded orders.

## Nine cases it must survive
Walked through on paper, by the author and by the reviewer against today's code.

| Case | How it goes |
|---|---|
| A mast is cut through, people on its ladder, a rope on it | Joints let go. The ship changes its body and keeps its name. The mast is born and holds its old pieces, ladder included. The people go with it. The rope ties itself again to whoever holds that piece now |
| A bucket is picked up, carried, thrown | Put away, its place now a hand. Brought back in front of the hand, if there is room, with the hand's motion |
| A full hold sinks and the ship is removed | What is in it goes with it. Nothing appears on the sea floor |
| A tree is felled, the player sails off and returns | Listed when somebody comes near, then gone, its trunk born. The land loads again and skips what is listed or gone. Trees nobody touched were only forgotten |
| Two orders and a hit about one crate in one step | They happen in turn. If the first removes it, the second hears "gone". The hit finds what is left |
| 200 more soldiers land | Added together, models announced before, checked for room against each other too |
| A gun fires 60 balls in a second | Each is a thing. Once gone it leaves nothing, so memory doesn't grow |
| A wall falls on a standing crowd | Only people near it look round |
| A game is saved in the step in which something breaks, then loaded | The save waits until no body changes shape. Orders, sequence and record are in it. Same end |

## Later systems, and what each takes from here
| System | Needs |
|---|---|
| Joints, breaking, chips, marks | names of pieces, changing a body, the step's order |
| Holes, flooding, fire | the short list of changes |
| Hands, stores, weapons | away and back, holders, "is there room" |
| Large land, forests, craters | made names, not listed, the record |
| Crews, far crowds, people who fall, traffic | many at once, away, since when, several bodies for one name |
| Sound, paths, room light, lantern shadows | the short list of changes |
| Saved games, joining late, playing together | recorded orders, one file, born names from the simulation only |

## How the speed work touches it
- **E454, things found by text,** is the same work as the names. It is built here, not in the speed round.
- **Remembered light and lantern shadows (E066, E068)** are right only until something changes. In the speed round each gets one way in, "this area changed". Rule 9 calls it later.
- **A simple ship that only casts shadows** must lose a wall when the ship does. Make it from the same named pieces.
- **Many colors in one draw (E253)** must still be able to leave out one piece.

## How hard it is
**The code isn't large, but it is the middle of everything.** No new mathematics. `sim.rs` has under 1,000 lines, and most of them get touched once. The danger is a small mistake that shows up months later, so the order below changes one thing at a time, and each part can be the last for a while.

| Part | What | Done when |
|---|---|---|
| **0. Guards** | A test that runs every scenario on this version and on `main`, on the same computer, as Intel and AMD give slightly different ends. The tests of parts 1 and 2, failing | The comparison runs in the checks |
| **1. Names, sequence and the register** | Every list goes by them. Nothing new can happen yet | Every old scenario ends exactly as before |
| **2. Add and remove** | Many at once. The faults above repaired. Orders and their answers. Balls become things, still counted last. Pictures follow | A thousand crates come and go in a minute, on land. Memory and step time end where they began |
| **3. Away, back, changed body** | "Is there room", holders, what is attached, contacts that don't count as blows | A crate is put away and back with its mark. A post with a man on its ladder is cut, and he falls with it |
| **4. Saving a whole run, recorded orders** | Everything built here. A scenario with something that can't be saved yet is refused, and the refusal names it | Save in the middle, load, same end. Also for a replay |

**Found while building part 2, for the parts after it** (all but the pictures are built):
- *Part 3:* `Listed::add` only appends at the end. What comes back needs its old sequence, so its old place in every list.
- *Part 4:* "player N now moves this name" has to be a recorded order. Today `set_players` works only before the first step, so somebody who joins gets no player, and a seat whose person has gone is dead.
- *Part 4, what a save must hold:* what is about to leave the lists (`traffic.leaving`), with the rows of balls that sank or were taken away in that step; the register's next numbers and what was born; the news of the last steps; who fell out of the world (`lost`) and its depth (`lowest`); whether a thing is new to the water (`Falling.new`); the models announced while it ran.
- *Part 4, from part 3:* what is away, with its holder, place and motion; who holds what; the new body of whatever was changed (`about` in `sim.rs`), since no scenario has it; its ladders.
- *Pictures, later:* identical things without a model each get their own mesh and material. A model's file is loaded again if it comes back after the last thing with it has gone.

**Settled in part 3,** also for question 2 below:

| When a thing's body changes | |
|---|---|
| Worked out again | its mass, middle and floating (as before with the new mass, unless the order says how), the box that meets the water, and how deep the world goes |
| Stays as it is | its name, its motion, how sails and the like push it, where it is dry inside, its loose water with its walls, and what it holds. Ship damage has to say more about these |
| Named in the order | each ladder that is lost or goes along with a piece. Whoever is on one that goes along goes too |

- Pieces are things of their own. Their names come in the answer, and nothing asks whether there is room for them.
- A swing ends when its thing is put away. A ball can't be put away and holds nothing.
- **A limit:** a body that began as a single shape and later gets parts keeps joining its contacts into one, as the physics library decides that once. Whatever is meant to break should have parts from the start.
- **A limit:** a cut builds every part of the body anew. That is cheap for boxes (about 1 ms for 1,000), but a deck of 1,000 hulls takes about 20 ms, and one that can move took about 45 (measured by the reviewer, before each cut built it only once instead of twice). So the first piece of the step "Breaking" is to keep the physics shape of each part, so that a cut only puts them together again. And all cuts of one body in one step belong in one *change*.
- **A limit:** people come a few per step. Each looks at everybody else, so 1,000 in one step take 125 to 165 ms.
- **A limit:** nothing asks whether a body that grows has room.
- A changed thing without a model is drawn anew, and its marks stay where they were, also where that part is gone. One with a model keeps its picture: cutting that belongs to breaking.

**Settled in part 4:**
- `Sim::save` gives one text, and `Sim::resume` goes on from it with the same scenario and models. It holds everything the scenario doesn't say, orders and commands for the coming step included. On the same kind of processor the run ends bit for bit the same. `Resumed::exact` says so.
- A save can be made between any two steps. Nothing has to wait for a cut, as a step finishes what it starts. Breaking lets some wait, and saves the queue.
- A new field in the simulation doesn't compile until `save.rs` says whether it is saved, worked out anew or refused.
- A recording keeps orders and *player N now moves this name* beside the commands, and old recordings stay valid. A replay can start at a save, too.
- Someone who joins gets a player at any time (`Event::Play`), and a player can change people. Whoever is put away keeps their player. When a person has gone, the player gets another.
- **Limits:** loose water is refused by name, and a big save is seen as a stop: [LATER](../LATER.md#saving-during-a-big-battle-and-with-water-aboard).
- A recording can begin at a save. A small save and a recording stay in the tests, so a change that makes older ones useless is noticed.
- A recoil that would throw something light about too fast is answered with *not now*, and no ball leaves.
- **A limit:** what a game's own rules remember isn't in the save. The game keeps it beside it.

At sea, **with no new code in `crates/`:** a boat goes into the water, a barrel goes overboard and floats. Each part is reviewed by an agent that didn't build it. One agent alone works in `eng-sim`.

**Stop and tell `@saaf1`** when an old result changes and nobody can say why, when a part misses its cost twice, or when a rule above has to bend for one case.

## Not now, only left possible
Loading land and *forget*, trees, things that wait for room, the full record, a man who falls (only the place for his parts is kept free), telling two things not to touch for a moment, carrying by hand, traffic, joining late, tidying up rubble. **If a rule can only be tested by building one of these, it is too big: cut it.**

## Not sure yet
1. **A man who falls over** swaps one body for a dozen, and later back. The register must allow it without a new rule. Not tried.
2. **Who works out what again** when a ship's body changes: how she floats, sails, what is dry inside, loose water. Each is named in part 3, or it is forgotten.
3. **How many may move at once.** Ideas say 96, the build plan about 200. Neither is measured on the Mac.
4. **Large saves.** 10,000 bodies take 163 ms to write here, a visible hitch. Good enough for a saved game, not for one every minute.

## What the Gemini review changed
[The review](https://github.com/SAAF1/Game-engine/blob/docs/come-and-go-review/docs/research/come-and-go-review.md) names eleven problems. Each was checked in the code.

| Taken in | How |
|---|---|
| 1 cut pieces, 2 width of names, 3 sequence for good, 6 a cart there twice, 7 orders and rules, 8 order of birth, 9 several readers | as proposed or nearly |
| 4 several bodies for one name | only the place for it: physics goes by name and part. The falling man comes later |
| 5 changing a body | in place, measured, and better than hoped |
| 10 slow loading after much coming and going | measured: 0.1 s, no change needed. The same trial found the limit in one step |
| 11 ground asked for by physics number | part 4 stores the names beside them |
| Cut: waiting orders, the full record, saving loose water | cut or put off |

## Questions for a reviewer
**Dearest to change later:** what a name means (rule 2), then sequence (rule 3). Both end up in every save and recording. Look there first.

Both reviewers have answered these. They stay for the next one.

1. Which later system would force us to rebuild this? Name the rule that fails.
2. Is there a case where one thing needs two names, or two things one?
3. Which rule could be cut without hurting any of the nine cases?
4. Can the results differ between two runs, or after loading, although every rule is kept?
5. Is way B really better than C for a team of AI agents, with Bevy pinned?
6. Which measurement is missing?
