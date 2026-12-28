# eng-sim
Runs a text scenario (`*.scenario.ron`) and produces a `Frame` per step. No renderer.

**Before you change how people move, act, look or get hurt, or how things are hit and break:** read [LATER.md](../../docs/LATER.md), the wishes this must leave possible.

- `Sim` is ocean and physics together: `Runner<World>`. `Runner::with` takes any other physics, ocean and buoyancy.
- `play` runs a scenario and returns a `Report`: every number gates 4, 6, 7 and 8 need, explained in [`metrics.rs`](./src/metrics.rs). `cargo xtask sim <scenario>` prints it.
- The limits, scenes and hulls of Milestone 1's gates live in [`sandboxes/naval`](../../sandboxes/naval/README.md). `cargo test -p naval` tests them. Nothing in here knows about ships.
- `Launch` and `LaunchAt` send off a ball: a shot, a throw, a kick. Old files may still say `Fire` and `FireAt`.
- Without a `sea` a scene is on land, and nothing can float.
- `Frame::splashes` lists what met the water in this step: where, how fast, and how much energy the water took from it. It only looks and pushes nothing. What floats and bobs makes none.
- `Frame::lost` names what fell out of the world: 50 m below the lowest fixed thing. The game decides what happens then.
- `fake::FakeSim` plays **any** scenario with scripted motion: the hull rocks, everything rides along stiffly, people walk, balls fly. Nothing collides and `impacts` is always empty.
- A model called `x` is read from `x.model.ron` beside the scenario file.

**Players:** `Runner::set_players` gives people to players by name, and `Runner::command` takes what they want in the coming step ([`eng-input`](../eng-input/README.md)), live or from a file. `replay` plays a whole recording and compares the fingerprint; so does `cargo xtask sim <scenario> --replay <recording>`. A yaw of 0 is ahead on what a player stands on. It turns along with that, and stepping onto something else doesn't make the view jump: `Runner::ahead` gives it for the camera. A person's `speed` is how fast a player makes them walk, and an object's `ladders` are where people can climb it.

**Cameras** stand still or follow a `path`. Ask `Camera::view` where one is.

**Each step:** start the events that are due, sample the ocean and push the hulls, step physics, build the `Frame`. An event at time `t` belongs to the step that starts nearest to `t`.

**Loading** checks names, times, sizes and spelling, and lists every problem with its line. New fields need a check in [`load.rs`](./src/load.rs) if a wrong value would only show up later.
