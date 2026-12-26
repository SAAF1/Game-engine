# Second reader: PR #99 (`m2/train-1`)

- **Commit read:** `d303d6c709789636a8d80b5ceb75c60b6a5972a9` (against `origin/main` `a1780f1`)
- **What was run:** Audited all 10 merged branches and every conflict-resolution merge commit (`1459e0a`, `05a8aa0`, `5c0e6dc`, `c1f1284`, `59c154e`, `d43a6af`, `37e82e2`, `87500b0`), counted `tools/cooker/test/` tests (`45`), and ran Python reproductions of `FakeSim::step` stride tracking and `exact::known_parts` extent limits.

## Faults

1. **Cross-PR regression (`m1/person-facing` x `m2/l8a-living-water`): `FakeSim::step` updates `StrideCounter` using the previous tick's feet and hull poses, lagging walk start and dropping the last step's distance** — `crates/eng-sim/src/fake.rs:135-146, 170-171` **(run)**.
   - Lines 135 and 144 read `hull = self.floor()` and `feet = self.frame.characters[i].value.position` *before* `self.ticks += 1` and `self.build_frame()` on lines 170–171, even though `self.walked[i]` already advanced on line 142.
   - **Input:** Walking at `1.5 m/s` for `1.0 s` (`60` ticks) then stopping at tick `60`: `stride.walking` starts 1 tick late, and on tick `60` (`walk = 0`) the last step's motion is discarded, yielding `stride.distance = 1.475 m` instead of `1.500 m` (losing 1 tick of stride every start/stop). Calling `strides[i].step` after `build_frame()` (with updated `hull` and `feet`) fixes it.

2. **Cross-PR contradiction (`m1/done` x `m2/l11d-coast` + `m2/l11e-ship-look` + `m2/l8a-living-water` + physics PRs): `M1-GATE-TABLE.md` is stale inside the very train that merges it** — `docs/specs/M1-GATE-TABLE.md:3, 11-20` **(run)**.
   - Line 11 claims **`37 of 37 cooker tests`**, while `m2/l11d-coast` and `m2/l11e-ship-look` in this same PR expand `tools/cooker/test/` to **`45` tests** (`shore.test.mjs` + additions to `parts`, `rig`, and `surfaces` tests).
   - Line 3 cites `30e9773` (admitting gates 4 and 6–8 are due again), yet this PR also merges `m2/l8a-living-water` (modifying `water.wesl`, `mirror.rs`, `mod.rs` — Gates 5 and 9) and `g3-save-physics` + `P9-blows-2` (modifying `world.rs`, `contacts.rs`, `character.rs`, `vendor/oxijolt`).

3. **Cross-PR gap (`m3/g3-save-physics` x `m3/P9-blows-2`): `World::load` trusts `saved.contacts` without checking sortedness/order required by `Contacts::goes_on`'s binary search, and inherits PR #86's `known_parts` 2000 m box crash** — `crates/eng-physics/src/save.rs:394`, `crates/eng-physics/src/contacts.rs:179-187`, `crates/eng-physics/src/exact.rs:124` **(run)**.
   - `P9-blows-2` added `Contacts::goes_on`, which binary-searches `self.list` via `partition_point(|last| [last.a.0, last.b.0] < ids)` assuming `a <= b` and sorted order; `save.rs:394` assigns `self.contacts` verbatim without sorting or validating `BodyId`s.
   - Because PR #99 merges `m3/g3-save-physics` (`37e82e2`), it also inherits the `exact.rs:124` `World::load` error whenever a `Shape::Compound` touches a valid `HeightGround` with `(cols + rows) * spacing / 2 + highest >= 1999 m` (e.g. `201x201` at `10 m` -> `2011 m > MAX_SHAPE_EXTENT = 2000 m`).

## Checked and found solid
- `look.rs:123, 151, 213` switching from `SceneData` to `Option<Res<WaterChecks>>` aligns cleanly with `eng-bevy/src/lib.rs:51` disabling `WaterPlugin` when `data.sea.is_none()`, so both scenario-based and standalone land apps get grass albedo and `BELOW_LAND = 200.0` **(only read)**.
- `play.rs:124-128` (`interpolate` on `strides`) and `d303d6c` (`pair.bodies` fix in `contacts.rs:124`) resolved the `g3-save-physics`/`P9-blows-2`/`l8a-living-water` merge conflicts cleanly **(only read)**.
- `facing.rs:65-72` (`turn`) uses the right-handed Y-up rotation sign and handles exact `180°` turns cleanly **(only read)**.
