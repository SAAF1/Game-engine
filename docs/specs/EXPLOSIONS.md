# Explosions: build plan

- **Status:** Proposed. Nothing is built.
- **Rests on:** [Breaking](./BREAKING.md) a and b, [People](./PEOPLE.md) A2, [Fire](./FIRE.md) A4, [Wind](./WIND-AND-CLOTH.md) A1, two published curves and a throwaway trial. Only X5, and heat in X4, must wait for other plans.
- **Labels:** (m) measured in the trial, (w) worked out, (g) guess.

## The idea
A blast is a place, an energy and a time. One sum gives the push on each square metre at each distance. Loose things then get a push, people a shove, breakable things a blow. The engine never hears what burst.

## Rules
1. **One order:** `Burst { at, place, energy, size }`, in joules and metres. The place may hang on an object. `size` is for a cloud of gas or a big boiler: distance counts from its edge.
2. **One curve.** Distance ÷ cube root of energy gives the peak pressure and the push. That is the published scaling law, and its numbers are text.
3. **Push = push per m² × the side the thing shows × the share that is seen.** Nothing goes faster than the air behind the front.
4. **Walls shield.** Five rays go to each thing. What is hidden still gets a fifth, because blasts bend round corners (g).
5. **Blow into a breakable piece:** (push × area)² ÷ (2 × its mass). That is the energy a loose piece would get. The blow is wide and blunt.
6. **A charge is data on an object:** energy, size, which pressure, blow or heat sets it off, and how long it waits. What is set off bursts in a later step, never in the same one.
7. **All is judged on the world before the burst.** Bursts go in order of birth.
8. **Facts out:** place, energy, size, time. Also what was set off, and by what. Sound, smoke, light and fire only read these.

## What the trial says
| Question | Answer |
|---|---|
| Do two published curves agree? | Yes, within 13% from scaled distance 0.5 to 40, once a burst on the ground counts as 1.8 times the energy (m) |
| Is the push believable? | A source says 172 kPa throws a standing man at about 3 m/s, without naming the energy. Our sum: 2.9 m/s for 100 MJ, 1.4 for 10 MJ (w) |
| How many rays for a shield? | One is wrong by 17% on average, five by 6%, nine by 3% (m) |
| What do rays cost? | 1,000 rays among 500 boxes: 0.8 ms (m, cloud) |

The same sum for 10 MJ (w):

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
| Flying game | A burst beside a wing or balloon | Wind A3 |

## What is there, what is missing
- **There:** `Runner::order`, `happen` and `answers` in `eng-sim/src/sim.rs`; `Frame` and `Event` in `lib.rs`; `add_impulse`, `cast_ray`, `body` in `eng-physics/src/lib.rs`; `Smoke` and `Blown`.
- **Missing:** a shove for people. Physics has no door for it, and in the air `walk()` in `character.rs` would overwrite it. It must be kept and fade.
- **Missing:** the area a thing shows (Wind A1 makes it; if this comes first, build it here, once) and which part a ray hit (Breaking b).
- **Beware:** `oxijolt` refuses a whole push above its limits (a change of spin over 94 rad/s) instead of trimming it, so trim first.

## Steps

| Step | Lines (g) | Needs | Files | Done when |
|---|---|---|---|---|
| **X1. The sum** | 200 | Nothing | New `eng-sim/src/blast.rs`; curve as text | 24 values, written by someone else from the published table, fit within 15%. Eight times the energy at twice the distance gives the same peak and twice the push, to 0.1% |
| **X2. Loose things and shields** | 450 | X1. **The pen for eng-sim** | New `sim/bursts.rs`; hooks in `sim.rs`, `lib.rs`, `load.rs`, `save.rs` | Ten things in an open yard leave at the hand-worked speed within 5%. Behind a wall: a fifth. For 100 things partly behind it, the share is right within 8 points on average, 30 at worst. A 1 g leaf stays under air speed. Saved one step before or after: same end to the bit. Old scenes: same end, at most 0.1 ms slower |
| **X3. People** | 250 | X2. **The pen for eng-physics** | `character.rs`, `lib.rs`, `save.rs` there | Standing, walking, in the air, on a ladder: each gets the speed worked out within 5%. He doesn't end up inside a wall. Shared with People A2: whoever comes first builds it, once |
| **X4. Charges** | 350 | X2. Heat only after Fire A4 | `bursts.rs`, `lib.rs`, `load.rs`, `save.rs` | 100 charges in a row go off in the 100 steps written down beforehand. A gap that is too wide stops the row. Behind a wall one stays whole. Two that set each other off burst once each. Save in the middle: same end |
| **X5. Blows** | 300 | X2, Breaking a and b | `bursts.rs`; the one blow of Breaking | Energy into planks, stone and sacks matches rule 5 within 5%. Sums done beforehand say which of 20 planks break. The other side of a wall stays whole. Damage and debris obey Breaking's own limits |
| **X6. Seen and heard** | 350 | X2. No pen | `eng-audio`, `eng-bevy` | At 340 m the sound comes one second late, within a step. A jump in time gives the same picture. No burst, no change. Counted limits hold |

**Pen:** builder 1 has it. X1 and X6 are own ground. Each step is one pull request. The builder never writes the right answers.

## Limits and costs

| What | Limit |
|---|---|
| No burst | One empty list looked at, under 0.001 ms a step (g) |
| A step with a burst | 2 ms for our own part (g). Of that, rays 0.8 ms (m). Waking and flying things are Jolt's cost and come on top: X2 measures them |
| Per step | 4 bursts, 200 things and 1,000 rays together. More bursts wait a step. The smallest pushes are dropped and counted, never silently |
| How far | Where a 1 kg plank would get under 0.3 m/s, at most 200 m |
| Memory | Under 100 bytes per waiting burst (g) |

## What could go wrong
- **The chain doesn't end or explodes the step.** One round per step, four bursts a step, the rest wait in line.
- **Rubble shields what stands behind it.** Things under 20 kg never shield (g).
- **A thing touching the burst** gets a silly push. Nearer than scaled distance 0.5, the value at 0.5 counts. So right against a wall it is too weak.
- **Many things wake at once.** If X2 finds over 4 ms in all, halve the number of things.

**Stop:** each step gets two honest tries, then it is parked with its numbers. If X2 fails, stop all. If X5 fails, bursts still push things, and games may let named pieces go by order.

## One system for one thing
- **Blow, pieces, splinters:** Breaking's. No second damage.
- **Heat:** Fire's one order. Fire's fact "caught" can set off a charge.
- **Area shown, wind speed:** Wind A1's. A long jet of steam is a wind, not a burst.
- **Sway, step, fall, hurt:** People and the game. We give push and pressure.

## Left out (the last 10 to 20%)
Echoes and stronger blasts inside closed rooms; flying shell pieces; craters; waves under water; the wind sucking back; a front that travels (it passes 40 m in about 0.1 s). Rooms matter most. Later the same rays can tell how closed a place is.

## Questions for `@saaf1`
1. **How lively?** If nothing is said: 1, real. X3 shows a clip at 1, 2 and 4.
2. **May people be pushed over by a blast before they can fall well** (People A3)? If nothing is said: they are shoved but stay on their feet.

Nothing here needs a change to `vendor/oxijolt`.

## Sources
- Curve in free air (Kinney and Graham), equation read in [this paper](https://arxiv.org/pdf/2408.04078), section 3.2.
- Curve on the ground (Kingery and Bulmash, simplified by Swisdak), table S7 in [this paper](https://arxiv.org/pdf/2511.16816). **Its text says base-10 logarithm, but the pieces only join up with the natural one.** The writer of the answers must check with [Swisdak's report](https://apps.dtic.mil/sti/pdfs/ADA526744.pdf). Of that I read only a search summary.
- How fast the air moves behind the front: equation 19 in [this paper](https://arxiv.org/pdf/2606.25751).
- **From memory, not read:** how long the pressure lasts (Kinney and Graham), half the peak times that as the push, and the 1.8 for the ground. All pushes above rest on this, so X1 checks it first.
- What pressure does to houses and people: [Overpressure](https://en.wikipedia.org/wiki/Overpressure), read.
