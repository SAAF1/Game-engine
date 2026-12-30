# Architecture Decision Records

| ID | Title | Status |
|---|---|---|
| [ADR-001](./ADR-001-bevy-and-portable-sim-crates.md) | Pinned Bevy 0.20.1 + Bevy-free simulation crates | Accepted |
| [ADR-002](./ADR-002-jolt-physics-oxijolt.md) | Jolt Physics 5.7 via `oxijolt` 2.0.1 | Accepted |
| [ADR-003](./ADR-003-dedicated-repo-and-game-reuse.md) | Separate engine repo, separate game repo, asset compatibility | Accepted |
| [ADR-004](./ADR-004-gpu-less-dev-and-fidelity-tiers.md) | Testing without a GPU, CI and quality tiers | Accepted |
| [ADR-005](./ADR-005-multi-ai-workflow-and-second-brain.md) | In-repo collaboration and docs | Accepted |
| [ADR-006](./ADR-006-agent-native-design.md) | Agent-native design | Accepted |
| [ADR-007](./ADR-007-dragon-game-inspires-not-ported.md) | The dragon game inspires the engine but is not ported | Accepted |
| [ADR-008](./ADR-008-character-workshop.md) | A character workshop beside the engine | Accepted |
| [ADR-009](./ADR-009-the-look-comes-first.md) | The look comes first, on one world for every machine | Accepted |
| [ADR-010](./ADR-010-keep-multiplayer-possible.md) | Keep multiplayer possible without building it | Accepted |
| [ADR-011](./ADR-011-sound.md) | Our own small sound mixer, with cpal for the sound card | Accepted |
| [ADR-012](./ADR-012-carry-a-patched-oxijolt.md) | Carry a patched copy of `oxijolt` | Accepted |

## Rules
1. Copy [`TEMPLATE.md`](./TEMPLATE.md), use the next number, keep it to about a page.
2. Only `@saaf1` moves an ADR from Proposed to Accepted.
3. A Proposed ADR can be edited. An Accepted one is superseded by a new ADR, never silently changed.
4. When proposing, accepting or superseding a decision that adds, changes or rejects an idea, update its row in [`../IDEAS.md`](../IDEAS.md).
