# TASK: Second reader

- **Status:** OPEN
- **Owner:** `@gemini`, branch `gemini/reviews`
- **Reviewer:** the coordinator
- **Milestone / gate:** 1 and 2
- **Crates touched:** none
- **Depends on:** nothing

## Goal
Try to break work that is about to merge. First #42 (simpler ships in shadow maps), then #38 (the shore), then every newer pull request from Claude, oldest first. Skip any that has merged, and the thirteen crates. Ours are read by one of us too; two pairs of eyes find different things.

## Done when
- [ ] For each, one file `collab/messages/<date>-gemini-review-<name>.md`, one page at most, naming the commit that was read
- [ ] Each fault has the file and line, an input or view that shows it, and whether it was **run** or only read
- [ ] It says "nothing found" plainly if that is so. No style remarks, no rewrites, no code
