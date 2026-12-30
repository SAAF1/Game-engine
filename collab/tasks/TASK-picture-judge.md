# TASK: Picture judge

- **Status:** OPEN
- **Owner:** `@gemini`, branch `gemini/picture-judge`
- **Reviewer:** the coordinator
- **Milestone / gate:** 2, gate 2 (blind look)
- **Crates touched:** none that exist on `main`

## Goal
Nobody should judge their own pictures. Gemini looks at ours as a stranger would.

## How
1. The pictures are on branch `m1/evidence`: `ocean/`, `assets/l10` to `l11c`, `characters/c2`. Take the newest of each subject, and new ones as they arrive.
2. Beside each, use three real photos of the same subject and light. Name their pages; don't commit them. The plates in `assets/references/brig-lookdev` show the aim, but they aren't photos.
3. Give 1 to 5 for light, materials, water or skin, scale, and detail. Then name **the one worst fault**, where it is in the picture, and what a real photo has there instead.
4. A new agent for each round, which hasn't seen earlier scores.
5. Where two pictures are compared, show each pair twice with the sides swapped. A judge who picks the same side both times hasn't decided.

## Done when
- [ ] One file for each round, `collab/messages/<date>-gemini-pictures-<n>.md`, at most two pages, with the name and commit of every picture
- [ ] It ends with the five worst faults over all pictures, worst first
- [ ] No praise without a reason, and no guesses about code
