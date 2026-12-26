# Second reader: PR #86 (`m3/g3-save-physics`)

- **Commit read:** `f5a4d7e1cd766163dd562a6a8d8c592fdd5952f3` (against `origin/main` `a1780f1`)
- **What was run:** Python checks of `shape::size` against `oxijolt::limits::MAX_SHAPE_EXTENT (2000.0)` for valid `HeightGround` and `Box` shapes in `exact::known_parts`, plus full read of `save.rs`, `exact.rs`, `shape.rs`, `world.rs`, `character.rs`, and `vendor/oxijolt.patch`.

## Faults

1. **`exact::known_parts` fails `World::load` with `PhysicsError::Invalid` on valid saves whenever a `Compound`/`Mesh`/`Ground` body touches a large valid `HeightGround` or `Box`** — `crates/eng-physics/src/exact.rs:88, 124` and `crates/eng-physics/src/shape.rs:76-92` **(run)**.
   - `known_parts` builds a query box via `oxijolt::Shape::new_box(vec_in(DVec3::splat(other.0 + off_center + 1.0)))`, which rejects any half-extent `> MAX_SHAPE_EXTENT = 2000.0` (`vendor/oxijolt/src/limits.rs:49`, `shape.rs:548-562`), propagating `Err` out of `World::load` instead of even falling back to `exact: false`.
   - **Input 1:** A `Shape::Compound` (e.g. a ship hull aground) resting on a valid `HeightGround { columns: 201, rows: 201, spacing: 10.0, heights: vec![0.0; 40401] }` (`half = 1000.0 m <= 1950.0 m`): `shape::size` computes `(201 + 201) / 2 * 10 = 2010.0 m`, so `new_box` gets `2011.0 m > 2000.0 m` and refuses to load its own valid save.
   - **Input 2:** Any `Shape::Compound` touching a valid `Shape::Box { half: Vec3::splat(1200.0) }` (`1200 <= 2000`): `half.length() = 2078.46 m`, so `new_box` gets `2079.46 m > 2000.0 m` and fails `World::load`.

2. **`shape::ground_checksum` misses static `Shape::Compound` bodies that contain a `Shape::Mesh`, dumping full triangle meshes into every save** — `crates/eng-physics/src/shape.rs:98-108` and `crates/eng-physics/src/ground.rs:28-34` **(only read)**.
   - Line 105 checks `matches!(desc.shape, Shape::Mesh { .. }) || desc.shape.has_ground()`, and `has_ground()` recurses only for `Shape::Ground`.
   - **Input:** A static `Shape::Compound` combining a large `Shape::Mesh` (island/dock/house) with a `Shape::Box` collider gets `ground = None`, so `Body::new` keeps the mesh in memory and `World::save` serializes every vertex and triangle into every quick-save text file.

3. **Non-exact loads (`exact: false`) place a leaning character's solid body upright (`+Y`) instead of along `who.up`, and `save()` accepts a character whose `solid` centre exceeds `MAX_POSITION`** — `crates/eng-physics/src/save.rs:238, 339, 409-413` and `crates/eng-physics/src/character.rs:213-225` **(only read)**.
   - `Character::create_solid` places `who.solid` at `desc.position + DVec3::Y * height / 2.0` with zero velocity, and when `exact == false` (cross-CPU/OS load), `save.rs:410-412` only calls `who.refresh`, leaving `solid` offset from a tilted hull (`up != Y`) until the next step.
   - **Input:** A character with feet at `y = MAX_POSITION - 0.5` passes `check_place` in `World::save()` (`save.rs:238`), then fails `Character::create_solid` (`y + 0.9 > MAX_POSITION`) on `World::load()`.

## Checked and found solid
- `vendor/oxijolt/src/body/access.rs:244` removes destroyed bodies from `pending_cache_invalidations`, so `exact.rs:80` (`state.renewed` all in `there`) won't falsely reject saves after body removal **(only read)**.
- `Places::rebuild` (`save.rs:143-184`) reproduces Jolt's LIFO free-list order and 256-reuse sequence wrapping cleanly, including destroyed `footing`/`hold` body IDs **(only read)**.
- `exact::Reader` (`exact.rs:194-256`) bounds body counts, motion types, finiteness, and `contact` sub-shape pairs before entering `unsafe { world.import_state(..) }` **(only read)**.
