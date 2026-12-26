# G4: Moving like a person

- **Status:** IN REVIEW
- **Owner:** Physics lane
- **Reviewer:** a different agent
- **Gate:** 5 of the plan for any game
- **Crates touched:** `eng-physics`, and one test in each of `eng-sim` and `eng-assets` for the new input fields
- **Depends on:** P4

## Where it stands
In review, with a PR into `main`. The first review found that people fell down ordinary stairs instead of walking; that is fixed, with a test in `tests/stairs.rs`.

`main` is merged with the landing fix of #41, which now also works for crouched people, under low ceilings and on floors that slide past. Next: the review, then the merge.

## Goal
People crouch, stand up only where there is room, climb ladders and steep stairs, slide on ground that is too steep, and step off moving floors without a jerk. All of it on a rolling deck.

## Result

| Test | Result |
|---|---|
| A 1.8 m man and a 1.5 m opening, 24 times, half on a deck rolling 15 degrees | Never gets in upright, goes through at 1.45 m, stays low while told to stand up, gets up outside |
| 6,000 random rooms with low ceilings, rolling up to 22 degrees | Got up 66,000 times, never into a ceiling. Who jumps in the same step may bump their head, under 1 cm |
| Ladders of 50 to 90 degrees in steps of 5, 180 climbs, half on a deck rolling 15 degrees | All up, off, on again and down |
| Holding still on a ladder for 30 s on that deck | 0.00 mm drift |
| 4,000 random climbs, a third with loose crates of up to 200 kg | Nobody launched or pushed through a floor. 1,214 got to the top |
| Slopes of 51 to 70 degrees | Slide at the expected acceleration, can't be walked up. 49 degrees still holds people |
| Between floors that differ by up to 6 m/s | Speed changes by at most 0.17 m/s in a step |
| Down 12 steps of 0.15/0.30, 0.18/0.28 and 0.20/0.30 m, 60 times each, level and rolling 15 degrees | Always on the ground, at most 3 cm into an edge (6 cm before). One jump lost, on the 0.20/0.30 stairs while rolling, as with the old rule |
| The same on stairs of 45 to 60 degrees (0.22/0.22 to 0.30/0.17 m), 60 times each at 0.7 to 2.5 m/s, and up 20 times each | Always on the ground. Before, off the ground for up to 57% of the way down 0.30/0.25 m, 69% while rolling. After a jump one landed on an edge and tumbled on |
| All older tests | Pass with the same drift, jumps and crate numbers. The 60 stands at sea stay at 0.0 mm, though 3 of the walkers stop 1 cm elsewhere |

## Not done
- Scenario files can't describe ladders yet, and `eng-sim` has no event for them.
- Nobody ducks by themselves on a ladder. The game has to ask for a lower height.
- Someone on a steep ladder's treads who lets go can still be up to 10 cm inside one for a few steps, at most 7.
- Two ladders end to end don't connect, and cargo of 2 t and more can push climbers through things. See the README of the crate.
- Someone in the air against a wall that leans falls slowly. See the README of the crate.
