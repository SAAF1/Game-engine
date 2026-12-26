# Pre-PR Review: `m2/l11g-ground` @ `9e895e562edd0d0c241a95daae707c54673d46c3`

- **Commit read:** `9e895e562edd0d0c241a95daae707c54673d46c3` (against `origin/main` `c1de0b2`)
- **Verdict:** **needs fixes**
- **What was run:** Code-only read of all 8 changed files against `crates/eng-assets/src/ground.rs`, `crates/eng-physics/src/ground.rs`, and `crates/eng-bevy/src/water/{shore,film}.rs` **(read only)**.

## Must-fix faults

1. **`readGround` omits `eng-assets`/`eng-physics` dimension, spacing, and reach limits and accepts `spacing: Infinity`** — `tools/cooker/src/cook.mjs:122-134` **(read only)**.
   - Comment states it "checks what the engine would refuse", yet `readGround` skips four limits enforced by `crates/eng-assets/src/ground.rs:28-35` and `crates/eng-physics/src/ground.rs:84-94`: `width >= 4 && height >= 4`, `Math.max(width, height) <= 8192`, `spacing >= 0.01`, and `((Math.max(width, height) - 1) * spacing) / 2 <= 1950`.
   - Line 129 checks `!(ground.spacing > 0)` without putting `ground.spacing` inside `.every(Number.isFinite)`, so `spacing: Infinity` passes. Line 126 calls `Object.keys(ground)` without checking `ground && typeof ground === 'object'`, throwing an unhandled `TypeError` instead of `CookError` on `"ground": 123`.

2. **`protect()` does not protect `recipe.ground.file`, and there are zero `cook()` tests for `recipe.ground`** — `tools/cooker/src/cook.mjs:140-150, 213, 253` and `tools/cooker/test/shore.test.mjs:104-120` **(read only)**.
   - `protect(path, source)` only guards against `realpathSync(source)` (the `.glb`) and returns `ours = true` for every non-`.glb`, non-`.ron` file, so cooking into a directory with an existing hand-authored `.png` silently overwrites it.
   - `shore.test.mjs` calls `cook()` on `beach` and `boathouse` but never on `shore`, leaving `readGround`, `manifestText(..., ground)`, and negative validation cases completely untested.

3. **`groundPicture` breaks on non-integer grid divisions or flat terrain, and `drawn(x, z)` still returns `-Infinity` at `z >= 260`** — `tools/cooker/make-shore.mjs:116, 574-582` **(read only)**.
   - Line 575 computes `columns = (x1 - x0) / spacing + 1` without rounding/checking integrality (e.g. `groundPicture(0.3)` passes fractional `width`/`height` to `sharp`).
   - Lines 578-579 compute `(y - low) / (high - low)` with no `high === low` guard (`0/0 -> NaN -> 0`; compare `GroundFile::write` in `crates/eng-assets/src/ground.rs:70`, which uses `high.max(low + 1.0)`).
   - Line 116 `drawn(x, z)` still returns `-Infinity` for `z >= 260` (only masked inside `groundPicture` via `clamp(..., z1 - 0.01)`).

4. **Integration warning with `main` (`c1de0b2` L8b water): `shore.ground.png` expands to 1.43M triangles on `Floor::new` startup** — `tools/cooker/make-shore.mjs:574-576`, `tools/cooker/shore.scenario.ron:7-9`, and `crates/eng-bevy/src/water/shore.rs:78-84, 170-177` **(read only)**.
   - `groundPicture(0.5)` builds a `689 × 1041` heightfield (`717,249` vertices, `1,431,040` triangles). Because `shore` is `Static + World`, `water/shore.rs:82` converts the entire `Shape::Ground` into a 1.43M-triangle Bevy `Mesh` and `Vec<[DVec3; 3]>` (~103 MB) synchronously at load time just to filter the narrow waterline strip; `water/shore.rs` should sample `HeightGround` directly instead of triangulating the full island.

## Solid
- `manifest.mjs:49` emits `ground: (file, spacing, low, high, pose)` matching `crates/eng-assets/src/ground.rs:14-25` (`#[serde(deny_unknown_fields)]`) and `AssetManifest::load` cleanly merges `ground` into `colliders`.
- `make-shore.mjs:120` memoizing `net.at(rows[i], ZS[j])` cleanly speeds up sampling `717k` grid points.
