# eng-governor

Standalone, Bevy-free, bit-exact deterministic adaptive quality ladder, frame-time governor, and VRAM texture budget guard implementing [`docs/specs/LOOK-PLAN.md`](../../docs/specs/LOOK-PLAN.md) and Milestone 2 L14 / Gate 5.

## Purpose

Holds target frame rates across radically different hardware — from a plain 8 GB Apple M1 MacBook Pro (`Beautiful` at 30 fps / `33.33 ms`, `Smooth` at 60 fps / `16.67 ms`) to an RTX 4090 (`DesktopUltra` at 4K 60 fps / `16.67 ms`) — by degrading graphics quality in strict priority order:

1. **Planar mirror resolution** (`mirror_scale`: `0.50 -> 0.25 -> 0.0`)
2. **Shadow draw distance & cascades** (`shadow_distance_m`, `shadow_cascades`)
3. **Whole-frame internal resolution** (`render_scale`, with smooth continuous DRS)
4. **Volumetric cloud & fog raymarch steps** (`cloud_raymarch_steps`, `volumetric_fog_steps`)
5. **Post-process extras** (`dof_enabled`, `ssao_enabled`)
6. **Never the waves** (`waves_physics_locked == true` is validated at load time and enforced on every frame).

## Units & Invariants

- **Units:** SI throughout (`m` for shadow distances, `ms` for frame timings, bytes / MiB for texture memory, dimensionless ratios for scales). Coordinate-system independent (`eng-governor` consumes scalar timings and emits render controls).
- **Determinism:** Pure Rust math via `libm` (`sqrt`, `floor`, `ceil`, `round`, `fabs`), `f64::total_cmp` sorting, and `BTreeMap`/`BTreeSet` (zero `HashMap`, zero OS clocks). Repeated runs match bit-for-bit (`f64::to_bits()`).
- **Zero per-frame heap allocations:** `FrameStats::push`, `FrameStats::snapshot`, `FrameGovernor::record_frame`, and `FrameGovernor::effective_settings` allocate zero bytes after construction.
- **Domain-agnostic API (M3 Gate 1):** Zero game-specific identifiers in any public type, method, or preset.

## Public API

| Need | Use |
|---|---|
| Built-in hardware presets (`Beautiful`, `Smooth`, `DesktopUltra`) | `EffectLadder::m1_beautiful_30fps`, `m1_smooth_60fps`, `rtx_4090_4k_60fps`, `QualityPreset` |
| Load / save validated RON ladders or governor configs | `EffectLadder::from_ron` / `to_ron`, `GovernorConfig::from_ron` / `to_ron`, `RenderSettings::from_ron` / `to_ron` |
| Construct the frame-time governor | `FrameGovernor::for_preset(preset)` or `FrameGovernor::new(config, ladder)` |
| Feed per-frame CPU/GPU/wall timings | `FrameGovernor::record_frame(FrameSample::new(cpu_ms, gpu_ms, total_ms)?)` |
| Fallback when hardware GPU timestamps are unavailable | `FrameSample::from_wall_and_cpu(cpu_ms, total_ms)` |
| Read current graphics settings (rung + continuous DRS) | `FrameGovernor::effective_settings()` -> `RenderSettings` |
| Inspect rolling `p50`/`p95`/`p99`, EMA, streaks, bottleneck | `FrameGovernor::state()` -> `GovernorState` |
| Track hard VRAM ceiling (`384 MiB` M1 / `1536 MiB` desktop) | `TextureBudget::m1_8gb`, `desktop_ultra`, `allocate`, `allocate_mb`, `set_external_bytes`, `report` |
| Standalone zero-alloc rolling frame stats | `FrameStats::new(window, alpha)`, `push`, `snapshot`, `percentile` |

## Demo

Runs a 60-second M1 Beautiful (30 fps) storm-entry, camera-zoom, CPU-burst, and calm-recovery simulation alongside a 384 MiB texture budget and a 100,000-iteration `--release` benchmark:

```bash
CARGO_TARGET_DIR=/tmp/cargo-target-eng-governor cargo run --release -p eng-governor --example demo
```

## Verification Checks

All 16 automated tests (`cargo test -p eng-governor`) verify analytical equations, control-law invariants, and error paths:

| Check | Formulation / Spec Reference | Measured Result |
|---|---|---|
| Degradation order (`m1_beautiful_30fps`) | `LOOK-PLAN.md` priority order | Exact: `mirror -> shadow -> render_scale -> clouds -> post`; `waves_physics_locked == true` on 120/120 frames |
| Anti-pumping hysteresis soak (1,000 frames) | Noisy `33.33 ± 2.0 ms` sine wave | `<= 4` transitions total, **0** back-and-forth thrashing flips (closed-loop and open-loop) |
| Fast spike recovery + climb-back | `42.0 ms` overload on `33.33 ms` target -> `18.0 ms` calm | Converges `<= 33.33 ms` in `< 2.0 s` (`~1.4 s` / `< 60` frames); recovers cleanly to R0 with **0** downward bounces |
| CPU-bound isolation | `cpu = 28 ms`, `gpu = 10 ms` on `16.67 ms` target | Reports `Bottleneck::CpuBound` + `CpuBoundWarning`, **0** GPU rung degradations |
| Combined CPU+GPU overload | `cpu = 22 ms`, `gpu = 24 ms` on `16.67 ms` target | Reports `Bottleneck::BothBound` and degrades GPU rungs |
| Exact rolling percentiles (`p50`, `p95`, `p99`) | NIST / Hyndman-Fan R-7 linear interpolation | `< 1e-12` error across partial, exact (`0..=100`), and wrapped (250 into 64-slot) ring buffers |
| EMA step response | $E_n = x_1 + (x_0 - x_1)(1 - \alpha)^n$ | `< 1e-12` error over 25 steps |
| Continuous DRS analytical pixel model | $T(s') = T(s)[(1-f) + f(s'/s)^2]$ | `< 1e-12` error vs analytical root (`libm::sqrt`) |
| 384 MiB M1 texture budget guard | `LOOK-PLAN.md` 8 GB Mac VRAM ceiling | `mip_bias = 0` (`<= 85%`), `+1` (`> 85%`), `+2` (`> 95%`), exact `over_budget_bytes`; rejects negative/NaN/0/empty |
| RON validation & wave-lock enforcement | All 3 presets + invalid configs | Exact round-trip equality; rejects `waves_physics_locked: false`, out-of-order tiers, NaN, out-of-range scales |
| Bit-exact determinism | 600-frame multi-phase scenario × 2 runs | Identical `f64::to_bits()` for every frame's `render_scale`, `mirror_scale`, `ema`, `p95`, `p99`, and `TextureBudgetReport` |

## Cost

Measured via `cargo run --release -p eng-governor --example demo` (100,000 iterations of `FrameGovernor::record_frame` + `effective_settings`, precomputed input table, single cloud CPU core):

- **Per-frame step cost:** **~0.62–1.18 µs/frame (`618–1,178 ns/frame`)** — `< 0.008%` of a 60 fps (`16.67 ms`) frame budget, with **zero heap allocations per frame**.

## Honest Limits

- **Unmeasured M1 rung costs:** The `predicted_savings_ms` numbers in `m1_beautiful_30fps()`, `m1_smooth_60fps()`, and `rtx_4090_4k_60fps()` come from the planning budgets in `LOOK-PLAN.md` §"Starting budgets" and MUST be recalibrated once real M1 and RTX 4090 benchmark data (Milestone 2 Job L1) is collected.
- **No direct macOS GPU timestamps in Bevy 0.20.1:** As noted in `LOOK-PLAN.md`, Bevy cannot currently time Metal GPU passes on macOS. Callers without custom Metal timestamp hooks must pass `FrameSample::from_wall_and_cpu(cpu_ms, total_ms)`, which works cleanly for GPU-bound frames but cannot separate simultaneous CPU+GPU saturation as accurately as true hardware timestamps.
- **Single scalar `pixel_bound_fraction`:** The analytical DRS model assumes a fixed resolution-dependent GPU fraction (`0.65`–`0.70`) per preset. Scenes dominated by shadow maps or skinning have a lower effective pixel fraction, so DRS may require 2–3 iterations instead of 1 to hit the exact target.
- **Advisory VRAM mipmap bias:** `TextureBudget` tracks memory and computes `recommended_mip_bias` (`0`, `+1`, `+2`) and `over_budget_bytes`, but does not own GPU texture handles or perform eviction itself — `eng-bevy` / asset streaming must apply the bias and evict textures.
- **M1 Smooth internal resolution floor:** `LOOK-PLAN.md` estimates "about 1024×640" (`0.40` scale of 2560×1600) for M1 Smooth, whereas `RenderSettings` enforces `render_scale >= 0.45` (`1152×720`) to protect MetalFX temporal stability. See [`DESIGN.md`](./DESIGN.md) for rationale and open questions.
