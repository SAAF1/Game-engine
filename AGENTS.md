# AGENTS.md

AI agents do nearly all the work here. `@saaf1` gives feedback in chat, usually in plain words such as "the sails look like plastic". Keep this file short: if a rule can be a check, make it a check.

## Start of session
1. Fetch, then read the newest files in [`collab/messages/`](./collab/messages/) and your task in [`collab/tasks/`](./collab/tasks/README.md).
2. Read the [build plan](./docs/specs/M1-BUILD-PLAN.md) and the current milestone spec in [`docs/specs/`](./docs/specs/README.md) and the README of each crate you will touch. You should not need the whole repo.
3. Check [`docs/IDEAS.md`](./docs/IDEAS.md) before building anything (to see built, planned, proposed, parked and rejected ideas), [`docs/decisions/`](./docs/decisions/README.md) before proposing a different approach, and [`docs/LATER.md`](./docs/LATER.md) for wishes your work must leave possible.
4. Follow the rules for [saving usage](./collab/PROTOCOL.md#saving-usage).

## Rules
1. **Bevy is pinned to exactly 0.20.1.** Bevy changes often, so read the pinned source, not your memory.
2. **Simulation crates never depend on Bevy.** Only `eng-bevy`, sandboxes and dev tools may.
3. **No game-specific code in `crates/`.** It belongs in the game repo or in `sandboxes/`. Build so that other things can hook in later: take plain inputs (place, amount, speed, time) rather than one named cause. Don't build the later uses early.
4. **All state is text.** Scenes, materials, tuning and scenarios are validated text files.
5. **Show evidence.** Visual changes need before/after images from `cargo xtask compare`. Never claim a check passed without running it.
6. **Never weaken a check to pass it.** Loosening a gate, CI check or budget is its own PR, approved by `@saaf1`. Golden images follow [ADR-006](./docs/decisions/ADR-006-agent-native-design.md).
7. **No feedback UI in the game.** Feedback arrives in chat. `@saaf1` rarely runs builds, so send pictures or a short video and never wait for a Mac test.
8. **Never modify `SAAF1/Abraham` from here, and don't port or copy from `SAAF1/Dragon-Rider`** ([ADR-007](./docs/decisions/ADR-007-dragon-game-inspires-not-ported.md)). Abraham is private and this repo is public: never commit its files or pictures of them. Before copying an asset, record its source and rights in [`assets/CREDITS.md`](./assets/CREDITS.md).
9. **One source of truth per topic.** Link instead of copying. To change a decision, supersede its ADR.
10. **Keep [`docs/IDEAS.md`](./docs/IDEAS.md) current.** Whenever you save a new idea, proposal, wish, brainstorm, or rejected experiment anywhere in the repo, add or update its row in `docs/IDEAS.md` in the same PR.

## Commands

| Command | Does |
|---|---|
| `cargo xtask check` | Format, lint, fast tests, dependency rules, no game words in `crates/`. `--all` adds the Bevy crates |
| `cargo xtask sim --soak` | Long physics runs |
| `cargo xtask shot <scenario>` | Headless PNGs + JSON metrics |
| `cargo xtask compare <scenario>` | Before/after against `main` |

## Feedback and repos
- Game-level changes stay in the game repo.
- Engine bugs and gaps become a small reproducible ticket in [`collab/requests/`](./collab/requests/README.md).

## End of session
Work on a branch, open a PR into `main`, update your task file and leave one short message if someone else needs to know something. A different agent reviews. The coordinator merges. Push often: cloud machines are temporary.
