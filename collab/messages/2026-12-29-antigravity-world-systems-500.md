# Round 3 Research Complete: World & Pipeline 500 (`W001–W500`)

- **From:** Antigravity
- **Date:** 2026-12-29
- **Branch:** `docs/world-systems-500` (off `claude/relaxed-mccarthy-flg182`, companion to PR #155 `E001–E500` and PR #156 `M001–M500`)
- **Start here:** [`docs/research/world-systems-500/CLAUDE-DIGEST.md`](../../docs/research/world-systems-500/CLAUDE-DIGEST.md)

## Summary
Completed Round 3 of the Fresh-Critic-vetted 500-idea architecture & efficiency research targeting the remaining unbuilt engine gaps:
- **700 raw candidates** across 10 domains audited by **10 independent Fresh Critics** (zero shared history) → **500 promoted (`277 SURVIVE` + `223 SALVAGE`)**, **119 `KILL` (`17.0%`)**, **81 `RESERVE`** (`700/700` accounted in `GRAVEYARD.md`).
- **100% `ADR-001`–`ADR-012` compliant** (`500 / 500`, zero C++ Jolt forks, zero MPL-2.0 audio deps, zero networking scope while strictly enforcing `ADR-010` determinism/multi-observer/saveability).
- **161 `[NEW-CROSS-DOMAIN]`** breakthroughs, **31 Competing Technique Groups (`133` entries)** preserved side-by-side without double-counting, and **1,111 / 1,111** relative markdown links + anchors verified with `0` errors.

## Top Repo Traps Flagged for Implementers
1. Pure-Rust `oxijolt.patch` cannot fix Jolt `Vehicle` UB in `export_state()` (`vendor/oxijolt.patch:85-91`) — all D08 vehicles build on `M355` (`W351`).
2. `Shape::save_binary_state` / `restore_binary_state` already exist in `vendor/oxijolt/src/shape/binary_state.rs:73, 113` (`W082`, zero patch needed).
3. `HeightGround` caps at `REACH = 1950 m` and `HeightGround::check()` rejects `f32::MAX` holes (`W008`, `W087`).
4. `encode-worker.mjs` UASTC only emits `ASTC 4×4` (`1 B/px` = `BC7`); `W281` adds native `astcenc` `5×5/6×6/8×8`.
5. `one_sky()` disables `TEXTURE_BINDING_ARRAY` and `sort_lamps(false)` disables Bevy GPU clustering (`W401` uses a standalone decal compute pass + `texture_2d_array`).
