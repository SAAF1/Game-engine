# Second reader (R1): PR #115 (`m2/l11f-lighter`)

- **Commit read:** `21718f62ae36819290940fbe8093d48e8a8d7410` (merged into `origin/main` via PR #116 `m2/train-2` @ `fb42e42985`, merge commit `810756e` / `f011688`; prior pre-PR review at `46beda448d`)
- **Verdict:** **minor fixes** (follow-up on `main` — pre-PR `depth.wesl` and `make-shore.mjs` faults remain live)
- **What was run:** Diff audit of `46beda448d..21718f62ae` and full read of `depth.wesl`, `vertex.wesl`, `thin.wesl`, `surface.wesl`, `surface/mod.rs`, `make-shore.mjs`, `detail.mjs`, `rig.mjs`, and `sails.mjs`.

## Changes since pre-PR (`46beda448d`)
- **Good:** `tools/cooker/src/detail.mjs:136` excludes `surface:rope/net` from sub-pixel widening so fishing nets stay sheer; `rig.mjs:133` and `sails.mjs:57, 69, 82-84` keep reef points and lacing on LOD1; `shore.test.mjs:47, 55-56` tightens hill/gully tolerances (`1.0 m` / `2.0 m`).

## Must-fix faults (live on `main` @ `f011688`)

1. **`depth.wesl` only widens thin ropes when `NORMAL_PREPASS_OR_DEFERRED_PREPASS` is active, mismatching depth and motion prepasses without SSAO** — `crates/eng-bevy/src/surface/depth.wesl:19-31, 43-45` and `crates/eng-bevy/src/surface/vertex.wesl:25-26` **(only read)**.
   - `vertex.wesl:25-26` always widens thin ropes (`uv_b.y > 1.0`) to at least `1.4 px`, whereas `depth.wesl:20-29` computes `more = vec4(out.world_normal * stouter(...), 0.0)` only inside `@if(NORMAL_PREPASS_OR_DEFERRED_PREPASS)`.
   - **View:** Any camera with `DepthPrepass` (`Haze`) or `MotionVectorPrepass` (TAA / `Fewer`) and **no** `NormalPrepass` (`Quality::Low` or `--off occlusion`) draws un-widened sub-pixel ropes in prepass while the main pass draws 1.4 px ropes, leaving widened rope pixels with sky/sea depth and motion vectors (TAA smearing and wrong haze).
   - Also `depth.wesl:44-45` adds current-frame `more` to `previous_world_position` (computed without `SKINNED && HAS_PREVIOUS_SKIN` and without previous-frame normal/distance), introducing motion-vector drift on rolling masts/rigging.

2. **`make-shore.mjs` `drawn(x, z)` returns `-Infinity` at `z >= 260`** — `tools/cooker/make-shore.mjs:115-132` **(only read)**.
   - `ZS` ends at `260`. For `z >= 260`, `ZS.findIndex((q) => q > z)` returns `-1`, which `clamp(-2, 0, ZS.length - 2)` turns into `j = 0` (`ZS[0] = -260`). Every triangle barycentric check fails and `drawn(x, 260)` returns `-Infinity`. Guard `findIndex < 0` to pick `ZS.length - 2`.

## Nice-to-have
- `crates/eng-bevy/src/surface/vertex.wesl:26` and `depth.wesl:26` multiply `stouter(...)` by raw `out.world_normal` without `normalize(out.world_normal)`, which distorts rope widening radius on non-uniformly scaled meshes.
- **Solid:** `surface.wesl:26-47` 8-corner vectorized `noise()` and `surface.wesl:60-63` early-exit octave tail `(sum + size - 0.03125) / 0.9375` are exact; `thin.wesl:10-15` cleanly skips orthographic shadow maps (`clip_from_view[3][3] == 1.0`) and clamps behind-camera `away <= 0` via `max(0.0, ...)` **(only read)**.
