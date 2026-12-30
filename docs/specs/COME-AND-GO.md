# Things come and go: the design before the code

- **Status:** Proposed, 2026-12-30, second version. Step 1 of [the build plan](./BREAKING-PLAN.md#1-things-come-and-go). **Nothing is built, and nothing gets built before `@saaf1` says so.**
- **What it rests on:** today's code, Gemini's 1,000 ideas on new systems (searched in full, the roughly 300 that touch this read closely), how other engines do it, and [measurements](#measured). M and W numbers are ideas on the branch `claude/world-systems-500-review`, E numbers are in [the sorted list](../research/efficiency-500-sorted.md).
- **Reviewer:** start with [the questions for you](#questions-for-a-reviewer).

## What it is
Today a scene is a fixed list, complete before the first step. While it runs, an object can vanish, and only cannonballs can appear. After this step anything can appear, change, be put away, come back and go: a crate, a person, a plank that broke off.

## Three ways to do it
| Way | For | Against |
|---|---|---|
| **A. Patch today's lists.** Leave gaps where things went, add at the end | A day's fewest changes | About fifteen lists side by side, some with objects and people in one. Each new system adds more, and each is a place to forget something. It can't put things away |
| **B. A small register, and every system keeps its own data** | The register only knows what exists. A system pays only for what uses it. Fixed order, so replays stay exact | Every list in `eng-sim/src/sim.rs` has to change once |
| **C. Let Bevy's own store of things run the simulation** | Ready made, known to many | Bevy uses numbers again after a thing is gone and doesn't promise an order. The simulation would hang on Bevy's releases, which [ADR-001](../decisions/ADR-001-bevy-and-portable-sim-crates.md) rules out |

**B is proposed.** Its rule in one line: *the register says what exists, systems say what it does.*

## The design
**1. The register.** One entry a thing: name, state, where it is, where it came from, since which step, and how often it has changed. A thing has no body, one or several: a man who falls is one name with a body for each limb (12 ideas). Nothing about floating, burning or breaking. Those systems keep their own list by name, so a thing that doesn't float costs the water nothing.

**2. Names, never used twice.** One number of 64 bits in two halves: who gave the name, and the number there.
- *Made:* it comes from a file or a piece of land, and its number is written there. It never means "the fifth in the list", or one more tree would rename all others. So tree 212 is the same tree on every visit.
- *Born* during play: the next number, given out by the simulation alone, in a fixed order.
- A piece is the thing's name and a piece number. Text names stay, as labels for people, scenarios and error reports.
- **Only names leave a system.** Nobody else may keep a physics number (`BodyId`), a place in a list or a Bevy entity, as those change when a thing is put away or changes its body.

**3. Four states.**

| State | Costs | Example |
|---|---|---|
| **Not listed:** its source knows it, the register doesn't | 16 bytes at its source | 500,000 trees nobody has touched (W122) |
| **Away:** listed, no body. Keeps its place, in the world or on whoever holds it, its motion and since when | memory only | a bucket in a hand (M160), stores below deck, a far crew |
| **Solid:** has a body | physics | a crate on deck |
| **Gone:** only the name stays, among the changes | a few bytes | a felled tree |

**4. Five things can be done:** add, put away, bring back, change its body under the same name, remove. Each takes one thing or many at once. Orders from outside, by a player, a game or a mind, go in through one door and are recorded, or a replay couldn't bring in the same things. What the simulation does by its own rules isn't recorded, or it would happen twice. Adding and bringing back can be refused, with a reason, when something is in the way. For a few steps a new thing may be told not to touch what it came from, or a thrown bucket would hit the hand. What must wait goes on a list that is saved. *Changing the body* is what a cut mast or a half-eaten wall needs (5 ideas): it is reported as changed, not as gone and new. Only the simulation puts things away, never the picture or its camera, or a replay seen from elsewhere would end differently.

**5. When, in a step.** Orders first: whatever is ordered is there before physics moves anything. Then physics, hits, damage, what is loose, new pieces, removals, facts out (M406). A new piece moves from the next step on. Pieces are born in the order of parent, piece, count. Sorted by name, always. M153 and M202 propose other orders and are dropped.

**6. What changed, written once, kept twice.** One function notes a change: came, went, split from which thing, body changed, damaged, opened. It goes on this step's short list, for those who remember a result (room light, lantern shadows, sound, paths), and into the lasting record, for saves and for land that comes back. The record keeps only the latest state of each thing: a door opened and shut again makes a sound, but leaves nothing to save. A thing that moves is noted when it comes to rest. Gemini's ideas describe this record about eight times under other names (W032, W091, W092, W127, W302, W404, W444, W449). It is built once.

**7. Saving.** One file with named parts: the register, the record of changes, physics, and one part from each system, with its own version. A system that can't save can't be added. Physics is rebuilt in its own old order, never by our names, as its results depend on that.

**8. When something goes, everybody who knew it hears.** Whoever stood on it falls, what it held drops with its motion, a camera stays where it was, a sound ends, a joint lets go. A test asks every system whether it still holds a name that is gone.

**9. Pictures.** They get the same short list and add or remove what it says. A model has to be ready before it is needed. If land isn't, the simulation waits between two steps and never skips, or a slow disk would change the result (W077).

**10. Places are stored in the world, exactly, or relative to what carries them.** So the origin can move in a big world without touching the register.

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
| Saving 1,000 crates as text | 16 ms, 0.9 MB | |
| One place in physics used 3,000 times, saved, loaded, 5 s on | ends exactly the same | |

What follows:
- **Coming and going is cheap. What surrounds it isn't.** No idea list mentions the first three faults. All are in our own code and get repaired in part 2: a new body makes *every* resting person look round, not only those near it (`look_again`). Many bodies are added one at a time, which Jolt's makers warn against. Three places walk through all sleeping bodies in each step.
- **Asleep is not free, away is.** That is why there is a state "away".
- **What moves is what costs.** The limit for a battle is how many things move at once, so breaking needs a limit on that. It is set there, with a measurement on the Mac.
- **Physics takes 10,240 bodies at most** unless we ask for more, and then refuses kindly (tried). Whoever adds must cope with a no.

**What it may cost,** checked by a test with 3,200 people and 1,000 things: 0.1 ms a step when nothing comes or goes, 0.5 ms for a step in which 100 come and 100 go, and nothing for things that are away or not listed.

## What others learned the hard way
- **Unreal:** in its big worlds, things that were destroyed [come back when the land is loaded again](https://forums.unrealengine.com/t/world-partition-how-to-permanently-destroy-an-actor-at-runtime/2034370), and each game has to keep its own list of what is gone. Here: names that are made, and the record of changes.
- **Skyrim and Fallout** keep [a range of numbers apart for what is born during play](https://en.uesp.net/wiki/Skyrim:Form_ID). Here: the two halves of a name.
- **Unity** collects all adding and removing and does it [at one moment, in a sorted order](https://docs.unity3d.com/Packages/com.unity.entities@1.3/manual/systems-entity-command-buffer-playback.html), so that every run is the same. Here: the order in a step.
- **Jolt** is exact only [when bodies come and go in the same order](https://github.com/jrouwe/JoltPhysics/blob/master/Docs/Architecture.md#deterministic-simulation), and asks for many to be added at once.
- **Teardown** found that sending all that broke to another player is too much, and [sends what caused it instead](https://80.lv/articles/teardown-developer-breaks-down-multiplayer-and-voxel-destruction-tech). Here: recorded orders.

## Eight cases it must survive
Walked through on paper. A reviewer should try to break them.

| Case | How it goes |
|---|---|
| A mast is cut through | The ship changes its body, name and all. The mast is born, and remembers which pieces of the ship it was. The sail and ropes on it hear it |
| A bucket is picked up, carried, thrown | Put away, its place now a hand. Brought back a little in front of the hand, if there is room, with the hand's motion |
| A tree is felled, the player sails off and returns | Not listed → listed and gone, its trunk born. The land loads again and asks the record: that tree is gone |
| 200 more soldiers land | Added together, ready models, in one step |
| A gun fires 60 balls in a second | Each is a thing like any other, and today's own list of balls goes |
| A wall falls on a standing crowd | Only people near it look round |
| A player joins late, or a game is loaded | The file gives the same names, so orders mean the same things |
| A building falls: 3,000 pieces | At most so many move at once, the rest settles into one still heap. That belongs to breaking, and the register only has to allow it |

## Later systems, and what each takes from here
| System | Needs |
|---|---|
| Joints, breaking, chips, marks | names of pieces, changing a body, the step's order |
| Holes, flooding, fire | the short list of changes |
| Hands, stores, weapons | away and back, held by whom, "is there room" |
| Large land, forests, craters | made names, not listed, the record |
| Crews, far crowds, people who fall, traffic | many at once, away, since when, several bodies for one name |
| Sound, paths, room light, lantern shadows | the short list of changes |
| Saved games, joining late, playing together | recorded orders, one file, born names from the simulation only |

## How the speed work touches it
- **E454, things found by text,** is the same work as the names. It is built here, not in the speed round.
- **Remembered light and lantern shadows (E066, E068)** are right only until something changes. In the speed round each gets one way in, "this area changed". Rule 6 calls it later.
- **A simple ship that only casts shadows** must lose a wall when the ship does. Make it from the same named pieces.
- **Many colors in one draw (E253)** must still be able to leave out one piece.

## How hard it is
**The code isn't large, but it is the middle of everything.** No new mathematics. `sim.rs` has under 1,000 lines, and most of them get touched once. The danger is a small mistake that shows up months later, so the order below changes one thing at a time, and each part can be the last for a while.

| Part | What | Done when |
|---|---|---|
| **0. Guards** | Write down the end result of every scenario. Add the tests of parts 1 and 2 first, failing | The numbers are in the repository |
| **1. Names and the register** | Every list goes by name. Nothing new can happen yet | Every old scenario ends exactly as before |
| **2. Add and remove** | Many at once. The three faults above repaired. Balls become things. Pictures follow | A thousand crates come and go in a minute, on land. Memory and step time end where they began |
| **3. Away, back, changed body** | With "is there room" | A crate is put away and back with its mark. A post loses its top half and keeps its name |
| **4. Record, saving a whole run, recorded orders** | | Save in the middle, load, same end. Also for a replay |

At sea, **with no new code in `crates/`:** a boat goes into the water, a barrel goes overboard and floats. Each part is reviewed by an agent that didn't build it. One agent alone works in `eng-sim`.

**Stop and tell `@saaf1`** when an old result changes and nobody can say why, when a part misses its cost twice, or when a rule above has to bend for one case.

## Not now, only left possible
Loading land, trees, carrying by hand, crowds, traffic, joining late, tidying up rubble. **If a rule can only be tested by building one of these, it is too big: cut it.**

## Not sure yet
1. **Exact results with a changing body.** Jolt can't return to an earlier state of its own once a shape has changed. Our save rebuilds the world instead, which should do. Part 3 tests it first.
2. **A man who falls over** swaps one body for a dozen in one step, and later back. Fits on paper, not tried.
3. **How many may move at once.** Ideas say 96, the build plan about 200. Neither is measured on the Mac.
4. **Large saves.** 10,000 bodies take 163 ms to write here, a visible hitch. Good enough for a saved game, not for one every minute.

## Questions for a reviewer
1. Which later system would force us to rebuild this? Name the rule that fails.
2. Is there a case where one thing needs two names, or two things one?
3. Which rule could be cut without hurting any of the eight cases?
4. Can the results differ between two runs, or after loading, although every rule is kept?
5. Is way B really better than C for a team of AI agents, with Bevy pinned?
6. Which measurement is missing?
