# What bodies can do

- **Status:** Part A approved by `@saaf1`, 2026-12-30. Part B waits for their eye. Nothing is built.

*Plan, no code. (m) measured, (w) worked out, (g) guess. I read the linked studies only as search summaries. Starts after joints and "Feet" in the [breaking plan](./BREAKING-PLAN.md).*

## The idea

**The simulation keeps a few facts about each person. The picture works out the rest, only for people in view.**

| The simulation knows | Only picture |
|---|---|
| Place, speed, stride, load, strength of each limb | Knees, elbows, fingers, face |
| State: on his feet, stumbling, limp, getting up, swimming | Lean, flinch, arms thrown out |
| What each hand holds, and by which grip | How the fingers close |
| Where a limp man's parts are | Cloth, skin |

A shot must hit an arm the same way in every replay, seen or not. So one small function, shared by both sides, turns state and stride into a rough pose of a few capsules. It runs only when something hits him.

**Part A has right answers, so agents can build it alone. Part B is looks.** A comes first and works without B: stiff men, but correct.

## Rules

1. A hit is the breaking plan's one blow: which part, where, which way, how hard. Ball, fist, beam and jerking floor all use it.
2. Taking hold is one thing. An object's text file lists its grips: where, which way, one hand or two, where to stand, what it does (carry, turn, pull, hang on). Always: go, line up, hold, do, let go. The ladder becomes one of these.
3. Legs, hands and head are separate, so a man can walk, carry and look.
4. Who falls limp depends on order, never on the camera.
5. Player, script and later a mind ask through one recorded door, and get yes, or no with a reason.
6. An agent never tunes a number to pass a test.

## Limits and costs

A step may take 16.7 ms. 3,200 men already use 17 to 21 ms with a tenth walking, on a slow cloud machine (m).

| What | Cost |
|---|---|
| Standing man / walking man | almost 0 / 0.02 to 0.035 ms (m) |
| 20 men falling limp, 11 parts each | 3.4 ms a step, worst 4.6 (m) |
| 100 men falling limp | 21 ms, worst 29 (m): too many |
| Until a limp man lies still | about 4 s on a floor, 5 to 7 on stairs (m) |
| Saving a man in mid-fall | 18 kB (m); at rest under 1 kB (g) |
| Feet and knees for 100 men in view | 0.28 ms (m, PR 100); nearest 300: 0.9 (w) |

**At most 20 are limp at once, first come first served.** That is about five a second (w). Number 21 topples as one stiff body, by formula, into a stored pose. Once a man lies still on his floor for a second, his parts go away and only the pose stays, even on a rolling deck (not tried yet). A blow, or losing his floor, brings them back.

## Already tried

I ran a throwaway test of limp bodies with our joints: 1 to 200 men on a floor, stairs and in a pile.

- Saved in mid-fall and loaded: 0 of 600 steps differ.
- Joints need a little stiffness (3 N m). Without it, some of 20 men still twitched after 20 seconds.
- Shoulders, hips and neck need one new joint, a ball with limits. Jolt has it.
- A pile of 50 took 16 s to lie still. Hence the limit.

**One more to run first:** compare the rough pose with the drawn man in every clip. If a part is over 10 cm off, shots will miss arms: fix it before A2. That is the first thing A2 does.

---

# Part A: right answers

**How it is judged.** Numbers come before code. Each test must first be seen to fail. Places: a street with stairs and a cart, a siege ladder, a floor rolling 15 degrees. Saving, loading and replaying may differ by 0 bits. A second agent, who didn't build it, writes three new cases. Clips show plain bodies with pushes and grips drawn in.

**A1. Feet.** The breaking plan's round, plus stairs and body sizes. Pull request 100 is not in `main`: take from it what passes these tests, and write the rest.
*Right:* in the pose as drawn, a planted foot slides at most 1 cm and sinks or floats at most 1 cm. Knees never bend backwards. Step length grows with speed as in studies (6.5 mm for each step a minute): 0.68 m at 1.2 m/s (w), within 5%. Today it is always 0.63 m.
*Clip:* five sizes of people cross stairs, a moving cart and the rolling floor.

**A2. Pushes.** Who sways, steps or falls follows from one [published formula](https://pmc.ncbi.nlm.nih.gov/articles/PMC7952635): place of his weight + speed ÷ 3.1. If that point is over his feet, he sways. If a quick step (0.35 s, up to 1 m) can still reach it, he steps. If not, he falls. For a standing 75 kg man pushed forward (w):

| Push | He |
|---|---|
| under 30 N s | sways |
| 30 to 90 N s | steps |
| over 90 N s (a 20 kg crate at 4.5 m/s) | falls |

*Right:* 200 mixed pushes match the formula, worked out separately. Leaning and let go, he saves himself with one step up to 22 degrees (w). Real young adults managed about 20 in one small study and [30 in another](https://media.isbweb.org/images/conf/2005/abstracts/0401.pdf). Balls hit people. Today they don't. As long as there is no A3, "falls" is the stiff topple by formula of number 21 above.
*Clip:* a row of men, each pushed harder than the last.

**A3. Limp.** He takes over the pose and speed he had.
*Right:* no jump over 1 cm or 5% of speed when he goes limp. No part goes under the floor. No joint is over 2 cm apart or 5 degrees past its limit. On a still floor energy never grows. 20 men cost under 4 ms a step (cloud). Of 100 hit at once, 20 fall fully and 80 topple.
*Clip:* men fall down stairs and off a wall. Then a hundred at once.

**A4. Getting up.** Four poses by rule: lying, all fours, one knee, standing. Hands and feet meet the real floor.
*Right:* he gets up from 50 random lying poses, or stays down with a reason (no room, too weak). No part moves faster than 3 m/s (g), and the feet obey A1.
*Clip:* ten men get up. One, under a low beam, can't.

**A5. Holding.** Gate, crank, rail, rope.
*Right:* the palm stays within 1 cm of its grip while either moves. On a floor tilting to 40 degrees the holder stays and the others slide. Above 400 N a hand (g) he loses his grip, within 5%. Two men can't take one grip. **The real test:** the second agent adds a fifth object with a text file alone.
*Clip:* one man uses all four.

**A6. Carrying and pushing.** Small carried things stop being bodies and add their weight. Large ones stay real.
*Right:* a scale under a 75 kg man with a 20 kg sack reads 95 kg, within 1%. He pushes no harder than his arms and foot grip allow. A cart speeds up as its weight says, within 5%, and faster with two men. Loaded men still match A2.
*Clip:* carry a sack upstairs, push a cart through the gate, drop all when hit.

**A7. Water.** Lift comes from the water he displaces.
*Right:* full lungs float and empty lungs mostly sink in fresh water, as [98 measured men did](https://pubmed.ncbi.nlm.nih.gov/617991/). A still man settles within 2 cm of the worked-out depth. Swimming holds his mouth above water in 1 m waves. 10 kg of iron pulls a limp man down. He climbs out by any grip within reach.
*Clip:* men fall off a quay. One swims to a ladder, one holds a barrel, one sinks.

**Tools and stores to try first,** found by `@saaf1` and Gemini ([notes](../references/characters-and-motion.md), newest in [pull request 163](https://github.com/SAAF1/Game-engine/pull/163)). Nobody here has run them yet. One honest try each, then our own way. Licence and source go into `CREDITS.md` before anything is copied.

| What | Where it helps |
|---|---|
| [Neko Animator](https://github.com/neko-legends/neko-animator) (MIT): finds sliding and sinking feet, moves a clip to our skeleton | A1: a second opinion beside our own foot test. Part B: every clip passes it first |
| [Karada Pose](https://github.com/hanageruge/karada-pose) (CC0): 1,972 poses, how far each joint bends, reaching, grips | A3: joint limits. A4: poses for getting up. A5 and A6: how arm and shoulder follow the hand |
| [Handcraft](https://github.com/kevintngo/handcraft) (MIT): 64 hand clips | A5: how fingers close on rail, handle and rope |

**Order:** A1, A2, A3, A5, A6, A4, A7. A5 needs only A1, so a second agent can build it meanwhile. The ship then passes the same tests with only new text files.

**Stop** when a step misses its number after two honest tries. Keep the last good version and take the next step that doesn't need it. If A3 is too dear, lower 20 to 12. Never loosen a number.

---

# Part B: looks

**B0. A shelf of films, before part B.** Agents can't reach most film sites, so someone must save 5 to 10 seconds per row, outside the repo, with source and rights. I **haven't watched these**. Gemini did look through [films for pushing, falling, getting up, carrying and swimming in clothes](https://github.com/SAAF1/Game-engine/blob/docs/next-round-review/docs/research/next-round/2-footage-and-facts.md#2-people-pushed-stumbling-falling-getting-up-carrying-rolling-deck-swimming-in-clothes): start there. Nobody has a good one yet of walking on a rolling deck.

| What must be true in the picture | Judge against |
|---|---|
| **Walking:** hips sink and rise. Arms swing against legs. No two neighbours in step | Wikimedia Commons: *Pyrkon 2026 ambient flow of people 1*, *Cruce peatonal de Eje Central* |
| **Stairs, carrying:** he leans into the climb and away from the load. The free arm goes out | Muybridge, *The Human Figure in Motion*: going down stairs, carrying a basket |
| **Rolling deck:** feet wide, body upright to the horizon, knees give, hands search for a hold | *Around Cape Horn* (1929), watch only |
| **Pushed:** head and arms lag behind. Arms go out. The last step is the smallest | [Stumbling study](https://data.4tu.nl/datasets/16e319e8-808f-4851-8adf-4e104025ed54) (CC0, with video) |
| **Falling:** knees go first. Only a man awake reaches for the floor. Parts land one after another, no bounce or twitch | [Filmed real falls](https://summit.sfu.ca/_flysystem/fedora/sfu_migrate/15354/etd8944_YYang.pdf), still to be found |
| **Getting up:** he rolls first, pushes with a hand, the head comes up last. No two alike | None found yet |
| **Swimming in clothes:** only the head dry, short tired strokes | Commons: *Kaderbataljon houdt zwemdemonstraties met volle uitrusting* |

**How it is judged.** A fresh agent sees unnamed strips, ours and real, same size and speed. It answers each line with yes or no and names the worst fault. All must be yes. **Two tries at most, then park it:** keep part A's version, save the strip and the judge's words for the owner, move on.

**Clips.** Part A needs only our four: stand, walk, rail and rope, made by rule, not recorded. Part B needs about 20 (g). Rules can do grips, leaning and pushing. Running, stopping, stumbling, getting up, heaving and swimming deserve recorded ones. Free sources:
- [Quaternius](https://opengameart.org/content/universal-animation-library): CC0, 45 clips free. List not checked.
- [Handcraft](https://github.com/kevintngo/handcraft): MIT, 64 hand clips, such as rail, handle and rope.
- [Mesh2Motion](https://github.com/Mesh2Motion/mesh2motion-app): CC0, 40 or so walks and runs, plain quality.
- [Gait Motion](https://github.com/na-bey/gait-motion): MIT, makes walks and runs by rule.
- [Kimodo](https://github.com/nv-tlabs/kimodo): makes a movement from a sentence. Needs a graphics card we don't have in the cloud.

One smoothing tool joins clips, falls and getting up. PR 100's feet and knees stay, its clip mixer goes.

## What waits

Minds, wounds, people not walking through each other, lifting together, climbing ropes hand over hand, throwing, vaulting, fighting, dragging a body, animals.
