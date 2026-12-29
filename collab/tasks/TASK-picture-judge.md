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

## Done when
- [ ] One file for each round, `collab/messages/<date>-gemini-pictures-<n>.md`, at most two pages, with the name and commit of every picture
- [ ] It ends with the five worst faults over all pictures, worst first
- [ ] No praise without a reason, and no guesses about code

## Automated VLM judging reference (for low-noise overnight hill-climbing)
- **[`apogeeio/SuperReal`](https://github.com/apogeeio/SuperReal) (MIT code):** [`eval/logprob_judge.py`](https://github.com/apogeeio/SuperReal/blob/main/scenes/02_autonomous_5shot_real2sim/eval/logprob_judge.py) & [`WORKFLOW.md`](https://github.com/apogeeio/SuperReal/blob/main/scenes/02_autonomous_5shot_real2sim/WORKFLOW.md) — skip its offline Blender Cycles scenes, *do* borrow its 3 judging tricks if automating Gate 2:
  1. **Continuous `0–100` Log-Prob Softmax (`SD < 1.0`):** Compute `E[1..5]` from `top_logprobs` on digits `"1".."5"` instead of noisy bimodal integer scores.
  2. **AB/BA swapped paired judging (`±2` tie deadzone):** Run each render-vs-photo pair in both orders to cancel VLM position bias.
  3. **Dual-judge split + off-angle checks:** Use a diagnostic critique judge inside the agent loop (*what* to fix) and the low-variance log-prob judge + off-angle cameras as the strict pass/fail gate.
