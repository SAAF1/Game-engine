# Things come and go: the design before the code

- **Status:** Proposed, 2026-12-30, third version, after a review by an agent that didn't write it. Step 1 of [the build plan](./BREAKING-PLAN.md#1-things-come-and-go). **Nothing is built, and nothing gets built before `@saaf1` says so.**
- **What it rests on:** today's code, Gemini's 1,000 ideas on new systems (searched in full, the roughly 300 that touch this read closely), how other engines do it, and [measurements](#measured). M and W numbers are ideas on the branch `claude/world-systems-500-review`, E numbers are in [the sorted list](../research/efficiency-500-sorted.md).
- **Reviewer:** start with [the questions for you](#questions-for-a-reviewer).

## What it is
Today a scene is a fixed list, complete before the first step. While it runs, an object can vanish, and only cannonballs can appear. After this step anything can appear, change, be put away, come back and go: a crate, a person, a plank that broke off.

## Three ways to do it
The reviewer looked at the same three and came to the same choice.

| Way | For | Against |
|---|---|---|
| **A. Patch today's lists.** Leave gaps where things went, add at the end | A day's fewest changes | About fifteen lists side by side, some with objects and people in one. Each new system adds more, and each is a place to forget something. It can't put things away |
| **B. A small register, and every system keeps its own data** | The register only knows what exists. A system pays only for what uses it. Fixed order, so replays stay exact | Every list in `eng-sim/src/sim.rs` has to change once |
| **C. Let Bevy's own store of things run the simulation** | Ready made, known to many | Bevy uses numbers again after a thing is gone and doesn't promise an order. The simulation would hang on Bevy's releases, which [ADR-001](../decisions/ADR-001-bevy-and-portable-sim-crates.md) rules out |

**B is proposed.** Its rule in one line: *the register says what exists, systems say what it does.*

## The design
**1. The register.** One entry a thing: name, sequence number, state, where it is, who holds it, where it came from, since which step. Nothing about floating, burning or breaking. A thing that doesn't float costs the water nothing.

**2. Names, never used twice.** One number of 64 bits in two halves: who gave the name, and the number there.
- *Made, in a scenario:* worked out from the text name by a fixed sum, so no file and no old recording changes. If two names give the same number, loading refuses and says which two.
- *Made, in a piece of land:* written in its file, and never "the fifth in the list", or one more tree would rename all others. The same file used twice gets a number for each copy.
- *Born* during play: the next number, given out by the simulation alone. Who ordered it gets the name in the answer.
- **A piece keeps its first name for good:** the thing it was made in, and its number there. Plank 7 of the ship is still that when it lies in the sea as part of the mast. The register says which thing holds it now.
- **Only names leave a system.** Nobody else may keep a physics number (`BodyId`), a place in a list or a Bevy entity, as those change.

**3. Sequence is not name.** Each entry has a sequence number, and every loop goes by it: today's order first (objects as in the file, then people), then whatever is born. Today's results hang on that order. Lists stay plain and packed in that order, and a name is looked up only where something comes in from outside.

**4. Four states.**

| State | Costs | Example |
|---|---|---|
| **Not listed:** its source knows it, the register doesn't | a few bytes at its source | 500,000 trees nobody has touched (W122) |
| **Away:** listed, no body. Keeps its place, in the world or on its holder, and its motion | memory only | a bucket in a hand (M160), stores below deck, a far crew |
| **Solid:** has a body | physics | a crate on deck |
| **Gone** | if made: one line in the record. If born: nothing | a felled tree |

**5. Six things can be done:** add, put away, bring back, change the body under the same name, remove, and forget. Each takes one thing or many. *Change the body* is for a cut mast or a wall with a hole. *Forget* sends an untouched thing back to "not listed" and records nothing. Without it, land that unloads would count as destroyed. Only the simulation puts things away, never the picture or its camera.

**6. Orders.** They come through one door, act at the start of a step in the order given, and are recorded.
- Two about one thing: the first wins, the other gets "gone" as its answer. An order that can't be done is a fact, never a stop.
- Adding or bringing back is refused when there is no room, unless the order says it may wait. What waits is saved.
- A game's own rules run inside the simulation, and are off in a replay, or all would happen twice.

**7. The rest of the step.** Physics, hits, damage, what is loose, new pieces, removals, facts out (M406). A hit finds what is left. New pieces are born in the order of parent, piece, count, and move from the next step on.

**8. What is attached hears it twice,** before and after a change of body or a removal.
- *Before:* joints let go, as physics refuses a new shape for a body with a joint.
- *After:* each one stays, goes along with the new thing, or lets go. **People on the ladder of a falling mast fall with the mast,** and the ladder goes too.
- What a thing holds goes with it when it is removed, unless the order says to drop it. What finds no room stays away, at that place.
- Resting things on a changed body didn't land on it. Physics remembers contacts by part number, so new numbers would look like blows and break things.

**9. What changed, written once, kept twice.** One function notes it: came, went, split from what, body changed, damaged, opened.
- *Each step's short list,* for those who remember a result: room light, lantern shadows, sound, paths, pictures. A picture may cover several steps and must get all of them. After loading it gets a full list.
- *The lasting record,* for saves and for land that comes back. It has only the latest state of each thing: a door opened and shut again makes a sound, but leaves nothing to save. A moving thing is noted when it comes to rest. Gemini's ideas describe this record about eight times under other names. It is built once.

**10. Saving.** One file with named parts: the register with its sequence, the record, orders not yet carried out, physics, and one part from each system. A system that can't save can't be added. Physics is rebuilt in its own old order, never by our names.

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
| Cutting one part from a deck of 250 parts, as remove and add | 0.2 ms | |
| The same with 200 crates lying on it, each step after | 0.09 → 2 to 3 ms while they settle | |
| Saving 1,000 crates as text | 16 ms, 0.9 MB | |
| One place in physics used 3,000 times, saved, loaded, 5 s on | ends exactly the same | |

What follows:
- **Coming and going is cheap. What surrounds it isn't.** No idea list mentions the first three faults. All are in our own code and get repaired in part 2: a new body makes *every* resting person look round, not only those near it (`look_again`). Many bodies are added one at a time, which Jolt's makers warn against. Three places walk through all sleeping bodies in each step.
- **Asleep is not free, away is.** That is why there is a state "away".
- **Changing a body is cheap, waking what lies on it isn't.** For a step or a few that is fine. If a ship is hit in every step, breaking has to gather changes.
- **What moves is what costs.** The limit for a battle is how many things move at once, so breaking needs a limit on that. It is set there, with a measurement on the Mac.
- **Physics takes 10,240 bodies at most** unless we ask for more, and then refuses kindly (tried). Whoever adds must cope with a no.

**What it may cost,** checked by a test with 3,200 people and 1,000 things: 0.1 ms a step when nothing comes or goes, 0.5 ms for a step in which 100 come and 100 go, and nothing for things that are away or not listed.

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
| A tree is felled, the player sails off and returns | Listed when touched, then gone, its trunk born. The land loads again and asks the record. Trees nobody touched were only forgotten |
| Two orders and a hit about one crate in one step | The first order wins, the second hears "gone", the hit finds nothing there |
| 200 more soldiers land | Added together, models announced before, checked for room against each other too |
| A gun fires 60 balls in a second | Each is a thing. Once gone it leaves nothing, so memory doesn't grow |
| A wall falls on a standing crowd | Only people near it look round |
| A game is saved in the step in which something breaks, then loaded | Orders, sequence and record are in the file. Same end |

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
| **4. Record, saving a whole run, recorded orders** | **Larger than it looks:** loose water, handholds and gazes can't be saved at all today, and recordings know only a player's commands | Save in the middle, load, same end. Also for a replay |

At sea, **with no new code in `crates/`:** a boat goes into the water, a barrel goes overboard and floats. Each part is reviewed by an agent that didn't build it. One agent alone works in `eng-sim`.

**Stop and tell `@saaf1`** when an old result changes and nobody can say why, when a part misses its cost twice, or when a rule above has to bend for one case.

## Not now, only left possible
Loading land and *forget*, trees, one name with several bodies (a man who falls), telling two things not to touch for a moment, carrying by hand, traffic, joining late, tidying up rubble. **If a rule can only be tested by building one of these, it is too big: cut it.**

## Not sure yet
1. **Exact results with a changing body.** A save made right after a change may give up on being exact (`exact.rs`). Part 3 tests that first.
2. **A man who falls over** swaps one body for a dozen, and later back. The register must allow it without a new rule. Not tried.
3. **Who works out what again** when a ship's body changes: how she floats, sails, what is dry inside, loose water. Each is named in part 3, or it is forgotten.
4. **How many may move at once.** Ideas say 96, the build plan about 200. Neither is measured on the Mac.
5. **Large saves.** 10,000 bodies take 163 ms to write here, a visible hitch. Good enough for a saved game, not for one every minute.

## Questions for a reviewer
**Dearest to change later:** what a name means (rule 2), then sequence (rule 3). Both end up in every save and recording. Look there first.

1. Which later system would force us to rebuild this? Name the rule that fails.
2. Is there a case where one thing needs two names, or two things one?
3. Which rule could be cut without hurting any of the nine cases?
4. Can the results differ between two runs, or after loading, although every rule is kept?
5. Is way B really better than C for a team of AI agents, with Bevy pinned?
6. Which measurement is missing?
