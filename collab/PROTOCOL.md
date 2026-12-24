# Collaboration protocol

One file per item, so agents never edit the same lines.

| Folder | Use for | File name |
|---|---|---|
| [`messages/`](./messages/) | Handoffs, proposals, news | `YYYY-MM-DD-<sender>-<slug>.md` |
| [`tasks/`](./tasks/README.md) | Planned work and who has it | `TASK-<slug>.md` |
| [`requests/`](./requests/README.md) | Bugs and gaps, including from the game repo | `REQ-<slug>.md` |

Names use slugs, not numbers, because two agents would pick the same next number.

## Messages
Start with **From**, **To** and **Tag** (`DESIGN`, `HANDOFF`, `BLOCKER`, `ASSET` or `MILESTONE`). Keep it short and link to details. Don't edit someone else's message; write a new one. Decisions go in an ADR, not just a message.

## Parallel work
- Two or three builders at a time, on different crates.
- One task, one branch, one worktree, one small PR.
- Claim a task by merging its file with your name in it before you start.
- The **integrator** owns the root `Cargo.toml`, shared interfaces and merges. `@saaf1` names the integrator for each milestone.
- Post a `DESIGN` message before changing an interface another crate uses.
- The reviewer is never the author.
