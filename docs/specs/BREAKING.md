# Breaking: the design before the code

- **Status:** Approved by `@saaf1`, 2026-12-30, with the simple sweep of [rule 5.2](#5-what-falls) and not the exact sum. Steps 3 to 5 of [the build plan](./BREAKING-PLAN.md). Joints are in `main`, so it can begin.
- **Asked for by `@saaf1`:** things break as easily as in real life, sticks snap **anywhere** and not at ready-made places, things fall under their own weight, and it looks right for a tenth of the cost of doing it exactly. First a wall on land, then a mast, then holes in the hull.
- **What it rests on:** [the first design](../research/round18/2-breaking.md) with its sizes for oak, Gemini's plan (branch `docs/breaking-anywhere`), and [two throwaway tests](#what-the-two-tests-showed) on 2026-12-30. A critic then tried to break it.

## The idea
A thing is one solid body and a list of which piece holds which. A blow writes down **where and how** each piece broke, about 32 bytes. Everything else follows from that note: the shape to bump into, the splintered picture, the hole that water runs through, the save file. Untouched things cost nothing.

## The rules

### 1. One blow, one answer for each material
- A blow says which piece, where, which way, how much energy, how wide and how sharp. It never names a weapon.
- A material is a text file of about nine numbers: weight, stiffness, strength when crushed and when bent, toughness along and across, whether it splits, shatters, dents or tears, and what its inside looks like. Real values.
- **The saved break says of which kind it is.** Only "snap" (rule 3) and "knocked loose" (rule 4) are built now. Glass, sheet metal and slabs get a kind of their own later, and old saves stay valid.
- **Fast small things, such as a ball, don't fly in physics while something breakable is in their way.** At 400 m/s a ball goes 6.7 m in one step, through several planks, and physics would only see the old, whole wall. So `eng-sim` moves it for that step, piece by piece: it loses what each plank takes, and goes on slower, sticks or bounces. The ship gets the push that the ball lost.
- **Slow heavy things, such as a falling mast,** strike through the contacts that physics reports. Those must first say which piece was hit. They come after physics has stopped the mast, so when something broke, both get back the speed they had, less what the breaking cost. Otherwise a mast would halt at every rail.
- **The order in a step** becomes: orders, balls through breakable things, physics, hits of heavy things, damage, what is loose, new bodies, removals, facts out.

**Built in step a:** [`eng_sim::blows`](../../crates/eng-sim/README.md) and eight [materials](../../assets/materials), against [answers written first by someone else](../research/breaking/expected-blows.md). What that showed:
- Bare strength can't give all depths: a ball meets about 1 times the strength of oak, half that of stone, 4 times that of steel. So each *kind of failing* has a few numbers, and no material has one.
- The first design has a ball stuck at 45 to 60 cm of oak also at 380 m/s. The trials of 1834 say 1.1 m, and those count.
- A blade of 8 cm can't cut a plank of 20 cm in ten blows at one place. Tested on a stick of 8 by 8 cm. Step c has to let blows walk across the width, or say how much more they take.
- "Sharper is never less deep" in the expected answers means **at the same length of edge**. At the same total width a rounder edge also has less that is straight, so a shallow dent gets deeper again from a sixth of the width up to a ball. Buried deep, a ball makes a round hole, which has 21% less area than a square one, so it goes up to 1.27 times as deep as the edge that goes least deep.
- Until a blow gets through, something of the thickness is always left for the next one.
- Cloth never stops a ball. What a sack is filled with does, so that is a material of its own.
- The tables of 1834 couldn't be opened. Their constants are from memory, and so are most values of the materials.

**Built in step b:** `Shape::Parts` in [`eng-physics`](../../crates/eng-physics/README.md) and [things made of pieces](../../crates/eng-sim/README.md) in `eng-sim`. What that showed:
- 20,000 boxes on a Mac: a cut takes 0.4 to 0.8 ms in physics for a fixed body, 1.5 to 2.1 for one that moves. Most of the rest of the step goes into finding what still hangs together.
- Putting the groups together anew each time took 3 to 3.7 ms, as the library counts every part again. So a big body keeps an editor that remembers them.
- Rule 5.1 takes every fastening as a hold, also one that only lies there. So a stone without anything below it can hang under a plank that lies on it. Part e has to look which way a face bears.
- Stretches have their numbers, but nothing uses them yet.

**Built in step c:** [snapping](../../crates/eng-sim/README.md) in `eng-sim`, as an order that any cause can give, against [answers written first](../../crates/eng-sim/tests/snapping.rs). What that showed:
- An axe cuts a stick of 8 by 8 cm where it is struck. A plank 20 cm wide needs blows that walk across it: at one place 40 blows leave half.
- A chopped stick snaps before the blade is through, because the blow bends it. That needs a light striker to set the heavy stick moving, or it snaps far too early.
- The known limits of the blows pass [their tests](../../crates/eng-sim/tests/blow_limits.rs), which ask the formula alone: a pebble breaks a pane, a football comes back from canvas, an arrow stays in an inch of wood, a bullet goes 15 to 45 cm into sand, and speed changes smoothly with the angle. The values for glass, arrows and bullets are from memory.
- **Known limit, a pane in a scene:** there only sticks break, so a square pane never does. Glass needs a kind of break of its own (rule 1).
- **Two numbers are set to fit:** how hard a hole grips what follows the tip, by the arrow, and how much a bullet slows when it turns over, by sand.
- **A striker's length is a guess,** as nobody says it: at least as long as if it were of iron. Above 20 times its width, such as a heavy pick with a narrow tip, it counts as no shaft at all: nothing rubs behind its tip, and it doesn't turn over. Better would be a blow that says its length.

**Built in step d:** [walls, fences and carts](../../crates/eng-sim/README.md) that balls and heavy things strike, against [answers written first](../research/breaking/expected-wall.md). What that showed:
- **Mortar decides.** A ball at 50 m/s goes 2 cm into a brick, and the brick still flies out whole, because its joints hold less than the ball brings.
- **What physics already took from a striker has to come back.** It stops a car at the first brick before anybody asks whether that brick holds. Each struck thing gives back only its own part, or a splinter gets the push meant for a whole wall.
- **Known misses, each in a test that fails if it gets worse or better:** a car at 20 m/s comes out of a fence at 18.2 m/s (expected 18.5 to 19.4). Moving a front by 1 cm changes what comes out by up to 11% (10). Brick of 33 cm lets a ball out at 217 m/s (at most 206), and stone of 60 cm at 69 (nearly always stuck): each leaf takes what it should, but nothing makes a thick wall harder than its leaves.
- A loose ram of 60 kg knocks about 30 bricks out of a wall of 21.5 cm (8 to 15).
- **A ball that stops in a wall falls out in front.** In reality it stays in there.
- After a blow, what flies about can differ in the last digits if other bodies are in the scene or the scene is turned. The blow itself doesn't.
- **A car into a wall is dear:** 139 bricks at once take about 11 ms in that step, and 5 in each one after it while they tumble. Two tries brought it down from 20. The rest is mostly physics moving that many loose things, so fewer or calmer bits are the way on, not faster sums. A ball costs 0.3.
- **A car pushes one slab out of the foot of the wall,** and what is above stays up until part e lets it fall by its weight.

**Built for step d2 so far:** [cracking](../../crates/eng-sim/README.md), rule 4. What that showed:
- One rule fits a brick, a stone of 20 cm and one of 50, in a wall and on a floor: 41, 840 and 12,600 J, all inside [what was expected](../research/breaking/expected-wall.md).
- **A brick in mortar doesn't bend.** It did in step d, so 1 J broke it. Now nothing brittle bends whose holds are closer together than twice its thickness.
- A square pane breaks too, but in two, like a stone. Shards are still to come.
- **Just below what gets a ball through, rubble decides.** Of a ball of 5 kg at 30 m/s, 1.2 m/s are left behind a wall of 21.5 cm. At 60 m/s it bounces back off the bricks it knocked out.

### 2. A hit that doesn't break it leaves a mark that counts
Up to four scars a piece, and how much of its thickness is left along its length. The next blow starts at the bottom of the last one. When too little is left for what it carries, it snaps there.

### 3. A stick snaps where it was hit
- Planks, beams, masts and trees are sticks with a long direction. A break is a place along the stick, a slant, a side that was pulled, a length of splinters and a seed.
- **What is left of a stick is the stretches between its breaks.** Each stretch keeps the fastenings that lie on it. So a plank between two ribs that is hit in the middle leaves two stubs that stay, and a middle that flies off.
- **A stretch gets a number that is never used again.** Plank 812 breaks into 812.1 and 812.2. When 812.1 breaks again, that gives 812.3 and 812.4. A rope or a ladder remembers the plank and the place on it, and finds its stretch by that. [Things come and go](./COME-AND-GO.md) says "two born pieces" and is brought in line.
- **Whoever breaks a wall also writes the opening:** where, which way, how big. Light, people and water read only that.
- **The picture is the torn cut.** Each half gets a flat cut where the torn part begins, and the outline of that cut is filled with splinters that carry the old outside on to their tips. Both halves read the same heights from the seed, so they match.
- A hole in a hull is several planks, each broken at two places. There is no separate way to make holes.

### 4. Stone lets go at the mortar, then cracks
Mortar is weaker than stone, so most hits knock out whole stones. A hard hit cuts the stone itself through the place that was struck, with the same cut and a rough face instead of splinters. Many weaker blows do it too, but not the weakest.

### 5. What falls
1. **Always:** whatever no longer hangs on to the ground comes loose as one body with the motion it had. On a thing that isn't fixed, such as a ship or a cart, the heaviest part stays the ship. If two weigh the same, it is the one with the lowest piece number.
2. **After a break only, does the weight still sit over what holds it?** One sweep from the top down adds up the weight above each level and where its middle is, and compares pull and push there with what the fastenings bear. The same sweep from the four sides judges what sticks out, such as a balcony. Where it fails, that level lets go and **physics does the tipping**. A cracked joint still stands while the weight is over it. What lies on a floor counts as weight. A new hit simply means a new sweep.
3. **A beam, mast, crane arm or wing on its own** is judged by its own thickness, also in the middle between two supports, which the sweep can't see. **All loads on it count, each as a place and a force:** weight, ropes, wind, people. It costs nothing while nothing changes: a stick remembers the most it has passed under and is judged again only when a load goes above that, or when it lost thickness.
4. **It must not look clean.** The time saved by the simple sweep goes into what people see: cracks, dust and creaking just before it goes, a few loose stones first, a jagged line that follows the mortar, and big pieces that break again when they land. The warning is a fixed number of steps, so replays agree.
5. A model that is already past half of its strength when untouched is refused when it is cooked. Stones always get at least a little mortar: without any, an untouched wall crumbles in this sum.
6. **Which things:** those at rest and held from below, of up to about 2,000 pieces, which takes 1.3 ms. **What holds a piece may be a piece of another body,** so a castle made of many bodies comes down as one, and no upper half hangs in the air. Things on wheels come later. A ship has rules 1 and 3. At 20,000 pieces a sweep takes 35 ms and would have to be spread over steps: later, if it is missed.

### 6. Landing
A big loose piece that lands hard breaks once more, along its weakest joints, into a few lumps. No sum there: a simple cut looked right.

### 7. Limits that every replay shares
They count work, never time on a clock.

| What | Limit |
|---|---|
| Hits on one body in one step | All taken together, one rebuild |
| Bodies rebuilt in one step | One big one. Others wait their turn, a few steps at most |
| Real chunks knocked out of what was hit | 2 to 4. The rest are drawn splinters and dust. What falls because it lost its hold comes on top, as one body |
| Loose pieces in the world | About 200. The smallest that lie still go first. **Not yet on a moving deck:** there nothing counts as still, so nothing goes. Part f needs it |
| Sweeps in one step | One thing. Others wait their turn |

### 8. The picture never holds up the simulation
The simulation needs only the simple solid, which takes well under a thousandth of a millisecond to cut. The splintered end is made beside it, with wide splinters. Fine ones are an extra for thick timber closer than about 5 m, only if anyone misses them. Dust from the hit covers the wait. **Models for far away must show the same holes,** or a ship heals when you sail off.

### 9. Saving
Saved: breaks, scars, lost fastenings, which stretches each loose body holds, and bodies that still wait for their new shape, and which ropes parted and where. Not how their ends lie. Never the broken shape itself. Load cuts it again. Physics saves whole shapes today, so that has to change, or four ships fill the file.

### 10. When something lets go
*Proposed on 2026-12-30, after `@saaf1` saw the first film of joints, where a rope and a hinge simply let go: "It should just be generally when things break, like you should be holistically modeling that tension."*

**Whatever holds a load is stretched or bent like a spring, and letting go sets that free.** One rule for everything that can break. No code asks what the thing is: a rope, a beam, a hinge, a pane or a sail tie differ only in their shape and the numbers of their material.

| Moment | The general question | Answered by | Today |
|---|---|---|---|
| **Before** | How far does it give under its load? | Load, shape and the stiffness of the material (rule 1) | Nothing shows |
| **Which goes** | Who takes over the load? | Physics, patience, rules 5.2 and 5.3 | Works for joints |
| **The snap** | How much was stored, and where does it go? | The sums below | Missing |
| **The torn face** | What does its inside look like? | The kind in the material: splinters, strands, crumbs, shards. Also where a fastening pulled out | Planned for wood and stone |
| **What is left** | Where do the remains go? | Every end stays, and hangs, lies or falls. Nothing vanishes unseen | What held is gone |
| **What stays whole** | What does a thing do that loses its load? | It springs back too | Missing |

- **Stored:** half the load times how far it gave. **An end springs back at** stress / √(stiffness x density), half of that if it was bent and not pulled. **The load is the one at that moment, never more than the strength:** the reading in a jerk can be many times the strength. A joint without a strength isn't measured, so it has nothing stored. What is cut while slack just drops.
- **The speed is only for what is drawn:** ends of thin things, splinters, bits, dust. **A big piece that comes free gets none of it;** physics moves it, and what hangs on a tight rope is thrown by that rope's own spring already. At the moment of the break, all that flies together has no more energy than was stored plus what the blow brought, less what tearing took (toughness x torn face).
- **What loses its load without breaking springs back too:** a mast when its stay parts, a branch when a climber lets go, a crane, a bow. One damped swing toward load / stiffness, drawn only, as a formula. The same formula draws the bend before. What would swing faster than about 15 times a second simply goes straight. It needs the load as it is *now*; rule 5.3 notices only when a load rises.
- **One fact says it.** `Frame::broken` has the place, the direction and the load. It also gets the material, what was stored and, if known, who or what did it, as an optional lasting `Name`. Every kind of break writes it, a rope cut by an order too. That order says where; a plain `Vanish` stays silent. Sound, dust, bits and motion only read it. Today no order cuts a rope, and the place is always the end on the first thing.
- **The remains stay on a list that is saved** (rule 9). At most 200 (a first guess), the oldest go first.
- **Thin things that hang or lie** (ropes, cables, chains, vines, a torn strip) move with the one [net of the cloth plan](./WIND-AND-CLOTH.md#a4b-thin-things-that-hang-lie-and-whip-after-a4), one point wide.
- **Left out:** staying bent (metal that dents needs a kind of its own, rule 1), a whipping end that hurts or hits something, slow slipping of glue or friction, ropes round corners, and pressure as in a tyre or boiler. What was stored is a plain number, so a later cause can fill it.

**Tried outside the engine** ([scripts](../research/letting-go/)): the same sums for all, and only numbers differ. Held against fine springs and masses. For bent things the table shows those; the rule comes within 15%.

| At its breaking point | Springs back at | Stored | Gives before |
|---|---|---|---|
| Hemp rope, 4.6 m | 65 m/s | 6,900 J | 245 mm |
| Steel cable, 10 m | 29 m/s | 3,700 J | 81 mm |
| Chain, 5 m | 16 m/s | 850 J | 38 mm |
| Beam on two posts | 11 m/s | 2,000 J | 70 mm |
| Branch | 10 m/s | 110 J | 476 mm |
| Glass pane in the wind | 1.7 m/s | 8 J | 30 mm |
| Stone lintel | 0.5 m/s | 26 J | 0.4 mm |

So a rope whips, wood jumps and stone just drops, without anybody writing that down for each. Of stiff things one sees the bend and the straightening, not the speed. A tent line and a hinge screw fit as well. The swing came within 7% for five things. The numbers of the materials are round guesses.

**What building it added** (c2, for joints and sticks):
- **How fast a stick swings** needs to know how much of it moves: a quarter of its mass counts if it is held at one end, half if at both. Of a rope, a third.
- **A load spread along a stick** goes down 0.64 of the greatest give on average, so that much is stored.
- **Where a rope parts by itself** is chosen by its name and the step, between a tenth and nine tenths along. One that nobody described parts at its first end, as before.
- **A load that fades** is followed as it goes. Only what goes at once leaves a swing.
- **The form across** is measured from a piece's own solids, in the middle of its length. A round stick is 0.59 times as stiff as the box around it, and a tube much less. Blows use the same for how a piece bends. How deep they go into a hollow one still takes it for full.
- The eight things: six were right by text alone. A round snare and a hollow bamboo pole both missed for that one reason, and needed code once. Then all were within 13%, and two is the most this rule allows. **That was measured with tests that aren't in this repo yet.** Until they are, nothing here proves those 13%.
- **What is in the repo:** the energy of a stick that snaps, and how its loose piece flies, against four cases worked out without this code ([`snapped_energy`](../../crates/eng-sim/tests/snapped_energy/README.md)). All four fit. What comes loose gets all the push that the striker lost, and never more energy than the blow has left once tearing and springing back have taken theirs.
- **A rope is never stronger than its material.** One that is `made` too thin for its `strength` is refused by name.

**Proof that it is general:** eight unlike things, chosen after the code is done by an agent that didn't write it. **Only text for each, no new code.** If more than two need code, stop and rethink the rule.

## What a model has to bring
Breaking is only the plumbing. How such models are made is a plan of its own, written while this is built.

| For each piece | Why |
|---|---|
| A name, and a simple solid of its own | To know what was hit |
| Material, and which way the grain runs | To know how it answers |
| What it is fastened to, where, and how strongly | To know what falls. Pieces that touch are found by themselves; ropes and hinges are written down |
| Whether it moves | Then it is an object with a [real joint](./JOINTS.md) |
| Corners that know their piece | So a broken piece can be hidden without touching the rest |

`tools/cooker/make-detailed-ship.mjs` already lays each plank by itself and then melts them together. Keeping them apart is the way in.

## What the two tests showed
Measured on the cloud computer, one core. Throwaway code, nothing of it is in the repo.

**Snapping a plank, a curved plank and a mast.** Pulling the far corners back squashed curves and iron hoops. A ready-made broken end showed a seam on a curved plank, and all neighbours look alike. The torn cut showed neither.

| Both halves together | Wide splinters | Fine splinters |
|---|---|---|
| Plank | 0.16 ms, 1,700 triangles | 0.39 ms, 3,500 |
| Curved plank | 0.17 ms, 2,000 | 0.51 ms, 4,100 |
| Mast | 0.48 ms, 4,700 | 1.36 ms, 9,400 |

No gaps in 1,000 random breaks of each. Side by side, the two look the same on a plank from about 3 m and on a mast from about 6 m. Still fake: blunt tips, no long cracks back into the wood, axe cuts too clean. What was modelled inside the torn part, such as a bolt, is lost.

**What falls.** Twenty cases, with the right answers written down first: walls, a tower on four pillars, a balcony, beams, a floor.

| Rule | Right of 20 | Cost after a hit, 2,000 pieces |
|---|---|---|
| Hangs on to the ground | 15 | 0.07 ms |
| Weight handed down from piece to piece (Gemini's) | 15, always the same as above | |
| Every joint worked out exactly | 20, with a limit chosen after seeing the results | 8 ms a pass, 7 to 19 passes, up to 2 s for a big wall |
| **The sweep of rule 5.2** | 20, with nothing tuned | 1.3 ms, once |

- Weight alone hardly ever crushes stone: a tower of 58 tonnes on one pillar uses 3% of its strength. Things fall because they **tip**.
- 900 stones shot one by one out of a wall: nothing fell that shouldn't, also with half as much mortar.
- With half as much mortar the plain sweep got 19. It gets 20 when a cracked joint may stand while the weight is over it.
- The sweep misses a beam that breaks in its middle. Hence rule 5.3, which is **not tried**.
- 181 random holes: the sweep and the exact way agreed on 154. Nobody knows which was right in the others. The side sweeps were improved once after that.
- The tower's top tipped the right way by itself in physics and lay flat after 2 s. A long wall that broke in two stayed up, because its teeth hook together.

**Not tried at all:** the blows themselves. How a ball goes through or sticks, how a plank gets thinner and when it snaps are worked out on paper only. Hence part a begins with one plank, one ball and one axe.

## What to hold it against
[Films and measured numbers](https://github.com/SAAF1/Game-engine/blob/docs/next-round-review/docs/research/next-round/2-footage-and-facts.md), collected by Gemini with sources. Not all checked by us. The ones that decide something:

| In reality | So |
|---|---|
| 1834 trials: a 12-pounder ball with a full charge goes 1.1 m into oak at 100 m, 0.45 m into rubble wall. Elm lets it 1.3 times as deep, pine 1.8 | Expected numbers for part a |
| A 10 kg ball at 350 m/s goes cleanly through 45 cm of oak with small splinters. At 300 m/s it breaks through 90 cm and tears out chunks of over 10 kg | A slower exit does more harm inside |
| Oak splits along the grain for up to 2 m, splinters fly 13 to 15 m | We leave out long cracks. Splinters may fly that far |
| Old lime mortar holds 0.08 MPa in pull and 0.11 in shear, stone 80 | Cracks follow the mortar |
| An undermined wall tips over **in one slab** and only breaks when it lands (film of 1897) | Rules 5.2 and 6 are right. No cloud of single stones in mid-air |
| A thick post under the axe stays upright until the last blow | Rule 2: no slow leaning |

No free film of a ball hitting oak or of a mast snapping was found.

## The order, and when each is done
Each is its own pull request with a clip and its numbers. Old scenes may not get slower.

| Part | Done when |
|---|---|
| **a. Materials and blows** | First one plank alone, outside the engine: ball and axe give the depths in the first design. Then the same ball on oak, stone, steel and a sack gives four answers, and no code names any of them. A ball goes through a thin plank slower than it came, and sticks in a thick one |
| **b. Pieces and what holds them** | A body of 20,000 pieces costs the same as before when untouched. A cut puts it together again in groups of 64 with the kept shapes of its pieces, in under 4 ms. The save grows with what broke, not with the size of the ship, also while a second body still waits for its new shape. **Needs first:** `eng-physics` keeps the shape of each part, and a contact says which part was hit and how fast. A stretch gets a number of its own beside the piece, not inside `Name` |
| **c. Snapping and marks** | One plank, ten blows of an axe: it gets thinner, then snaps where it was struck. Saved after blow five, it ends the same. **Known limits of the blows, to deal with here:** they only crush. Thin brittle things break by being bent, so a fist or a pebble doesn't break a pane of 4 mm; whether something bends through is judged by rule 5.3. Soft strikers such as a football go through canvas, which in reality gives way. An arrow leaves a thin board too easily. At some angle a striker goes from stopping dead to losing next to nothing: 24 degrees from square for a ball at 60 m/s on oak, 65 on stone, 88 for a bullet. Bullets go 1.5 to 4 times too deep into sand, as real ones tumble |
| **c2. Letting go,** rule 10: joints and sticks first, thin things once the net of the cloth plan is there | The eight unlike things of rule 10: the end's first speed, the give and the energy within 25% of springs and masses, not of our own formula. Cut while slack: nothing. At half load: half the speed. In a jerk: no more than at its strength. A stick held at one end springs back when a rope on it parts. Until part e, the load on a stick comes from its joints or from the test. The thin things are judged once A4b is in. Up to 200 remains nothing vanishes, also after loading a save. A rope with a material and a thickness takes how far it `gives` from them: `pull` / (stiffness x cross-section); without them it stays as it is, so old scenes end the same. Costs nothing while nothing changes, and under 0.5 ms (cloud) when 20 things let go at once |
| **d. The wall on land** | **What is wider than the piece strikes several:** a blow doesn't know how wide the piece is, so today a car bounces off one brick. **Stone never cracks through** either: a sledge with 250 J only dents a brick by 16 mm. Brick lets a ball in 1.4 to 1.7 times too deep, and a pickaxe goes 2 to 5 times too deep into stone. A ball knocks out stones, and what hung on them falls. Nothing floats, and all lies still after 10 s. A plank flies off a rolling cart and the wheels stay on |
| **d2. Rough cuts and flying bits** (`@saaf1`, 2027-01-01) | One way for every blow and every material, no axe effect. **The face of a cut** is rough in the way its material tears: along the grain in wood, in crumbs in stone, in shards in glass. The word stands in the material's file. **Bits fly** where a blow took something away: as much as it took and no more, off the side the blow came from or went out at, with no more energy than [rule 10](#10-when-something-lets-go) allows. Most are only drawn; 2 to 4 real chunks at a hard hit, as in rule 7. The simulation says where, how much and how fast, and the same replay gives the same bits. Shown with the same code on a chopped plank, a wall hit by a ball and a broken pane. An agent that didn't build it says of each picture: is the cut uneven, and can you tell wood from stone by its bits? A cut nobody looks at costs nothing, and 20 hits at once stay under 0.5 ms (cloud, simulation). Two honest tries, then it is parked |
| **e. Falling by weight**, filmed for `@saaf1` | The twenty cases and the beam that breaks in its middle, in the engine itself. The tower tips. A tower made of two bodies falls like one made of one. A beam loaded more and more snaps within 5% of the load worked out by hand. Under 1.5 ms a step |
| **f. The mast** | First on land, then on one ship. It snaps within 15 cm of the hit and goes over the side. No rope is dropped silently. It breaks what it lands on and doesn't halt at the first rail. In its film, [watch for what hangs on too long](JOINTS.md#left-for-breaking) |
| **g. Holes one can use** | First in the wall of the [shed](./MODELS.md#the-steps), then in the open boat, then in a ship, with the same code. A ragged hole, seen at 10, 80 and 300 m. Daylight falls in, and the same ship beside her stays dark inside: today all ships of a model share one hull there. Someone sent straight ahead walks through a hole that is big enough, and not through the wall beside it |
| **h. The sea comes in** | On an open boat first. Water runs through the hole by height difference, within 30% of the textbook sum for a sharp-edged hole. She fills and leans, and with a tiny hole and a pump she doesn't. **Needs first:** a tank whose wall can open while water is in it; today walls are fixed at the start. No water is lost or made. All that changes about the water and its openings is kept in one place, so that saving it can be added. Proven by replaying, as loose water [can't be saved yet](../LATER.md#saving-during-a-big-battle-and-with-water-aboard) |

**d** leaves cracked stones (rule 4) for last, and they may wait: most hits only knock stones loose.

**Before f:** [the battle's simulation gets lighter](./BATTLE-SPEED.md). It takes about 17 ms a picture on the Mac, on a thread of its own. A mast that falls wakes people, and with everyone awake a step takes three times as long. So before f goes on a ship, steps 1 to 4 there are done and the battle with everyone awake is measured. If that is still too slow, f stays on land and on one ship, and the numbers go to `@saaf1`.

## When to stop
- **If falls still look too clean on film,** the exact way can take the place of the sweep: same question, same answer, nothing else changes. It costs more building than it seems: it runs over many steps, has to be saved half-way, and close calls hang on small settings.
- **Rule 5.2 goes** if after two honest tries a wall falls for no reason anyone can see, or a hit can't stay under 1.5 ms at 2,000 pieces. Rules 5.1 and 5.3 stay.

## Left out for now
Holes in the middle of one wide sheet (such walls are built from planks), dents in metal, long cracks along the grain, walls without any mortar, whole ships that break up by their own weight, cloth that tears, wounds from splinters, fire. [LATER.md](../LATER.md) keeps the way open.
