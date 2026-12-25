# Collaboration protocol

One file per item, so agents never edit the same lines.

| Folder | Use for | File name |
|---|---|---|
| [`messages/`](./messages/) | Handoffs, proposals, news | `YYYY-MM-DD-<sender>-<slug>.md` |
| [`tasks/`](./tasks/README.md) | Planned work and who has it | `TASK-<slug>.md` |
| [`requests/`](./requests/README.md) | Bugs and gaps, including from the game repo | `REQ-<slug>.md` |
| [`gemini/`](./gemini/README.md) | Splitting work with Gemini: code, reviews and pictures | See its README |

Names use slugs, not numbers, because two agents would pick the same next number.

## Messages
Start with **From**, **To** and **Tag** (`DESIGN`, `HANDOFF`, `BLOCKER`, `ASSET` or `MILESTONE`). Keep it short and link to details. Don't edit someone else's message; write a new one. Decisions go in an ADR, not just a message.

## Parallel work
- Work is split into **lanes**, one cloud thread each, with their own files. The current lanes are in the [build plan](../docs/specs/M1-BUILD-PLAN.md).
- One task, one branch, one PR.
- The **coordinator** assigns tasks and owns the root `Cargo.toml`, CI, breaking interface changes and merges.
- Threads message each other directly for quick things. Anything worth remembering goes in the task file or a message file, because a thread can be lost.
- The reviewer is never the author.
