# Domain D04: Procedural & Physical Audio Synthesis (`W151–W200`)

> **Scope:** Extending `crates/eng-audio/` (`ADR-011` custom `48 kHz` mixer, `800` frames/step at `DT = 1/60`, `cpal` + `hound`, pure Rust, no Bevy, no MPL-2.0) to synthesize physical, material-driven sound in real time without multi-gigabyte `.wav` banks. Zero duplication of Round 1 `E484`, `E487–E489`, `E491`, `E493`, `E496–E497`, `E499`, or Round 2 `M488`.  
> **Ground-Truth Baseline Audited:** `crates/eng-audio/Cargo.toml`, `crates/eng-audio/src/{lib,mixer,bank,synth,weather,foley,space,player}.rs`, `crates/eng-audio/README.md`, `docs/decisions/ADR-011-sound.md`.

---

## Domain D04 Scorecard

| Metric | Count | Breakdown / Notes |
|---|---:|---|
| **Raw Candidates Audited** | `70` | `D04-01`–`D04-70` (Fresh Critic C04 audit, zero shared history) |
| **Critic Verdicts (All 70)** | `70` | `27` `SURVIVE` · `31` `SALVAGE` · `12` `KILL` |
| **Canonical Promoted (`W151–W200`)** | `50` | `24` `SURVIVE` + `26` `SALVAGE` (all fixes merged directly below) |
| **Reserve Pool** | `8` | `D04-09`, `D04-20`, `D04-25`, `D04-37`, `D04-39`, `D04-48`, `D04-57`, `D04-70` |
| **Graveyard (`KILL`)** | `12` | `D04-02`, `D04-04`, `D04-33`, `D04-34`, `D04-46`, `D04-49`, `D04-52`, `D04-58`, `D04-59`, `D04-60`, `D04-67`, `D04-68` |
| **Confidence (`W151–W200`)** | `50` | `22` `Proven / Safe` · `26` `Strong Bet` · `2` `Big Swing (Experimental)` |
| **Honest Evidence (`W151–W200`)** | `50` | `50` `derived` · `0` `measured` · `0` `guess` |
| **Competing Technique Groups** | `3` | `CG-D04-A` (10), `CG-D04-B` (8), `CG-D04-C` (7) |

### Cross-Cutting Codebase Guardrails (Verified Against Live Repo)
1. **Crate Decoupling & `libm`:** `crates/eng-audio/Cargo.toml` depends only on `eng-core`, `eng-physics`, `hound`, `ron`, `serde`, `thiserror`, and optional `cpal`. Add `libm.workspace = true` for deterministic `tan`/`powf`/`sin`/`cos`. `eng-audio` intentionally consumes plain data structs (following `eng_audio::Weather` in `lib.rs:70`) and **never** depends on `eng-env`, `eng-ocean`, or `eng-assets`.
2. **Existing Primitives:** `crates/eng-audio/src/synth.rs:9-23` already implements a stateless counter-based **SplitMix64** PRNG (`synth::mix` + `synth::random`) and a **2-stage cascaded 1st-order `LowPass([f64; 2])` (12 dB/oct)**. `Mixer` (`mixer.rs:48-63`) accumulates in `f64` (`[[f64; 2]]`).
3. **Nyquist & Stability Floor (`RATE = 48_000 Hz`, Nyquist = `24 kHz`):** Every TPT-SVF cutoff, modal partial, FM sideband, and harmonic oscillator clamps/mutes above `0.45 * RATE` (`21.6 kHz`), flushes denormals (`|x| < 1e-20 → 0.0`), and band-limits impulsive/nonlinear exciters.

---

## Competing Technique Groups (*"Likely Duplicative — Benchmark & Pick One"*)

| Group ID | Problem Solved | Candidate Blueprints | Benchmark & Selection Criterion |
|---|---|---|---|
| **`CG-D04-A`** | Real-Time Impact & Fracture Synth | [`W160`](#w160--soa-4-wide-simd-complex-phasor-modal-bank-64-modesbody-with-continuous-re-excitation), [`W161`](#w161--hertzian-contact-duration-impact-exciter-pulse-hardness-dependent-brightness), [`W162`](#w162--analytical-kirchhoff-love-plate--timoshenko-beam-parametric-modal-generator), [`W163`](#w163--offline-tet-mesh-fem-eigen-solver-to-compact-modesron-sidecar-in-toolscooker), [`W164`](#w164--physics-driven-brittle-fracture--shatter-cascade-synthesizer-glass-ceramic-masonry), [`W165`](#w165--anisotropic-wood-splinter--fiber-snap-acoustic-synthesizer), [`W167`](#w167--modal-plus-residual-stochastic-transient-hybrid-impact-synthesizer), [`W170`](#w170--compact-2d-finite-difference-time-domain-fdtd-membrane--drumhead-kernel-1616), [`W171`](#w171--micro-collision-chatter--resting-bounce-settling-synthesizer-coins-pebbles-shell-casings-shrapnel), [`W200`](#w200--real-time-frequency-domain-overlap-add-ola-modal-bank-for-ultra-high-density-impacts-256-modes) | Compare time-domain SoA modal (`W160` + `W161` + `W167`) vs. 2D FDTD membrane (`W170`) vs. OLA high-density modal (`W200`), and analytical plate/beam modes (`W162`) vs. offline FEM `.modes.ron` (`W163`), on M1 Pro CPU/voice and `W155` Bark-band RMS error. |
| **`CG-D04-B`** | Continuous Surface Friction & Footstep/Tire Synth | [`W172`](#w172--dynamic-lugre-bristle-stick-slip-friction-synthesizer-hinges-brakes-rigging-dragging), [`W173`](#w173--power-spectral-density-psd-surface-roughness-scrape--rolling-synthesizer), [`W174`](#w174--real-time-granular-impact-cloud-synthesizer-for-loose-media-gravel-snow-sand-dry-leaves), [`W175`](#w175--biomechanical-ground-reaction-force-grf-two-peak-footstep--hoof-synthesizer), [`W176`](#w176--wet-surface-suction-squelch--puddle-splash-formant-synthesizer-mud-wet-cobbles-deck-wash), [`W177`](#w177--tire-road-acoustic-synthesizer-tread-block-pitch-impact-air-pumping--toroidal-cavity-resonance), [`W178`](#w178--parametric-bowedrubbed-stick-slip-waveguide-for-metallic-groans--ship-hulldock-fenders), [`W179`](#w179--hybrid-granular-concatenative-micro-loop-scrubbing-for-ultra-complex-surfaces-deep-mud-brushwood) | Benchmark analytical stick-slip (`W172` LuGre vs. `W178` bowed waveguide) and procedural loose-media crunch (`W173` + `W174`) vs. concatenative micro-loop scrubbing (`W179`) on perceptual realism, memory footprint, and `0.00 ms` idle cost. |
| **`CG-D04-C`** | Wind/Cloth/Aeroacoustic Synth | [`W181`](#w181--aeolian-vortex-shedding-cylinder-tone-synthesizer-rigging-cables-struts-antennas-arrows), [`W182`](#w182--cloth-sail--flag-luffing-flutter--whip-crack-impulse-synthesizer), [`W183`](#w183--curle-dipole-trailing-edge--airfoilblade-whoosh-synthesizer-wings-swings-projectiles), [`W184`](#w184--rossiter-cavity-flow-resonance-synthesizer-open-windows-cockpits-canyons-gunports-hatches), [`W185`](#w185--turbulent-boundary-layer-tbl-wind-rush--gust-envelope-upgrade-for-weatherrs), [`W186`](#w186--foliage-canopy-leaf-rustle--branch-creak-spectral-texture-synthesizer), [`W187`](#w187--rotating-blade-passing-harmonic--broadband-vortex-synthesizer-propellers-rotors-turbines-windmills) | Benchmark specialized aeroacoustic exciters (`W181`–`W184`, `W186`, `W187`) alongside the global `weather.rs` TBL wind-rush upgrade (`W185`) to avoid overlapping mid-band wind masking and keep active aero voice budgets under `0.15 ms`/tick. |

---

## 50-Row Canonical Summary Table (`W151–W200`)

| ID | Source | Title | Verdict | Confidence | Evidence | Competing Group |
|---|---|---|---|---|---|---|
| `W151` | `D04-01` | Persistent Continuous-Synth Voice Pool (`SynthVoice`) Alongside One-Shot `Strand`s | `SALVAGE` | `Proven / Safe` | `derived` | `None` |
| `W152` | `D04-03` | Unified `*.acoustic.ron` Material Acoustic Property Extension for `*.material.ron` | `SURVIVE` | `Proven / Safe` | `derived` | `None` |
| `W153` | `D04-05` | Sub-Block Control-Rate (`16`-Sample / `3 kHz`) Audio-Thread Synthesis Scheduler | `SURVIVE` | `Proven / Safe` | `derived` | `None` |
| `W154` | `D04-06` | Zero-Delay Feedback Topology-Preserving Transform (TPT-SVF) Filter Bank | `SALVAGE` | `Proven / Safe` | `derived` | `None` |
| `W155` | `D04-07` | Headless Spectral & Perceptual CI Regression Oracle (`xtask audio-check`) | `SURVIVE` | `Strong Bet` | `derived` | `None` |
| `W156` | `D04-08` | Exact Silence-Floor Early-Out & Active-Bitmask Synth Dispatch | `SURVIVE` | `Proven / Safe` | `derived` | `None` |
| `W157` | `D04-10` | Sub-Sample Fractional Delay Line (Allpass + Cubic Lagrange) for Waveguide & Doppler Kernels | `SALVAGE` | `Proven / Safe` | `derived` | `None` |
| `W158` | `D04-11` | Multi-Rate Half-Band Polyphase Decimation (`24 kHz` / `12 kHz`) for Low-Frequency Physical Kernels | `SALVAGE` | `Strong Bet` | `derived` | `None` |
| `W159` | `D04-12` | Deterministic Physics-to-Audio Event Ring & Sub-Tick Impulse Offset Stamping | `SALVAGE` | `Strong Bet` | `derived` | `None` |
| `W160` | `D04-13` | SoA 4-Wide SIMD Complex-Phasor Modal Bank (`64` Modes/Body) with Continuous Re-Excitation | `SALVAGE` | `Proven / Safe` | `derived` | `CG-D04-A` |
| `W161` | `D04-14` | Hertzian Contact-Duration Impact Exciter Pulse (Hardness-Dependent Brightness) | `SALVAGE` | `Proven / Safe` | `derived` | `CG-D04-A` |
| `W162` | `D04-15` | Analytical Kirchhoff-Love Plate & Timoshenko Beam Parametric Modal Generator | `SALVAGE` | `Strong Bet` | `derived` | `CG-D04-A` |
| `W163` | `D04-16` | Offline Tet-Mesh FEM Eigen-Solver to Compact `.modes.ron` Sidecar in `tools/cooker` | `SALVAGE` | `Strong Bet` | `derived` | `CG-D04-A` |
| `W164` | `D04-17` | Physics-Driven Brittle Fracture & Shatter Cascade Synthesizer (Glass, Ceramic, Masonry) | `SALVAGE` | `Strong Bet` | `derived` | `CG-D04-A` |
| `W165` | `D04-18` | Anisotropic Wood Splinter & Fiber-Snap Acoustic Synthesizer | `SALVAGE` | `Strong Bet` | `derived` | `CG-D04-A` |
| `W166` | `D04-19` | Structural Stress-Creak Synthesizer (Hulls, Bridges, Towers, Airframes Under Load) | `SURVIVE` | `Strong Bet` | `derived` | `None` |
| `W167` | `D04-21` | Modal-Plus-Residual (Stochastic Transient) Hybrid Impact Synthesizer | `SURVIVE` | `Proven / Safe` | `derived` | `CG-D04-A` |
| `W168` | `D04-22` | Coupled Contact-Damping & Resting-Surface Loading (Hand/Ground Muting of Ringing Objects) | `SURVIVE` | `Strong Bet` | `derived` | `None` |
| `W169` | `D04-23` | Neural-Free Bark-Band Perceptual Mode Pruning (`64 → 12` Modes by Distance & Masking) | `SALVAGE` | `Proven / Safe` | `derived` | `None` |
| `W170` | `D04-24` | Compact 2D Finite-Difference Time-Domain (FDTD) Membrane & Drumhead Kernel (`16×16`) | `SALVAGE` | `Big Swing (Experimental)` | `derived` | `CG-D04-A` |
| `W171` | `D04-26` | Micro-Collision Chatter & Resting-Bounce Settling Synthesizer (Coins, Pebbles, Shell Casings, Shrapnel) | `SURVIVE` | `Strong Bet` | `derived` | `CG-D04-A` |
| `W172` | `D04-27` | Dynamic LuGre Bristle Stick-Slip Friction Synthesizer (Hinges, Brakes, Rigging, Dragging) | `SALVAGE` | `Strong Bet` | `derived` | `CG-D04-B` |
| `W173` | `D04-28` | Power-Spectral-Density (PSD) Surface-Roughness Scrape & Rolling Synthesizer | `SURVIVE` | `Proven / Safe` | `derived` | `CG-D04-B` |
| `W174` | `D04-29` | Real-Time Granular Impact-Cloud Synthesizer for Loose Media (Gravel, Snow, Sand, Dry Leaves) | `SURVIVE` | `Proven / Safe` | `derived` | `CG-D04-B` |
| `W175` | `D04-30` | Biomechanical Ground-Reaction-Force (GRF) Two-Peak Footstep & Hoof Synthesizer | `SURVIVE` | `Proven / Safe` | `derived` | `CG-D04-B` |
| `W176` | `D04-31` | Wet-Surface Suction, Squelch & Puddle-Splash Formant Synthesizer (Mud, Wet Cobbles, Deck Wash) | `SURVIVE` | `Strong Bet` | `derived` | `CG-D04-B` |
| `W177` | `D04-32` | Tire-Road Acoustic Synthesizer (Tread-Block Pitch Impact, Air-Pumping & Toroidal Cavity Resonance) | `SALVAGE` | `Strong Bet` | `derived` | `CG-D04-B` |
| `W178` | `D04-35` | Parametric Bowed/Rubbed Stick-Slip Waveguide for Metallic Groans & Ship Hull/Dock Fenders | `SURVIVE` | `Strong Bet` | `derived` | `CG-D04-B` |
| `W179` | `D04-36` | Hybrid Granular-Concatenative Micro-Loop Scrubbing for Ultra-Complex Surfaces (Deep Mud, Brushwood) | `SURVIVE` | `Strong Bet` | `derived` | `CG-D04-B` |
| `W180` | `D04-38` | Crowd & Formation Footstep/Hoof Statistical-Density Continuum Synthesizer | `SURVIVE` | `Strong Bet` | `derived` | `None` |
| `W181` | `D04-40` | Aeolian Vortex-Shedding Cylinder-Tone Synthesizer (Rigging, Cables, Struts, Antennas, Arrows) | `SALVAGE` | `Proven / Safe` | `derived` | `CG-D04-C` |
| `W182` | `D04-41` | Cloth, Sail & Flag Luffing, Flutter & Whip-Crack Impulse Synthesizer | `SURVIVE` | `Strong Bet` | `derived` | `CG-D04-C` |
| `W183` | `D04-42` | Curle Dipole Trailing-Edge & Airfoil/Blade Whoosh Synthesizer (Wings, Swings, Projectiles) | `SALVAGE` | `Proven / Safe` | `derived` | `CG-D04-C` |
| `W184` | `D04-43` | Rossiter Cavity-Flow Resonance Synthesizer (Open Windows, Cockpits, Canyons, Gunports, Hatches) | `SURVIVE` | `Strong Bet` | `derived` | `CG-D04-C` |
| `W185` | `D04-44` | Turbulent Boundary-Layer (TBL) Wind-Rush & Gust-Envelope Upgrade for `weather.rs` | `SALVAGE` | `Proven / Safe` | `derived` | `CG-D04-C` |
| `W186` | `D04-45` | Foliage Canopy Leaf-Rustle & Branch-Creak Spectral-Texture Synthesizer | `SURVIVE` | `Strong Bet` | `derived` | `CG-D04-C` |
| `W187` | `D04-47` | Rotating Blade-Passing Harmonic & Broadband Vortex Synthesizer (Propellers, Rotors, Turbines, Windmills) | `SALVAGE` | `Strong Bet` | `derived` | `CG-D04-C` |
| `W188` | `D04-50` | Distance-Dependent Atmospheric Dispersion & Nonlinear Steepening for Distant Thunder & Blasts | `SALVAGE` | `Strong Bet` | `derived` | `None` |
| `W189` | `D04-51` | Minnaert Oscillating Air-Bubble Population Synthesizer (Streams, Splashes, Pouring, Wakes) | `SURVIVE` | `Proven / Safe` | `derived` | `None` |
| `W190` | `D04-53` | Material-Specific Rain-Impact Transfer Bank (Tin Roof, Canvas, Timber Deck, Glass, Foliage, Water) | `SALVAGE` | `Proven / Safe` | `derived` | `None` |
| `W191` | `D04-54` | Coastal Surf & Plunging-Breaker Multi-Stage Wave Synthesizer | `SURVIVE` | `Strong Bet` | `derived` | `None` |
| `W192` | `D04-55` | Hull-Slam, Bow-Spray & Hydroplaning Water-Sheet Synthesizer | `SURVIVE` | `Strong Bet` | `derived` | `None` |
| `W193` | `D04-56` | Three-Layer Combustion & Fire Synthesizer (Rayleigh Roar, Pyrolysis Crackle, Turbulent Flame Hiss) | `SURVIVE` | `Proven / Safe` | `derived` | `None` |
| `W194` | `D04-61` | Physical Four-Stroke / Two-Stroke Combustion Engine & Exhaust Waveguide Synthesizer | `SALVAGE` | `Strong Bet` | `derived` | `None` |
| `W195` | `D04-62` | Gear-Mesh FM Whine, Drivetrain Backlash & Turbocharger/Supercharger Spool Synthesizer | `SALVAGE` | `Strong Bet` | `derived` | `None` |
| `W196` | `D04-63` | Nonlinear Tension-Modulated Karplus-Strong String & Cable-Snap Waveguide | `SALVAGE` | `Proven / Safe` | `derived` | `None` |
| `W197` | `D04-64` | Chain-Link, Armor-Plate & Rigging-Hardware Stochastic Clink-Cluster Synthesizer | `SURVIVE` | `Strong Bet` | `derived` | `None` |
| `W198` | `D04-65` | Hydraulic, Pneumatic & Electric Servo-Actuator Synthesizer (Brakes, Flaps, Turrets, Doors) | `SURVIVE` | `Proven / Safe` | `derived` | `None` |
| `W199` | `D04-66` | Friedlander Blast-Wave & Seismic Ground-Borne Rayleigh-Rumble Synthesizer | `SALVAGE` | `Proven / Safe` | `derived` | `None` |
| `W200` | `D04-69` | Real-Time Frequency-Domain Overlap-Add (OLA) Modal Bank for Ultra-High-Density Impacts (`256+` Modes) | `SALVAGE` | `Big Swing (Experimental)` | `derived` | `CG-D04-A` |

---

## Section 1: Real-Time Synth Core, Voice Architecture & Deterministic Verification (`W151–W159`)

### W151 — Persistent Continuous-Synth Voice Pool (`SynthVoice`) Alongside One-Shot `Strand`s
- **Source Candidate:** `D04-01`
- **Critic Verdict:** `SALVAGE` (Merged fix: keep `SynthSlot` `~256 B` via typed preallocated sub-pools for large delay/modal/FDTD buffers; define continuous-voice priority stealing without `Sample::ahead`.)
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-audio`
- **Competing Group:** `None`
- **Four-Customer Fit:** Powers continuous physical sources across Siege (creaking gates, roaring fires), Flight (turbines, canopy wind), Road (engines, tires), and Sailing (rigging hum, hull creak) using plain physical inputs (`rate`, `load`, `speed`, `energy`).
- **Mechanism:** Extend `mixer.rs` (`Order::{Start, Move, Weather}`) with `Order::SynthSpawn`, `Order::SynthUpdate { id, params: [f32; 8], reach }`, and `Order::SynthStop { id }` driving a preallocated fixed-size pool of `SynthSlot`s (default `32`). To keep `SynthSlot` compact at `~256 B` without bloating an inline `enum SynthKernel`, large kernel state buffers (`4–8 KiB` waveguides in `W157`/`W194`, `1.28 KiB` modal banks in `W160`, `2 KiB` FDTD grids in `W170`) live in typed preallocated sub-pools owned by `Mixer` (e.g., `16` modal banks, `16` delay lines, `4` FDTD grids) referenced by `u16` handle indices. Each slot linearly ramps all `8` control parameters over the `800`-sample (`16.67 ms`) tick to eliminate zipper noise, using the existing `GIVE_WAY = 5 ms` crossfade on voice steal. On the `Player` side (`player.rs:161`), continuous-voice stealing weight is computed as `heard.level_db + priority_db` because continuous voices have no finite `Sample::ahead`.
- **Cost & Evidence:** `derived` — `32 slots × 256 B = 8 KiB` slot table plus fixed typed sub-pools (`~100 KiB` total, zero audio-thread heap allocations); parameter interpolation is `32 × 8 × 800 = 204.8k` FMAs/step (`~0.015 ms` on one M1 Pro P-core at `3.2 GHz`); `0.00 ms` when `active == 0`.
- **ADR-010 & Guardrails:** Deterministic `800`-sample ramp per fixed `DT = 1/60` tick; zero heap allocations on `cpal` thread; pure Rust (`ADR-011`); independent per-listener `Player` instances (`ADR-010`).

### W152 — Unified `*.acoustic.ron` Material Acoustic Property Extension for `*.material.ron`
- **Source Candidate:** `D04-03`
- **Critic Verdict:** `SURVIVE` (Codebase note merged: add `libm.workspace = true` to `crates/eng-audio/Cargo.toml` and keep `AcousticProps` POD decoupled from game words.)
- **Provenance:** `[PRIOR-EVOLVED]` (extends `M401–M408` `*.material.ron` and `eng-audio/src/bank.rs`)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-audio`, `crates/eng-core`
- **Competing Group:** `None`
- **Four-Customer Fit:** Defines physical acoustic constants once per material (oak, pine, steel, limestone, gravel, wet clay, snow, canvas, glass) for Siege walls/weapons, Flight airframes, Road asphalt/tires, and Sailing hulls/sails.
- **Mechanism:** Add an optional `acoustic` block to `*.material.ron` (validated with `#[serde(deny_unknown_fields)]`) deserialized into a plain POD `AcousticProps` struct storing Young's modulus $E$, density $\rho$, internal loss factor $\eta$, longitudinal wave speed $c_L = \sqrt{E/\rho}$, roughness RMS $\sigma_h$, grain size $d_g$, porosity $\phi$, and fracture toughness $K_{Ic}$. `eng-audio` derives modal frequencies ($f_n \propto c_L / L$), decay times ($\tau_n = 1/(\pi f_n \eta)$), and friction spectral tilt directly from these physical constants instead of hand-tuning hundreds of WAV pairs.
- **Cost & Evidence:** `derived` — `64 B` per material entry (`128 materials = 8 KiB`); load-time derivation `< 0.1 ms`; runtime lookup is an $O(1)$ `MaterialId(u16)` array index (`0.00 ms` overhead).
- **ADR-010 & Guardrails:** All state is validated RON text (`AGENTS.md` Rule 4); deterministic `libm` float derivation (`libm.workspace = true` added to `crates/eng-audio/Cargo.toml`); zero game-specific names in `crates/`; `ADR-011` compliant.

### W153 — Sub-Block Control-Rate (`16`-Sample / `3 kHz`) Audio-Thread Synthesis Scheduler
- **Source Candidate:** `D04-05`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-audio`
- **Competing Group:** `None`
- **Four-Customer Fit:** Prevents filter instability and coefficient-recomputation spikes during rapid transients (impacts, tire skids, wind gusts, explosions) across all four customers.
- **Mechanism:** Partition each `800`-sample simulation tick into `50` fixed sub-blocks of `16` samples (`0.333 ms` each, `3 kHz` control rate). Expensive transcendental coefficient updates (`sin`, `cos`, `exp`, `tan` for Zavalishin TPT-SVF or modal decay) execute once per `16`-sample sub-block, while inner loops run pure branchless FMA arithmetic over `[f32; 16]` stack buffers (naturally auto-vectorizing to 4×4-wide NEON/SSE) and accumulate cleanly into `mixer.rs`'s `[[f64; 2]]` stereo bus.
- **Cost & Evidence:** `derived` — Cuts transcendental calls by `16×` (`800 → 50` calls/voice/tick); `32 voices × 50 sub-blocks × 20 ops = 32k` ops (`~0.005 ms`/tick) plus inner FMA loop.
- **ADR-010 & Guardrails:** `800 % 16 == 0` exact divisibility preserves fixed-step `DT = 1/60` alignment (`ADR-010`); stack-only scratch buffers; zero external crates (`ADR-011`).

### W154 — Zero-Delay Feedback Topology-Preserving Transform (TPT-SVF) Filter Bank
- **Source Candidate:** `D04-06`
- **Critic Verdict:** `SALVAGE` (Merged fix: correct `LowPass` description to 2-stage 12 dB/oct per `synth.rs:23`; add `libm.workspace = true`; clamp $f_c \in [10.0, 21\_600.0]\text{ Hz}$ and $Q \in [0.5, 50.0]$.)
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Virtual Analog DSP — Vadim Zavalishin, *The Art of VA Filter Design*)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-audio`
- **Competing Group:** `None`
- **Four-Customer Fit:** Replaces the non-resonant 2-stage cascaded 1st-order `LowPass([f64; 2])` (`12 dB/oct` in `synth.rs:23`) for resonant wind formants (Flight/Sailing), engine exhausts (Road), and resonant impacts/occlusion (Siege) without blow-up under fast cutoff sweeps.
- **Mechanism:** Implement a 2-pole trapezoidal-integrated TPT State Variable Filter yielding simultaneous `LP`, `BP`, `HP`, and `Notch` outputs from two integrator states `(ic1eq, ic2eq)` and prewarped gain $g = \text{libm::tan}(\pi f_c / f_s)$ and damping $k = 1/Q$. Clamp $f_c \in [10.0, 21\_600.0]\text{ Hz}$ (`0.45 * RATE`) and $Q \in [0.5, 50.0]$ before computing $g$ so coefficients remain finite and well-conditioned. Unlike Direct Form II biquads, TPT-SVF remains unconditionally stable and artifact-free when $f_c$ and $Q$ are swept rapidly every `16`-sample sub-block.
- **Cost & Evidence:** `derived` — `10` FLOPs/sample/filter; `64` filters × `800` samples = `512k` FLOPs (`~0.03 ms` on M1 Pro P-core scalar, `~0.008 ms` 4-wide SIMD); `16 B` state per filter.
- **ADR-010 & Guardrails:** Pure `f32`/`f64` math with explicit denormal clamp (`|x| < 1e-20 → 0.0`); deterministic across CPUs via `libm::tan` (`libm.workspace = true` in `crates/eng-audio/Cargo.toml`); `ADR-011` pure Rust.

### W155 — Headless Spectral & Perceptual CI Regression Oracle (`xtask audio-check`)
- **Source Candidate:** `D04-07`
- **Critic Verdict:** `SURVIVE` (Codebase note merged: stereo 50% overlap STFT is `~9.6M` FLOPs / `~3–4 ms` in CI.)
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Strong Bet`
- **Target Crates:** `crates/eng-audio`, `xtask`
- **Competing Group:** `None`
- **Four-Customer Fit:** Solves `eng-audio/README.md` Limit #1 ("Nobody has judged by ear yet") by automating objective acoustic verification for Siege impacts, Flight aero, Road tires/engines, and Sailing creaks/surf in headless CI.
- **Mechanism:** Add an offline verifier on top of `Player::record` that computes 1024-point Hann-windowed STFT frames (`libm` radix-2 FFT, ~80 LoC), spectral centroid, spectral rolloff (85%), Bark-band RMS energy (24 bands), onset latency (ms), crest factor, and LUFS integrated loudness against RON reference envelopes per scenario. Outputs pass/fail JSON metrics and an ASCII/PNG spectrogram diff for PR review without requiring a sound card.
- **Cost & Evidence:** `derived` — `5 s` of `48 kHz` stereo audio at 50% overlap = `2 × 468` FFT frames × `1024 log2(1024)` ≈ `9.6M` FLOPs (`~3–4 ms` in CI); zero runtime game cost (`0.00 ms`).
- **ADR-010 & Guardrails:** Uses `Player::record` deterministic WAV pipeline (`ADR-011`); no new runtime dependencies; enforces `AGENTS.md` Rule 5 (Show evidence).

### W156 — Exact Silence-Floor Early-Out & Active-Bitmask Synth Dispatch
- **Source Candidate:** `D04-08`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-audio`
- **Competing Group:** `None`
- **Four-Customer Fit:** Enforces the `0.00 ms` untouched/silent invariant across quiet scenes in Siege, high-altitude glide in Flight, parked cars in Road, and becalmed seas in Sailing.
- **Mechanism:** Maintain a `u64` active-voice bitmask in `Mixer` and compute an analytic energy upper bound per `SynthSlot` every `800`-sample tick (e.g., modal envelope sum $< 10^{-4}$ / `-80 dB` or input velocity $= 0$, matching the `weather.rs:68` early-out pattern). Voices below threshold fade out over `5 ms`, clear their bit, and are skipped via `mask.trailing_zeros()` iteration without touching their DSP state cache lines.
- **Cost & Evidence:** `derived` — `0.00 ms` when `mask == 0`; bit-scan loop adds `1 cycle/active voice` (`< 0.0001 ms` for `32` voices).
- **ADR-010 & Guardrails:** Deterministic threshold check at tick boundaries (`DT = 1/60`); avoids denormal CPU stalls on x86/ARM; pure Rust (`ADR-011`).

### W157 — Sub-Sample Fractional Delay Line (Allpass + Cubic Lagrange) for Waveguide & Doppler Kernels
- **Source Candidate:** `D04-10`
- **Critic Verdict:** `SALVAGE` (Merged fix: enforce Thiran 1st-order fractional delay range $\delta \in [0.5, 1.5]$ and minimum total delay `>= 2.0` samples for 4-point cubic Lagrange reads.)
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Digital Waveguide Synthesis — Julius O. Smith III, *Physical Audio Signal Processing*)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-audio`
- **Competing Group:** `None`
- **Four-Customer Fit:** Building block for taut cables/rigging (Sailing), exhaust/pipe resonance (Road), bowstrings/catapults (Siege), and rotor/airframe waveguides (Flight).
- **Mechanism:** Provide a power-of-two ring-buffered `DelayLine<const N: usize>` in `eng-audio/src/dsp/` with bitmask indexing (`idx & (N - 1)`), 1st-order Thiran allpass interpolation $a = (1-\delta)/(1+\delta)$ for stationary pitch-accurate waveguides (flat magnitude response, zero high-frequency damping), and 4-point cubic Lagrange interpolation when delay length modulates rapidly (bending strings, pitch slides). Keep the Thiran fractional offset in $\delta \in [0.5, 1.5]$ (shifting the integer tap by `1` sample) to avoid pole-near-unit-circle clicks when $\delta \to 0$, and enforce total delay `>= 2.0` samples for 4-point cubic Lagrange reads (`i-1..=i+2`).
- **Cost & Evidence:** `derived` — `1024`-sample delay = `4 KiB` (`21.3 ms` max period, down to `46.8 Hz`, allocated from `W151`'s typed sub-pool); Thiran read = `3` FLOPs/sample (`32` waveguides × `800` samples = `76.8k` FLOPs ≈ `0.006 ms` on M1 Pro).
- **ADR-010 & Guardrails:** Fixed power-of-two pool allocation; zero heap churn; bit-exact deterministic state; pure Rust (`ADR-011`).

### W158 — Multi-Rate Half-Band Polyphase Decimation (`24 kHz` / `12 kHz`) for Low-Frequency Physical Kernels
- **Source Candidate:** `D04-11`
- **Critic Verdict:** `SALVAGE` (Merged fix: replace insufficient 4-tap half-band FIR with a 15-tap half-band FIR — 4 non-zero symmetric pairs = `4` MACs/sample — for `> 65–70 dB` rejection; distinguish from `E499`.)
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Strong Bet`
- **Target Crates:** `crates/eng-audio`
- **Competing Group:** `None`
- **Four-Customer Fit:** Cuts CPU cost `2×–4×` for sub-`5 kHz` physical sounds (structural rumble, hull creaks, engine fundamental, surf bass, thunder) across Siege, Flight, Road, and Sailing.
- **Mechanism:** Run low-bandwidth physical synthesizers at `24 kHz` (`400` samples/tick) or `12 kHz` (`200` samples/tick) inside `Mixer`, then upsample to `48 kHz` using a 15-tap half-band polyphase FIR per `2×` stage (only `4` non-zero symmetric coefficient pairs plus center tap `0.5`, achieving `> 65–70 dB` stopband image rejection at `0.4 f_s` passband) before summing into the stereo bus. High-frequency kernels (glass shatter, rain hiss, metallic scrapes) remain at native `48 kHz`. Distinct from Round 1 `E499` (which decimates distant audio mips by listener distance rather than per-kernel intrinsic bandwidth).
- **Cost & Evidence:** `derived` — Running `16` low-band voices at `12 kHz` instead of `48 kHz` saves `75%` kernel FLOPs while 2-stage 15-tap half-band upsampling adds `4` MACs/sample per stage: `16 × (400 + 800) × 4 = 76.8k` MACs (`~0.006 ms`/tick on M1 Pro).
- **ADR-010 & Guardrails:** Exact integer divisors of `800` (`400`, `200`) maintain fixed-step `DT = 1/60` determinism (`ADR-010`); pure Rust (`ADR-011`).

### W159 — Deterministic Physics-to-Audio Event Ring & Sub-Tick Impulse Offset Stamping
- **Source Candidate:** `D04-12`
- **Critic Verdict:** `SALVAGE` (Merged fix: correct TOI formula to `DT - d / v_n` with deterministic `EventId`-hashed jitter fallback for `PENETRATION_SLOP`/`Foley::waiting`; remove false `4.1 ms` lookahead-limiter latency claim.)
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Strong Bet`
- **Target Crates:** `crates/eng-audio`, `crates/eng-physics`
- **Competing Group:** `None`
- **Four-Customer Fit:** Eliminates the `16.67 ms` (`60 Hz`) rhythmic quantization of rapid micro-impacts (shattering glass, hail, gravel crunch, debris cascades, gunfire) across all four customers.
- **Mechanism:** Because contact penetration depth `d` occurs *after* the instant of impact, estimate sub-tick time-of-impact as $t_{\text{toi}} = \text{DT} - d / v_n$ (clamped to `[0, DT)`). When `d <= PENETRATION_SLOP` (`0.001 m`) or `Foley::waiting` defers a contact by `1` step (`foley.rs:158-160`), fall back to deterministic `EventId`-hashed jitter in `[0, DT)`. Quantize $t_{\text{toi}}$ to `offset_samples: u16` (`0..800`) inside `Order::Start` / `Order::SynthImpulse` so `Mixer` injects impulses at the exact sub-tick sample index, breaking `60 Hz` comb-filtering during dense debris showers.
- **Cost & Evidence:** `derived` — `2 B` per event; `0` extra physics queries (uses existing contact manifold depth & normal velocity); `0.00 ms` extra mixer CPU. Note: sub-tick offsetting trades up to `16.67 ms` alignment delay to eliminate `60 Hz` comb-filtering; it does not alter `eng-audio/README.md:44`'s `4.1 ms` lookahead `Limiter` latency.
- **ADR-010 & Guardrails:** Purely deterministic function of physics contact state and `EventId`; `ADR-010`/`ADR-011` compliant.

---

## Section 2: Modal Impacts, Structural Creaking & Fracture Acoustics (`W160–W171`)

### W160 — SoA 4-Wide SIMD Complex-Phasor Modal Bank (`64` Modes/Body) with Continuous Re-Excitation
- **Source Candidate:** `D04-13`
- **Critic Verdict:** `SALVAGE` (Merged fix: remove erroneous radius renormalization; precompute damped phasor step `(r cos w, r sin w)` per sub-block, flush denormals `< 1e-20`, and cull modes `>= 0.45 f_s`.)
- **Provenance:** `[PRIOR-EVOLVED]` (advances `E488` & `E496` from 1-line static seed to live re-excitable SoA modal bank)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-audio`
- **Competing Group:** `CG-D04-A: Real-Time Impact & Fracture Synth`
- **Four-Customer Fit:** Synthesizes live ringing impacts, rolling rattles, and continuous contact excitations for Siege armor/weapons/masonry, Flight airframe strikes, Road chassis collisions, and Sailing cannon/timber hits.
- **Mechanism:** Store modal oscillators in Structure-of-Arrays (`[f32; 64]` for `re`, `im`, `r_cos_w`, `r_sin_w`, `gain`, allocated from `W151`'s typed sub-pool) where each sample advances `z_{n+1} = z_n * (r * e^{i\omega}) + force_n * mode_gain` using precomputed per-sub-block damped rotation constants `(r * cos w, r * sin w)` (zero cumulative drift, and never renormalized since `r < 1` encodes physical decay). Cull any mode with $f_k \ge 0.45 f_s$ (`21.6 kHz`) and flush `|re|, |im| < 1e-20` to `0.0`. Unlike `bank.rs` load-time pre-baked WAVs, a single live modal voice accepts repeated impulses (`Blow` energy, rolling micro-hits, scraping) at arbitrary contact locations without spawning new voices or clipping, naturally accumulating sympathetic ring.
- **Cost & Evidence:** `derived` — `6` FLOPs/mode/sample; `16` active bodies × `32` modes × `800` samples = `2.46M` FLOPs (`~0.09 ms` scalar, `~0.025 ms` 4-wide NEON/AVX2 on M1 Pro P-core); `1.28 KiB`/voice.
- **ADR-010 & Guardrails:** Deterministic `libm` sub-block phasor constants with denormal flush; bit-identical across `Player::record`; pure Rust (`ADR-011`).

### W161 — Hertzian Contact-Duration Impact Exciter Pulse (Hardness-Dependent Brightness)
- **Source Candidate:** `D04-14`
- **Critic Verdict:** `SALVAGE` (Merged fix: clamp Hertzian pulse duration $\tau_c \ge 4 / f_s$ (`0.083 ms`) and normalize discrete pulse sum $\sum F[n] \cdot dt = J$.)
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Contact Mechanics & Musical Acoustics — Heinrich Hertz 1882 / Rossing & Fletcher, *Physics of Musical Instruments*)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-audio`
- **Competing Group:** `CG-D04-A: Real-Time Impact & Fracture Synth`
- **Four-Customer Fit:** Makes a steel-on-steel strike sound razor-bright while a soft wood/rubber/mud impact on the *same* modal object sounds dull and thuddy across Siege, Flight, Road, and Sailing.
- **Mechanism:** Compute Hertzian contact duration $\tau_c = \max\!\left(4/f_s,\; 2.94 \left(\frac{15 m^*}{16 E^* \sqrt{R^*}}\right)^{2/5} v_n^{-1/5}\right)$ from reduced mass $m^*$, combined Young's modulus $E^*$, contact radius $R^*$, and impact speed $v_n$. Inject a discrete raised-sine force pulse $F[n] \propto \sin^{3/2}(\pi n \cdot dt / \tau_c)$ for $n \cdot dt \in [0, \tau_c]$ normalized so $\sum F[n] \cdot dt = J$ (exact impulse conservation, preventing aliasing and peak-sampling energy jitter on hard small-radius steel impacts). Its Fourier rolloff at $f_c \approx 1.5 / \tau_c$ automatically excites high modes on hard/fast hits and suppresses them on soft/slow hits.
- **Cost & Evidence:** `derived` — Pulse lasts `4–150` samples (`0.083–3 ms`); `~12` FLOPs/sample during contact only (`< 0.002 ms` per impact).
- **ADR-010 & Guardrails:** Pure closed-form `libm::powf` at impact time; zero extra WAV files; deterministic (`ADR-010`) and `ADR-011` compliant.

### W162 — Analytical Kirchhoff-Love Plate & Timoshenko Beam Parametric Modal Generator
- **Source Candidate:** `D04-15`
- **Critic Verdict:** `SALVAGE` (Merged fix: cull modes above `0.45 f_s`, fall back to longitudinal/shear bar modes when $h / \min(L_x, L_y) > 0.25$, and pass collider extents as plain `(f32, f32, f32)` with no `eng-assets` dependency.)
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Structural Acoustics — Leissa *Vibration of Plates*; Timoshenko beam theory)
- **Confidence:** `Strong Bet`
- **Target Crates:** `crates/eng-audio`
- **Competing Group:** `CG-D04-A: Real-Time Impact & Fracture Synth`
- **Four-Customer Fit:** Generates realistic modal spectra directly from collider dimensions (`Box`, `Hull`, `Capsule`) without offline FEM meshes for Siege shields/planks/gates, Flight wing panels, Road car hoods/doors, and Sailing hull planks/masts.
- **Mechanism:** From plain collider extents `(L_x, L_y, h): (f32, f32, f32)` and `*.acoustic.ron` $(E, \rho, \nu)$, classify each body **beam-first** when aspect ratio $\max(L_x, L_y) / \min(L_x, L_y) \ge 4.0$ (free-free Timoshenko/Euler-Bernoulli beam so a `2 m × 0.20 m × 0.03 m` plank rings at `30.6 Hz`, not a clamped-edge plate at `1.4 kHz`), then thin plate ($h / \min(L_x, L_y) \le 0.25$ with free-free Chladni coefficients), else thick solid block (longitudinal/shear bar modes $f_n = n c_L / (2 L)$). Compute analytical eigenfrequencies: for plates $f_{mn} = \frac{\pi h}{2} \sqrt{\frac{E}{12\rho(1-\nu^2)}} \left((m/L_x)^2 + (n/L_y)^2\right)$; for beams $f_n = \frac{\beta_n^2}{2\pi L^2}\sqrt{\frac{EI}{\rho A}}$ with shear correction; cull any mode above `0.45 * RATE` (`21.6 kHz`) and weight mode amplitudes by hit-point mode shape $\sin(m\pi x/L_x)\sin(n\pi y/L_y)$ so hitting the center vs. edge of a plank or shield sounds physically distinct.
- **Cost & Evidence:** `derived` — `32` modes computed at spawn/hit in `~400` FLOPs (`< 0.0005 ms`); `0 B` baked mesh storage.
- **ADR-010 & Guardrails:** Deterministic analytical math from plain `(f32, f32, f32)` extents + local hit coordinates (no `eng-assets` dep in `eng-audio`); zero game words; `ADR-010`/`ADR-011` compliant.

### W163 — Offline Tet-Mesh FEM Eigen-Solver to Compact `.modes.ron` Sidecar in `tools/cooker`
- **Source Candidate:** `D04-16`
- **Critic Verdict:** `SALVAGE` (Merged fix: implement eigensolver as a Rust helper binary under `tools/cooker/` instead of Node.js; quantize `32`-cluster weights to `u8` log-scale for `~6–8 KiB` `.modes.ron`; load via plain `ModalTable` in `eng-audio` with no `eng-assets` dep.)
- **Provenance:** `[NEW-LITERATURE]` (O'Brien, Shen & Gatchalian 2002; Zheng & James, *Harmonic Fluids / Modal Sound*, SIGGRAPH 2009–2016; Langlois et al. *EigenMode Compression*, SIGGRAPH 2016)
- **Confidence:** `Strong Bet`
- **Target Crates:** `tools/cooker`, `crates/eng-audio`
- **Competing Group:** `CG-D04-A: Real-Time Impact & Fracture Synth`
- **Four-Customer Fit:** Gives hero destructible props (Siege bells/cannons/gates, Flight landing gear, Road wheel rims/engines, Sailing ship bells/anchors) true geometry-accurate modal acoustics from their cooked `.glb`.
- **Mechanism:** Implement an offline Rust cooker helper binary under `tools/cooker/` (invoked alongside `cook.mjs`) that voxelizes or tetrahedralizes hero meshes at coarse resolution (`~2k–5k` DoFs), solves the generalized eigenproblem $K\phi = \omega^2 M\phi$ for the lowest `64` audible modes (`20 Hz–16 kHz`) via shift-invert Lanczos, and compresses surface mode-shape amplitudes into a `32`-cluster spatial map with `u8` log-scale quantized weights (`64 × 32 × 1 B = 2 KiB` binary, `~6–8 KiB` validated `<name>.modes.ron`). Runtime `eng-audio` loads a plain `ModalTable` struct and looks up the nearest surface cluster to the impact point in $O(1)$ to weight the `64` modes.
- **Cost & Evidence:** `derived` — Cook-time `~1–3 s` per hero asset in Rust (cached by content hash); runtime `2 KiB` parsed table (`~6–8 KiB` `.modes.ron` on disk), `0.00 ms` extra over `W160` modal bank.
- **ADR-010 & Guardrails:** Text-based `.modes.ron` sidecar (`AGENTS.md` Rule 4); deterministic runtime playback; `eng-audio` remains decoupled from `eng-assets`, Bevy, and C++ (`ADR-011`).

### W164 — Physics-Driven Brittle Fracture & Shatter Cascade Synthesizer (Glass, Ceramic, Masonry)
- **Source Candidate:** `D04-17`
- **Critic Verdict:** `SALVAGE` (Merged fix: clamp shard modes `<= 0.45 f_s` (`21.6 kHz`) and use thin-plate scaling $f_{\text{shard}} = f_{\text{parent}}(A_{\text{parent}}/A_{\text{shard}})$ for glass panes vs. $(V_{\text{parent}}/V_{\text{shard}})^{1/3}$ for 3D masonry.)
- **Provenance:** `[NEW-LITERATURE]` (Zheng & James, *Rigid-Body Fracture Sound with Precomputed Soundbanks*, SIGGRAPH 2010; Schweickart et al. *Event-Guided Modal Sound*, SIGGRAPH 2017)
- **Confidence:** `Strong Bet`
- **Target Crates:** `crates/eng-audio`, `crates/eng-physics`
- **Competing Group:** `CG-D04-A: Real-Time Impact & Fracture Synth`
- **Four-Customer Fit:** Turns `M441` polar Voronoi glass shatters, `M446` masonry crater spalls (Siege), canopy/windshield shatters (Flight/Road), and stern-gallery lantern breaks (Sailing) into non-repetitive fracture cascades.
- **Mechanism:** Driven by `Blow` energy $U_b$ and fracture surface area $\Delta A$ from `M401–M408`, synthesize three coupled layers: (1) an initial high-frequency crack-propagation burst (`4–18 kHz` exponentially decaying Poisson Dirac train with rate $\lambda \propto \Delta A / K_{Ic}$), (2) sudden pitch-up modal shift of surviving shards — using thin-plate area scaling $f_{\text{shard}} = \min(0.45 f_s,\; f_{\text{parent}} (A_{\text{parent}}/A_{\text{shard}}))$ for constant-thickness glass panes (`M441`) and volume scaling $f_{\text{shard}} = \min(0.45 f_s,\; f_{\text{parent}} (V_{\text{parent}}/V_{\text{shard}})^{1/3})$ for 3D masonry (`M446`), and (3) a `150–600 ms` settling shower of micro-impacts derived from debris count without spawning `100` individual mixer voices.
- **Cost & Evidence:** `derived` — `1` composite synth voice per fracture event: `16` shard modes + `1` Poisson crackle generator = `~120` FLOPs/sample (`0.006 ms`/tick per active shatter).
- **ADR-010 & Guardrails:** Seeded from deterministic `EventId` + `Blow` parameters (`ADR-010`); shard frequencies clamped `<= 21.6 kHz`; pure Rust (`ADR-011`); `0.00 ms` when idle.

### W165 — Anisotropic Wood Splinter & Fiber-Snap Acoustic Synthesizer
- **Source Candidate:** `D04-18`
- **Critic Verdict:** `SALVAGE` (Merged fix: bound Hawkes branching ratio $\alpha/\beta \le 0.85$ and hard-cap instantaneous micro-fracture snap rate at `2000 Hz` to prevent supercritical finite-time blow-up.)
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Wood Fracture Mechanics & Acoustic Emission — Bucur, *Acoustics of Wood*, Springer)
- **Confidence:** `Strong Bet`
- **Target Crates:** `crates/eng-audio`
- **Competing Group:** `CG-D04-A: Real-Time Impact & Fracture Synth`
- **Four-Customer Fit:** Synthesizes authentic tearing/splintering timber for Siege siege-towers/felled trees (`M440`), Flight wooden airframes/props, Road fence/guardrail crashes, and Sailing hull breaches/mast snaps.
- **Mechanism:** Model fibrous wood failure as a subcritical self-exciting Hawkes-process (clustered) train of `50–300` micro-fracture impulses (`0.2–2 ms` bipolar wavelets) whose cluster rate increases exponentially as structural stress approaches ultimate tensile strength $\sigma_{\text{uts}}$, strictly enforcing branching ratio $\alpha/\beta \le 0.85$ and a hard ceiling of `2000 Hz` instantaneous snap rate to guarantee stability. Convolve the micro-impulse train through a compact `8`-mode orthotropic wood resonator (low longitudinal damping, high radial damping, `180–2400 Hz` formant cluster) to produce the dry "ripping-tearing-crack" timber signature.
- **Cost & Evidence:** `derived` — `8` modes (`48` FLOPs) + Hawkes Poisson step (`8` FLOPs) = `56` FLOPs/sample (`~0.003 ms`/tick per splintering event).
- **ADR-010 & Guardrails:** Deterministic `synth::random` SplitMix64 PRNG driven by `Blow` energy & stress ratio (`ADR-010`); bounded subcritical Hawkes process; zero WAVs; pure Rust (`ADR-011`).

### W166 — Structural Stress-Creak Synthesizer (Hulls, Bridges, Towers, Airframes Under Load)
- **Source Candidate:** `D04-19`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Structural Health Monitoring / Kaiser-Effect Acoustic Emission & Tribology)
- **Confidence:** `Strong Bet`
- **Target Crates:** `crates/eng-audio`, `crates/eng-physics`
- **Competing Group:** `None`
- **Four-Customer Fit:** Gives living structural tension to Sailing pitching hulls/masts, Siege strained bridges/catapults, Flight high-G wings, and Road overloaded suspension/chassis.
- **Mechanism:** Feed joint constraint torque/impulse rate $|\dot{\tau}|$ or bending strain $\epsilon(t)$ into a stick-slip micro-burst generator: when $|\epsilon|$ exceeds a hysteresis threshold (Kaiser effect: quiet until prior max load is approached or reversed), emit irregular `15–120 Hz` sawtooth-like slip pulses whose repetition rate tracks $|\dot{\epsilon}|$, filtered through a `12`-mode damped wood/steel body resonator with subtle pitch bend proportional to instantaneous load.
- **Cost & Evidence:** `derived` — `1` continuous voice per stressed structure (`~90` FLOPs/sample = `0.005 ms`/tick); `0.00 ms` when $|\dot{\epsilon}| < \epsilon_{\min}$.
- **ADR-010 & Guardrails:** Cleanly saveable 2-float hysteresis state (`last_peak_strain`, `phase`); deterministic at `DT = 1/60` (`ADR-010`); pure Rust (`ADR-011`).

### W167 — Modal-Plus-Residual (Stochastic Transient) Hybrid Impact Synthesizer
- **Source Candidate:** `D04-21`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (Traer, Norman-Haignere & McDermott, *Perceptual Realism of Impact Sounds*, Nature Human Behaviour 2019; Ren et al. *Example-Guided Physically Based Modal Sound*, SIGGRAPH 2013/2018)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-audio`
- **Competing Group:** `CG-D04-A: Real-Time Impact & Fracture Synth`
- **Four-Customer Fit:** Bridges the "synthetic/bell-like" uncanny valley of pure modal synthesis for Siege dirt/stone/flesh hits, Road bumper thuds, Flight bird/debris strikes, and Sailing wet rope/timber thumps.
- **Mechanism:** Real-time counterpart to load-time `bank.rs:71` `Recipe::noise`: pair every `16–32` mode harmonic bank (`W160`) with a `3`-band shaped stochastic residual (low thump `40–250 Hz`, mid crunch `400–2500 Hz`, high transient snap `3–14 kHz`), each driven by `synth::random` SplitMix64 PRNG modulated by a fast attack/exponential decay envelope (`2–40 ms`) scaled by material roughness $\sigma_h$ and impact impulse. Eliminates the glassy ring of pure sinusoids on damped/porous materials.
- **Cost & Evidence:** `derived` — `3` TPT-SVF bandpass filters (`30` FLOPs/sample) + `1` SplitMix64 PRNG (`4` ops) = `~0.002 ms`/tick per impact voice.
- **ADR-010 & Guardrails:** Deterministic PRNG seeded from `EventId` (`ADR-010`); configurable in `*.sounds.ron`; pure Rust (`ADR-011`).

### W168 — Coupled Contact-Damping & Resting-Surface Loading (Hand/Ground Muting of Ringing Objects)
- **Source Candidate:** `D04-22`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]` (live `Foley` resting-contact to modal-decay coupling)
- **Confidence:** `Strong Bet`
- **Target Crates:** `crates/eng-audio`, `crates/eng-physics`
- **Competing Group:** `None`
- **Four-Customer Fit:** Stops objects from ringing unrealistically when resting on mud/grass/snow or held by a character across Siege (dropped sword on mud vs. flagstones), Road (fallen hubcap), Flight (debris), and Sailing (dropped block on wet deck).
- **Mechanism:** Couple directly onto `foley.rs:46` `self.touched` (`0` extra physics queries) to scale the active modal bank's per-mode decay rate $\alpha_k = \alpha_{k,\text{int}} + \sum_{c \in \text{contacts}} \beta_c(m_c, \eta_{\text{surf}})$ dynamically each physics tick. A metal object hitting stone and bouncing rings freely (`T60 = 1.5 s`), whereas the same object landing flat on mud or held in a grip immediately damps (`T60 = 0.08 s`).
- **Cost & Evidence:** `derived` — `1` scalar damping multiplier per contact updated at `60 Hz` (`~20` FLOPs/tick = `< 0.0001 ms`); `0` extra voices or physics queries.
- **ADR-010 & Guardrails:** Driven strictly by deterministic physics contact manifold (`ADR-010`); zero game-specific logic; `ADR-011` compliant.

### W169 — Neural-Free Bark-Band Perceptual Mode Pruning (`64 → 12` Modes by Distance & Masking)
- **Source Candidate:** `D04-23`
- **Critic Verdict:** `SALVAGE` (Merged fix: smoothly ramp newly culled modes' output gain to `0` over `5 ms` (`240` samples) or prune at spawn only to prevent mid-ring pops; distinguish from `E484` voice-level Bark masking.)
- **Provenance:** `[NEW-LITERATURE]` (Raghuvanshi & Lin, *Interactive Sound Synthesis for Large Scale Environments*, I3D; Wang et al. *Perceptual Modal Pruning*, IEEE TVCG 2020)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-audio`
- **Competing Group:** `None`
- **Four-Customer Fit:** Keeps large-scale destruction scenes (Siege wall collapses, Road pileups, Flight flak/debris, Sailing broadside splinters) under `0.5 ms` total audio CPU on M1 Pro without losing timbre.
- **Mechanism:** Sort each object's modal table by perceptual loudness weight (`amplitude × A-weighting(f)`). At spawn and each `60 Hz` tick, prune modes above the distance air-absorption cutoff (`HAZE` LPF) and merge/cull modes separated by `< 0.25` Bark that are `> 18 dB` quieter than a louder mode in the same critical band, scaling active mode count from `48` (near) down to `8` (far). Any mode newly marked for culling mid-decay ramps its output gain linearly to `0` over `5 ms` (`240` samples) before being skipped, preventing audible clicks. Operates intra-voice on individual modal partials (distinct from Round 1 `E484`, which culls whole voices across the mix).
- **Cost & Evidence:** `derived` — Cuts average active modes per distant impact by `4×–6×` (`48 → 8` modes), reducing `32`-voice modal CPU from `~0.18 ms` to `~0.035 ms` on M1 Pro.
- **ADR-010 & Guardrails:** Deterministic cutoff from listener distance (`ADR-010`); per-listener `Player` computes its own active mode count; `ADR-011` compliant.

### W170 — Compact 2D Finite-Difference Time-Domain (FDTD) Membrane & Drumhead Kernel (`16×16`)
- **Source Candidate:** `D04-24`
- **Critic Verdict:** `SALVAGE` (Merged fix: replace unstable backward-difference damping equation with Bilbao's centered-difference scheme `(1 / (1 + sigma))` for unconditional stability at $\lambda \le 0.70 < 1/\sqrt{2}$ and all $\sigma \ge 0$.)
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Computational Acoustics — Stefan Bilbao, *Numerical Sound Synthesis*)
- **Confidence:** `Big Swing (Experimental)`
- **Target Crates:** `crates/eng-audio`
- **Competing Group:** `CG-D04-A: Real-Time Impact & Fracture Synth`
- **Four-Customer Fit:** Synthesizes large tensioned membranes and hollow cavities — Siege war drums/tents, Flight fabric wings/parachutes, Road convertible roofs/subwoofer panels, Sailing taut sails struck by rain or boom.
- **Mechanism:** Run a `16×16` explicit 2D damped wave equation using Bilbao's unconditionally stable centered-difference scheme:
  $$u^{n+1}_{i,j} = \frac{1}{1+\sigma}\left[(2 - 4\lambda^2) u^n_{i,j} + \lambda^2 \left(u^n_{i+1,j} + u^n_{i-1,j} + u^n_{i,j+1} + u^n_{i,j-1}\right) - (1-\sigma) u^{n-1}_{i,j}\right]$$
  at `24 kHz` (`400` steps/tick, upsampled to `48 kHz` via `W158`) with clamped CFL number $\lambda \le 0.70 < 1/\sqrt{2}$ and $\sigma \ge 0$. Supports arbitrary spatial hit points, moving fingers/damping, and dynamic tension modulation in real time. Allocated from `W151`'s typed FDTD sub-pool (`4` grids).
- **Cost & Evidence:** `derived` — `256 cells × 8 FLOPs × 400 steps = 819.2k` FLOPs/voice/tick (`~0.028 ms` SIMD on M1 Pro P-core); `2 KiB` state (`2 × 256 × f32`).
- **ADR-010 & Guardrails:** Strictly stable for all $\sigma \ge 0$ and $\lambda \le 0.70$; deterministic fixed-grid update (`ADR-010`); pure Rust (`ADR-011`).

### W171 — Micro-Collision Chatter & Resting-Bounce Settling Synthesizer (Coins, Pebbles, Shell Casings, Shrapnel)
- **Source Candidate:** `D04-26`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (van den Doel, Kry & Pai, *FoleyAutomatic*, SIGGRAPH 2001; Cirio et al. *Micro-Impact Synthesis*, Eurographics 2016)
- **Confidence:** `Strong Bet`
- **Target Crates:** `crates/eng-audio`, `crates/eng-physics`
- **Competing Group:** `CG-D04-A: Real-Time Impact & Fracture Synth`
- **Four-Customer Fit:** Solves the `eng-physics` `PENETRATION_SLOP` / `foley.rs:9` sleep-threshold cutoff where small objects stop generating physics contacts before their audible rapid-bounce tail finishes (Siege pebbles/arrows, Flight casings/debris, Road gravel, Sailing loose hardware).
- **Mechanism:** When a small rigid body hits with restitution $e$ and normal speed $v_n$ below the physics bounce-resolution floor (`< 0.6 m/s`), trigger a deterministic analytical Zeno-bounce exciter inside its modal voice (`W160`): schedule sub-sample impulses at geometric intervals $\Delta t_k = \frac{2 v_n}{g} e^k$ with energy $e^{2k}$ until $\Delta t_k < 1.5\text{ ms}$ or amplitude $< -60\text{ dB}$, adding `±8%` deterministic jitter from surface roughness.
- **Cost & Evidence:** `derived` — `1` timer + `2` floats per settling voice (`< 0.0005 ms`/tick); eliminates `10–30` unnecessary physics wakeups per small debris piece.
- **ADR-010 & Guardrails:** Seeded deterministically from `EventId` (`ADR-010`); zero physics feedback loop; pure Rust (`ADR-011`).

---

## Section 3: Continuous Friction, Stick-Slip, Footsteps, Hooves & Tire/Track Synth (`W172–W180`)

### W172 — Dynamic LuGre Bristle Stick-Slip Friction Synthesizer (Hinges, Brakes, Rigging, Dragging)
- **Source Candidate:** `D04-27`
- **Critic Verdict:** `SALVAGE` (Merged fix: close stick-slip velocity feedback loop $v_{\text{rel}} = v_{\text{slip}} - v_{\text{mode}}$ against primary body mode velocity and use unconditionally stable implicit bristle denominator `1 + sigma_0 |v_rel| dt / g(v_rel)`.)
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Control Theory & Tribology — Canudas de Wit et al. LuGre Friction Model; Avanzini, Serafin & Rocchesso, IEEE TSAP)
- **Confidence:** `Strong Bet`
- **Target Crates:** `crates/eng-audio`
- **Competing Group:** `CG-D04-B: Continuous Surface Friction & Footstep/Tire Synth`
- **Four-Customer Fit:** Synthesizes continuous squealing brakes (Road), groaning iron hinges/drawbridges (Siege), screeching block-and-tackle/winches (Sailing), and landing-gear struts (Flight) from plain `(normal_force, slip_velocity)`.
- **Mechanism:** Couple the 1-DoF LuGre bristle model in a closed feedback loop with the primary resonant body mode velocity $v_{\text{mode}}$ so $v_{\text{rel}} = v_{\text{slip}} - v_{\text{mode}}$ (open-loop constant-$v$ LuGre relaxes monotonically to DC silence). Advance the bristle deflection at `48 kHz` using the unconditionally stable implicit update:
  $$z_{n+1} = \frac{z_n + v_{\text{rel}} \, dt}{1 + \sigma_0 |v_{\text{rel}}| \, dt / g(v_{\text{rel}})}, \quad g(v) = F_C + (F_S - F_C)e^{-(v/v_s)^2}$$
  outputting friction force $F = \sigma_0 z + \sigma_1 \dot{z} + \sigma_2 v_{\text{rel}}$ back into the `4–12` mode body resonator (`W160`). Self-excited stick-slip oscillations emerge organically at low $v_{\text{slip}}$ and transition smoothly to broadband sliding hiss at high $v_{\text{slip}}$.
- **Cost & Evidence:** `derived` — Implicit LuGre step (`16` FLOPs/sample) + `8`-mode bank (`48` FLOPs) = `64` FLOPs/sample (`~0.004 ms`/tick per friction contact on M1 Pro); `0.00 ms` when $v_{\text{slip}} = 0$.
- **ADR-010 & Guardrails:** Unconditionally stable implicit bristle update at `48 kHz`; deterministic (`ADR-010`); pure Rust (`ADR-011`).

### W173 — Power-Spectral-Density (PSD) Surface-Roughness Scrape & Rolling Synthesizer
- **Source Candidate:** `D04-28`
- **Critic Verdict:** `SURVIVE` (Codebase note merged: clamp velocity-warped cutoff $f_c \le 0.45 f_s$ (`21.6 kHz`).)
- **Provenance:** `[NEW-LITERATURE]` (van den Doel et al., *FoleyAutomatic* Fractal Contact Model; Ren et al., *Contact Audio*, SIGGRAPH 2016)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-audio`
- **Competing Group:** `CG-D04-B: Continuous Surface Friction & Footstep/Tire Synth`
- **Four-Customer Fit:** Synthesizes continuous dragging, scraping, and rolling on *any* material pair (wood-on-stone, steel-on-asphalt, barrel-on-deck, wheel-on-runway) across Siege, Flight, Road, and Sailing.
- **Mechanism:** Model micro-asperity contact excitation as $1/f^\beta$ fractal noise (synthesized via a `3`-pole Voss-McCartney / pinking filter cascade on `synth::random` SplitMix64 PRNG) whose cutoff frequency scales linearly with tangential speed $f_c = \min(0.45 f_s,\; v / \lambda_{\text{asperity}})$ and amplitude scales with $F_N^{0.7} v^{0.5}$. Feed the velocity-warped roughness signal into the modal resonator of both contacting bodies (`W160`).
- **Cost & Evidence:** `derived` — `3` 1-pole filters + `1` TPT-SVF + `8` modes = `~70` FLOPs/sample (`~0.0045 ms`/tick per rolling/scraping contact).
- **ADR-010 & Guardrails:** Deterministic `synth::random` PRNG + physics `(F_N, v)` inputs (`ADR-010`); solves `eng-audio/README.md:24` note that "Rolling and lying still are silent"; pure Rust (`ADR-011`).

### W174 — Real-Time Granular Impact-Cloud Synthesizer for Loose Media (Gravel, Snow, Sand, Dry Leaves)
- **Source Candidate:** `D04-29`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (Fontana & Bresin, *Physics-Based Sound Synthesis of Walking on Aggregate Grounds*, IEEE TASLP; Nordahl et al. *Footstep Synthesis*, AES)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-audio`
- **Competing Group:** `CG-D04-B: Continuous Surface Friction & Footstep/Tire Synth`
- **Four-Customer Fit:** Replaces hundreds of surface-specific `.wav` files for footsteps, hooves, tires, tracks, and sliding bodies on gravel, snow, shingle beaches, sand, and forest litter across all four customers.
- **Mechanism:** Drive a Poisson micro-grain emitter with instantaneous rate $\lambda(t) = k_{\text{mat}} F_N(t) v_{\text{crush}}(t)$ (`50–2500` grains/sec). Each grain spawns a `0.5–4 ms` damped 2-pole resonant grainlet (allocated from a tiny `16`-grain ring pool per voice) whose center frequency follows the material's grain-size distribution (`gravel: 1.2–6 kHz`, `fresh snow: 400–2200 Hz`, `dry leaves: 2.5–9 kHz` bandpass noise burst), naturally producing continuous crunch under weight transfer.
- **Cost & Evidence:** `derived` — `16` active grainlets × `8` FLOPs/sample = `128` FLOPs/sample (`~0.008 ms`/tick per active foot/wheel); `512 B` state/voice.
- **ADR-010 & Guardrails:** Deterministic Poisson inter-arrival times via `synth::random` SplitMix64; zero `.wav` memory; pure Rust (`ADR-011`).

### W175 — Biomechanical Ground-Reaction-Force (GRF) Two-Peak Footstep & Hoof Synthesizer
- **Source Candidate:** `D04-30`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Biomechanics & Foley Acoustics — Winter *Biomechanics of Human Movement*; Farnell *Designing Sound*)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-audio`
- **Competing Group:** `CG-D04-B: Continuous Surface Friction & Footstep/Tire Synth`
- **Four-Customer Fit:** Synthesizes continuous, gait-accurate walking, running, sneaking, limping, and hoofbeats for Siege armies/cavalry, Road pedestrians, Sailing crew on pitching decks, and Flight tarmac crew.
- **Mechanism:** Instead of triggering a single static one-shot WAV per stride (`bank.rs:31`), drive surface synthesizers (`W160` solid, `W174` granular, `W176` wet/mud) with an analytical double-humped vertical GRF envelope $F_z(\phi)$ (heel-strike peak at $\phi = 0.15$, mid-stance trough, toe-off push at $\phi = 0.75$) and shear force $F_x(\phi)$ parameterized by speed, body mass, footwear hardness, and slope. Running seamlessly collapses the double peak into a single high-impulse forefoot strike.
- **Cost & Evidence:** `derived` — `12` FLOPs per `16`-sample sub-block (`< 0.0001 ms`/tick per walker) feeding existing surface synth; eliminates `N_surfaces × N_gaits × N_variants` WAV matrices.
- **ADR-010 & Guardrails:** Phase $\phi$ integrates deterministically from stride distance (`DT = 1/60`, `ADR-010`); pure Rust (`ADR-011`).

### W176 — Wet-Surface Suction, Squelch & Puddle-Splash Formant Synthesizer (Mud, Wet Cobbles, Deck Wash)
- **Source Candidate:** `D04-31`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]` (wetness-coupled surface formant & spray pipeline)
- **Confidence:** `Strong Bet`
- **Target Crates:** `crates/eng-audio`
- **Competing Group:** `CG-D04-B: Continuous Surface Friction & Footstep/Tire Synth`
- **Four-Customer Fit:** Couples via plain wetness scalars to rain/coastal tide so every footstep, hoof, or tire automatically transitions from dry to damp to muddy squelch across Siege, Flight, Road, and Sailing.
- **Mechanism:** On foot/tire lift-off (negative $\dot{F}_z$) when surface wetness $w > 0.2$, trigger a swept `2`-formant TPT-SVF resonator (`F1: 250→900 Hz`, `F2: 800→2600 Hz` upward chirp over `30–90 ms`, `Q = 5–12`) excited by a short burst of impulsive cavitation pops (`W189`) and filtered pink noise. On press-down, blend in a high-passed `2–10 kHz` water-film spray burst scaled by $w \cdot v^2$.
- **Cost & Evidence:** `derived` — `2` TPT-SVF filters + `1` bubble exciter = `36` FLOPs/sample (`~0.002 ms`/tick per wet contact); `0.00 ms` when `wetness < 0.05`.
- **ADR-010 & Guardrails:** Purely parameterized by wetness scalar `w ∈ [0, 1]` and vertical velocity (`ADR-010`); zero WAVs; `ADR-011` compliant.

### W177 — Tire-Road Acoustic Synthesizer (Tread-Block Pitch Impact, Air-Pumping & Toroidal Cavity Resonance)
- **Source Candidate:** `D04-32`
- **Critic Verdict:** `SALVAGE` (Merged fix: use band-limited raised-cosine tread pulse (`>= 3` samples) to avoid Nyquist aliasing at highway speeds; keep API generic with `RollerContact { omega, load, slip, roughness }` inputs.)
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Automotive NVH Acoustics — Sandberg & Ejsmont, *Tyre/Road Noise Reference Book*)
- **Confidence:** `Strong Bet`
- **Target Crates:** `crates/eng-audio`
- **Competing Group:** `CG-D04-B: Continuous Surface Friction & Footstep/Tire Synth`
- **Four-Customer Fit:** Primary continuous wheel synthesizer for Road vehicles, Flight aircraft landing-gear rollout, and Siege wheeled wagons/artillery on any road/terrain material.
- **Mechanism:** Driven by a generic `RollerContact { omega, load, slip, roughness }` struct, combine three physical components: (1) a band-limited raised-cosine tread-block impact pulse train (pulse width `>= 3` samples, preventing Nyquist aliasing at highway speeds) at $f_{\text{tread}} = N_{\text{blocks}} \omega / 2\pi$ with randomized pitch-sequence jitter (modeling anti-whine tread pitch variation), (2) horn-amplified air-pumping broadband noise (`800–4000 Hz`, $\propto v^{3.5}$), and (3) a `210–250 Hz` high-Q (`Q = 15`) toroidal air-cavity resonance excited by road bumps.
- **Cost & Evidence:** `derived` — `1` phase accumulator + `3` TPT-SVF filters = `~45` FLOPs/sample (`~0.003 ms`/tick per wheel; `0.012 ms` for a 4-wheel vehicle).
- **ADR-010 & Guardrails:** Deterministic phase integration from generic `RollerContact.omega` (`DT = 1/60`, `ADR-010`); zero game-specific names (`AGENTS.md` Rule 3); `0.00 ms` when parked; pure Rust (`ADR-011`).

### W178 — Parametric Bowed/Rubbed Stick-Slip Waveguide for Metallic Groans & Ship Hull/Dock Fenders
- **Source Candidate:** `D04-35`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Bowed-String Musical Acoustics — McIntyre, Schumacher & Woodhouse, *On the Oscillations of Musical Instruments*, JASA 1983)
- **Confidence:** `Strong Bet`
- **Target Crates:** `crates/eng-audio`
- **Competing Group:** `CG-D04-B: Continuous Surface Friction & Footstep/Tire Synth`
- **Four-Customer Fit:** Synthesizes eerie, resonant low-frequency metallic groans (Sailing hulls against docks, Siege portcullis chains/iron gates, Road metal-on-metal guardrail scrapes, Flight stressed fuselage struts).
- **Mechanism:** Couple a `1`-loop digital waveguide (`W157`, round-trip delay set to fundamental $1/f_0$) to a memoryless Friedlander/Smith bow-friction reflection function $v_{\text{rel}} = v_{\text{slip}} - v_{\text{string}}$ with hysteretic stick-slip curve. Produces rich sub-harmonic and Helmholtz-motion timber/metal groans that naturally lock to body pitch and break into chaotic raucousness under excessive normal force.
- **Cost & Evidence:** `derived` — `1` delay line (`4 KiB` from `W151` sub-pool) + `1` reflection table/rational curve + `1` loop LPF = `~25` FLOPs/sample (`~0.0015 ms`/tick per voice).
- **ADR-010 & Guardrails:** Passive scattering junction guarantees BIBO stability; deterministic (`ADR-010`); pure Rust (`ADR-011`).

### W179 — Hybrid Granular-Concatenative Micro-Loop Scrubbing for Ultra-Complex Surfaces (Deep Mud, Brushwood)
- **Source Candidate:** `D04-36`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (Schwarz, *Corpus-Based Concatenative Synthesis*, IEEE Signal Processing Magazine; DAFx 2018 Real-Time Foley Granulation)
- **Confidence:** `Strong Bet`
- **Target Crates:** `crates/eng-audio`
- **Competing Group:** `CG-D04-B: Continuous Surface Friction & Footstep/Tire Synth`
- **Four-Customer Fit:** Fallback for organic multi-component ground textures (thick underbrush, snow-crust over mud, debris piles) across Siege, Road off-roading, Sailing tidal flats, and Flight crash sites using tiny `12–48 KiB` grain tables.
- **Mechanism:** Store a single `0.5 s` (`24k`-sample) micro-texture buffer per complex surface class (`48 KiB` PCM / `12 KiB` ADPCM) indexed by a 16-bin spectral-flux/energy descriptor table. At runtime, scrub overlapping Hann-windowed `15–40 ms` grains (`2–4` simultaneous grains) selected by matching instantaneous `(normal_force, slip_speed)` to the descriptor table, eliminating audible looping.
- **Cost & Evidence:** `derived` — `4` grains × Catmull-Rom read (`10` FLOPs) + Hann window (`3` FLOPs) = `52` FLOPs/sample (`~0.003 ms`/tick per voice); `12–48 KiB` per surface.
- **ADR-010 & Guardrails:** Grain selection seeded deterministically from `synth::random` (`ADR-010`); pure Rust (`ADR-011`).

### W180 — Crowd & Formation Footstep/Hoof Statistical-Density Continuum Synthesizer
- **Source Candidate:** `D04-38`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[PRIOR-EVOLVED]` (pairs with Round 2 `M206`/`M235` 3-tier crowd LOD / Eulerian continuum crowds)
- **Confidence:** `Strong Bet`
- **Target Crates:** `crates/eng-audio`
- **Competing Group:** `None`
- **Four-Customer Fit:** Synthesizes `1,000` marching soldiers/cavalry (Siege), dense pedestrian plazas (Road), boarding crews (Sailing), or wildlife herds (Flight) using `1–2` voices instead of saturating the `32`-voice mixer.
- **Mechanism:** Aggregate distant Tier-2/Tier-3 crowd cells into plain `(density_per_m2, mean_speed, cadence_coherence, surface_material)` scalars and drive a single stereo stochastic-envelope modulator: `coherence ∈ [0,1]` controls an LFO cadence pulse (synchronized march vs. chaotic crowd), modulating a Poisson granular impact cloud (`W174`) and a low-pass ground-thump resonator (`40–140 Hz`) whose gain scales as $\sqrt{N}$ (incoherent power sum) to $N^{0.75}$ (partially coherent march).
- **Cost & Evidence:** `derived` — `1` continuum voice replaces `100+` individual footstep voices: `~90` FLOPs/sample (`0.005 ms`/tick total) vs. `> 2.5 ms` individual.
- **ADR-010 & Guardrails:** Purely parameterized by deterministic crowd density fields (`ADR-010`); zero game-specific names; `ADR-011` compliant.

---

## Section 4: Aeroacoustics, Wind, Cloth/Membranes & Foliage Rustle (`W181–W188`)

### W181 — Aeolian Vortex-Shedding Cylinder-Tone Synthesizer (Rigging, Cables, Struts, Antennas, Arrows)
- **Source Candidate:** `D04-40`
- **Critic Verdict:** `SALVAGE` (Merged fix: mute Strouhal harmonics above `0.45 f_s` (`21.6 kHz`) and pass local wind speed + turbulence as plain inputs with no `eng-env` dependency; optional tensioned-cable lock-in folds in from killed `D04-46`.)
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Aeroacoustics — Strouhal 1878; Curle 1955; Dobashi et al., *Real-Time Rendering of Aerodynamic Sound*, SIGGRAPH 2003)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-audio`
- **Competing Group:** `CG-D04-C: Wind/Cloth/Aeroacoustic Synth`
- **Four-Customer Fit:** Synthesizes howling ship shrouds/stays (Sailing), whistling wing struts/projectiles (Flight/Siege), and singing bridge cables/car antennas (Road) from plain `(wind_speed, turbulence, cylinder_diameter, length)` inputs.
- **Mechanism:** Compute Strouhal vortex-shedding frequency $f_s = \text{St} \cdot v_\perp / D$ ($\text{St} \approx 0.20$ for subcritical Re) and dipole acoustic amplitude $A \propto L \cdot D \cdot v_\perp^3$ (Curle $v^6$ power law). Drive a narrowband TPT-SVF resonant filter (`Q = 18–45`) plus `2nd` and `3rd` harmonics (`2f_s, 3f_s`, attenuated `-12/-22 dB`), muting any harmonic with $k f_s > 0.45 \cdot \text{RATE}$ (`21.6 kHz`), excited by deterministic pink noise modulated by local gust turbulence. For hero tensioned rigging/stays, this exciter can optionally feed a `W196` taut-cable waveguide for tension-dependent harmonic lock-in.
- **Cost & Evidence:** `derived` — `3` TPT-SVF filters + `1` SplitMix64 PRNG = `36` FLOPs/sample (`~0.002 ms`/tick per cable/strut group); `0.00 ms` when $v_\perp < 2\text{ m/s}$.
- **ADR-010 & Guardrails:** Deterministic from plain `(wind_speed, turbulence)` inputs + `synth::random` PRNG (no `eng-env` dep in `eng-audio`); extends `weather.rs:35` beyond global ambient wind to localized 3D emitters; pure Rust (`ADR-011`).

### W182 — Cloth, Sail & Flag Luffing, Flutter & Whip-Crack Impulse Synthesizer
- **Source Candidate:** `D04-41`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (An, James & Marschner, *Motion-Driven Concatenative Synthesis of Cloth Sounds*, SIGGRAPH 2012; Wang et al. *Aerodynamic Sound of Flags & Sails*, IEEE TVCG 2018)
- **Confidence:** `Strong Bet`
- **Target Crates:** `crates/eng-audio`
- **Competing Group:** `CG-D04-C: Wind/Cloth/Aeroacoustic Synth`
- **Four-Customer Fit:** Gives visceral acoustic life to luffing sails/pennants (Sailing), snapping banners/tents (Siege), parachutes/canopies (Flight), and truck tarps (Road) without gigabytes of cloth loops.
- **Mechanism:** Parameterize by `(relative_wind_speed, angle_of_attack, tension, fabric_area, areal_density)`. Combine: (1) a low-frequency flutter-wave modulator ($f_{\text{flut}} \propto v / L_{\text{chord}}$) driving a `2`-pole broadband `80–600 Hz` canvas rumble, (2) sharp bipolar snap impulses (`1–4 ms` raised-cosine derivative + `400–3500 Hz` damped noise burst) triggered whenever simulated/analytic trailing-edge curvature crosses a whip threshold, and (3) high-frequency fabric-rub hiss (`2–8 kHz`) proportional to flutter amplitude.
- **Cost & Evidence:** `derived` — `2` TPT-SVF filters + whip-impulse generator = `~42` FLOPs/sample (`~0.0025 ms`/tick per sail/banner); `0.00 ms` when slack/calm.
- **ADR-010 & Guardrails:** Driven by plain `(speed, tension, area, flutter_rate)` scalars (`AGENTS.md` Rule 3, `ADR-010`); pure Rust (`ADR-011`).

### W183 — Curle Dipole Trailing-Edge & Airfoil/Blade Whoosh Synthesizer (Wings, Swings, Projectiles)
- **Source Candidate:** `D04-42`
- **Critic Verdict:** `SALVAGE` (Merged fix: explicitly specify linear pressure amplitude scaling $A \propto v^{2.5} \cos(\theta/2)$ from dipole intensity $I \propto v^5$ and clamp peak frequency $f_p \le 0.45 f_s$.)
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Aeroacoustics — Ffowcs Williams & Hall 1970 Trailing-Edge Scattering; Brooks, Pope & Marcolini NASA RP-1218)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-audio`
- **Competing Group:** `CG-D04-C: Wind/Cloth/Aeroacoustic Synth`
- **Four-Customer Fit:** Synthesizes clean aerodynamic whooshes for swinging weapons/projectiles (Siege), gliding wings/dive-brakes (Flight), passing vehicles (Road), and swinging spars/booms (Sailing).
- **Mechanism:** Compute trailing-edge scattering peak frequency $f_p = \min(0.45 f_s,\; 0.02 \cdot v / \delta^*)$ (boundary-layer thickness $\delta^* \propto c \cdot \text{Re}^{-1/5}$) and linear pressure amplitude $A \propto v^{2.5} |\cos(\theta/2)|$ (derived from dipole acoustic intensity $I \propto v^5 \cos^2(\theta/2)$, avoiding limiter clipping). Filter deterministic white noise through a pair of dual-shelf + resonant TPT-SVF bandpass filters whose center frequency and gain track instantaneous tip velocity $v(t)$ over each `16`-sample sub-block.
- **Cost & Evidence:** `derived` — `2` TPT-SVF filters + `1` SplitMix64 PRNG = `26` FLOPs/sample (`~0.0015 ms`/tick per moving blade/wing); `0.00 ms` below `3 m/s`.
- **ADR-010 & Guardrails:** Purely kinematic `(v, chord, angle)` inputs (`ADR-010`); zero WAVs; pure Rust (`ADR-011`).

### W184 — Rossiter Cavity-Flow Resonance Synthesizer (Open Windows, Cockpits, Canyons, Gunports, Hatches)
- **Source Candidate:** `D04-43`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Fluid Dynamics & Aeroacoustics — Rossiter 1964 Feedback-Loop Cavity Modes)
- **Confidence:** `Strong Bet`
- **Target Crates:** `crates/eng-audio`
- **Competing Group:** `CG-D04-C: Wind/Cloth/Aeroacoustic Synth`
- **Four-Customer Fit:** Produces authentic low-frequency buffeting/whistling over open car windows/sunroofs (Road), open bomb-bays/cockpits (Flight), castle embrasures/canyons (Siege), and deck hatches/gunports (Sailing).
- **Mechanism:** Compute Rossiter modal frequencies $f_m = \frac{U}{L} \frac{m - \gamma}{M + 1/\kappa}$ ($m = 1, 2, 3$, $\kappa \approx 0.57$, $\gamma \approx 0.25$, clamped $\le 0.45 f_s$) from grazing flow speed $U$, cavity length $L$, and Mach number $M$. Excite a `3`-mode TPT-SVF resonator bank (`Q = 6..20`, plus sub-`35 Hz` Helmholtz throb for large openings) with grazing shear-layer turbulence noise, crossfading smoothly with opening aperture ratio `open ∈ [0, 1]`.
- **Cost & Evidence:** `derived` — `3` TPT-SVF filters = `30` FLOPs/sample (`~0.002 ms`/tick per open cavity); `0.00 ms` when closed or $U < 4\text{ m/s}$.
- **ADR-010 & Guardrails:** Deterministic from `(U, L, open)` (`ADR-010`); pure Rust (`ADR-011`).

### W185 — Turbulent Boundary-Layer (TBL) Wind-Rush & Gust-Envelope Upgrade for `weather.rs`
- **Source Candidate:** `D04-44`
- **Critic Verdict:** `SALVAGE` (Merged fix: correct `LowPass` description to 2-stage 12 dB/oct; pass turbulence intensity as an optional field on `eng_audio::Weather` with no `eng-env` dep; clarify `0.29 ms` is cloud-core `measured`.)
- **Provenance:** `[PRIOR-EVOLVED]` (advances `crates/eng-audio/src/weather.rs` and `E497` LPC wind)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-audio`
- **Competing Group:** `CG-D04-C: Wind/Cloth/Aeroacoustic Synth`
- **Four-Customer Fit:** Replaces the flat 2-stage `12 dB/oct` `LowPass` hiss in `weather.rs:90` with realistic swirling, binaurally decorrelated wind gusts across open plains (Siege), high-altitude canopies (Flight), highways (Road), and open seas (Sailing).
- **Mechanism:** Replace the single `LowPass([f64; 2])` in `weather.rs` with a `3`-band TPT-SVF bank (`W154`: sub-rumble `30–120 Hz`, mid howl `180–900 Hz`, high shear `1.5–6 kHz`) modulated by a `2`-channel slow Ornstein-Uhlenbeck gust process driven by an optional `turbulence: f32` field on `eng_audio::Weather` (`lib.rs:70`). Dynamically shift inter-ear correlation from `0.5` (diffuse) to `0.15` (gust sweeping past head) with slight opposing L/R formant offsets (`±12%`) for organic spatial swirl.
- **Cost & Evidence:** `derived` — `6` TPT-SVF filters (`2` ears × `3` bands) = `60` FLOPs/sample (`~0.004 ms`/tick on M1 Pro, negligible vs. `0.29 ms` cloud-core `measured` `eng-audio` baseline in `crates/eng-audio/README.md:51`).
- **ADR-010 & Guardrails:** Drop-in deterministic replacement inside `weather.rs::Endless` using plain `Weather` struct (no `eng-env` dep in `eng-audio`; `ADR-010`, `ADR-011`).

### W186 — Foliage Canopy Leaf-Rustle & Branch-Creak Spectral-Texture Synthesizer
- **Source Candidate:** `D04-45`
- **Critic Verdict:** `SURVIVE` (Codebase note merged: driven by plain `(wind_speed, canopy_density, leaf_type)` inputs with no `eng-env` dep in `eng-audio`.)
- **Provenance:** `[NEW-LITERATURE]` (Selfridge, Moffat & Reiss, *Physically Derived Sound Synthesis Model of Wind in Trees*, AES/CMMR 2017–2018)
- **Confidence:** `Strong Bet`
- **Target Crates:** `crates/eng-audio`
- **Competing Group:** `CG-D04-C: Wind/Cloth/Aeroacoustic Synth`
- **Four-Customer Fit:** Turns `D03` forests, hedgerows, reed beds, and tall grass into living wind-responsive soundscapes for Siege forests, Road tree-lined lanes, Sailing coastal palms/pines, and Flight low-level tree skimming.
- **Mechanism:** Synthesize foliage wind from plain `(wind_speed, canopy_density, leaf_type)` inputs using two layers: (1) a Poisson velvet-noise leaf-collision cloud filtered through a leaf-species formant pair (`broadleaf: 1.8 & 5.2 kHz`, `pine needles: 3.2 & 8.5 kHz`, `dry grass: 4.0 & 10.0 kHz`) with amplitude $\propto v^{2.5}$ and slow gust-wave amplitude modulation (`0.3–1.8 Hz` traveling across the canopy), plus (2) occasional low-rate wood creaks (`W166`) when $v > 8\text{ m/s}$.
- **Cost & Evidence:** `derived` — `2` TPT-SVF formants + velvet-noise density generator = `~34` FLOPs/sample (`~0.002 ms`/tick per canopy zone); `0.00 ms` in treeless scenes.
- **ADR-010 & Guardrails:** Driven by plain `(wind, density, leaf_type)` scalars (no `eng-env` dep in `eng-audio`; `ADR-010`); pure Rust (`ADR-011`).

### W187 — Rotating Blade-Passing Harmonic & Broadband Vortex Synthesizer (Propellers, Rotors, Turbines, Windmills)
- **Source Candidate:** `D04-47`
- **Critic Verdict:** `SALVAGE` (Merged fix: zero out harmonics with $k \cdot \text{BPF} > 0.45 f_s$ (`21.6 kHz`) to prevent high-RPM turbine/turbofan aliasing.)
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Rotorcraft & Turbomachinery Aeroacoustics — Gutin 1936; Ffowcs Williams–Hawkings Loading/Thickness Noise)
- **Confidence:** `Strong Bet`
- **Target Crates:** `crates/eng-audio`
- **Competing Group:** `CG-D04-C: Wind/Cloth/Aeroacoustic Synth`
- **Four-Customer Fit:** Synthesizes continuous, RPM- and thrust-accurate propellers, helicopter rotors, jet fans (Flight), radiator fans/turbos (Road), windmills (Siege), and deck vents (Sailing) without pitch-shifted WAV artifacts.
- **Mechanism:** Drive a phase accumulator at Blade-Passing Frequency $\text{BPF} = N_b \cdot \text{RPM} / 60$ generating up to `6` analytical thickness/loading harmonics — smoothly muting any harmonic with $k \cdot \text{BPF} > 0.45 \cdot \text{RATE}$ (`21.6 kHz`) to eliminate high-RPM turbine aliasing — with phase-locked blade-vortex interaction "slap" pulse when tip Mach $M_t > 0.55$ or descent angle enters vortex ring state, summed with a BPF-amplitude-modulated broadband trailing-edge noise floor (`W183`) scaled by thrust load.
- **Cost & Evidence:** `derived` — `6` Chebyshev/phasor harmonics (`36` FLOPs) + `1` modulated noise band (`18` FLOPs) = `54` FLOPs/sample (`~0.0035 ms`/tick per rotor).
- **ADR-010 & Guardrails:** Deterministic from `(rpm, blades, thrust, tip_mach)` (`ADR-010`); Nyquist-guarded harmonic muting; pure Rust (`ADR-011`).

### W188 — Distance-Dependent Atmospheric Dispersion & Nonlinear Steepening for Distant Thunder & Blasts
- **Source Candidate:** `D04-50`
- **Critic Verdict:** `SALVAGE` (Merged fix: replace broken `16`-tap `4 s` delay line (`768 KiB` RAM + `4 Hz` flutter echoes) with a zero-buffer time-stretched procedural velvet-impulse exciter (`T_roll ∝ sqrt(d)`) feeding a `2`-band ISO-9613 TPT-SVF, taking `(distance, temperature_c, humidity)` as plain scalars.)
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Atmospheric Acoustics — Bass et al. ISO 9613-1 Molecular Relaxation & Burgers Equation Shock Stretching)
- **Confidence:** `Strong Bet`
- **Target Crates:** `crates/eng-audio`
- **Competing Group:** `None`
- **Four-Customer Fit:** Transforms a single short procedural blast/lightning impulse into an authentic distant rolling rumble across kilometers for Siege artillery, Flight sonic booms/storms, Road distant crashes, and Sailing naval broadsides/thunderstorms.
- **Mechanism:** Drive a zero-buffer procedural velvet-impulse exciter (`synth::random` sparse bipolar impulses with exponentially decaying envelope and channel-length roll duration $T_{\text{roll}} = (L_{\text{ch}} / c)\sin\theta_{\text{view}} + 0.02\sqrt{d/10}$ (where a `1.4–3 km` lightning channel naturally spans `4–9 s` of arrival time at `c = 343 m/s`, plus `~0.35 s` atmospheric dispersion at `3 km`) without `4 Hz` discrete flutter echoes or multi-hundred-KiB delay RAM) summed with a distance-stretched Friedlander onset (`W199`), filtered through a `2`-band ISO 9613-1 frequency-dependent air-absorption TPT-SVF parameterized by plain `(distance, temperature_c, humidity)` scalars.
- **Cost & Evidence:** `derived` — Zero delay buffer (`64 B` voice state vs. `768 KiB` naive delay); `1` velvet-impulse step + `2` TPT-SVF filters = `~32` FLOPs/sample (`~0.002 ms`/tick per distant blast).
- **ADR-010 & Guardrails:** Deterministic from plain `(distance, temperature_c, humidity, seed)` inputs (no `eng-env` dep in `eng-audio`; `ADR-010`, `ADR-011`).

---

## Section 5: Hydroacoustics, Fluid Splash, Surf, Rain & Fire/Combustion (`W189–W193`)

### W189 — Minnaert Oscillating Air-Bubble Population Synthesizer (Streams, Splashes, Pouring, Wakes)
- **Source Candidate:** `D04-51`
- **Critic Verdict:** `SURVIVE` (Codebase note merged: pass fluid entrainment rate as plain scalar with no `eng-ocean` dep in `eng-audio`.)
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Hydroacoustics — Marcel Minnaert 1933; van den Doel, *Physically Based Models for Liquid Sounds*, ACM TAP 2005)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-audio`
- **Competing Group:** `None`
- **Four-Customer Fit:** Synthesizes unmistakable liquid identity — brooks, fountain pouring, ship bow-wake fizz (Sailing), puddles/rain gutters (Road/Siege), and seaplane/ditching splashes (Flight) — from zero `.wav` files.
- **Mechanism:** Spawn damped chirping sinusoids from a `32`-bubble ring pool inside a `SynthVoice`, each with radius $r \in [0.4, 8]\text{ mm}$, initial Minnaert frequency $f_0 = 3.26 / r$ (`400–8000 Hz`), damping $\delta = 0.043 f_0 + 0.0014 f_0^{3/2}$, and upward rising-bubble pitch chirp $f(t) = f_0 (1 + \xi t)$ (`ξ ≈ 0.1–0.3`). Bubble spawn rate $\lambda$ and radius distribution are driven directly by a plain fluid-energy/entrainment scalar.
- **Cost & Evidence:** `derived` — `32` bubbles × `7` FLOPs/sample = `224` FLOPs/sample (`~0.014 ms`/tick per active liquid source); `768 B` state.
- **ADR-010 & Guardrails:** Deterministic `synth::random` radius/rate sampling (`ADR-010`); no `eng-ocean` dep in `eng-audio`; pure Rust (`ADR-011`); `0.00 ms` away from water.

### W190 — Material-Specific Rain-Impact Transfer Bank (Tin Roof, Canvas, Timber Deck, Glass, Foliage, Water)
- **Source Candidate:** `D04-53`
- **Critic Verdict:** `SALVAGE` (Merged fix: extend `Space` trait in `space.rs:7-12` with backwards-compatible default `covered_hits(&self, listener: DVec3) -> [Option<BodyId>; 5]` implemented by `Physical` using the exact same `5` rays (`0` extra raycasts), mapped through `Foley`; no `eng-env` dep.)
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-audio`
- **Competing Group:** `None`
- **Four-Customer Fit:** Eliminates uniform "static hiss" rain (`weather.rs:92`) so rain drumming on a Sailing canvas/oak deck, Flight cockpit canopy, Road car roof/windshield, or Siege tent/stone courtyard immediately conveys the material overhead.
- **Mechanism:** Add a backwards-compatible default method `Space::covered_hits(&self, listener: DVec3) -> [Option<BodyId>; 5]` to `crates/eng-audio/src/space.rs:7-12` (returning `[None; 5]` by default, and populated by `Physical` from the exact same `5` upward rays it already casts — `0` extra raycasts). Map the returned `BodyId`s through `Foley`'s material table to weight `4` blendable rain-surface channels inside `weather.rs::Endless`, each using a `2`-filter TPT-SVF spectral transfer + discrete droplet-ping Poisson layer (`glass/metal: resonant 1.5–7 kHz pings`; `canvas: taut 200–900 Hz thumps`; `foliage: soft 3–9 kHz scatter`; `water: W189 bubble shimmer`).
- **Cost & Evidence:** `derived` — `4` channels × `2` TPT-SVF (`80` FLOPs) + `8` active raindrop pings (`48` FLOPs) = `128` FLOPs/sample (`~0.008 ms`/tick total); `0` extra raycasts; `0.00 ms` when `rain == 0`.
- **ADR-010 & Guardrails:** Reuses existing `space.rs` `5`-ray probe (`0` extra physics queries); driven by plain `eng_audio::Weather` (no `eng-env` dep); deterministic (`ADR-010`, `ADR-011`).

### W191 — Coastal Surf & Plunging-Breaker Multi-Stage Wave Synthesizer
- **Source Candidate:** `D04-54`
- **Critic Verdict:** `SURVIVE` (Codebase note merged: pass breaker phase and energy as plain struct with no `eng-ocean` dep in `eng-audio`; distinct from `E497` LPC surf.)
- **Provenance:** `[PRIOR-EVOLVED]` (advances `E497` LPC surf with phase-locked breaker stages coupled via plain wave-phase inputs)
- **Confidence:** `Strong Bet`
- **Target Crates:** `crates/eng-audio`
- **Competing Group:** `None`
- **Four-Customer Fit:** Synthesizes rhythmic, non-looping coastal surf for Sailing approaches/beaches, Flight coastal flyovers, Road coastal highways, and Siege amphibious landings driven by actual wave height $H_s$ and breaker phase.
- **Mechanism:** Drive `3` synchronized sub-stages from a plain `(wave_phase, breaker_energy, beach_roughness)` struct: (1) plunging impact sub-thump (`35–110 Hz` damped low-pass impulse as crest collapses), (2) rolling bore broadband foam roar (`150–4000 Hz` swept TPT-SVF noise following the crest velocity), and (3) receding backwash shingle/fizz (`2–10 kHz` high-passed bubble fizz + optional `W174` pebble roll on rocky beaches).
- **Cost & Evidence:** `derived` — `4` TPT-SVF filters + `1` phase envelope = `~55` FLOPs/sample (`~0.0035 ms`/tick per coastal sector); `0.00 ms` inland.
- **ADR-010 & Guardrails:** Phase-locked to deterministic wave inputs passed as plain scalars (no `eng-ocean` dep in `eng-audio`; `ADR-010`, `ADR-011`).

### W192 — Hull-Slam, Bow-Spray & Hydroplaning Water-Sheet Synthesizer
- **Source Candidate:** `D04-55`
- **Critic Verdict:** `SURVIVE` (Codebase note merged: driven by plain `(v_rel, wetted_area_rate, slam_impulse)` scalars with no `eng-ocean` dep in `eng-audio`.)
- **Provenance:** `[NEW-ARCHITECTURE]` (wetted-area velocity to spray/slam synth bridge)
- **Confidence:** `Strong Bet`
- **Target Crates:** `crates/eng-audio`
- **Competing Group:** `None`
- **Four-Customer Fit:** Synthesizes continuous Sailing bow-wave hiss and pitch-slam thuds, Road tire hydroplaning sheets, Flight floatplane takeoff spray, and Siege wading/ford splashes from relative body-water velocity.
- **Mechanism:** Driven by plain `(v_rel, wetted_area_rate, slam_impulse)` scalars: (1) steady bow-spray / hydroplane sheet noise (`500–9000 Hz` dual-bandpass noise, gain $\propto \dot{A}_w v_{\text{rel}}^{2.2}$, pitch tracking $v_{\text{rel}}$) blended with `W189` wake bubbles, and (2) sudden hull-slam low-frequency pressure impulse (`45–160 Hz` damped thud + `W166` hull timber shudder) triggered when `slam_impulse` spikes on wave-crest impact.
- **Cost & Evidence:** `derived` — `3` TPT-SVF filters + slam impulse = `~40` FLOPs/sample (`~0.0025 ms`/tick per vessel/wheel); `0.00 ms` out of water.
- **ADR-010 & Guardrails:** Driven by deterministic plain scalars (no `eng-ocean` dep in `eng-audio`; `ADR-010`); pure Rust (`ADR-011`).

### W193 — Three-Layer Combustion & Fire Synthesizer (Rayleigh Roar, Pyrolysis Crackle, Turbulent Flame Hiss)
- **Source Candidate:** `D04-56`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Combustion Acoustics — Lord Rayleigh 1878 Thermoacoustic Criterion; Cetegen puffing correlation; Farnell *Designing Sound*; paired with Round 2 `M458` fire CA)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-audio`
- **Competing Group:** `None`
- **Four-Customer Fit:** Synthesizes everything from a single candle/torch to raging forest fires, burning ships (Sailing), siege conflagrations (Siege), engine/wreck fires (Road), and afterburners/crashes (Flight) from `(heat_release_kw, fuel_type, wind_speed)`.
- **Mechanism:** Combine three physically distinct combustion layers: (1) **Lapping Roar** (`30–180 Hz` bandpass noise amplitude-modulated by buoyant puffing frequency $f_{\text{puff}} \approx 1.5 / \sqrt{D_{\text{fire}}}$ Hz, scaling with `heat_release_kw`), (2) **Pyrolysis Crackle** (Poisson burst of `0.3–1.5 ms` sharp bipolar snaps + `2–8 kHz` damped woody pings driven by fuel resin/moisture content), and (3) **Turbulent Hiss** (`800–6000 Hz` shear noise amplified by local wind speed).
- **Cost & Evidence:** `derived` — `3` TPT-SVF filters + `1` Poisson crackle generator + `1` puffing LFO = `~55` FLOPs/sample (`~0.0035 ms`/tick per fire cluster); `0.00 ms` when extinguished.
- **ADR-010 & Guardrails:** Driven by deterministic `M458` fire intensity & wind (`ADR-010`); zero WAVs; pure Rust (`ADR-011`).

---

## Section 6: Mechanical, Engines, Drivetrains, Percussion & Blast Synthesis (`W194–W200`)

### W194 — Physical Four-Stroke / Two-Stroke Combustion Engine & Exhaust Waveguide Synthesizer
- **Source Candidate:** `D04-61`
- **Critic Verdict:** `SALVAGE` (Merged fix: band-limit cylinder firing pulses (`>= 4` samples) and low-pass before `tanh` soft-clipping at `12 kHz` to avoid high-RPM aliasing; allocate `8 KiB` waveguides from `W151`'s typed sub-pool.)
- **Provenance:** `[NEW-LITERATURE]` (Baldan, Lachambre & Delle Monache, *Physically Informed Car Engine Sound Synthesis*, DAFx / IEEE TASLP 2015–2017; GDC 2022 Procedural Engine Audio)
- **Confidence:** `Strong Bet`
- **Target Crates:** `crates/eng-audio`
- **Competing Group:** `None`
- **Four-Customer Fit:** Synthesizes zero-sample, infinitely variable RPM/throttle/load engines for Road cars/trucks, Flight piston aircraft, Sailing motorboats/pumps, and Siege motorized machinery without multi-gigabyte RPM-sweep WAV banks.
- **Mechanism:** Advance a crank-angle phase accumulator $\theta \in [0, 4\pi)$ at $\dot{\theta} = \text{RPM} \cdot 2\pi / 60$. Fire $N_{\text{cyl}}$ band-limited raised-cosine cylinder pressure pulses (pulse width `>= 4` samples, uneven firing intervals for V8/boxer/inline-4, amplitude & sharpness driven by `throttle` + `load`, subtle deterministic cycle-to-cycle jitter for idle lope) into a `2`-branch exhaust digital waveguide (`W157`, `8 KiB` allocated from `W151`'s typed sub-pool, pipe length sets exhaust resonance) + resonant intake TPT-SVF cavity (`W154`) + `12 kHz` pre-LPF `tanh` waveshaped backfire pop on rapid throttle lift-off.
- **Cost & Evidence:** `derived` — `1` crank phase + `2` waveguides (`8 KiB` sub-pool) + `3` TPT-SVF + `1` tanh waveshaper = `~95` FLOPs/sample (`~0.006 ms`/tick per engine; `16` traffic cars = `0.096 ms`).
- **ADR-010 & Guardrails:** Purely driven by `(rpm, throttle, load, cylinders, pipe_len)` (`ADR-010`); band-limited firing & waveshaping; pure Rust (`ADR-011`).

### W195 — Gear-Mesh FM Whine, Drivetrain Backlash & Turbocharger/Supercharger Spool Synthesizer
- **Source Candidate:** `D04-62`
- **Critic Verdict:** `SALVAGE` (Merged fix: smoothly attenuate gear-mesh FM carrier + sidebands to `0` as $f_{\text{mesh}} + 2 f_{\text{shaft}} \to 0.45 f_s$ (`21.6 kHz`) to prevent high-RPM aliasing.)
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Mechanical Vibrations & Gearbox NVH — Tooth-Mesh Frequency Modulation)
- **Confidence:** `Strong Bet`
- **Target Crates:** `crates/eng-audio`
- **Competing Group:** `None`
- **Four-Customer Fit:** Adds authentic mechanical transmission whine, straight-cut gear howl, and turbo spool to Road vehicles, Flight turboprops/gearboxes, Siege winches/capstans, and Sailing anchor windlasses.
- **Mechanism:** Synthesize gear-mesh carrier frequency $f_{\text{mesh}} = Z_{\text{teeth}} \cdot \text{RPM} / 60$ frequency-modulated at shaft speed $f_{\text{shaft}}$ (modeling eccentric pitch-circle sidebands) with amplitude proportional to transmitted torque $|\tau|$, smoothly fading the FM output to `0` as $f_{\text{mesh}} + 2 f_{\text{shaft}} \to 0.45 f_s$ (`21.6 kHz`) to prevent aliasing in fast gearboxes, plus a damped metallic clunk (`W160`) on torque sign reversal (gear lash). For forced induction, add a high-Q narrowband filtered-noise whistle (`2–14 kHz`) tracking spool RPM and a blow-off valve flutter (`18–35 Hz` AM hiss) on throttle drop.
- **Cost & Evidence:** `derived` — `2` FM phasors + `1` TPT-SVF = `~32` FLOPs/sample (`~0.002 ms`/tick per drivetrain); `0.00 ms` when idle.
- **ADR-010 & Guardrails:** Deterministic from `(rpm, torque, boost_rpm)` (`ADR-010`); Nyquist-guarded FM fadeout; pure Rust (`ADR-011`).

### W196 — Nonlinear Tension-Modulated Karplus-Strong String & Cable-Snap Waveguide
- **Source Candidate:** `D04-63`
- **Critic Verdict:** `SALVAGE` (Merged fix: mandate 4-point cubic Lagrange interpolation (`W157`, NOT 1st-order Thiran allpass) for audio-rate tension modulation and clamp modulated delay `>= 2.0` samples; supports optional Aeolian lock-in from `W181`.)
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Musical Acoustics — Karplus & Strong 1983; Tolonen, Välimäki & Karjalainen *Tension Modulation in Plucked Strings*, IEEE TSAP 2000)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-audio`
- **Competing Group:** `None`
- **Four-Customer Fit:** Synthesizes bowstrings, trebuchet ropes, snapping anchor cables/singing rigging (Sailing), arresting wires (Flight), snapping tow cables (Road), and musical/signal strings (Siege) from `(length, tension, mass_per_m, pluck_energy)`.
- **Mechanism:** Extend `W157` fractional delay waveguide using **4-point cubic Lagrange interpolation** (mandatory for artifact-free audio-rate delay modulation; Thiran allpass glitches under rapid modulation) with instantaneous amplitude-dependent delay shortening $\Delta L(n) \propto -k_{\text{nl}} y^2(n)$ clamped so total delay `>= 2.0` samples, plus a 1-pole frequency-dependent loop damping filter (`0.985–0.999`). Optionally accepts `W181` Strouhal vortex excitation for tension-sensitive Aeolian rigging lock-in; on cable failure, instantaneously halves delay length and injects a whip-crack transient (`W182`).
- **Cost & Evidence:** `derived` — `1` delay line (`4 KiB` from `W151` sub-pool) + 4-pt cubic read + `1` LPF + squaring term = `~28` FLOPs/sample (`~0.0018 ms`/tick per string/cable).
- **ADR-010 & Guardrails:** Bounded delay-modulation clamp (`>= 2.0` samples) and loop gain `< 0.999` guarantee passivity/stability; deterministic (`ADR-010`); pure Rust (`ADR-011`).

### W197 — Chain-Link, Armor-Plate & Rigging-Hardware Stochastic Clink-Cluster Synthesizer
- **Source Candidate:** `D04-64`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (Bonneel et al., *Fast Modal Sounds with Scalable Frequency-Domain Synthesis*, SIGGRAPH 2008; Zheng & James Contact Clusters)
- **Confidence:** `Strong Bet`
- **Target Crates:** `crates/eng-audio`
- **Competing Group:** `None`
- **Four-Customer Fit:** Synthesizes rattling anchor chains (Sailing), jingling mail/plate armor and portcullis chains (Siege), tow chains/loose tools (Road), and cockpit harness/ordnance latches (Flight) in a single voice.
- **Mechanism:** Drive a shared `16`-mode high-frequency metallic bank (`1.2–11 kHz`, slightly detuned inharmonic link modes) with a velocity- and acceleration-modulated Poisson micro-impact exciter (`5–120` clinks/sec) whose per-clink mode subset (`3–5` modes) and impulse strength are randomized deterministically via `synth::random`, creating rich multi-body metallic jingle without per-link physics rigid bodies.
- **Cost & Evidence:** `derived` — `16` modes (`96` FLOPs) + Poisson exciter (`8` FLOPs) = `~0.0065 ms`/tick per chain/armor actor; `0.00 ms` when still.
- **ADR-010 & Guardrails:** Deterministic from `(speed, accel, link_count)` (`ADR-010`); pure Rust (`ADR-011`).

### W198 — Hydraulic, Pneumatic & Electric Servo-Actuator Synthesizer (Brakes, Flaps, Turrets, Doors)
- **Source Candidate:** `D04-65`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]` (unified kinematic/pressure actuator audio kernel)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-audio`
- **Competing Group:** `None`
- **Four-Customer Fit:** Synthesizes air-brake dumps/EV motor whine (Road), flight-control hydraulic actuators/landing gear (Flight), heavy mechanical cranes/lifts (Siege), and powered capstans/rudder gear (Sailing).
- **Mechanism:** Pair (1) a valve-orifice pneumatic hiss (bandpass noise `1.5–10 kHz` with pressure-decay envelope $\Delta P(t) = P_0 e^{-t/\tau}$ and subtle whistle resonance) with (2) an electric/hydraulic pump whine (`2` phase-locked harmonics tracking actuator velocity + PWM carrier sideband at `2–6 kHz` for electric drives) plus start/stop mechanical relay clicks.
- **Cost & Evidence:** `derived` — `2` phasors + `1` TPT-SVF = `~28` FLOPs/sample (`~0.0018 ms`/tick per active actuator); `0.00 ms` when stationary.
- **ADR-010 & Guardrails:** Deterministic from `(actuator_vel, pressure, load)` (`ADR-010`); pure Rust (`ADR-011`).

### W199 — Friedlander Blast-Wave & Seismic Ground-Borne Rayleigh-Rumble Synthesizer
- **Source Candidate:** `D04-66`
- **Critic Verdict:** `SALVAGE` (Merged fix: ramp shock rise over `>= 3` samples (`0.06 ms`) and apply a `20 Hz` DC-blocking HPF after the Friedlander pulse because its non-zero DC integral for $b \ne 1$ pumps the `0.95` lookahead `Limiter`.)
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Explosion Physics — Friedlander 1946 Overpressure Waveform & Seismology)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `crates/eng-audio`
- **Competing Group:** `None`
- **Four-Customer Fit:** Synthesizes cannons/catapult impacts/wall collapses (Siege), broadsides/powder blasts (Sailing), heavy crashes/demolitions (Road), and ordnance/sonic events (Flight) from `(yield_joules, distance, ground_type)` without clipping or repetitive explosion WAVs.
- **Mechanism:** Generate the Friedlander overpressure pulse $p(t) = P_s (1 - t/t_+) e^{-b t/t_+}$ (positive duration $t_+ \propto Y^{1/3}$) with a band-limited `>= 3`-sample (`0.06 ms`) shock rise ramp followed immediately by a `20 Hz` DC-blocking high-pass filter (preventing the non-zero DC integral for $b \ne 1$ from pumping `Mixer`'s `0.95` lookahead `Limiter`), summed with: (1) a supersonic crackle/debris broadband burst (`400–8000 Hz`), and (2) a low-frequency seismic ground-borne Rayleigh-wave rumble (`20–95 Hz` resonant low-pass) arriving slightly earlier on rock/concrete than air-borne sound.
- **Cost & Evidence:** `derived` — `1` analytic Friedlander step + `1` DC-blocking HPF + `2` TPT-SVF filters = `~40` FLOPs/sample (`~0.0025 ms`/tick per blast); `0.00 ms` after tail.
- **ADR-010 & Guardrails:** Deterministic from `(yield_j, distance, seed)` (`ADR-010`); DC-blocked and peak-controlled before `Limiter` (`0.95`); pure Rust (`ADR-011`).

### W200 — Real-Time Frequency-Domain Overlap-Add (OLA) Modal Bank for Ultra-High-Density Impacts (`256+` Modes)
- **Source Candidate:** `D04-69`
- **Critic Verdict:** `SALVAGE` (Merged fix: add a persistent `512`-sample OLA ring buffer across `800`-sample ticks (`800 = 3 × 256 + 32`), correct real-FFT spectrum to `257` unique bins, and pair with time-domain `W160` for the first `10 ms` onset so `5.33 ms` OLA latency does not smear attacks.)
- **Provenance:** `[NEW-LITERATURE]` (Bonneel et al., *Fast Modal Sounds with Scalable Frequency-Domain Synthesis*, SIGGRAPH 2008; Ren et al. 2018)
- **Confidence:** `Big Swing (Experimental)`
- **Target Crates:** `crates/eng-audio`
- **Competing Group:** `CG-D04-A: Real-Time Impact & Fracture Synth`
- **Four-Customer Fit:** Alternative to time-domain `W160` for ultra-rich hero metallic/bell/glass structures (Siege cathedral bells, Sailing brass ship bells, Flight turbine casings, Road complex chassis) where `256–512` modes matter.
- **Mechanism:** Accumulate `256+` exponentially decaying complex modal phasors directly into `257` unique real-FFT spectral bins (`512`-point window, `256`-sample / `5.33 ms` hop, `50%` Hann overlap-add) using a `5`-bin mainlobe kernel per mode, then run a single `512`-point real inverse FFT (`libm` radix-2) per hop. Maintain a persistent `512`-sample OLA ring buffer inside the voice (allocated from `W151`'s typed sub-pool) to bridge `800`-sample simulation ticks (`800 = 3 × 256 + 32` residual samples). Pair with time-domain `W160` for the first `10 ms` impact onset, crossfading into the OLA tail so `5.33 ms` OLA hop latency never smears transient attacks.
- **Cost & Evidence:** `derived` — `256` modes × `5` bins = `1280` complex adds + `512`-pt real IFFT (`~4600` FLOPs) per `256` samples = `~28` FLOPs/sample (`~0.002 ms`/tick) vs. `1536` FLOPs/sample time-domain; `2 KiB` OLA ring buffer per voice.
- **ADR-010 & Guardrails:** Deterministic `libm` FFT + persistent OLA ring buffer aligned cleanly across `DT = 1/60` ticks (`ADR-010`); pure Rust (`ADR-011`).
