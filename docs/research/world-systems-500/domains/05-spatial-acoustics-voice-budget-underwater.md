# Domain D05 — Spatial Acoustics, 3,000-Source Voice Budgeting, Occlusion, Doppler & Underwater Audio (`W201–W250`)

> **Canonical Round 3 Catalog:** 50 promoted blueprints (`W201–W250`) audited from 70 raw candidates (`D05-01`–`D05-70`) by Fresh Critic C05.  
> **Target Crates:** `crates/eng-audio/`, `crates/eng-sim/`, `crates/eng-bevy/`, `crates/eng-physics/`, `tools/cooker`, `xtask`.  
> **Baseline:** `crates/eng-audio/` (`RATE = 48_000` Hz, `800` frames/tick, `Bank::voices`, `Player`, `Mixer`, `Desk`, `Order`, `Reach`, `Space::{Open, Physical}`, `Limiter`, `Endless`, `Foley`; measured `0.29 ms/step` for 32 voices + weather without rays; `eng-audio` depends only on `eng-core`, `eng-physics`, `hound`, `ron`, `serde`, `thiserror`, optional `cpal`).  
> **Guardrails:** Strict `ADR-001` (no Bevy in sim/audio crates), `ADR-010` (deterministic fixed-step `DT = 1/60`, multi-listener, save-safe, seed + sim-time only), `ADR-011` (own Rust mixer + `cpal` + `hound`, zero MPL-2.0), Four-Customer generality (Siege, Flight, Road, Sailing), `0.00 ms` when untouched/unseen, and zero duplication of `E458`, `E464–E466`, `E481–E484`, `E487`, `E490`, `E493–E495`, `E499`, `E500`, `M474`, `M487`, `M488`.

---

## 1. Domain Scorecard

| Metric | Count | Notes |
|---|---:|---|
| **Raw Candidates Audited** | **70** | `D05-01`–`D05-70` |
| **Promoted to Canonical (`W201–W250`)** | **50** | `21` `SURVIVE` + `29` `SALVAGE` (all fixes merged inline) |
| **Reserve Pool** | **8** | `D05-09`, `D05-12`, `D05-26`, `D05-28`, `D05-29`, `D05-30`, `D05-33`, `D05-44` (`2` `SURVIVE`, `6` `SALVAGE`) |
| **Killed (`GRAVEYARD.md`)** | **12** | `D05-23`, `D05-31`, `D05-32`, `D05-35`, `D05-51`, `D05-57`, `D05-58`, `D05-60`, `D05-65`, `D05-67`, `D05-69`, `D05-70` |
| **Confidence Breakdown (Promoted 50)** | **45 / 4 / 1** | `45` `Proven / Safe`, `4` `Strong Bet`, `1` `Big Swing (Experimental)` |
| **Evidence Tag Breakdown (Promoted 50)** | **2 / 47 / 1** | `2` `measured`, `47` `derived`, `1` `guess` (with 1-day falsification test) |
| **Competing Groups Preserved** | **3** | `CG-D05-A` (4), `CG-D05-B` (4), `CG-D05-C` (4) |

---

## 2. Competing Technique Groups (*"Likely Duplicative — Benchmark & Pick One"*)

| Group ID | Problem Solved | Competing Entries | Tradeoff Summary |
|---|---|---|---|
| **`CG-D05-A`** | **3,000-Source Voice Aggregation** | `W201`, `W202`, `W203`, `W204` | `W201` (geodesic-shell power centroid, deterministic `<= 48` voices) vs `W202` (Bregman common-fate cohort fusion) vs `W203` (ReSTIR-Audio WRS ray-proposer + sticky admission) vs `W204` (6-band ERB SVF virtualization bed). Benchmark 3,000-emitter Siege/Road stress scenes and pick primary + optional background bed. |
| **`CG-D05-B`** | **Binaural / HRTF Spatialization** | `W211`, `W212`, `W213`, `W214` | `W211` (Order-3 dual-bus SH-HRTF + Woodworth ITD, `~0.32 ms`) vs `W212` (zero-table SVF parametric pinna/torso, `~0.14 ms`) vs `W213` (hybrid `N=128` FFT HRIR top-16 + parametric 17–64, `~0.16–0.24 ms`) vs `W214` (9-ch SOA virtual-speaker decode, `~0.12 ms`). Benchmark elevation accuracy vs M1 Pro CPU cost. |
| **`CG-D05-C`** | **Outdoor & Dynamic Early Reflections** | `W225`, `W226`, `W227`, `W228` | `W225` (amortized sparse image-source ray cache, `<= 24` rays/tick) vs `W226` (zero-raycast heightfield horizon slapback) vs `W227` (`64 B` offline-baked parametric probe grid) vs `W228` (radar/sonar clutter-cell fixed-delay TDN, zipper-free at `100 m/s`). Benchmark dynamic destruction vs high-speed Flight/Road smoothness. |

---

## 3. Summary Table (`W201–W250`)

| ID | Source | Verdict | Confidence | Evidence | Competing Group | Title |
|---|---|---|---|---|---|---|
| `W201` | `D05-01` | `SALVAGE` | `Proven / Safe` | `derived` | `CG-D05-A` | Listener-Relative Geodesic-Shell Emitter Aggregation (3,000→48 Voices) |
| `W202` | `D05-02` | `SURVIVE` | `Strong Bet` | `derived` | `CG-D05-A` | Auditory Scene Analysis (Bregman) Common-Fate Stream Grouping |
| `W203` | `D05-03` | `SALVAGE` | `Big Swing (Experimental)` | `guess` | `CG-D05-A` | Stochastic Importance-Sampled Voice Reservoir (ReSTIR-Audio) |
| `W204` | `D05-04` | `SALVAGE` | `Proven / Safe` | `derived` | `CG-D05-A` | Multiband ERB Spectral-Envelope Virtualization Bed (Telecom-Codec Crowd Floor) |
| `W205` | `D05-05` | `SALVAGE` | `Proven / Safe` | `derived` | `None` | ITU-R BS.1770 K-Weighted Bus Loudness Metering & Transparent Sidechain Ducking |
| `W206` | `D05-06` | `SALVAGE` | `Proven / Safe` | `derived` | `None` | Hysteretic Voice-Stealing Guard with Transient Novelty Boost & Minimum-Hold |
| `W207` | `D05-07` | `SURVIVE` | `Proven / Safe` | `derived` | `None` | Cinema-Stem Concurrency Quotas & Spatial-Radius Retrigger Deduplication |
| `W208` | `D05-08` | `SALVAGE` | `Proven / Safe` | `derived` | `None` | Virtual-Voice Cursor Tracking & Phase-Accurate Re-Materialization (Beyond `E483`) |
| `W209` | `D05-10` | `SALVAGE` | `Proven / Safe` | `derived` | `None` | Continuous Moving-Emitter Lifecycle (`EmitterId`, Loop Crossfade, `Order::Track`) |
| `W210` | `D05-11` | `SALVAGE` | `Proven / Safe` | `derived` | `None` | ISO 226 Equal-Loudness Weighting for Voice Priority |
| `W211` | `D05-13` | `SALVAGE` | `Proven / Safe` | `derived` | `CG-D05-B` | Order-3 Spherical-Harmonic Compressed HRTF (SH-HRTF) with Woodworth ITD |
| `W212` | `D05-14` | `SALVAGE` | `Proven / Safe` | `derived` | `CG-D05-B` | Parametric Structural Pinna-Torso Binaural Model (Zero-Table Pure Math) |
| `W213` | `D05-15` | `SALVAGE` | `Proven / Safe` | `derived` | `CG-D05-B` | Hybrid Partitioned-FFT HRIR (Top-16 Hero Voices) + Parametric Fallback (Voices 17–64) |
| `W214` | `D05-16` | `SURVIVE` | `Proven / Safe` | `derived` | `CG-D05-B` | 2nd-Order Ambisonics (9-Ch SOA) Virtual-Speaker Binaural Decoder (Beyond `E490`) |
| `W215` | `D05-17` | `SURVIVE` | `Proven / Safe` | `derived` | `None` | Duda-Martens Rigid-Sphere Near-Field ILD & Acoustic Parallax Model |
| `W216` | `D05-18` | `SALVAGE` | `Proven / Safe` | `derived` | `None` | Volumetric & Polyline Extended-Source Angular Spread (Surf, Fires, Rivers, Highways) |
| `W217` | `D05-19` | `SALVAGE` | `Proven / Safe` | `derived` | `None` | Explicit Monitoring-Profile Adaptation (Headphones vs Stereo Speakers vs Mono) |
| `W218` | `D05-20` | `SURVIVE` | `Proven / Safe` | `measured` | `None` | Offline Magnitude Least-Squares (MagLS) High-Frequency HRIR Phase Relaxation |
| `W219` | `D05-21` | `SURVIVE` | `Proven / Safe` | `derived` | `None` | Analytical Directivity-Balloon Radiation Patterns & Off-Axis High-Frequency Rolloff |
| `W220` | `D05-22` | `SALVAGE` | `Proven / Safe` | `derived` | `None` | Per-Voice Thiran Allpass Sub-Sample Fractional ITD Delay with Slew Limiter |
| `W221` | `D05-24` | `SURVIVE` | `Proven / Safe` | `derived` | `None` | Physical Speed-of-Sound Propagation Delay Queue (`343 m/s` Air / `1480 m/s` Water) |
| `W222` | `D05-25` | `SALVAGE` | `Proven / Safe` | `derived` | `None` | Dual-Velocity Kinematic Doppler Pitch Shift with Smooth Sub-Sonic Clamp |
| `W223` | `D05-27` | `SALVAGE` | `Proven / Safe` | `derived` | `None` | ISO 9613-1 Atmospheric Air-Absorption Cascade (Temperature & Humidity Coupled) |
| `W224` | `D05-34` | `SURVIVE` | `Proven / Safe` | `derived` | `None` | Sub-Tick Impulse Alignment (`offset_frames: 0..799`) in `Order::Start` |
| `W225` | `D05-36` | `SALVAGE` | `Proven / Safe` | `derived` | `CG-D05-C` | Stochastic Sparse Image-Source Ray Cache with Temporal Coherence (<= 24 Rays/Tick) |
| `W226` | `D05-37` | `SALVAGE` | `Proven / Safe` | `derived` | `CG-D05-C` | Heightfield Horizon-Profile Slapback Echo Estimator (Zero-Raycast Terrain Echoes) |
| `W227` | `D05-38` | `SURVIVE` | `Strong Bet` | `derived` | `CG-D05-C` | Compact Directional Acoustic Probe Grid (Parametric Early-Reflection Baking, Beyond `E500`) |
| `W228` | `D05-39` | `SURVIVE` | `Strong Bet` | `derived` | `CG-D05-C` | Radar/Sonar Clutter-Cell Specular Cluster Tapped Delay Network |
| `W229` | `D05-40` | `SURVIVE` | `Proven / Safe` | `derived` | `None` | Amortized Round-Robin Occlusion Ray Scheduler with Angular-Velocity Invalidation |
| `W230` | `D05-41` | `SALVAGE` | `Proven / Safe` | `derived` | `None` | Architectural Mass-Law Frequency-Dependent Wall Transmission Loss |
| `W231` | `D05-42` | `SALVAGE` | `Proven / Safe` | `derived` | `None` | 2-Step Silhouette-Edge Fresnel Diffraction Estimator (Beyond `space.rs` Midpoint Bypass) |
| `W232` | `D05-43` | `SURVIVE` | `Proven / Safe` | `derived` | `None` | Continuous Interior↔Exterior Enclosure State & Directional Portal-Leak Weather Bus |
| `W233` | `D05-45` | `SURVIVE` | `Proven / Safe` | `derived` | `None` | ISO 9613-2 Volumetric Foliage & Forest-Canopy Excess Attenuation |
| `W234` | `D05-46` | `SURVIVE` | `Proven / Safe` | `measured` | `None` | Zero-Allocation Stack-Fixed Ignore List & Batched `Space::eval_batch` |
| `W235` | `D05-47` | `SURVIVE` | `Proven / Safe` | `derived` | `None` | Vehicle-Cabin & Hull-Enclosure Acoustic Isolation with Chassis-Resonance Coupling |
| `W236` | `D05-48` | `SALVAGE` | `Proven / Safe` | `derived` | `None` | Online Fibonacci-Sphere Geometry Probing for Dynamic Room Volume & Mean Free Path |
| `W237` | `D05-49` | `SURVIVE` | `Proven / Safe` | `derived` | `None` | Zero-Cost-Bypass Multi-Bus Mixer Graph (`Direct`, `Early`, `Late`, `Submerged`) |
| `W238` | `D05-50` | `SALVAGE` | `Proven / Safe` | `derived` | `None` | Air↔Water Acoustic Impedance Mismatch Filter ($Z_{\text{water}}/Z_{\text{air}} \approx 3500$) |
| `W239` | `D05-52` | `SALVAGE` | `Proven / Safe` | `derived` | `None` | Continuous Ear-Submersion Meniscus Plunge, Drain & Surface-Bob Crossfade |
| `W240` | `D05-53` | `SURVIVE` | `Proven / Safe` | `derived` | `None` | Hull-Conducted Structure-Borne Underwater Flanking Transmission |
| `W241` | `D05-54` | `SURVIVE` | `Proven / Safe` | `derived` | `None` | Underwater Binaural Localization Collapse (`0.23×` ITD & Bone-Conduction Narrowing) |
| `W242` | `D05-55` | `SALVAGE` | `Proven / Safe` | `derived` | `None` | Wenz-Curve Depth- & Sea-State-Driven Underwater Ambient Hydrophone Bed |
| `W243` | `D05-56` | `SALVAGE` | `Strong Bet` | `derived` | `None` | Shallow-Water Lloyd's Mirror Phase-Inverted Surface Reflection & Seabed Bounce |
| `W244` | `D05-59` | `SALVAGE` | `Proven / Safe` | `derived` | `None` | Unified `MediumPath` Classifier on `Space` Trait (`Air`, `Water`, `HullFlank`, `Crossed`) |
| `W245` | `D05-61` | `SURVIVE` | `Proven / Safe` | `derived` | `None` | Decoupled `AudioFrame` Event Log in `eng-sim` (Closing the `ENGINE-PLAN.md` Wiring Gap) |
| `W246` | `D05-62` | `SALVAGE` | `Proven / Safe` | `derived` | `None` | `eng-bevy` `AudioPlugin` Bridge with `f64` Floating-Origin Compensation |
| `W247` | `D05-63` | `SALVAGE` | `Proven / Safe` | `derived` | `None` | True Multi-Listener Pool (`ListenerId(u32)`) & Shared-Occlusion Split-Screen Bus |
| `W248` | `D05-64` | `SURVIVE` | `Proven / Safe` | `derived` | `None` | Deterministic Audio-State Save/Load Re-Hydration (Zero DSP Filter Serialization) |
| `W249` | `D05-66` | `SALVAGE` | `Proven / Safe` | `derived` | `None` | Graceful `cpal` Device Hot-Swap, Stall Recovery & Headless Auto-Drain |
| `W250` | `D05-68` | `SURVIVE` | `Proven / Safe` | `derived` | `None` | Deterministic Headless CI Audio Regression Suite (`xtask shot --audio` Metrics) |

---

## 4. Block 1 — 3,000-Source Voice Budgeting, Psychoacoustic Culling & Mix Ergonomics (`W201–W210`)

### W201 — Listener-Relative Geodesic-Shell Emitter Aggregation (3,000→48 Voices)
**Source Candidate:** `D05-01`  
**Critic Verdict:** `SALVAGE` (Merged fix: cap macro-stems at `<= 4` and select top-24 occupied cells by summed acoustic power so `24 hero + <= 24 aggregate <= 48` strictly holds; corrected RAM to `9.2 KB`; specified aggregate sample selection.)  
**Provenance:** `[NEW-ARCHITECTURE]`  
**Confidence:** `Proven / Safe`  
**Target Crates:** `crates/eng-audio` (`player.rs`, new `cluster.rs`)  
**Competing Group:** `CG-D05-A: 3,000-Source Voice Aggregation`  
**Four-Customer Fit:** Siege (3,000 footsteps/fires/impacts), Flight (ground battle/wind belts below), Road (dense highway traffic), Sailing (crew + rigging + breaking surf).  
**Mechanism:** Partition emitters beyond the top `K = 24` foreground hero voices into a listener-centered grid of 12 icosahedral solid-angle sectors × 3 logarithmic distance shells (`15–60 m`, `60–250 m`, `250+ m`) collapsed into `<= 4` macro-stems (`4 × 36 = 144` accumulator cells). Rank occupied `(sector, shell, stem)` cells by summed acoustic power $L_{\Sigma} = 10\log_{10}(\sum 10^{L_i/10})$ and promote only the top `<= 24` cells into `Mixer`, strictly guaranteeing `24 hero + <= 24 aggregate <= 48` active voices regardless of whether 300 or 3,000 emitters are active. Each promoted aggregate cell plays the stem's designated crowd/aggregate sample (or loudest constituent's sample) positioned at the power-weighted centroid $\bar{p} = \sum w_i p_i / \sum w_i$ with angular spread width derived from cell variance.  
**Cost & Evidence:** `derived` — `3,000 emitters × (3 dot products + 1 log2 shell index + 1 accumulation) ≈ 45k FLOPs ≈ 0.015 ms/tick` on M1 Pro P-core; `144` bin accumulators (`4 stems × 36 cells`) × `64 B` = `9.2 KB` RAM; `0.00 ms` when emitter count `<= Bank::voices`.  
**ADR-010 & Guardrails:** Deterministic integer bin indexing + fixed-order summation per `ListenerId`; pure Rust in `eng-audio`, zero Bevy or MPL-2.0 (`ADR-001`, `ADR-010`, `ADR-011`).

### W202 — Auditory Scene Analysis (Bregman) Common-Fate Stream Grouping
**Source Candidate:** `D05-02`  
**Critic Verdict:** `SURVIVE`  
**Provenance:** `[NEW-CROSS-DOMAIN]` (Psychoacoustics / Bregman 1990 Auditory Scene Analysis)  
**Confidence:** `Strong Bet`  
**Target Crates:** `crates/eng-audio` (`player.rs`, new `streams.rs`)  
**Competing Group:** `CG-D05-A: 3,000-Source Voice Aggregation`  
**Four-Customer Fit:** Siege (marching formations, volley impacts), Flight (formation aircraft), Road (platooned vehicles), Sailing (synchronized oars/rigging/wave crests).  
**Mechanism:** Apply Bregman's perceptual grouping cues—common onset (`|Δt| <= 20 ms`), common spatial velocity (`|v_i - v_j| < 2.0 m/s`), and shared spectral class—to fuse correlated emitter cohorts into 1–2 stereo-widened composite voices before voice allocation. A single composite voice plays a density-indexed asset variant (solo / small-group / crowd) with micro-jittered phase decorrelation, avoiding comb-filtering phaser artifacts when 80 identical samples trigger on the same `60 Hz` tick.  
**Cost & Evidence:** `derived` — Spatial-velocity hash over `3,000` emitters using 1-pass radix bucket (`256` buckets × `32 B` = `8 KB`): `~30k ops ≈ 0.01 ms/tick` on M1 Pro; saves `20–40` mixer voices during synchronized bursts (`~0.18 ms/tick` saved in `Mixer::mix`).  
**ADR-010 & Guardrails:** Deterministic sort by `(category, spatial_cell, event_id)` before grouping; per-listener stateless per tick (`ADR-010`), pure Rust (`ADR-011`).

### W203 — Stochastic Importance-Sampled Voice Reservoir (ReSTIR-Audio)
**Source Candidate:** `D05-03`  
**Critic Verdict:** `SALVAGE` (Merged fix: restrict WRS to candidate ray-testing proposal only; keep admitted `Mixer` voices sticky under `W206` hysteresis to prevent audible 50 ms stutter.)  
**Provenance:** `[NEW-LITERATURE]` (Bitterli et al., SIGGRAPH 2020 Weighted Reservoir Sampling adapted to spatial acoustics)  
**Confidence:** `Big Swing (Experimental)`  
**Target Crates:** `crates/eng-audio` (`player.rs`, `space.rs`)  
**Competing Group:** `CG-D05-A: 3,000-Source Voice Aggregation`  
**Four-Customer Fit:** Siege (thousands of occluded skirmishers/fires), Flight (city/terrain emitters), Road (urban traffic behind buildings), Sailing (below-deck & multi-ship battles).  
**Mechanism:** Instead of evaluating expensive `Space::blocked` raycasts on all 3,000 emitters, run an $O(N)$ free-field loudness pre-pass to assign unoccluded target weights $p(i)$, then use deterministic Weighted Reservoir Sampling seeded by `(sim_tick, listener_id)` strictly as a *candidate proposer* to select which `<= 24` uncached/distant emitters receive `Space::blocked` raycasts each tick. Once a reservoir winner passes occlusion testing and is admitted to `Mixer`, keep it sticky under `W206` hysteresis rather than stochastically evicting it, slashing occlusion queries by `60×` while converging on the loudest unoccluded emitters within `2–3` ticks (`33–50 ms`) with zero `50 ms` voice stutter.  
**Cost & Evidence:** `guess` — Expected `~0.03 ms` pre-pass + `<= 24` candidate raycasts (`~0.06 ms`) vs `3,000 × 9` rays (`~15 ms`); **1-day falsification test:** benchmark `3,000` emitters in a multi-wall `eng-physics` test world comparing top-32 loudness recall, voice-churn stability, and raycast CPU time against brute-force `Physical::blocked`.  
**ADR-010 & Guardrails:** Uses deterministic `mix(tick ^ listener_id)` PRNG (`ADR-010` Rule 5); zero shared mutable state between listeners; pure Rust (`ADR-011`).

### W204 — Multiband ERB Spectral-Envelope Virtualization Bed (Telecom-Codec Crowd Floor)
**Source Candidate:** `D05-04`  
**Critic Verdict:** `SALVAGE` (Merged fix: replaced impossible "1-pole bandpass" with 2-pole State-Variable Filter (SVF) bandpasses and updated FLOPs/state budget to `96k` FLOPs `≈ 0.04 ms/tick`, `< 2 KB` state.)  
**Provenance:** `[NEW-CROSS-DOMAIN]` (Telecommunications / Perceptual Audio Coding — Opus/CELT band-energy quantization)  
**Confidence:** `Proven / Safe`  
**Target Crates:** `crates/eng-audio` (`mixer.rs`, `weather.rs`, new `bed.rs`)  
**Competing Group:** `CG-D05-A: 3,000-Source Voice Aggregation`  
**Four-Customer Fit:** Siege (distant army hubbub, crackling forest fire), Flight (city/forest floor), Road (distant freeway hum), Sailing (distant surf/harbor bustle).  
**Mechanism:** Borrow CELT's band-energy coding: every emitter that loses voice allocation (ranks `25..3,000`) accumulates its distance- and occlusion-attenuated energy into a compact `4 cardinal directions × 6 ERB frequency bands` (`125 Hz` to `8 kHz`) energy matrix. In `Mixer::mix`, a single persistent 4-channel decorrelated noise/grain bed is shaped by 6 2-pole State-Variable Filter (SVF) bandpasses per direction, rendering 2,976 background emitters with lush directional warmth at the cost of 1 voice slot and zero voice-stealing clicks.  
**Cost & Evidence:** `derived` — `3,000` emitters × `6` band lookups = `18k` ops (`~0.008 ms/tick`); in `Mixer::mix`, `4 dirs × 6` 2-pole SVF bandpasses × `5` ops × `800` frames = `96k` FLOPs (`≈ 0.04 ms/tick`, `< 2 KB` state).  
**ADR-010 & Guardrails:** Deterministic fixed-seed noise generators (like `Endless` in `weather.rs`); per-listener bed state; zero external crates (`ADR-010`, `ADR-011`).

### W205 — ITU-R BS.1770 K-Weighted Bus Loudness Metering & Transparent Sidechain Ducking
**Source Candidate:** `D05-05`  
**Critic Verdict:** `SALVAGE` (Merged fix: corrected RLB high-pass corner to ITU-R BS.1770-4's exact `38 Hz` and specified mono-summed `(L + R) * 0.5` detector input per stem so `40k` FLOPs arithmetic holds.)  
**Provenance:** `[NEW-CROSS-DOMAIN]` (Broadcast & Cinema Sound-Design Mixing / ITU-R BS.1770-4)  
**Confidence:** `Proven / Safe`  
**Target Crates:** `crates/eng-audio` (`mixer.rs`, `bank.rs`, `limiter.rs`)  
**Competing Group:** `None`  
**Four-Customer Fit:** Siege (impacts ducking ambient wind/crowds), Flight (cockpit alerts over engine), Road (collision/siren over highway), Sailing (hull creak/alerts over storm).  
**Mechanism:** Group `Bank` sounds into 5 data-driven stems (`Impulse`, `Continuous`, `Ambient`, `Alert`, `Submerged`) in `.sounds.ron`. On a mono-summed `(L + R) * 0.5` sidechain tap per stem inside `Mixer::mix`, run the exact 2-biquad ITU-R BS.1770-4 K-weighting filter (`+4 dB` high shelf + `38 Hz` RLB high-pass filter) to track `100 ms` momentary LUFS; drive smooth sidechain gain reduction (`-3 to -9 dB`, `15 ms` attack / `250 ms` release) from high-priority stems onto lower-priority stems before the `Limiter`, eliminating ear fatigue and limiter pumping under 3,000-source loads.  
**Cost & Evidence:** `derived` — `5 stems × 2 biquads (mono detector) × 800 frames × 5 ops = 40k FLOPs ≈ 0.015 ms/tick` on M1 Pro; `5 × 128 B = 640 B` state.  
**ADR-010 & Guardrails:** Pure deterministic DSP inside `Mixer::mix` (`ADR-010`, `ADR-011`); text-configurable routing matrix in `.sounds.ron` (Rule 4).

### W206 — Hysteretic Voice-Stealing Guard with Transient Novelty Boost & Minimum-Hold
**Source Candidate:** `D05-06`  
**Critic Verdict:** `SALVAGE` (Merged fix: track `elapsed_ticks: u32` separately from pitch-scaled `Playing::age` at `player.rs:160` so hold and novelty decay times are pitch-invariant.)  
**Provenance:** `[NEW-ARCHITECTURE]`  
**Confidence:** `Proven / Safe`  
**Target Crates:** `crates/eng-audio` (`player.rs`)  
**Competing Group:** `None`  
**Four-Customer Fit:** All four customers whenever active emitters exceed `Bank::voices` (`32–64`).  
**Mechanism:** Add `elapsed_ticks: u32` to `Playing` (incremented by `1` each `Player::step`, decoupled from pitch-scaled `Playing::age` at `player.rs:160`) and upgrade `Player::start`'s raw `weight = heard.level_db + sample.left_db(age) + priority_db` (`player.rs:161, 217-220`) with three pitch-invariant anti-thrash terms: (1) a `+6 dB` onset novelty boost decaying linearly to `0 dB` over `9` ticks (`150 ms`) so new impacts punch through steady drones; (2) a `3.0 dB` hysteresis margin required to steal an active voice; and (3) a `3`-tick (`40 ms`) minimum hold preventing rapid-fire steal-and-re-steal chatter across `GIVE_WAY = 5 ms` crossfades.  
**Cost & Evidence:** `derived` — `3` scalar comparisons/adds per `Bank::voices` (`64` voices × `3` ops = `192` ops `≈ 0.0001 ms/tick`), `16 B` added to `Playing`.  
**ADR-010 & Guardrails:** Fully deterministic pure function of `Playing::elapsed_ticks`; zero new dependencies (`ADR-010`, `ADR-011`).

### W207 — Cinema-Stem Concurrency Quotas & Spatial-Radius Retrigger Deduplication
**Source Candidate:** `D05-07`  
**Critic Verdict:** `SURVIVE` (Note: use `#[serde(default)]` on `Sound` at `bank.rs:41` for backward-compatible `.sounds.ron` files.)  
**Provenance:** `[NEW-CROSS-DOMAIN]` (Theatrical Foley & Film Sound-Design Mixing)  
**Confidence:** `Proven / Safe`  
**Target Crates:** `crates/eng-audio` (`bank.rs`, `player.rs`)  
**Competing Group:** `None`  
**Four-Customer Fit:** Siege (hundreds of simultaneous footsteps/debris), Flight (rain/flak bursts), Road (gravel/tire ticks), Sailing (spray/plank knocks).  
**Mechanism:** Extend `Sound` in `.sounds.ron` (`bank.rs:41`, with `#[serde(default)]`) with `max_concurrent: u8`, `min_retrigger_ms: f32`, and `dedup_radius_m: f32`. Before allocating a voice in `Player::start`, reject or energy-merge any new event within `dedup_radius_m` and `min_retrigger_ms` of a playing sound of the same class, and enforce per-category voice caps so 300 gravel/footstep events can occupy at most `8` slots while reserving slots for vehicles, fires, and impacts.  
**Cost & Evidence:** `derived` — Linear scan over `<= 64` active `Playing` slots (`64` distance-squared checks = `~384` FLOPs `≈ 0.0002 ms/event`); `12 B` per `Sound` config.  
**ADR-010 & Guardrails:** Deterministic tie-breaking by `event.id`; text-driven in `.sounds.ron` (Rule 4); pure Rust (`ADR-010`, `ADR-011`).

### W208 — Virtual-Voice Cursor Tracking & Phase-Accurate Re-Materialization (Beyond `E483`)
**Source Candidate:** `D05-08`  
**Critic Verdict:** `SALVAGE` (Merged fix: replace `Sample::left_db(age)` lookup at `mixer.rs:35-38` with constant `Sample::loop_peak_db` for looping voices so they aren't dropped at `-200 dB` after cycle 1, and pass modulo-wrapped `at_samples: f64` in `Order::StartAt`.)  
**Provenance:** `[PRIOR-EVOLVED]` (Advances `E483` clustering with stateful virtual-voice promotion)  
**Confidence:** `Proven / Safe`  
**Target Crates:** `crates/eng-audio` (`player.rs`, `mixer.rs`)  
**Competing Group:** `None`  
**Four-Customer Fit:** Siege (burning buildings, marching drums), Flight (distant turbines entering range), Road (passing traffic engines), Sailing (creaking hulls, coastal breakers).  
**Mechanism:** Unlike `E483` static clustering or `eng-audio`'s current one-shot drop (`player.rs:213-226`), maintain a compact `Vec<VirtualEmitter>` (`48 B` each: `id, pos, vel, loop_phase, level_db, category`) for all continuous emitters beyond active `Mixer` slots. Advance `loop_phase = (loop_phase + speed * DT) % loop_len` every tick at negligible cost. For looping sounds, evaluate `Playing::weight` using precomputed `Sample::loop_peak_db` (instead of `Sample::left_db(age)` at `mixer.rs:35-38`, which drops to `-200 dB` once `age >= ahead.len()`); when a virtual emitter enters the top `32–64` audible ranks, promote it into a `Mixer` voice via `Order::StartAt { at_samples }` with a `10 ms` fade-in so loops resume seamlessly at exact elapsed phase.  
**Cost & Evidence:** `derived` — `3,000 × 48 B = 144 KB` RAM; `3,000` phase increments (`3k` FLOPs `≈ 0.002 ms/tick`); promotion costs `0.00 ms` when virtual count is 0.  
**ADR-010 & Guardrails:** Deterministic `f64` phase advancement from `DT = 1/60`; per-listener promotion table; saveable from sim `TrackedEmitter` state (`ADR-010`).

### W209 — Continuous Moving-Emitter Lifecycle (`EmitterId`, Loop Crossfade, `Order::Track`)
**Source Candidate:** `D05-10`  
**Critic Verdict:** `SALVAGE` (Merged fix: convert `speed` to `goal_speed = speed * sample.rate * self.dt` and linearly ramp `strand.speed` per sample inside `Strand::add` to avoid pitch zipper; validate loop length `>= 1,152` samples in `Bank::validate`.)  
**Provenance:** `[NEW-ARCHITECTURE]`  
**Confidence:** `Proven / Safe`  
**Target Crates:** `crates/eng-audio` (`lib.rs`, `mixer.rs`, `player.rs`, `bank.rs`)  
**Competing Group:** `None`  
**Four-Customer Fit:** All four customers — directly resolves `crates/eng-audio/README.md` Limit #3 ("A sound stays where it began").  
**Mechanism:** Extend `eng-audio`'s one-shot `Event` API with `EmitterId(u64)` and `TrackedEmitter { id, sound, pos, vel, gain, pitch, looping }` plus `Order::Track { voice, reach, speed, delay_samples }` in `mixer.rs`. Inside `Order::Track`, convert `speed` to `goal_speed = speed * sample.rate * self.dt` and linearly ramp `strand.speed` per sample inside `Strand::add` across the tick (eliminating pitch zipper noise on `mixer.rs:146, 203`). Add equal-power `12 ms` (`576`-sample) wrap-around crossfading inside `Strand::value()` when `looping == true`, and enforce `values.len() >= 1_152` (`2 × 576` samples) for looping assets in `Bank::validate`, enabling moving engines, tires, burning carts, rigging, and voices to glide smoothly across ticks with zero loop-seam clicks.  
**Cost & Evidence:** `derived` — `1` branch + `2` multiplies per sample during the `576`-sample loop wrap + `1` add per sample for `strand.speed` ramp (`< 0.002 ms/tick` across 64 voices); adds `32 B` to `Strand`.  
**ADR-010 & Guardrails:** Stable `EmitterId(u64)` owned by `eng-sim` (`ADR-010` Rule 4); backward-compatible with existing one-shot `Event` API; pure Rust (`ADR-011`).

### W210 — ISO 226 Equal-Loudness Weighting for Voice Priority
**Source Candidate:** `D05-11`  
**Critic Verdict:** `SALVAGE` (Merged fix: removed unimplemented "Low-SPL Bass Tilt" from title since the mechanism cleanly modifies `Playing::weight` only.)  
**Provenance:** `[NEW-CROSS-DOMAIN]` (Psychoacoustics — ISO 226:2023 equal-loudness-level contours)  
**Confidence:** `Proven / Safe`  
**Target Crates:** `crates/eng-audio` (`bank.rs`, `player.rs`)  
**Competing Group:** `None`  
**Four-Customer Fit:** Siege (distant rumble vs close footsteps), Flight (sub-bass jet roar vs cabin clicks), Road (engine idle vs tire screech), Sailing (low surf vs rigging snap).  
**Mechanism:** Precompute each `Sample`'s dominant spectral centroid / A-weighted loudness offset $\Delta L_A$ once at bank load (`Sample::new`), and add a piecewise-linear ISO 226 phon correction to `Playing::weight` in `Player`. Quiet sub-100 Hz sounds that fall below human hearing threshold at `-45 dB` SPL are deprioritized below audible `2–4 kHz` cues of equal physical dB, preventing inaudible bass drones from stealing voices from crisp directional cues.  
**Cost & Evidence:** `derived` — Bank-load DFT/filterbank pass runs once (`~0.1 ms` per sample); runtime cost is `1` table lookup + `1` add per voice (`< 0.0005 ms/tick`).  
**ADR-010 & Guardrails:** Deterministic at load time; zero runtime allocation; pure Rust (`ADR-010`, `ADR-011`).

---

## 5. Block 2 — Spatialization, Binaural/HRTF Elevation & Extended Sources (`W211–W220`)

### W211 — Order-3 Spherical-Harmonic Compressed HRTF (SH-HRTF) with Woodworth ITD
**Source Candidate:** `D05-13`  
**Critic Verdict:** `SALVAGE` (Merged fix: apply per-voice Woodworth ITD *before* SH encoding into dual 16-channel L/R SH buses, ramp SH weights per sample to avoid rotation zipper, and decode via shared FFT overlap-add at `~0.32 ms/tick`.)  
**Provenance:** `[NEW-LITERATURE]` (Ben-Hur, Brinkmann, Rafaely, IEEE/ACM TASLP 2019 — SH-domain HRTF with time-aligned ITD)  
**Confidence:** `Proven / Safe`  
**Target Crates:** `crates/eng-audio` (`mixer.rs`, new `hrtf.rs`), `tools/cooker`  
**Competing Group:** `CG-D05-B: Binaural/HRTF Spatialization`  
**Four-Customer Fit:** Flight (overhead/below aircraft), Siege (archers/walls above), Road (overpasses/helicopters), Sailing (aloft rigging & deck-above/below).  
**Mechanism:** Time-align a permissively licensed HRIR dataset (SADIE II / MIT KEMAR, MIT/CC-BY) offline by removing minimum-phase ITD, then compress the directional HRIRs into Order-3 real spherical harmonics (`16` SH basis channels × `64`-tap minimum-phase FIR per ear = `8 KB` table). At runtime, apply exact analytical Woodworth-Schlosberg ITD $\tau(\theta) = \frac{a}{c}(\theta + \sin\theta)$ per voice *before* SH encoding so each voice feeds **dual** 16-channel SH buses (left-delayed and right-delayed) with per-sample linearly ramped SH weights (preventing rotation zipper noise). Decode the `2 × 16` 64-tap minimum-phase FIRs once on the master bus via shared FFT overlap-add—solving `eng-audio` Limit #6 (ahead/behind/above) with smooth click-free rotation.  
**Cost & Evidence:** `derived` — Dual-bus SH encode (`64 voices × 2 × 16 SH × 800 frames`, with ramped weights) `~0.24 ms` + shared `2 × 16` 64-tap FFT overlap-add decode `~0.08 ms` = `~0.32 ms/tick` total on M1 Pro; `8 KB` HRIR table.  
**ADR-010 & Guardrails:** Pure Rust DSP + CC-BY/MIT HRIR table credited in `assets/CREDITS.md` (Rule 8); zero MPL-2.0 (`ADR-011`); deterministic across platforms (`ADR-010`).

### W212 — Parametric Structural Pinna-Torso Binaural Model (Zero-Table Pure Math)
**Source Candidate:** `D05-14`  
**Critic Verdict:** `SALVAGE` (Merged fix: implement elevation-swept `N1`/`N2` pinna notches and concha shelf using State-Variable Filter (SVF) topology with per-sample parameter smoothing, and explicitly budget the `67`-sample mono shoulder delay ring.)  
**Provenance:** `[NEW-LITERATURE]` (Spagnol et al., Applied Acoustics 2019 — Structural Pinna/Head/Torso HRTF)  
**Confidence:** `Proven / Safe`  
**Target Crates:** `crates/eng-audio` (`mixer.rs`, new `binaural.rs`)  
**Competing Group:** `CG-D05-B: Binaural/HRTF Spatialization`  
**Four-Customer Fit:** All four customers — especially fast CI/Lavapipe and low-RAM builds needing full 3D elevation & front/back cues with zero HRIR assets.  
**Mechanism:** Synthesize per-voice binaural cues directly from listener-local `(azimuth, elevation)`: (1) rigid-sphere head-shadow 1-pole shelf IIR for ILD; (2) Woodworth ITD fractional delay (`±0.65 ms`); (3) two elevation-mapped pinna notches (`N1: 6.5→10.5 kHz`, `N2: 9.0→13.5 kHz`, depth `-12 dB`) plus front/back concha boost (`3.5 kHz` front, `1.2 kHz` rear) implemented as State-Variable Filters (SVFs) with per-sample parameter smoothing for unconditional stability and zero sweep zipper noise; and (4) a `0.7–1.4 ms` (`67`-sample mono delay ring) shoulder/torso comb reflection for overhead vs below-horizon distinction.  
**Cost & Evidence:** `derived` — Per voice: `3` SVFs + `1` 1-pole + `1` allpass delay = `~22` ops/sample × `800` frames × `32` voices = `563k` FLOPs (`≈ 0.14 ms/tick` on M1 Pro); `32 × 67 × 8 B ≈ 17.2 KB` shoulder-delay rings (`0 KB` HRIR asset memory).  
**ADR-010 & Guardrails:** 100% pure Rust math in `eng-audio`, zero external assets or licenses (`ADR-011`), deterministic (`ADR-010`).

### W213 — Hybrid Partitioned-FFT HRIR (Top-16 Hero Voices) + Parametric Fallback (Voices 17–64)
**Source Candidate:** `D05-15`  
**Critic Verdict:** `SALVAGE` (Merged fix: corrected FFT geometry to `N = 128` radix-2 FFT with `64`-sample hop and `2` partitions for `128`-tap HRIR (`+1.33 ms` latency, `32`-sample tick-boundary residual), and budgeted `2×` peak FFT cost (`~0.24 ms/tick`) during `16 ms` cell crossfades.)  
**Provenance:** `[NEW-LITERATURE]` (Wefers 2015 / Savioja 2020 partitioned fast convolution for real-time binaural audio)  
**Confidence:** `Proven / Safe`  
**Target Crates:** `crates/eng-audio` (`mixer.rs`, `player.rs`, new `fft_hrtf.rs`)  
**Competing Group:** `CG-D05-B: Binaural/HRTF Spatialization`  
**Four-Customer Fit:** All four customers — gives audiophile-grade HRIR localization to the 16 most salient voices while scaling cleanly to 64 active voices.  
**Mechanism:** Run 2-partition uniform-block overlap-add radix-2 FFT (`N = 128`, `64`-sample hop, `2` partitions = `128`-tap KEMAR HRIR, `+1.33 ms` latency, carrying a `32`-sample residual cleanly across `800`-frame tick boundaries) in pure Rust strictly on the top `16` foreground voices, with `16 ms` crossfade on HRIR cell switches; route voices `17–64` through a lightweight ITD+ILD+pinna-shelf filter (`W212` subset). Because human auditory attention tracks `<= 4–6` simultaneous spatial streams, full HRIR on the top 16 is perceptually indistinguishable from 64× full HRIR at `~25%` of the CPU cost.  
**Cost & Evidence:** `derived` — `16 voices × 12.5 hops/tick × (128-pt FFT ≈ 900 ops + 2×64 complex MACs) ≈ 230k` FLOPs steady-state (`~0.08 ms/tick`, peaking at `2× ≈ 0.16 ms/tick` during `16 ms` HRIR cell crossfades) + `48` lightweight voices (`~0.08 ms/tick`) = `~0.16 ms/tick` steady (`~0.24 ms/tick` peak).  
**ADR-010 & Guardrails:** Pure Rust radix-2 FFT (`no_std`-compatible, zero MPL-2.0, `ADR-011`); deterministic fixed block size and residual carry (`ADR-010`).

### W214 — 2nd-Order Ambisonics (9-Ch SOA) Virtual-Speaker Binaural Decoder (Beyond `E490`)
**Source Candidate:** `D05-16`  
**Critic Verdict:** `SURVIVE`  
**Provenance:** `[PRIOR-EVOLVED]` (Advances `E490` FOA diffuse bed to full 3D foreground+background SOA binauralization)  
**Confidence:** `Proven / Safe`  
**Target Crates:** `crates/eng-audio` (`mixer.rs`, new `ambisonics.rs`)  
**Competing Group:** `CG-D05-B: Binaural/HRTF Spatialization`  
**Four-Customer Fit:** Siege (360° battles), Flight (full-sphere aerial combat), Road (urban surround), Sailing (pitching/rolling 3D ship deck).  
**Mechanism:** Encode all `32–64` active voices into a single 9-channel ACN/SN3D 2nd-order Ambisonic mix bus (just 9 scalar multiplies per sample per voice, zero per-voice FIRs), rotate the entire 9-channel soundfield in `O(1)` if needed, and decode once on the master bus through `12` icosahedral virtual-speaker HRIR filters (pre-summed into 9 stereo FIR kernels of `128` taps). Total binaural convolution cost is fixed at `9` convolutions whether `1` or `64` voices are playing.  
**Cost & Evidence:** `derived` — Encoding: `64 voices × 9 channels × 800 frames = 460k` FMAs (`~0.07 ms`); master decode: `9 × 2 ears × 128-pt` FFT overlap-add (`~0.05 ms`); total `~0.12 ms/tick`, `18 KB` kernel table.  
**ADR-010 & Guardrails:** Deterministic fixed-order channel sum; pure Rust (`ADR-011`); scales identically for multi-listener (`ADR-010`).

### W215 — Duda-Martens Rigid-Sphere Near-Field ILD & Acoustic Parallax Model
**Source Candidate:** `D05-17`  
**Critic Verdict:** `SURVIVE` (Note: clamp `r_ear >= 0.05 m` against inverse-distance singularities.)  
**Provenance:** `[NEW-CROSS-DOMAIN]` (Psychoacoustics — Duda & Martens 1998 rigid-sphere near-field scattering)  
**Confidence:** `Proven / Safe`  
**Target Crates:** `crates/eng-audio` (`player.rs`, `mixer.rs`)  
**Competing Group:** `None`  
**Four-Customer Fit:** Flight (cockpit switches/canopy), Road (dashboard/door latches), Sailing (helm/rigging beside ear), Siege (close impacts/footsteps).  
**Mechanism:** Standard far-field HRTFs and `SIDE = 0.8` (`player.rs:11`) collapse sources within `r < 1.5 m` inside the listener's head. Add a distance-dependent near-field correction factor for `r ∈ [0.15, 1.5] m`: compute separate ear distances $r_L, r_R = \max(0.05, \|p_s - p_{\text{ear}_{L,R}}\|)$ (`±0.0875 m` head radius, clamped `>= 0.05 m` against singularities) for exact inverse-distance ILD boost (up to `+12 dB` on the ipsilateral ear) plus a low-frequency proximity shelf (`+3 dB` below `300 Hz`), anchoring intimate sounds outside the skull.  
**Cost & Evidence:** `derived` — `2` vector lengths + `1` distance clamp per voice with `r < 1.5 m` (`< 20` FLOPs/voice `≈ 0.0001 ms/tick`; `0.00 ms` for distant voices).  
**ADR-010 & Guardrails:** Pure geometric math on `Listener` pose (`ADR-010`, `ADR-011`).

### W216 — Volumetric & Polyline Extended-Source Angular Spread (Surf, Fires, Rivers, Highways)
**Source Candidate:** `D05-18`  
**Critic Verdict:** `SALVAGE` (Merged fix: route spread voices (`α > 10°`) through a 1st-order allpass L/R decorrelator (`±90°` midrange phase shift) so mono sources don't collapse to center; explicitly define `Extent::Box { half_extents: DVec3, rotation: DQuat }`.)  
**Provenance:** `[NEW-ARCHITECTURE]`  
**Confidence:** `Proven / Safe`  
**Target Crates:** `crates/eng-audio` (`lib.rs`, `player.rs`, `mixer.rs`)  
**Competing Group:** `None`  
**Four-Customer Fit:** Sailing (long breaking surf lines), Siege (burning forest fronts, wide crowds), Road (multi-lane highways), Flight (wide river/cloud belts).  
**Mechanism:** Allow emitters to carry an optional geometric extent `Extent::{Point, Sphere(f64), Segment(DVec3, DVec3), Box { half_extents: DVec3, rotation: DQuat }}`. Evaluate closest point $p^*$ to the listener and subtended angular half-width $\alpha = \operatorname{atan2}(R_{\text{eff}}, d)$: smoothly blend the voice from sharp point localization ($\alpha < 5^\circ$) to dual-decorrelated L/R spread ($\alpha > 10^\circ \to 90^\circ$) by routing spread voices through a cheap 1st-order allpass L/R decorrelator (`±90°` phase shift across midrange) in `Mixer`, preventing phantom-center collapse and jarring L↔R pan flips when walking across a fire line or shoreline.  
**Cost & Evidence:** `derived` — Closest-point-on-segment/OBB is `~25` FLOPs/voice × `64` voices = `1.6k` FLOPs (`< 0.001 ms/tick`); 1st-order allpass decorrelator is `4` FLOPs/sample on spread voices (`~0.005 ms/tick` for 16 spread voices); `24 B` per `Playing` voice.  
**ADR-010 & Guardrails:** Pure geometry in `f64` world space; deterministic per listener (`ADR-010`, `ADR-011`).

### W217 — Explicit Monitoring-Profile Adaptation (Headphones vs Stereo Speakers vs Mono)
**Source Candidate:** `D05-19`  
**Critic Verdict:** `SALVAGE` (Merged fix: renamed from "Automatic" to "Explicit" since `cpal` cannot reliably auto-detect headphones cross-platform; collapse `Mono` before ITD/HRTF to prevent comb-filtering.)  
**Provenance:** `[NEW-CROSS-DOMAIN]` (Spatial Audio Mastering & Crosstalk Acoustics)  
**Confidence:** `Proven / Safe`  
**Target Crates:** `crates/eng-audio` (`lib.rs`, `player.rs`, `mixer.rs`)  
**Competing Group:** `None`  
**Four-Customer Fit:** All four customers — ensures binaural HRTF mixes don't comb-filter on MacBook/desktop speakers while shining on headphones.  
**Mechanism:** Expose explicit `MonitoringMode::{Headphones, StereoSpeakers, Mono}` on `Player` (configurable in text settings). In `Headphones`, enable full ITD + HRTF/pinna cues; in `StereoSpeakers`, bypass raw ITD delays (which cause severe acoustic crosstalk comb-filtering between physical speakers) and switch to equal-power pan (`SIDE = 0.85`) + subtle elevation brightness tilt + optional `15°` crossfeed; in `Mono`, collapse voices to mono *before* ITD/HRTF with `-3 dB` phase-safe scaling so ITD delays never comb-filter the mono sum.  
**Cost & Evidence:** `derived` — `1` enum branch per tick; `StereoSpeakers` and `Mono` modes actually *reduce* per-voice DSP cost by `~0.08 ms/tick` by skipping ITD/HRTF.  
**ADR-010 & Guardrails:** Purely output-presentation config on `Player`, zero effect on simulation determinism (`ADR-010`, `ADR-011`).

### W218 — Offline Magnitude Least-Squares (MagLS) High-Frequency HRIR Phase Relaxation
**Source Candidate:** `D05-20`  
**Critic Verdict:** `SURVIVE`  
**Provenance:** `[NEW-LITERATURE]` (Schörkhuber, Zaunschirm & Höldrich, DAGA 2018 — MagLS Binaural Decoding)  
**Confidence:** `Proven / Safe`  
**Target Crates:** `tools/cooker`, `crates/eng-audio` (`hrtf.rs` / `ambisonics.rs`)  
**Competing Group:** `None`  
**Four-Customer Fit:** All four customers using `W211` or `W214` spherical-harmonic binauralization.  
**Mechanism:** Standard low-order Ambisonic/SH binaural decoding suffers severe high-frequency rolloff (`-6 to -10 dB` above `2.5 kHz`) because phase errors cancel magnitudes. Pre-cook the `eng-audio` SH-HRTF / SOA decoding matrices offline using MagLS: match complex phase+magnitude below `1.5 kHz` (where human ITD phase sensitivity lives) and optimize magnitude-only above `1.5 kHz`, restoring crystal-clear highs and crisp elevation cues at **zero** extra runtime CPU cost.  
**Cost & Evidence:** `measured` — Schörkhuber et al. (DAGA 2018) report `< 1.5 dB` spectral error across `2–16 kHz` (vs `8+ dB` for standard Ambisonic decode); runtime cost is `0.00 ms` (identical matrix dimensions).  
**ADR-010 & Guardrails:** Offline cooker step producing validated `.ron`/binary coefficient tables; zero runtime deps (`ADR-010`, `ADR-011`).

### W219 — Analytical Directivity-Balloon Radiation Patterns & Off-Axis High-Frequency Rolloff
**Source Candidate:** `D05-21`  
**Critic Verdict:** `SURVIVE`  
**Provenance:** `[NEW-CROSS-DOMAIN]` (Electroacoustics & Jet/Engine Radiation Directivity)  
**Confidence:** `Proven / Safe`  
**Target Crates:** `crates/eng-audio` (`lib.rs`, `bank.rs`, `player.rs`)  
**Competing Group:** `None`  
**Four-Customer Fit:** Flight (rear-lobe jet exhaust `135°` peak), Road (tailpipe & horn directivity), Siege (shouting voices, directional blasts), Sailing (bow wave vs stern wake).  
**Mechanism:** Add an optional `orientation: Option<DVec3>` on emitters and `directivity: { front_db, rear_db, exponent, rear_cutoff_hz }` in `.sounds.ron`. Evaluate $\cos\theta = \hat{d}_{\text{emit}} \cdot \hat{u}_{\text{to\_listener}}$ to compute analytical cardioid/supercardioid or rear-lobe gain $G(\theta)$ and off-axis LPF cutoff, folding directly into `Heard::level_db` and `Heard::cutoff_hz` (`player.rs:266-270`).  
**Cost & Evidence:** `derived` — `1` dot product + `1` `powf` per oriented voice (`64` voices × `~15` FLOPs `≈ 0.0004 ms/tick`); `0.00 ms` for omnidirectional emitters.  
**ADR-010 & Guardrails:** Pure stateless math in `Player::step`; text-configured in `.sounds.ron` (`ADR-010`, `ADR-011`).

### W220 — Per-Voice Thiran Allpass Sub-Sample Fractional ITD Delay with Slew Limiter
**Source Candidate:** `D05-22`  
**Critic Verdict:** `SALVAGE` (Merged fix: keep Thiran fractional delay `frac ∈ [0.5, 1.5]` by borrowing 1 sample from the integer tap and apply a `4`-sample crossfade when the integer delay index steps to prevent ringing/clicks.)  
**Provenance:** `[NEW-ARCHITECTURE]`  
**Confidence:** `Proven / Safe`  
**Target Crates:** `crates/eng-audio` (`mixer.rs`)  
**Competing Group:** `None`  
**Four-Customer Fit:** All four customers needing crisp headphone localization without zipper noise during rapid camera/head rotation.  
**Mechanism:** Give each active `Strand` a tiny `64`-sample (`1.33 ms`, `512 B`) circular buffer and a 1st-order Thiran allpass fractional delay interpolator (`a = (1 - frac)/(1 + frac)`) driving the lagging ear by `0..32` samples (`0..0.67 ms`). Keep `frac ∈ [0.5, 1.5]` (borrowing 1 sample from the integer delay) and apply a `4`-sample crossfade when the integer delay index steps (preventing Thiran transient clicks at `frac = 0`), while clamping delay slew to `±0.015` samples/sample so even `360°/s` snap turns preserve flat allpass frequency response with zero metallic pitch glitches.  
**Cost & Evidence:** `derived` — `64` voices × `512 B` = `32 KB` RAM; `6` FLOPs/sample × `800` frames × `64` voices = `307k` FLOPs (`≈ 0.06 ms/tick` on M1 Pro).  
**ADR-010 & Guardrails:** Pure deterministic ring-buffer math in `Mixer::mix`, zero allocations (`ADR-010`, `ADR-011`).

---

## 6. Block 3 — Doppler, Speed-of-Sound Delay & Atmospheric Acoustics (`W221–W224`)

### W221 — Physical Speed-of-Sound Propagation Delay Queue (`343 m/s` Air / `1480 m/s` Water)
**Source Candidate:** `D05-24`  
**Critic Verdict:** `SURVIVE`  
**Provenance:** `[NEW-ARCHITECTURE]`  
**Confidence:** `Proven / Safe`  
**Target Crates:** `crates/eng-audio` (`player.rs`, `mixer.rs`)  
**Competing Group:** `None`  
**Four-Customer Fit:** Siege (distant artillery/collapse thunder), Flight (far explosions/sonic booms), Road (distant horn/crash), Sailing (distant broadside/lightning).  
**Mechanism:** Solves `eng-audio` Limit #7 ("Sound arrives at once"): compute propagation time $\Delta t = d / c(\text{medium}, T)$ where $c_{\text{air}} = 331.3 + 0.606 T_C$ and $c_{\text{water}} = 1480\text{ m/s}$. Events with $\Delta t < DT$ play immediately with sub-tick sample offset (`W224`); events with $\Delta t \ge DT$ push into a per-listener deterministic `BinaryHeap<DelayedEvent>` keyed by `(arrival_tick, sub_sample_offset, event_id)`, firing only when `sim_tick >= arrival_tick` (and re-evaluating listener position/occlusion at arrival).  
**Cost & Evidence:** `derived` — `BinaryHeap` of `<= 1,024` pending events (`64 B` each = `64 KB`); `O(log N)` push/pop for ~20 delayed events/tick = `~200` ops (`< 0.001 ms/tick`; `0.00 ms` when all events are `< 5.7 m` away).  
**ADR-010 & Guardrails:** Deterministic total order `(arrival_tick, sub_sample, event_id)`; serializable in save state (`W248`); per-listener (`ADR-010`, `ADR-011`).

### W222 — Dual-Velocity Kinematic Doppler Pitch Shift with Smooth Sub-Sonic Clamp
**Source Candidate:** `D05-25`  
**Critic Verdict:** `SALVAGE` (Merged critical math fix: corrected inverted source-velocity sign to $r = (c + v_L)/(c + v_S)$ for listener→source $\hat{u}$, guarded Mach-1 singularity with $v_S \ge -0.85 c$ and $v_L > -0.85 c$, and coupled to per-sample speed ramping in `W209`.)  
**Provenance:** `[NEW-ARCHITECTURE]`  
**Confidence:** `Proven / Safe`  
**Target Crates:** `crates/eng-audio` (`lib.rs`, `player.rs`, `mixer.rs`)  
**Competing Group:** `None`  
**Four-Customer Fit:** Flight (flybys, diving airframes), Road (passing cars, sirens, highway traffic), Siege (whistling projectiles), Sailing (fast gusts/passing hulls).  
**Mechanism:** Extend `Listener` and `Event`/`TrackedEmitter` with `velocity: DVec3` (default `DVec3::ZERO`). With unit vector $\hat{u} = (\mathbf{p}_S - \mathbf{p}_L)/\|\mathbf{p}_S - \mathbf{p}_L\|$ (listener→source), compute line-of-sight projections $v_L = \mathbf{v}_L \cdot \hat{u}$ and $v_S = \mathbf{v}_S \cdot \hat{u}$ (so an approaching source has $v_S < 0$ and raises pitch, while a receding source has $v_S > 0$ and lowers pitch). Evaluate the exact physical Doppler ratio $r = (c + v_L) / (c + v_S)$ with $v_S$ clamped to $v_S \ge -0.85 c$ (and $v_L > -0.85 c$) to prevent Mach-1 singularity blowup, soft-clamped via `tanh` to `[0.5, 2.0]` with `20 ms` 1-pole smoothing feeding `Order::Track` per-sample speed ramping (`W209`).  
**Cost & Evidence:** `derived` — `2` dot products + `1` divide + `1` smooth per moving voice (`64` voices × `18` FLOPs `≈ 0.0004 ms/tick`); `0.00 ms` for stationary sources.  
**ADR-010 & Guardrails:** Uses `f64` world velocities so floating-origin shifts (`1000 m` rebase) cause zero Doppler spikes (`ADR-010`, `ADR-011`).

### W223 — ISO 9613-1 Atmospheric Air-Absorption Cascade (Temperature & Humidity Coupled)
**Source Candidate:** `D05-27`  
**Critic Verdict:** `SALVAGE` (Merged fix: pass `temperature_c`, `humidity`, `pressure_kpa` as defaulted fields on `eng-audio::Weather` instead of adding an `eng-env` crate dependency; updated shelf biquad FLOPs to `5` ops/sample `≈ 0.05 ms/tick`.)  
**Provenance:** `[NEW-CROSS-DOMAIN]` (Atmospheric Acoustics — ISO 9613-1:1993 molecular relaxation)  
**Confidence:** `Proven / Safe`  
**Target Crates:** `crates/eng-audio` (`lib.rs`, `player.rs`, `mixer.rs`, `weather.rs`)  
**Competing Group:** `None`  
**Four-Customer Fit:** Flight (high-altitude cold dry air vs sea-level fog), Siege (desert vs rainforest acoustics), Road (humid night vs crisp winter), Sailing (marine humidity).  
**Mechanism:** Add defaulted plain fields `temperature_c: f64` (`20.0`), `humidity: f64` (`0.5`), and `pressure_kpa: f64` (`101.325`) to `eng-audio::Weather` (`lib.rs:70`, populated by the caller from `eng-env::Weather` with zero `eng-env` dependency in `eng-audio`). Replace `HAZE = 40.0 m` (`player.rs:13, 265`) with exact ISO 9613-1 oxygen/nitrogen relaxation attenuation $\alpha(f, T, RH, P)$ evaluated at 3 anchor frequencies (`500 Hz`, `2 kHz`, `8 kHz`) once per tick. Map the resulting distance attenuation $\alpha \cdot d$ onto a 2-section per-voice filter (1-pole LPF + 1 biquad high-shelf), giving physically distinct crispness in humid marine air vs dull high-frequency rolloff in dry/freezing air.  
**Cost & Evidence:** `derived` — `3` ISO relaxation formulas once per tick (`~90` FLOPs `≈ 0.0001 ms/tick`); per-voice biquad high-shelf adds `5` ops/sample × `800` × `64` = `256k` FLOPs (`≈ 0.05 ms/tick`).  
**ADR-010 & Guardrails:** Pure function of `eng-audio::Weather` plain inputs (seed + sim-time, `ADR-010`); pure Rust `f64`, zero `eng-env` coupling (`ADR-001`, `ADR-011`).

### W224 — Sub-Tick Impulse Alignment (`offset_frames: 0..799`) in `Order::Start`
**Source Candidate:** `D05-34`  
**Critic Verdict:** `SURVIVE`  
**Provenance:** `[NEW-ARCHITECTURE]`  
**Confidence:** `Proven / Safe`  
**Target Crates:** `crates/eng-audio` (`mixer.rs`, `player.rs`, `foley.rs`)  
**Competing Group:** `None`  
**Four-Customer Fit:** All four customers — eliminates `60 Hz` (`16.67 ms`) rhythmic quantization on rapid impacts, gravel cascades, automatic fire, and early reflections.  
**Mechanism:** Add `delay_frames: u16` (`0..799`) to `Order::Start` (`mixer.rs:50-56`), populated from either fractional speed-of-sound arrival time (`(dist/c % DT) * RATE`) or `Foley` physics contact sub-step fraction. Inside `Strand::add`, decrement `delay_frames` before emitting the first sample of the block, achieving `20.8 µs` (`1`-sample) temporal precision without raising the `60 Hz` sim rate.  
**Cost & Evidence:** `derived` — `1` integer check per tick on newly started voices (`< 0.0001 ms/tick`, `2 B` in `Strand`).  
**ADR-010 & Guardrails:** Deterministic integer frame count derived from `f64` arrival time (`ADR-010`, `ADR-011`).

---

## 7. Block 4 — Occlusion, Diffraction, Early Reflections & Dynamic Interior↔Exterior Transitions (`W225–W237`)

### W225 — Stochastic Sparse Image-Source Ray Cache with Temporal Coherence (`<= 24` Rays/Tick)
**Source Candidate:** `D05-36`  
**Critic Verdict:** `SALVAGE` (Merged fix: amortized image-source visibility validation to `<= 8` rays/tick—1 plane per top-8 source round-robin—fixing hidden `8×8 = 64` ray spike, and added `25 ms` crossfade on tap delay changes.)  
**Provenance:** `[NEW-LITERATURE]` (Schissler & Manocha, SIGGRAPH 2016/2017 — Interactive Sound Propagation with Temporal Coherence)  
**Confidence:** `Proven / Safe`  
**Target Crates:** `crates/eng-audio` (`space.rs`, `mixer.rs`, new `reflections.rs`)  
**Competing Group:** `CG-D05-C: Outdoor & Dynamic Early Reflections`  
**Four-Customer Fit:** Siege (courtyard/canyon echoes), Road (tunnels, overpasses, alleys), Sailing (cliffside coves, below-deck cabins), Flight (low canyon flybys).  
**Mechanism:** Cast `16` deterministic Halton-sequence rays per tick from each listener via `PhysicsApi::cast_ray` (`max_dist = 85 m` matching the `500 ms` round-trip buffer $0.5\times 343/2 = 85.75\text{ m}$; or `1.5 s` / `576 KB` buffer if `250 m` canyon reflections are enabled) to cache up to `8` dominant specular reflector planes `(normal, dist, material_abs, age)` in a temporally smoothed ring buffer. Amortize image-source visibility validation across the top-`8` loudest sources to `<= 8` rays/tick (`1` plane per source round-robin, capping total raycasts at `16 + 8 <= 24` rays/tick), feeding `6` stereo early-reflection delay taps (`5–500 ms`) in `Mixer` with `25 ms` crossfade on tap delay replacements—solving `eng-audio` Limit #5 ("A cave sounds like a field") dynamically even as walls are destroyed.  
**Cost & Evidence:** `derived` — `<= 24` physics raycasts/tick (`~0.06 ms` in `oxijolt`) + `6` delay taps × `800` frames × `4` ops (`~0.008 ms` in `Mixer`); `1` shared `24,000`-sample stereo reflection buffer = `192 KB`.  
**ADR-010 & Guardrails:** Deterministic Halton sequence and round-robin validation indexed by `(sim_tick, listener_id)`; zero GPU/Bevy dependency (`ADR-001`, `ADR-010`, `ADR-011`).

### W226 — Heightfield Horizon-Profile Slapback Echo Estimator (Zero-Raycast Terrain Echoes)
**Source Candidate:** `D05-37`  
**Critic Verdict:** `SALVAGE` (Merged fix: explicitly budgeted mono `f32` `3.5 s` slapback ring (`672 KB`) and routed terrain lookup through a `Space::terrain_height` trait hook to decouple `eng-audio` from `eng-physics::HeightGround` internals.)  
**Provenance:** `[NEW-ARCHITECTURE]`  
**Confidence:** `Proven / Safe`  
**Target Crates:** `crates/eng-audio` (`space.rs`, `mixer.rs`), `crates/eng-physics` (`ground.rs`)  
**Competing Group:** `CG-D05-C: Outdoor & Dynamic Early Reflections`  
**Four-Customer Fit:** Siege (mountain valleys, cliff fortresses), Flight (alpine canyons), Road (mountain switchbacks), Sailing (coastal cliffs & fjords).  
**Mechanism:** Bypass physics raycasting entirely for macro outdoor echoes: sample `8` radial azimuth lines (`12` logarithmic steps from `25 m` to `600 m` = `96` lookups into a **max-height terrain mip pyramid** where each step reads the conservative max height over its `[r_i, r_{i+1}]` interval so a `100 m` cliff at `500 m` is never stepped over) via a default-implemented `Space::terrain_height(&self, x: f64, z: f64) -> Option<f64>` trait hook (keeping `eng-audio` decoupled from `eng-physics::HeightGround` internals). Whenever a step exhibits cliff-like vertical rise (`slope > 45°`, height `> 12 m` above listener), register a directional slapback tap (`delay = 2d / c`, `0.15–3.5 s`) with rock/terrain absorption LPF reading from a mono `f32` `3.5 s` slapback ring buffer on `Mixer`'s early-reflection bus.  
**Cost & Evidence:** `derived` — `96` heightfield bilinear lookups/tick (`~1.5k` FLOPs `≈ 0.002 ms/tick`) + `4` long slapback taps (`~0.005 ms/tick`); mono `3.5 s` `f32` ring = `168,000 × 4 B = 672 KB` per listener; `0` `oxijolt` raycasts; `0.00 ms` over flat ocean.  
**ADR-010 & Guardrails:** Pure deterministic `Space::terrain_height` reads per listener (`ADR-010`, `ADR-011`); no Bevy dependency (`ADR-001`).

### W227 — Compact Directional Acoustic Probe Grid (Parametric Early-Reflection Baking, Beyond `E500`)
**Source Candidate:** `D05-38`  
**Critic Verdict:** `SURVIVE`  
**Provenance:** `[NEW-LITERATURE]` (Chaitanya et al., SIGGRAPH 2020 — Parametric Directional Acoustic Field Encoding)  
**Confidence:** `Strong Bet`  
**Target Crates:** `tools/cooker`, `crates/eng-audio` (`space.rs`, `mixer.rs`)  
**Competing Group:** `CG-D05-C: Outdoor & Dynamic Early Reflections`  
**Four-Customer Fit:** Road (complex cities/tunnels), Siege (multi-story castles), Sailing (detailed ship interiors), Flight (low urban corridors).  
**Mechanism:** Unlike heavy wave-equation Triton solves (`E500`), offline-trace `256` rays per probe node on a sparse `8–16 m` static-geometry grid inside `tools/cooker` and compress each probe into `64 B` (4 directional early-reflection cluster delays/gains + low/high RT60 + enclosure ratio) stored in `.acoustics.ron`/binary sidecar. At runtime, trilinearly interpolate the 8 surrounding probes to drive `Mixer`'s early/late taps in `O(1)` time with zero runtime raycasts for static architecture.  
**Cost & Evidence:** `derived` — `10,000` probes × `64 B` = `640 KB` RAM; runtime trilinear lookup = `~80` FLOPs (`< 0.0002 ms/tick`); `0` physics raycasts.  
**ADR-010 & Guardrails:** Read-only deterministic probe table baked by cooker; dynamic breaches (`M452`) blend multiplicatively on top (`ADR-010`, `ADR-011`).

### W228 — Radar/Sonar Clutter-Cell Specular Cluster Tapped Delay Network
**Source Candidate:** `D05-39`  
**Critic Verdict:** `SURVIVE`  
**Provenance:** `[NEW-CROSS-DOMAIN]` (Bistatic Radar & Sonar Clutter-Cell Clustering)  
**Confidence:** `Strong Bet`  
**Target Crates:** `crates/eng-audio` (`space.rs`, `mixer.rs`)  
**Competing Group:** `CG-D05-C: Outdoor & Dynamic Early Reflections`  
**Four-Customer Fit:** All four customers — eliminates metallic comb-filter zipper noise when a listener moves rapidly past jagged geometry (cliffs, trees, street facades).  
**Mechanism:** Instead of tracking individual brittle image-source delay times that jump discontinuously as triangles pass, bin raw reflection ray hits (from `12` listener rays/tick) into `4` listener-relative azimuth quadrants × `3` fixed delay-cell bands (`early 15–40 ms`, `mid 45–120 ms`, `slapback 130–400 ms`), smoothly integrating energy and mean absorption per cell (`tau = 120 ms`). Drive `12` fixed-delay allpass-diffused stereo taps from the clutter cells so moving at `100 m/s` produces lush, artifact-free environmental reflections.  
**Cost & Evidence:** `derived` — `12` rays/tick (`~0.03 ms`) + `12` fixed taps × `800` frames × `4` ops = `38.4k` FLOPs (`≈ 0.012 ms/tick`), `128 KB` delay buffer.  
**ADR-010 & Guardrails:** Deterministic ray directions + fixed-order cell integration (`ADR-010`, `ADR-011`).

### W229 — Amortized Round-Robin Occlusion Ray Scheduler with Angular-Velocity Invalidation
**Source Candidate:** `D05-40`  
**Critic Verdict:** `SURVIVE`  
**Provenance:** `[NEW-ARCHITECTURE]`  
**Confidence:** `Proven / Safe`  
**Target Crates:** `crates/eng-audio` (`player.rs`, `space.rs`)  
**Competing Group:** `None`  
**Four-Customer Fit:** All four customers — fixes `Physical::blocked`'s `O(voices × 9)` per-tick raycast spike (`space.rs:48-68`).  
**Mechanism:** Enforce a strict per-listener ray budget (`MAX_OCCLUSION_RAYS = 24` rays/tick). Prioritize occlusion checks in a deterministic priority queue: (1) newly spawned voices (`age == 0`), (2) voices whose listener-relative angular velocity $\Delta\theta > 2^\circ$/tick or distance changed `> 1 m`, and (3) round-robin refresh of stationary voices every `4–8` ticks. Existing `WALLS_FOLLOW = 0.15` smoothing (`player.rs:15, 158`) hides the `3–6` tick refresh cadence completely while capping occlusion CPU at `< 0.08 ms/tick` even with 64 active voices.  
**Cost & Evidence:** `derived` — Caps raycasts from `64 × 9 = 576` rays/tick (`~1.4 ms`) down to `<= 24` rays/tick (`~0.06 ms`), a `24×` worst-case speedup; `16 B` cache metadata per voice.  
**ADR-010 & Guardrails:** Deterministic round-robin cursor + priority sort by `(stale_ticks, voice_idx)` (`ADR-010`, `ADR-011`).

### W230 — Architectural Mass-Law Frequency-Dependent Wall Transmission Loss
**Source Candidate:** `D05-41`  
**Critic Verdict:** `SALVAGE` (Merged fix: added `Space::occlusion(&self, listener, source, makers) -> Occlusion { blocked, transmission_db, cutoff_hz }` with a default impl delegating to `Space::blocked` (`space.rs:9`) + `Bank::walls` for backward compatibility.)  
**Provenance:** `[NEW-CROSS-DOMAIN]` (Architectural Acoustics — Berger's Mass Law $TL = 20\log_{10}(m f) - 47$)  
**Confidence:** `Proven / Safe`  
**Target Crates:** `crates/eng-audio` (`bank.rs`, `space.rs`, `player.rs`, `mixer.rs`)  
**Competing Group:** `None`  
**Four-Customer Fit:** Siege (stone rampart vs timber palisade), Road (car glass vs concrete barrier), Sailing (oak hull vs canvas/hatch), Flight (canopy vs fuselage).  
**Mechanism:** Add `Space::occlusion(&self, listener, source, makers) -> Occlusion { blocked: f64, transmission_db: f64, cutoff_hz: f64 }` with a default implementation delegating to `Space::blocked` (`space.rs:9`) + `Bank::walls`. Replace `Bank::walls`'s single global `quieter_db` + `cutoff_hz` (`player.rs:267-269`) with a per-material acoustic table in `.sounds.ron` keyed by `BodyId` material (`surface_density_kg_m2`, `absorption_high`). When `Physical::occlusion` hits a `RayHit`, look up the hit body's material to compute both broadband attenuation and exact Mass-Law LPF cutoff: thin wood (`15 kg/m²`) leaks `600 Hz` midrange, thick masonry (`400 kg/m²`) passes only `< 120 Hz` seismic thumps, and glass reflects bright highs while blocking `~22 dB`.  
**Cost & Evidence:** `derived` — `1` `BodyId → MaterialId` hash/array lookup on ray hit (`< 0.0002 ms/tick`); reuses existing per-voice `LowPass` in `mixer.rs` (`0` extra per-sample FLOPs).  
**ADR-010 & Guardrails:** Text-authored material table in `.sounds.ron` (Rule 4); backward-compatible `Space` trait; deterministic `RayHit` lookup (`ADR-010`, `ADR-011`).

### W231 — 2-Step Silhouette-Edge Fresnel Diffraction Estimator (Beyond `space.rs` Midpoint Bypass)
**Source Candidate:** `D05-42`  
**Critic Verdict:** `SALVAGE` (Merged fix: bounded silhouette probes to `3` primary directions (`+horiz`, `-horiz`, `+up`) at `1.5 m`, escalating to `4.0 m` only if all `3` are blocked (`<= 7` rays total within `space.rs`'s 9-ray budget), and clamped Fresnel number $N \ge 0$.)  
**Provenance:** `[NEW-LITERATURE]` (Pierce / Maekawa Fresnel-Number Barrier Diffraction adapted to real-time ray probing)  
**Confidence:** `Proven / Safe`  
**Target Crates:** `crates/eng-audio` (`space.rs`, `player.rs`)  
**Competing Group:** `None`  
**Four-Customer Fit:** Siege (sounds bending around battlements/corners), Road (sirens around city blocks), Sailing (voices around deckhouses), Flight (low hills).  
**Mechanism:** Upgrade `Physical::blocked`'s naive 4-point midpoint offset (`space.rs:63-66`, which fails on thick or off-center walls) with a bounded 2-step corner-finding probe: on direct-ray hit at `p_hit` with normal `n`, probe `3` primary tangential directions (`+horiz`, `-horiz`, `+up`) at `1.5 m` (escalating to `4.0 m` only if all `3` are blocked, keeping total cost `<= 7` rays within `space.rs`'s 9-ray budget) to locate the closest open silhouette edge `p_edge`. Compute detour path difference $\Delta d = \max(0, \|L - p_{\text{edge}}\| + \|p_{\text{edge}} - S\| - \|L - S\|)$ and evaluate Maekawa's diffraction attenuation $A(f) = 10\log_{10}(3 + 20 N)$ with Fresnel number $N = \max(0, 2\Delta d f / c)$ to set both gain and LPF cutoff—complementing portal-graph UTD (`E464`/`M474`) with zero baked portal graphs.  
**Cost & Evidence:** `derived` — Uses `<= 7` raycasts on occluded hero voices (fewer than current `space.rs:66`'s `1 + 4×2 = 9` rays), so `0.00 ms` extra raycast overhead with far higher physical accuracy.  
**ADR-010 & Guardrails:** Pure deterministic `PhysicsApi::cast_ray` calls; zero baked topology required (`ADR-010`, `ADR-011`).

### W232 — Continuous Interior↔Exterior Enclosure State & Directional Portal-Leak Weather Bus
**Source Candidate:** `D05-43`  
**Critic Verdict:** `SURVIVE`  
**Provenance:** `[NEW-ARCHITECTURE]`  
**Confidence:** `Proven / Safe`  
**Target Crates:** `crates/eng-audio` (`space.rs`, `weather.rs`, `mixer.rs`, `player.rs`)  
**Competing Group:** `None`  
**Four-Customer Fit:** Sailing (stepping from storm deck into cabin/hold), Siege (entering gatehouse/keep), Road (driving into tunnel/garage), Flight (closing canopy).  
**Mechanism:** Extend `Space::covered(listener)` (`space.rs:70-74`) to return `Enclosure { sky_blocked: f64, wall_enclosure: f64, open_portal_dir: Option<DVec3>, portal_width: f64 }` from `8` hemisphere rays (reused from `W225`/`W236`). Smoothly crossfade `weather.rs` wind/rain/surf between enveloping stereo outdoors (`enclosure → 0`) and a directional, LPF-muffled portal-leak source panned toward `open_portal_dir` when indoors (`enclosure → 1`), so rain and storm roar audibly pour *through the open doorway or hatch*.  
**Cost & Evidence:** `derived` — Reuses `8` hemisphere rays (`~0.02 ms/tick`); adds `1` stereo pan ramp on `Endless` weather bus (`~1.6k` FLOPs `≈ 0.001 ms/tick`).  
**ADR-010 & Guardrails:** Deterministic ray directions per listener (`ADR-010`, `ADR-011`); works seamlessly with `M452` dynamic openings.

### W233 — ISO 9613-2 Volumetric Foliage & Forest-Canopy Excess Attenuation
**Source Candidate:** `D05-45`  
**Critic Verdict:** `SURVIVE`  
**Provenance:** `[NEW-CROSS-DOMAIN]` (Environmental Acoustics — ISO 9613-2 Annex A foliage scattering)  
**Confidence:** `Proven / Safe`  
**Target Crates:** `crates/eng-audio` (`space.rs`, `player.rs`)  
**Competing Group:** `None`  
**Four-Customer Fit:** Siege (dense forests muffling distant armies), Flight (low treetop skimming), Road (wooded rural highways), Sailing (forested islands).  
**Mechanism:** Query the world's coarse foliage-density grid (D03) via a read-only `Space` hook along `4` midpoint samples of the listener→source ray to estimate foliage path length $d_f$. Apply ISO 9613-2 foliage excess attenuation (`0.02 dB/m` at `250 Hz` rising to `0.12 dB/m` at `4 kHz`, capped at `15 dB` for $d_f > 200\text{ m}$), folding directly into `Heard::level_db` and `Heard::cutoff_hz` so dense woods sound authentically velvety and hushed compared to bare rock or open fields.  
**Cost & Evidence:** `derived` — `4` coarse grid reads per voice (`64 × 4 = 256` lookups `≈ 0.001 ms/tick`); `0.00 ms` when no foliage grid is attached.  
**ADR-010 & Guardrails:** Read-only deterministic trait hook on `Space`; zero game-specific words (`ADR-010`, `ADR-011`).

### W234 — Zero-Allocation Stack-Fixed Ignore List & Batched `Space::eval_batch`
**Source Candidate:** `D05-46`  
**Critic Verdict:** `SURVIVE` (Verified live hot-path heap allocation at `crates/eng-audio/src/space.rs:54`.)  
**Provenance:** `[NEW-ARCHITECTURE]`  
**Confidence:** `Proven / Safe`  
**Target Crates:** `crates/eng-audio` (`space.rs`, `player.rs`)  
**Competing Group:** `None`  
**Four-Customer Fit:** All four customers — eliminates a verified live hot-path heap allocation in `crates/eng-audio/src/space.rs:54`.  
**Mechanism:** Currently `Physical::blocked` executes `let ignore = [self.ignore, makers].concat();` (`space.rs:54`) on every single voice every tick (up to `3,840` heap `Vec` allocations/sec at 64 voices). Replace it with a stack-allocated `SmallIgnore { ids: [BodyId; 8], len: usize }` (with rare heap spill only if `len > 8`) slice helper and add a default-implemented `Space::eval_batch(&self, listener, queries, out)` method allowing `oxijolt` broadphase cache reuse across rays.  
**Cost & Evidence:** `measured` — Directly verified live heap allocation at `crates/eng-audio/src/space.rs:54`; removing `3,840` allocs/sec saves `~0.04–0.08 ms/tick` and eliminates allocator jitter on the sim thread.  
**ADR-010 & Guardrails:** Zero behavior change, 100% deterministic, zero unsafe (`ADR-010`, `ADR-011`).

### W235 — Vehicle-Cabin & Hull-Enclosure Acoustic Isolation with Chassis-Resonance Coupling
**Source Candidate:** `D05-47`  
**Critic Verdict:** `SURVIVE`  
**Provenance:** `[NEW-CROSS-DOMAIN]` (Automotive NVH & Aerospace Cabin Acoustics)  
**Confidence:** `Proven / Safe`  
**Target Crates:** `crates/eng-audio` (`player.rs`, `mixer.rs`, `lib.rs`)  
**Competing Group:** `None`  
**Four-Customer Fit:** Road (car cabin with windows up vs down), Flight (closed vs open cockpit), Sailing (below-deck cabin), Siege (enclosed siege tower).  
**Mechanism:** Give `Listener` an optional `enclosure_body: Option<(BodyId, f32)>` (`cabin_seal ∈ [0, 1]`, where `0` = open window/hatch, `1` = sealed cabin). Exterior airborne sources attenuate by `-18 * cabin_seal` dB with a `450–900 Hz` LPF, while sources physically attached to `enclosure_body` (engine, suspension thumps, rain hitting the roof/hull) bypass the exterior muffle and receive a gentle `60–160 Hz` resonant cavity boost (`+3 dB`), delivering instant tactile contrast when stepping inside or rolling down a window.  
**Cost & Evidence:** `derived` — `1` `BodyId` equality check per voice (`< 0.0002 ms/tick`); reuses existing `LowPass` + 1 shared cabin-body shelf biquad (`~0.002 ms/tick`).  
**ADR-010 & Guardrails:** Purely driven by sim-owned `Listener` state (`ADR-010`, `ADR-011`).

### W236 — Online Fibonacci-Sphere Geometry Probing for Dynamic Room Volume & Mean Free Path
**Source Candidate:** `D05-48`  
**Critic Verdict:** `SALVAGE` (Merged fix: exclude sky-miss rays from $\overline{r^3}$ and $\overline{r^2}$, clamp hit distances to `r_max = 60 m`, treat miss rays as `α = 1.0` absorption openings, and scale wet reverb send gain by `(1.0 - f_sky)^2` so one open doorway never turns a shed into a cathedral.)  
**Provenance:** `[NEW-LITERATURE]` (Schissler, Nicholls & Mehra, ACM TOG 2018 — Fast Geometric Room Acoustics Estimation)  
**Confidence:** `Proven / Safe`  
**Target Crates:** `crates/eng-audio` (`space.rs`, `player.rs`)  
**Competing Group:** `None`  
**Four-Customer Fit:** Siege (destructible keeps/caves), Road (tunnels/garages), Sailing (hull compartments), Flight (hangars).  
**Mechanism:** Building beyond static Sabine/Eyring (`E495`) and breach-event RT60 (`M487`), cast `24` Fibonacci-sphere rays from the listener (amortized `6` rays/tick over `4` ticks) via `PhysicsApi::cast_ray`. Compute $\overline{r^3}$ and $\overline{r^2}$ exclusively over *hit* rays clamped to `r_max = 60 m` (excluding sky misses so a single open doorway cannot blow up $\overline{r^3}$), treat miss rays as `α = 1.0` perfect absorption openings to compute open-sky escape fraction `f_sky`, and estimate room volume $V \approx \frac{4\pi}{3}\overline{r^3}$, surface area $S \approx 4\pi\overline{r^2}$, and mean free path $\bar{l} = 4V/S$—automatically deriving reverb pre-delay ($\bar{l}/c$), low/high RT60, and wet reverb send gain scaled by `(1.0 - f_sky)^2` with zero hand-placed reverb zones.  
**Cost & Evidence:** `derived` — `6` raycasts/tick (`~0.015 ms`) + `24` float powers (`< 0.0005 ms/tick`); `256 B` rolling ray ring buffer per listener.  
**ADR-010 & Guardrails:** Deterministic Fibonacci directions per listener; works identically across destructible geometry (`ADR-010`, `ADR-011`).

### W237 — Zero-Cost-Bypass Multi-Bus Mixer Graph (`Direct`, `Early`, `Late`, `Submerged`)
**Source Candidate:** `D05-49`  
**Critic Verdict:** `SURVIVE`  
**Provenance:** `[NEW-ARCHITECTURE]`  
**Confidence:** `Proven / Safe`  
**Target Crates:** `crates/eng-audio` (`mixer.rs`)  
**Competing Group:** `None`  
**Four-Customer Fit:** All four customers — strictly enforces `0.00 ms` when untouched/unseen (`ADR-009` & Job 101 zero-headroom rule).  
**Mechanism:** Structure `Mixer::mix` (`mixer.rs:169-191`) into 4 pre-allocated `800`-frame stereo buses (`direct`, `early`, `late`, `submerged`) with per-bus active-energy flags (`bus_energy < 1e-9 && send_count == 0`). When a listener is outdoors in open air with no reflections or underwater activity, `early`, `late`, and `submerged` skip all filter/delay loops in `1` branch (`0.00 ms`), guaranteeing baseline cost stays at or below the measured `0.29 ms/step`.  
**Cost & Evidence:** `derived` — `4 × 800 × 16 B = 51.2 KB` stack/heap-reused bus buffers; `4` branch checks/tick (`< 0.0001 ms`); `0.00 ms` for inactive buses.  
**ADR-010 & Guardrails:** Deterministic fixed-order bus summation into `Limiter`; zero runtime allocations (`ADR-010`, `ADR-011`).

---

## 8. Block 5 — Underwater, Hydrophone & Air↔Water Acoustic Transitions (`W238–W244`)

### W238 — Air↔Water Acoustic Impedance Mismatch Filter ($Z_{\text{water}}/Z_{\text{air}} \approx 3500$)
**Source Candidate:** `D05-50`  
**Critic Verdict:** `SALVAGE` (Merged fix: route water-surface height through `Space::medium_path` (`W244`) rather than adding an `eng-ocean` dependency to `eng-audio`.)  
**Provenance:** `[NEW-CROSS-DOMAIN]` (Underwater Acoustics / Sonar Physics — Fresnel boundary transmission loss)  
**Confidence:** `Proven / Safe`  
**Target Crates:** `crates/eng-audio` (`space.rs`, `player.rs`, `mixer.rs`)  
**Competing Group:** `None`  
**Four-Customer Fit:** Sailing (diving overboard, submerged hull), Flight (water landings/ditching), Road (driving into rivers/floods), Siege (moats/coastal assaults).  
**Mechanism:** Read air/water boundary crossings via `Space::medium_path` (`W244`, keeping `eng-audio` completely decoupled from `eng-ocean`). Whenever source and listener lie on opposite sides of the water surface (`water_crossings > 0`), apply the physical air↔water Fresnel power transmission loss ($T = 4 Z_a Z_w / (Z_a + Z_w)^2 \approx -29.4\text{ dB}$, tuned `-22 to -30 dB` with incidence angle) plus a steep 2nd-order Butterworth LPF (`220–450 Hz`), immediately muting crisp airborne chatter while allowing loud blasts and waves to penetrate as deep low-frequency thuds.  
**Cost & Evidence:** `derived` — `1` `Space::medium_path` check per near-surface voice (`< 0.003 ms/tick`); 2nd-order Butterworth on the shared `submerged` bus (`800 × 5` FLOPs `≈ 0.002 ms/tick`; `0.00 ms` when dry).  
**ADR-010 & Guardrails:** Deterministic function of `Space::medium_path` (`ADR-010`); pure Rust, zero `eng-ocean` dependency (`ADR-001`, `ADR-011`).

### W239 — Continuous Ear-Submersion Meniscus Plunge, Drain & Surface-Bob Crossfade
**Source Candidate:** `D05-52`  
**Critic Verdict:** `SALVAGE` (Merged fix: read signed ear depth `d_sub` via `Space::medium_path` (`W244`) instead of coupling `eng-audio` directly to `eng-ocean`.)  
**Provenance:** `[NEW-CROSS-DOMAIN]` (Psychoacoustics & Hydrodynamics — ear-canal water meniscus transition)  
**Confidence:** `Proven / Safe`  
**Target Crates:** `crates/eng-audio` (`player.rs`, `mixer.rs`, `weather.rs`)  
**Competing Group:** `None`  
**Four-Customer Fit:** Sailing (swimming in swells, deck wash), Flight (ditching), Siege (fording rivers), Road (flood crossings).  
**Mechanism:** Track signed listener ear depth $d_{\text{sub}} = h_{\text{water}}(x, z, t) - y_{\text{ear}}$ via `Space::medium_path` (`W244`). Map $d_{\text{sub}} \in [-0.12\text{ m}, +0.12\text{ m}]$ smoothly to `submersion ∈ [0, 1]` to crossfade air and underwater buses without clicks while bobbing in waves. On downward crossing (`d_sub > 0` with velocity `v_y < -0.3 m/s`), trigger a short procedural plunge transient (low thump + bubble sweep); on upward crossing, trigger a `250 ms` ear-drain high-pass swoosh as airborne brightness rushes back.  
**Cost & Evidence:** `derived` — `1` `Space::medium_path` query + `1` smoothstep per listener/tick (`< 0.001 ms/tick`); transient uses `1` existing voice slot only on surface crossings.  
**ADR-010 & Guardrails:** Deterministic from `Space::medium_path` + `Listener` pose (`ADR-010`, `ADR-011`); zero `eng-ocean` coupling.

### W240 — Hull-Conducted Structure-Borne Underwater Flanking Transmission
**Source Candidate:** `D05-53`  
**Critic Verdict:** `SURVIVE`  
**Provenance:** `[NEW-CROSS-DOMAIN]` (Naval Acoustics — solid-hull to water structural acoustic radiation)  
**Confidence:** `Proven / Safe`  
**Target Crates:** `crates/eng-audio` (`space.rs`, `player.rs`, `mixer.rs`)  
**Competing Group:** `None`  
**Four-Customer Fit:** Sailing (hearing a ship's footsteps, engines, and impacts loudly while swimming nearby), Road (submerged bridge/pier vibrations), Siege (coastal fortifications).  
**Mechanism:** While airborne sounds lose `~30 dB` across the air-water interface (`W238`), vibrations inside a floating hull or water-contacting structure radiate directly from solid (`Z_wood/steel`) into water (`Z_water`) with only `-6 to -12 dB` loss. When a submerged listener hears an emitter whose `bodies` include a water-wetted `BodyId` (flagged by `eng-sim` buoyancy/contact), bypass the `-30 dB` air-water barrier and route it through a `45–750 Hz` hull-radiation bandpass filter, making nearby ships and engines throb ominously underwater.  
**Cost & Evidence:** `derived` — `1` bitset check on `event.bodies` (`< 0.0002 ms/tick`) + shared hull-flanking bandpass on `submerged` bus (`~0.002 ms/tick`; `0.00 ms` above water).  
**ADR-010 & Guardrails:** Uses sim-owned wetted-body flags (`ADR-010`); pure Rust (`ADR-011`).

### W241 — Underwater Binaural Localization Collapse (`0.23×` ITD & Bone-Conduction Narrowing)
**Source Candidate:** `D05-54`  
**Critic Verdict:** `SURVIVE`  
**Provenance:** `[NEW-CROSS-DOMAIN]` (Human Underwater Hearing Physiology — Hollien / Feinstein bone-conduction localization)  
**Confidence:** `Proven / Safe`  
**Target Crates:** `crates/eng-audio` (`player.rs`, `mixer.rs`)  
**Competing Group:** `None`  
**Four-Customer Fit:** Sailing (diving/swimming), Flight (ditching), Siege (swimming assaults).  
**Mechanism:** Because water conducts sound `4.3×` faster than air (`1480 / 343`) and bypasses the outer pinna via skull bone conduction, humans lose most elevation and fine azimuth cues underwater. When `submersion > 0`, smoothly scale ITD delay (`W220`) by `1.0 → 0.23`, bypass pinna elevation notches (`W212`/`W211`), and narrow stereo spread (`SIDE: 0.8 → 0.35`), creating immediate, physically authentic underwater spatial envelopment.  
**Cost & Evidence:** `derived` — `2` scalar linear interpolations per tick (`< 0.0001 ms/tick`); actually *reduces* DSP load underwater by bypassing pinna notches.  
**ADR-010 & Guardrails:** Deterministic function of `submersion` (`ADR-010`, `ADR-011`).

### W242 — Wenz-Curve Depth- & Sea-State-Driven Underwater Ambient Hydrophone Bed
**Source Candidate:** `D05-55`  
**Critic Verdict:** `SALVAGE` (Merged fix: pass `wave_height_m: f64` as a plain field on `eng-audio::Weather` / `Space` so `eng-audio` remains decoupled from `eng-ocean` and `eng-env`.)  
**Provenance:** `[NEW-CROSS-DOMAIN]` (Ocean Acoustics — Wenz 1962 ambient ocean noise spectra)  
**Confidence:** `Proven / Safe`  
**Target Crates:** `crates/eng-audio` (`lib.rs`, `weather.rs`, `mixer.rs`)  
**Competing Group:** `None`  
**Four-Customer Fit:** Sailing (calm lagoon vs storm-tossed ocean underwater), Flight (ocean ditching), Siege (coastal waters).  
**Mechanism:** Extend `weather.rs` (`Endless`) with a deterministic submerged noise bed modeled on Wenz ocean noise curves driven purely by plain fields on `eng-audio::Weather` (`wave_height_m: f64`, `wind_speed`, `rain_mm_h`) and `Space::medium_path` depth (`d_sub`): (1) a `20–140 Hz` deep swell/surf rumble scaled by `wave_height_m`; (2) a `400–2500 Hz` surface-agitation & rain-on-water hiss scaled by `wind_speed` + `rain_mm_h` and attenuated exponentially with listener depth $e^{-d_{\text{sub}}/8\text{ m}}$; and (3) subtle depth-dependent low-pass hush. Runs only when `submersion > 0`.  
**Cost & Evidence:** `derived` — `2` seeded noise generators + `3` 1-pole filters × `800` frames (`~8k` FLOPs `≈ 0.003 ms/tick`, `< 256 B` state); `0.00 ms` when above water.  
**ADR-010 & Guardrails:** Pure deterministic PRNG seeded by listener + sim tick, driven by plain `eng-audio::Weather` inputs (`ADR-010`, `ADR-011`); zero `eng-ocean`/`eng-env` crate coupling.

### W243 — Shallow-Water Lloyd's Mirror Phase-Inverted Surface Reflection & Seabed Bounce
**Source Candidate:** `D05-56`  
**Critic Verdict:** `SALVAGE` (Merged fix: read seabed depth from sim-side `Space::terrain_height(x, z)`—never render-only `eng-bevy` `Floor`—and slew-interpolate the surface/seabed delay taps.)  
**Provenance:** `[NEW-CROSS-DOMAIN]` (Sonar & Shallow-Water Acoustics — Lloyd's Mirror interference)  
**Confidence:** `Strong Bet`  
**Target Crates:** `crates/eng-audio` (`mixer.rs`, `player.rs`, `space.rs`)  
**Competing Group:** `None`  
**Four-Customer Fit:** Sailing (coastal diving, harbor wrecks), Siege (shallow rivers/moats), Road (submerged crossings).  
**Mechanism:** At the water-to-air boundary from below, the pressure-release reflection coefficient is $R \approx -1$ (phase inverted). For submerged voices within `30 m` of the water surface (`W244`) or seabed (queried via sim-side `Space::terrain_height(x, z)`, never render-only `eng-bevy` `Floor`), feed a `1`-tap slew-interpolated phase-inverted surface reflection (`delay = Δr / 1480 s`, `gain = -0.85 * wave_roughness_damp`) plus a slew-interpolated positive lossy seabed bounce (`gain = +0.35`, LPF `600 Hz`), giving underwater impacts and hull groans their eerie, hollow metallic shimmer without delay zipper noise.  
**Cost & Evidence:** `derived` — `2` slew-interpolated fractional taps on top-`8` submerged voices (`8 × 800 × 6` FLOPs `≈ 0.012 ms/tick`, `16 KB` ring buffer); `0.00 ms` above water.  
**ADR-010 & Guardrails:** Deterministic from `Space::medium_path` + `Space::terrain_height` (`ADR-001`, `ADR-010`, `ADR-011`).

### W244 — Unified `MediumPath` Classifier on `Space` Trait (`Air`, `Water`, `HullFlank`, `Crossed`)
**Source Candidate:** `D05-59`  
**Critic Verdict:** `SALVAGE` (Merged fix: parameterize `Physical` on a tiny `WaterHeight` trait defaulting to `NoWater` instead of concrete `eng-ocean::WaterSurface` so `eng-audio/Cargo.toml` stays decoupled from `eng-ocean`.)  
**Provenance:** `[NEW-ARCHITECTURE]`  
**Confidence:** `Proven / Safe`  
**Target Crates:** `crates/eng-audio` (`space.rs`, `player.rs`)  
**Competing Group:** `None`  
**Four-Customer Fit:** All four customers — cleanly unifies air, underwater, and hull-conducted acoustic routing behind one pure-Rust trait.  
**Mechanism:** Add a default-implemented method `Space::medium_path(&self, listener, source, makers) -> MediumPath { medium: Medium, listener_submersion: f64, ear_depth_m: f64, hull_flank: bool, water_crossings: u8 }` to `Space` (`space.rs:7-12`, defaulting to `Medium::Air` for `Open`). Parameterize `Physical<W: WaterHeight = NoWater>` on a tiny `WaterHeight::height_at(&self, x: f64, z: f64, sim_time: f64) -> Option<f64>` trait plus wetted-body tags, keeping `eng-audio` 100% decoupled from `eng-ocean` and game-specific water/ship logic while feeding `W238`–`W243` cleanly.  
**Cost & Evidence:** `derived` — `2` height comparisons per voice (`< 0.0002 ms/tick`; `0.00 ms` on `Open` / `NoWater`).  
**ADR-010 & Guardrails:** Pure Rust trait in `eng-audio`, zero `eng-ocean`, Bevy, or game terms (`ADR-001`, `ADR-010`, `ADR-011`).

---

## 9. Block 6 — Multi-Listener (`ADR-010`), `eng-sim` / `eng-bevy` Wiring & Real-Time Mixer Safety (`W245–W250`)

### W245 — Decoupled `AudioFrame` Event Log in `eng-sim` (Closing the `ENGINE-PLAN.md` Wiring Gap)
**Source Candidate:** `D05-61`  
**Critic Verdict:** `SURVIVE`  
**Provenance:** `[NEW-ARCHITECTURE]`  
**Confidence:** `Proven / Safe`  
**Target Crates:** `crates/eng-sim`, `crates/eng-audio`  
**Competing Group:** `None`  
**Four-Customer Fit:** All four customers — directly fixes the baseline gap where `eng-audio` is not wired into `eng-sim` or `eng-bevy` (`00-BASELINE` §1.2).  
**Mechanism:** Add a lightweight, deterministic `AudioFrame { tick: u64, events: Vec<Event>, tracked: Vec<TrackedEmitter>, weather: Weather }` output buffer produced at the end of every `eng-sim` fixed step (`DT = 1/60`) via `Foley::listen` + gameplay event emitters. `eng-sim` never owns `cpal` or `Player`—zero, one, or `N` external consumers (`eng-bevy` speakers, split-screen listeners, or `xtask` headless WAV recorder) read `AudioFrame` immutably, preserving `ADR-010` Rule 3 ("Only the simulation changes the world; sound reads it").  
**Cost & Evidence:** `derived` — `Vec` cleared and reused per tick (`0` steady-state allocs); `~64` events × `64 B` = `4 KB/tick` copy (`< 0.002 ms/tick`).  
**ADR-010 & Guardrails:** Strictly obeys `ADR-001` (no Bevy in `eng-sim`/`eng-audio`), `ADR-010` Rules 2 & 3 (multi-listener, read-only), and `ADR-011`.

### W246 — `eng-bevy` `AudioPlugin` Bridge with `f64` Floating-Origin Compensation
**Source Candidate:** `D05-62`  
**Critic Verdict:** `SALVAGE` (Merged fix: explicitly iterate all `Query<(&AudioListener, &GlobalTransform)>` entities keyed by `ListenerId(u32)` rather than assuming a single active `Camera`, enforcing `ADR-010` Rule 2.)  
**Provenance:** `[NEW-ARCHITECTURE]`  
**Confidence:** `Proven / Safe`  
**Target Crates:** `crates/eng-bevy` (new `src/audio.rs`)  
**Competing Group:** `None`  
**Four-Customer Fit:** All four customers — especially Flight (`50 km`) and Sailing (`1000 m` `ORIGIN_STEP` rebases).  
**Mechanism:** Add an optional `AudioPlugin` in `crates/eng-bevy` (gated on `speakers` feature, falling back cleanly to no-op on headless CI) that reads `eng-sim`'s `AudioFrame`, iterates all `Query<(&AudioListener, &GlobalTransform)>` entities keyed by `ListenerId(u32)` (never assuming a single active camera), and converts each listener transform back to true `f64` world space via `world_pos = origin.0 + render_pos.as_dvec3()` before stepping `ListenerPool`. Because `Player` always operates in continuous `f64` world coordinates, `1000 m` floating-origin rebases (`eng-bevy/src/scene.rs:103-105`) produce **zero** Doppler velocity spikes or distance glitches.  
**Cost & Evidence:** `derived` — `1` `DVec3` add per listener + `Player::step` (`~0.29 ms` measured in `eng-audio` README for 32 voices, `0.00 ms` on headless/muted).  
**ADR-010 & Guardrails:** `eng-audio` remains 100% Bevy-free (`ADR-001`); strictly enforces `ADR-010` Rule 2 (multi-listener) and read-only `Origin` + `AudioFrame` access (`ADR-010`, `ADR-011`).

### W247 — True Multi-Listener Pool (`ListenerId(u32)`) & Shared-Occlusion Split-Screen Bus
**Source Candidate:** `D05-63`  
**Critic Verdict:** `SALVAGE` (Merged fix: in `SummedSplitScreen` mode, sum `N` listener `Mixer` stereo frames into a single shared `Limiter` and a single `cpal` output stream—never open `N` independent `cpal` streams.)  
**Provenance:** `[NEW-ARCHITECTURE]`  
**Confidence:** `Proven / Safe`  
**Target Crates:** `crates/eng-audio` (`player.rs`, `mixer.rs`, `space.rs`)  
**Competing Group:** `None`  
**Four-Customer Fit:** All four customers — enforces `ADR-010` Rule 2 ("Never one player / single listener") for split-screen, replay PiP, and 2-player automated `check` tests.  
**Mechanism:** Introduce `ListenerPool` managing `N` keyed `ListenerId(u32)` slots (`Vec<(ListenerId, Player)>`), with configurable routing: `Independent` (separate WAV/buffer streams for headless testing/replays) or `SummedSplitScreen` (sums all `N` listener `Mixer` stereo frames with automatic `-3 dB` headroom scaling and per-listener pan bias into one shared `Limiter` and one single `cpal` output stream, avoiding audio-backend stream contention). When two listeners are within `2.0 m`, share their `OcclusionCache` (`W229`) to halve raycast work while maintaining independent ear poses and HRTFs.  
**Cost & Evidence:** `derived` — `2` listeners: `2 × 0.29 ms = 0.58 ms/tick` (or `0.35 ms` when sharing occlusion cache); `0.00 ms` overhead for `N = 1`.  
**ADR-010 & Guardrails:** Directly satisfies `ADR-010` Rule 2 and enables the 2-player audio determinism test (`ADR-010`, `ADR-011`).

### W248 — Deterministic Audio-State Save/Load Re-Hydration (Zero DSP Filter Serialization)
**Source Candidate:** `D05-64`  
**Critic Verdict:** `SURVIVE`  
**Provenance:** `[NEW-ARCHITECTURE]`  
**Confidence:** `Proven / Safe`  
**Target Crates:** `crates/eng-sim`, `crates/eng-audio` (`player.rs`)  
**Competing Group:** `None`  
**Four-Customer Fit:** All four customers — fixes `eng-audio` README note ("After loading a saved game, sounds that were playing don't come back").  
**Mechanism:** Never serialize internal `Mixer` biquad/limiter ring states (which are opaque and bloated). Instead, serialize only `eng-sim`'s active `TrackedEmitter` table (`id, sound, pos, vel, phase, gain`) and pending `DelayedEvent` queue (`W221`) in RON save files (`~4 KB`). On `load()`, `Player::rehydrate()` restores virtual/active continuous loops at their exact saved phase with a `20 ms` fade-in and restores in-flight distant explosions so post-load audio resumes seamlessly.  
**Cost & Evidence:** `derived` — `~64` continuous emitters × `64 B` = `4 KB` RON text; re-hydration takes `< 0.05 ms` once on load; `0.00 ms` during steady-state play.  
**ADR-010 & Guardrails:** Text-only RON state (Rule 4); guarantees `ADR-010` save/restart/go-on continuity (`ADR-010`, `ADR-011`).

### W249 — Graceful `cpal` Device Hot-Swap, Stall Recovery & Headless Auto-Drain
**Source Candidate:** `D05-66`  
**Critic Verdict:** `SALVAGE` (Merged fix: keep native host `config.sample_rate` as `speakers.rs:65` already does—dropping the redundant fixed-48 kHz master resampler—reuse `speakers.rs:28-57`'s existing `Pulse` stall detector to trigger device re-open/headless auto-drain, and pre-allocate `frames` capacity in `speakers.rs:86-89` (`Vec::with_capacity(8192)`) to prevent audio-thread reallocations.)  
**Provenance:** `[NEW-ARCHITECTURE]`  
**Confidence:** `Proven / Safe`  
**Target Crates:** `crates/eng-audio` (`speakers.rs`, `player.rs`)  
**Competing Group:** `None`  
**Four-Customer Fit:** All four customers — solves `eng-audio` Limit #2 (Bluetooth/USB headphone hot-plug and sound-card removal without crashing the sim).  
**Mechanism:** Wrap `cpal` output stream creation in a supervisor state machine while keeping `Mixer` running at native host `config.sample_rate` (as `speakers.rs:65` already does, avoiding a redundant master resampler): (1) reuse `speakers.rs:28-57`'s existing `Pulse` (`Arc<AtomicU64>`) callback-stall detector and `cpal` error callback to detect disconnects or `> 500 ms` stalls and seamlessly re-open the OS default output device without failing `Player::step`; (2) if no audio device exists, automatically drain the `Desk` command queue silently in headless mode; and (3) pre-allocate `frames` (`Vec::with_capacity(8192)`) in `speakers.rs:86-89` so callback buffer growth never reallocates on the audio thread.  
**Cost & Evidence:** `derived` — `0.00 ms` steady-state overhead (`1` existing atomic `Pulse` check/tick); `0` audio-thread `frames` reallocations after startup.  
**ADR-010 & Guardrails:** Simulation and `Player::record` remain bit-exact `48_000 Hz` (`ADR-010`); uses existing `cpal` Apache-2.0 (`ADR-011`).

### W250 — Deterministic Headless CI Audio Regression Suite (`xtask shot --audio` Metrics)
**Source Candidate:** `D05-68`  
**Critic Verdict:** `SURVIVE`  
**Provenance:** `[NEW-ARCHITECTURE]`  
**Confidence:** `Proven / Safe`  
**Target Crates:** `xtask`, `crates/eng-audio` (`record.rs`, `tests/`)  
**Competing Group:** `None`  
**Four-Customer Fit:** All four customers — directly addresses `AGENTS.md` Rule 5 ("Show evidence") & `eng-audio` Limit #1 on sound-card-less Linux CI.  
**Mechanism:** Extend `xtask shot` with an `--audio` pass running `Player::record` over canonical scenarios (`open_field`, `behind_wall`, `flyby_doppler`, `underwater_plunge`, `crowd_3000`). Compute pure-Rust objective metrics into `audio.metrics.json`: integrated LUFS, true-peak (`<= 0.95`), L/R ILD & ITD bearing error (`< 1.5°`), wall-occlusion dB drop (`> 20 dB`), underwater spectral centroid drop (`< 500 Hz`), zero NaN/clicks (`max |Δs| < 0.35`), and SHA-256 byte-exact determinism across two runs.  
**Cost & Evidence:** `derived` — `5` 3-second scenarios × `180` ticks × `~0.3 ms` = `~0.27 s` total headless CPU time on CI; zero sound card or GPU needed.  
**ADR-010 & Guardrails:** Enforces `ADR-010` byte-exact determinism and `ADR-011` offline-WAV verification gate automatically in CI.
