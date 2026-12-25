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
Where it stands, 25 December 08:30 UTC: the packaged program runs on Linux from another folder and names nobody. `check --all` passes. The second trial on CI's Mac and Windows is run 51754750661, from the throwaway branch `mac-shot/l1-benchmark` (delete it afterwards). In the first, my script broke on Windows and no Mac was free.
Next: read its two reports, fix what they show, open the PR. It contains #13, so that merges first.
