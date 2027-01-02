# eng-physics
Rigid bodies, contacts and characters behind `PhysicsApi`. The only crate that may touch `oxijolt`.

**Before you change how people move, act, look or get hurt, or how things are hit and break:** read [LATER.md](../../docs/LATER.md), the wishes this must leave possible.

**Making this faster, or building on it:** see the proposed savings in [SAVINGS.md](../../docs/SAVINGS.md). Optional.

- `World` is the real one. `fake::FakeWorld` has gravity, forces at the centre and nothing else: no collisions, no rotation.
- Everything in and out is in real units. Jolt counts mass in 10 kg units (`units.rs`), because it refuses more than 1,000,000 of them.

## Good to know
- **The same inputs give the same bits** with the same build on the same kind of processor. Not between Intel and AMD, or a PC and a Mac: [why](../../collab/requests/REQ-same-bits-on-other-processors.md).
- `Contact::impulse` is the blow of a **new** contact. Contacts that last report 0: Jolt doesn't tell us resting weight.
- `change_body` gives a body another shape in place. Whatever lies on it stays, and only what is near the change wakes. A body that began as a single shape goes on merging its contacts, so give whatever will break parts from the start.
- **`Shape::Parts` is for what breaks:** up to 524,288 numbered parts, each with a kept shape, of which any can go. A part's number never changes, also in what came off.
  - Copies share the list, so four ships of one kind and all that came off them have one.
  - `change_body` puts only the groups of 64 together again in which something went. With 20,000 boxes that took 0.8 ms for a static body and 2.1 ms for one that moves (Mac).
  - A save holds only a checksum. `World::load` asks for the shape again, as for ground.
  - Parts can go and never come back in one body. `Parts::with` adds new ones at the end, such as the two halves of one that was cut. Their numbers begin at a multiple of 64.
- `Contact::parts` says which part of each was hit, and `Contact::speed` how the second came at the first just before a new hit.
- **Joints** (`add_joint`): hinge, ball, fixed and rope. [How they work and what they cost](../../docs/specs/JOINTS.md). `JointEnd::both` works out both ends from how the two bodies stand.
  - Two bodies that are joined with `touch: false` pass through each other. Everything else still meets both. At most 4,096 bodies hang together like that, fixed ones included, so make a town of many fixed bodies.
  - Joints go with their bodies. `change_body` keeps them where they are and names those it had to give up. What a cut leaves in the air is up to the caller.
  - `World::joint(id)` says in `held` how hard a joint with a strength held in the last step in which it was awake. Nothing breaks by itself: that is up to the caller.
  - A light thing that carries a heavy one shakes or stretches. Wheels of 30 kg carried 400 kg here. Beside a chain, put one rope from end to end.
  - What is joined to a body that `move_kinematic` moves never sleeps.
- `add_where_free` and `add_character_where_free` refuse what would be more than 3 cm deep in something solid, or more than a third of its thinnest side. Meshes and height maps count as ground: they aren't asked themselves, but other things are checked against them.
- A sleeping body reports no contacts. Waking up doesn't count as a new contact.
- Projectiles and debris ignore each other. Sensors notice hulls, props and projectiles, but a fast ball can skip through a thin sensor: Jolt doesn't sweep against them.
- Forces and impulses on static and kinematic bodies do nothing.
- `move_kinematic` needs a new target every step. A body without one stops.
- People who stand still are planted: they keep their spot in the space of the body under them, and go back to it after a nudge.
- **People who stand still rest** (`rest.rs`, `CharacterState::resting`): after half a second of standing firmly on the same body they are carried along with it, unasked and unsolved. Input, a push or hit, lost footing, a heel or jerk nobody can stand, and things that come close wake them, without a jump. Physics doesn't know about water: whoever does calls `PhysicsApi::wake_character`. Nobody rests on loose things, nor near a wall or door that moves differently from their ground.
- Someone put where there is less room than they need rests after two seconds, as deep in the wall as they are then. Awake they would shake there forever.
- A person's capsule tilts with the ship they are on, up to 34 degrees. `CharacterState` has no rotation, so drawing people upright is up to the renderer.
- Feet slip when the ground is suddenly 1.5 m/s faster than the person, such as a crate that is shot away under them.
- Loose things bump into a body with the person's own mass. Someone who stands still holds against light things, and is shoved along by heavy ones once they are 8 cm deep. Balls, rays and other people pass through them.
- Jolt rounds the edges of boxes by 5 cm. Something that touches a corner looks up to 37 mm deep in a sharp-edged picture of the crate.
- People climb steps of 0.3 m, shove loose things with 300 N, and keep the ship's speed when they jump.
- `CharacterInput::height` makes people stoop or crouch, the feet where they are. They only get up with 1 cm to spare above their head. Until then they stay as low as they are and keep trying.
- A ladder is a line on a body (`add_ladder`), not something physics finds in the shape. `CharacterInput::climb` takes hold of one within 0.6 m, climbs and gets off at the ends; `None` lets go, and jumping in the same step leaps off. Someone who lost a ladder has to let go before they can grab one again. A tight hatch needs a stoop: people don't duck by themselves.
- People get off at the top onto a floor in front of them that belongs to the world or a ship and isn't steeper than 50 degrees. A loose crate or raft (`Layer::Prop`) is no floor. Ladders may lean over the climber by up to 20 degrees. To get up from a crouch on one of those, people first move further out, if there is room.
- `CharacterState::stride` says whether someone walks and how far. Ladders, slides and jumps don't count.
- `Stride::feet` has the last footprint of each foot: on which body, where and turned how, in that body's own space. A foot in the air also has the print it is on its way to. `Stride::footfalls` grows in the same step that a foot comes down. Nothing plays that yet: until legs are drawn from these feet, the sound of footsteps goes with the clip, which can be a quarter of a second off. Steps get longer with speed and height: `step_length`. Soles are laid on ground that rays find, so they fit on stairs and decks. Where a whole sole fits nowhere near, such as across a narrow beam, it lies where least of it hangs free. Someone who comes to rest may still put a foot beside them.
- Two ladders end to end don't connect: people stop 1 m below the top of the first, even if they overlap a little. Use one ladder, or a floor between them.
- Cargo of 2 t and more can push climbers through a wall or floor: 7 of 3,000 in the review. None with 20 or 200 kg.
- Ground steeper than 50 degrees makes people slide, with a friction of 0.6. Only `World` and `Hull` bodies do that, not loose things.
- People who step onto ground with another speed skid for a moment: their speed changes by at most 10 m/s2.
- **Known flaw:** someone in the air who is pressed against a wall that leans falls slowly. On a deck rolling 22 degrees the deck can sink 1 m below them meanwhile.
- A deck that `move_kinematic` moves, and what lies on it, is kept awake. Jolt would let anything slower than 3 cm/s sleep, which stops it for one step every two seconds. A deck that keeps the same target may sleep, and so may its cargo.
- Our copy of `oxijolt` lets us stop Jolt from merging the contacts with neighbouring parts of a `Shape::Compound`, or crates would rock for ever where the parts of a deck meet at an angle. That costs time with many crates on such bodies, not on meshes or height maps, and `World::with_merged_contacts` leaves it out. See [ADR-012](../../docs/decisions/ADR-012-carry-a-patched-oxijolt.md).
- Walls and ships keep people out, but not at any speed: the review saw people get through mesh walls from about 18.5 m/s and through moving hulls from 20. Doors, carts and lifts that the game moves (kinematic) push people like ships do, tested up to 8 m/s.
- A wall that is suddenly deep in someone lets them out by at most 0.15 m in a step. `CharacterState::velocity` doesn't show such pushes.
- People can be told to walk at up to 100 m/s; more is cut to that.
- People fall at 55 m/s at most, as skydivers do. Loose things have no air resistance and reach 500 m/s.
- No single body or person can make `World::step` fail for the others (`tests/one_for_all.rs`). Too many contacts in the whole world still can.
- `World::cast_ray` finds all hits and gives the first in a fixed order, so equal distances end the same after loading. That has a price on long rays: 2.5 to 12 µs over 400 m, 1.6 to 41 µs over 1 km through hills (measured in the review, on a cloud machine).
- Limits: 500 m/s, 47 rad/s, 10,000 t.

## Saving
`World::save` gives a whole world as text and `World::load` builds it again, also in another process. The first line has a version and a checksum. After it comes RON with every body, joint, person, ladder and contact. Files that are damaged, cut off, of another version or make no sense are refused with an error.

- **A loaded world goes on exactly**, unless joints in it pulled [beyond all sense](../../docs/specs/JOINTS.md#what-building-it-changed): bit for bit, on the same system, a processor of the same kind and maker, and with the same version of Jolt. `oxijolt` as published can't do that: its state only goes back into the world object that made it. Our patched copy gives out Jolt's bytes ([ADR-012](../../docs/decisions/ADR-012-carry-a-patched-oxijolt.md)), and `exact.rs` checks them before Jolt reads them, because Jolt doesn't. 170,000 randomly changed files with the checksum put right either loaded or were refused, and none crashed.
- Elsewhere those bytes are left out and the world goes on **nearly** the same: up to 0.7 m apart after 30 s among rolling crates. `Loaded::exact` says which it is.
- Save between two steps. Every step of 300 wild scenes with glancing shots, slow bending and bodies put elsewhere loads exactly, and so does every step of a mess of joints (`tests/joined.rs`).
- 100 crates and 10 people take 191 kB, and about 4 to 5 ms each to save and to load. Loading also takes time for bodies that are long gone: 80 ms after 250,000 cannonballs.
- **Static meshes and height maps aren't in the save**, only a checksum. `World::load` asks for each by the id of its body, and refuses if it is missing or has changed. A world on a map of 1 km at 1 m makes 45 kB and loads in 55 ms.

## Ground from a height map
`Shape::Ground(HeightGround)`: heights on a grid of square cells, for static bodies. The grid may be a rectangle, and can sit anywhere in a `Compound` beside other shapes. [`eng-assets`](../eng-assets/README.md) reads it from a picture. A long, narrow one takes as much memory as the square around it. `HeightGround::height` tells other code how high the ground is, within 0.01 mm of what a ray hits on test hills 3 m high. Jolt rounds heights to 1/65,000 of the map's range.

- **It is a surface.** Nothing holds up what gets below it or past its border. A ball from beyond the border can slip in underneath, so end the playable area before the map does.
- **Starting under it:** a person up to 0.4 m under comes up. From about 1 m they fall for ever. In between they may come up, fall, or hang there and count as grounded; on hills that was seen down to 1.2 m. So place people by `HeightGround::height`, never by guess.
- **Rocks in the same shape** have two limits. Past either, `add_body` refuses and says so; then make the rocks a body of their own.
  - Their number falls as the ground's longer side grows. With 500 crossings 3,000 rocks fit, with 1,000 to 2,000 crossings 500, with 4,000 crossings 100, and with 8,000 crossings 30.
  - Rocks move the shape's centre of mass, and nothing may be further than 2 km from that. A ground of 2.8 km with one rock 700 m from the middle is refused.
- **Crates on rocks** in the same shape as a ground may rock for ever where two parts meet at an angle. Rocks in a body of their own don't have that.
- **Maps side by side** need no special care: where four meet, with gaps of up to 20 mm, nobody fell or left the ground and none of 120 balls went through.
- **People** stand without drifting on slopes up to 45 degrees and can't climb 60. On hills of up to 35 degrees with 1 m cells they never leave the ground and lose at most 0.6 % of their way. Where two triangles meet, a single step can be up to a fifth longer or shorter, and the feet up to 2 cm off the ground.
- **Landing** ends at the surface, also after a fall of 200 m, on height maps, meshes and decks that roll and heave.
- **On decks that move hard** people can still be snapped up for a step: by up to 38 mm beside a steep slab in `tests/ground.rs`, and by 130 mm in a harsher random scene, with a deck tilting up to 25 degrees and driving through walls and people.
- **On sharp ground** feet can still move a few centimetres up or down in a single step. A camera should smooth its height.
- **Fast things:** swept balls hold at 499 m/s, and 20 kg crates that aren't swept at 100 m/s, also on edges, corners and next to the border.
- **Size:** at most 3.9 km wide, with points at least 1 cm apart. `cargo bench -p eng-physics --bench ground` on one cloud core:

| Map | Points | Build | Memory in Jolt, about |
|---|---|---|---|
| 1 km at 1 m | 1 million | 40 ms | 11 MB |
| 1 km at 0.5 m | 4 million | 160 ms | 29 MB |
| 3.9 km at 1 m | 15 million | 0.6 s | 57 MB |
| 1 km at 0.25 m | 16 million | 0.6 s | 69 MB |

A step with 100 crates and 10 people on it takes 1.1 to 1.4 ms on all but the last, which takes 2.2. Building stalls the game for longer than a frame from about 1 km at 1 m, so build larger maps while loading, or cut them into pieces.

## Tests
`cargo test -p eng-physics -- --nocapture` prints the measured numbers. Add `--ignored` for the 10-minute deck and the 5-minute voyages.

`tests/floating.rs` uses `eng-ocean` to float the test hull. The crates themselves don't know about each other.
