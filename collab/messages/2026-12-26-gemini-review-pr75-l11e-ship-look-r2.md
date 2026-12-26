# Second reader (R2): PR #75 (`m2/l11e-ship-look`)

- **Commit read:** `9fc3224c0edfd28bafdb14b52e48fe118f761e5f` (against `origin/m2/l11d-coast` `db2c892`; prior review at `386ea04`)
- **What was run:** Ran `node make-detailed-ship.mjs` on both `386ea04` (R1) and `9fc3224` (R2) to measure LOD triangle counts, verified `deckhouse()` LOD 1/2 front-wall board coordinates via `node`, and inspected `fff1bd9`, `2f6c59f`, and `9fc3224`.

## Round 1 faults — status
- **Fixed:** `smoothstep(0.32, 0.08, age)` Metal/Vulkan UB (`crates/eng-bevy/src/surface/surface.wesl:143`, fixed across `2f6c59f` and `9fc3224` to `(1.0 - smoothstep(0.08, 0.32, age)) * saturate(terms.variation * 1.4)` — the precedence bug briefly introduced in `2f6c59f` is fixed in `9fc3224`).
- **Fixed:** Negative `diffuse_transmission` along LOD 0 sail edges (`crates/eng-bevy/src/surface/surface.wesl:231`, fixed in `fff1bd9` with `max(0.0, 1.0 - 1.3 * corner)`).
- **Unfixed:** Deckhouse LOD 1/LOD 2 front-wall board overlapping the starboard companionway door (`make-detailed-ship.mjs:265`).

## Remaining / new faults

1. **Unfixed from R1: Deckhouse LOD 1/LOD 2 front-wall board group `[6, 3]` still overlaps and intersects the starboard half of the red companionway door** — `tools/cooker/make-detailed-ship.mjs:258, 265, 268` **(run)**.
   - On the door wall (`side = +1`), `groups(10, 3)` yields `[[0, 3], [3, 3], [6, 3], [9, 1]]`. Group `[6, 3]` has center `x = +0.400 >= 0.34`, so it is NOT skipped.
   - **Input/view:** Detailed ship at LOD 1 or LOD 2 viewed from astern/aft-deck: ochre board `[6, 3]` spans `x ∈ [+0.162, +0.638]` (`z ∈ [10.0725, 10.1075]`), cutting `0.158 m` across and `0.025 m` through the starboard red door panel (`x ∈ [+0.010, +0.320]`, `z ∈ [10.0825, 10.1175]`), while LOD 0 stops cleanly at `x = ±0.322`.

2. **Inherited from base PR #70 (`2ee7194`): `surface.wesl:192` still zeroes patina on all non-ground exterior ship crevices (`corner >= 0.75`)** — `crates/eng-bevy/src/surface/surface.wesl:192` **(only read)**.
   - Any ship material with `terms.patina > 0.0` (wood, copper, iron) at deep exterior corners (`uv_b.y <= 0.125`) gets `patina *= 0.0` from `max(ground, 1.0 - smoothstep(0.5, 0.75, corner))`.

## Checked and found solid
- Keeping per-plank and per-cloth tone cuts at LOD 2 (`2f6c59f`, `make-detailed-ship.mjs:59, 82, 123`, `sails.mjs:61-65`) increased LOD 2 triangles only modestly: `36,260 -> 38,304` (`+2,044`, `+5.6%`, `detailed_ship.glb` `20.7 -> 20.8 MB`), with LOD 0 (`278,838`) and LOD 1 (`103,222`) unchanged **(run)**.
- `9fc3224`'s wood darkening formula `(1.0 - smoothstep(0.08, 0.32, age)) * saturate(terms.variation * 1.4)` restores exact mathematical equivalence to the original intent without `edge0 > edge1` UB **(only read)**.
