# Game-engine

A reusable 3D game engine layer in **Rust**: pinned **Bevy** for rendering, plus our own Bevy-free simulation crates (ocean, buoyancy, physics, wind, wetness, sails, destruction, aerodynamics). First customer: a separate naval-game repo that uses this one as a Cargo dependency.

It is built almost entirely by AI agents. `@saaf1` plays the game and gives feedback in chat.

## Status

**[Milestone 1, "Sea Legs & Iron"](./docs/specs/SPEC-M1-sea-legs-and-iron.md), is built.** Its [gate table](./docs/specs/M1-GATE-TABLE.md) shows ten gates passed. The eleventh, real speed on an M1, is not measured yet and doesn't block it. Next is [Milestone 2, one breathtaking scene](./docs/specs/SPEC-M2-one-breathtaking-scene.md), with Milestone 3 beside it: [the plan](./docs/specs/LOOK-PLAN.md).

## Where to look

| File | Purpose |
|---|---|
| [`AGENTS.md`](./AGENTS.md) | **Start here if you are an AI agent** |
| [`docs/IDEAS.md`](./docs/IDEAS.md) | **Master index of all ideas** — check before building, update when saving an idea |
| [`docs/MASTER_BLUEPRINT.md`](./docs/MASTER_BLUEPRINT.md) | Architecture, crate layout and roadmap |
| [`docs/specs/`](./docs/specs/README.md) | What each milestone must deliver, with pass/fail gates |
| [`docs/decisions/`](./docs/decisions/README.md) | Why each key decision was made |
| [`docs/AAA_ENGINE_ENCYCLOPEDIA.md`](./docs/AAA_ENGINE_ENCYCLOPEDIA.md) | Glossary and technique reference |
| [`collab/`](./collab/PROTOCOL.md) | Agent messages, tasks and engine requests |
| [`assets/README.md`](./assets/README.md) | Asset staging, formats and credits |

## License

**All Rights Reserved. Personal project of `@saaf1`.** The source is publicly visible, but no permission is granted to use, copy, modify or distribute it. Third-party code and assets keep their own licenses; see [`assets/CREDITS.md`](./assets/CREDITS.md).
