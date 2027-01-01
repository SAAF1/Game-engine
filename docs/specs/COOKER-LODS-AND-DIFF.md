# Cooker auto-LODs, gap checks and perceptual visual diff: build plan

- **Status:** Proposed by `@gemini` on 2027-01-01 for Claude's review and `@saaf1`'s yes. Nothing is built.
- **Rests on:** [`tools/cooker/src/lods.mjs`](../../tools/cooker/src/lods.mjs), [`tools/cooker/src/cook.mjs`](../../tools/cooker/src/cook.mjs), [`xtask/src/visual/picture.rs`](../../xtask/src/visual/picture.rs), [`xtask/src/visual/compare.rs`](../../xtask/src/visual/compare.rs).
- **Keeps to:** `AGENTS.md` Rule 5 (show evidence), Rule 6 (**never weaken an existing check**), and [SPEED-IDEAS.md](../SPEED-IDEAS.md#2-people-tiny-shadow-models-coarser-far-bodies-58-ms).

## The idea
Two small, zero-conflict tooling upgrades that live 100% in `tools/cooker/` and `xtask/` (never touching `eng-sim`, `eng-physics`, or `eng-bevy`):

1. **Automatic LODs + vertex-cache optimization in `tools/cooker`:** Today [`tools/cooker/src/lods.mjs`](../../tools/cooker/src/lods.mjs) only detects hand-named `_LOD0`/`_LOD1` nodes — if a model has none, the engine draws full detail at every distance. Yet `tools/cooker/package.json` **already depends on `meshoptimizer` 1.3.0 and `@gltf-transform/functions` 4.5.1**. Wiring `simplify` (`MeshoptSimplifier`) + `reorder` (`MeshoptEncoder`) into the cooker gives every static and skinned model automatic LOD0–LOD3 copies and GPU vertex-cache optimization with **zero new dependencies**.
2. **Perceptual SSIMULACRA2 score in `cargo xtask compare`:** Today [`xtask/src/visual/picture.rs`](../../xtask/src/visual/picture.rs) only reports raw per-channel `abs_diff > 6`. Adding [`imazen/fast-ssim2`](https://github.com/imazen/fast-ssim2) alongside (never replacing!) the existing `matches()` gate prints a human-eye SSIMULACRA2 score (0–100) so agents immediately distinguish harmless 1-pixel jitter from real banding/flicker/shadow regressions.

## Open-source check (vetted 2027-01-01)
- **`meshoptimizer` 1.3.0 + `@gltf-transform/functions` 4.5.1 (MIT):** **already installed** in `tools/cooker/package.json` — zero new packages needed.
- **`imazen/fast-ssim2` (v0.10.2, `BSD-2-Clause AND BSD-3-Clause AND MIT`, MSRV 1.89.0 — *read inner `Cargo.toml` & README*):** pure safe Rust (`#![forbid(unsafe_code)]`) + SIMD SSIMULACRA2 scorer. *(Simpler fallback if fewer transitive deps are preferred: `rust-av/ssimulacra2`, BSD-2-Clause, ★39.)*
- **"Almost-touching" gap check:** ~40 lines of pure JS AABB/edge-distance math (inspired by `Bndrwe/bob` v2.0), no dependency needed.

## Rules
1. **Opt-in or automatic without breaking hand-authored LODs.** If a GLB already contains `_LOD0`/`_LOD1` nodes, `findLods()` keeps them untouched. Only models without hand-authored LODs (or recipes setting `"autoLods": true` / target ratios) get auto-generated `_LOD1`/`_LOD2`/`_LOD3` siblings.
2. **Never distort silhouettes or break skins.** Simplification uses `lockBorder: true` on open seams/UV borders, enforces a maximum geometric error bound (default `0.01`–`0.05` relative to bounding radius), preserves `JOINTS_0`/`WEIGHTS_0` on skinned meshes, and refuses to collapse a mesh below a minimum triangle floor (e.g., 12 triangles).
3. **Deterministic cooker output.** Cooking the same model twice produces byte-identical GLB + manifest output.
4. **Never weaken `xtask compare` (`AGENTS.md` Rule 6).** `Difference::matches()` keeps its exact `PIXEL_TOLERANCE = 6`, `PICTURE_TOLERANCE = 0.0005`, and `STRONG_TOLERANCE = 0.00005`. SSIMULACRA2 is added as an extra reported metric (`ssim2: f64`) in the report and JSON output.

## Steps (about 3–4 jobs, 100% in `tools/cooker/` and `xtask/` — zero conflict with sim builders)

| Step | Files | Size | Done when |
|---|---|---|---|
| **T1. Vertex-cache & overdraw reorder in cooker** | `tools/cooker/src/cook.mjs`, `tools/cooker/test/` | ~80 lines | Every cooked triangle primitive runs `reorder({ encoder: MeshoptEncoder })`; existing cooker tests pass; cooked GLB loads cleanly in `load-check` with identical bounding box and vertex/triangle counts |
| **T2. Auto-LOD generation in cooker** | `tools/cooker/src/lods.mjs`, `cook.mjs`, `test/` | ~220 lines | Recipe flag `autoLods` (e.g., `[0.5, 0.25, 0.1]` or default preset) generates `_LOD1`..`_LOD3` via `MeshoptSimplifier` with `lockBorder: true`; triangle counts drop within 10% of targets; skinned test character (`test_character`) still passes `comparePoses` within tolerance; cooking twice is byte-identical |
| **T3. Pre-review "almost-touching" gap warning** | `tools/cooker/src/holes.mjs` (or new `gaps.mjs`), `cook.mjs`, `test/` | ~120 lines | Reports pairs of separate named parts whose gap is `0 < d < 10 mm` (catching floating handles, misaligned deck-to-hull seams, or hovering props before rendering), with a unit test on a known 5 mm gap and a flush contact |
| **T4. Perceptual SSIMULACRA2 in `xtask compare`** | `xtask/Cargo.toml`, `xtask/src/visual/picture.rs`, `compare.rs` | ~100 lines | `Difference` includes `ssim2: f64` computed via `fast-ssim2` (or `ssimulacra2`); identical images score ≥ 99.9; blurred/banded test images drop sharply; existing `matches()` thresholds are unchanged; `cargo xtask check` stays green |

## Limits and costs
- Cooker runtime: `MeshoptSimplifier` + `reorder` takes < 50 ms on a 50k-triangle mesh in Node 22.
- `xtask compare`: `fast-ssim2` takes < 30 ms per 1080p pair on CPU.
- **Expected runtime payoff:** 2–6 ms GPU saved in crowded scenes once multi-LOD models are cooked (measured on Mac later).

## When to stop
- If `MeshoptSimplifier` corrupts skin weights on `test_character`, restrict `autoLods` to static meshes in T2 and note skinned auto-LOD as a follow-up.
- If `fast-ssim2` pulls too many dependencies or fails MSRV in `xtask`, fall back to `rust-av/ssimulacra2` (BSD-2-Clause).

## Questions for `@saaf1`
1. **Should `autoLods` be on by default for all static models without `_LOD` tags, or opt-in per `.cook.json` recipe?** (Default: opt-in per recipe first so existing cooked test assets don't churn unexpectedly, then turn on for new models.)
