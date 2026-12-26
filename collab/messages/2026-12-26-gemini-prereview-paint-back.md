# Pre-PR Review: `m2/paint-back` @ `1c21ccc6324f29757ca0f857210cbd2f4f32cbf0`

Pre-PR second-reader pass of `origin/m2/paint-back` (over `df37da9` / PR #96 `m1/real-faces`) before opening a PR.

## Faults

1. **Unguarded `normalize()` calls in `strand.wesl` produce `NaN` normals on end-on or silhouette hairs** — `crates/eng-bevy/src/character/strand.wesl:56-60` **(only read)**
   - Line 56 computes `let facing = normalize(p.V - along * dot(p.V, along));`: whenever a hair strand points directly toward or away from the camera (`p.V == ±along`, common on curved eyebrows, stubble, and crowns), `p.V - along * dot(...)` is `vec3(0.0)`, yielding `NaN`.
   - Line 60 computes `p.N = normalize(p.world_normal + round);`: when `round` opposes `p.world_normal` (silhouette/back-lit edge where `|in.world_tangent.w| -> 1`), `p.world_normal + round` can cancel to `vec3(0.0)` -> `NaN`. Because `strand` now uses `AlphaMode::Blend` (`surface.rs:228`) into HDR Bloom/TAA, a single `NaN` hair pixel contaminates the surrounding bloom block. Guard both with `length() > 1e-6` fallbacks.

2. **Single-hair strands still drop morph targets, and close-up strands cap shadow fill at 50%** — `crates/eng-bevy/src/character/strand.wesl:18-43`, `crates/eng-bevy/src/character/strand_depth.wesl:26-83` **(only read)**
   - Same fault noted on PR #96: neither `strand.wesl` nor `strand_depth.wesl` applies `morph_targets`, so any facial expression morph moves the face mesh while single-hair brows and beard stay frozen in the neutral pose.
   - `strand_depth.wesl:83` calls `fill(covered(0.0, in.uv.x, in.uv.y) * 0.5, ...)`; because `covered(0.0, ...)` is clamped to `<= 1.0`, even a thick multi-pixel close-up hair (`share = 1.0`) can never exceed 50% shadow density.

3. **Unchecked `cv2.imread` crash on missing fabric photo, and LOD strand thinning can empty small groups** — `tools/characters/man/fabric.py:102` and `tools/characters/man/build.py:705` **(only read)**
   - `fabric.py:102` calls `cv2.imread(str(cfg["photo"]), cv2.IMREAD_GRAYSCALE).astype(np.float32)`; if `cfg["photo"]` is missing or unreadable, `cv2.imread` returns `None` and crashes with `AttributeError` instead of a clear missing-file error.
   - `build.py:705` slices `ids[: int(len(ids) * some)]`; for any strand group with `len(ids) * some < 1` (e.g., `< 14` strands at LOD3 where `0.13 * 0.55 = 0.0715`), `int(...) == 0` deletes all strands (`max(1, ...)` prevents an empty mesh).

## Solid
- `ribbon.wesl:21-29` anti-aliased soft edge (`solid = max(radius, half_pixel)`, `half = solid + half_pixel`, `uv.x = half / (2 * half_pixel)`) was verified in Python **(run)** to produce an exact 1.0 px fade straddling `solid ± 0.5 px` while conserving sub-pixel coverage.
