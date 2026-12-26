# `scene-lint`

Standalone static safety linter (`#![forbid(unsafe_code)]`) for WGSL/WESL shaders, RON/JSON scenarios, sea states, skies, looks, models, surface materials, and `assets/CREDITS.md` coverage.

Designed to catch recurring GPU, physics, and asset bugs in milliseconds before CI or device runs (such as Metal/SPIR-V reversed `smoothstep` UB, unguarded `normalize()` NaNs, unguarded clip-space `.w` divides, unreachable LOD screen-height thresholds, steep/folding sea states, and zero-color sky suns).

## Usage

Run from the repository root:

```sh
# Full scan (shaders + assets)
cargo run --offline --manifest-path tools/scene-lint/Cargo.toml -- --root .

# Shaders only
cargo run --offline --manifest-path tools/scene-lint/Cargo.toml -- --shaders --root .

# Scenarios, seas, models, skies, surfaces, and CREDITS.md only
cargo run --offline --manifest-path tools/scene-lint/Cargo.toml -- --assets --root .

# Fail on warnings too, or emit JSON
cargo run --offline --manifest-path tools/scene-lint/Cargo.toml -- --strict --json --root .
```

## Rules

### Shaders (`--shaders`, `.wesl` / `.wgsl`, comment- and string-aware)

| Rule | Severity | What it catches |
|---|---|---|
| `wgsl/reversed-smoothstep` | `error` | Constant `smoothstep(edge0, edge1, x)` where `edge0 >= edge1` (Metal/SPIR-V UB; e.g. PR #75 `smoothstep(0.32, 0.08, age)`, `m2/l8b-richer-water` `smoothstep(3.0, 0.8, depth)`) |
| `wgsl/unguarded-normalize` | `warning` | `normalize(...)` on differences, `cross(...)`, collinear projections, or opposing vector sums without a zero-length guard (e.g. `strand.wesl` / `hair.wesl` backlit `normalize(l.L + p.V)`) |
| `wgsl/unguarded-clip-div-w` | `warning` | Perspective divides (`clip.z / clip.w`, `now.xy / now.w`, `before.xy / before.w`) without checking `abs(w) > eps` or `w > 0.0` before dividing |
| `wgsl/shift-overflow` | `error` / `warning` | Bit shifts `<<` / `>>` by constant `>= 32` (`error`) or unbounded dynamic shift counts (`warning`; allows small bounded `for` loops `< 32`, `& 31u`, `min`, `clamp`, `countOneBits`) |

### Scenarios & Assets (`--assets`)

| Rule | Severity | What it catches |
|---|---|---|
| `asset/non-finite-number` | `error` | Any `NaN` or `±Inf` numeric value in `.scenario.ron`, `.sea.ron`, `.model.ron`, `.sky.ron`, or `.look.ron` |
| `asset/invalid-quaternion` | `error` | Unnormalized or zero `rotation: (x, y, z, w)` quaternions (`\|norm - 1.0\| > 1e-3`) |
| `asset/invalid-scale` | `error` | Non-positive or non-finite `scale` values |
| `asset/missing-file` | `error` / `warning` | Broken relative references for `sea`, `model`, `gltf_path`, `gltf_path_astc`, `ground.file`, sky cubemaps, cook `source`, and surface `scan` textures (`../out/...` uncooked paths reported as `warning`) |
| `asset/lod-threshold` | `error` / `warning` | Non-descending or negative LOD thresholds (`error`), empty LOD `nodes` (`error`), coarsest LOD `> 0.0` (`warning`), and thresholds exceeding `1 / tan(60° / 2) ≈ 1.732` (`warning`; catches PR #94) |
| `asset/sea-folding` | `error` | `sum(k * A * steepness) >= 1.0` (Gerstner horizontal fold), `sum(k * A) >= 1.0` (breaking slope / PR #98 buoyancy inversion), invalid wave dimensions, or wind `sharpness` outside `0..=1` |
| `asset/sky-invalid-sun` | `error` | `nits <= 0`, `sun.lux <= 0`, `sun.elevation` outside `-90..=90`, or `sun.color` with negative channel or `max <= 0` (catches PR #69 `0/0` NaN directional light) |
| `asset/surface-invalid` | `error` | Invalid `.surface.json` `size <= 0`, non-power-of-two `textureSize`, `roughness` outside `[0, 1]` or `lo > hi`, or `metal` outside `[0, 1]` |
| `asset/uncredited` | `warning` | Committed binary/media assets under `assets/` with no matching row in `assets/CREDITS.md` (supports `*` globs and `01..10` numeric ranges) |

## Findings on `origin/main`

Running `scene-lint --root .` against `origin/main` checks **56 files** and reports **0 errors, 21 warnings**:

1. **Missing `assets/CREDITS.md` entries (2 warnings):**
   - `assets/cooked/test_surface/plank.glb`
   - `assets/cooked/test_surface/plank.astc.glb`
2. **Uncooked build-output reference (1 warning):**
   - `scenarios/benchmark-detailed.scenario.ron:9` references `../out/detailed_ship/detailed_ship.model.ron` (requires running `npm run detailed-ship` first).
3. **Unguarded perspective divides by `.w` (4 warnings):**
   - `crates/eng-bevy/src/water/water.wesl:406`: `clip.z / clip.w` in `traced_depth` (divides by zero for water right at the eye; later fixed on `m2/l7e-chop`).
   - `crates/eng-bevy/src/water/water.wesl:665`: `clip.xy / clip.w` runs one line *before* `if clip.w > 0.0` on line 666.
   - `crates/eng-bevy/src/water/water.wesl:820`: `now.xy / now.w` and `before.xy / before.w` in motion-vector prepass (can divide by zero when a newly visible point crossed the previous near plane).
4. **Unguarded `normalize(...)` NaN candidates (14 warnings):**
   - `crates/eng-bevy/src/character/hair.wesl:31`: backlit half-vector `normalize(l.L + p.V)` produces `NaN` when `p.V == -l.L`.
   - `crates/eng-bevy/src/character/hair.wesl:34,35,65`: `normalize(strand - p.N * ...)`, `normalize(strand + p.N * ...)`, and `normalize(cross(in.world_normal, in.world_tangent.xyz) * in.world_tangent.w)`.
   - `crates/eng-bevy/src/character/cloth.wesl:29` and `crates/eng-bevy/src/character/skin.wesl:46`: normal perturbation sums/differences.
   - `crates/eng-bevy/src/water/mirror.wesl:50` and `crates/eng-bevy/src/water/water.wesl:609,612,662,696,795,797,834`: view-vector differences, `normalize(cross(dpdy(in.world), dpdx(in.world)))` at `water.wesl:795`, and reflection sums.
