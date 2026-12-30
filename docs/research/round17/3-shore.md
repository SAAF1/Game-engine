# Round 17.3 — The Sea by a Shore, the New Way

## Summary Architecture (Best on Top)

**Why shore falls back `[read]`:** `water/mod.rs:854,863,867,873` gates `corners` + `once` on `open = windy && prepared.floor.is_none()`. Static ground forces the `112,112`-tri `sea_mesh` (`grid.rs:21-22,210`) in `AlphaMask3d` with `discard` + premultiplied blend (`mod.rs:423,467-478`), shading hidden wave backs, buried sand, patches, and curls—**Storm by the shore 31.1 ms (~10 ms sea)**, **Sunset by the shore 18.1 ms (6 ms sea)** vs **1.3–4 ms** in open sea (`collab/gemini/ROUND17.md:9-15` `[read]`).

**Target pass order (one shade/pixel, pure deep cache, exact seabed blend):**
1. **`DepthPrepass` / `NormalPrepass` / `MotionVectorPrepass` (unchanged):** Opaque world writes `z_pre` (`normal.a = 1.0`). Deep `corners` (`ground.share == 0`) writes `z_pre` (`normal.a = 0.0`), discarding `see_through` (`ground.share > 0`, `water.wesl:2524,2534` `[read]`), keeping `Opaque3d` seabed unculled.
2. **`Opaque3d`:** Shades seabed, beach, rocks, piers, ships.
3. **`ShoreWaterDepth` (new, depth-only when `shore.exists()`):** Copy `prepass_depth` → `Depth32Float` `shore_depth`; draw shallow `corners` (`ground.share > 0`, skipping `inside_squares > 0.15` and `falling()`) with `GreaterEqual` + depth write. Early-Z kills buried sand and hidden troughs `[guess]`.
4. **`once` (`FROM_DEPTH`, `AlphaMask3d`, premultiplied blend):** Reads `z_pre`, `z_sh = shore_depth`, `normal_prepass.a`:
   - `z_sh > z_pre`: **shallow water**—blend over seabed, write `@builtin(frag_depth) = z_sh`.
   - `z_sh == z_pre && normal.a < 0.5`: **deep water** (existing `from_depth`, `hides = 1.0`).
   - Else: `discard`.
5. **`BreakerDepth` → `BreakerColor` (`Medium`, `< 26 m` curls):** Dedicated non-`CORNERS` `WaterMaterial`: depth-only (`GreaterEqual`), then forward color (`Equal`, `depth_write = false`).
6. **`Transparent3d` (`WetMaterial`, `Spray`):** Tests updated main depth (`water.wesl:2483`, `wet.rs:67-76` `[read]`).

---

## Four Hazards Once There Is Ground

### A. The Water's Edge (Shoreline Intersection & Dual Depth)
- **Breaks `[read]`:**
  - *Prepass deadlock:* `water.wesl:491-493,2524,2562` discards `see_through` (`ground.share > 0`, depth `< parts.x` ≤ `9 m`, `shore.rs:22-25`) so `Opaque3d` seabed draws (`mod.rs:465-466`). That leaves `normal_prepass.a == 1.0`, making `once` (`water.wesl:2168`) discard shallow water; writing shallow depth in `DepthPrepass` culls seabed.
  - *No depth write:* `once::over_everything` disables depth writes (`once.rs:92-97`), letting `WetMaterial` (`depth_bias = 1.0`, `wet.rs:67-76`) draw over shallow water (`water.wesl:2483`).
  - *`0–30 cm` lift vs rocks:* `above_beach` lifts thin vertices `+5 cm` (`water.wesl:1878,1890-1892`), recovered via `depth_ashore` (`water.wesl:1883-1886,2285-2289`), risking Z-fighting/floating lips against sub-`1 m` rocks (`shore.rs:125`).
  - *Seaward crest:* Shallow water occluding deep water (`normal.a < 0.5`) bleeds sky if blended, since deep water shades in the same `once` pass.
- **Fix:** Read `z_sh` and `z_pre` in `once` (`TRACED` proves simultaneous `prepass_depth` read + `frag_depth` write, `water.wesl:879,2138,2189` `[read]`). For `z_sh > z_pre`: force `hides = 1.0` if `normal.a < 0.5` (`water.wesl:2419-2420`); else reconstruct `at` (`z_sh`) and `ground_pos` (`z_pre`), subtract `above_beach` when testing `at.y - ground_pos.y` with `depth_ashore`, blend over seabed, write `frag_depth = z_sh`. Keep `ShoreWaterDepth` on when `show_depth != 0` (`mod.rs:345`, blend off only) so `water/tests/shore.rs` passes.

### B. Waves That Grow and Lean in Shallow Water (Shoaling & Refraction)
- **Breaks `[read]`:** `kept.rs:5-6,18,27,166` and `view_grid.wesl:227-228,438-439` cache `>= 2.0 m` tiles using deep `sqrt(9.81 * k)`. `Spacings::new` (`view_grid.rs:129-154`) and `Straight::new` (`corners.rs:42-65`) measure deep waves only, while `standing()`/`swash()` (`water.wesl:1714-1771`) grow crests `1.5×`, compress wavelength via `sqrt(g * H)` (`THINNEST = 0.15 m`, `shore.rs:33`), and steepen fronts (`0.42→0.16`). `CornerTerms::new` refines only `Patch`es (`corners.rs:132-147`); `corner()` omits `ashore()` (`water.wesl:328-357`); `GridTerms::and_coarser` uses open-sea `reach` (`view_grid.rs:292-304`); `from_depth()` always calls `look()` and passes deep `hit.slope` to `reach()` (`water.wesl:931-953,1288-1294,2179-2181`).
- **Fix:** Keep `kept.rs` + `view_grid.wesl` 100% deep-water. Run `ashore()` (no `falling()`) in `corner()` at Eulerian `at = grid.eye.xz + r * along`, skipping `look()`/`chop_at()` when `ground.share >= 1.0`. Non-curling `shore_water` has no horizontal shift (`water.wesl:1863` `[read]`), so `rest = mix(at - water.moved - drift, at, ground.share)` inverts in `from_depth()`. Add `Around`-style shore refinement (`gap_shore`) in `corners.rs:131-147` (`MOST_RINGS = 1792`, `MOST_SPOKES = 1024`, `corners.rs:20-22`); widen `GridTerms` `reach` to `max(1.5 * swell.height, 1.7 * run_up + 0.4)`. In `once`, skip `look()`/`mix_points()` where `ground.share >= 1.0` and blend `own` slope (`water.wesl:2290-2294`) into `hit.slope` before `reach()`.

### C. Corners Under the Sand (Buried Vertices, Dry Terrain, Swash)
- **Breaks `[read]`:** `Floor::from_triangles` filters `near` to `low < DRY (4.0 m)` (`shore.rs:27,113`) and uploads `heights = highest(near)` (`shore.rs:128,144`), leaving `land` CPU-only (`shore.rs:43,127,156`): hills `> 4 m` stay `DEEP = -1000.0`, so bilinear `floor_at()` (`water.wesl:1674-1678`) fakes a shoreline behind cliffs. Dropping single vertices where `y_water < y_ground` tears swash triangles (`water.wesl:1728-1734`). `highest()` marks pier decks dry (`shore.rs:206-225`, `water/README.md:62`); `z_pre` clips pilings, while water under decks needs deck colliders excluded from `Floor`.
- **Fix:** Set `heights[i] = DRY` where `land[i] >= DRY` before `travel_times()` (`shore.rs:127-135,252`). Never drop waterline vertices: `ShoreWaterDepth` (seeded with `prepass_depth`, no `discard` if `hull_count == 0`) early-Z rejects buried triangles while `+5 cm` lifted swash passes Z and clips in `once`. Vertex-cull only safely inland past `bed.height > 1.7 * run_up + 0.5` + 1 cell (`wet.wesl:68` `[read]`).

### D. The Curl (`breaker.*`) Laid on Top
- **Breaks `[read]`:** `topple()` + `boil()` (`breaker.wesl:3-5,58-68,109-125`, `water.wesl:1863`) shift water shoreward (`moved.x * ground.way`), stacking lip, roof, and trough over one `(x, z)`—non-invertible from depth—while `FROM_DEPTH` zeroes `across`/`upward` (`water.wesl:2198-2206`), breaking `on_lumps` foam (`water.wesl:2391-2395`). `breaker` squares share `water.0`'s `WaterMaterial` (`mod.rs:771,942-943`), so `CORNERS` returns before `part >= FIRST_SQUARE` (`water.wesl:264-278`); borders stitch to `sea_surface()` (`water.wesl:288-292,429-463`); `covered_by_patch()` returns `false` under `CORNERS` (`water.wesl:496-499`).
- **Fix:** Give `breaker` squares (`<= 26 m`, `<= 90k` tris, `breaker.rs:7,24`) a dedicated non-`CORNERS` `WaterMaterial`; omit `falling()` from `corners`; discard `inside_squares(at) > 0.15` in `ShoreWaterDepth` (`water.wesl:508,1774-1781`). Drop `sea_surface()` stitching: inside `inside_squares` (`depth <= parts.y`, `mod.rs:763`), `ground.share == 1.0` (`water.wesl:1681`), so refined `corners` (`NEAR_ERROR = 0.022 m`, `corners.rs:30`) matches `swash()` while `front_at` fades curls (`water.wesl:1800`). Run `BreakerDepth` (`GreaterEqual`) → `BreakerColor` (`Equal`, `depth_write = false`) after `once`: lips layer cleanly over `once` troughs and seabed with zero back-wall overdraw (`fall.clear + fall.heap` is opaque, `water.wesl:2419-2420`).

---

## Step-by-Step Build & Verification Order

1. **`Floor` dry clamp & `GridTerms` reach (`shore.rs:127-135`, `view_grid.rs:292-304`):** Clamp `heights[i] = DRY` when `land[i] >= DRY`; widen `reach` for shoaling/`run_up`. *Gate:* Unit test asserts `nodes[i].x == DRY` behind a `> 4 m` cliff; `shore.rs` tests pass.
2. **Shore-refined `corners` forward (`corners.rs`, `water.wesl:328-357`, `mod.rs:854-892`):** Enable `cornered` on shore (`from_depth = false`, `curls = 0`, `Low`); add `ashore()` (no `falling()`) in `corner()` and shore refinement in `CornerTerms::new`. *Gate:* `no_wall_of_water_stands_on_the_beach`, `a_rising_wave_is_light_and_green_at_its_top` (`water/tests/shore.rs`) pass; smooth crests, zero tears, exact hull water without `patch_mesh`es (`mod.rs:921`).
3. **`ShoreWaterDepth` pass (`once.rs`, `water.wesl`):** Copy `prepass_depth` → `shore_depth`; draw shallow `corners` depth-only (`ground.share > 0`, skipping `inside_squares > 0.15`). *Gate:* Debug mask (`z_sh > z_pre`) shows exact shallow silhouette, zero cliff leakage, zero `ground.share == 0` crack, zero rock spikes.
4. **Dual-depth `once` + `frag_depth` (`once.rs`, `mod.rs`, `water.wesl:930-953,2168-2210`):** Enable `from_depth` on shore (`Low`) with dual-depth read, seaward `normal.a < 0.5` opaque guard, `own` slope before `reach()`, `frag_depth`. *Gate:* `no_line_is_drawn_along_the_waters_edge`, `the_beach_is_wet_as_far_as_the_waves_came` pass; zero sky bleed; `WetMaterial` hidden under swash; Mac `Storm`/`Sunset` (`Low`) sea time drops.
5. **Layer `BreakerDepth` → `BreakerColor` (`mod.rs:761-775,942-943`, `water.wesl:278-295`):** Separate non-`CORNERS` `WaterMaterial`, drop `sea_surface()` stitching, run `BreakerDepth` (`GreaterEqual`) → `BreakerColor` (`Equal`) after `once` (`Medium`). *Gate:* `waves_curl_over_near_the_camera_without_holes` passes; close-up confirms overhanging lip, hollow, rolling foam (`across`/`upward`), invisible `26 m` seam.
6. **Delete coarse shore fallback (`mod.rs:854,873`, `water.wesl:288-292,429-471`):** Remove `prepared.floor.is_none()` from `open` and `sea_surface` shore stitching (keep `sea_mesh` only if non-windy seas remain). *Gate:* All 5 `water/tests/shore.rs` tests + Gate 5 pass; `SeaDrawn` logs `"colored once for each pixel"`; M1 Pro `Storm`/`Sunset by the shore` sea cost approaches open-sea `1.3–4 ms` `[guess]`.
