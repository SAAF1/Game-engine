# Machines: build plan

- **Status:** **Steps M2 and M3 approved** by `@saaf1` on 2026-12-30, only as *a rope that winds in and out with limited strength*. Crane, lift and drawbridge in M3 are plain test pieces, not assets. **M1, M4 and M6** (springs, gears, engines, proof yard) had a hard review on 2027-01-01, are mended, and were **approved by `@saaf1` the same day,** to come after [what was approved before](./NEXT-ROUND.md). **M5 is parked.** Nothing is built.
- **Rests on:** [Joints](./JOINTS.md) 1 to 3, which are in `main`, and a throwaway trial with our built Jolt. It needs neither Breaking nor Wind.
- **Labels:** (m) measured in the trial, (w) worked out, (g) guess.

## The idea
A machine is **one number that moves**: how far it has been wound. Each part follows it with its own ratio. A rope gets shorter, a shaft turns. The loads of all parts add up on that number, and one drive with limited strength works against them. Gears, winches, pulleys and counterweights are the same sum with other ratios. Levers are plain joints already.

## Rules
1. **A machine is text:** a name, its own mass, how far it goes, friction, a brake, a drive and its parts.
2. **Two kinds of part.** *Line*: a rope over points on things, it only pulls. *Turn*: a shaft on a hinge. What pushes, such as a rod, is a **slide** with a drive, and a spring is a slide with a spring: both are joints, from step M1. A slide has one or the other.
3. **A tackle needs no ratio:** its line goes to and fro between the same points.
4. **The drive has a top speed, a most force and a most power.** A person, a mill and an engine differ only in these.
5. **One order:** `Run { at, machine, speed, effort, brake }`. A player, a script or a person's hands ([one door](./BREAKING-PLAN.md)) all send it.
6. **A ratchet** is a machine that may not go back past its last tooth. Built in M4.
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
| Modern town | Lift, tower crane, garage door, car up to 56 km/h, digger arm (slides with a drive) |
| Hero on foot | Well, lever that opens a gate, moving platform, trap |
| Flying game | Undercarriage, cargo winch, flaps |

Changed code is needed for faster cars, slipping belts, and wind or water that turns a wheel by its blades.

## Steps

| Step | Lines (g) | Needs | Files | Done when |
|---|---|---|---|---|
| **M1. Slides and springs** (2 pull requests: physics, then scenarios with the cart) | 500 | Joints 1 to 3 on `main`. **The pen for eng-physics and eng-sim** | `eng-physics`: `lib.rs` (`JointKind`), `joints.rs`, `exact.rs`, `save.rs`; `eng-sim`: `joints.rs` | See [below](#what-m1-m4-and-m6-must-pass) |
| **M2. The sum, alone** | 400 | Joints 1. Own ground | New `eng-sim/src/machine.rs`, only through `PhysicsApi` | All rows of the trial again within 2%, by a new author. Then the three not tried. Work in = work out + friction, within 2% |
| **M3. In a scenario** | 450 | M2. **The pen for eng-sim** | New `sim/machines.rs`; hooks in `sim.rs`, `lib.rs`, `load.rs`, `save.rs` | A crane, a lift with counterweight and a drawbridge run from text. Order, save, replay: same end. If a thing goes, its lines go. Old scenes: same end, at most 0.1 ms slower |
| **M4. Shafts, gears, drives** (2: gears and their inertia; then power, ratchet and whole turns) | 450 | M3. **The pen for eng-sim** | `machine.rs`, `sim/machines.rs` | See below |
| **M5. Rest: parked** | 250 | A scene with over 200 machines | `sim/machines.rs` | 100 working machines cost 0.23 ms, so nobody needs it yet. As first written it can't work: a rope joint can't hold a shaft, and each joint costs about 0.0001 ms [as soon as anything is awake](./JOINTS.md). When its time comes: lines only, no give, stretches between fixed points left out, and a break is reported under the machine's name |
| **M6. Proof yard** (2: lines drawn; then the yard) | 400, mostly text | M1, M4. No pen | `eng-bevy/src/ropes.rs`; then `scenarios/` and tests | Eight machines: drawbridge, capstan, crane, catapult, lift, mill gears, cart, car. Each has one number written beforehand by another agent. Once lines are drawn, **no Rust line for any of them.** See below |

### What M1, M4 and M6 must pass
**M1, slides and springs**
- `Slide { axis, limits, spring: Option<(stiffness, damping)> }`. The spring is Jolt's place motor, **never the spring of its limits:** that one replaces the hard stop (a dropped load went to -0.278 m instead of -0.083, m).
- Places and speeds are metres and never go through `to_radians`, as `From<Turns>` in `eng-sim/src/joints.rs` does today. `open` is metres too. `fits` checks axis, turn and place along the slide.
- **Slides stay out of the list for `step_adding_up`,** and its answers are matched by id. Today one slide beside one joint with a strength would stop the whole world: it refuses that kind. A slide with a `strength` is refused aloud.
- *Right:* a body of 200 kg without wheels on four springs of 9,810 N/m each, no damping: sinks 50 mm within 2%, beat 0.449 s within 3% (w). A slide stops at its ends. A strong rope and a slide work in one world. A blow on a sleeping row with a slide in the middle breaks no joint that holds 1.5 times its load; if that can't be had, it goes on the list for `@saaf1`. Save at step 1, 7 and 100: same end to the bit.
- Said aloud: grip doesn't act on a slide with a spring.

**M4, shafts, gears and drives**
- **Power is solved with the speed at the end of the step, never the last one.** 75 W lifts 100 kg by 4.59 m and 400 kg by 1.15 m in a minute (w), within 2%, and the speed doesn't swing. With the last speed, 400 kg rose 1.67 m in a sum beside it, while 100 kg came out right.
- Force times ratio holds within 2% for 1:1, 3.7:1 and 50:1. **Inertia too:** 100 N m on a shaft of 2 kg m² speeds up at 25 rad/s² (w), within 2%, when it drives 2, 27.4 or 5,000 kg m² through those ratios. On a loose frame the total spin stays 0.
- A light shaft of 1 kg m² on a wheel of 1,000 stays within 1 degree of mesh for a minute, or the loader refuses it. A body that would turn faster than 47 rad/s is refused.
- A motor stalls at its strength. Turns are right after 1,000 turns and a load, with a save in the middle. The ratchet holds at its tooth.

**M6, the yard.** No test that a dead machine passes too:
- Catapult: the energy of shot, arm and weight balances within 5% at release, and the range fits release speed and height within 5%. A spring gives at least 85% of ½·k·x² in a throw of 0.1 s or longer (m: 90%).
- Car: one machine for each driven wheel, or it can't take a bend. Its top speed comes from the drive and lies below 56 km/h.

**Pen:** builder 1. M2 is own ground and can start while others hold it. So are the sums of M4, in `machine.rs` alone, after M2. The numbers for M6 can be written at any time. **Together 6 pull requests for M1, M4 and M6.**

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

**Stop:** two honest tries for each step, then park it with its numbers. If M2 fails on moving things, keep machines on fixed ground and say so. If M1 fails, M2 to M4 still stand.

## One system for one thing
- **Joints** hold. **Machines** move. One name list, one `Break`, one save.
- **Ropes and ties of [Wind](./WIND-AND-CLOTH.md) A6** may haul with a machine's line, not with a winch of their own.
- **Hands** belong to People. They send `Run` with what arms can give.
- **Ropes are drawn** by the same curve as in Joints 4.
- **Fast car wheels:** a later plan, with rays for wheels.

## Left out
Rope that lies round corners by itself; rope running out on the ground; belts and clutches that slip; teeth that touch; fluid pressure; engine curves; tyres.

## What needs the owner's yes, and how we do without
1. **Breaking a slide by strength** needs a few lines in `vendor/oxijolt/src/constraint/held.rs`. Without: strength sits on the line or the neighbouring joint. **We do without.**
2. **Over 47 rad/s** needs a changed limit in `vendor/oxijolt/src/limits.rs`. Without: see above. **We do without,** until a driving game comes.

## Sources
- Our code: `crates/eng-physics/src/joints.rs`, and `pulley.rs`, `slider.rs`, `coupling.rs` in `vendor/oxijolt/src/constraint/`.
- A worker keeps up about 75 W for eight hours: [Human power](https://en.wikipedia.org/wiki/Human_power), read. All other sums are school mechanics.
