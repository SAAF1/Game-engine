# Joints: the design before the code

- **Status:** Third version, 2026-12-30, after a critic tried to break it and [Gemini reviewed it](#what-the-gemini-review-changed). Step 2 of [the build plan](./BREAKING-PLAN.md#2-joints). All five parts are in `main`, see [what building it changed](#what-building-it-changed) and [what is left for Breaking](#left-for-breaking).
- **Approved by `@saaf1`, 2026-12-30:** a third change to `vendor/oxijolt`, described in [part 9](#9-the-change-to-oxijolt). [ADR-012](../decisions/ADR-012-carry-a-patched-oxijolt.md) is brought up to date together with it.
- **What it rests on:** the code of [things come and go](./COME-AND-GO.md) at `c3053600`, the source of `oxijolt` and Jolt 5.7, the joint ideas (M351 and on) on the branch `claude/world-systems-500-review`, and [measurements](#measured) with a throwaway copy of `eng-physics`. **"Tried" means tried there.** Nothing in `eng-sim` was.

## What it is
Today two things can only push each other. After this step they can hang together: a gate on its post, a wheel on its cart, a weight on a rope. A joint is written in a scenario or ordered during play. It can be asked to move, and breaks when it has to hold too much.

**Can a world with joints be saved exactly? Yes,** bit for bit, at any step. There are [three conditions](#8-saving).

Below, a *fixed* body never moves, such as a quay. A *moved* body follows a path and nothing stops it. All others are *loose*.

## Who will use it
| Later | What it needs from here |
|---|---|
| Breaking, a mast with its ropes | A cut says for each joint: stays, goes along with a piece, or lets go. **Planks and stones are not joints:** what holds pieces inside one body is a list in the step "Breaking" (M353). A real joint is only for what moves |
| Rudder, gun port, lid, door | A hinge that can be told where to go, how hard to push, and to hold still |
| A cannon that rolls back | A rope that gives a little, on a very heavy body |
| Carts, vehicles | Hinges as wheels, neighbours that don't touch, a drive with a limit. Jolt's own vehicle stays out: `oxijolt` can't save it safely (M355) |
| Hands on things | The joint's name, how far open it is, and one order. Who may do it and where hands go is theirs (M151, M152) |
| Wind, sails, flooding | The rope passes the wind's push on and says how hard it is pulled. How far a port is open |
| Many players, replays | Orders only. No player ever sends a joint's state |
| Land that streams | A joint whose other end is on land that isn't loaded waits, as for anything that is away |

## One system, not several
| What swings or hangs today | From now on |
|---|---|
| `Event::Turn`: turns objects along a fixed path, and nothing stops them | Stays, for set pieces such as a house that tips. A door people use becomes a hinge with a drive |
| `Lamp::hangs`: a lamp on a rope, worked out for the picture only | Stays. They cost physics nothing. A lamp that may fall or be hit is an object on a rope |
| `Helm`: a force that stands in for a rudder | Stays until water pushes on a rudder. The hinged rudder follows the helm and is only seen |
| Ladders, floats, `Push`, sails | Stay as they are |

## The design

### 1. In a scenario
A new list, `joints`. A file without it stays valid.

```ron
joints: [
    (name: "upper hinge", a: "post", b: "gate", at: (0.1, 1.7, 0.0),
     kind: Hinge(axis: (0, 1, 0), limits: Some((-100, 100))),
     grip: 20, strength: Some((pull: 40000, bend: 5000))),
    (name: "tow rope", a: "cart", b: "weight", at: (0.0, -0.4, 0.0),
     kind: Rope(to: (0.0, 0.3, 0.0), longest: 2.5), strength: Some((pull: 12000))),
]
```

| Word | Means |
|---|---|
| `a`, `b` | Two different objects, at least one of them loose. No person (M367) and no ball |
| `at` | Where it sits, as seen from `a`. The place on `b` follows from how the two stand when the joint is made |
| `Hinge(axis, limits)` | Turns about a line. Degrees, as in `Turn`. **0 is how the two stand when joined,** so limits hold 0 between them. Without limits it is a wheel |
| `Ball` | Turns every way |
| `Fixed` | Doesn't move at all, but can break. What never parts should be one body: that costs nothing |
| `Rope(to, longest, gives)` | At most this far apart, never pushes. `to` is as seen from `b`. `gives` is by how much of its length it stretches when it is about to break: 0.03 if not said |
| `grip` | How hard a hinge is to turn, N m. This is also the brake and the latch |
| `drive` | Hinge only: `Off`, `Speed(x)` or `Place(x)`, with `effort`, the most it turns with |
| `strength` | `pull` in N, `bend` in N m. **`None` never breaks,** and such a rope doesn't give either |
| `touch` | Whether the two still push each other. If not said: ropes yes, all others no |

**Left out for now:** the slider, and hauling in a rope. They can come later as one more kind and one more word in `Work`. Old saves keep their meaning then, so the save's version allows it.

### 2. During play
| Order | Does |
|---|---|
| `Join(joint)` | Makes one. The answer is `Added(name)` |
| `Work(joint, drive, effort, grip)` | Changes only what it names, and wakes the two. A joint that waits keeps the change |
| `Vanish(joint)` | Takes it off, for good |

**`Add` gets a list `joints` of its own.** A wheel that sits inside its cart finds "no room" there today, since `add_where_free` allows 3 cm. Whatever it is joined to without touching is left out of that question. `Back` does the same.
- All of it happens, or nothing: if one joint is refused, the thing isn't added.
- **The answer is a new one,** `Joined(name, joints)`: the thing's name, then its joints' names in the order given. A thing without joints is still answered with `Added(name)`.
- Things added in one step get their bodies a little later, all together. `Join` waits for that, as other orders do. An `Add` with a joint to something still on its way calls `enter_waiting` first, as `back` does today.

*What a joint can be asked is kept this small,* without ratchet, winch or gears:
- **Motor:** `Speed`, or `Place` for a rudder. `Place` hurries there and, with little effort to spare, swings past by up to 0.1 rad (measured). To go slowly, send a near place in each step.
- **Brake and latch:** `grip`. 200 N m on each axle held a cart still on a slope for ten minutes. A door with a grip of 350 N m stood still against 306, with 250 it gave way.

### 3. Its name, and what happens to its two things
**Joints have a list of their own, and the register gives them their names.** So a joint has a lasting name, a text no other thing or joint has, and is gone for good when it goes. But nothing that asks for a thing can be handed a joint by mistake. *An earlier version made each joint an entry among the things. Then every order and every later system would have to ask "is this a joint?" first, and three orders that didn't ended the whole run.*
- **A scenario with an equal name twice is refused,** joints included: the check in `load.rs` covers them too.
- **`Vanish` takes a joint's name too.** `Away`, `Back` and `Change` on a joint, or into one, answer `NotNow`, and so does every other order that wants a thing.

| What happens to one of the two | The joint |
|---|---|
| Removed (`Vanish`) | Goes too, for good |
| Put away | **Waits:** state "away", nothing in physics. The other thing isn't held any more. Nothing goes along by itself: who puts a cart away names its wheels too |
| Comes back, and both are there | Is tied again if it still fits, see below. **Otherwise it goes,** and the facts say so. |
| Gets another body (`Change`) | Stays, unless the order names it: `NewBody::lost_joints`, or `Piece::joints` for those that go along with a piece |
| Goes along with a piece | Keeps its name and its place in the world. If both ends would be the same piece, it goes |

**Whether it still fits** is asked only about what its kind holds fast, within 2 cm and 2 degrees. For a hinge: its point, its axis, and an angle within its limits. For a ball: its point. For `Fixed`: everything. For a rope: not farther apart than `longest × (1 + gives)`, or than `longest` if it has no strength. *Tried:* an open gate came back after a second and moved by 0.02 mm, a loaded rope that had given 67 mm by 0.75 mm.

**Changing a body with joints on it.** Jolt refuses a new shape while a joint holds the body, so they are taken off and made again, in the order of their names. Three rules, all tried:
1. **First check all that can be refused:** the shape, the mass, the names. What is refused leaves the world as it was, to the bit. Moving a joint to another body makes the new one before it takes the old one off.
2. **A joint that can't be made again is a reported fact,** never a silent loss. `oxijolt` refuses one that sits more than about 22 sizes away from its body, as in a beam cut down to its far end.
3. **Who slept may sleep on.** Taking joints off and on wakes both ends: one far cut in a wall woke all 300 doors on it. Now it wakes none.

**A cut takes only the joints that the order names,** as with ladders. All others stay where they are, even if the wood under them is gone: whoever writes the order has to name them. Once pieces have names (step "Breaking"), a joint remembers which piece it sits on, and this goes by itself. The save has an empty place for that now. *Turned down: guessing it from the distance to the new shape. It would refuse good cuts, and be thrown away one step later.*

**A joint that waits can be named in a cut as well.** Otherwise a door that is put away while its wall is cut would come back to a place that isn't there.

**Several cuts in one step** each make the joints again: 3 to 5 microseconds a joint. Ten cuts in a body with 100 joints cost 5 ms. It stays like this: making them once would leave joints untied in between, for other orders to trip over.

### 4. Breaking when pulled too hard
**What a joint holds is the average over the whole step,** 1/60 s: `pull` in N, `bend` in N m. If either is above its strength, the joint is gone at the end of that step, in the settled order: after hits, with the damage.

Out comes one fact, `Frame::broken`: the names of the joint and both things, the place, the direction, how hard it was pulled and bent. A joint that no longer fits or can't be made again is in the same list, with that as its reason.

**The trap:** we let Jolt take each step in four rounds, and Jolt says how hard a joint held only for the last. 500 kg fell 1 m into a stiff rope. Jolt's number said 4,905 N, just the weight. In truth it was 137,000 N. So we [add up all four](#9-the-change-to-oxijolt).

**A blow is short.** A crate of 200 kg at 10 m/s pulls a gate's hinge with 190,000 N, for one step. Real wood gives, and so pulls less. **So a game chooses its strengths by trying,** not from a table for iron.

**Turned down:** stepping Jolt four times with one round each (every old result would change), and guessing the pull from the speeds (wrong as soon as a third thing touches).

### 5. Neighbours that don't push each other
A wheel sits inside its cart, a gate's edge inside its post. If the two push each other, a gate 2 cm inside its post doesn't open, and pulls its hinge with 12,500 N instead of 640.
- Things that hang together through such joints form a group. Each group has one table that says which pairs pass through each other: **only the two that share a joint.** Two wheels still hit each other.
- **The table is made once, before the step.** Whatever comes or goes only marks its group. Making it anew for each joint took 160 ms for 300 doors on one hull and 5 s for 1,000. Now 1 and 4 ms. Loading makes it once too. A save doesn't have to: it holds nothing about it.
- **Making a table must wake nobody.** `oxijolt`'s own way wakes all that is near any member: one door taken off a hull woke all 300 doors and the 300 crates beside them. The quiet way wakes just that door. On a moved body all wake either way. **The rule that keeps this safe:** if two bodies pushed each other before and don't any more, both are woken, and whatever rests on them. Otherwise a sleeping crate would hang in the air.
- **Fixed bodies have to be in the groups.** Jolt gives each body one group, and only within a group can two pass through each other. If the quay stayed out, every gate would push against it. So one quay and all that is joined to it is one group, of at most 4,096 bodies. One more is `Refused`. A town is therefore made of many fixed bodies, not one. Joints whose two ends still push each other, as ropes do, are in no group.
- People, feet and rays still meet both. When such a joint goes, the two come apart gently, 0.14 m/s at most, and no hit is reported.

### 6. Ropes
**Physics knows only two places and a greatest distance.** 500 kg hang on it 0.000 mm too low.
- **It gives a little,** 3% at its strength if the file says nothing else. A jerk then takes several steps instead of one, and pulls as a real rope would: 500 kg falling 1 m, 26,000 N instead of 137,000. With it, a rope of 4.6 m and 10,000 N hangs 67 mm lower at rest: 1.5%, not rubber. The spring is `pull / (gives × longest)`, its damping 0.02 s times that.
- **Drawn only:** the curve it hangs in (M364). Straight when tight. With one place above the other it goes straight down and up again, since the formula would divide by zero. It passes through what is in its way. A broken rope is gone from the picture for now. Its loose ends come with [wind A4b](./WIND-AND-CLOTH.md#a4b-thin-things-that-hang-lie-and-whip-after-a4).
- **A chain that must be stepped on or wrap round something** is a row of small things on balls. *Give it one rope from end to end as well.* 20 links of 0.5 kg with 500 kg on them hung 335 mm too low, with that rope 0.0 mm.
- **Turned down:** many small bodies for every rope. It costs more and stretches.

### 7. Heavy and light
A gun of 3,500 kg on a rolling body of 2,000,000 kg is no trouble: at most 2.4 mm apart on a hinge. **The trouble is light things that carry heavy ones.** Jolt could work harder on single joints, but then everything they touch pays. The README advises instead: wheels not much lighter than the 30 kg that carried 400 here, and the rope beside a chain.

### 8. Saving
Tried through the real `World::save` and `World::load`, and with bare Jolt, while things and joints came, changed, broke and went. **No save went another way** ([numbers](#measured)). The conditions:
1. **Joints are written, and made again, in the order of Jolt's own list.** We ask Jolt for that list in each save and keep no copy. In the order of their names, 88 of 103 saves weren't readable, and others were read and then went wrong.
2. **They are made from the description on each body,** never from where the bodies are, or rounding shifts the joint. Both places are kept as seen from the body's own origin, also while the joint waits: an open gate that comes back must not take "open" for its new 0. Jolt wants them as seen from the middle of the body. Keep that middle with the body, and renew it whenever the shape changes, before the joints are made again. Worked out anew for each of 100 joints, a cut took 14.5 ms instead of 0.9.
3. **`save` is an error if Jolt has other joints than we do.** The critic lost two that way, and the save called itself exact. Loading checks it again, and `eng-sim` then checks that each of its joints is there in physics, between the same two bodies.

**One owner of the description:** physics. `eng-sim` keeps the joint's name, its two ends, its `JointId` and the empty place for the pieces, and holds the description only while the joint waits.

*What Jolt remembers of each joint,* for `Reader::world` in `exact.rs`, which today insists on "none". First how many, then for each: its place in the list (4 bytes, counts up from 0), whether it is on (1 byte), and for a hinge 7 numbers, what the motor does (4 bytes, 0 to 2) and 2 numbers, for a ball 3 numbers, for `Fixed` 6, for a rope 4. Jolt doesn't write which kind it is, so the reader is handed the kinds in order, from our descriptions.

*What our description has to hold,* because Jolt doesn't remember it: places and directions on both bodies, limits, grip, drive and effort, the rope's spring and length, strength, `touch`.

Loading goes: bodies, joints, tables, **then** put to sleep what slept (making a joint wakes both), people, Jolt's memory. The ids of joints count in the check for doubles and for `next_id`. The save of `eng-physics` becomes version 3, that of `eng-sim` version 2.

### 9. The change to `oxijolt`
Three small things that the published crate can't do, in one patch of about 200 lines of Rust and no C++ (tried):
- **Read Jolt's list of joints,** and match it to our ids. About 12 lines.
- **Set a body's table without waking its surroundings.** About 10 lines.
- **Add up what a joint held in all four rounds.** Jolt can call us before each round (a "step listener"). The bodies move as without it, bit for bit, but for [waking together](#what-building-it-changed). Without joints that have a strength, nothing is called. *Mind the order:* at the first call Jolt still holds the last round of the step before. So we only read from the second call on, and read the fourth round after the step.

*What to write down with it:* all worlds share one list, and a step that adds up must keep it from changing. The listener looks its world up in that list, and Jolt makes room in a full list (14 worlds, then 28, 56) even for a look. So the first such step after a world was made holds the lock alone. All later ones hold it for reading only, and worlds step side by side. So **making or dropping a world waits until such steps are over, and must never happen inside a function that such a step calls:** that would wait for ever. The comment at the top of `oxijolt/src/world.rs` says this listener isn't used. It changes with the patch.

### 10. The parts of the code
| Where | What |
|---|---|
| `eng-physics` | `JointId`, `JointDesc`, `PhysicsApi::{add_joint, remove_joint, move_joint, work_joint, joint}`, the groups. `change_body` and `remove_body` say which joints were lost. `fake.rs` too |
| `eng-sim` | Names, waiting, who keeps it, breaking, in a new file `sim/joints.rs`. Nothing outside sees a `JointId` |
| `Frame` | `joints`: one shared list of names, ends, kinds and lengths that changes only when a joint comes, goes or is worked. For each step: how far open, how hard pulled. And `broken` |
| `eng-bevy` | Draws ropes between the two ends as that picture shows them |

**For things without joints it costs nothing:** no group, no loop over things.

## Measured
On our 4-core cloud computer, release build, with today's settings. **The Mac's times will differ, the proportions shouldn't.**

| Saved exactly? Steps compared bit by bit | |
|---|---|
| Bare Jolt: 36 things, 24 joints. Motors, limits reached, joined things that touch, sleepers, joints that come and go | 720 saves, 88,560 steps, **0 different** |
| Up to 29 joints among 95 things that come, go, break and change shape | 900 saves, 35,180 steps, **0 different** |
| 20 joined pairs that come to rest, 20 things joined to a moved body | 700 saves, sleepers in 574. 27,220 steps, **0 different** |
| A wall cut 35 times while doors sleep on it | 600 saves, 23,220 steps, **0 different** |
| Somebody walks through a gate and back, another stands on a hanging platform | 600 saves, 23,220 steps, **0 different** |
| `Work` in the middle of it, by the critic | 4,603 steps, **0 different** |

| ms a step | 100 | 1,000 | 5,000 |
|---|---|---|---|
| Pairs swinging on a hinge | 0.98 | 11.8 | 69 |
| Fixed or rope, falling | 0.2 | 2.7 | 37 |
| *The same things without joints, falling* | 0.09 | 1.0 | 23 |
| Awake on the ground, hinge | 1.8 | 23 | 170 |
| **All asleep, any kind,** nothing else awake | 0.001 | 0.001 | 0.001 |

| Many doors on one body that lies still | 300 doors | 1,000 doors |
|---|---|---|
| Added one by one, then the first step | 1.2 + 10 ms | 4 + 59 ms |
| One taken off, and a step, the body is fixed | 0.4 ms | 1.3 ms |
| The same, the body is a moved one: all wake | 6 ms | 22 ms |
| Loading all of it | 18 ms | 58 ms |

| Other costs and quality | |
|---|---|
| Cutting a body of 400 parts with 100 joints on it | 0.86 ms, without joints 0.35 |
| A gate of 80 kg hit by 200 kg at 10, 20, 40 m/s | gap 2.4, 6.2, 13 mm, afterwards 0.002 mm |
| A cart of 400 kg with four wheels of 30 kg, 10 m/s, over a round stone of 10 cm | gap 0.6 mm, rolls on at 7.9 m/s. Over a square one it tips, but holds |
| 3,500 kg on 2,000,000 kg that rolls | hinge 2.4 mm, ball 1.4, fixed 0.01. No shaking |
| The same, thrown back at 4 m/s on 3 m of rope of 300,000 N | stops, 62 mm of stretch, 263,000 N |

**What is joined to a body that moves never sleeps.** 300 doors on a moving hull cost 1 ms in every step, on a quay nothing. So a door there that nobody uses should be part of the hull.

*Not measured:* the Mac, joints on a hull in real waves, anything in `eng-sim`.

## Budgets
On our cloud computer, each checked by a test.
- A scene without joints: every old scenario ends exactly as before, and no slower than can be measured.
- 100 working joints with strength: 2 ms a step. 1,000 sleeping ones while something else is awake: the whole step of `eng-sim` takes at most 0.2 ms more than for the same things without joints. Working one of them: 0.2 ms at most.
- **One body with 300 doors:** added one by one with the first step 30 ms, one taken off a fixed one 2 ms, off a moved one 12 ms, loading 50 ms. On a fixed body, one door that goes wakes no other.

## Parts to build, in order
Land first, then sea. Each is a pull request of its own.

| Part | What | Done when, as a test |
|---|---|---|
| **1. The door and the save** | `eng-physics`: four kinds, groups, change and move, `exact.rs`, `save.rs`, and the first two things of the patch, in `vendor/oxijolt.patch` and [ADR-012](../decisions/ADR-012-carry-a-patched-oxijolt.md) | The list below. All old scenarios end the same |
| **2. How hard it holds** | The third thing of the patch | 500 kg falling 1 m into a stiff rope reads 137,800 N, 5% either way. With and without adding up, things move the same to the bit. Worlds are made and dropped in other threads meanwhile |
| **3. In a scenario** | `eng-sim`: `joints`, `Join`, `Work`, names, waiting, breaking, saving | **The yard,** below. Every order that takes a name is given a joint's once, there and waiting, and none ends the run |
| **4. The picture** | Ropes as curves, the frame's lists | Before and after pictures of the yard. A rope lying flat, at 45 degrees and straight up and down: no point that isn't a number, its middle hangs within 2% of its length of the exact curve, and a tight one is straight to 1 mm |
| **5. At sea** | Scenario files only | A cannon rolls back 3 m and is stopped by its rope. With a rope half as strong it breaks, and the fact says where. A gun port opens. A rudder follows the course, by orders written in the scenario. Following a live helm belongs to a game's rules |

**Tests of part 1,** each saved, loaded and *counted*:
- A mess of things and joints comes, goes, changes and is worked (`Work`) for 900 steps, sleepers, fixed and moved bodies among them. Each save goes on the same for 40 steps.
- A beam cut down to its far end, a bad shape, a joint moved to where it can't be. The first reports a lost joint. The others change nothing.
- Somebody stands on a hanging platform, another walks through a gate.
- A file is refused if two joints have the same id, or one has an id that wasn't given out yet.
- A wheel can be added inside its cart, anything else can't.
- A crate sleeps on a shelf. The two are joined without touching: both wake, and nothing hangs in the air.
- A hull with doors is cut so that its middle moves by a metre: no hinge moves. An open gate with limits goes away and comes back: its limits are where they were.

**The yard,** one scenario on land:
1. A gate swings and is stopped by a crate. Somebody walks through it.
2. A cart rolls downhill and over a round stone of 10 cm, no wheel off by more than 5 mm.
3. A weight hangs on a rope from the moving cart. At rest within 2% of the rope's length.
4. Crates are stacked on a hinged shelf until a hinge tears off. Broken once, by name.
5. One gate is cut in half: the half at the post keeps its hinges. A rope goes along with the other half.
6. The cart is put away with its wheels and comes back: it rolls. **An open gate and a loaded rope go away and come back unmoved.** One wheel comes back a metre off: its joint is gone, and a fact says so.
7. Saved in the middle and loaded: same end, bit for bit. The same from a recording.

**Stop and tell `@saaf1`** when an old result changes, when the save differs anywhere after two honest tries, or when the patch changes a single bit of how things move.

## The three riskiest points
1. **Joints that get lost without a word.** We and Jolt each have a list. The critic made them differ in three ways, each time because something was refused halfway. Hence: check first, and count in each save.
2. **Adding up the pull.** It relies on when Jolt calls us. An update of `oxijolt` can break that quietly. The tests of part 2 guard it.
3. **Strengths feel wrong.** Rigid things give huge, short pulls. If gates fall off at a nudge or never, first average over a few steps, then change the numbers. Don't add a second way to break. Breaking stays in `eng-sim`, so this never touches physics.

## What it can't do
- Joints on people: no harness, no man on a rope. A falling man gets joints between his own parts later, through the same door in physics. They are parts of one person, so they need no names and no entry in the list here.
- Sliding bolts, wheels with springs, joints that wear out or creak (M357, M376).
- Ropes that are hauled in, go round corners or lie on the ground.
- Things joined to land itself: name an object that stands there.
- **Fast wheels.** Physics stops all spinning at 47 rad/s (`vendor/oxijolt/src/limits.rs`), so a wheel 60 cm across rolls at most 51 km/h. Enough for carts, not for cars. Raising it changes `oxijolt` and needs `@saaf1`'s yes.

## What building it changed
**Part 1:**
- The patch has one thing more: whether a body could take a new shape once its joints are off. `oxijolt` only says "a joint uses it". Taking them off first to ask would break the rule that what is refused changes nothing.
- A world without joints is still written as version 2, to the byte, and version 2 still loads. So nobody loses a save, and `cargo xtask same` compares old saves as before.
- Whatever sleeps costs a step nothing: with 1,000 sleeping joints or 10,000 sleeping crates it takes as long as an empty one. Before, 1,000 sleeping crates cost 0.12 ms, because the list of who touches whom was copied and walked every step.
- **Joints that contradict each other,** such as two drives that work against each other or a loop that can't close, pull harder in every step, in the end beyond all sense. A loaded world wouldn't take back what Jolt keeps of them, so a save then leaves out Jolt's part: it loads, but goes on nearly the same instead of exactly. In the worst case a thing's place is no number any more, and `save` says so. **A known limit:** a joint without strength never lets go by itself. Give one of them a strength and it breaks long before that.
- A joint is refused a thousandth before Jolt's own limit of how far it may sit from a body, or rounding could make a loaded world refuse it.

**Part 2:** `JointState::held` says how hard a joint with a strength held in its last step awake, and is saved.
- Pushes in opposite directions within a step add up instead of cancelling out, so a joint that rattles feels it.
- It also says in which direction the joint pushed its second thing, for the fact that says a joint broke.
- `bend` counts what a hinge's limits hold, but not its grip or drive. A door thrown against its limit can so tear off.
- Jolt doesn't solve a joint in a round that begins with both its things asleep, and still shows the old pull. Such a round isn't counted.
- While everything sleeps, joints with a strength cost a step nothing. As soon as one thing anywhere is awake, each joint costs about 0.0001 ms, asleep or not: whatever sleeps could be woken in the middle of the step, and its joints must count from there. Joints without a strength are looked at too if any joint has one, or a touch would tear a sound joint that has them behind it. To wake a sleeping row of 1,000 takes 17 ms, once. All are looked at once per step, and again only if somebody woke or fell asleep in it.
- **What hangs together wakes together.** Jolt alone wakes a sleeping row by one joint a round, and the rest hangs on nothing meanwhile: its joints then read up to 2.3 times their load. Now all of it wakes before the step, and what is woken in the middle of a step takes all that hangs on it along before the next round. `@saaf1` approved this part of the patch on 2026-12-30. The rows then read 1.00 to 1.02 times their load.
- A blow in the last round of a step on a row that sleeps is felt in the next step, 1/60 s later: Jolt chooses the joints of a round before it looks for hits. On a row that is awake it is felt in the same step.
- This part of the patch has about 230 lines with comments instead of the 180 or so expected.

**Part 3:**
- No rule of our own for joints that contradict each other, see part 1: only joints with a strength are measured, and measuring all to catch a mistake in a scene would cost every scene.
- An order that names a joint where it needs a thing or a person is answered with `NotNow` and says so, instead of `Gone`.
- `Frame::joints` is made anew only when a joint comes or goes, and `Work` changes only the one. `Frame::strained` has how each does, in the same order. Only those whose things could move are asked.
- **A joint settles for 90 steps, 1.5 s.** Jolt begins a new joint without knowing what it has to hold, and in a row it takes a while to find out: 6 planks that stick out from a wall read up to 2.2 times their load, and were 10% off for 84 steps. More rounds of solving hardly helped. So whenever a joint is made, the joints that hang together with it through things that can move, and that its weight can shake (see below), bear 2.5 times their strength for the next 90 steps in which they are awake. How many are left is saved. A joint that is far too weak still breaks at once, one that is a little too weak up to 1.5 s later.
- **Patience is used up only once.** Each joint counts the steps in which it is over its strength, and counts back where it isn't. At 90 it breaks, and making joints anew takes nothing off that count, which is saved. Before, a row far too weak lived for ever if one of its planks was remade every second. Measured with one plank remade every 20 to 89 steps: rows of 4 and 6 that bear 0.8 times their load broke within 3 s, those that bear 1.2 times held for 20 s. **A known limit:** remade very often, joints never find out what they hold. Wrong results were seen with changes every 8 steps or more often, and also every 11 and every 27. Then a sound row can break after some seconds, and one that is 10% too weak can last.
- **How long a row may be.** Hanging rows of 1 to 20 are right. Sticking out from a wall with joints that bear 1.2 times their load, up to 6 planks hold. Rows of 8 or more break though they shouldn't, and so do 6 with 50 or 200 kg at the end.
- **Only what is heavy enough for a joint makes it settle.** When things are joined anew, what they are joined to stays as it was, and all that can shake it is the weight of what came: the things themselves, what hangs on them and what lies or stands on them. A joint of the part that stays gets no patience if ten times that weight is less than its `pull`, and ten times that weight times how far it is away less than its `bend`. The part that stays is the one held by something nothing can push, or else the heaviest. Before, a weight on a rope outlived every swing, because lids were joined elsewhere on the hull. Both sides, measured with the old rule:

  | | Over its strength | Must |
  |---|---|---|
  | Sound row of 6 that bears 1.2 times its load, plank 1 remade every 20 to 89 steps | 24 to 41% of the time | hold |
  | Foot of a heavy mast that bears 1.2 times the bend of a light arm of 3 to 6 planks, plank 1 remade once or often | reads up to 1.5 times too much | hold |
  | Two bolts that bear only a pull and hold a plate with such an arm | reads up to 1.27 times too much | hold |
  | Foot of a table with 500 kg lying on it, the board remade | reads up to 2.2 times too much | hold |
  | Rope that bears 1/2.2 of what a swinging weight pulls at most | 51% | break |
  | The same, 1/1.5 | 33% | break |
  | The same, 1/1.2 | 13% | break |

  So counting alone can't tell them apart. A first try compared only the weights of things, and broke the mast.

  All settle as before where nobody can say what came: if what is joined anew was still joined another way round, goes to something that nothing can push, or joins two things that are both held. So do joints that share a load with others, as two bolts do: close together, they turn a little weight far out into a strong pull.
  **What stays:** a rope that is too weak still lasts if the hull it hangs on gets a new body every second (one of 0.65 to 0.9 times the greatest pull never broke in 20 s, one of 0.45 broke after 19), if the thing at its end does, or if what is joined anew is heavy for the rope.
- **Each new bracket takes a little less.** A heavy beam hangs on two brackets, and one is remade again and again. The new one is joined to a beam that already hangs on the other, so each time about 0.7% of the load goes over for good: the old one bears 1.04 times its half after 4, 1.2 after 24 and 1.3 after 40. That load is real, and no patience is involved. So one that bears 1.2 times its half breaks after about 26, at any pace: after 1,225 steps with a new one every 45, 1,596 with every 60 and 2,321 with every 89.
- **For the step "Breaking":** a new body for a thing means that its joints are made again, so they settle again, and so does what hangs together with them and is weak enough to be shaken by it. Their patience isn't renewed.
- Two equal joints that carry one thing don't always share it equally: 560 N and 420 N instead of 490 N each.
- `Back` lets a thing into its partner only if their joint fits there. Otherwise it answers `Full`, the thing stays away and the joint waits.
- A torn hinge can take the next one with it a step later, as in the yard. Each is told once.

**Part 4:**
- The curve is worked out for every rope whose ends moved as seen from each other by more than 0.1 mm. The others are only carried along.
- All ropes are 3 cm thick and one colour. A scenario can't say otherwise yet.
- A slack rope hangs through whatever is below it: it is only drawn, so it doesn't lie on a deck. That comes with [wind A4b](./WIND-AND-CLOTH.md#a4b-thin-things-that-hang-lie-and-whip-after-a4).

**Part 5:** one thing did need code after all.
- A 40 kg lid told to open 100 degrees with `Place` stood at 72: Jolt's own spring only reckons with how a body turns about its middle. Now `eng-physics` works out the spring from both things as they hang on the hinge, stiff enough that their own weights pull it no more than 0.3 degrees aside. What lies on the lid as well pulls it further, in proportion.
- It is worked out from the shapes and never from how the things stand, so a loaded world has the same spring to the bit.

## What the Gemini review changed
[The review](https://github.com/SAAF1/Game-engine/blob/docs/joints-review/docs/research/joints-review-gemini.md) said: build it after changes. Nine findings.

| Finding | What we did |
|---|---|
| 5. Joints among the things lead to checks everywhere | **Taken.** A list of their own |
| 9. Leave out the 5 cm rule and the two halves of a broken rope | **Taken.** Both out |
| 2. Two sleepers that stop pushing each other must wake | **Taken** as a rule with a test |
| 3. The reader needs the kinds, and `eng-sim` has to compare its joints with those of physics | **Taken** |
| 4. The middle of a cut body, both places kept while waiting, waiting joints on a cut body | **Taken.** The first two were meant, but not said clearly. The third was missing |
| 1. The first of the four calls still holds the step before | The trial patch already did it right, lock included. Now written down |
| 6. The limit of 4,096 on one fixed body | Known. Now with advice, and ropes are said to be in no group |
| 8. A pull in a single step may be too short to judge by | Already the third of the risky points, with the same remedy |
| 7. Name a part of a thing at each end, for a falling man | **Not taken.** His joints are inside one person and need no names. A field with a default can come later without breaking a file |

Its extra idea, a rope whose length can be changed, waits for the sails.

## Left for Breaking
From the second review of parts 4 and 5, 2026-12-30:
- ~~A load over the strength less than half of the time never uses up the patience.~~ Mended: only what is heavy enough for a joint makes it settle, see above.
- **Something joined again and again** to the same few things breaks a few sound joints: 2 of 30 rows at 20 or more changes a second on the same six planks. Seen at every 8, 11 and 27 steps. At up to 20 changes a second spread over a hull nothing sound broke. A heavy beam on two brackets that bear 1.2 times their half also lost one after 610 steps when the other was remade every 20: the load goes over to it, see above.
- **The test "1,000 sleeping joints, 0.2 ms" has little room:** 0.18 in a development build, and on a noisy computer all five tries failed in 4 of 40 runs. Its limit stays. Asking only the joints of things that are awake might help, but changes the library again and so needs `@saaf1`.
