# How we build the next long round

- **Status:** Follows [`NEXT-ROUND.md`](./NEXT-ROUND.md), which says *what* gets built. This says *how*, so several agents build at once and nobody waits.
- **Aim:** as much finished, merged work as possible while the usage limit allows the most. Fast, but no check is loosened.

## What slows us down
Measured on the last steps:

| Work | Time |
|---|---|
| Joints, parts 1 and 2 and the code of part 3 | 75 minutes |
| Things come and go, four parts, 11,000 lines | about 8 hours, reviews included |
| Checks of one pull request on GitHub | 54 to 84 minutes, 34 since they are spread over more machines |
| Merging "things come and go" after it was finished | 4½ hours: four rounds of checks and fixes |

**Writing the code isn't the slow part. Waiting for checks and starting them again is.** So nobody waits, and nothing starts them again without need.

## Who does what
Three builders, each a thread with its own machine and its own files, and one lead.

| | Works on | Owns | Asks before touching |
|---|---|---|---|
| **Builder 1** | Joints, Breaking, battle speed 2 and 3, wind A7 and A8, the winding rope | `eng-sim`, `eng-physics`, `vendor/oxijolt` | – |
| **Builder 2** | Models, Coats, From a finished model | `tools/cooker`, model files, the loader and picture of models, `crates/eng-bevy/src/surface` | `eng-sim`, `eng-physics` |
| **Builder 3** | Battle speed 1, Sound and controls, Rules, Wind A1 to A6, People | `eng-audio`, `eng-input`, the new crate for cloth, `eng-env`, `crates/eng-bevy/src/character`, `xtask` for new commands | `eng-sim`, `eng-physics` |
| **Lead** | Reviews, merges, order, tables in the docs, the list for `@saaf1` | `docs/specs/README.md`, `NEXT-ROUND.md`, CI | – |

- **One pen for the core.** Only one builder at a time may change `sim.rs`, `lib.rs` and `save.rs` in `eng-sim`. Builder 1 has the pen. Builder 3 builds in its own crate first. Then the lead passes the pen between two of builder 1's parts, for one small pull request that hooks the new thing up.
- **Agree on the seam first.** Before two builders depend on each other, the one who gives writes the types and an example file and merges that alone. The other builds against it. Builder 2 does this for the model file before Breaking part b.
- **A fourth builder only if** all three are busy, the usage has room, and the work touches none of their files.

## How one part goes through
1. A second agent writes the expected answers and tests first, while the builder finishes the part before.
2. The builder builds, and runs only the tests of the crates it touched, plus lint. Slow ones run side by side.
3. It pushes once and opens the pull request. GitHub's checks and a fresh reviewer start **at the same time.**
4. The builder goes on **at once** with the next part, on a branch that stands on this one. At most two are open per builder.
5. All fixes go in **one** push, after the review is in.
6. Green and reviewed: the lead merges. Parts that stand on each other are merged with a merge commit, not squashed, so the next one has no false conflicts.
7. If `main` turns red, that comes before everything else.

## Checks
- **What a change can affect decides what runs before merging,** and everything runs on `main` afterwards ([approved](../research/ci-time/README.md), being built). Until then everything runs on every pull request, about 30 minutes.
- **GitHub runs about 20 of our jobs at once,** and one round is 12. With four rounds open on 2026-12-30, jobs already stood in line. So small parts that stand on each other share one pull request, and the lead lets the round run first that others wait for.
- **Same scenes, same ends:** `cargo xtask same` for every change of the simulation, 30 seconds a scene on GitHub, the whole length once before the last part of a plan.
- **No new test tools** unless a plan names one. A test that takes over a minute needs a reason.
- **Documents go together** in one pull request at the end of a stretch, as they start all checks too.
- **Every helper works and cleans up only in a folder of its own.** One that tidied a shared folder deleted others' files.
- Pictures: one sheet, looked at once by an agent that didn't build it.

## Staying within the limit
- Usage comes in blocks of a few hours. Measured, three builders with their reviewers and the lead use most of a block, but not all of it. Five would run into it.
- The lead looks every hour or two: is everybody moving, is something waiting, how much is used? Above four fifths of a block, builder 3 pauses first and builder 1 last.
- Wake-ups are planned right after each block begins, so a stop never lasts.
- Each builder pushes at least every hour and keeps a short note of what is done and left. If a thread is lost, a new one goes on from there.

## If work runs out
In this order: the next row of any column in `NEXT-ROUND.md`; approved spare plans; finished pull requests that only need merging (#29, #127, #124, #131, #136) and those that need small fixes (#130, #133, #134, #138); known faults in [`LATER.md`](../LATER.md) that have a right answer. **Never** polishing of water, smoke or light, and nothing that isn't approved.

## What waits for the Mac
Nothing above needs it. These do, and go in **one** test of about 20 minutes: real speed of joints, breaking and the battle before and after; the stairs without flicker; the deck in daylight. Work whose only judge is the Mac's graphics card, such as drawing faster, isn't started without it.

## Machines
A new machine needs about a quarter of an hour before it can test: tools, then the first build. Builders keep their threads, so that is paid three times in all, and they read their plan meanwhile. A shared set-up script isn't worth the risk: if it fails, no thread starts at all.
