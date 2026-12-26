# Second reader (R2): PR #70 (`m2/l11d-coast`)

- **Commit read:** `db2c892a14824c02e7ce4c23a3bcc09e842f9710` (against `origin/main` `a1780f1`; prior review at `74a5152`)
- **What was run:** `node` evaluation of `origin/pr-70:tools/cooker/make-shore.mjs` `drawn(x, z)` at grid boundaries and `landSolids()` convex-hull tops against `drawn(x, z)` across all cells, plus audit of `surface.wesl`, `look.rs`, and `package.rs` (`db2c892`).

## Round 1 faults — status
- **Fixed:** Hardcoded `8x` anisotropy in `models.rs` moved to `look.rs:94` (`sharpen`), scaling `DefaultGltfImageSampler` by `Quality` (`Low: 4`, `Medium: 8`), and rock collisions (`make-shore.mjs:551-562`) now wrap each rock's actual displaced mesh corners via `outermost(rockCorners(...))`.
- **Partially fixed:** Ground collision mismatch shrank from `0.571 m` to `0.408 m` in the fine band (still > `0.2 m`).
- **Unfixed:** `surface.wesl` patina crevice suppression and `untile` green/straw tint on grey pebbles.

## Remaining / new faults

1. **New `drawn(x, z)` returns `-Infinity` along the north edge (`z >= 260`)** — `tools/cooker/make-shore.mjs:115-132` **(run)**.
   - Line 116 computes `j = clamp(ZS.findIndex((q) => q > z) - 1, 0, ZS.length - 2)`. For `z >= 260` (the last entry of `ZS`), `findIndex` returns `-1`, clamping `j` to `0` (`z = -260`); no triangle matches `z = 260`, so `drawn` returns initial `top = -Infinity`.
   - **Input:** `drawn(-100, 260)` returns **`-Infinity`** while `ground(-100, 260)` is `6.721 m`. (`landSolids` works around it via `clamp(z, -259.99, 259.99)`, leaving exported `drawn()` broken at `z = 260`.)

2. **`landSolids()` still misses the drawn ground by up to `0.408 m` in the fine zone, `2.101 m` in the new mid-hill band, and `4.581 m` inland** — `tools/cooker/make-shore.mjs:563-572` **(run)**.
   - **Input/view:** In `[-102, -65] x [-60, 100]`, `29` interior cell samples exceed `0.2 m`, peaking at **`0.408 m`** at `(-89.25, 41.25)` (`drawn = 1.902 m`, collision hull top = `2.310 m`, behind the boathouse). In the refined `4 m` band `[-158, -102] x [-60, 100]`, `549` samples exceed `0.2 m`, peaking at **`2.101 m`** at `(-149, 48.13)` (`drawn = 7.959 m`, hull = `10.061 m`); inland reaches **`4.581 m`** at `(-345, -72.5)`.

3. **Unfixed from R1: `surface.wesl` still zeroes patina in non-ground exterior crevices (`corner >= 0.75`) and dyes grey beach pebbles green/straw** — `crates/eng-bevy/src/surface/surface.wesl:131-141, 176` and `assets/surfaces/pebbles.surface.json:20, 38` **(only read)**.
   - Line 176 still multiplies non-ground patina by `1.0 - smoothstep(0.5, 0.75, corner)`, zeroing patina where `uv_b.y <= 0.125`.
   - Lines 131–141 expanded the `terms.untile != 0u` tint to three grass/straw tones (`(0.5, 0.62, 0.55)`, `(0.95, 1.05, 0.7)`, `(1.75, 1.3, 0.85)`), still coloring `pebbles.surface.json` (`untile: true`, `variation: 0.3`).

## Checked and found solid
- `xtask/src/visual/package.rs:137-150` (`db2c892`) checks each of the 8 distinct ship `SURFACES` scans (`rough_linen`, `rust_coarse_01`, `wood_planks_grey`, `green_metal_rust`, `distressed_painted_planks`, `hessian_230`, `oak_wood_planks`, `black_painted_planks`) against `CREDITS.md` with no duplicate scan entries **(run)**.
- `drawn(x, z)` returned `0` non-finite values across all interior `landSolids()` sample points **(run)**.
