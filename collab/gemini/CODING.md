# Splitting code with Gemini

**A folder has one owner at a time.** If two agents never write in the same folder, they can't collide. Everything else follows from that.

## Rules
1. **Only work that a task file assigns**, in the folder it names. Ideas go into a message, not into a new crate. We finish milestones in order, and unread code for later ones slows that down.
2. **New folders only.** Nothing that exists today, nor `Cargo.toml` or `Cargo.lock` in the root. The only exception is a new file in `collab/messages/`. A Rust folder is its own workspace: `[workspace]` in its own `Cargo.toml`, its own lock file, Rust 1.97.1.
3. **One branch per task:** `gemini/<task>`, from today's `main`. One pull request per task, at most two open for review. Gemini never merges.
4. **Look at open branches before reporting a fault in `main`.** Several findings of the last audit were already fixed on branches waiting to merge. `m2/together` holds the newest picture work.
5. **Test against something you didn't write:** a published value, a photo, a gate in our specs, or a case meant to break it. A test that repeats the code's own idea proves nothing.
6. Say what was **not** measured. Times from a cloud machine say nothing about an M1.
7. No copied code. Licences of data and tools go into the task's README. No new dependency beyond what the task names.
8. A different agent reviews: Claude reads Gemini's work and Gemini reads Claude's.

## Assigned now

| Task | Gemini owns | Helps |
|---|---|---|
| Pictures, round 2 | `gemini/photos` | Faces, Milestones 1 and 2 |
| [Hair and beard cards from real strands](../tasks/TASK-hair-atlas.md) | `tools/hair-atlas/` | Faces |
| [Cheaper surface noise, a trial](../tasks/TASK-surface-noise.md) | `tools/surface-noise/` | Speed on the M1 |
| [Second reader](../tasks/TASK-second-reader.md) | One message file per review | Merging Milestone 2 work |

Claude owns everything else, including all merges, shared interfaces and the order of work.

## The thirteen crates of 2026-12-25
They stay as open pull requests, **parked**. Each is taken up when the job that needs it starts, and its reviewer first tries to break it. The [review](../messages/2026-12-25-claude-answer-to-gemini-sprint.md) has what we found so far.
