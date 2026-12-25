# eng-physics
Rigid bodies, contacts and characters behind `PhysicsApi`. The only crate that may touch `oxijolt`.

- `World` is the real one. Until task P1, every call returns an error saying so.
- `fake::FakeWorld` has gravity, forces at the centre and nothing else: no collisions, no rotation. Use it to build against the interface.
- Everything in and out is in real units. Any mass scaling stays inside.
