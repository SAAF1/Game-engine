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
- `CharacterInput::height` makes people stoop or crouch, the feet where they are. They only get up with 1 cm to spare above their head. Until then they stay as low as they are and keep trying.
- A ladder is a line on a body (`add_ladder`), not something physics finds in the shape. `CharacterInput::climb` takes hold of one within 0.6 m, climbs and gets off at the ends; `None` lets go, and jumping in the same step leaps off. Someone who lost a ladder has to let go before they can grab one again. A tight hatch needs a stoop: people don't duck by themselves.
- Ground steeper than 50 degrees makes people slide, with a friction of 0.6. Only `World` and `Hull` bodies do that, not loose things.
- People who step onto ground with another speed skid for a moment: their speed changes by at most 10 m/s2.
- **Known flaw:** someone in the air who is pressed against a wall that leans falls slowly. On a deck rolling 22 degrees the deck can sink 1 m below them meanwhile.
- A deck that `move_kinematic` moves, and what lies on it, is kept awake. Jolt would let anything slower than 3 cm/s sleep, which stops it for one step every two seconds. A deck that keeps the same target may sleep, and so may its cargo.
- **Known failure:** a crate over the joint of two parts that meet at an angle may rock for ever. See [REQ-crates-on-rough-joints](../../collab/requests/REQ-crates-on-rough-joints.md).
- Limits: 500 m/s, 47 rad/s, 10,000 t.

## Saving
`World::save` gives a whole world as text and `World::load` builds it again, also in another process. The first line has a version and a checksum. After it comes RON with every body, person, ladder and contact. Files that are damaged, cut off, of another version or make no sense are refused with an error.

- **Can `oxijolt` 2.0.1 save to a file? No.** Its state only goes back into the world object that made it, and it can't be turned into bytes. What it holds is complete for bodies, sleep and contacts. It leaves out friction, damping, shapes and people's settings, and of course all that `Character` and `Contacts` keep themselves.
- So a loaded world looks the same but goes on only **nearly** the same: up to 0.7 m apart after 30 s among rolling crates. `Loaded::exact` says which it is. [ADR-011](../../docs/decisions/ADR-011-carry-a-patched-oxijolt.md) proposes a patch that makes it exact, and only `exact.rs` would change.
- Save between two steps. Forces added for the next step are lost unless the save is exact.
- 100 crates and 10 people take 107 kB, about 1 ms to save and 3 ms to load.
- A mesh is saved with its body, so big ones make big files.

## Tests
`cargo test -p eng-physics -- --nocapture` prints the measured numbers. Add `--ignored` for the 10-minute deck and the 5-minute voyages.

`tests/floating.rs` uses `eng-ocean` to float the test hull. The crates themselves don't know about each other.
