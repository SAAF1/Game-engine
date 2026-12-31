# TASK: the same checks in half the time

- **Status:** Third round in review: only the checks a change can affect. First split merged with [#141](https://github.com/SAAF1/Game-engine/pull/141). Evened out again with [#166](https://github.com/SAAF1/Game-engine/pull/166). `Simulation (fast)` split with [#168](https://github.com/SAAF1/Game-engine/pull/168)
- **Lane:** Coordinator
- **May change:** `.github/workflows/ci.yml`, `xtask/`, `tools/checks/`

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
- **Done:** all three steps. A round took, on 2026-12-27, 27:42 with a first, uneven split and 19:46 once the parts were split by measured times. The rounds are in the PR.
- **How it works:** [`parts.rs`](../../xtask/src/check/parts.rs). A drawn test that is new counts as an average one until its time is added to the table there. Any other new test runs on the first machine. An old table only makes the parts less even, it can't lose a test.
- **Left:** On Windows some physics tests take several times as long as on Linux. Nobody has looked into why.

## Second round, 2026-12-30
- **Why:** after many new drawn tests a round took 54 to 84 minutes. The first Linux machine had 46 to 76 of them: tests outside the old table, then pictures, then the separate project. Windows took 35 to 67.
- **Now:** five Linux parts, two Windows parts, and `pictures` as a job of its own that starts at once. The native shader compiler waits only for that one. 12 jobs for each pull request.
- **Machines differ:** the same tests took 1151 s on one GitHub machine and 2143 s on another, so rounds vary even with an even split.
- **After a change of `Cargo.lock`** the first round builds Bevy again. On Windows that took 39 minutes instead of 12, and no split helps.
- **Two systems, two tables:** Windows skips the drawn tests, and spends its time on physics (`wind_sea`: 373 s against 139 s on Linux).
- **Times, first round:** Linux parts 22 to 27 minutes, Windows 25 and 29, `Every scenario ends as on main` 28, `Simulation (fast)` 23. `pictures` took 40 with an empty cache, and the native shader compiler 8 after it. Later rounds are in [#166](https://github.com/SAAF1/Game-engine/pull/166).
- **With full caches** a round took 34 minutes.
- **`Simulation (fast)`** came to its limit of 30 minutes, so the long tests of `eng-physics` and `naval` and the tests of the cooker are a job of their own: 13 jobs for each pull request. They took 13 and 18 minutes.
- **If `pictures` takes 40 minutes instead of 19**, look for "No cache found" in its log. It builds Bevy itself until a round on `main` has filled its cache.

## Later, perhaps: build once and share it
Asked for by `@saaf1` on 2026-12-30, at the top of the list. Moved down on 2026-12-31, after they asked for a second look.

- **Why it moved:** all machines build at the same time and are done after 11 to 13 minutes. With one build the others would wait just as long and then fetch it. The round of 2026-12-31 took 37 minutes, 24 of them tests on its slowest machine, and 84% of the time in those tests went into pictures of the sea. So a round gets shorter by running fewer of those where they can't fail, not by sharing.
- **It is worth another look** if jobs stand in line for machines.

- **Why:** each of the five Linux machines builds the same tests for 8 to 11 minutes before it runs any, and the two Windows machines 13 to 16.
- **Try:** one machine builds the test programs and hands them on, the others only run them. `cargo test --no-run` names the programs. Three of `eng-bevy` alone are 1 GB unpacked, so measure packing, sending and unpacking first.
- **It counts only if** a round gets shorter from start to end, not just cheaper: the others wait while the first one builds. Then fewer, better filled machines may be enough.
- **Also look at:** Bevy linked once for each test program, and `debug` information that nobody reads in a check.
- **Must stay:** every test runs, and "No test was left out" proves it. Two tries, then leave it.

## Third round, 2026-12-30: only what a change can affect
- **Why:** one round took 273 minutes of machines, whatever had changed. A pull request with only text got all of it.
- **Now:** [`tools/checks`](../../tools/checks/README.md) picks the checks. `@saaf1` said yes to its table. `main` still runs the rest after merging, often for several merges at once.
- **Tried on the last 60 merges:** 5 need only the text checks, 5 nothing with Bevy, 12 only quick water, 16 all water, and 22 everything. 15 of the 22 changed `Cargo.lock`.
- **Tried on all 53 failed jobs so far:** in 52 the failing check would have run. The other was the old fault with crates falling through the ground, met by chance in a pull request about pictures.
- **Also:** the tests without Bevy no longer run twice on Linux, except on `main`. The ship and shore for `Every scenario ends as on main` are kept between rounds.
- **Windows** runs after merging, unless `vendor`, the toolchain or the checks themselves change. `@saaf1` said yes to this too.

- **After merging too,** since the evening of 2026-12-30: `main` checks what changed since its last green round, and once a day everything. `@saaf1` said yes. Before, the files of [#174](https://github.com/SAAF1/Game-engine/pull/174) were checked twice, exactly the same, and [#173](https://github.com/SAAF1/Game-engine/pull/173), one file of tests, started all 15 jobs.

**What `main` found that a pull request had skipped** (look again on 2027-01-13):

| Date | Pull request | What was missed | What changed in the rules |
|---|---|---|---|
