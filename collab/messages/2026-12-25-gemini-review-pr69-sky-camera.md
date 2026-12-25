# Second-reader review: PR #69 (`m2/l2-l13-sky-camera`)

- **Branch / commit read:** `m2/l2-l13-sky-camera` at `69d15e1526bbf726e8f68e6378da02ad80961bcc` (diff against `origin/main`)
- **Scope read:** `crates/eng-bevy/src/{cinema/*,capture.rs,look.rs,options.rs,snapshot.rs,view.rs,water/*,studio.rs,play.rs}`, `crates/eng-sim/src/lib.rs`, `tools/sky-cooker/src/*`, `xtask/src/visual/*`, `assets/looks/sea.look.ron`, `assets/skies/*.sky.ron`.

## Faults

### 1. Backward linear extrapolation (`part = -31.0`) when two shots share a timestamp or sit within `32 * DT` (`0.533 s`), and on repeat studio orders
- **Where:** `crates/eng-bevy/src/capture.rs:182-186,404-436`, `crates/eng-bevy/src/play.rs:41-48,55-68`, `crates/eng-bevy/src/studio.rs:254-269`
- **Status:** Only read.
- **Input / view that shows it:** Any scenario with two shots at the same `at` (or `< 0.533 s` apart) captured with `--look assets/looks/sea.look.ron` at `Medium` quality (`run_up = 32`) — including `scenarios/fake.scenario.ron`, which has `shots: [(at: 3.0, camera: "outside"), (at: 3.0, camera: "deck"), (at: 2.05, camera: "below")]` and is run by `xtask/src/visual/shaders.rs:35`. After the `3.0 s` `"outside"` shot finishes, `player.sim().frame().time == 3.0`. On the immediately following `3.0 s` `"deck"` shot, `filming` is `false` and `lead` is `32`, so `Director::play_to(32)` calls `player.play_to(3.0 - 32.0 * DT = 2.467)`. `Player::play_to` does not rewind; it sees `left = 3.0 - 2.467 = 0.533` and evaluates `self.between(1.0 - left / DT)` with `part = -31.0`, passing `-31.0, -30.0, …, 0.0` directly into `DVec3::lerp` and `DQuat::slerp`. During the 32 TAA run-up frames, every moving object, character, and projectile is extrapolated linearly backward along its final `DT` step instead of following the real trajectory from `2.467 s` to `3.0 s` (and any projectile spawned in the last 31 ticks or body that collided/turned during `[2.467, 3.0]` is misplaced). The same occurs in `studio.rs:255`, which only reloads the simulation when `desk.at < sim.frame().time` rather than when `desk.at - lead * DT < sim.frame().time`: ordering a second studio shot at the same `at` (e.g. a different camera or view) or advancing `at` by `< 0.533 s` triggers the same negative `part` extrapolation.

### 2. Studio `quality` and `off` changes leave sun shadows, shadow-map size, texture anisotropy, and TAA `run_up` stuck at startup values
- **Where:** `crates/eng-bevy/src/cinema/mod.rs:85-86,116-139`, `crates/eng-bevy/src/capture.rs:270`, `crates/eng-bevy/src/studio.rs:271-273`
- **Status:** Only read.
- **Input / view that shows it:** Open studio on a scene with `look: "../assets/looks/sea.look.ron"` (e.g. `scenarios/look.scenario.ron`), then send a studio `Order` with `off: ["shadows"]`, `off: ["smoothing"]`, or `quality: "low"` (or start at `Low` and switch to `quality: "medium"`). Unlike `look.rs:108-111` (which reruns `light_the_world` in `PreUpdate` when `look` or `without` changes), `CinemaPlugin` schedules `light_the_world` only in `PostStartup` (`cinema/mod.rs:86`) and `filter_textures` only in `PreStartup` (`cinema/mod.rs:85`), and `capture.rs:270` computes `director.run_up` once at startup. As a result, `off: ["shadows"]` leaves `DirectionalLight::shadow_maps_enabled` unchanged, switching `Low <-> Medium` leaves `DirectionalLightShadowMap::size` and texture anisotropy stuck at startup values, and switching `Low -> Medium` leaves `director.run_up == 0` so TAA gets zero motion run-up frames (while `Medium -> Low` or `off: ["smoothing"]` still pays 32 run-up frames and triggers Fault 1). *(Note: the PR already documents that studio cannot change `light` under a look; the faults above affect `quality` and `off`.)*

### 3. `SkyFile::load` does not validate `sky.sun` (`elevation`, `lux`, `color`), permitting `NaN` directional light color and bypassing the sun-elevation check
- **Where:** `crates/eng-bevy/src/cinema/file.rs:206-219`, `crates/eng-bevy/src/cinema/mod.rs:54-61,126-140`
- **Status:** Only read.
- **Input / view that shows it:** A `*.sky.ron` file with valid `nits` and `horizon` but bad `sun`:
  - `sun: Some((elevation: 6.71, lux: 25000.0, color: (0.0, 0.0, 0.0)))` passes `SkyFile::load` and `Cinema::load`; in `light_the_world` (`cinema/mod.rs:134-139`), `most = color.max_element() == 0.0`, producing `color.x / most = NaN` in `DirectionalLight::color`.
  - `sun: Some((elevation: 6.71, lux: -5000.0, color: (1.0, 1.0, 1.0)))` (or `lux: NaN`) passes validation because only `lux == 0.0` is guarded (`cinema/mod.rs:130`), spawning a negative- or `NaN`-illuminance sun.
  - `sun: Some((elevation: NaN, ...))` silently bypasses `(ours - sun.elevation).abs() > 0.5` (`cinema/mod.rs:56`, which evaluates to `false` on `NaN`).

## Checked without finding a fault
- `tools/sky-cooker/src/{bc6h.rs,ktx2.rs,cube.rs}`: BC6H delta reach is symmetrically bounded by `(1 << (delta - 1)) - 1`, so endpoint swapping when `picks[0] >= 8` cannot overflow two's complement; `rgb9e5` exponent increment fits `65408.0` within 5-bit exponent `31`.
- `cinema/mod.rs:195-199` (`forget_after_cuts`) and `water/mod.rs:244,331`: Bevy 0.20.1's `extract_taa_settings` clears `taa_settings.reset = false` after extracting, and `forget_after_cuts` resets TAA on both `CameraCut` and `Origin::is_changed()`, avoiding one-frame stale-origin motion vectors in `water.wesl:505-507`.
- `LookFile::check` (`cinema/file.rs:146-201`): `(low..=high).contains(&value)` and `!(first > 0.5 && ...)` reject `NaN` and out-of-range values for all `LookFile` fields.
