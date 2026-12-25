# eng-sim
Runs a text scenario (`*.scenario.ron`) and produces a `Frame` per step. No renderer.

- `Sim` is the real one, from task S1.
- `fake::FakeSim` plays **any** scenario with scripted motion: the hull rocks, everything rides along stiffly, people walk, balls fly. Nothing collides and `impacts` is always empty.
- A model called `x` is read from `x.model.ron` beside the scenario file.
