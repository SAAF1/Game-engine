# TASK-L1: Real numbers

- **Status:** CLAIMED
- **Owner:** Render lane
- **Reviewer:** a different agent
- **Milestone / gate:** Milestone 2, gates 3 and 4 need it. Trial work until the plan is accepted
- **Crates touched:** `eng-bevy`, `xtask/src/visual`, `scenarios/benchmark.scenario.ron`
- **Depends on:** TASK-R2

## Goal
One program to double-click on a Mac or PC. After about 90 seconds there is one text file to paste back: whole-frame times, the graphics card's time per part, the machine, and what the scene holds.

## Done when
- [ ] The packaged program runs here, on CI's Mac and on CI's Windows, started by the file people double-click
- [ ] The report has no user name, computer name, path or serial number
- [ ] `cargo xtask check --all` passes
- [ ] `@saaf1`'s M1 report is pasted into this file. Until then real speed is **not measured**

## Result
Where it stands: works on Linux, with sensible times for each part. A trial of the packaged program on CI's Mac and Windows runs from the throwaway branch `mac-shot/l1-benchmark` (delete it afterwards).
Next: read its reports, fix what they show, `cargo xtask check --all`, open the PR. Merges after #13, which it contains.
