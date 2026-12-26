# Pre-PR Review: `m2/water-taa` @ `617475717ad3b115b625f9eaf1601789f1c3a223`

Pre-PR second-reader pass of `origin/m2/water-taa` (over `origin/m2/l2-l13-sky-camera`) before opening a PR.

## Faults

1. **Branched before PR #69's review fixes, reintroducing sky validation & startup bugs if merged as-is** — `crates/eng-bevy/src/cinema/file.rs:201-217` and `crates/eng-bevy/src/cinema/mod.rs:82-150` **(only read)**
   - Missing `SkyFile::check` (`d94d1d4`/`42e4663` on PR #69): a `.sky.ron` with `sun.color: (0, 0, 0)` passes load and divides `0.0 / 0.0 = NaN` in `cinema/mod.rs:140`; negative `sun.lux` and `elevation: NaN` also pass unchecked, and `is_cubemap` validation, `without.sky_light`, and `PreUpdate` `light_the_world` are absent. Rebase onto current `m2/l2-l13-sky-camera` (`42e4663`) before opening a PR.

2. **`Haze` reads `DepthPrepass`, mis-hazing transparent surfaces (spray, shallow water, glass) and allocating a bind group every frame** — `crates/eng-bevy/src/cinema/haze.wesl:21-35` and `crates/eng-bevy/src/cinema/haze.rs:69,164-168` **(only read)**
   - Transparent meshes (e.g., spray cards, bow curl, and shallow water that discards in prepass on `m2/l8b-richer-water`) do not write to `DepthPrepass`. Failing views: distant spray or glass silhouetted against the sky hits `distance_code == 0.0 -> discard` (`haze.wesl:23-24`, zero haze at any distance), while near spray 5 m in front of a 1 km sea surface receives 1 km fog density (`haze.wesl:27-28`).
   - `haze.rs:164-168` calls `ctx.render_device().create_bind_group(...)` inside `draw` every frame per camera instead of caching by `(depth_view, sky_id)`.

3. **Unconditional global `taa.wesl` override and unclamped `RESTLESS` (`alpha = 2.0`) when TAA is off** — `crates/eng-bevy/src/cinema/smooth.rs:10-14`, `crates/eng-bevy/src/cinema/mod.rs:85`, `crates/eng-bevy/src/cinema/smooth.wesl:18,99,215` **(only read)**
   - `smooth::replace(app)` runs unconditionally in `CinemaPlugin::build`, mutating Bevy's global `EmbeddedAssetRegistry` for `bevy_anti_alias/taa/taa.wesl` even when `Cinema` is never inserted.
   - Any material signaling `RESTLESS` via `alpha = 2.0` relies on `smooth.wesl:215` (`min(original_color.a, 1.0)`) to clamp alpha back to `[0, 1]`; when TAA is off (`Quality::Low`, `Smoothing::Edges`, or `--off smoothing`), `alpha = 2.0` leaks into post-processing/compositing.

## Solid
- `haze.rs:127` sets `write_mask: ColorWrites::COLOR` so haze preserves `RESTLESS` alpha for the subsequent TAA pass; `haze.rs:76` (`haze.rotation.inverse()`) + `haze.wesl:33` (`* vec3(1.0, 1.0, -1.0)`) matches Bevy's skybox handedness; `shaders.rs:107-112,152` strips `:` for Windows-safe shader cache filenames and includes the replaced `taa.wesl`.
