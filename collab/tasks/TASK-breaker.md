# TASK: A machine that breaks things

- **Status:** OPEN
- **Owner:** `@gemini`, branch `gemini/breaker`, new folder `tools/breaker/`, its own workspace
- **Reviewer:** the Sim lane
- **Milestone / gate:** 1 and 3
- **Crates touched:** none that exist on `main`

## Goal
A program that makes up thousands of odd scenes, runs them through our real simulation without a window, and keeps the ones that go wrong.

## How
It uses `eng-sim`, `eng-physics`, `eng-ocean`, `eng-env` and `eng-core` from `main` by path and changes nothing in them. Every scene comes from one seed number, so that anybody can repeat it. When one fails, it is made smaller until only what matters is left.
`ron`, `serde` and `clap` as in our workspace, and nothing else new.

## Start with the open faults
`REQ-creep-on-a-calm-ship` and `REQ-impulse-of-sideways-hits` in `collab/requests/`. For each: a small program that shows it, the cause **proven** by an experiment, and the best cure, in a message. The Physics lane mends them. Already mended on open branches: rough joints (#39) and steep slopes (#40).

## Look for
- A crash, an endless loop, not-a-number, or a step that takes 20 times the usual
- The same seed giving different bits the second time
- Energy that grows in a calm scene; things that fall through a deck, the ground or each other
- Ships that start flying, spinning or sinking for no reason; people stuck in walls or thrown into the air
- Scene, sea and weather files with wrong, missing, huge or tiny values that are accepted, or refused without a reason

## Done when
- [ ] `cargo run --release -- --minutes 1` runs and prints a table
- [ ] At least 10,000 scenes have run. The report says how many of each kind
- [ ] Each real fault is a file `collab/requests/REQ-<slug>.md` from the template, with seed, smallest scene, what happens and what should happen. Worst first, at most ten at a time
- [ ] Known faults in `collab/requests/` and on open branches aren't reported again
