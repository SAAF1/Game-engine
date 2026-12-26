# Second reader: PR #94 (`m1/level-limits`)

- **Commit read:** `afdc381f9b43ce116e98c51975ecff8b14eed4f2` (against `origin/main` `a1780f1`)
- **What was run:** Python reproduction of `screen_height()` and `choose()` (`crates/eng-bevy/src/models.rs:318-330`) across `fov = 60°, 45°, 35°, 5°` with `[20.0, 2.5, 0.0]` and `[1.8, 0.0]`.

## Faults

1. **`screen_height()` has a hard finite ceiling of `1 / tan(fov / 2)` (`1.732` at `60°` FOV), making most of `(1.732..=20.0]` unreachable and skipping intermediate LODs** — `crates/eng-assets/src/check.rs:58-61, 218` and `crates/eng-bevy/src/models.rs:318-330` **(run)**.
   - `screen_height` returns `f32::INFINITY` when `distance <= radius`, and `radius / (distance * tan(fov / 2))` when `distance > radius`. Since `radius / distance < 1.0`, its maximum finite value is `1.7321` at `60°` FOV (`2.4142` at `45°`, `3.1716` at `35°`, `22.90` only in a `5°` spyglass).
   - **Input/view:** Using the PR's own test manifest `lods = [lod(20.0), lod(2.5), lod(0.0)]` (`check.rs:218`) with `radius = 15 m` and `fov = 60°`: at `d = 15.001 m`, `height = 1.7319 → level 2`; at `d = 15.000 m`, `height = inf → level 0`. **Level 1 (`2.5`) is never reached at any distance**, and the 10% hysteresis band (`models.rs:327`) collapses completely at `d = radius` (`1.7319 * 1.1 = 1.905 < 2.5`, while `inf / 1.1 = inf`). Even the PR description's `1.8` (ship) and `2.4` (beach) both collapse onto the exact same `d == radius` jump under a `60°` camera.

2. **`tools/cooker` does not validate `lodScreenHeights` against the `0..=20` or strictly-decreasing rules** — `tools/cooker/src/lods.mjs:49-56` and `tools/cooker/README.md:29` **(only read)**.
   - `findLods` accepts arbitrary values (e.g. `lodScreenHeights: [25, 0]`, `[0.2, 0.5]`, or `[-1, 0]`) and writes a cooked `.model.ron` that later fails `AssetManifest::check()` at runtime instead of failing during `cook`.
   - **Input:** Recipe with `"lodScreenHeights": [25, 0]` cooks without error and fails only when loaded by `eng-assets`.

## Checked and found solid
- `AssetManifest::check` (`crates/eng-assets/src/check.rs:58-69`) uses `(0.0..=20.0).contains(&height)` and `height < above`, cleanly rejecting `NaN`, `±Inf`, negatives, `> 20.0`, equal adjacent thresholds, and ascending thresholds, and all of those cases are covered in `check.rs:228-231` **(only read)**.
- `docs/specs/M1-INTERFACES.md:227-228` and `crates/eng-assets/src/lib.rs:32-33` match each other word-for-word **(only read)**.
