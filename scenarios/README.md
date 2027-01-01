# Scenarios
Text files the simulation plays. The format is in [`eng-sim`](../crates/eng-sim/src/lib.rs).

| File | For |
|---|---|
| `m1.sea.ron`, `calm.sea.ron` | The test sea and calm water. Most gates use a rougher version of the first, in `sandboxes/naval/scenarios/` |
| `m1_gentle.sea.ron` | `m1.sea.ron` with lower waves, for the brigs |
| `raft.scenario.ron` | The small example from the interfaces |
| `splash.scenario.ron` | Crates and cannonballs that fall into a fresh wind's sea, for splashes |
| `land.scenario.ron` | The smallest scene without a sea: a field, two crates and someone who walks |
| `come_and_go.scenario.ron` | Crates, a wall, people and balls that come and go while it runs |
| `yard.scenario.ron` | Joints: a gate, a cart with a weight on a rope, a shelf that tears off, a gate that is cut in half |
| `joints_at_sea.scenario.ron` | Joints on a floating deck: a cannon that a rope stops, one whose rope breaks, gun ports that open, a rudder that turns with the course. The course and the rudder are both orders in the file. No model needed |
| `benchmark.scenario.ron` | What the speed benchmark measures: two cooked ships in the gates' sea. Changing it makes older reports useless |
| `storm.scenario.ron`, `storm.sea.ron` | The live scene's ship on the open sea in a storm, to measure what the worst weather costs. Needs the live scene's models in `out/` |
| `storm_loose.scenario.ron` | The same storm with a heavier ship, so that water comes over the rail and down the hatch, moved by the simulation. Cameras `hatch`, `below`, `rail`, `port` (much water at 69 s) and `starboard` (at 96 s) |
| `breeze.scenario.ron`, `breeze_from_above.scenario.ron` | The same in a fresh breeze, and in a strong one with water filling the picture |
| `flat_calm.scenario.ron`, `light_wind.sea.ron` | The same at 3 knots in hardly any wind |
| `m1.scenario.ron` | The Milestone 1 scene people see: two brigs, ten crates, a broadside and three people. Ten views and a film |
| `m1_stress.scenario.ron` | The same in the full test sea, which tilts the brigs by 12 degrees |
| `look.scenario.ron` | The generated ship under way, for judging sky, light and camera |
| `look-motion.scenario.ron` | A panning camera, thin ropes, walking people and foam: what smoothing over frames can smear |
| `target.scenario.ron`, `target_storm.scenario.ron` | The ship of `live_sunset.scenario.ron` in the view of [the target picture](https://github.com/SAAF1/Game-engine/tree/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-sunset-target), in a fresh breeze and in a gale. Needs the live scene's models in `out/` |
| `seas_calm`, `seas_breeze`, `seas_strong`, `seas_storm` | The same ship and cameras on the open sea in four winds, for showing a change to the sea in all of them |
| `fake.scenario.ron`, `fake-hull.model.ron` | A stand-in ship, crates, sailor and cannon for work on pictures. Play it with `--fake` |
| `bench.pieces.ron` | Not a scenario: a garden bench as [a list of pieces and what holds them](../crates/eng-assets/README.md#pieces-and-what-holds-them), by hand |
| `loose_water.scenario.ron`, `wet_deck.scenario.ron` | The public test ship in a storm, with water aboard that the simulation moves, and with water that is guessed to lie there. For `cargo xtask shaders` |

The `m1` scenes and the gentle sea are written by the tests of [`sandboxes/naval`](../sandboxes/naval/README.md), so don't edit them by hand. The scenes of the physics gates are there too.
