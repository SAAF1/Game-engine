# Surface Noise Trial (`tools/surface-noise`)

Standalone `wgpu 30.0.2` benchmark and visual-parity trial comparing cheaper replacements for `hash` / `noise` / `rough_noise` in `crates/eng-bevy/src/surface/surface.wesl` on a 20 m × 12.5 m weathered ship plank wall at `0.3 m`, `2.0 m`, and `20.0 m`.

## Verdict (Honest Summary)

> **Important hardware caveat:** All timings below were measured on the cloud VM's CPU software Vulkan rasterizer (`llvmpipe`, LLVM 20.1.2, 256-bit AVX2, 4 vCPUs under shared load). **Apple M1 GPU time was NOT measured.**

1. **On Linux Lavapipe (CPU software renderer): does NOT reach 2.0× speedup on the full plank wall.**
   - **`tex3d_skip` (`surface_noise.wesl`, 64³ R8Unorm 3D texture + octave fadeout skip):** `0.77×` at `0.3 m`, `0.78×` at `2.0 m`, `1.27×` at `20.0 m` on the full wall (`1.02×` / `0.78×` / `1.05×` noise-only). On a CPU software rasterizer there is no dedicated hardware texture mapping unit (TMU): Lavapipe emulates 3D trilinear `textureSampleLevel` via 8 scattered memory gathers + wrap math + 7 software blends, which is slower than AVX2 in-register integer hashing.
   - **`fast_hash_skip` (pure-ALU 1-round vectorized `vec4<u32>` hash + unrolled octave skip):** fastest variant on Lavapipe at **`1.20×` / `1.07×` / `1.62×`** on the full plank wall and **`1.71×` / `1.32×` / `1.83×`** noise-only — still below the 2.0× bar on the full wall because non-noise shading (`plank_attrs`, `pow`, `sin`, smoothsteps, framebuffer I/O) is a fixed cost floor and only 0–32% of octaves fade out across `0.3 m`–`20 m`.
   - **`vec_hash_skip` (exact bit-for-bit algebraic refactor of `old` into `vec4<u32>` + octave skip):** **`1.04×` / `0.93×` / `1.42×`** full wall and **`1.62×` / `1.26×` / `1.79×`** noise-only, with **0 bytes VRAM**, **zero bind-group changes**, **zero tiling at any scale**, and **< 1e-5 difference** from `old`.
2. **On Apple M1 GPU (not yet measured — needs M1 verification before merging):**
   - `old::noise` executes 8 scalar Murmur3 hashes (~128 scalar integer/float ALU ops) per octave (~512 ops per `rough_noise`, ~3,584 ALU ops per pixel across 7 calls).
   - `tex3d_skip` (`surface_noise.wesl`) replaces all 8 hashes with 10 float ops + **1 hardware 3D trilinear `sample(level(0))`** per active octave, and skips faded octaves (`width >= 0.8`). On M1 TBDR silicon with dedicated TMUs, this is expected to behave very differently from Lavapipe CPU software emulation.
   - **Recommendation for the Render lane:** benchmark both `surface_noise.wesl` (`tex3d_skip`) and pure-ALU `vec_hash_skip` / `fast_hash_skip` (in `src/shaders.rs`) on an actual M1 Mac. If `tex3d_skip` clears 2× on M1, note the `patches` 12.80 m period caveat below; if M1 is already texture-bound or below 2×, take `vec_hash_skip` (zero risk, exact parity) or `fast_hash_skip` instead of adding a 3D texture binding.

## Variants Compared

| Variant | Description | VRAM | Tiling? |
| :--- | :--- | ---: | :--- |
| `old` | Exact `hash` / `noise` / `rough_noise` from `surface.wesl` (32 scalar hashes/call) | 0 B | None |
| `tex3d` | `64³` `R8Unorm` 3D texture, cubic Hermite warp, all 4 octaves always sampled | 256 KiB | `patches` @ 12.80 m |
| `tex3d_skip` | `surface_noise.wesl`: `64³` `R8Unorm` 3D texture + unrolled early-out when `width >= 0.8` | 256 KiB | `patches` @ 12.80 m |
| `hash_skip` | Baseline 8-corner scalar hash + unrolled early-out when `width >= 0.8` | 0 B | None |
| `vec_hash_skip` | Vectorized `vec4<u32>` exact 2-round hash (3 axis muls vs 24, 1 final scale vs 8 divs) + early-out skip | 0 B | None |
| `fast_hash_skip` | Vectorized `vec4<u32>` 1-round hash + early-out skip | 0 B | None |

## 3D Noise Texture Specification (`surface_noise.wesl`)

- **Format & size:** `64 × 64 × 64` `TextureDimension::D3`, `TextureFormat::R8Unorm`, `mip_level_count: 1`, `sample_count: 1`.
- **Memory footprint:** **`262,144` bytes (`256 KiB` VRAM)**. (A `32³` ablation at `32,768` bytes / `32 KiB` was also timed below.)
- **How the texture is built (`src/noise_tex.rs::generate_noise_volume`):**
  1. Iterate `z in 0..64`, `y in 0..64`, `x in 0..64` in standard GPU 3D row-major layout (`index = x + 64 * (y + 64 * z)`).
  2. Evaluate the exact 24-bit integer lattice hash from `surface.wesl`:
     ```rust
     let mut h = (x as u32).wrapping_mul(0x8da6_b343)
         .wrapping_add((y as u32).wrapping_mul(0xd816_3841))
         .wrapping_add((z as u32).wrapping_mul(0xcb1a_b31f));
     h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
     h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
     let v = (((h ^ (h >> 15)) >> 8) as f32) / 16_777_215.0;
     let byte = (v * 255.0 + 0.5).clamp(0.0, 255.0) as u8;
     ```
  3. Because the hash is pure 32-bit wrapping integer math, the `262,144`-byte payload is bit-exact across all CPUs and OSes (upload once at startup; no baked asset file needed).
- **Sampler:** `AddressMode::Repeat` on U/V/W, `FilterMode::Linear` for mag & min, `MipmapFilterMode::Nearest`.
- **Why cubic Hermite pre-warping is required:** Raw trilinear lookup `(p + 0.5) / 64.0` has analytical 3D standard deviation $\sqrt{\frac{1}{12}(2/3)^3} \approx 0.1571$, which is **15% lower** than cubic Hermite value noise $\sqrt{\frac{1}{12}(26/35)^3} \approx 0.1848$ — failing the 2% spread requirement and producing grid creases. Pre-warping `f = p - floor(p)` via `s = f * f * (3.0 - 2.0 * f)` and sampling `(floor(p) + s + 0.5) / 64.0` lets hardware trilinear filtering reproduce exact $C^1$ cubic Hermite noise in 1D, 2D, and 3D slices.
- **Exact early-out skip:** In `rough_noise`, `width` multiplies by `2.13` each octave. Once `width >= 0.8`, every remaining octave has `smoothstep(0.3, 0.8, width) == 1.0` and contributes `0.5 * size`. Returning the closed-form remainder (`0.5`, `+0.21875`, `+0.09375`, `+0.03125` divided by `0.9375`) is algebraically identical to running all 4 octaves (`< 1e-5` max error on GPU).

## Measured Results

### 1. Per-Layer Statistical Parity (`64³ tex3d_skip` vs `old`)

Measured over an 8-panel spatial GPU `Rgba32Float` ensemble (`320 × 200 × 8 = 512,000` samples/layer; `20 m` wall for `broad`/`patches`/`sound`/`chips`, `2 m` wall for `grain`/`run`, `20 m` horizontal deck for `hollow`):

| Layer | `old` mean | `new` mean | Mean diff | `old` std | `new` std | Std diff | Pass (≤ 2%)? |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | :---: |
| `broad` | `0.50195` | `0.50653` | `0.913%` | `0.11925` | `0.11796` | `1.084%` | Yes |
| `patches` | `0.50062` | `0.50035` | `0.054%` | `0.08289` | `0.08318` | `0.347%` | Yes |
| `grain` | `0.50106` | `0.50046` | `0.121%` | `0.09456` | `0.09469` | `0.138%` | Yes |
| `sound` | `0.49934` | `0.50165` | `0.461%` | `0.10860` | `0.10887` | `0.242%` | Yes |
| `run` | `0.49861` | `0.49993` | `0.265%` | `0.11062` | `0.11040` | `0.203%` | Yes |
| `hollow` | `0.50344` | `0.50200` | `0.287%` | `0.10994` | `0.10928` | `0.605%` | Yes |
| `chips` | `0.50005` | `0.49998` | `0.015%` | `0.00894` | `0.00891` | `0.376%` | Yes |

Max parity error across all 7 layers: **`0.913%` mean, `1.084%` std-dev** (all 4 individual octaves also verified within `<= 1.5%` of `old` and `<= 1.0%` of analytical $\sqrt{\frac{1}{12}(26/35)^3}$ in `tests/verification.rs`).

### 2. 20 m Wall Visual Parity & Autocorrelation / Tiling Check (`1280 × 800`)

| Metric (20 m wall, lags ≥ 1.2 m / 1.5 m) | `old` | `tex3d_skip` (`64³`) | Notes |
| :--- | ---: | ---: | :--- |
| Wall luminance mean / std | `0.6022` / `0.0517` | `0.6018` / `0.0516` | `-0.08%` / `-0.15%` |
| Wall luminance `r(3.7 m)` | `0.102` | `0.083` | No 3.7 m baked-noise tiling |
| Wall luminance `peak_x` / `peak_y` | `0.352` / `0.136` | `0.349` / `0.146` | Indistinguishable |
| `broad` `peak_x` (period `71.1 m`) | `0.218` | `0.216` @ `16.61 m` | No repeat on 20 m wall |
| `sound` `peak_x` (period `37.6 m`) | `0.093` | `0.217` @ `17.69 m` | No repeat on 20 m wall |
| `hollow` `peak_x` (period `80.0 m`) | `0.120` | `0.164` @ `13.48 m` | No repeat on 20 m deck |
| `run` `peak_x` (planked wall) | `0.064` | `0.168` @ `9.14 m` | Broken up by `7.0 * piece` per plank |
| **`patches` `peak_x` (period `12.80 m`)** | **`0.044`** | **`0.838` @ `12.80 m`** | **Honest caveat (see below)** |

**Honest tiling caveat for `64³` `tex3d_skip`:** On the weathered painted-wood plank wall (`grain > 0`), nothing repeats visibly at 20 m (`wall_20m_old_vs_tex3d_skip.png` luminance `peak_x = 0.349` vs `old`'s `0.352`), because `chips` uses UV grain and `broad` dominates variation and dirt. However, isolated `patches = rough_noise(at * 5.0, ...)` has fundamental period `64 / 5.0 = 12.80 m` and shows `r = 0.838` at `12.80 m`. On a large ungrained (`grain == 0`) bare-metal or stone surface wider than 13 m, `patches` directly drives `chips` and could repeat every `12.80 m` (and on an unplanked surface without `VERTEX_UVS_B`, `run` at `at.x * 14.0` has period `4.57 m`). Pure-ALU `vec_hash_skip` and `fast_hash_skip` have zero tiling on every layer (`patches` `peak_x < 0.25`).

### 3. Frame Timings at `1280 × 800` (5 Interleaved Runs Each, Linux Lavapipe)

Active octaves across the 7 `rough_noise` calls at `1280 × 800`:
- **`0.3 m`**: `28 / 28` octaves active (0 skipped)
- **`2.0 m`**: `27 / 28` octaves active (`grain` skips octave 3)
- **`20.0 m`**: `19 / 28` octaves active (`grain` skips all 4; `chips` & `run` skip 2 each; `patches` skips 1)

#### Full Weathered Plank Wall (`64³` R8Unorm, `1280 × 800`)

| Variant | `0.3 m` median (min–max) | vs `old` | `2.0 m` median (min–max) | vs `old` | `20.0 m` median (min–max) | vs `old` |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: |
| `old` | `539.78 ms` (`479.68–654.11`) | `1.00×` | `356.88 ms` (`335.53–376.15`) | `1.00×` | `427.60 ms` (`419.56–444.56`) | `1.00×` |
| `tex3d` | `723.82 ms` (`636.82–771.77`) | `0.75×` | `497.15 ms` (`431.46–503.74`) | `0.72×` | `483.79 ms` (`471.86–506.87`) | `0.88×` |
| `tex3d_skip` | `699.74 ms` (`659.25–748.43`) | `0.77×` | `459.32 ms` (`443.48–485.70`) | `0.78×` | `336.67 ms` (`327.45–483.50`) | `1.27×` |
| `hash_skip` | `544.57 ms` (`480.07–663.26`) | `0.99×` | `346.98 ms` (`316.17–375.07`) | `1.03×` | `283.95 ms` (`235.85–299.38`) | `1.51×` |
| `vec_hash_skip` | `517.12 ms` (`425.61–535.66`) | `1.04×` | `383.54 ms` (`252.14–491.60`) | `0.93×` | `300.29 ms` (`231.97–324.13`) | `1.42×` |
| `fast_hash_skip` | `449.23 ms` (`355.91–544.50`) | `1.20×` | `332.38 ms` (`290.43–344.51`) | `1.07×` | `263.43 ms` (`215.51–278.43`) | `1.62×` |

#### Noise-Only Microbenchmark (7 `rough_noise` calls isolated, `1280 × 800`)

| Variant | `0.3 m` median | vs `old` | `2.0 m` median | vs `old` | `20.0 m` median | vs `old` |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: |
| `old` | `344.16 ms` | `1.00×` | `242.25 ms` | `1.00×` | `322.33 ms` | `1.00×` |
| `tex3d` | `307.89 ms` | `1.12×` | `297.84 ms` | `0.81×` | `371.85 ms` | `0.87×` |
| `tex3d_skip` | `338.57 ms` | `1.02×` | `311.81 ms` | `0.78×` | `308.31 ms` | `1.05×` |
| `hash_skip` | `267.42 ms` | `1.29×` | `224.13 ms` | `1.08×` | `223.93 ms` | `1.44×` |
| `vec_hash_skip` | `212.51 ms` | `1.62×` | `192.89 ms` | `1.26×` | `180.17 ms` | `1.79×` |
| `fast_hash_skip` | `201.29 ms` | `1.71×` | `183.59 ms` | `1.32×` | `176.33 ms` | `1.83×` |

#### `32³` R8Unorm (`32 KiB`) Texture-Size Ablation (Full Plank Wall, `1280 × 800`)

| Variant | `0.3 m` median | vs `old` | `2.0 m` median | vs `old` | `20.0 m` median | vs `old` |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: |
| `old` | `415.96 ms` | `1.00×` | `411.93 ms` | `1.00×` | `471.91 ms` | `1.00×` |
| `tex3d` (`32³`) | `471.96 ms` | `0.88×` | `525.06 ms` | `0.78×` | `575.89 ms` | `0.82×` |
| `tex3d_skip` (`32³`) | `471.64 ms` | `0.88×` | `510.21 ms` | `0.81×` | `427.17 ms` | `1.10×` |
| `fast_hash_skip` | `347.12 ms` | `1.20×` | `327.96 ms` | `1.26×` | `280.05 ms` | `1.69×` |

Shrinking the texture from `256 KiB` (`64³`) to `32 KiB` (`32³`, L1-resident) does not rescue `tex3d` on Lavapipe (`0.81×–1.10×`) while halving every tiling period (`patches` drops to `6.4 m`, `sound` to `18.8 m`), confirming `64³` is the minimum viable 3D texture size.

## Drop-In Integration (`surface_noise.wesl`)

`tools/surface-noise/surface_noise.wesl` is **plain WGSL** (validated through Naga `30.0.2` to both Metal 3.0 and HLSL SM 6.0) keeping the exact signatures:
- `fn noise(p: vec3<f32>) -> f32`
- `fn rough_noise(p: vec3<f32>, pixel: f32) -> f32`

Texture and sampler are declared at the top of `surface_noise.wesl`:
```wgsl
@group(2) @binding(101) var surface_noise_tex: texture_3d<f32>;
@group(2) @binding(102) var surface_noise_sampler: sampler;
```
When integrating into `crates/eng-bevy/src/surface/surface.wesl`:
1. Replace `@group(2)` with `@group(constants::MATERIAL_BIND_GROUP)`.
2. Optionally re-add `@if(CONSTANT_NOISE) { return 0.5; }` at the top of `rough_noise` if the constant-noise debug flag is still used.
3. Add `#[texture(101, dimension = "3d")]` and `#[sampler(102)]` to `Surface` in `crates/eng-bevy/src/surface/mod.rs`, backed by a single shared `64³` `R8Unorm` texture generated once at startup via the hash loop above.

If M1 benchmarking instead favors pure ALU with zero bind-group changes, copy `VEC_HASH_SKIP_NOISE_WGSL` (exact match) or `FAST_HASH_SKIP_NOISE_WGSL` (1-round hash) from `src/shaders.rs`.

## Running the Trial & Verification Suite

Run inside `tools/surface-noise/`:

```bash
# Run all 11 unit, Naga Metal/HLSL validation, and live Lavapipe GPU parity tests
CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=/tmp/cargo-target-lane4 cargo test

# Run the full 1280 x 800 benchmark + regenerate side-by-side PNGs into out/
CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=/tmp/cargo-target-lane4 cargo run --release
```

Side-by-side comparison PNGs (`old` left | `tex3d_skip` right, 2× box-downsampled) are written to `tools/surface-noise/out/` (git-ignored):
- `out/wall_0_3m_old_vs_tex3d_skip.png`
- `out/wall_2m_old_vs_tex3d_skip.png`
- `out/wall_20m_old_vs_tex3d_skip.png`
