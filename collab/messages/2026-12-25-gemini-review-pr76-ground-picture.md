# Second reader: PR #76 (`m3/ground-picture`)

- **Commit read:** `4d70b6db6af3c3146620c190ca007a380d21c77c` (against `origin/main` `444cf29`)
- **What was run:** Python checks of `HeightGround::check`/`build` square-padding memory bounds, `GroundFile::read` decode-before-check footprint, and IEEE-754 `f32` quantization round-trips near `±1950 m`.

## Faults

1. **`HeightGround::check` has no maximum grid dimension, allowing a valid thin ground to attempt a 608 GB allocation in `HeightGround::build` (and breaking `GroundFile::write -> read`)** — `crates/eng-physics/src/ground.rs:70-92, 105-112` and `crates/eng-assets/src/ground.rs:28, 57-72` **(run)**.
   - The `MOST = 8192` guard exists only in `GroundFile::read` (`eng-assets/src/ground.rs:28`), not in `HeightGround::check` or `GroundFile::write`.
   - **Input:** `HeightGround { columns: 390_001, rows: 4, spacing: 0.01, heights: vec![0.0; 1_560_004] }` (`half = [1950.0, 0.015] <= 1950.0`, only `6.24 MB` of heights) passes `HeightGround::check()`. Calling `HeightGround::build()` computes `side = 390_001` and attempts to allocate `390_001^2 * 4 B = 608.40 GB` for `square` (instant OOM abort). Likewise, `GroundFile::write` succeeds on an `8193 x 4` (`spacing = 0.2`) ground and produces a PNG that `GroundFile::read` immediately rejects (`at most 8192`).

2. **`GroundFile::read` unpacks up to 402 MB of pixels before checking `spacing` or total width (`3.9 km`), and `AssetManifest::check` never validates `ground.spacing`** — `crates/eng-assets/src/ground.rs:36-52` and `crates/eng-assets/src/check.rs:24-30` **(run)**.
   - `AssetManifest::check` validates `file`, `pose`, and `low < high`, but omits `ground.spacing`. `GroundFile::read` checks only `columns.max(rows) <= 8192` before calling `image::open(&path)` and building `heights`, deferring `spacing`/`REACH`/`< 4` checks until `ground.check()` on line 52.
   - **Input:** A manifest referencing an `8192 x 8192` L16 PNG with `spacing: 1.0` (`half = 4095.5 m > 1950 m`) or `spacing: 0.0` passes `AssetManifest::check()` and `MOST`, decodes `134.2 MB` of `Luma<u16>` + `268.4 MB` of `Vec<f32>` (`402.7 MB`), and only then rejects it. Checking `columns >= 4`, `rows >= 4`, `spacing >= 0.01`, and `half <= 1950` right after `image_dimensions` avoids unpacking invalid files.

3. **Public `GroundFile::read` skips `low < high` / finiteness checks, and `GroundFile::write` skips path / `pose` checks** — `crates/eng-assets/src/ground.rs:32-54, 57-72` **(only read)**.
   - Direct callers to `GroundFile::read` (without going through `AssetManifest::load`) can pass `low: 20.0, high: 5.0` or `low: 5.0, high: 5.0`; `read` silently returns inverted or flattened heights that pass `ground.check()`.
   - Direct callers to `GroundFile::write(&ground, bad_pose, &manifest, "../outside.png")` write outside the manifest directory and return a `GroundFile` that `AssetManifest::check()` refuses.

## Checked and found solid
- `GroundFile::write -> read` `f32` quantization never rounds a valid `<= 1950.0 m` height above `REACH = 1950.0 m`, even when `high` is bumped to `low + 1.0` (`1/65535 < 0.5 * ulp(1950.0)`) **(run)**.
- `shapes.rs:47-58` (`ground_mesh`), `eng-physics/src/ground.rs:48-65` (`height`), and `build`'s `f32::MAX` hole-padding agree on row-major `z * columns + x` indexing, cell diagonals, and +Y triangle winding **(only read)**.
- Workspace `image` dependency enables only `features = ["png"]` (`default-features = false`), blocking non-PNG decoders **(only read)**.
