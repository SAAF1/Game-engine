# eng-sim
Runs a text scenario (`*.scenario.ron`) and produces a `Frame` per step. No renderer.

- `Sim` is ocean and physics together: `Runner<World>`. `Runner::with` takes any other physics, ocean and buoyancy.
- `play` runs a scenario and returns a `Report`: every number gates 4, 6, 7 and 8 need, explained in [`metrics.rs`](./src/metrics.rs). `cargo xtask sim <scenario>` prints it.
- The limits, scenes and hulls of Milestone 1's gates live in [`sandboxes/naval`](../../sandboxes/naval/README.md). `cargo test -p naval` tests them. Nothing in here knows about ships.
- `Launch` and `LaunchAt` send off a ball: a shot, a throw, a kick. Old files may still say `Fire` and `FireAt`.
- Without a `sea` a scene is on land, and nothing can float.
- `Frame::lost` names what fell out of the world: 50 m below the lowest fixed thing. The game decides what happens then.
- `fake::FakeSim` plays **any** scenario with scripted motion: the hull rocks, everything rides along stiffly, people walk, balls fly. Nothing collides and `impacts` is always empty.
- A model called `x` is read from `x.model.ron` beside the scenario file.

**Cameras** stand still or follow a `path`. Ask `Camera::view` where one is.

**Each step:** start the events that are due, sample the ocean and push the hulls, step physics, build the `Frame`. An event at time `t` belongs to the step that starts nearest to `t`.

**Loading** checks names, times, sizes and spelling, and lists every problem with its line. New fields need a check in [`load.rs`](./src/load.rs) if a wrong value would only show up later.
