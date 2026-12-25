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
Where it stands, 25 December 13:40 UTC: every finding of the review of #31 is fixed: hidden and resized windows, unfinished runs, dead timers, honest names, every second or third picture, plain words after any failure, and numbered instructions.
**Not proven:** the graphics card's time per part on a Mac, and the exact words of the macOS and Windows warnings in README.txt. Nobody here has seen them.
How `@saaf1` could get it: a GitHub release with one Mac and one Windows file. The coordinator asks.
Next: the review. No Mac trials without asking the coordinator.
