# Dynamic Lighting Brainstorm & Critique

**Goal:** Dynamic lighting for any game on Bevy `0.20.1`, MacBook Pro M1 Pro (`16 GB`, `2560x1440`, no RT hardware), `60 FPS` in battle, **<= 2 ms** total new GPU light time. One system covering doors, breaking walls, carried lamps, and moving/tilting rooms.

**Tags:** `[source]` (linked), `[worked out]` (sums shown), `[guess]` (estimate, not measured).

**M1 Pro `[source]`:** 14–16 GPU cores (no HW RT), `4.58–5.3 TFLOPS` FP32, `200 GB/s` unified memory ([14-core](https://www.notebookcheck.net/Apple-M1-Pro-14-Core-GPU-Benchmarks-and-Specs.576651.0.html), [16-core](https://www.notebookcheck.net/Apple-M1-Pro-16-Core-GPU-Benchmarks-and-Specs.581797.0.html), [M1](https://en.wikipedia.org/wiki/Apple_M1)). At `2560x1440 = 3,686,400` px `[worked out]`, `2 ms` caps raw traffic at `200 GB/s * 0.002 s = 400 MB/frame` `[worked out]` (`~240–280 MB` usable `[guess]`).

---

## Part 1: Brainstorm (7 Different Approaches)

### 1. Screen-Space GI (SSGI) + Bent-Normal Sky Occlusion
- **How:** March half-res depth-buffer rays for color bounce; use GTAO bent normals to block sky.
- **Look / Fails:** Sharp corner bounce, but blind off-screen — look down and the sunlit wall behind you vanishes; dark rooms leak sky when the ceiling leaves view.
- **Cost:** `1.17 ms` at 1080p on RTX 2080 Ti `[source]` ([arXiv:2007.14394 Table 1](https://ar5iv.labs.arxiv.org/html/2007.14394)); `~1.0–1.5 ms` half-res on M1 Pro `[guess]`.
- **Doors / breaks / moving rooms:** Instant (reads depth), but never knows if a room is sealed.

### 2. Per-Object Coarse Wall Map + 3D Probe Grid (`LIGHT-PLAN.md` family)
- **How:** Each large object holds a coarse wall/albedo map and a 3D light-probe grid. A few probes/frame trace software rays through the map; multi-bounce reads last frame's grid. Surfaces, reflections, characters, and air all read it.
- **Look / Fails:** Stable 360° bounce and truly dark interiors; fails on thin-wall leaks, coarse-voxel blur, and memory bloat outdoors/in caves.
- **Cost:** `~1.1–2.0 ms` on M1 Pro `[worked out + guess]` (Part 2.4).
- **Doors / breaks / moving rooms:** Moving/tilting is free in object space (if normals rotate). Doors/breaks patch a few cells, then probes converge.

### 3. Analytic SDF-Primitive DDGI + Contact GI
- **How:** Approximate blockers as analytic boxes/planes/cylinders (`4 KB` for Sponza's `43` primitives `[source]` [arXiv:2007.14394 Sec. 3.1](https://ar5iv.labs.arxiv.org/html/2007.14394)). Probes sphere-trace in L1 cache; pixels do amortized SDF visibility (`<= 0.25` tests/px `[source]` Sec. 3.4).
- **Look / Fails:** Near-zero leaks even on thin curtains, but hand-authoring primitives fails on arbitrary meshes, caves, and destruction.
- **Cost:** `1.67 ms` at 1080p on RTX 2080 Ti `[source]` (Table 1); `~1.5–2.2 ms` at 1440p on M1 Pro `[guess]`.
- **Doors / breaks / moving rooms:** Easy for rigid doors/moving rooms; awkward for arbitrary wall breaks.

### 4. Sparse Surface-Hash Radiance Cascades (Split RC)
- **How:** Hash 3D probes **only on visible surfaces**; split rays into `4` distance-interval cascades (`2x` spacing, `4x` directions, `4x` range `[source]` [pmndrs/gi SPEC](https://github.com/pmndrs/gi/blob/main/docs/radiance-cascades/SPEC.md)) and merge far-to-near.
- **Look / Fails:** Crisp near bounce, no wasted air probes; fails on software-BVH cost, memory (`28–157 MiB` `[source]` [pmndrs/gi#43](https://github.com/pmndrs/gi/issues/43)), and has no mid-air fog/dust lookup.
- **Cost:** `1.85 ms` (`512²`) and `7.67 ms` (`1024²`) on RTX 3080 Laptop `[source]` (ResearchGate excerpt of `2607.20384`); `> 3–5 ms` at 1440p on M1 Pro software BVH `[guess]`.
- **Doors / breaks / moving rooms:** Tracks BVH updates; moving rooms need local keys or full re-trace.

### 5. Teardown-Style Mipped Binary Volume + Direct Sky-AO & Area Shadows (No Bounce)
- **How:** Pack solids into one 3-mip binary 3D texture (`2x2x2` bits/byte). Shoot `2` sky-AO rays/px and `1` jittered shadow ray/px per lamp, then denoise — **zero bounce** `[source]` ([Teardown Breakdown](https://juandiegomontoya.github.io/teardown_breakdown.html)).
- **Look / Fails:** Instant dark rooms and soft area shadows, but zero color bounce, `~200 MB` global volume `[source]` (same link), and cannot tilt rooms without re-voxelizing.
- **Cost:** `~1.5–2.5 ms` half-res + denoise on M1 Pro `[guess]`.
- **Doors / breaks / moving rooms:** Instant (1-frame) for breaks/doors; bad for tilting rooms.

### 6. [Unusual] Live Portal Area Lights + Coarse Room Radiosity
- **How:** Turn every window, doorway, and breach into a live area light sampling outside sun/sky, plus `20–100` `[guess]` wall patches per room for 1–2 bounces.
- **Look / Fails:** Leak-free, razor-sharp window shafts in neat architecture; breaks down in forests, caves, rubble, and open streets where rooms/portals aren't well-defined.
- **Cost:** `~0.3–0.6 ms` `[guess]` (`2–6` area portals/px + tiny patch solve).
- **Doors / breaks / moving rooms:** Instant for doors and moving rooms; arbitrary breaks need live hole detection.

### 7. [Unusual] Oriented Surface Surfels (No 3D Air Grid) + Local Voxel Visibility + Froxels
- **How:** Place `4,000–8,000` `[guess]` oriented discs (`30–50 cm` `[guess]`) directly on geometry faces (separate front/back). Amortize software rays through a binary face map; shade from same-normal surfels; feed fog via froxels.
- **Look / Fails:** Zero thin-wall leaks and zero wasted air/rock probes, but harder to maintain (spatial hash + reseeding on damage) and characters/dust still need a 3D fallback.
- **Cost:** `~1.2–1.8 ms` on M1 Pro `[guess]`.
- **Doors / breaks / moving rooms:** Surfels ride on body transforms; wall breaks delete old surfels and seed cut faces.

---

## Part 2: Attacking `LIGHT-PLAN.md`

### 1. Strongest reason it will fail or disappoint
1. **Stock Bevy `0.20.1` `IrradianceVolume` breaks the plan's assumptions.** Reading pinned `v0.20.1` source:
   - **Tilting rooms break:** [`irradiance_volume.wesl`](https://github.com/bevyengine/bevy/blob/v0.20.1/crates/bevy_pbr/src/light_probe/irradiance_volume.wesl) puts *position* in local space (`light_from_world * world_position`), **but indexes the 6 cube faces with world-space `N`** (`N < vec3(0.0)`, `NN = N * N`) — it never rotates `N` `[source]`.
   - **Zero leak checks:** Plain trilinear sample — no normal offset, validity mask, or wall test `[source]`.
   - **Broken sky fallback & bright reflections:** [`pbr_functions.wesl`](https://github.com/bevyengine/bevy/blob/v0.20.1/crates/bevy_pbr/src/render/pbr_functions.wesl) unconditionally sets `found_diffuse_indirect = true` (killing sky outside volumes) and never dims `environment_light.specular` `[source]`.
   - **8-volume cap:** `MAX_VIEW_LIGHT_PROBES = 8` in [`light_probe/mod.rs`](https://github.com/bevyengine/bevy/blob/v0.20.1/crates/bevy_pbr/src/light_probe/mod.rs) `[source]`.
2. **Binary `solid.rs` cannot shade hits.** `crates/eng-sim/src/solid.rs` outputs only `Vec<bool>` and skips `Ground`/`FromModel`. Ray hits need **albedo + direct light + emission**, or colored bounce cannot exist.

### 2. Thin-wall leaks (planks, doors, sheet metal, tents): cheapest real cure
`TASK-L5-light-trial.md` (`m2/l5-light-trial`) already measured **3–4x leaks** at `0.5 m` probes `[source]`. Shifting probes off walls cannot fix a `2 cm` door or tent — opposite probes still blend across it.

**Cheapest working cure:**
1. **6-bit face blockers per 20 cm cell (`±X, ±Y, ±Z`):** A `2 cm` plank or tent sets only the shared face between two cells — no `40 cm` stair bloat, narrow windows stay open.
2. **Half-res wall-checked 8-probe gather:** Reject any of the 8 surrounding probes if a 1–3 step ray through the wall/face map is blocked. Amortize `8` tests/px to `0.25` tests/px via half-res checkerboard + bilateral upsample — proven leak-free on thin curtains in [arXiv:2007.14394 Sec. 3.4](https://ar5iv.labs.arxiv.org/html/2007.14394) `[source]`. (Cheaper fallback if `~0.35 ms` `[guess]` is tight: per-probe radial depth + depth² Chebyshev visibility, [idTech 8 p. 21](https://advances.realtimerendering.com/s2025/content/SOUSA_SIGGRAPH_2025_Final.pdf) `[source]`, though slightly softer on paper-thin walls.)

### 3. Are 20 cm and 50 cm right? The sums
Assume `4 B/cell` wall map (`RGB` albedo + `8-bit` solid/face/emissive; `1 B` if binary), `48 B/probe` (`6 × RGBA16F`; `24 B` if `RGB9E5`), updating `1,024` probes/frame at `60 FPS` (`2,048` for the cave). All table numbers are `[worked out]`:

| Scene (bounds) | 20 cm cells | Wall RAM (`1 B`/`4 B`) | 50 cm probes | Probe RAM (`RGBA16F`/`RGB9E5`) | Full sweep |
|---|---:|---:|---:|---:|---:|
| **House** (`10x8x6 m`) | `50x40x30 = 60k` | `60 KB`/`240 KB` | `20x16x12 = 3,840` | `184 KB`/`92 KB` | `3.8 f` (`63 ms`) |
| **60 m ship, hull** (`60x14x12 m`) | `300x70x60 = 1.26 M` | `1.26`/`5.04 MB` | `120x28x24 = 80,640` | `3.87`/`1.94 MB` | `78.8 f` (`1.31 s`) |
| **60 m ship + masts** (`60x14x35 m`) | `300x70x175 = 3.68 M` | `3.68`/`14.7 MB` | `120x28x70 = 235k` | `11.3`/`5.64 MB` | `229.7 f` (`3.83 s`) |
| **Cave** (`80x40x25 m`) | `400x200x125 = 10 M` | `10`/`40 MB` | `160x80x50 = 640k` | `30.7`/`15.4 MB` | `312.5 f` (`5.21 s`) @ 2k/f |

**Verdict:** `20 cm` works for rooms only with face blockers; in a cave (`80x10x6 m = 4,800 m³` tunnel in `80,000 m³` = `94%` solid rock `[worked out]`), dense voxels waste `~38 MB` `[worked out]` — use sparse `8x8x8` bricks (like [Smolder p. 58](https://advances.realtimerendering.com/s2026/content/AlexanderMueller_Smolder_Siggraph26.pdf) `4x4x4` bricks `[source]`). `50 cm` probes fit rooms (`60 cm` in *007 First Light*, [Smolder p. 14](https://advances.realtimerendering.com/s2026/content/AlexanderMueller_Smolder_Siggraph26.pdf) `[source]`), but dense uniform grids fail on ships/caves (`1.3–5.2 s` lag). Skip solid probes and prioritize dirty probes.

### 4. M1 Pro cost (`2560x1440`, 60 FPS, <= 2 ms)
1. **Probe trace:** `1,024 × 32 = 32,768` rays/frame; `5 m / 0.2 m = 25` steps → `819,200` voxel reads (`3.28 MB` raw @ `4 B`, L2-cached) + `32.8k` hit evals (`~27 M` ops vs `4.6 TFLOPS`) `[worked out]`. Latency-bound: **`~0.25–0.50 ms`** `[guess]` (vs idTech 8 `0.08 ms` `[source]` p. 32; SDFDDGI `0.70 ms` for ~10k probes on 2080 Ti `[source]` Table 1).
2. **Diffuse lookup + leak cure (`3.69 M` px):** Stock Bevy does `3` trilinear `RGBA16F` reads/px = `11.06 M` samples (`~35–50 MB` with ~15x cache reuse `[worked out]`) ≈ `~0.20–0.35 ms` `[guess]`. Half-res checkerboard wall checks (`0.25 * 3.69 M = 0.92 M` checks `[worked out]`) + bilateral upsample: **`~0.35–0.60 ms`** `[guess]`. (Full-res `8` checks/px = `29.5 M` checks `[worked out]` ≈ `1.0–1.8 ms`, over budget `[guess]`.)
3. **Reflection dimming:** `refl = (refl / probeIrr) * frameIrr` ([idTech 8 p. 27](https://advances.realtimerendering.com/s2025/content/SOUSA_SIGGRAPH_2025_Final.pdf) `[source]`): **`~0.05 ms`** `[guess]`.
4. **Froxel air/dust:** `160x90x64 = 921,600` froxels (`16x16` px tiles). `3 × RGBA16F` = `22.1 MB` `[worked out]`. Shadow + probe read + 64-slice march + `3.69 M` screen reads: **`~0.50–0.85 ms`** `[guess]`. (Stock Bevy [`volumetric_fog.wesl`](https://github.com/bevyengine/bevy/blob/v0.20.1/crates/bevy_pbr/src/volumetric_fog/volumetric_fog.wesl) raymarches per pixel and ignores `IrradianceVolume` `[source]`.)
5. **Total:** **`1.10–2.00 ms`** `[worked out + guess]`. Fits `2.0 ms` barely — and battle is currently `57 FPS` (`17.54 ms`, `0.87 ms` over `16.67 ms` `[worked out]` from `LIGHT-PLAN.md` `[source]`), so `~2.9 ms` `[worked out]` must be saved elsewhere first.

### 5. Large outdoor places, forests, and towns
Per-object `50 cm` grids do not stretch: a `500x500x40 m` town needs `1000x1000x80 = 80 M` probes × `48 B = 3.84 GB` `[worked out]`. Use a **two-tier grid** ([idTech 8 p. 16](https://advances.realtimerendering.com/s2025/content/SOUSA_SIGGRAPH_2025_Final.pdf), [Smolder p. 14](https://advances.realtimerendering.com/s2026/content/AlexanderMueller_Smolder_Siggraph26.pdf) `[source]`): a **4-cascade camera clipmap** outdoors (`32x32x12 × 4 = 49,152` probes = `2.36 MB` @ `RGBA16F`, `1/2/4/8 m` spacing → `256 m` reach `[worked out]`) + local `0.5 m` grids only for interiors/moving bodies. For forests, store `4-bit` voxel transmittance so canopies dapple light instead of turning into dark boxes.

### 6. Many lamps at night, muzzle flashes, and fire
- **Direct light stays direct:** Clustered forward lighting for pixels + a small world-space light grid (`16³` cascades, `~0.1–0.2 ms` in [idTech 8 pp. 13–14](https://advances.realtimerendering.com/s2025/content/SOUSA_SIGGRAPH_2025_Final.pdf) `[source]`) for probe ray hits.
- **Dirty-probe queue:** Moving lamps, doors, and breaks push probes within `3–5 m` to the front of the `1,024`/frame queue with higher blend weight.
- **Analytical flash splat:** A `50 ms` muzzle flash lasts `50 / 16.67 = 3` frames `[worked out]` — inject a direct distance/wall-attenuated bounce boost into probes within `4 m` (`~0.03 ms` `[guess]`).
- **Steady lamps:** Optionally cache compact probe hit surfels to relight without re-casting rays ([AC Shadows p. 22](https://advances.realtimerendering.com/s2025/content/Advances%202025%20-%20Raytracing%20the%20world%20of%20Assassin's%20Creed%20Shadows.pdf) `[source]`).

### 7. Step order & what to cut
- **Move Step 4 (Auto-exposure) into Step 1** (`~0.1 ms` `[guess]`): you cannot judge dark rooms vs sunlit windows without it.
- **Build the custom probe shader + leak cure + reflection re-fit *before* the GPU ray tracer.**
- **Cut:** Drop stock Bevy `VolumetricFog` (use one `160x90x64` froxel grid for Step 3); pull Step 5 (surface scatter) out of GI into material shaders; defer `> 2` bounces and glossy RT specular (shipped **off** on consoles in [idTech 8 p. 28](https://advances.realtimerendering.com/s2025/content/SOUSA_SIGGRAPH_2025_Final.pdf) `[source]`).

---

## Part 3: Sources We Couldn't Open

1. **idTech 8 GI (Tiago Sousa, SIGGRAPH 2025)** — [PDF](https://advances.realtimerendering.com/s2025/content/SOUSA_SIGGRAPH_2025_Final.pdf) (opened in full, pp. 1–38). Requires HW RT (min Xbox Series S, p. 3). World Light Grid (`16³ × 8`, 30 MB, `~0.1–0.2 ms`, pp. 13–14), Cascaded Irradiance Volumes (`16³ × 6` + 100 local `10³`, `8x8` octahedral atlas, 30–64 MB, `0.08 ms` update, pp. 16–21), 25 cm Radiance Cache (14 MB, pp. 18–20), ½×½ or ¼×¼ Final Gather (pp. 22–23), reflection re-fit `Refl / ProbeIrr * FrameIrr` (p. 27; RT specular ~2 ms off on consoles, p. 28), 2-band SH Froxels (25–50 MB, p. 29). **Measured (p. 32) `[source]`:** XSS 900p `2.11` serial / `1.71 ms` async (`0.38` world + `0.20` cache + `0.08` probes + `0.60` gather + `0.208` denoise + `0.65` upscale); XSX 1440p `1.9 / 1.4 ms`; PS5 1440p `2.05 / 1.55 ms`; RTX 4080 4K `1.7 ms`.
2. **Assassin's Creed Shadows (Leblanc & Conte, SIGGRAPH 2025)** — [PDF](https://advances.realtimerendering.com/s2025/content/Advances%202025%20-%20Raytracing%20the%20world%20of%20Assassin's%20Creed%20Shadows.pdf) (**opened pp. 1–33; slides 34+ including final timings were truncated and could not be extracted**). **Non-RT fallback (XSS & 60 fps Performance mode, pp. 5–7) `[source]`:** Baked sparse `0.5–2 m` probes across `256 km²`, `33` keyframes (11 times × 3 seasons), **5 days bake, 10 GB disk** (vs 624 days / `1.9 TB` uniform 1 m, p. 5) + SSR + relightable local cubemaps (p. 7). **RT mode (30 fps Quality, pp. 11–33) `[source]`:** screen-space → coarse BVH → `73 MB` octahedral probe atlas with compressed per-probe G-buffer for ray-free relighting (p. 22).
3. **Split Radiance Cascades (`arXiv:2607.20384`)** — **Direct arXiv PDF/HTML could not be opened.** Verified via [arXiv abstract](https://arxiv.org/abs/2607.20384), ResearchGate excerpt, and [pmndrs/gi](https://github.com/pmndrs/gi/blob/main/docs/radiance-cascades/SPEC.md). **No RT HW needed in algorithm:** `pmndrs/gi` runs software-BVH WGSL on Apple Silicon (`28–157 MiB` history `[source]` [pmndrs/gi#43](https://github.com/pmndrs/gi/issues/43)). **Measured (ResearchGate excerpt) `[source]`:** `1.85 ms` (`512²`), `7.67 ms` (`1024²`) on RTX 3080 Laptop (full stage breakdown unverified).
4. **SDF-based DDGI (`arXiv:2007.14394`)** — [ar5iv HTML](https://ar5iv.labs.arxiv.org/html/2007.14394) (opened in full). Hand-authored SDFs (`4 KB` Sponza, Sec. 3.1), half-res checkerboard SDF visibility (`<= 0.25` tests/px, Sec. 3.4), Contact GI (Sec. 3.5). **Measured (Table 1, 1080p, RTX 2080 Ti) `[source]`:** **SDFDDGI `1.67 ms`** (`0.70` update + `0.41` contact + `0.56` shade) vs SSGI `1.17`, RTXGI `3.98`, RTGI `4.13`, VXGI `5.24 ms`.
5. **SIGGRAPH 2026 Advances** — [s2026 index](https://advances.realtimerendering.com/s2026/index.html) (opened in full):
   - **Smolder (*007 First Light*)** — [PDF](https://advances.realtimerendering.com/s2026/content/AlexanderMueller_Smolder_Siggraph26.pdf) (opened pp. 1–91; **pp. 92+ timings truncated**). Reveals 3-cascade DDGI (`64x64x16`, `60 cm` min spacing, p. 14), sparse `4x4x4` 4-bit bricks + `4x4x2` bitmask (pp. 58–63), 4-moment 16-bit MBOIT shadows (80 b/texel, ~30% normal shadow cost, async compute, pp. 44–45, 89), context light bitmasks (p. 85), 1 DDGI sample/volume (p. 84) `[source]`.
   - **VRRT (*COD MW4*)** — [PDF](https://advances.realtimerendering.com/s2026/content/SIGGRAPH2026%20-%20Micha%C5%82%20Olejnik%20-%20Variable%20Rate%20Ray%20Tracing%20in%20COD%20MW4.pdf) (opened pp. 1–67; **pp. 68+ timings truncated**). HW RT + hybrid baked/RTGI (p. 10); disocclusion supersampling, blue-noise undersampling, bucket+ring load balancer, `8x8` temporal-gradient pre-pass (pp. 11, 56–57) `[source]`.
   - **ORCA (EA SEED)** — **436 MB PPTX only; could not be opened.** Press summary notes a history-free HW path-tracing cache hitting `60 FPS` at `864p` on PS5 Pro ([Tech Vogue](https://techvogue.blog/blog/how-ea-seeds-orca-brings-single)) `[source]`.
6. **Teardown (Dennis Gustafsson)** — [Frame Breakdown](https://juandiegomontoya.github.io/teardown_breakdown.html) & [Voxagon Blog](https://blog.voxagon.se/2024/12/29/year-summary.html) (opened in full). OpenGL 3.3, no RT HW, no compute, **zero GI bounce**: `~200 MB` 3-mip `2x2x2` binary world texture, 2 sky-AO rays/px + 1 shadow ray/px per area light + quarter-res volumetric raymarch + 12-tap Poisson bilateral + 50% temporal blend `[source]` (no published per-pass ms table).

---

## Part 4: The Pick

### Recommendation: Keep `LIGHT-PLAN.md`'s core, with 4 surgical upgrades
Coarse wall/albedo map + live probe grid is the **best option** for no-RT M1 Pro at `<= 2 ms`. Every rival breaks a hard limit: **SSGI** fails off-screen; **analytic SDFs** fail arbitrary meshes/breaks; **Split RC** misses `2 ms` in software and skips fog; **Teardown** has zero bounce and breaks on tilting rooms; **portals** fail in forests/caves; **surfels** are closest runner-up (zero thin-wall leaks) but add hash/reseed complexity and still need a 3D air grid.

**Four upgrades:**
1. **Custom probe-lookup shader from Day 1:** Rotate `N` into local space, run half-res wall-visibility weighting (or Chebyshev depth), clean sky fallback, and idTech 8 reflection re-fit.
2. **Sparse `8x8x8` wall bricks (`RGB` albedo + 6-bit face blockers + 4-bit opacity/emissive):** Fixes thin walls and foliage, cuts cave RAM `~10x` `[worked out]`.
3. **Two-tier probes:** `4`-cascade clipmap (`1–8 m`) outdoors + `0.5 m` local grids on interiors/moving bodies.
4. **Dirty-probe queue + analytical flash splat + one `160x90x64` froxel air grid + auto-exposure in Step 1.**

### Smallest test that could prove it wrong (on land first)
One **`8x6x4 m` room** in `sandboxes/land` (no ship, no water): a **2 cm thin wall** between bright sun and a dark interior, a **swinging door**, a **20 cm breakable hole**, a **sunlit red floor**, a **glossy panel**, a **carried lamp** at night, and a **15° tilt** toggle. Compare against `eng-light/src/truth.rs` and time on M1 Pro at `2560x1440`.

**Proved wrong if any fails:**
- Worst-10% thin-wall leak `> 1.5x` truth (down from `3–4x` in `TASK-L5` `[source]`).
- Door/break takes `> 0.4 s` to reach `80%` of new truth.
- `15°` tilt shifts interior light `> 10%`.
- GPU time (probes + leak-safe lookup + reflection re-fit + auto-exposure) `> 1.2 ms` (leaving `2.0 - 1.2 = 0.8 ms` `[worked out]` for froxels).

### The ONE thing in `LIGHT-PLAN.md` to change first
**Stop planning around stock Bevy `0.20.1` `IrradianceVolume`.** Its shader fails on tilted normals, leaks across thin walls, kills sky outside bounds, ignores reflections, and caps at `8` volumes. Write our own probe-lookup shader (and move auto-exposure into Step 1) *before* writing a single probe ray tracer.

---

### Addendum: Compact `1 MB` 3D World-Space Radiance Hash (hit-point cache option)
If storing per-voxel RGB albedo + direct shading in a dense 3D wall map grows awkward for complex meshes or large caves, a **fixed-size 3D spatial-hash radiance cache** (same family as [idTech 8 pp. 18–20](https://advances.realtimerendering.com/s2025/content/SOUSA_SIGGRAPH_2025_Final.pdf) `14 MB` cache `[source]`, shrunk to **`1.00 MB`** in [rayzero](https://github.com/jacksonjp0311-gif/rayzero), MIT `[source]`) is a strong alternative for shading probe ray hits:
- **Layout:** `65,536` fixed-point atomic cells (`1,048,576 B` = `1.00 MB` `[worked out]`), keyed by `hash(floor(pos / cell_size), cube_face(normal))` (using object-local coordinates for moving/tilting bodies) with `0.80` temporal decay and `4x` rotating pixel subsampling to avoid L2 atomic contention `[source]`.
- **How it helps our probe plan:** Instead of storing full albedo in every 20 cm wall voxel, the main raster pass (already shading visible surfaces with exact materials, shadows, and lamps!) deposits live outgoing radiance into the `1 MB` hash; probe rays keep a tiny binary/face-mask wall map for visibility and look up hit radiance straight from the hash (`O(1)` lookup, zero voxel-albedo sync). *Note:* `rayzero`'s own per-pixel 1-spp denoiser (`15.5 ms` at 1080p on Radeon 8060S `[source]`) is far too heavy for M1 Pro—only this `1 MB` world-space radiance hash pattern is relevant to us.

### Addendum 2: Nested 12-Cone Sky-Visibility Clipmap (outdoor overhangs & forests)
For the outdoor clipmap tier in Part 2.5, [`3merillon/mote`](https://github.com/3merillon/mote) (MIT; `src/shaders/sky-cones.wgsl`, `sky-grid.wgsl`, verified running on Apple M1 `[source]`) shows a ~35-line WGSL pattern that needs zero ray-tracing hardware and zero denoiser:
- **Layout:** Camera-centered nested clipmaps of `16³` probes + `36³` coarse density grids per scale, snapped in integer probe steps so lighting never swims when moving `[source]`.
- **Update:** Each probe marches **12 staggered hemisphere cones** (4 low, 4 mid, 4 high), taking just **2 trilinear density taps per cascade** (`2.0` and `3.1` cells along each cone), accumulating `min()` outward with early-out (`< 0.002`), stored in `rgba8unorm` (`12 B/probe` `[worked out]`) `[source]`.
- **How it helps our plan:** Gives smooth, noise-free dynamic sky occlusion under cliffs, bridges, overhangs, streets, and tree canopies on M1 Pro, cleanly feeding our outdoor clipmap tier while local `0.5 m` probe grids handle interiors and moving bodies. *Note:* Pass on `mote`'s Gaussian-splat planet renderer (`4.18 GB` GPU RAM `[source]`); only `sky-cones.wgsl` + `sky-grid.wgsl` apply.


