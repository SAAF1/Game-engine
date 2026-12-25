# Second-reader review: PR #70 (`m2/l11d-coast`)

- **Branch / commit read:** `m2/l11d-coast` at `74a5152e5bfbb9d267a4012d55eaabded8b670b6` (diff against base `origin/m2/l11c-shore`)
- **Scope read:** `assets/surfaces/{pebbles,stone,turf}.surface.json`, `crates/eng-bevy/src/models.rs`, `crates/eng-bevy/src/surface/surface.wesl`, `tools/cooker/{make-shore.mjs,shore.scenario.ron,src/detail.mjs,README.md}`.

## Faults

### 1. Ground collision blocks miss the stated `0.2 m` tolerance by up to `0.571 m` inside the fine collision grid (and `4.618 m` inland), and rock collisions miss up to `~2.2 m` of outcrop ends
- **Where:** `tools/cooker/make-shore.mjs:162-167,494-503`
- **Status:** **Run** (`node` evaluation of `ground()` against the convex-hull top surface of `landSolids()` across all grid cells in `make-shore.mjs`) and read (rock bounds).
- **Input / view that shows it:** Evaluating `make-shore.mjs` `landSolids()` (`xs` fine band `[-102, -65]`, `zs` fine band `[-60, 100]`): 9 cells in the fine collision zone exceed the PR's stated `0.2 m` fit, with worst vertical mismatch **`0.571 m`** at `(x = -90.75, z = 51.25)` (`ground = 2.747 m`, convex hull top = `3.317 m` — directly behind the boathouse, floating feet/crates `57 cm` above the visible gully/ledge). Inland of `x = -102` where `2.8 m` gullies and `1.7 m` ledges remain at full amplitude while `xs` spacing jumps to `6..100 m`, error reaches **`4.618 m`** at `(x = -320, z = -38.75)`. Separately, `rocks()` (`make-shore.mjs:166`) stretches each outcrop to `r * [1.0..1.5, 0.5..0.8, 0.7..1.0]` rotated by `-turn`, whereas `landSolids()` (`make-shore.mjs:501`) creates an unrotated `0.85 * r` sphere (and omits `r <= 0.45` rocks altogether), leaving up to `~2.2 m` at the ends of large (`r ~ 3.4 m`) outcrops with no collision.

### 2. Per-load `GltfLoaderSettings::default_sampler` hardcodes `8x` anisotropy, silently overriding `DefaultGltfImageSampler` quality control
- **Where:** `crates/eng-bevy/src/models.rs:58-64`
- **Status:** Only read (verified against `bevy_gltf-0.20.1/src/loader/mod.rs:612-615`).
- **Input / view that shows it:** Any scene running at `Quality::Low` or with a `*.look.ron` setting `texture_samples` via `DefaultGltfImageSampler` (as in PR #69's `CinemaPlugin::filter_textures`, `texture_samples: 4` on Low). Because `bevy_gltf` checks `match settings.default_sampler.as_ref() { Some(s) => s, None => &loader.default_sampler }`, setting `s.default_sampler = Some(slanted)` unconditionally in `Model::open` ignores `DefaultGltfImageSampler` and forces `8x` anisotropic filtering on every loaded glTF model at every quality level.

### 3. Suppressing interior hull green growth in `surface.wesl` also removes patina from all non-ground exterior crevices (`corner >= 0.75`), and `untile` dyes grey beach pebbles green/straw
- **Where:** `crates/eng-bevy/src/surface/surface.wesl:127-133,165-173`, `assets/surfaces/pebbles.surface.json:20,38`
- **Status:** Only read.
- **Input / view that shows it:**
  - Any non-ground mesh (`terms.untile == 0u`, so `ground == 0.0`) with `terms.patina > 0.0` (weathered wood, rusted iron, copper) whose vertices encode deep exterior crevices (`uv_b.y <= 0.125`, giving `corner >= 0.75`): line `168` multiplies `patina` by `max(ground, 1.0 - smoothstep(0.5, 0.75, corner))`, zeroing patina completely in the very corners where line `166` (`corner * 0.4`) was meant to concentrate it.
  - On the beach (`assets/surfaces/pebbles.surface.json` has `"untile": true` and `"variation": 0.3`), lines `127-133` gate the grass-green (`(0.62, 0.74, 0.62)`) to straw (`(1.4, 1.12, 0.72)`) macro-tint on `terms.untile != 0u`, applying a `48%` (`saturate(0.3 * 1.6)`) green/straw color shift across the pebble beach as well as turf.

## Checked without finding a fault
- Grass-edge vertex snapping in `make-shore.mjs:92-97`: **run** via `node` across all `xs`/`zs` grid lines; produced `0` collapsed edges and `0` inverted edges because `edge = SHORE - grassFrom(z)` stays inside the uniform `0.9 m` spacing band.
