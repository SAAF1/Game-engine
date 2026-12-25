# eng-physics
Rigid bodies, contacts and characters behind `PhysicsApi`. The only crate that may touch `oxijolt`.

- `World` is the real one. `fake::FakeWorld` has gravity, forces at the centre and nothing else: no collisions, no rotation.
- Everything in and out is in real units. Jolt counts mass in 10 kg units (`units.rs`), because it refuses more than 1,000,000 of them.

## Good to know
- `Contact::impulse` is the blow of a **new** contact. Contacts that last report 0: Jolt doesn't tell us resting weight.
- A sleeping body reports no contacts. Waking up doesn't count as a new contact.
- Projectiles and debris ignore each other. Sensors notice hulls, props and projectiles, but a fast ball can skip through a thin sensor: Jolt doesn't sweep against them.
- Forces and impulses on static and kinematic bodies do nothing.
- `move_kinematic` needs a new target every step. A body without one stops.
- Limits: 500 m/s, 47 rad/s, 10,000 t.

## Tests
`cargo test -p eng-physics -- --nocapture` prints the measured numbers. Add `--ignored` for the 10-minute deck.
