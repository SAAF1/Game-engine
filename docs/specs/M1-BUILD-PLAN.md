# Milestone 1: build plan

- **Status:** Accepted
- **Built by:** Claude in the cloud, as one **coordinator thread** plus six **lane threads**.
- **Gates:** [SPEC-M1](./SPEC-M1-sea-legs-and-iron.md). **Interfaces:** [M1-INTERFACES](./M1-INTERFACES.md). **Jobs:** [`collab/tasks/`](../../collab/tasks/README.md).

## Why lanes
Each thread gets its own machine, so threads don't slow each other down. What they share is the account's usage limit and `main`. Work is therefore split where files and knowledge separate cleanly, and jobs that need the same knowledge stay with the same thread.

```text
Coordinator:  0 Foundation ──────────────────────────────► reviews, merges ──► 9 Integration
Physics:                    P1 physics crate ──► P2 character on a moving deck
Ocean:                      O1 waves, buoyancy ► O2 water visuals, dry hull
Assets:                     A1 cooker ─────────► A2 ship models, colliders
Render:                     R1 Bevy bridge ────► R2 compare, snapshot, video
Sim:                        S1 scenario runner ► S2 ships, crates, cannon
Characters:                 C1 one sailor ─────► C2 skin, hair, cloth     (beside M1, blocks nothing)
```

| Lane | Owns these paths | Builds Bevy? | Second job also waits for |
|---|---|---|---|
| Physics | `crates/eng-physics/` | No | Nothing. Uses a rocking deck first, the floating hull once O1 and S1 merge |
| Ocean | `crates/eng-ocean/`, `crates/eng-bevy/src/water/` | For O2 | R1 |
| Assets | `tools/cooker/`, `crates/eng-assets/` | Only to check loading | Nothing |
| Render | `crates/eng-bevy/` except `water/` and `character/`, `xtask/src/visual/` | Yes | Nothing |
| Sim | `crates/eng-sim/`, `scenarios/`, `xtask/src/sim/` | No | P1, O1 |
| Characters | `tools/characters/`, `crates/eng-bevy/src/character/`, `sandboxes/portrait/` | Yes | R1 |

Only the coordinator edits the root `Cargo.toml`, `xtask/src/main.rs`, CI and anything that breaks an interface. A lane that needs a new dependency adds it to its own crate. Any lane may add rows to `assets/CREDITS.md`. If `Cargo.lock` conflicts, take the version from `main` and let Cargo update it.

**Not parallel on purpose:** Foundation (everything depends on it), Integration (needs the whole picture), and the two jobs inside each lane. More threads than this would mostly create conflicts.

## Coordinator
1. Run `tools/setup-vm.sh`, then do [Foundation](../../collab/tasks/TASK-0-foundation.md) alone and merge it.
2. Start the six lane threads with the session tools, each from `main`, with this prompt:
   > You own the **<lane>** lane of Milestone 1 in SAAF1/Game-engine. Read `AGENTS.md`, `docs/specs/M1-BUILD-PLAN.md` and your two task files `<files>`. Do them in order, one PR each. Message the coordinator `<session id>` when a PR is ready, when you are blocked, and when you are done.

   Assets and Characters also need `SAAF1/Abraham` attached, to read only. Tell them so in the prompt.
3. Write the lane session IDs in one message file, so a replacement coordinator can pick up.
4. For each PR: have a **fresh-context reviewer** (a helper agent that didn't write it) read the diff and run the job's checks. Then merge, and tell lanes that were waiting.
5. A lane may finish or stall without saying so. Check quiet lanes on a schedule instead of assuming they are working.
6. Keep your own context small: read reports and failures, not every file.
7. Do [Integration](../../collab/tasks/TASK-9-integration.md), then report to `@saaf1`. Don't wait for the Characters lane.

If separate threads can't be started, run the same jobs as helper agents in separate worktrees, with at most two building Bevy at once.

## Every lane
- Run `tools/setup-vm.sh` first. If the lane builds Bevy, start that build in the background straight away.
- Branch `m1/<task>`, from the latest `main`. Merge `main` in at least once per job, and before review.
- **Push often.** Machines are temporary and unpushed work is lost. Once a PR is open, push in fewer, larger steps, because every push to it queues a scarce Mac machine. Keep progress notes in the task file, so another thread could continue.
- Develop against the fakes from Foundation. Don't wait for another lane if a fake will do.
- Pictures for a PR go in a folder of your own on the `m1/evidence` branch, which is never merged. Link them from the PR. Public material only.
- A PR that changes the picture reports how long `shot` took: start-up, loading and drawing.
- Decide small things yourself and note them in the PR. Don't stop to ask `@saaf1`.
- If a gate can't be met, don't loosen it. Record the best numbers, leave it failing, tell the coordinator and carry on with other work.

## `@saaf1`'s part
`@saaf1` rarely downloads or runs anything, so **nothing waits for a Mac test**.
- The coordinator sends pictures and a short video in chat when something new is worth seeing: the first floating ship, the sailor's bare head, the sailor in different lights, and the finished milestone.
- Feedback in chat becomes a task for the right lane.
- CI keeps a ready-to-run Mac build. Whenever `@saaf1` does try it, the benchmark writes a report to paste back.
- Until then, real M1 speed is reported as **not measured**, never as passed.

## Measured on a cloud machine (2026-12-24)
4 cores, 15 GB memory, no GPU.

| Step | Result |
|---|---|
| `tools/setup-vm.sh` | Under a minute |
| First Bevy 0.20.1 build | 11 min 41 s, 2 GB of build files |
| Rebuild after editing the app | About 6 s |
| Bevy headless render through Lavapipe | Works |
| A real character in one 1280 × 720 picture, 60 warm-up frames | About 20 s in total |
| HMS Victory, converted, 587,739 vertices, same kind of picture | About 9 s in total |
| CoACD on a simple open hull | 6 parts in 15 s |

What made this work:
- Rust **1.97.1**. Bevy 0.20.1 refuses 1.97.0.
- Linking with `clang` and `mold`.
- Dependencies at `opt-level = 2` without debug info, our own code at `opt-level = 1`.
- Bevy with default features off, plus `3d`, `png`, `ktx2`, `zstd_rust`, `tonemapping_luts`, `bevy_remote`. Add `webp` for the game's textures (not tested yet).
- Bevy's `headless_renderer` example as the starting point for `shot`.
- Setting `BEVY_ASSET_ROOT`, because a program run directly looks for assets beside itself.
