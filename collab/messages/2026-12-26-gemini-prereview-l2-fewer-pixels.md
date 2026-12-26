# Pre-PR Review: `m2/l2-fewer-pixels` @ `ee90c5d7b28eb7dddb6ad6bff649e7419979c41f`

Pre-PR second-reader pass of `origin/m2/l2-fewer-pixels` (own commits `6638a6e..ee90c5d` over `m2/l2-l13-sky-camera`) before opening a PR.

## Faults

1. **5-tap Catmull-Rom `before()` overshoots `dim()` past `1.0` (6×+ HDR firefly blast) and undershoots history alpha to `0.0` (`0/0 = NaN` risk)** — `crates/eng-bevy/src/cinema/join.wesl:40-41,49-68,148-154,171` **(run)**
   - `dim(c)` maps HDR into `[0, 1)`, and `before()` applies a 5-tap Catmull-Rom filter with negative outer lobes, clamping only `max(sum / all, vec4(0.0))` with no upper clamp.
   - Reproduced in Python at `f = (0.5, 0.5)`: for an HDR `200.0` specular glint (`dim = 0.995025`) next to dark pixels, `before()` overshoots to **`1.279318 > 1.0`**, so `undim()` divides by `1e-3` and explodes the pixel to **`1279.3`** (6.4× hotter than input).
   - Reproduced on a disoccluded edge (`center.a = 0.3`, outer `24.0`): `before().a` returns **`-6.471`**, clamped to `0.0`, wiping history weight (and producing `share / (so_far + share) = 0.0 / 0.0 = NaN` at line 171 if `share == 0.0`). Filter `old.a` with plain bilinear (non-negative weights), clamp `before().rgb` below `1.0`, and guard the denominator at line 171.

2. **`join::split` clobbers `SceneCamera` settings, ignores non-primary windows, and hides the real `RenderTarget`** — `crates/eng-bevy/src/cinema/join.rs:95-125,152-158` and `crates/eng-bevy/src/cinema/mod.rs:274-332` **(only read)**
   - `join.rs:100-105` overwrites `SceneCamera`'s `Camera` with `Camera { order: order - 1, output_mode: Skip, clear_color: None, ..default() }`, wiping any caller-configured `viewport`, `is_active`, or `sub_camera_view`, and `Joined` (`join.rs:118`) never copies them.
   - `fit()` (`join.rs:154-156`) always reads the primary window's physical size even for `RenderTarget::Window(WindowRef::Entity(w))`. Any capture/UI system reading `RenderTarget` from `With<SceneCamera>` now sees `RenderTarget::None`.

3. **Per-frame GPU buffer & bind-group allocation plus panicking env-var parsing in `join()`** — `crates/eng-bevy/src/cinema/join.rs:334-359` **(only read)**
   - `join()` allocates a fresh `UniformBuffer` (`terms.write_buffer`) and `BindGroup` (`create_bind_group`) every frame per camera, and calls `.parse().unwrap()` / `v[0..4]` unchecked on `ENG_S` and `ENG_J` every frame (panicking on malformed or short env vars).

## Solid
- `forget_after_cuts` (`cinema/mod.rs:241-251`) resets `Joined::fresh` on cuts and `Origin` shifts; `join.rs:128-134` (`close`) cleanly despawns the companion `Camera2d` when `SceneCamera` is removed.
