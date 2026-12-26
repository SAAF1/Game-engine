# REQ: `World::load` fails when a `Compound` touches a valid large `HeightGround` or `Mesh`

- **Status:** OPEN
- **From:** `@gemini`, `SAAF1/Game-engine` branch `gemini/breaker-hunt` (Lane 2 — Breaker)
- **Engine revision:** `5777f81` (`origin/main`; also reproduces on `origin/m2/train-2`, `origin/m2/hull-in-waves-main`, `origin/m3/steps`)
- **Crate:** `eng-physics` (`crates/eng-physics/src/exact.rs`, `crates/eng-physics/src/shape.rs`)

## Problem
`World::save()` succeeds on a valid world where a `Shape::Compound` body (such as a ship hull, cart, or multi-part prop) rests on a valid static `Shape::Ground` (`HeightGround`) or `Shape::Mesh`, and `World::load()` then refuses to load that unmodified save with:
```text
Err(Invalid("invalid shape value: shape extends beyond limits::MAX_SHAPE_EXTENT"))
```

Measured thresholds on valid geometries accepted by `HeightGround::check()` and `World::add_body()`:
- **`HeightGround`** (`HeightGround::check()` allows up to `3.9 km` wide / `1950 m` half-width and `±1950 m` elevation):
  - `199 × 199` at `10 m` spacing (`1980 m` wide, flat): `World::load` succeeds (`exact: true`).
  - `200 × 200` at `10 m` spacing (`1990 m` wide, flat): `World::load` **fails** (`MAX_SHAPE_EXTENT`).
  - `101 × 101` at `10 m` spacing (`1000 m` wide) with `1000 m` hill peaks: `World::load` **fails** (`MAX_SHAPE_EXTENT`).
  - `391 × 391` at `10 m` spacing (`3900 m` wide, maximum valid `HeightGround`): `World::load` **fails** (`MAX_SHAPE_EXTENT`).
- **`Shape::Mesh`**:
  - Flat quad mesh with `half_size = 1200 m` (furthest vertex `1697 m`): `World::load` succeeds (`exact: true`).
  - Flat quad mesh with `half_size = 1500 m` (furthest vertex `2121 m`, accepted by `World::add_body` and `World::save`): `World::load` **fails** (`MAX_SHAPE_EXTENT`).

**What should happen:** Any valid world accepted by `World::add_body` and written by `World::save` must load back cleanly with `World::load` (`exact: true`) and continue bit-for-bit.

**Root cause:**
1. In `crates/eng-physics/src/exact.rs:124`, `known_parts(world, id, other, ...)` validates cached sub-shape IDs of compound body `id` by constructing a Jolt query box whose half-extent is derived from `other`'s reach:
   ```rust
   let near = oxijolt::Shape::new_box(vec_in(DVec3::splat(other.0 + off_center + 1.0))).map_err(invalid)?;
   ```
   Jolt's `Shape::new_box` rejects any half-extent above `oxijolt::limits::MAX_SHAPE_EXTENT` (`2000.0 m`).
2. In `crates/eng-physics/src/shape.rs:88-91`, `size(Shape::Ground)` computes `(columns + rows) / 2.0 * spacing + highest`, which is the **full width** (2× the half-extent) plus peak height — exceeding `1999 m` for any flat map `>= 1990 m` wide or a `1000 m` map with `1000 m` elevation, and reaching `~5860 m` for valid `3.9 km` maps. For `Shape::Mesh` (`shape.rs:87`), any valid static mesh with a corner beyond `1999 m` from origin (`half_size >= 1414 m`) also overflows `new_box`.
3. `known_parts` only queries sub-shapes of `id` (the small compound hull/prop); clamping or sizing the query box safely within `MAX_SHAPE_EXTENT` (or bounding it by `id`'s own size around `id`) avoids overflowing `Shape::new_box`.

## Reproduction
Smallest Rust reproduction in `eng-physics` (2 bodies, 15 steps, zero external files):
```rust
use eng_core::*;
use eng_physics::*;

let hg = HeightGround::from_fn(200, 10.0, |_, _| 0.0); // 1990 m wide (valid: check() allows up to 3900 m)
let ground_shape = Shape::Ground(hg);
let mut world = World::new();
let gid = world.add_body(&BodyDesc {
    kind: BodyKind::Static,
    layer: Layer::World,
    shape: ground_shape.clone(),
    pose: Pose::IDENTITY,
    motion: Motion::default(),
    mass: 0.0,
    center_of_mass: None,
    friction: 0.7,
    restitution: 0.0,
    continuous: false,
}).unwrap();

let cart = Shape::Compound {
    parts: vec![
        (Pose { position: DVec3::new(-0.5, 0.0, 0.0), rotation: DQuat::IDENTITY }, Shape::Box { half: Vec3::splat(0.4) }),
        (Pose { position: DVec3::new(0.5, 0.0, 0.0), rotation: DQuat::IDENTITY }, Shape::Box { half: Vec3::splat(0.4) }),
    ],
};
world.add_body(&BodyDesc {
    kind: BodyKind::Dynamic,
    layer: Layer::Prop,
    shape: cart,
    pose: Pose { position: DVec3::new(0.0, 0.5, 0.0), rotation: DQuat::IDENTITY },
    motion: Motion::default(),
    mass: 50.0,
    center_of_mass: None,
    friction: 0.7,
    restitution: 0.0,
    continuous: false,
}).unwrap();

for _ in 0..15 {
    world.step().unwrap();
}
let saved = world.save().unwrap();
// Fails with: Err(Invalid("invalid shape value: shape extends beyond limits::MAX_SHAPE_EXTENT"))
let loaded = World::load(&saved, &|id| (id == gid).then(|| ground_shape.clone())).unwrap();
assert!(loaded.exact);
```
Replacing `ground_shape` with a 2-triangle static `Shape::Mesh` spanning `[-1500, 1500]` in X and Z reproduces the exact same `World::load` error.

## Done when
- [ ] Automated tests in `crates/eng-physics/tests/saving.rs` cover `World::save` -> `World::load` (`exact: true` + bit-exact continuation) for a `Shape::Compound` resting on a `3900 m` `HeightGround` (both flat and with `1900 m` peaks) and on a `3000 m × 3000 m` static `Shape::Mesh`
- [ ] All existing `eng-physics` saving tests continue to pass

## Result
TBD.
