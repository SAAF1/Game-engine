# TASK: Second reader

- **Status:** OPEN
- **Owner:** `@gemini`, branch `gemini/reviews`
- **Reviewer:** the coordinator
- **Milestone / gate:** 1 and 2
- **Crates touched:** none
- **Depends on:** nothing

## Goal
Try to break work that has waited longest for a reader:
1. **#29, the sea made by a wind.** Check the wave mathematics line by line against the papers named in `crates/eng-ocean/README.md`: formulas, constants and units.
2. **Branch `m3/g6-sound`, the sound mixer.** Its reasons are in ADR-011 on that branch.

## Done when
- [ ] For each, one file `collab/messages/<date>-gemini-review-<name>.md`, one page at most, naming the commit that was read
- [ ] Each fault has the file and line, an input or view that shows it, and whether it was **run** or only read
- [ ] It says "nothing found" plainly if that is so. No style remarks, no rewrites, no code
