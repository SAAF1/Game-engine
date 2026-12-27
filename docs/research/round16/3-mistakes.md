# Round 16 Job 3 — Bug Audit (`night/speed`, `night/men`, `relaxed-mccarthy-flg182`)

Audited against Round 15's report (zero duplicates; Round 15 #1 empty `StorageBuffer` and #6 `Kept::plan()` remain open on `origin/night/speed` and are omitted):
- `origin/night/speed` (`2ce9a5f5`, `0d4929f7..2ce9a5f5` + modified files in full)
- `origin/night/men` (`a1c6ecd9`, `c4233ea5..a1c6ecd9`, including `8d3375d7` and `0d4929f7`)
- `origin/claude/relaxed-mccarthy-flg182` (`ea53703b`: `water/shore.rs`, `water/breaker.*`, `water/splash.*`, `water/pools.rs`, `water/blows.rs`, `water/spouts.rs`, `water/drops.wesl`, `water/aboard.*`, `water/wet.*`, `water/swash.wesl`, `water/water.wesl`)

---

## 1. Render-Thread wgpu Crash on Short-Wide Window Resize in `last.rs` — **Certain**
- **Branch / Location:** `origin/night/men` (`a1c6ecd9`, `OneLastStep(true)` default at `crates/eng-bevy/src/view.rs:76`) & `origin/night/speed` (`2ce9a5f5`, `--one-last-step`) — `crates/eng-bevy/src/cinema/last.rs:189-205` (`a1c6ecd9:194-206`) `[read]`
- **Trigger (Window changing size):** Dragging a wide window short (`1920×115` on an `8192`-limit GPU/WebGPU; `1920×55` or `3840×115` even on a `16384`-limit Metal/Vulkan GPU) with `Bloom::NATURAL` (`max_mip_dimension = 512`) and `OneLastStep(true)`.
- **Proof & Impact:**
  ```rust
  // cinema/last.rs:190-193 (2ce9a5f5)
  let share = glow.max_mip_dimension as f32 / full.height as f32;
  let size = (Vec2::new(full.width as f32, full.height as f32) * share).round().as_uvec2().max(UVec2::ONE);
  ```
  `share` scales solely by `512 / full.height` without clamping against `device.limits().max_texture_dimension_2d`. At `1920×55`, `size.x = 17,873 > 16,384`, failing wgpu texture validation inside `textures.get(&device, picture)` (`last.rs:204`) and **panicking on the render thread**.
- **Fix:** Cap `share` by `device.limits().max_texture_dimension_2d as f32 / full.width.max(full.height) as f32` and clamp `levels` to `size.max_element().ilog2() + 1`.

---

## 2. Ship on Its Side (`90°` Roll) Emits `blow.outward == (0, 0)` → `NaN` in `drops.wesl` & Disc Artifact in `splash.wesl` — **Certain**
- **Branch / Location:** `origin/claude/relaxed-mccarthy-flg182` (`ea53703b`) — `crates/eng-bevy/src/water/blows.rs:138, 191, 250-258` `[read]`, `crates/eng-bevy/src/water/drops.wesl:122-123, 143, 148, 248, 266` `[read]`, `crates/eng-bevy/src/water/splash.wesl:50-56` `[read]`
- **Trigger (A ship on its side):** A ship rolled `90°` (`from_rotation_z(±FRAC_PI_2)`) taking water over its submerged rail (`0 < above - piece.rail < SWAMPED`) or slammed by vertical wave/roll motion (`stands * slams > GENTLE`).
- **Proof & Impact:** Midship hull pieces have local `piece.outward ≈ (±1, 0, 0)` (`blows.rs:138`). At `90°` roll, `rotation * piece.outward = (0, ∓1, 0)`, so `blows.rs:191`:
  ```rust
  let outward = (rotation * piece.outward).with_y(0.0).normalize_or_zero(); // -> DVec3::ZERO
  ```
  emits `blow.outward == DVec2::ZERO` (unlike `spouts.rs:111`, which uses `.normalize_or(DVec2::X)`). In `drops.wesl`, `away` and `along` both become `vec3(0.0)` (`122-123`, `234`, `244`, `261`), so lines `143`, `148`, `248`, `266` call **`normalize(vec3(0.0))` → `NaN`**, collapsing the sheet and all 1,600 drop cards to `NaN` positions (WGSL UB / vanished splashes). In `splash.wesl:50-56`, `out = along = 0.0` freezes `off = 0.467` across the entire `r <= m.reach` circle, painting a **solid circular foam disc** instead of a hull strip.
- **Fix:** Replace `.normalize_or_zero()` at `blows.rs:191` with a non-zero horizontal fallback (e.g., rotated ship-up projected to XZ, else `DVec3::X`).

---

## 3. Default `OverheadLight::Roofed` & Below-Deck Shadow Maps Disabled Whenever `Rainy` Is Absent — **Certain**
- **Branch / Location:** `origin/night/speed` (`2ce9a5f5`, from `c11d93f5`) — `crates/eng-bevy/src/cinema/rain.rs:245-252, 263-265` `[read]`, `crates/eng-bevy/src/cinema/mod.rs:281-296, 316-331, 498-507` `[read]`, `crates/eng-bevy/src/surface/wet.rs:221-229` `[read]`
- **Trigger (Empty `Rainy` query):** Any overcast scene (`sky.sun.is_none()`) with default `OverheadLight::Roofed` when `--without rain` is set or a look configures `rain: Some(RainDetail::Off)`.
- **Proof & Impact:**
  ```rust
  // cinema/rain.rs:247-251 (2ce9a5f5)
  ((roofs::measure, roofs::follow).chain().run_if(roofs_matter), let_it_fall)
      .chain().after(TransformSystems::Propagate).after(CameraUpdateSystems)
      .run_if(any_with_component::<Rainy>),
  ```
  `c11d93f5` added `above.roofed` to `roofs_matter` (`264`) and disabled overcast shadow maps in `light_the_world` (`cinema/mod.rs:331`), relying on `Roofs` for deck shading and `see_below_deck` (`289-295`). When `without.rain` or `RainDetail::Off` is active, `dress_cameras` (`498`) omits `Rainy`, so the outer `.run_if(any_with_component::<Rainy>)` permanently blocks `roofs::measure` and `roofs::follow`. `Roofs.all` stays empty: `wet::remember` sends `0` roofs (overhead light penetrates every deck/hull) and `see_below_deck` always reads `-1000.0`, never restoring shadow maps below deck.
- **Fix:** Attach `.run_if(any_with_component::<Rainy>)` to `let_it_fall` only, leaving `(roofs::measure, roofs::follow)` gated solely by `roofs_matter`.

---

## 4. Non-Power-of-Two `scale` in `swash::noise_at()` Causes 8×8 Constant Plateaus & Origin-Shift Pops — **Certain**
- **Branch / Location:** `origin/claude/relaxed-mccarthy-flg182` (`ea53703b`) — `crates/eng-bevy/src/water/swash.wesl:41-65` `[read]`, `crates/eng-bevy/src/water/breaker.wesl:116, 118, 121-122` `[read]`, `crates/eng-bevy/src/water/water.wesl:2317` `[read]`, `crates/eng-bevy/src/water/wet.wesl:98` `[read]`
- **Trigger (50 km from start + every breaking shore wave):** Any breaking shore wave (`boil`, lip fingers) or wet-shore foam lace; visibly pops on every 1024 m `noise_origin` wrap.
- **Proof & Impact:** `swash::noise_at` (`58`) sets `n = i32(1024.0 * scale)` and `random` (`43`) wraps via `cell & vec2(n - 1)`, requiring power-of-two `n` (`51-52`). Seven call sites pass non-powers-of-two: `breaker.wesl` (`0.35`, `0.45`, `0.9`, `2.3`), `water.wesl:2317` (`1.2`, `9.0`), `wet.wesl:98` (`7.0`). At `scale = 0.9` (`breaker.wesl:121`), `n = 921` → `n - 1 = 920 = 0b11_1001_1000`: **bits 0–2 are zero**, hashing every 8×8 block to one constant value and turning `boil()`'s primary octave into flat 7-cell plateaus with 1-cell cliffs (`2.3` zeroes bit 0 → 2×2 blocks). Non-divisors of 1024 also pop across every 1024 m origin shift.
- **Fix:** Use power-of-two scales (`0.25, 0.5, 1.0, 2.0, 4.0, 8.0`) or Euclidean modulo `((cell % n) + n) % n` with integer `1024.0 * scale`.

---

## 5. `gleam.wesl` Computes `normalize(cross(0, ...)) = NaN` Along All Four Wet Viewport Borders — **Certain**
- **Branch / Location:** `origin/night/men` (`a1c6ecd9`) & `origin/night/speed` (`2ce9a5f5`) — `crates/eng-bevy/src/cinema/gleam.wesl:31-47, 130-142, 174` `[read]`
- **Trigger (Window borders / resize):** Any frame with a wet `SurfaceMaterial` (`old.a in (1.01, 1.5)`) touching `x = 0`, `x = W-1`, `y = 0`, or `y = H-1`.
- **Proof & Impact:** `along(pixel, here, side)` (`43-47`) picks the shorter of `forth = from_eye(pixel + side) - here` and `back = here - from_eye(pixel - side)`. Because `from_eye` clamps coordinates via `clamped(pixel)` (`31-33`), on all four screen borders one neighbor clamps back to `pixel`, producing `vec3(0.0)`, which always wins the minimum-length comparison. Thus `down` or `right` is `vec3(0.0)` → `floor_up = normalize(vec3(0.0)) = vec3(NaN)` (`134`) → `up = vec3(NaN)` even when `puddle == 1.0` (`NaN * 0.0 = NaN`, `135`). Where `saturate(NaN)`/`smoothstep(..., NaN)` stays `NaN`, `share <= 0.0` (`140`) is `false` and `174` writes `NaN` into the HDR target (spreading via `last.rs` bloom).
- **Fix:** In `along()`, pick the in-bounds difference directly when `pixel ± side` exits `0..dims` instead of clamping before comparing.

---

## 6. Full `MARKS` Table Eviction Pops Abruptly Because `splash.wesl:left_by()` Ignores `m.much` — **Certain**
- **Branch / Location:** `origin/claude/relaxed-mccarthy-flg182` (`ea53703b`) — `crates/eng-bevy/src/water/splash.rs:282-287, 519-525` `[read]`, `crates/eng-bevy/src/water/splash.wesl:46-99` `[read]`
- **Trigger (Table full):** > `MARKS` (`24` at Medium, `8` at Low) active splashes (e.g., a broadside).
- **Proof & Impact:** `splash.rs:519-523` scales `mark.much` via `room_for` so evicted marks fade smoothly to `0.0`. `left_by_hull` (`splash.wesl:56`) multiplies by `m.much`, but `left_by` lines `73-99` (`m.half == 0.0`, all fallen objects) **never multiply `foam`, `milky`, or `slope` by `m.much`**, causing full-brightness pop-out on eviction.
- **Fix:** Scale `left.foam`, `left.milky`, and `left.slope` by `m.much` before returning at `splash.wesl:99`.

---

## 7. Three Secondary Edge-Case Hazards
1. **Uninitialized history read in `join.rs` on early return** — **High** (`origin/night/speed` `2ce9a5f5` & `origin/night/men` `a1c6ecd9`, `crates/eng-bevy/src/cinema/join.rs:380, 401-410, 429-435` `[read]`): **Trigger (First picture / camera swap):** `prepare` sets `old.written = true` whenever `pipeline.id` is ready and clears `old.empty` next frame even if `join()` exited early at `433`/`435` (missing `scenes.get` or prepass textures), making the next frame sample unwritten `TextureCache` memory with `fresh == 0.0`. **Fix:** Set a shared `AtomicBool` inside `join()` only after drawing.
2. **Post-rain roof drips still render underwater** — **Certain** (`origin/night/speed` `2ce9a5f5` `water/mod.rs:897-898`, `ea53703b` `water/mod.rs:913-914`; `cinema/rain.rs:370, 382` `[read]`): **Trigger (Camera underwater after rain stops):** `eye_in_water.0` short-circuits on `rain.share() > 0.0`, while `rain.rs:370` keeps `Falling` active up to 240 s post-rain via `wet.dripping() > 0.0`; diving underwater leaves `eye_in_water.0 == false` and draws drips underwater. **Fix:** Include `wet.dripping() > 0.0` (or drop the `rain.share() > 0.0` guard) for `eye_in_water.0`.
3. **`pools.rs:up()` panics (debug) / `NaN`-poisons deck pools (release) on 180° capsize** — **High** (`origin/claude/relaxed-mccarthy-flg182` `ea53703b`, `water/pools.rs:144-153, 185-186` `[read]`): **Trigger (Ship on its side / violent capsize):** `up(&trail[i-1]).lerp(up(&trail[i]), t).normalize()` yields `DVec3::ZERO.normalize()` if opposite normals span one `0.5 s` trail step, panicking in debug `glam` or locking `self.dry = false` with `NaN` depth in release. **Fix:** Use `.normalize_or(DVec3::Y)` (or slerp `pose.rotation`).

---

## Verified Clean Areas
- **`origin/night/men` (`8d3375d7` `skin.wesl`):** `ExtendedMaterial<StandardMaterial, Skin>` disables `BINDLESS` (`Skin::bindless_supported() == false`), so `pbr_bindings::occlusion_texture` compiles and falls back cleanly to white (`deep = 1.0`).
- **`origin/night/speed` (`8b5a4ab3`, `537a352b`, `4f604bc1`):** Round 15 fixes (`out.side = grid.side`, `layout.coarser < 1e4` + near scaling, `seen = Seen()`, `MOST_EXACT_STEPS`, `Unseen` triangle, `join`/`rain` jitter sign) verified sound.
- **`water/shore.rs`, `water/breaker.rs`, `water/aboard.rs`, `eng-sim/src/splash.rs`:** 50 km `DVec3` rebasing, breaker tag uniqueness, fixed-size `Wetted` buffer, and `Meeting::step` bounds verified clean.
