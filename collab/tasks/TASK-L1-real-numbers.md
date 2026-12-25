# TASK-L1: Real numbers

- **Status:** IN REVIEW
- **Owner:** Render lane
- **Reviewer:** a different agent
- **Milestone / gate:** Milestone 2, gates 3 and 4 need it. Trial work until the plan is accepted
- **Crates touched:** `eng-bevy`, `xtask/src/visual`, `scenarios/benchmark.scenario.ron`
- **Depends on:** TASK-R2

## Goal
One program to double-click on a Mac or PC. After about 90 seconds there is one text file to paste back: whole-frame times, the graphics card's time per part, the machine, and what the scene holds.

## Done when
- [x] The packaged program runs here, on CI's Mac and on CI's Windows, started by the file people double-click
- [x] The report has no user name, computer name, path or serial number
- [x] `cargo xtask check --all` passes
- [ ] `@saaf1`'s M1 report is pasted into this file. Until then real speed is **not measured**

## Result
Where it stands, 25 December 09:15 UTC: the packaged program ran on CI's Mac and Windows (run 51754750661), started by the file people double-click, and wrote clean reports. They showed that shader start-up was counted as frame time, and that slow machines timed too few pictures. Both are fixed since, and tried here only.
**Not proven:** the graphics card's time per part on a Mac. CI's virtual Mac has no timer, so a real M1 has to show it. If it has none either, the report says so and still has everything else.
CI's virtual M1 reads both BC and ASTC textures.
Next: the review. It contains #13 and #28, which merge first. Then `@saaf1` runs it on the M1. No more Mac trials without asking the coordinator.
