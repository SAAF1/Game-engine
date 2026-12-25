# REQ: In dead calm, crates creep across a floating ship

- **Status:** IN REVIEW, on `m3/P6-calm-creep-and-blows`
- **From:** Physics lane, found while measuring crates on the corrected test ship
- **Engine revision:** branch `m1/P4-people-and-crates`, with `m1/a2-ships-2` at `4c1c1b8`
- **Crate:** `eng-physics`

## Problem
On the test ship in calm water, crates move about 17 to 24 mm a minute across the upper deck, and 7 to 14 mm the other way below. They all go together, too slowly to see. It also happens on a deck that `move_kinematic` turns slower than 0.24 mrad/s: up to 175 mm a minute, 24 m from the middle.

**Likely cause.** Jolt leaves out any rotation of less than 0.000001 radians in a step (`Body::AddRotationStep`). With four collision steps per `DT`, that is any turn slower than 0.24 mrad/s. The ship reported 0.239 mrad/s at the end of the minute, just under it. A minute of that would tilt her by 0.8 degrees, but she was only 0.05 degrees off level. So she seems to have a speed without moving, and friction carries the crates along with that speed. Not proven by changing Jolt.

In waves she turns much faster than that, so this shouldn't matter there. Not measured. No Milestone 1 gate is affected.

## Reproduction
Float the test ship in calm water for a minute, put crates on both decks, and compare their places in deck space a minute later.

## Ideas
- Take the turning speed of a hull as zero while it is below that limit.
- Fewer collision steps while nothing moves. One step per `DT` lowers the limit to 0.06 mrad/s.

## Done when
- [x] The reproduction is an automated test, and crates move less than 1 mm a minute
- [x] Gates 4 and 6 to 8 are as good as before

## Result
**The cause is proven.** In a calm the test ship said she turned about 4 mrad a minute, and in 3,600 steps she didn't turn at all. Just before each step she now gets the turn Jolt would leave out.

| Crates on a calm ship, in a minute | Before | After |
|---|---|---|
| The cooked test ship, nine crates on two decks | up to 7.5 mm | 0.00 mm |
| An unevenly loaded box hull, five crates (`nothing_creeps_on_a_calm_ship`) | 19.6 mm | 0.02 mm |
| A deck turned by `move_kinematic` at 0.001 to 0.2 mrad/s, 24 m from the middle | up to 175 mm | up to 0.04 mm |

Taking the slow turn as zero, one of the ideas above, would have left her tilted: small pushes would never have righted her.

Still there: just above the limit, things creep a little on a ship that keeps turning slowly. The review measured 11 to 13 mm a minute at 0.39 mrad/s. Probably Jolt's single-precision rotation; not proven.
