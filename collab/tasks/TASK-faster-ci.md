# TASK: the same checks in half the time

- **Status:** Proposed. First job when work resumes.
- **Lane:** Coordinator
- **May change:** `.github/workflows/ci.yml`, `xtask/`

## Goal
A full check of a pull request takes about 28 minutes instead of 50 to 64 (median about 55). **No test, limit or operating system is dropped.** Anything that would do so needs its own PR and a yes from `@saaf1`.

## Where the time goes
Measured on six full rounds of 2026-12-26:

| Part | Minutes |
|---|---|
| `Simulation (fast)`. Everything else waits for it | 13 to 14 |
| `Everything (ubuntu-24.04)` | 34 to 46 |
| of which one test program, mostly `water::tests` drawn without a graphics card | 24 to 32 |
| `Everything (windows-2025)`, at the same time | 27 to 28 |

## Steps
1. Start `Everything` together with `Simulation (fast)`. Merging still needs both.
2. Split that one test program over three Linux machines. Each still has to build it, about 3 minutes with the cache.
3. Then measure Windows. It is the longest part from here on.

## Checks
- The number of tests run, added up over the machines, is the same as before. A check compares it with `--list`, so a new test can't fall between two parts.
- Three full rounds in a row, with times, in the PR.

## Watch out for
- More machines per pull request can mean waiting for a free one when many are open. If jobs start to queue, go back to two parts.
- The parts should share one build cache. Separate ones could push each other out.
