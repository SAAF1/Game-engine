# Second reader (R3 delta): PR #96 (`m1/real-faces`)

- **Commit read:** `9ff9e54726f7ab0a1d8dce07ca6f49c9b7a039f2` (delta over R2 `7078afa8b3`)
- **Verdict:** **needs fixes** (R3 delta itself is clean; R2 must-fix faults remain open)
- **What was run:** Diff audit of `7078afa8b3..9ff9e54726` (`strand.wesl`, `strand_depth.wesl`, `build.py`, `cook.mjs`, `contents.mjs`, `parts.test.mjs`) and visual inspection of `origin/m1/evidence@f40c29b:characters/real-faces/{eye_glint,hair_levels}.png` **(only read + renders inspected)**.

## Delta (`7078afa8b3..9ff9e54726`) — what is good
- **DirectX vertex builtins (`naga #2416`):** `crates/eng-bevy/src/character/strand.wesl:40` and `strand_depth.wesl:65-105` now read `packed.index` / `point.index` and `point.instance_index` directly from the vertex entry parameter rather than the local mutable copy `v`.
- **Head-hair LOD fullness:** `tools/characters/man/build.py:410, 741, 844` (`HEAD_WIDER` + lighter `0.38` scalp tint) makes the head-hair switches at `2.6 m` and `3.6 m` in `hair_levels.png` seamless.
- **Cooking glTF `LINES`:** `tools/cooker/src/cook.mjs:37-41, 50-51, 66, 79, 117` and `tools/cooker/test/parts.test.mjs:289-308` preserve single-hair `LineList` meshes through cooking (`as built` vs `cooked` level 0 are indistinguishable in `hair_levels.png`).

## Minor new delta notes
1. **Cooker integrity snapshot does not verify `primitive.getMode()`, and `cook.mjs` does not reject odd-count `LINES` primitives** — `tools/cooker/src/contents.mjs:20-30` and `tools/cooker/src/cook.mjs:39-41, 79` **(only read)**.
   - `contents.mjs` checks attributes, indices, and material, but omits `primitive.getMode()`, so a transform that altered mode would pass snapshot verification.
   - `cook.mjs:41` computes `corners(p) / 2` without asserting `corners(p) % 2 === 0` (odd count produces a fractional `lines` count in the JSON report and silently drops the trailing index in `mesh::make_ribbons`).

## Still open from R2 (`7078afa8b3`)
- `beard_strands_LOD0` (`build.py:635`) still has `0` morph targets while `face_LOD0` moves 41.99 mm on `jaw_open` / 15.74 mm on `smile`; `face_LOD1` (`build.py:767, 775`) still strips morph targets while `gaze.rs:50` rotates eyes.
- `gaze.rs:24, 38-44, 62-64` still overwrites manual `blink_*` shapes every frame and lacks a `NaN` guard; `portrait/src/main.rs:121-123` silently drops malformed `--look`.
- `build.py:480` (iris crop scales `y0, y1` by width), `hair.py:226` (two random `stray` phases), and `build.py:221-222` (`lift_collar` unguarded empty `front`).
- `hair_levels.png` (`2.6 m, level 1`) confirms the R2 eyebrow pop (`brows_strands_LOD0` -> patchy dark dashed `brows_LOD1` cards) is still visible at normal switching distance.
