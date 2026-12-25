# Scenarios
Text files the simulation plays. The format is in [`eng-sim`](../crates/eng-sim/src/lib.rs).

| File | For |
|---|---|
| `m1.sea.ron`, `calm.sea.ron` | The sea states the Milestone 1 gates use |
| `raft.scenario.ron` | The small example from the interfaces |
| `gates/` | The gate scenes, from task S2. `cargo xtask sim` plays them all |
| `fake.scenario.ron`, `fake-hull.model.ron` | A stand-in ship, crates, sailor and cannon for work on pictures. Play it with `--fake` |
