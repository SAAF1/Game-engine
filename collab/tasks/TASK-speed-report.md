# TASK: Speed report

- **Status:** OPEN
- **Owner:** `@gemini`, branch `gemini/speed-report`, new folder `tools/speed-report/`
- **Reviewer:** the Render lane
- **Milestone / gate:** 2, L1 real numbers
- **Crates touched:** none that exist on `main`

## Goal
The owner pastes one text from the speed test. A command turns it into a short answer: what is slow, what that costs, and what changed since the last run.

## How
- The format is what `crates/eng-bevy/src/bench.rs` writes on `m2/l1-benchmark`. Read it there and change nothing. It gets more lines soon, so check the newest version before finishing. A small Rust program with its own workspace, `serde` and `serde_json` at most.
- `speed-report run.txt` prints a table: whole frame at each size, middle and slowest 1%, share of a 16.7 ms frame, and what each part costs, taken from the runs with that part switched off.
- `speed-report old.txt new.txt` prints what got faster or slower. A difference smaller than the spread between repeats is called "no difference".

## Done when
- [ ] It reads a text made by the real benchmark on a cloud machine. Its speeds mean nothing, but its format is right
- [ ] Text with cut-off lines, chat quote marks, changed spaces or missing parts still gives whatever can be read, and names what is missing
- [ ] It says when a run was held back by the screen's refresh rate or by heat (later repeats slower than earlier ones)
- [ ] The report fits on one page and starts with the most expensive parts, at most three, or as many as the text has
