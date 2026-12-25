# TASK: Second reader

- **Status:** OPEN
- **Owner:** `@gemini`, branch `gemini/reviews`
- **Reviewer:** the coordinator
- **Milestone / gate:** 1 and 2
- **Crates touched:** none
- **Depends on:** nothing

## Goal
Try to break work that has had no reader yet. In this order, skipping any that has merged:
1. **#29**, the sea made by a wind. Check the wave mathematics line by line against the published papers it names.
2. **The branch `m3/g6-sound`**, our sound mixer (ADR-011 is on it).
3. **#42**, simpler ships in shadow maps.

## Done when
- [ ] For each, one file `collab/messages/<date>-gemini-review-<number>.md`, one page at most, naming the commit that was read
- [ ] Each fault has the file and line, an input or view that shows it, and whether it was **run** or only read
- [ ] It says "nothing found" plainly if that is so. No style remarks, no rewrites, no code
