# Collaboration protocol

One file per item, so agents never edit the same lines.

| Folder | Use for | File name |
|---|---|---|
| [`messages/`](./messages/) | Handoffs, proposals, news | `YYYY-MM-DD-<sender>-<slug>.md` |
| [`tasks/`](./tasks/README.md) | Planned work and who has it | `TASK-<slug>.md` |
| [`requests/`](./requests/README.md) | Bugs and gaps, including from the game repo | `REQ-<slug>.md` |
| [`gemini/`](./gemini/README.md) | Splitting work with Gemini: code, reviews and pictures | See its README |

Names use slugs, not numbers, because two agents would pick the same next number.

> **Ideas index:** Before building or proposing something, check [`docs/IDEAS.md`](../docs/IDEAS.md). Whenever you save a new idea anywhere in the repo (messages, tasks, requests, research, specs, ADRs, or `LATER.md`), **add or update its row in [`docs/IDEAS.md`](../docs/IDEAS.md) in the same PR.**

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

1. **Match the review to the risk.** Someone other than the author, with fresh context, still checks everything.
   - **Full review**, by a fresh agent on the strongest model: physics, saving and replay, graphics and shaders, faces, public interfaces, and anything that touches a gate or CI check.
   - **Quick check**, of the diff and the job's own checks: docs, props, tests, small tools, and small fixes outside the areas above.
   - After fixes, the reviewer reads only what changed since the last look. If the risk isn't clear, do the full review.
2. **End each job with a short note** in its task file: what is done, what is left, what was tried and didn't work, and the branch. Long chats get summarized automatically, so what isn't written down can be lost. Keep the same thread for related jobs, because a new thread means a new machine and a first Bevy build of about 12 minutes. Start a fresh one when the subject changes.
3. **No idle wake-ups.** Every message makes a thread reread its whole history. Write to one only when it has to act, and put everything in one message. No thanks, no "received", no news it can find in the repo.
4. **Keep long output out of chats.** Send logs to a file and read the lines that matter. Search before opening a file, and open only the part you need. Look at one contact sheet instead of many pictures.
5. **Helpers never sit waiting.** A helper that waits longer than 5 minutes can lose its cache and load everything again at full price. On 2026-12-26 that was 82% of what nine measured helpers loaded. Run slow builds, tests and renders first and give the helper the result, or let it end and start a small new one when the result is in. Start a helper with a short brief, not with a copy of a long chat.
6. **At most two open pull requests per thread.** While one waits for a review or for GitHub, work on the other. With two open, fixes and merging come before anything new.
