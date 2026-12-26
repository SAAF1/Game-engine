# Pre-PR Review: `m2/l11f-lighter` @ `46beda448d870461f4bb5edcb761cee0d2178c82`

Pre-PR second-reader pass of `origin/m2/l11f-lighter` (over `origin/m2/l11e-ship-look`) before opening a PR.

## Faults

1. **`depth.wesl` only widens thin ropes when `NORMAL_PREPASS_OR_DEFERRED_PREPASS` is active, breaking depth/motion prepasses without SSAO** — `crates/eng-bevy/src/surface/depth.wesl:19-31,44-45` and `crates/eng-bevy/src/surface/vertex.wesl:25-26` **(only read)**
   - `vertex.wesl:25-26` always widens thin ropes (`uv_b.y > 1.0`) to at least 1.4 px, but `depth.wesl:20-29` computes `more = vec4(out.world_normal * stouter(...), 0.0)` only inside `@if(NORMAL_PREPASS_OR_DEFERRED_PREPASS)`.
   - Failing view: any camera with `DepthPrepass` (for `Haze`) or `MotionVectorPrepass` (for TAA / `Fewer`) and **no** `NormalPrepass` (e.g., `Quality::Low` or `--off occlusion`). The prepass draws the un-widened sub-pixel rope while the main pass draws the 1.4 px rope, leaving widened rope pixels with sky/sea depth and motion vectors (smearing in TAA and mis-hazing). Also `depth.wesl:44-45` adds current-frame `more` to `previous_world_position` instead of previous-frame normal/distance.

2. **`make-shore.mjs` inherits PR #70's `-Infinity` bug in `drawn(x, z)` at `z >= 260`** — `tools/cooker/make-shore.mjs:115-132` **(only read)**
   - `ZS` ends at `260`; for any `z >= 260`, `ZS.findIndex((q) => q > z)` returns `-1`, which `clamp(-2, 0, ZS.length - 2)` turns into `j = 0` (`ZS[0] = -260`). Every barycentric check then fails and `drawn(x, 260)` returns `-Infinity`.

3. **LOD0 laid 3-strand ropes widen as 3 separate 1.4 px strands while LOD1/2 thick ropes (`r >= 0.06`) do not widen at all** — `tools/cooker/src/detail.mjs:136,155-175` and `crates/eng-bevy/src/surface/thin.wesl:9-16` **(only read)**
   - `tube()` (`detail.mjs:136`) encodes `look = 1 + radius * scale` only when `radius < 0.06`. On LOD0, `rope()` (`detail.mjs:171-174`) splits a thick `0.08 m` hawser into 3 strands of `radius = 0.04 m < 0.06` (each widened by `stouter`), whereas LOD1/2 draws one `0.08 m` tube (`>= 0.06`, `look = 0.47`, never widened), causing an abrupt thickness step at the LOD0->LOD1 transition when viewed from afar.

## Solid
- `surface.wesl:26-47` vectorized 8-corner `noise()` and `surface.wesl:60-63` early exit `(sum + size - 0.03125) / 0.9375` are algebraically exact (`2*size - 0.0625` remaining octave weight × `0.5`).
