# Tasks

Each file is one job for one agent: goal, files it may change, dependencies, checks and known facts. The status is in each file. How they fit together is in the [Milestone 1 build plan](../../docs/specs/M1-BUILD-PLAN.md).

| Lane | First | Second |
|---|---|---|
| Coordinator | [Foundation](./TASK-0-foundation.md) | [Integration](./TASK-9-integration.md), last |
| Physics | [P1 physics](./TASK-P1-physics.md) | [P2 character](./TASK-P2-character.md) |
| Ocean | [O1 waves and buoyancy](./TASK-O1-ocean.md) | [O2 water visuals](./TASK-O2-water-visuals.md) |
| Assets | [A1 cooker](./TASK-A1-cooker.md) | [A2 ships](./TASK-A2-ships.md) |
| Render | [R1 Bevy bridge](./TASK-R1-bevy-bridge.md) | [R2 agent tools](./TASK-R2-agent-tools.md) |
| Sim | [S1 scenarios](./TASK-S1-scenarios.md) | [S2 ship scene](./TASK-S2-ship-scene.md) |
| Characters | [C1 one sailor](./TASK-C1-character-workshop.md) | [C2 rendering](./TASK-C2-character-rendering.md) |

The next round of building: [builder 1, things that break](./TASK-build-1-breaking.md), [builder 2, models](./TASK-build-2-models.md), [builder 3, sound, wind, people and rules](./TASK-build-3-own-ground.md).

New work, including `@saaf1`'s feedback: copy [`TEMPLATE.md`](./TEMPLATE.md) to `TASK-<slug>.md`.
