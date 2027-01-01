# Explosions: build plan

- **Status:** Proposed. Hard review on 2027-01-01 by an agent who didn't write it: nine faults, mended below. Nothing is built.
- **Rests on:** [Breaking](./BREAKING.md) d, [People](./PEOPLE.md) A2, [Fire](./FIRE.md) A4, [Wind](./WIND-AND-CLOTH.md) A1, two published curves and a throwaway trial. Only X5, and heat in X4, must wait for other plans.
- **Labels:** (m) measured in the trial, (w) worked out, (g) guess.

## The idea
A blast is a place, an energy and a time. One sum gives the push on each square metre at each distance. Loose things then get a push, people a shove, breakable things a blow. The engine never hears what burst.

## Rules
1. **One order:** `Burst { at, on, place, energy, size, by }`, in joules and metres. `on` is the object that holds it, if any, as `Whom`. `by` is the lasting `Name` of who did it, as in `Strike`; every fact that follows carries it, and a chain passes the first one on. `size` is for a cloud of gas or a big boiler: distance counts from its edge.
2. **Two published curves, both text.** Distance ÷ cube root of energy gives the peak pressure, and from a curve of its own the push per m². Half the peak times how long it lasts is **not** used: it was up to 1.5 times too much near by and a fifth too little far away. A burst with ground or a floor close below it counts as 1.8 times the energy, any other once. X1 writes down how close.
3. **Push = push per m² × the side the thing shows × the share that is seen.** Nothing goes faster than the air behind the front. **Each of five points carries a fifth of the side,** with its own distance, ray and push: one distance for a wall of 40 m was wrong by up to 3.3 times.
4. **Walls shield.** One ray goes to each of the five points. A point is seen if nothing stands before it; the ray need not hit the target, since rays pass through people. What is hidden still gets a fifth, because blasts bend round corners (g). What holds the charge never shields, and a burst on a surface starts 5 cm off it.
5. **Blow into a breakable piece:** (push × area)² ÷ (2 × its mass). That is the energy a loose piece would get. The blow is wide and blunt. **A thing made of pieces gets its push through the blow alone,** which has its own shove, never twice. One ray a piece, the nearest 200 pieces, the rest counted. Pieces hidden by their own body get nothing. A wall that faces the burst feels the thrown-back pressure, at least double: use that curve, or write the error down.
6. **A charge is data on an object:** energy, size, which pressure, blow or heat sets it off, and how long it waits. What is set off bursts in a later step, never in the same one. A fuse runs on while its thing is away, and bursts where its holder is. If the thing has gone for good before, there is no burst. When it falls apart, the charge stays with the piece that the text names. A burst charge is spent; `vanishes: true` takes the thing away too.
7. **All is judged on the world before the burst.** Bursts go in order of birth.
8. **Facts out:** place, energy, size, time. Also what was set off, and by what. Sound, smoke, light and fire only read these.

## What the trial says
| Question | Answer |
|---|---|
| Do two published curves agree? | Yes, within 13% from scaled distance 0.5 to 40, once a burst on the ground counts as 1.8 times the energy (m) |
| Is the push believable? | A source says 172 kPa throws a standing man at about 3 m/s, without naming the energy. Our sum: 2.9 m/s for 100 MJ, 1.4 for 10 MJ (w) |
| How many rays for a shield? | One is wrong by 17% on average, five by 6%, nine by 3% (m) |
| What do rays cost? | 1,000 rays among 500 boxes: 0.8 ms (m, cloud) |

The same sum for 10 MJ **high in the air** (w). On the ground it is 639, 78 and 8 kPa, and about half as much again for the speeds. X1 makes this table anew from the published push:

| Distance | Peak | Man of 75 kg | Crate of 30 kg | Block of 1 t |
|---|---|---|---|---|
| 2 m | 409 kPa | 2.2 m/s, falls | 2.9 m/s | 0.14 m/s |
| 5 m | 51 kPa | 0.6 m/s, steps | 0.8 m/s | 0.04 m/s |
| 20 m | 6 kPa | 0.15 m/s, sways | 0.2 m/s | nothing |

"Falls, steps, sways" is the table of People A2. **Real blasts throw people less than films do.** So each world has one number, `liveliness`: 1 is real. It changes pushes only, not the curve or the breaking.

## Is it general?

| Game | Only new text | Needs other plans |
|---|---|---|
| Castle siege | Barrels at a gate, a mine under a wall | Breaking e, so that the wall falls |
| Modern town | Gas in a kitchen, a boiler, a car | Glass breaking (a later kind) |
| Hero on foot | A trap, a thrown pot, a wave of force without fire | People A2 |
| Flying game | A burst beside a wing or balloon | Wind A2 |

## What is there, what is missing
- **There:** `Runner::order`, `happen` and `answers` in `eng-sim/src/sim.rs`; `Frame` and `Event` in `lib.rs`; `add_impulse`, `cast_ray`, `body` in `eng-physics/src/lib.rs`; `Smoke` and `Blown`.
- **Missing:** a shove for people. Physics has no door for it, and in the air `walk()` in `character.rs` would overwrite it. It must be kept and fade.
- **Missing:** the area a thing shows (Wind A1 makes it; if this comes first, build it here, once) and which part a ray hit: `RayHit` has only the body, Breaking b gave parts to contacts alone.
- **Missing:** a ray that overlooks light things cheaply. `cast_ray` goes through its list of what to ignore for everything it meets: 1,000 rays with 1,000 light things cost 21 ms (m, that list alone).
- **Beware:** `oxijolt` refuses a whole push above its limits (a change of spin over 94 rad/s) instead of trimming it, so trim first.

## Steps

| Step | Lines (g) | Needs | Files | Done when |
|---|---|---|---|---|
| **X1. The sum** | 200 | **The published curve for the push,** found and read first. Then nothing | New `eng-sim/src/blast.rs`; curves as text | 24 values of peak **and push,** written by someone else from the published tables, fit within 15%. Eight times the energy at twice the distance gives the same peak and twice the push, to 0.1% |
| **X2. Loose things and shields.** Three pull requests: order, facts, limits and save; side and push; rays | 600 | X1. **The pen for eng-sim, and for eng-physics at the rays** | New `sim/bursts.rs`; hooks in `sim.rs`, `lib.rs`, `load.rs`, `save.rs`. In `eng-physics` a ray that takes a least mass and tells the part | Ten things in an open yard leave at the hand-worked speed within 5%. Behind a wall: a fifth. For 100 things partly behind it, the share is right within 8 points on average, 30 at worst. A 1 g leaf stays under air speed. Saved one step before or after: same end to the bit. Old scenes: same end, at most 0.1 ms slower |
| **X3. The door for people** | 250 | X2. **The pen for eng-physics** | `character.rs`, `lib.rs`, `save.rs` there | **Only the door:** a push in N s is kept, fades, is saved and wakes who rests. Right within 5% standing, walking, in the air, on a ladder. What he does with it, sway, step or fall, People A2 says. He doesn't end up inside a wall. Shared with People A2: whoever comes first builds it, once |
| **X4. Charges.** Two pull requests | 350 | X2. Heat only after Fire A4 | `bursts.rs`, `lib.rs`, `load.rs`, `save.rs` | 100 charges in a row go off in the 100 steps written down beforehand. A gap that is too wide stops the row. Behind a wall one stays whole. Two that set each other off burst once each. Save in the middle: same end |
| **X5. Blows.** Two pull requests | 300 | X2, **Breaking d:** before it only sticks break and no fastening lets go | `bursts.rs`; the one blow of Breaking | Energy into planks, stone and sacks matches rule 5 within 5%. Sums done beforehand say which of 20 planks break. The other side of a wall stays whole. Damage and debris obey Breaking's own limits |
| **X6. Seen and heard** | 350 | X2, first part. That part also lets smoke start in open air, as `Blown` needs a thing today. No pen | `eng-audio`, `eng-bevy` | At 340 m the sound comes one second late, within a step. A jump in time gives the same picture. No burst, no change. Counted limits hold |

**About 11 pull requests.** **Pen:** builder 1 has it. X1 and X6 are own ground. The builder never writes the right answers.

## Limits and costs

| What | Limit |
|---|---|
| No burst | One empty list looked at, under 0.001 ms a step (g) |
| A step with a burst | 2 ms for our own part (g). Of that, rays 0.8 ms (m). Waking and flying things are Jolt's cost and come on top: X2 measures them. 200 crates awake are about 1.6 ms in every step until they rest (w) |
| Per step | 4 bursts, 200 things and 1,000 rays together. More bursts wait a step. Charges are always tested and never count among the 200, or a chain would break. People come before things. Then those that would move slowest are dropped and counted, never silently |
| How far | Where a 1 kg plank would get under 0.3 m/s, at most 200 m |
| Memory | Under 100 bytes per waiting burst (g) |

## What could go wrong
- **The chain doesn't end or explodes the step.** One round per step, four bursts a step, the rest wait in line.
- **Rubble shields what stands behind it.** Things under 20 kg never shield (g).
- **A thing touching the burst** gets a silly push. Nearer than scaled distance 0.5, the value at 0.5 counts. So right against a wall it is too weak.
- **Many things wake at once.** If X2 finds over 4 ms in all, take 100 things instead of 200. It becomes a fixed number, the same on every machine.

**Stop:** each step gets two honest tries, then it is parked with its numbers. If X2 fails, stop all. If X5 fails, bursts still push things, and games may let named pieces go by order.

## One system for one thing
- **Blow, pieces, splinters:** Breaking's. No second damage.
- **Heat:** Fire's one order. Fire's fact "caught" can set off a charge.
- **Area shown, wind speed:** Wind A1's. A long jet of steam is a wind, not a burst.
- **Sway, step, fall, hurt:** People and the game. We give push and pressure.

## Left out (the last 10 to 20%)
Echoes and stronger blasts inside closed rooms; flying shell pieces; craters; waves under water; a push on loose water; ropes, which feel a burst only through what they hold; the wind sucking back; a front that travels (it passes 40 m in about 0.1 s). Rooms matter most. Later the same rays can tell how closed a place is.

## Questions for `@saaf1`
1. **How lively?** If nothing is said: 1, real. X3 shows a clip at 1, 2 and 4.
2. **May people be pushed over by a blast before they can fall well** (People A3)? If nothing is said: they are shoved but stay on their feet.

Nothing here needs a change to `vendor/oxijolt`.

## Sources
- Curve in free air (Kinney and Graham), equation read in [this paper](https://arxiv.org/pdf/2408.04078), section 3.2.
- Curve on the ground (Kingery and Bulmash, simplified by Swisdak), table S7 in [this paper](https://arxiv.org/pdf/2511.16816). **Its text says base-10 logarithm, but the pieces only join up with the natural one.** The writer of the answers must check with [Swisdak's report](https://apps.dtic.mil/sti/pdfs/ADA526744.pdf). Of that I read only a search summary.
- How fast the air moves behind the front: equation 19 in [this paper](https://arxiv.org/pdf/2606.25751).
- **From memory, not read:** how long the pressure lasts (Kinney and Graham), half the peak times that as the push, and the 1.8 for the ground. The first two fell in the review. **Still to be found and read:** the published curve for the push on the ground. The paper with table S7 has pressure only.
- What pressure does to houses and people: [Overpressure](https://en.wikipedia.org/wiki/Overpressure), read.
