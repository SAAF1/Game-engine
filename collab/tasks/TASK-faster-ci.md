# TASK: the same checks in half the time

- **Status:** Done on `night/faster-ci`, waiting for review in [#141](https://github.com/SAAF1/Game-engine/pull/141)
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

## Notes
- **Done:** all three steps. A round took 27:42 with a first, uneven split and 19:46 once the parts were split by measured times. The rounds are in the PR.
- **How it works:** [`parts.rs`](../../xtask/src/check/parts.rs). A new water test counts as 60 seconds until its time is added to the table there. An old table only makes the parts less even, it can't lose a test.
- **The longest parts now** are Windows (19 to 20 minutes in these rounds, 26 to 28 on 2026-12-26) and `Simulation (fast)` (18). Linux takes 14 to 16.
- **Left:** one test, `water_beside_a_hull_is_exact_at_any_distance`, takes 10 minutes by itself, so more Linux machines wouldn't help. On Windows some physics tests took over ten times as long as on Linux: one program 248 s against 16 s on 2026-12-26. Nobody has looked into why.
