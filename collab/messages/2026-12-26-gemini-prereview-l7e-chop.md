# Pre-PR Review: `m2/l7e-chop` @ `3a0c0bc5273dc3754246cd3c813166d2e8a28811`

Pre-PR second-reader pass of `origin/m2/l7e-chop` (over `origin/m2/l8a-living-water`) before opening a PR.

## Faults

1. **Underwater hull-refinement Newton step flips sign and diverges +15 m away, and refined `sideways` is discarded** — `crates/eng-bevy/src/water/water.wesl:552-563` **(run)**
   - For rays hitting water near a hull >100 m away, `water.wesl:558` updates `t += clamp(gap / max(dot(water.yz, ray.xz) - ray.y, 0.01), -5.0, 5.0)`. From underwater (`ray.y > 0`, e.g., `eye.y = -20`, `ray = (0.98, 0.2, 0)`), the true derivative `dot(water.yz, ray.xz) - ray.y` is negative (`-0.2`), so `max(..., 0.01)` flips its sign to `+0.01`.
   - Reproduced in Python: starting at `t = 103.06` (true root `100.0`), 3 iterations slam `t` by `+5.0 m` each to `118.06` (+15 m error). Even above water, line 562 overwrites `hit.rest` with un-updated `mix_points(hit).moved`, discarding the Newton-refined `sideways`.

2. **Physics `Chop` (2.2–10 m) is absent from the rendered surface and uncoordinated with `Ripples`** — `crates/eng-ocean/src/chop.rs:26`, `crates/eng-ocean/src/gerstner.rs:146`, `crates/eng-bevy/src/water/sea.rs:114-125`, `crates/eng-bevy/src/water/ripples.rs:21-22` **(only read)**
   - `GerstnerOcean` adds two `Chop` FFT tiles (wavelengths 2.2–10 m) to ship buoyancy/height/velocity, whereas `Swell::from_wind` (`sea.rs:115`) only sends `wind.waves()` (>= 10 m) to `ViewGrid`.
   - Worse, `sea.rs:124` passes only the >= 10 m slope variance (`steep * steep`) to `Ripples::new`, which generates its own independent random-phase normal-map tile for `2.3–10 m` (`ripples.rs:22`). Small boats bob on 2–10 m physics waves that visibly disagree with the drawn crests and foam.

3. **Per-frame GPU buffer & bind-group churn in `ViewGridPlugin`, and whitecap coverage caps at 50% in hurricane winds** — `crates/eng-bevy/src/water/view_grid.rs:336-349`, `crates/eng-bevy/src/water/ripples.rs:311-321`, `crates/eng-bevy/src/water/sea.rs:134` **(only read)**
   - `work_out` allocates two brand-new GPU `UniformBuffer`s (`GridTerms` ~32 KB + `[WaveTerm; 128]`) and a new `BindGroup` every single frame instead of reusing persistent buffers.
   - At high valid wind (`wind_speed_10m = 40 m/s`), `whitecap_coverage(40.0) / 0.75 = 1.48`, which `exceeded_by` (`ripples.rs:318`) clamps to `0.5` (`z = 0.0`), capping whitecap coverage at 50% instead of allowing negative thresholds.

## Solid
- `many.rs:94-135` (`sin_cos`) and `chop.rs` FFT use pure arithmetic / `libm` for cross-OS determinism; `water.wesl:1181` (`sea.windy != 0u`) cleanly fixes the light-wind `steepest == 0` whitecap bug still present on `m2/together`.
