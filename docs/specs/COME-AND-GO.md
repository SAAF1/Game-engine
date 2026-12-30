# Things come and go: the design before the code

- **Status:** Proposed, 2026-12-30. Step 1 of [the build plan](./BREAKING-PLAN.md#1-things-come-and-go). Nothing is built.
- **Why a page of its own:** `@saaf1` asked for more planning here, as nearly every later system uses it. M and W numbers are on the branch `claude/world-systems-500-review`, E numbers in [the sorted list](../research/efficiency-500-sorted.md).

## What it is
Today a scene is a fixed list, complete before the first step. While it runs, an object can vanish (`Event::Vanish`), and only cannonballs can appear. After this step anything can appear, change, be put away and go: a crate, a person, a plank that broke off.

## What is there today
- `Runner` in `eng-sim/src/sim.rs` keeps about ten lists side by side and finds a thing by its place in them. `meetings` even has all objects first and then all people, so one more object would shift every person.
- An object is always a physics body. It can't exist without one.
- Cannonballs have a list and numbers of their own, which only grows.
- Pictures look things up by text name, one after the other, in about 24 places in `eng-bevy`. Models are read when the scene starts.
- A recording holds what players pressed, not the orders a game gave with `Runner::order`.
- Physics is ready: its numbers are never used twice, and its save restores bodies that came and went (`eng-physics/src/save.rs`).

## Settled here
1. **One table of things.** Objects, people, balls and loose pieces are rows in it. What a thing can do (float, burn, be climbed, be carried) is an optional part of its row. No system keeps a second list of what exists.
2. **Two kinds of names, neither ever used twice.** *Made*: from the scene or the land it belongs to, so tree 212 of tile 40 is the same tree on every visit. *Born*: the next number, given out in a fixed order. Gemini's ideas describe the two separately (M153 and M202; W122 and W301). With numbers alone, a felled tree could not be found again after its land was unloaded. Text names stay as labels for people.
3. **Being there is not the same as being solid.** A thing is *listed* (costs memory only), *solid*, or *gone*. Putting it away takes its body, not its name. This is what "free until used" rests on: a forest (W122), a carried bucket (M160), far places (W095), stores in a hold.
4. **A piece that breaks off is a new thing** that remembers which thing and which pieces it came from, so its marks and damage go with it (M401, W404).
5. **One order in a step:** the build plan's rule 2, which is M406. M153 and M202 each propose another. Theirs are dropped.
6. **One list of what changed,** with two readers. Saves use it, and so does everything that remembers a result: light in rooms, shadows of lanterns, sound, paths. Each entry says which thing, what, and where.
7. **Whoever holds a name must cope with "gone".** Someone standing on it falls, a camera stays where it was, a sound ends, a joint lets go.
8. **What may appear is loaded before it is needed.** A scenario lists the models it may bring in. Appearing never waits for a disk in the middle of a step, and never happens at a moment that depends on the disk (W077).
9. **Tidying up has a rule,** in the simulation and never by camera: each kind has a limit, and the smallest that lie still go first. People, and anything a game marks, are never tidied away.
10. **Orders from a game are recorded** like a player's keys, or a replay can't bring in the same things.

## How the speed work touches it
| Speed idea | What it means here |
|---|---|
| E454, things found by name | The same work as the names. **Build it here, not in the speed round** |
| E066 and E068, light and lantern shadows that are remembered | Right only until something moves or goes. In the speed round each gets one way in, "this area changed". Later the list of changes calls it |
| A simple ship that only casts shadows | It must lose a wall when the ship does. Make it from the same named pieces |
| E253, many colors in one draw | Must still be able to leave out one piece |
| E301, E302, far people | Parked. A far person is a thing with less detail, not another kind of thing |

## Who uses it later
| Later system | Uses |
|---|---|
| Breaking, chips, marks | 2, 4, 5, 6 |
| Carrying, stores, weapons | 3, 7 |
| Large land, trees, craters | 2, 3, 6, 8 |
| Fire, flooding, holes | 1, 6 |
| Crews, reinforcements, far crowds | 1, 3, 9 |
| Players who join late, network play | 2, 5, 10 |

## Build it in this order
Each is a change of its own, and each can be the last for a while.
1. **One table and names.** Nothing new to see. Every old scenario ends with the same fingerprint.
2. **Appear and go,** balls included. Pictures follow.
3. **Put away and bring back.** Small, and it proves rule 3 early.
4. **List of changes, saving a whole run, recorded orders.**

**Proof on land:** a thousand crates come and go in a minute, and memory and step time end where they began. A crate is put away and brought back with its mark still on it. Save in the middle, load, same ending. Two things that appear in one step get the same names on every run.

**Proof at sea,** with no new code in `crates/`: a boat goes into the water, a barrel goes overboard and floats.

## Not now, only left possible
Loading land, trees, carrying with hands, crowds, players who join late. **If a rule above needs one of these built to be tested, it is too big: cut it.**

## Could go wrong
- **The table becomes a system that wants to do everything.** It only knows what exists, under which name, in which state. How something floats or burns stays with that system.
- **Old results change.** Then stop and find out why before going on.
- **Lookups cost time.** At most 0.1 ms a step with 3,200 people and 1,000 things.
