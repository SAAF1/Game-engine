# Machines: build plan

- **Status:** **Steps M2 and M3 approved** by `@saaf1` on 2026-12-30, only as *a rope that winds in and out with limited strength*, last on the list. Crane, lift and drawbridge in M3 are plain test pieces, not assets. M1 and M4 to M6 (springs, gears, engines, proof yard) wait until a game needs them. Nothing is built.
- **Rests on:** [Joints](./JOINTS.md) 1 to 3, which are in `main`, and a throwaway trial with our built Jolt. It needs neither Breaking nor Wind.
- **Labels:** (m) measured in the trial, (w) worked out, (g) guess.

## The idea
A machine is **one number that moves**: how far it has been wound. Each part follows it with its own ratio. A rope gets shorter, a shaft turns, a rod pushes. The loads of all parts add up on that number, and one drive with limited strength works against them. Gears, winches, pulleys and counterweights are the same sum with other ratios. Levers are plain joints already.

## Rules
1. **A machine is text:** a name, its own mass, how far it goes, friction, a brake, a drive and its parts.
2. **Four kinds of part.** *Line*: a rope over points on things, it only pulls. *Rod*: the same, but it pushes too. *Turn*: a shaft on a hinge. *Spring*: strength that depends on how far it is wound.
3. **A tackle needs no ratio:** its line goes to and fro between the same points.
4. **The drive has a top speed, a most force and a most power.** A person, a mill and an engine differ only in these.
5. **One order:** `Run { at, machine, speed, effort, brake }`. A player, a script or a person's hands ([one door](./BREAKING-PLAN.md)) all send it.
6. **A ratchet** is a machine that may not go back past its last tooth.
7. **The pull is known exactly,** so a line can break by its strength. It becomes the `Break` fact of joints.
8. **Facts out:** how far, how fast, pull in each part, stalled or not. Sound and picture read these.

## How it is solved
Each step, before physics, we work out one speed at which the machine and all it carries can move together. Then we give each thing the pull that gets it there (`add_force`). No pull is read one step late.

**Never think a load heavier than it is when loose.** A hinge or a floor only makes a thing harder to move. Too light a guess is a little soft, too heavy a guess shakes. If several lines hold one thing, they share its mass.

## What the trial says

| Question | Answer (m) |
|---|---|
| The simple way: shorten Jolt's rope, read its pull a step later | **No good,** in three forms. A 500 and 400 kg counterweight pair sped up at 9.8 m/s² instead of 1.07 |
| Our sum, same pair, 1.5 s | 1.5996 m/s, right is 1.5995. Pulls right to 1 N |
| Drums from 200 kg down to 0.1 kg, straight and 2:1 tackle | 6,000 N lifts 500 kg, 4,000 N doesn't. The fall is right within 0.02 m in 3 s, the rope within 1.1 mm |
| Load jams under a beam | Drive stalls, pull 6,000 N of 6,000, no shaking |
| A load swings on 10 m for a minute | First version gained 20% width. Taking the rope's direction half a step ahead: loses 6%. Period 0.3% off |
| Drawbridge, 800 kg on a hinge | Held at 3,613 N, right is 3,613, no creep. While winding, the rope was up to 29 mm wrong. Guessed at four times its loose mass, the pull jumped by 20,000 N |
| Gears 3:1 to 20:1, one minute at 10 rad/s | At most 0.8 degrees out of mesh |
| 100 machines of two lines | Our sum 0.06 ms a step, with Jolt 0.23 ms (cloud) |

**Not tried:** machines on moving things, two lines on one thing, lines over moving points. These come first in step M2.

## Jolt's limits, and the way round

| Jolt, as `oxijolt` shows it | So |
|---|---|
| Pulley: its wheels are fixed points in the world, both ends must be loose | Useless on a lorry or a crane that turns. Not used |
| Gear: ratio 1 to 10, both ends loose, drift is only cured well for whole numbers | Not used |
| Slider: complete, with spring, motor and friction | Used in step M1 |
| Nothing turns faster than 47 rad/s | Our number has no such limit. A mill or propeller may be drawn faster than its body turns. A car wheel of 33 cm stops at 56 km/h (w) |
| A joint's `open` goes round from -π to π | We count whole turns and save them |
| Own vehicle | Can't be saved safely. Stays out |

## Is it general?

| Game | Only new text |
|---|---|
| Castle siege | Drawbridge, portcullis, crane, capstan, catapult with a spring or a counterweight |
| Modern town | Lift, tower crane, garage door, car up to 56 km/h, digger arm with rods |
| Hero on foot | Well, lever that opens a gate, moving platform, trap |
| Flying game | Undercarriage, cargo winch, flaps |

Changed code is needed for faster cars, slipping belts, and wind or water that turns a wheel by its blades.

## Steps

| Step | Lines (g) | Needs | Files | Done when |
|---|---|---|---|---|
| **M1. Slides and springs** | 450 | Joints 1 to 3 on `main`. **The pen for eng-physics and eng-sim** | `eng-physics`: `joints.rs`, `exact.rs`, `save.rs`; `eng-sim`: `joints.rs` | A cart of 200 kg on four springs sinks m·g ÷ 4k within 2% and bounces at the worked-out beat within 3%. A slide stops at its ends. Save at step 1, 7 and 100: same end to the bit |
| **M2. The sum, alone** | 400 | Joints 1. Own ground | New `eng-sim/src/machine.rs`, only through `PhysicsApi` | All rows of the trial again within 2%, by a new author. Then the three not tried. Work in = work out + friction, within 2% |
| **M3. In a scenario** | 450 | M2. **The pen for eng-sim** | New `sim/machines.rs`; hooks in `sim.rs`, `lib.rs`, `load.rs`, `save.rs` | A crane, a lift with counterweight and a drawbridge run from text. Order, save, replay: same end. If a thing goes, its lines go. Old scenes: same end, at most 0.1 ms slower |
| **M4. Shafts, gears, drives** | 350 | M3. No new pen file | `machine.rs`, `sim/machines.rs` | Force × ratio holds within 2% for 1:1, 3.7:1, 50:1. A 75 W man lifts 100 kg by 4.6 m in a minute (w). A motor stalls at its strength. Turns are right after 1,000 turns and a load |
| **M5. Rest** | 250 | M3. **The pen for eng-sim** | `sim/machines.rs` | Still and braked, each stretch of a line becomes an ordinary rope joint, and all falls asleep. Handing over moves nothing over 2 mm. 1,000 resting machines: under 0.02 ms |
| **M6. Proof yard** | 350, mostly text | M1, M4. No pen | `scenarios/`, tests, ropes in `eng-bevy` | Eight machines: drawbridge, capstan, crane, catapult, lift, mill gears, cart, car. Each has one number written beforehand by another agent. No Rust line for any of them |

For M6, known sums: a counterweight throws at most 2 × height × (its mass ÷ the shot's mass) far; a spring gives ½·k·x²; a car's top speed follows from wheel and turns.

**Pen:** builder 1. M2 is own ground and can start while others hold it. Each step is one pull request.

## Limits and costs

| What | Limit |
|---|---|
| No machine | Nothing (one empty list) |
| 100 working machines, up to 4 parts each | 0.2 ms for our sum, 1 ms with their things (g; 0.06 and 0.23 for two lines, m) |
| One machine | 8 parts, 8 points a line |
| Weights | Loads up to 10,000 t, physics' own limit |

## What could go wrong
- **Floor and wind aren't in our sum.** They are felt a step later. The jam above was fine. M2 also tries a gust.
- **Two machines on one thing** pull twice too hard. They must share its mass. If that fails: one thing, one machine.
- **A long line on a rocking carrier gains energy.** M2 swings one for ten minutes: the width may not grow by 1%.
- **A line goes through walls.** It is straight between its points. The loader warns.

**Stop:** two honest tries for each step, then park it with its numbers. If M2 fails on moving things, keep machines on fixed ground and say so. If M1 fails, M2 to M5 still stand.

## One system for one thing
- **Joints** hold. **Machines** move. One name list, one `Break`, one save.
- **Ropes and ties of [Wind](./WIND-AND-CLOTH.md) A6** may haul with a machine's line, not with a winch of their own.
- **Hands** belong to People. They send `Run` with what arms can give.
- **Ropes are drawn** by the same curve as in Joints 4.
- **Fast car wheels:** a later plan, with rays for wheels.

## Left out
Rope that lies round corners by itself; rope running out on the ground; belts and clutches that slip; teeth that touch; fluid pressure; engine curves; tyres.

## What needs the owner's yes, and how we do without
1. **Breaking a slide by strength** needs a few lines in `vendor/oxijolt/src/constraint/held.rs`. Without: strength sits on the line, rod or neighbouring joint. **We do without.**
2. **Over 47 rad/s** needs a changed limit in `vendor/oxijolt/src/limits.rs`. Without: see above. **We do without,** until a driving game comes.

## Sources
- Our code: `crates/eng-physics/src/joints.rs`, and `pulley.rs`, `slider.rs`, `coupling.rs` in `vendor/oxijolt/src/constraint/`.
- A worker keeps up about 75 W for eight hours: [Human power](https://en.wikipedia.org/wiki/Human_power), read. All other sums are school mechanics.
