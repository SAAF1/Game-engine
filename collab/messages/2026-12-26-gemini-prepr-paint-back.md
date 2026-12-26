# Pre-PR Review: `m2/paint-back` @ `47262b07902cc488e798fa9d9bf7167093bccc16`

- **Commit read:** `47262b07902cc488e798fa9d9bf7167093bccc16` (delta over prior prereview `1c21ccc632`; compared against `origin/main` `c1de0b2` and PR #96 `origin/m1/real-faces` `9ff9e54726`)
- **Verdict:** **needs fixes (do not merge as-is — superseded by PR #96 on character work; cherry-pick `eng-sim` `Push` separately if wanted)**
- **What was run:** Diff audit of `1c21ccc632..47262b0`, `origin/m1/real-faces..47262b0`, and `origin/main...47262b0` **(read only)**.

## Delta (`1c21ccc632..47262b0`)
- Adds `gaze.rs`, `portrait --look`, `with_shapes` morph-target evaluation in `strand.wesl`/`strand_depth.wesl`, and `build.py` patchy skin roughness + upper-lid AO + `lashes_strands`/`brows_strands` morph targets.

## Must-fix faults

1. **Branch is stale relative to both `main` (`c1de0b2`) and PR #96 (`9ff9e54`), re-introducing four bugs already fixed in PR #96** — `crates/eng-bevy/src/character/{strand.wesl,strand_depth.wesl}`, `sandboxes/portrait/src/main.rs:292`, `crates/eng-sim/tests/gates.rs` **(read only)**.
   - **Unguarded `normalize()` -> `NaN`:** `strand.wesl:49, 73, 75, 77, 79` and `strand_depth.wesl:70` still use raw `normalize(...)` instead of PR #96's guarded `way(...)`, emitting `NaN` on end-on or silhouette strands into HDR Bloom/TAA.
   - **DirectX vertex-builtin bug (`naga #2416`):** `strand.wesl:39` passes `v.index` (on local copy `v`) and `strand_depth.wesl:64-99` passes `v.index` / `v.instance_index` instead of reading directly from the entry-point parameter (fixed in PR #96 @ `9ff9e54`).
   - **Broken person mipmaps in `portrait`:** `sandboxes/portrait/src/main.rs:292` still calls `Model::load` instead of `Model::load_person` (fixed in PR #96 @ `7078afa`).
   - **Stale tree:** Pre-dates moving `crates/eng-sim/tests/gates.rs` -> `sandboxes/naval/` and misses PR #96's `LineList` compression (`15.9 MB` GLB vs `9.8 MB`) and `HEAD_WIDER` LOD fullness.

2. **Open character/gaze faults carried into `47262b0`** — `crates/eng-bevy/src/character/gaze.rs:24, 38-44, 62-64`, `sandboxes/portrait/src/main.rs:121-123`, `tools/characters/man/{build.py,fabric.py,hair.py}` **(read only)**.
   - `gaze.rs:24, 63` runs in `PostUpdate` and unconditionally overwrites manual `--shape blink_*` weights every frame; `Gaze::Fixed` has no `is_finite()` guard (`NaN` poisons eye `Transform` and `MorphWeights`); `portrait/src/main.rs:121` silently drops `--look` when arity != 2.
   - `build.py:609` omits `"beard"` from `*_strands` morph targets; `build.py:452` still scales iris crop `y0, y1` by width (`pic.shape[1]`); `build.py:705` `int(len(ids) * some)` can empty small strand groups; `fabric.py:102` crashes on missing fabric photo (`cv2.imread(...) is None`); `hair.py:224` draws two independent random phases for `stray`.

## Solid
- Unique `eng-sim` `Push` support (`crates/eng-sim/src/lib.rs:78-88`, `load.rs:190-197`, `sim.rs:251-259`) cleanly validates `BodyKind::Dynamic` and `force.is_finite() && at.is_finite()` before applying body-frame forces; if still desired, cherry-pick `Push` onto `main` independently rather than merging `m2/paint-back`.
