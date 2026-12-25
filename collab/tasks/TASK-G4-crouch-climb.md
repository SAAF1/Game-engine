# G4: Moving like a person

- **Status:** IN PROGRESS. The coordinator reports that the plan is accepted, so this merges after review
- **Owner:** Physics lane
- **Reviewer:** a different agent
- **Gate:** 5 of the plan for any game
- **Crates touched:** `eng-physics`, and one test in each of `eng-sim` and `eng-assets` for the new input fields
- **Depends on:** P4

## Where it stands
The code and tests in `eng-physics` are finished and pass, the slow ones too. `cargo xtask sim --soak` passes. Next: `cargo xtask check --all`, rebase on `main` once PR #17 has merged, then open the PR.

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
| All older tests | Pass with the same drift, jumps and crate numbers. The 60 stands at sea stay at 0.0 mm, though 3 of the walkers stop 1 cm elsewhere |

## Not done
- Scenario files can't describe ladders yet, and `eng-sim` has no event for them.
- Nobody ducks by themselves on a ladder. The game has to ask for a lower height.
- Someone who falls past the edge of a step can be up to 10 cm inside it for a few steps, at most 7. They are let out by 2 cm in each step, as before.
- Someone in the air against a wall that leans falls slowly. See the README of the crate.
