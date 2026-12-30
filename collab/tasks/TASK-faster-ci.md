# TASK: the same checks in half the time

- **Status:** First split merged with [#141](https://github.com/SAAF1/Game-engine/pull/141). Evened out again on 2026-12-30, waiting for review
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
- **How it works:** [`parts.rs`](../../xtask/src/check/parts.rs). A drawn test that is new counts as an average one until its time is added to the table there. Any other new test runs on the first machine. An old table only makes the parts less even, it can't lose a test.
- **The longest parts now** are Windows (19 to 20 minutes in these rounds, 26 to 28 on 2026-12-26) and `Simulation (fast)` (18). Linux takes 14 to 16.
- **Left:** one test, `water_beside_a_hull_is_exact_at_any_distance`, takes 10 minutes by itself, so more Linux machines wouldn't help. On Windows some physics tests took over ten times as long as on Linux: one program 248 s against 16 s on 2026-12-26. Nobody has looked into why.

## Second round, 2026-12-30
- **Why:** After many new drawn tests a round took 54 to 84 minutes. The first Linux machine had 46 to 76 of them: tests outside the old table, then pictures, then the separate project. Windows took 35 to 67.
- **Now:** five Linux parts, two Windows parts, and `pictures` as a job of its own that starts at once. The native shader compiler waits only for that one. 12 jobs for each pull request.
- **Machines differ:** the same tests took 1151 s on one GitHub machine and 2143 s on another, so rounds vary even with an even split.
- **After a change of `Cargo.lock`** the first round builds Bevy again. On Windows that took 39 minutes instead of 12, and no split helps.
- **Two systems, two tables:** Windows skips the drawn tests, and spends its time on physics (`wind_sea`: 373 s against 139 s on Linux).
