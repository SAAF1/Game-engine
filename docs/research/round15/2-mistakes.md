# Round 15 Thread 2 — Pre-Merge Bug Audit (`speed`, `splash`, `shore`)

Base: `origin/claude/relaxed-mccarthy-flg182` (`e309c921`).
Commits audited:
- `origin/night/speed`: `8c697dc5` and tip `c4ebf283` (`water/` and `cinema/` are identical in both, so every bug below in `8c697dc5` still exists at tip; the `c583af5c` `night/men` merge was also audited).
- `origin/night/shore`: `689196be`.
- `origin/night/splash`: `200f22ca`.

---

## 1. Render-Thread Panic on Spyglass / Empty Tile Plan — **Certain**
- **Branch / Location:** `origin/night/speed` (`8c697dc5` & `c4ebf283`) — `crates/eng-bevy/src/water/view_grid.rs:587-603` `[read]`
- **Trigger:** Opening a spyglass (`reach.lens < NARROWEST = 0.45 rad` ≈ 25.8°, `kept.rs:205`), flat/non-sharp sea (`sharp == 0.0`), tile-pool exhaustion (`kept.rs:247`), skipped plan sequence (`view_grid.rs:558`), `SeaWork { added_up: true }`, or an empty `plan.table`.
- **Proof & Impact:**
  ```rust
  // view_grid.rs:587-600
  let mut table = StorageBuffer::from(plan.map_or_else(Vec::new, |plan| plan.table.clone()));
  table.write_buffer(context.render_device(), &queue);
  let group = context.render_device().create_bind_group(..., &BindGroupEntries::sequential((..., &table, ...)));
  ```
  In Bevy 0.20.1 (`bevy_render/src/render_resource/storage_buffer.rs:48-58, 131-156`), `StorageBuffer::from(Vec::new())` initializes `buffer: None, changed: false`. With `size == 0`, `write_buffer()` evaluates `capacity (0) < size (0) || self.changed (false)` → `false`, leaving `self.buffer == None`. `BindGroupEntries` then calls `IntoBinding::into_binding(&table)` → `self.binding().expect("Failed to get buffer")`, **immediately panicking on the render thread**.
- **Fix:** Pass a 1-element dummy vec when empty: `plan.filter(|p| !p.table.is_empty()).map_or_else(|| vec![UVec4::MAX], |p| p.table.clone())`.

---

## 2. Underwater Ocean Always Shaded as Above-Water in `FROM_DEPTH` Mode — **Certain**
- **Branch / Location:** `origin/night/speed` (`8c697dc5` & `c4ebf283`) — `crates/eng-bevy/src/water/view_grid.wesl:518, 592` `[read]`, `crates/eng-bevy/src/water/view_grid.rs:625-627` `[read]`, `crates/eng-bevy/src/water/water.wesl:945, 2094, 2260-2264` `[read]`
- **Trigger:** Camera underwater (`eye.y < water`) on an open windy sea in the new default `CORNERS` + `FROM_DEPTH` mode (`terms.pixel == 0.0`).
- **Proof & Impact:**
  ```wgsl
  // view_grid.wesl:518 (work_out_points)
  out.side = 0.0;
  points[id.y * grid.rings + ring] = out;
  ```
  Only `work_climbs` writes `points[id.x * grid.rings].side = grid.side` (`view_grid.wesl:592`), and `view_grid.rs:625-627` only dispatches `work_climbs` when `grid.traced` (`terms.pixel > 0.0`). In default `FROM_DEPTH` mode `grid.traced == false`, so `points[0].side` is overwritten to `0.0` every frame. `from_depth` (`water.wesl:945`) returns `Hit(true, points[0].side >= 0.0, ...)` → `hit.above = true`, setting `front = true` (`water.wesl:2094`). At `water.wesl:2260`, `if front || to_eye.y > 0.0` always takes the above-water branch, making the underwater `-normal` branch dead code: looking up from underwater renders **inverted wave normals, wrong Fresnel, and wrong lighting**.
- **Fix:** Write `out.side = grid.side;` at `view_grid.wesl:518` (or check `grid.side >= 0.0` directly in `from_depth` at `water.wesl:945`).

---

## 3. Unbounded `while too_many(&layout)` Infinite Loop on Wide Viewport / Storm — **High**
- **Branch / Location:** `origin/night/speed` (`8c697dc5` & `c4ebf283`) — `crates/eng-bevy/src/water/corners.rs:113-119, 225-239` `[read]`
- **Trigger:** Window resize to wide aspect ratio (ultrawide or short/wide window), wide FOV, or a rough storm (`30 m/s`) where `r <= 54 m` alone pushes `spokes > 640` or `rings * spokes > 280_000`.
- **Proof & Impact:**
  ```rust
  // corners.rs:225-230
  let far = ((r - FAR[0]) / (FAR[1] - FAR[0])).clamp(0.0, 1.0); // 0.0 for r <= 54 m
  let near = pixels.clamp(SMALLEST, NEAR_ERROR);
  near + (coarser * pixels.max(NEAR_ERROR) - near) * far
  ```
  `coarser` only multiplies the `far` term, so it never changes `allowed(r)` for `r <= 54 m`. Once `across` (`corners.rs:233`) is pinned inside `54 m` such that `too_many(&layout)` stays `true`, `while too_many(&layout)` (`corners.rs:117-119`) multiplies `coarser` by `1.1` with no cap until `coarser` overflows to `f32::INFINITY`. Next iteration: for `r <= 54 m`, `INFINITY * 0.0 = NaN`; `Straight::within(NaN)` (`corners.rs:76-82`) returns `0.1 m` → `across = 0.1 / 54.0 = 0.00185 rad` → `spokes >= 761 > 640` (even at 50° 16:9), while for `r > 54 m`, `gap = INFINITY` keeps `counts[SAMPLES]` finite (`540.0`). `too_many` remains `true` forever, **permanently hanging the main thread**.
- **Fix:** Scale `near` by `coarser` too (or multiply `allowed` by `coarser` after blending) and break on an iteration cap / `!layout.coarser.is_finite()`.

---

## 4. `smoothstep(0.0, 0.0, gap)` Undefined Behavior / NaN on Breaking Wave Lip — **Certain**
- **Branch / Location:** `origin/night/shore` (`689196be`) — `crates/eng-bevy/src/water/water.wesl:1508-1515, 1859, 1919` `[read]`
- **Trigger:** Breaking shore wave viewed roughly parallel to the beach where `onto_lip` collapses adjacent vertices onto the lip line (or any fragment with `dpdx(in.rest) == 0` or `dpdy(in.rest) == 0`).
- **Proof & Impact:**
  ```wgsl
  // water.wesl:1859 & 1919 (689196be)
  let pixel = sqrt(length(dx) * length(dy));
  let under = smoothstep(-0.5 * pixel, 0.5 * pixel, gap) * smoothstep(0.1, 0.5, fall.lip) * fall.clear;
  ```
  `689196be` widened `onto_lip`'s snap band from `0.5` to `0.65` cells (`water.wesl:1508`), so on ~30% of every cell both adjacent vertices along `ground.way` snap to the same lip coordinate. Whenever either screen derivative of `in.rest` vanishes, the geometric mean `pixel` equals `0.0`. Unlike lines `1885` (`max(0.08, pixel)`) and `1934` (`max(pixel, 0.04)`), line `1919` calls `smoothstep(0.0, 0.0, gap)` unguarded. WGSL §16.3.3 makes `low >= high` undefined behavior (`0/0 → NaN` on Metal), poisoning `fall.lip`, `fall.hollow`, `surf`, and `light` into **black/NaN pixels along the curling lip**.
- **Fix:** `let edge = max(0.5 * pixel, 1e-4); let under = smoothstep(-edge, edge, gap) * ...;`

---

## 5. Negative HDR Radiance from `spread_in` on Low-Sun Shore Waves — **High**
- **Branch / Location:** `origin/night/shore` (`689196be`) — `crates/eng-bevy/src/water/water.wesl:1770-1780, 2031-2035` `[read]`
- **Trigger:** Low sun (`sun.direction_to_light.y ≈ 0.1`) hitting a steep sun-facing shore wave (`solid ≈ 0.95`) near a grounded hull/pier (`ships.distance < 0.6`) or along a shadow-bias edge.
- **Proof & Impact:**
  ```wgsl
  // water.wesl:1775-1779 & 2031-2035 (689196be)
  let solid = saturate(dot(normal, sun.direction_to_light));
  let water = mix(saturate(sun.direction_to_light.y), solid, 0.1);
  return sun.color.rgb * view.exposure * lit * (water - solid) * body / 3.14159265;
  ...
  light *= vec4(mix(SLATE, vec3(1.0), bubbles) * mix(0.25, 1.0, smoothstep(0.0, 0.6, ships.distance)), 1.0);
  if ground.share > 0.0 {
      light += vec4(spread_in(in.world, pbr.N, in.position, body) * ground.share * hides * (1.0 - bubbles), 0.0);
  }
  ```
  At `sun.y = 0.1, solid = 0.95`, `water - solid = -0.765`. Because `spread_in` is added *after* line `2031` attenuates PBR diffuse to `0.25×` beside a hull, omits PBR's `(1 - F)` Fresnel factor, and evaluates shadows with `vec3(0, 1, 0)` instead of `pbr.world_normal`, its negative term exceeds PBR diffuse (`+0.24` vs `-0.77`), driving `light.rgb < 0.0` unclamped — producing **crushed black blotches on sun-facing shore water** (and risking `dim()` near-zero division in `join.wesl:56`).
- **Fix:** Apply `spread_in` before line `2031`'s attenuation and clamp `light = vec4(max(light.rgb, vec3(0.0)), light.a);`.

---

## 6. `Kept::plan()` Corrupts Cache & Sequence Number on Tile-Pool Exhaustion — **High**
- **Branch / Location:** `origin/night/speed` (`8c697dc5` & `c4ebf283`) — `crates/eng-bevy/src/water/kept.rs:208-254` `[read]`, `crates/eng-bevy/src/water/view_grid.rs:558-559` `[read]`
- **Trigger:** Sudden turn or high-altitude wide view requiring > `MOST_TILES` (`16,384`) tiles in one frame.
- **Proof & Impact:** `plan()` increments `self.number` (`kept.rs:209`) and mutates `self.tiles`/`self.free` in the loop (`kept.rs:242-247`) before `self.keep(...)?` returns `None`. Its `jobs` are dropped unexecuted, yet `view_grid.rs:559` stores `missed = false` (since `grid.plan` is `None`). Next frame `kept.forget()` is skipped, `fresh` is `false`, and `plan.number == steps.number + 2` is rejected by `view_grid.rs:558`, forcing an extra uncached frame (and leaving uncomputed moments in `self.tiles`).
- **Fix:** Call `self.forget()` on `self.keep()` failure before returning `None`, and increment `self.number` only on `Some`.

---

## 7. Two Secondary Shader Math Hazards on `origin/night/speed` — **Medium**
1. **Double-counted hidden slope variance on cache miss** (`8c697dc5` & `c4ebf283`, `crates/eng-bevy/src/water/view_grid.wesl:436, 472-480` `[read]`): When `level < kept.count` and the second `kept_sum` misses (`sum.known == false`), line `472` sets `seen.hidden = hidden_at(...)`, then line `480` calls `direct_sum(..., &seen)` which **adds** (`+=`, line `436`) the hidden variance again — doubling roughness at boundary seam points. **Fix:** Reset `seen = Seen();` before calling `direct_sum`.
2. **Unguarded `0.0 / 0.0` in temporal join** (`8c697dc5` & `c4ebf283`, `crates/eng-bevy/src/cinema/join.wesl:185, 220` `[read]`): `share / (so_far + share)` lacks `max(..., 1e-6)` (unlike line `218`); a 3×3 broken (`NaN`/`Inf`) patch over empty/broken history (`so_far == 0.0, share == 0.0`) yields `NaN`, defeating `join.wesl`'s `broken()` firewall. **Fix:** `share / max(so_far + share, 1e-6)`.

---

## Verified Clean Areas
- **`origin/night/splash` (`200f22ca`):** No confirmed crash or rendering bug found in `aboard.rs`, `pools.rs`, `drops.wesl`, or `splash.rs` (only defensive note: newly-public `Pour` allows an external caller to pass `half == DVec2::ZERO` into `pools.rs:192`).
- **`origin/night/speed` (`8c697dc5` → `c4ebf283`):** No confirmed bug found in the `c583af5c` `night/men` merge (`small.wesl`, `models.rs` LOD/shadow `Slice`, `gaze.rs`, `moves.rs`), `surface/noise.rs` / `surface.wesl`, `wake.rs`, `ahead.rs`, `eng-sim/src/sim.rs`, 50 km origin rebasing (`f64` subtraction before `f32`), 86,400 s time wrap (`rem_euclid` / `f64` phases), or 0-ship / 20-ship bounds (`MAX_HULLS = 8` safely truncated).
