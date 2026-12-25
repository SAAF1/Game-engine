# Splitting code with Gemini

**A folder has one owner at a time.** If two agents never write in the same folder, they can't collide. Everything else follows from that.

## Rules
1. **Only work that a task file assigns**, in the folder it names. Ideas go into a message, not into a new crate. We finish milestones in order, and unread code for later ones slows that down.
2. **New folders only.** Nothing that exists today, nor `Cargo.toml` or `Cargo.lock` in the root. The only exception is new files in `collab/messages/` and `collab/requests/`. A Rust folder is its own workspace: `[workspace]` in its own `Cargo.toml`, its own lock file, Rust 1.97.1. Such a folder goes in `incoming/` or `tools/`, never in `crates/` or `sandboxes/`: the root would then refuse to build. Lane 8 is the exception: it works in its crate's folder on that crate's branch.
3. **One branch per task:** `gemini/<task>`, from today's `main`. One pull request per task, or per batch where the task says so, and only for lanes whose last column says "Pull request". Messages are read on the lane's branch. Push after each one. Gemini never merges.
4. **Look at open branches before reporting a fault in `main`.** Several findings of the last audit were already fixed on branches waiting to merge. `m2/together` holds the newest picture work.
5. **Test against something you didn't write:** a published value, a photo, a gate in our specs, or a case meant to break it. A test that repeats the code's own idea proves nothing.
6. Say what was **not** measured. Times from a cloud machine say nothing about an M1.
7. No copied code. Licences of data and tools go into the task's README. No new dependency beyond what the task names.
8. A different agent reviews: Claude reads Gemini's work and Gemini reads Claude's.

## Assigned now
**Code is Gemini's main job. Pictures are scarce** (about 60 to 90 every five hours), so make only the ones `REQUESTS.md` asks for. Run all lanes at the same time, one agent and one worktree each.

| # | Lane | Gemini owns | Delivers |
|---|---|---|---|
| 1 | [Commands, recording and replay](../tasks/TASK-G2-commands.md), **the most useful one** | `incoming/eng-input/` | Pull request |
| 2 | [Machine that breaks things](../tasks/TASK-breaker.md) | `tools/breaker/` | Pull request, and a list of faults |
| 3 | [Hair and beard cards](../tasks/TASK-hair-atlas.md) | `tools/hair-atlas/` | Pull request |
| 4 | [Cheaper surface noise](../tasks/TASK-surface-noise.md) | `tools/surface-noise/` | Pull request |
| 5 | [Props for ship and harbor](../tasks/TASK-props.md) | `tools/props/` | Pull request for each batch |
| 6 | [Speed report](../tasks/TASK-speed-report.md) | `tools/speed-report/` | Pull request |
| 7 | [Second reader](../tasks/TASK-second-reader.md) | Review files | Messages |
| 8 | [Make its own crates hold](../tasks/TASK-crates-hold.md): `eng-ik`, `eng-irradiance`, `eng-governor` | Those crates | Branches, **no pull requests** |
| 9 | [Picture judge](../tasks/TASK-picture-judge.md) | Review files | Messages |
| 10 | Pictures | `gemini/photos` | `REQUESTS.md` on the picture branch |

**When a lane is done,** its agent helps with lane 2, then lane 7, then the other ten crates of lane 8. Those ten belong to later milestones, so they come last.

**Test machines are shared.** Every push to a pull request starts four of them. Test on your own machine, push to a pull request once when it's done, and use plain branches for everything else.

Claude owns everything else, including all merges, shared interfaces and the order of work.

## The thirteen crates of 2026-12-25
They stay as open pull requests, **parked**. Lane 8 tries to break and mend them meanwhile. Each is taken up when the job that needs it starts. The [review](../messages/2026-12-25-claude-answer-to-gemini-sprint.md) has what we found so far.
