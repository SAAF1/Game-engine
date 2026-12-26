# Pre-PR Review: `m2/l5-light-trial` @ `dcb8c6850bf59c0ee96e76dd8ef01de82027f9ee`

Pre-PR second-reader pass of `origin/m2/l5-light-trial` (own commits `052b734^..dcb8c68`) before opening a PR.

## Faults

1. **`Bvh::search` misses boxes on axis-aligned rays starting on a bounding-box plane (`0.0 * inf = NaN`)** — `crates/eng-light/src/bvh.rs:139-144` **(run)**
   - `enter` computes `((node.low - from) * inverse)` and `a.min(b).max_element()`. When an axis-aligned ray (`bake.rs:224` shoots along `FACES = [±X, ±Y, ±Z]`; `light-trial.rs:137` shoots along `±X`) has `from[k] == node.low[k]` and `along[k] == 0.0`, `a[k] = 0.0 * inf = NaN` and `b[k] = +inf`.
   - Reproduced with `rustc`: for box `low = (-1, 1.6, -1), high = (1, 1.6, 1)` and ray `from = (-1, 0, 0), along = (0, 1, 0)`, `f32::min(NaN, +inf)` returns **`+inf`** (IEEE `minNum`), yielding `near = +inf, far = 1.6` -> `near <= far` is `false`, silently missing the node and every triangle inside it (including centerplane `x = 0` subtrees on symmetric hulls). Guard zero components or replace `NaN` with `-inf`/`+inf`.

2. **Tilted surfaces shoot ~18% of `from_box` rays back into themselves** — `crates/eng-light/src/bake.rs:186-192,200-211` **(run)**
   - `bake.rs:121` offsets each surface spot by `normal * 0.004`, but `bake.rs:191` pairs that spot with cardinal `face` whenever `normal.dot(face) > 0.5` (up to 60° off `normal`), and `gather(&picked, ...)` traces the hemisphere around `face`.
   - Reproduced in Python: on a 50° tilted plank (`slope = 0.643 > 0.5`), **17.8%** (731/4096) of cosine-weighted rays around `face` have `along.dot(normal) < 0` and immediately self-hit the same plank 4 mm away, where `end()` (`bake.rs:94-95`) flips the backface normal and blames the plank's own patch for incoming light.

3. **`Model::load` ignores glTF parent node transforms; `Sky::load` panics on truncated/deep-mip KTX2; `bounce.rs` hardcodes one ship** — `crates/eng-light/src/model.rs:42-47`, `crates/eng-light/src/sky.rs:26-35,44-45`, `crates/eng-bevy/src/cinema/bounce.rs:95-104,123,138` **(only read)**
   - `model.rs:46` uses `node.transform().matrix()` (local transform only), dropping any parent node translation/rotation/scale in hierarchical glTF rigs.
   - `sky.rs:26-33` slices `bytes[at..at+4]` / `bytes[long(at)..]` without length checks (panics on short/corrupt files), and `word(20) >> level == 0` underflows `self.side - 1` at `sky.rs:44`.
   - `bounce.rs:138` `return`s after the first object with sails (other ships get no volume), leaks `Bvh`/`Baked` via `Box::leak` (`bounce.rs:102,104`), clips ships longer than 34 m at `±17 m` (`bounce.rs:99`), and hardcodes the hold reflection probe box `(-4, -3, -13.5)..(4, 1.42, 13.5)` (`bounce.rs:123`).

## Solid
- `bounce.rs:51-62` voxel layout (`[+X/-X, +Y/-Y, +Z/-Z]` across `2y × 3z` slices) matches Bevy's irradiance volume shader; `lamp.rs:151-158` sail irradiance factor `4 / N` and front/back transmittance indexing match `Sails::glow` (`lamp.rs:46-49`).
