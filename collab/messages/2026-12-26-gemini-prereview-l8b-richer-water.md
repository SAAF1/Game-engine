# Pre-PR Review: `m2/l8b-richer-water` @ `53c713bb755476b8f751ccd71d346f99c5d0e84c`

Pre-PR second-reader pass of `origin/m2/l8b-richer-water` (over `origin/m2/l8a-living-water`) before opening a PR.

## Faults

1. **Four reversed `smoothstep(edge0, edge1, x)` calls (`edge0 > edge1` — Metal/SPIR-V UB)** — `crates/eng-bevy/src/water/water.wesl:538,796,977` **(run)**
   - Same WGSL/Metal UB recently fixed in PR #75: `water.wesl:538` calls `smoothstep(3.0, 0.8, depth)` and `smoothstep(0.4, 0.0, depth)`, `water.wesl:796` calls `smoothstep(0.5, 0.1, here.since)`, and `water.wesl:977` calls `smoothstep(1.0, 0.7, along)`.
   - Failing view: any shore scene (`swash` / `fragment` surf edge) or moving ship bow curl (`curl_at`) on Metal/Apple Silicon or strict SPIR-V drivers, where `smoothstep` with `edge0 >= edge1` is undefined behavior. Rewrite as `1.0 - smoothstep(lo, hi, x)`.

2. **`NEVER = 1e6` sentinel corrupts shore wave direction `way` by 90° and spikes bilinear `ground.time` to thousands of seconds** — `crates/eng-bevy/src/water/shore.rs:103,132-141` and `crates/eng-bevy/src/water/water.wesl:497-505` **(run)**
   - `shore.rs:103` pads the height grid by 2 m of `DEEP` (`time = NEVER = 1e6`) around all edges, and `shore.rs:138` computes `way = (at(x-3, z) - at(x+3, z), at(x, z-3) - at(x, z+3))` without filtering `NEVER`. Reproduced on `shore.rs`'s own `beach()` fixture (`x in [-60,30], z in [-80,80]`): at world `(-20, -79)` (depth `2.0 m`, true shoreward `way = (1, 0)`), `at(x, z-3) = 1e6`, yielding `way = (0.000001, 1.000000)` — **90.0° wrong** across the entire 3-cell rim around every mesh border or deep channel.
   - Similarly, `water.wesl:497-501` bilinearly mixes adjacent shallow (`h = -2.0 m, t = 7.48 s`) and `DEEP` (`h = -1000 m, t = 1e6 s`) nodes: 2 mm past `z = -80`, `mixed.x = -3.996 m` (`share > 0`), while `mixed.y = 2007.5 s`, driving hundreds of spurious swash cycles across one grid cell. Clamp/extrapolate valid neighbors before differencing and store finite extrapolated `time` on border cells.

3. **Shore blend mode leaks `alpha >= 2.0` even when TAA is disabled, and `dress` duplicates 100% of ground meshes** — `crates/eng-bevy/src/water/mod.rs:183-195`, `crates/eng-bevy/src/water/water.wesl:867`, `crates/eng-bevy/src/water/film.rs:188-197,247-249` **(only read)**
   - With a shore (`key.bind_group_data != 0`), `water/mod.rs:189-194` unconditionally sets `alpha = src + dst`, turning opaque water (`out.a = 1.0`) over sky/ground (`dst.a = 1.0`) into `alpha = 2.0` even when TAA is off (`view.mip_bias == 0.0`), and `alpha = 3.0` in the 0.5 m sea+patch overlap seam.
   - `film.rs:191` passes `f32::MIN..f32::MAX` to `near_water` for every static ground object, cloning and drawing the entire island/coast mesh a second time every frame (discarding high terrain only in the fragment shader); `film.rs:247-249` wraps `origin` mod `1024.0`, causing a visible wet-beach noise pop on `noise(p * 0.12)` (`1024 * 0.12 = 122.88`, non-integer) when the origin shifts.

## Solid
- `Past::learn` (`film.rs:338-346`) incrementally reuses cached `TrailPoint` heights cleanly; `film.rs:211` parents `Film` under each LOD mesh so hidden LODs stay hidden automatically.
