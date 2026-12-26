# TASK: Things that break where they are hit

- **Status:** PROPOSED. Nothing is built. The [outline](../../docs/specs/OUTLINE-M4-M6.md) has breaking things in Milestone 5, after Milestone 3, and [Milestone 3's spec](../../docs/specs/SPEC-M3-any-game.md) doesn't mention them. Starting now changes the plan, so it needs a yes first
- **Owner:** Physics lane, if it starts
- **Milestone / gate:** 5, "Breaking things and crew"
- **Crates touched:** `eng-destruction` (new), `eng-physics`, `eng-sim`

## Goal
A fence, a house wall and a hull break with the same code: where they are hit, as far as the hit is hard enough, and the pieces go on as real things.

## What exists already
- **Hits:** `World::contacts` gives place, direction and blow of every new hit, tested for tumbling, falling and swept balls ([P9](./TASK-P9-second-corners.md)).
- **Pieces:** a body can be made of many parts, taken away and added at any step, and saved with everything.
- **Balls** at 400 m/s hit within a few centimetres of where they should.

## What is missing
- Nothing knows how strong a thing is.
- A contact doesn't say **which part** of a body it touches. Physics knows it and doesn't pass it on.
- Bodies can't be **joined**. A mast that stays up until it breaks can be one body with its ship, but a hinge or a rope can't be made.
- **Lasting weight** isn't reported, only blows. So a roof can't give way under a load yet.
- A ball stops at a thin plank. Real ones go through and keep some speed.

## Ready to build now, in this order
| | Job | Done when |
|---|---|---|
| 1 | **The part that was hit,** in `Contact` | Right in a compound of 100 parts, also from the inside, and saved |
| 2 | **Format:** parts, bonds between them with the area they share, and materials with a strength, as checked text | Written and read back it is the same. Mistakes name their line |
| 3 | **What breaks:** a pure function from a blow to the bonds that fail and the pieces that are left. No physics in it | Same bits every run. A blow too weak for one bond changes nothing. A harder one never breaks less |
| 4 | **Pieces in the world:** `eng-sim` swaps the broken body for its pieces | Mass exact, momentum within 1%, nothing starts inside anything, replay and save hold in the middle of it |
| 5 | **A ball goes through** what it breaks, with the speed that is left | Speed left is within 10% of the energy it should have |

Each is about one job, apart from 4, which is two.

## Not yet
- **The hull:** the cooked ships are not made of separate planks and frames. Tests use a wall of boxes and a mast.
- **Joints and lasting loads:** each needs its own small design first. Lashed crates and ropes want joints too.
- **Splinters, dust and sound:** pictures and sound follow the events of job 4.
- **Flooding** through holes.

## To decide first
1. Start now, or finish Milestone 3 first, as the plan says?
2. `eng-material` on `gemini/m5-eng-material` has formulas for strength and impact. It hasn't been reviewed. Use it in job 2, or only the few numbers we need?
