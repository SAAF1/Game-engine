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

## Saving usage
Everyone shares one usage limit. Most of it goes to reviews and to rereading long chats, not to writing code. These rules cut waste, not speed or quality.

1. **Match the review to the risk.** Someone other than the author still checks everything.
   - **Full review**, by a fresh agent on the strongest model: physics, saving and replay, graphics and shaders, faces, public interfaces, and anything that touches a gate or CI check.
   - **Quick check**, of the diff and the job's own checks: docs, props, tests, small tools, and fixes for faults a reviewer already named.
   - After fixes, the reviewer reads only what changed since the last look. If the risk isn't clear, do the full review.
2. **One job, one thread.** End each job with a short note in its task file: what is done, what is left, what was tried and didn't work, and the branch. The next job starts in a fresh thread from that note. The same goes for a thread that has been quiet for over an hour with a long history.
3. **No idle wake-ups.** Every message makes a thread reread its whole history. Write to one only when it has to act, and put everything in one message. No thanks, no "received", no news it can find in the repo. Finish slow builds and renders before starting a helper that needs them.
4. **Keep long output out of chats.** Send logs to a file and read the lines that matter. Search before opening a file, and open only the part you need. Look at one contact sheet instead of many pictures.
