# Second reader: PR #75 (`m2/l11e-ship-look`)

- **Commit read:** `386ea0485814f14d5ca64a1a61337ce8c01fc6d0` (against `origin/m2/l11d-coast` `6154720`)
- **What was run:** Inspected pinned `naga-30.0.2` MSL/SPIR-V/HLSL/GLSL backends for `SmoothStep` emission, and ran Node reproductions of `sails.mjs` + `surface.wesl:119, 228` and `make-detailed-ship.mjs:265` deckhouse LOD geometry.

## Faults

1. **Undefined behavior in `smoothstep(0.32, 0.08, age)` (`edge0 > edge1`) on every wood surface** — `crates/eng-bevy/src/surface/surface.wesl:140` **(only read, verified against pinned `naga-30.0.2`)**.
   - Line 140 passes `low = 0.32 > high = 0.08` to `smoothstep` inside the `terms.grain.x + terms.grain.y > 0.0` wood-aging block.
   - Pinned `naga-30.0.2` translates `MathFunction::SmoothStep` straight to `metal::smoothstep` (`back/msl/writer.rs:2705`), `GlslStd450Op::SmoothStep` (`back/spv/block.rs:1612`), and `smoothstep` (`back/hlsl/writer.rs:3171`, `back/glsl/writer.rs:3244`) without reversing edges. Both Metal Shading Language (§6.6) and SPIR-V `GLSL.std.450` specify **undefined results** whenever `edge0 >= edge1`.
   - **Input/view:** Any wood surface (hull planking, deck, masts, spars, deckhouse) rendered on Metal (Apple M1) or Vulkan; replace with `1.0 - smoothstep(0.08, 0.32, age)`.

2. **Negative `diffuse_transmission` along every LOD 0 sail seam near the sail edges** — `crates/eng-bevy/src/surface/surface.wesl:119, 228` and `tools/cooker/src/sails.mjs:60, 66, 70` **(run)**.
   - PR #75 lowered LOD 0 seam `look` from `0.30` to `0.24` (`sails.mjs:66`) and subtracted `handled(u, v) <= 0.13` near edges (`sails.mjs:60, 70`).
   - **Input/view:** Any LOD 0 sail seam vertex within `0.025 m` of the head, foot, or leeches (`u = 0` or `v = 0`): `uv_b.y = 0.24 - 0.13 = 0.11`, giving `corner = saturate(1.0 - 0.11 * 2.0) = 0.78` (`surface.wesl:119`), so `1.0 - 1.3 * corner = -0.014` (`surface.wesl:228`) turns `pbr.material.diffuse_transmission` negative (subtracting backlit diffuse light). Fix with `max(0.0, 1.0 - 1.3 * corner)`.

3. **Deckhouse LOD 1/LOD 2 front-wall board overlaps and intersects the starboard half of the red companionway door** — `tools/cooker/make-detailed-ship.mjs:258, 265, 268` **(run)**.
   - Replacing the `k += count` loop with `groups(10, 3)` (`[[0,3], [3,3], [6,3], [9,1]]`) fixed outer overhang, but on the door wall (`side = +1`) group `[6, 3]` has center `x = +0.40 >= 0.34`, so it is NOT skipped.
   - **Input/view:** Detailed ship at LOD 1 or LOD 2 viewed from astern/aft-deck: group `[6, 3]` spans `x ∈ [+0.162, +0.638]` (`z ∈ [10.0725, 10.1075]`), cutting `0.158 m` across and `0.025 m` through the starboard red door panel (`x ∈ [+0.010, +0.320]`, `z ∈ [10.0825, 10.1175]`), while LOD 0 cleanly stops at `x = ±0.322`. `rig.test.mjs:47-56` only checks outer section AABBs and misses interior collisions.

## Checked and found solid
- `surface.wesl:221` (`diffuse_transmission *= 0.72 + 0.56 * patches - 0.2 * old`) stays within `[0, 0.54]` for `canvas.surface.json`'s `translucent: 0.42` **(only read)**.
- `surface.wesl:222-225` (`folds` normal bump) flips sign consistently across the two-sided sail faces (`face = +1` ridge vs `face = -1` hollow) **(only read)**.
- `groups(6, 3)` and `groups(8, 3)` on the deckhouse sides and roof fit within LOD 0's outer bounds (`<= 0.05 m`) **(run)**.
