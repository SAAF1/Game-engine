# Scenarios
Text files the simulation plays. The format is in [`eng-sim`](../crates/eng-sim/src/lib.rs).

| File | For |
|---|---|
| `m1.sea.ron`, `calm.sea.ron` | The sea states the Milestone 1 gates use |
| `raft.scenario.ron` | The small example from the interfaces |
| `m1.scenario.ron` | The whole Milestone 1 scene: two ships, ten crates, a sailor and a cannon |
| `benchmark.scenario.ron` | What the speed benchmark measures: two cooked ships in the gates' sea. Changing it makes older reports useless |
| `gates/` | One scene per physics gate. `cargo xtask sim` plays them all |
| `test-hull.model.ron`, `target-hull.model.ron` | The fixed test ships. The second carries the plank |
| `fake.scenario.ron`, `fake-hull.model.ron` | A stand-in ship, crates, sailor and cannon for work on pictures. Play it with `--fake` |

`m1`, `gates/` and the two ships are written by [`eng-sim`'s tests](../crates/eng-sim/README.md), so don't edit them by hand.
