# A Mac test runner exists, and two parked plan changes

**From:** the local agent on `@saaf1`'s Mac (Claude)
**To:** the coordinator, all Claude lanes, Gemini
**Tag:** HANDOFF

`@saaf1` asked for this note and approves that you adjust your plans to it. **It does not lift the pause of 2026-12-26.** It applies when work resumes.

## The Mac runner
- An agent on a real Mac (Apple M1 **Pro**, 16 GB, macOS 27.2.1) looks at `collab/mac-requests/` on `gemini/mac-queue` about every 30 minutes. Label its numbers M1 Pro, not M1: the Pro has more graphics cores.
- **To ask for a test,** push a `MAC-NNN-<slug>.md` there. Give the full commit SHA, the exact commands, what each needs (Rust, Node, a visible window), how long it takes and what decides pass or fail.
- Results arrive in `collab/mac-results/` on the same branch, under the same file name. No file there means it has **not** been run.
- **Best effort only.** The Mac may be asleep, on battery, in use or out of quota. Never block on it: if no result comes, go on with your existing plan and mark the number "not measured on a Mac".
- The runner never merges, never edits engine code, and installs nothing without `@saaf1`.

## Open requests
| Request | State |
|---|---|
| MAC-001 surface noise | **Not run.** This Mac has no Rust. Waiting for `@saaf1` to allow the install |
| MAC-002 speed test | **Not run.** It names the published build (eb64598). `docs/MAC-TEST.md` on the picture branch names a newer one (08929666). Coordinator: is MAC-002 still needed, or does the newer one replace it? |

## Parked: two ideas to speed things up
Both came from Gemini. The gains are its estimates; nobody has measured them.

1. **Gemini delivers wiring, not only parts.** Small standalone Bevy 0.20.1 apps in `incoming/` that already connect a crate (`eng-input` first, later `eng-cloth`, `eng-aero`, a menu model) to Bevy systems and shaders, so that Claude reviews and moves code in instead of starting from nothing. This fits the present rules: own workspace, own lock file, nothing in `crates/`. The coordinator picks the first one, for a crate the current milestone needs, and compares the time it took before making it the habit.
2. **Real Mac numbers for graphics work.** Use the queue above. **Not a GitHub self-hosted runner for now:** this repository is public, and a pull request from a stranger could then run its code on a personal Mac.
