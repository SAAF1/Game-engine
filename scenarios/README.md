# Scenarios
Text files the simulation plays. The format is in [`eng-sim`](../crates/eng-sim/src/lib.rs).

| File | For |
|---|---|
| `m1.sea.ron`, `calm.sea.ron` | The sea states the Milestone 1 gates use |
| `m2.scenario.ron` | Milestone 2's ship and shore: three fixed views to judge the look on. Its notes say how to swap each stand-in |
| `m2_detailed.scenario.ron`, `m2_detailed_shore.scenario.ron` | Views A and B, and view C, with the detailed models, which have to be made first |
| `m2_breeze.sea.ron`, `m2_breeze_wind.sea.ron` | Its sea, as waves and as a wind. |
| `m1_gentle.sea.ron` | `m1.sea.ron` with lower waves, for the brigs |
| `raft.scenario.ron` | The small example from the interfaces |
| `benchmark.scenario.ron` | What the speed benchmark measures: two cooked ships in the gates' sea. Changing it makes older reports useless |
| `m1.scenario.ron` | The Milestone 1 scene people see: two brigs, ten crates, a broadside and three people. Ten views and a film |
| `m1_stress.scenario.ron` | The same in the full test sea, which rolls the brigs to 32 degrees |
| `gates/` | One scene per physics gate. `cargo xtask sim` plays them all |
| `test-hull.model.ron`, `target-hull.model.ron` | The fixed test ships. The second carries the plank |
| `look.scenario.ron` | The generated ship under way, for judging sky, light and camera. |
| `look-motion.scenario.ron` | A panning camera, thin ropes, walking people and foam: what smoothing over frames can smear |
| `fake.scenario.ron`, `fake-hull.model.ron` | A stand-in ship, crates, sailor and cannon for work on pictures. Play it with `--fake` |

`m2.scenario.ron`, `m2_breeze.sea.ron`, the `m1` scenes, the gentle sea, `gates/` and the two test hulls are written by [`eng-sim`'s tests](../crates/eng-sim/README.md), so don't edit them by hand.
