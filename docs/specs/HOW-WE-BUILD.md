# How we build the next long round

- **Status:** Follows [`NEXT-ROUND.md`](./NEXT-ROUND.md), which says *what* gets built. This says *how*, so several agents build at once and nobody waits.
- **Aim:** as much finished, merged work as possible in one long round. Fast, but no check is loosened.

## What slows us down
Measured on the last steps:

| Work | Time |
|---|---|
| Joints, parts 1 and 2 and the code of part 3 | 75 minutes |
| Things come and go, four parts, 11,000 lines | about 8 hours, reviews included |
| Checks of one pull request on GitHub | 54 to 84 minutes, 34 since they are spread over more machines |
| Merging "things come and go" after it was finished | 4½ hours: four rounds of checks and fixes |

**Writing the code isn't the slow part. Waiting for checks and starting them again is.** So nobody waits, and nothing starts them again without need.

### The whole loop, measured on 2026-12-31
From the 100 rounds of checks since 27 December and the lead's own log of three days.

| Step | What it costs | What we do |
|---|---|---|
| One changed line in `eng-bevy`, until `eng-shot` runs | 144 s, because all 60,000 lines are built again | **Build with `CARGO_INCREMENTAL=1`:** 27 to 53 s, tried with a small new function. It takes about 1.5 GB and one slower first build. Not for measuring speed, because the program can come out slower |
| First build on a new machine | 11 minutes for `eng-shot` alone | Builders keep their machines |
| Rounds thrown away | 35 of the 100, after 10.7 hours of running in all. Nearly always a newer push replaced them | **Push as often as you like before the pull request is open:** that starts no checks and keeps the work safe. Once it is open, one push for all fixes. Before opening it: format, lint and the tests of what you touched |
| Rounds that failed on `main` | 3 of the 10 that ran to the end, each time only because GitHub's Mac never came | Start the failed job again. It is no fault of the code |
| Watching something that runs | 13 hours of the lead's 76, in 305 separate looks | Run it in the background and do the next thing. Never `sleep` in front of it |
| Very big pull requests | #157 and #162 were open 5½ and 4½ hours. Parts of joints and breaking took about 2 | Small parts, as below |
| Building the same thing on each machine | 8 to 16 minutes on each of seven | Leave it. [Sharing one build](../../collab/tasks/TASK-faster-ci.md#later-perhaps-build-once-and-share-it) saves machines, not time |

**Looked at again on 2026-12-31 and left alone:**
- **Splitting `eng-bevy` into smaller crates.** Water, light, surfaces and scenes use each other in circles, so it would mean rebuilding how they fit together. The setting above already gives most of the gain.
- **Deleting the old deck water for speed.** Only about 1,500 lines are truly replaced, not 7,000. The new water uses parts of the rest, and the old still draws where the new has nothing recorded. It is tidying, for a quiet day.
- **A new thread for the lead at the start of a round.** The scheduled messages, the Mac's list of jobs and the approvals all belong to the old one. Instead the lead builds nothing itself: builders and reviewers work in fresh threads and send back short reports.

## Who does what
Three builders, each a thread with its own machine and its own files, and one lead.

| | Works on | Owns | Asks before touching |
|---|---|---|---|
| **Builder 1** | Joints, Breaking, battle speed 2 and 3, wind A7 and A8, the winding rope | `eng-sim`, `eng-physics`, `vendor/oxijolt` | – |
| **Builder 2** | Models, Coats, From a finished model | `tools/cooker`, model files, the loader and picture of models, `crates/eng-bevy/src/surface` | `eng-sim`, `eng-physics` |
| **Builder 3** | Battle speed 1, Sound and controls, Rules, Wind A1 to A6, People | `eng-audio`, `eng-input`, the new crate for cloth, `eng-env`, `crates/eng-bevy/src/character`, `xtask` for new commands | `eng-sim`, `eng-physics` |
| **Lead** | Reviews, merges, order, tables in the docs, the list for `@saaf1` | `docs/specs/README.md`, `NEXT-ROUND.md`, CI | – |

- **One pen for the core.** Only one builder at a time may change `sim.rs`, `lib.rs` and `save.rs` in `eng-sim`. Builder 1 has the pen. Builder 3 builds in its own crate first. Then the lead passes the pen between two of builder 1's parts, for one small pull request that hooks the new thing up.
- **Take the pen late, give it back early.** More than half of the work left needs the pen (counted roughly, 2027-01-01). If it were held from start to end of each step, two builders would stand in line. So write and test in files of your own first. Take the pen only to merge the newest `main`, hook it up, test and get it merged: at most half of the step. `eng-sim` and `eng-physics` have a pen each, and two builders may hold them at the same time.
- **Agree on the seam first.** Before two builders depend on each other, the one who gives writes the types and an example file and merges that alone. The other builds against it. Builder 2 does this for the model file before Breaking part b.
- **A fourth builder only if** all three are busy, and the work touches none of their files.

## How one part goes through
1. A second agent writes the expected answers and tests first, while the builder finishes the part before.
2. The builder builds, and runs only the tests of the crates it touched, plus lint. Slow ones run side by side.
3. It opens the pull request when the part is finished. GitHub's checks and a fresh reviewer start **at the same time.**
4. The builder goes on **at once** with the next part, on a branch that stands on this one. At most two are open per builder.
5. All fixes go in **one** push, after the review is in.
6. Green and reviewed: the lead merges. Parts that stand on each other are merged with a merge commit, not squashed, so the next one has no false conflicts.
7. If `main` turns red, that comes before everything else.

## Checks
- **What a change can affect decides what runs, before and after merging,** and once a day `main` checks everything ([approved](../../tools/checks/README.md)). The lead looks at that one every day. A pull request can ask for everything with a line that says `Check everything`.
- **GitHub runs about 20 of our jobs at once,** and one full round of a pull request is 13. With four rounds open on 2026-12-30, jobs already stood in line. So small parts that stand on each other share one pull request, and the lead lets the round run first that others wait for.
- **Same scenes, same ends:** `cargo xtask same` for every change of the simulation, 30 seconds a scene on GitHub, the whole length once before the last part of a plan.
- **No new test tools** unless a plan names one. A test that takes over a minute needs a reason.
- **Documents go together** in one pull request at the end of a stretch. They only start the quick text checks.
- **Every helper works and cleans up only in a folder of its own.** One that tidied a shared folder deleted others' files.
- Pictures: one sheet, looked at once by an agent that didn't build it.

## Keeping it moving
- Three builders with their reviewers and one lead is what one round can carry. Five is too many.
- The lead looks every hour or two: is everybody moving, is something waiting? When there is too much at once, builder 3 pauses first and builder 1 last.
- Each builder pushes at least every hour and keeps a short note of what is done and left. If a thread is lost, a new one goes on from there.

## If work runs out
In this order: the next row of any column in `NEXT-ROUND.md`; approved spare plans; finished pull requests that only need merging (#29, #127, #124, #131, #136) and those that need small fixes (#130, #133, #134, #138); known faults in [`LATER.md`](../LATER.md) that have a right answer. **Never** polishing of water, smoke or light, and nothing that isn't approved.

## What waits for the Mac
Nothing above needs it. These do, and go in **one** test of about 20 minutes: real speed of joints, breaking and the battle before and after; the stairs without flicker; the deck in daylight. Work whose only judge is the Mac's graphics card, such as drawing faster, isn't started without it.

## Machines
A new machine needs about a quarter of an hour before it can test: tools, then the first build. Builders keep their threads, so that is paid three times in all, and they read their plan meanwhile. A shared set-up script isn't worth the risk: if it fails, no thread starts at all.
