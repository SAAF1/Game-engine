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
- People who stand still are planted: they keep their spot in the space of the body under them, and go back to it after a nudge.
- A person's capsule tilts with the ship they are on, up to 34 degrees. `CharacterState` has no rotation, so drawing people upright is up to the renderer.
- Feet slip when the ground is suddenly 1.5 m/s faster than the person, such as a crate that is shot away under them.
- Loose things bump into a body with the person's own mass. Someone who stands still holds against light things, and is shoved along by heavy ones once they are 8 cm deep. Balls, rays and other people pass through them.
- Jolt rounds the edges of boxes by 5 cm. Something that touches a corner looks up to 37 mm deep in a sharp-edged picture of the crate.
- People climb steps of 0.3 m, shove loose things with 300 N, and keep the ship's speed when they jump.
- A deck that `move_kinematic` moves, and what lies on it, is kept awake. Jolt would let anything slower than 3 cm/s sleep, which stops it for one step every two seconds. A deck that keeps the same target may sleep, and so may its cargo.
- **Known failure:** a crate over the joint of two parts that meet at an angle may rock for ever. See [REQ-crates-on-rough-joints](../../collab/requests/REQ-crates-on-rough-joints.md).
- People can be told to walk at up to 100 m/s; more is cut to that.
- People fall at 55 m/s at most, as skydivers do. Loose things have no air resistance and reach 500 m/s.
- No single body or person can make `World::step` fail for the others (`tests/one_for_all.rs`). Too many contacts in the whole world still can.
- Limits: 500 m/s, 47 rad/s, 10,000 t.

## Tests
`cargo test -p eng-physics -- --nocapture` prints the measured numbers. Add `--ignored` for the 10-minute deck and the 5-minute voyages.

`tests/floating.rs` uses `eng-ocean` to float the test hull. The crates themselves don't know about each other.
