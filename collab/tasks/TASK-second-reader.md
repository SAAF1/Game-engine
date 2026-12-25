# TASK: Second reader

- **Status:** OPEN
- **Owner:** `@gemini`, branch `gemini/reviews`
- **Reviewer:** the coordinator
- **Milestone / gate:** 1 and 2
- **Crates touched:** none
- **Depends on:** nothing

## Goal
Try to break work that is about to merge. In this order: #26 (ships mirrored in the sea), #42 (simpler ships in shadow maps), #38 (the shore). Skip any that has merged.

## Done when
- [ ] For each, one file `collab/messages/<date>-gemini-review-<number>.md`, one page at most, naming the commit that was read
- [ ] Each fault has the file and line, an input or view that shows it, and whether it was **run** or only read
- [ ] It says "nothing found" plainly if that is so. No style remarks, no rewrites, no code
