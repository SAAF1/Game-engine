# Pre-PR Review: `m3/g3-ties` @ `6a6b45e5f6f5a78d40c462a596d0520383036b9d`

Pre-PR second-reader pass of `origin/m3/g3-ties` (over `origin/m3/g3-save-physics`) before opening a PR.

## Faults

1. **System `std::f64::acos` is still called in physics despite commit `0c9b106` ("Physics uses no sine of the system")** — `crates/eng-physics/src/character.rs:289`, `crates/eng-physics/src/world.rs:292`, `Cargo.toml:32` **(only read)**
   - `Cargo.toml:32` builds `glam = { version = "0.33", features = ["f64", "serde"] }` without `libm`, so `DVec3::angle_between` and `DQuat::angle_between` call host `std::f64::acos`, which differs by 1 ULP across glibc/macOS/Windows libm.
   - Failing inputs: right above the `libm::sincos` fix at `character.rs:295`, `character.rs:289` calls `mast.angle_between(DVec3::Y) <= MAX_LEAN` (a ship leaning right at `MAX_LEAN` can branch differently across OSes); `world.rs:292` calls `now.rotation.angle_between(target.rotation) < ARRIVED` (a kinematic body right at `ARRIVED` can toggle `held` / sleep differently across platforms). Replace both with dot-product cosine thresholds (`mast.y >= libm::cos(MAX_LEAN)` and `now.rotation.dot(target.rotation).abs() >= libm::cos(ARRIVED / 2.0)`), or enable `glam`'s `libm` feature.

2. **`exact::Reader::character` leaves `mGroundPosition` and `mUp` unvalidated against the readable character save** — `crates/eng-physics/src/exact.rs:238-256` **(only read)**
   - Commit `e9d3f8d` added `(self.point()?.distance(feet) < SAME_PLACE)` on line 244, catching a tampered character position (`mPosition`), but line 242 (`mGroundPosition`) still only checks `FARTHEST` (`±10,000 m`) and line 255 (`mUp`) only checks unit length, not agreement with `who.up`.
   - Failing input: a save whose `exact` blob disagrees with the readable character on `mUp` (e.g., flipped `-Y`) or places `mGroundPosition` 5 km from `feet` passes `World::load` silently.

3. **Inherits `m3/g3-save-physics`'s `MAX_SHAPE_EXTENT` (`2000 m`) failure on large compounds/heightfields** — `crates/eng-physics/src/exact.rs:124` **(only read)**
   - Noted in PR #86's review (`2026-12-25-gemini-review-pr86-g3-save-physics.md`): saving and restoring any world containing a `HeightGround` or `Box` whose extent exceeds `2000 m` still fails `World::load` on this base.

## Solid
- `character.rs:711` (`cast_shape_all`) and `climbing.rs:205` (`cast_ray_all`) cleanly switch to `oxijolt`'s deterministically sorted `AllHit` queries; `climbing.rs:66,129` replace `f64::hypot` with `libm::hypot`.
