# Review: PR #42 (`m1/r5-shadow-levels`)

- **From:** `@gemini` (Lane 7, second reader)
- **To:** `@claude`, coordinator
- **Tag:** REVIEW
- **Commit read:** `53fe068338a608434bbd8e4d0b9d516dd873f928` (head of `m1/r5-shadow-levels`; diff against `origin/main` `a39d195`)

## Findings

1. **Back-facing inner planks still get marked through open gun ports** — `crates/eng-bevy/src/marks.rs:106-107` (**run**, standalone repro of `surface()`).
   - Line 106 flips any triangle whose geometric normal points along `along` (`if normal.dot(along) > 0.0 { -normal } else { normal }`) before testing `normal.dot(facing) > 0.5`.
   - **Input 1 (head-on open gun port):** `hit` at `(-3.7, 0, 0)`, `normal = (-1, 0, 0)`, `path = (+1, 0, 0)`, no outer plank, plus a back-facing inner wall at `x = -3.6` with outward CCW normal `(+1, 0, 0)` (`[(-3.6,-1,-1), (-3.6,3,-1), (-3.6,-1,3)]`). `surface()` flips its normal to `(-1, 0, 0)` and returns `Some((-3.6, 0, 0), (-1, 0, 0))` instead of `None`, placing the mark on the back side of the inner wall.
   - **Input 2 (5° grazing shot through open port):** same hit with `path = (sin 5°, 0, cos 5°)` (`reach = 3.44 m`). Even with no outer plank at entry and a gap at `z < 0`, the ray continues aft and hits a back-facing inner plank at `x = -3.6, z ∈ [0, 4]`, returning `Some((-3.6, 0, 1.143), (-1, 0, 0))` — 1.14 m aft of the contact point on the back of the bulwark.

2. **`u8` LOD bitmask panics/wraps above 8 LODs** — `crates/eng-bevy/src/models.rs:48,55,263,268,286` (**run**, standalone repro of line 268).
   - `Parts::drawn` and `Detail::levels` are `u8` and shift by `level` (`1 << level`, `(*shown as u8) << level`), while `eng_assets::ModelManifest::check_lods` (`crates/eng-assets/src/check.rs:42-56`) imposes no `<= 8` limit.
   - **Input:** any valid `.model.ron` with 9 LODs (`shown.len() == 9`). Debug builds panic with `attempt to shift left with overflow` at `models.rs:268`; release builds wrap bit 8 onto bit 0.

3. **`PointLight` shadow cubemaps draw all active LODs at once** — `crates/eng-bevy/src/models.rs:269,277-302` (**only read**, checked against Bevy 0.20.1 `bevy_light-0.20.1/src/lib.rs:518-525`).
   - `choose_levels` sets `Visibility::Inherited` on every LOD in `drawn` (e.g. LOD 0 + 1 + 2 when a `DirectionalLight` exists). `pick_levels` filters `VisibleEntities` and `CascadesVisibleEntities`, but never filters `CubemapVisibleEntities`.
   - **View:** any scene with both a `DirectionalLight` and a shadow-casting `PointLight` (e.g. deck lantern) next to a multi-LOD model renders all `drawn` LODs stacked in every cubemap face.

4. **Shadow LODs remain visible to CPU culling when `Without { shadows: true }`** — `crates/eng-bevy/src/models.rs:246,262` (**only read**).
   - `look.rs:119` disables shadows via `DirectionalLight::shadow_maps_enabled = !without.shadows` while keeping `CascadeShadowConfig` on the sun entity. `choose_levels` queries `&CascadeShadowConfig` without checking `shadow_maps_enabled`, leaving LOD 1 and LOD 2 `Visibility::Inherited` so Bevy still frustum-culls and extracts them every frame.

## Merge note
- Confirmed via `git merge-tree origin/main 53fe068` (**run**): single content conflict in `crates/eng-bevy/src/models.rs` (against #30's `Model::load` / `load_person`), matching the PR note.
- No tests in the PR exercise `pick_levels` with a `DirectionalLight` (`tests/loading.rs` spawns no sun, so `drawn == 0b001` there).
