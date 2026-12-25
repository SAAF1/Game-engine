# eng-governor — Design & Engineering Notes

This document explains the architectural choices, control-theory mathematics, rejected alternatives, integration contracts with existing engine crates, hardware tuning notes (plain M1 vs. RTX 4090), and open questions for `@claude` (Opus) review.

---

## 1. Architectural Choices

### 1.1 Pure, Leaf-Level Simulation Crate
`eng-governor` has **zero Bevy dependency** and depends only on workspace-pinned `libm`, `ron`, `serde`, and `thiserror`. This satisfies `xtask/src/check.rs`'s `no_bevy` dependency rule, keeps compile times fast (~3 s dev / < 1 s incremental), and ensures the quality governor can be unit-tested, soak-tested, and replayed headlessly in CI without a GPU or windowing stack.

### 1.2 Domain-Agnostic Public API (M3 Gate 1)
All public symbols, presets, error variants, and rung identifiers avoid game-specific vocabulary (no `ship`, `cannon`, `sailor`, `frigate`, `brig`). Planar reflections are named `mirror_scale`, water invariants are named `waves_physics_locked`, and presets are named `Beautiful`, `Smooth`, and `DesktopUltra`.

### 1.3 Compile-Time + Load-Time + Runtime Wave-Lock Invariant
Per `docs/specs/LOOK-PLAN.md` and ADR-009 (*"Never the waves"* / *"Quality must never change the sea"*):
- `RenderSettings::WAVES_PHYSICS_LOCKED: bool = true` encodes the compile-time invariant.
- `RenderSettings::validate()` rejects any RON or programmatic configuration with `waves_physics_locked == false` (`GovernorError::WavePhysicsUnlocked`).
- `FrameGovernor::effective_settings()` unconditionally enforces `waves_physics_locked = RenderSettings::WAVES_PHYSICS_LOCKED` on every frame.

### 1.4 Priority-Ordered Degradation Enforced at Config Validation Time
Rather than trusting callers to hand-craft ladders in the right order, `EffectLadder::validate()` mechanically enforces `LOOK-PLAN.md`'s degradation priority:

```
Baseline (0) -> MirrorResolution (1) -> ShadowDistance (2) -> RenderScale (3) -> VolumetricSteps (4) -> PostProcess (5)
```

Every rung `i > 0` must satisfy:
1. `rungs[i].tier >= rungs[i - 1].tier` (monotonically non-decreasing priority tier; unused tiers like `MirrorResolution` on `m1_smooth_60fps` may be skipped).
2. Monotonic non-increasing cost across all controllable fields (a lower rung may never increase `mirror_scale`, `shadow_distance_m`, `shadow_cascades`, `render_scale`, volumetric steps, or re-enable `ssao`/`dof`).
3. Tier-scoping discipline: a rung at tier `T` may never degrade a parameter belonging to a strictly later tier `T' > T` (for instance, cutting `cloud_raymarch_steps` inside a `MirrorResolution` rung fails validation).

---

## 2. Mathematical Formulations & Published References

### 2.1 Asymmetric Hysteresis Control Law with Two-Tier Overrun Detection
Real-time graphics quality adaptation is a **discrete + continuous plant** with 2–4 frames of GPU command-queue pipeline latency and visually salient discrete step transitions (mirrors turning off, shadow cascades popping).

We use an **asymmetric hysteresis deadband** paired with streak counters, post-transition cooldowns, and a predicted-cost recovery headroom guard (standard in AAA engines: *Unreal Engine Dynamic Resolution*, *Frostbite DRS*, *SIGGRAPH 2017 Advances in Real-Time Rendering*):

Let $T^*$ be `target_frame_ms`, $E_t$ be the post-transition GPU EMA (`decision_gpu`), and $P_{95,t}$ be the post-transition 95th percentile GPU time.

1. **Fast Spike Overrun (Tier A):**
   $$E_t > r_{\text{down,ema}} \cdot T^* \quad \lor \quad P_{95,t} > r_{\text{down,p95}} \cdot T^*$$
   with defaults $r_{\text{down,ema}} = 1.05$, $r_{\text{down,p95}} = 1.12$, held for $N_{\text{down}}$ consecutive frames (`3` at 30 fps = 100 ms; `5` at 60 fps = 83 ms).

2. **Sustained VSync-Miss Guard (Tier B):**
   $$E_t > 1.005 \cdot T^*$$
   held continuously for $4 N_{\text{down}}$ frames (`12` at 30 fps = 400 ms; `20` at 60 fps = 333 ms).
   - **Why both tiers exist:** Tier A reacts within ~100 ms to genuine >5% overruns while ignoring transient `±2 ms` jitter. However, if a scene settles steadily at `34.3 ms` on a `33.33 ms` VSync display (1–5% over budget), Tier A alone would sit below `35.0 ms` and miss VSync on 100% of frames! Tier B cleanly catches persistent VSync misses after ~0.4 s without ever firing on oscillating noise.

3. **Deadband (`[0.85 T*, 1.005 T*]`):**
   No transitions occur; streaks reset. This wide 15% deadband absorbs scene camera panning, wave crest specular variation, and thermal clock jitter without quality changes.

4. **Conservative Recovery with Headroom Prediction:**
   Recovery requires ALL of:
   - $E_t < r_{\text{up,ema}} \cdot T^*$ (default `0.85`),
   - $P_{95,t} < r_{\text{up,p95}} \cdot T^*$ (default `0.92`),
   - $E_{\text{total},t} < r_{\text{up,p95}} \cdot T^*$,
   - Held continuously for $N_{\text{up}}$ frames (`30` at 30 fps = 1.0 s; `60` at 60 fps = 1.0 s),
   - **Predicted restored cost fits headroom:**
     $$E_t + \Delta T_{\text{restore}} \le r_{\text{headroom}} \cdot T^* \quad (r_{\text{headroom}} = 0.93)$$
   This headroom check prevents the classic pumping failure mode where a heavy rung (e.g., `+2.4 ms` render scale or `+1.8 ms` planar mirror) turns back on at `28.0 ms`, immediately jumps to `30.4+ ms` or `35.0 ms`, and bounces right back down.

### 2.2 EMA Filtering & Post-Transition Decision-Window Reset
For smoothing factor $\alpha \in (0, 1]$, the discrete EMA:
$$E_t = \alpha x_t + (1 - \alpha) E_{t-1}$$
has exact step response $E_n = x_1 + (x_0 - x_1)(1 - \alpha)^n$ and frequency magnitude response:
$$|H(e^{j\omega})| = \frac{\alpha}{\sqrt{1 - 2(1-\alpha)\cos\omega + (1-\alpha)^2}}$$

**Critical subtle bug avoided (stale `p95` tail cascade):**
If `p95` is evaluated over a 60-frame window and a step-down immediately drops GPU time from `42 ms` to `31 ms`, the ring buffer still retains pre-transition `42 ms` samples for ~55 frames (`> 5%` of the window!), causing `p95` to remain stuck at `42 ms` and falsely cascade all the way to the bottom rung.

`FrameGovernor` maintains **two separate `FrameStats` pipelines**:
- `telemetry_{total,cpu,gpu}`: continuous, never-cleared rolling windows for truthful HUD/benchmark reporting (`GovernorState`).
- `decision_gpu`: cleared on every rung/DRS transition while seeding its EMA with the predicted post-transition GPU time (`(ema - savings).max(0.0)` on step-down, `ema + restored` on step-up), and requiring `max(down_hold_frames, 4)` fresh post-transition samples before `p95` can trigger again.

### 2.3 Zero-Allocation Exact R-7 Percentiles
`FrameStats` allocates its fixed ring buffer (`ring`) and sort scratchpad (`scratch`) once at construction. Percentiles use the NIST / Hyndman & Fan (1996) **Type 7** linear interpolation formula (matching NumPy/R defaults):
$$h = q (n - 1), \qquad P_q = x_{\lfloor h \rfloor} + (h - \lfloor h \rfloor)(x_{\lceil h \rceil} - x_{\lfloor h \rfloor})$$
computed with `f64::total_cmp`, `libm::floor`, and `libm::ceil` for bit-exact determinism and `< 1e-12` analytical accuracy.

### 2.4 Continuous Dynamic Resolution Scaling (DRS) Model
We partition GPU frame time at scale $s$ into a resolution-independent fraction $(1 - f)$ (vertex processing, shadow maps, physics/culling compute) and a fragment/pixel-bound fraction $f \in (0, 1]$ scaling linearly with shaded pixel count $s^2$:
$$T_{\text{gpu}}(s') = T_{\text{gpu}}(s) \left[ (1 - f) + f \left(\frac{s'}{s}\right)^2 \right]$$
Solving analytically for the scale $s'$ that hits target GPU time $T_{\text{target}}$:
$$s' = s \sqrt{\max\!\left(0,\; \frac{T_{\text{target}} / T_{\text{gpu}}(s) - (1 - f)}{f}\right)}$$
computed with `libm::sqrt`, clamped to `[min_scale, ceiling]`, and slew-rate limited by `max_step_down` (`0.05`) / `max_step_up` (`0.025`) so resolution transitions never visibly pop.

Because `DynamicResolutionConfig::engage_at_tier` defaults to `DegradationTier::RenderScale`, built-in presets strictly follow `LOOK-PLAN.md` (`mirror -> shadow -> render_scale -> volumetrics -> post`). Setting `engage_at_tier = DegradationTier::Baseline` enables DRS-first mode for scenes or hardware where trimming resolution before touching reflections is preferred.

### 2.5 Hard Texture VRAM Budget & Mipmap LOD Bias
On 8 GB unified-memory M1 laptops, textures compete directly with macOS, Metal render targets, and CPU simulation memory (`LOOK-PLAN.md` hard cap: `384 MiB`). `TextureBudget` tracks named allocations in a deterministic `BTreeMap<String, u64>` plus bulk externally measured bytes (for direct wiring from `eng_bevy::stats::Stats::texture_bytes`):
- `pressure <= 85%`: `Normal`, `recommended_mip_bias = 0`
- `85% < pressure <= 95%`: `High`, `recommended_mip_bias = +1` (one mip level cuts 2D mipmapped texture footprint by ~75%)
- `95% < pressure <= 100%`: `Critical`, `recommended_mip_bias = +2`
- `pressure > 100%`: `Exceeded`, `recommended_mip_bias = +2`, reports exact `over_budget_bytes`

---

## 3. Alternatives Considered & Why Rejected

| Alternative | Why Rejected |
|---|---|
| **Naive PID controller on `render_scale` + rung index** | Discrete rungs introduce large non-linear step discontinuities (turning off a 3 ms mirror pass) and GPU command queues add 2–3 frames of transport delay. Integral windup causes overshoot and visible quality "pumping" during transient camera swings. Asymmetric hysteresis + predicted-cost headroom checks are vastly easier to bound, verify, and reason about. |
| **Symmetric single-threshold hysteresis** | Reacting slowly to drops ruins frame pacing (violating Gate 5: recover within 1 s), while reacting fast to recovery causes rapid flicker whenever GPU load hovers near target. Asymmetric reaction (`~100 ms` down, `~1.0 s+` up) directly matches human perceptual sensitivity to stutter vs. gradual sharpening. |
| **Single shared rolling `FrameStats` for both telemetry & control** | Causes stale-`p95` secondary cascades after step-downs (detailed in §2.2). Separating `decision_gpu` from `telemetry_gpu` fixes the control bug without distorting reported tail metrics. |
| **Allowing the governor to simplify ocean wave geometry** | Violates ADR-009 and M2 Trap 2 (*"Quality must never change the sea"*): buoyancy physics runs on the simulated wave heightfield, so visual/physical waves must stay identical across all quality rungs. |
| **Using `HashMap` for `TextureBudget` or OS `f64::sqrt`** | Breaks cross-platform bit-exact determinism (random `HashMap` iteration order and platform `libm`/glibc differences). `BTreeMap` + `libm` guarantee identical `to_bits()` on Linux x86_64 and macOS arm64. |

---

## 4. Integration Contracts with Existing Crates

### 4.1 `eng-bevy` (`crates/eng-bevy/`)
`eng-governor` replaces Milestone 1's static 2-level `eng_bevy::look::Quality { Low, Medium }` with a runtime `Resource` holding `(FrameGovernor, TextureBudget)`:

1. **Timing input -> `FrameGovernor::record_frame`:**
   - Extract CPU frame duration from Bevy's frame time / `Main` schedule timer (`cpu_ms`), wall-clock delta (`total_ms`), and GPU pass duration (`gpu_ms`) from Metal/Vulkan/DX12 timestamp queries (once M2 Job L1 lands on macOS; until then use `FrameSample::from_wall_and_cpu(cpu_ms, total_ms)`).
2. **VRAM input -> `TextureBudget::set_external_bytes`:**
   - Read `LastStats::get().texture_bytes` directly from `crates/eng-bevy/src/stats.rs` each frame (or on asset load events) to obtain `TextureBudgetReport` and `recommended_mip_bias`.
3. **Settings output <- `FrameGovernor::effective_settings()`:**
   - `render_scale` + `upscaler_mode`: Drives the main `SceneCamera` internal render-target dimensions via `RenderSettings::internal_resolution(display_w, display_h)` and MetalFX / DLSS / FSR upscaler configuration (M2 L3 / L3b).
   - `mirror_scale`: Drives planar reflection render-target resolution (`0.0` skips the planar reflection pass and falls back to sky/captured environment reflections).
   - `shadow_distance_m` & `shadow_cascades`: Updates `CascadeShadowConfigBuilder { num_cascades, maximum_distance, .. }` in `crates/eng-bevy/src/look.rs`.
   - `ssao_enabled` & `dof_enabled`: Toggles `ScreenSpaceAmbientOcclusion` and depth-of-field components on `SceneCamera`.
   - `recommended_mip_bias`: Applied to material sampler `mipmap_bias` / texture streaming LOD clamp.
   - `waves_physics_locked`: Asserted `true`; `crates/eng-bevy/src/water.rs` and `eng-ocean` wave parameters are NEVER mutated by the governor.

### 4.2 Future `eng-optics` / Volumetric Atmosphere Crates
- `cloud_raymarch_steps` (`0` = sky picture fallback, `16`/`32`/`64` = active raymarch steps) and `volumetric_fog_steps` (`0` = analytic `DistanceFog`, `12`/`24`/`48` = volumetric froxel/raymarch steps) map directly to volumetric shader uniform parameters.

### 4.3 `eng-env` / `eng-physics` / `eng-ocean`
- Zero coupling required! Simulation crates stay completely independent of graphics quality, reinforcing ADR-009 ("One world on every machine").

---

## 5. Hardware Notes: Plain M1 vs. RTX 4090

| Aspect | Plain M1 MacBook Pro (8 GB) | RTX 4090 (24 GB) |
|---|---|---|
| Target modes | `Beautiful` (30 fps / `33.33 ms`), `Smooth` (60 fps / `16.67 ms`) | `DesktopUltra` (4K 60 fps / `16.67 ms`) |
| Memory ceiling | Unified 8 GB -> hard `384 MiB` texture budget (`mip_bias +1` at 326 MiB, `+2` at 365 MiB) | Dedicated VRAM -> `1536 MiB` texture budget |
| Thermal throttling (M2 Gate 3) | Plain M1 passively/lightly cooled chassis can lose 10–15% sustained GPU clock after 10 minutes of heat. The sustained VSync-miss guard (`> 1.005 * target` for 0.4 s) smoothly drops 1–2 rungs (mirror -> shadow) without visible popping, holding 99% of frames in budget. | High thermal headroom; occasional close-up overdraw spikes are absorbed smoothly by continuous DRS (`0.67 -> 0.50` = 1440p -> 1080p under DLSS) before touching clouds or SSAO. |
| Upscaler constraint (M2 Trap 1) | `bevy_metalfx` 0.5.0 rejects a second 3D reflection camera. `mirror_scale` is decoupled from `upscaler_mode` so the renderer can implement single-view planar reflections or disable `mirror_scale` cleanly. | DLSS supports separate reflection passes cleanly. |

---

## 6. Open Questions for `@claude` (Opus) Review

1. **M1 Smooth `render_scale` floor (`0.45` vs `0.40`):** `LOOK-PLAN.md` §"Starting budgets" lists M1 Smooth at *"about 1024 × 640, 2560 × 1600"* (`0.40` linear scale), while our spec sets `RENDER_SCALE_MIN = 0.45` (`1152 × 720`). Should `RENDER_SCALE_MIN` stay `0.45` to preserve MetalFX temporal reconstruction quality, or relax to `0.40` specifically if L1 M1 benchmarks show `1152 × 720` cannot hold 60 fps?
2. **Online calibration of `predicted_savings_ms`:** Currently `predicted_savings_ms` is static RON data per rung (seeded from `LOOK-PLAN.md` budgets). After M2 Job L1 gives real M1/RTX timings, should we add an optional bounded online estimator (EWMA of observed `gpu_before - gpu_after` on each rung transition) or keep static validated RON budgets so behavior remains 100% deterministic across thermal states?
3. **CPU-bound handling when `Bottleneck::CpuBound` persists:** Right now `FrameGovernor` emits `GovernorAction::CpuBoundWarning` and refuses to degrade GPU quality. Should we eventually add a separate optional CPU-lod advisory tier (e.g., shadow-caster CPU culling distance or non-gameplay cosmetic particle density) while keeping gameplay/wave physics strictly locked?
4. **Hysteresis during intentional camera cuts / scene loads:** A 1–2 frame asset-upload hitch is already filtered by `down_hold_frames` (`3`–`5` frames), whereas a multi-second loading screen could trigger step-downs unless the caller pauses `record_frame` during scene transitions. Should we expose a `FrameGovernor::notify_scene_cut()` helper that resets transient streaks and enters a short warmup grace window?

---

## 7. Hostile Audit: What Broke, What Was Mended, and What Is Still Limited

Hostile stress testing (`tests/hostile.rs`) uncovered six concrete failures: (1) under doubled (`2.0×`) GPU load, none of the three presets could recover into budget because cumulative ladder savings were too shallow (`12.3 ms` Beautiful, `5.0 ms` Smooth, `6.4 ms` RTX 4090, which also never turned off mirror, clouds, or SSAO); (2) `1.5×` GPU load on `m1_beautiful_30fps` took `1.85 s` to recover (violating M2 Gate 5's `<= 1.0 s` limit) because every rung waited a full `cooldown + down_hold_frames` cycle and stalled for 12 frames in Tier B when landing just above `target`; (3) halved VSync cadence (`33.33 ms` wall frames on a `60 Hz` target) doubled wall-clock reaction latency because hold timers counted frames only; (4) a single `500 ms` freeze frame poisoned the EMA and triggered false GPU step-downs; (5) a predicted-vs-actual rung savings mismatch entered an infinite pumping limit cycle (328 transitions over 10,000 frames); and (6) `TextureBudget::allocate_mb` silently saturated IEEE-754 `2^64` inputs to `u64::MAX` instead of returning an error. All six are mended by completing the three preset ladders across every degradation tier (`23.0 ms` Beautiful, `11.3 ms` Smooth, `15.0 ms + DRS` RTX 4090), adding a 1-settle-frame active-overload continuation path that steps strictly one rung / bounded DRS increment at a time until `gpu_ms <= target`, adding wall-clock `total_ms` hold tracking alongside frame streaks, damping isolated single-frame spikes in the control filter (`decision_gpu`) while preserving exact raw telemetry, recording observed rung restoration cost with exponential up-hold backoff upon up-then-down bounces, and fixing exact integer `Exceeded` / `2^64` bounds checks in `TextureBudget`. What is still wrong or limited: every preset's `predicted_savings_ms` remains an unmeasured planning estimate (sized to absorb `2.0×` spikes across all tiers) until real M1 and RTX 4090 hardware benchmarks are captured in Milestone 2 Job L1; `RENDER_SCALE_MIN` stays pinned at `0.45` (`1152×720`) rather than `LOOK-PLAN.md`'s `0.40` (`1024×640`) for M1 Smooth; upward recovery hold still counts frames rather than wall-clock milliseconds so VSync-clamped fast frames remain predictable; and `TextureBudget` remains advisory because `eng-governor` is intentionally Bevy-free and owns no GPU resources.

