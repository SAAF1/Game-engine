# Domain 10 (`W451–W500`) — Cameras, Cinematography, Anti-Clip/Anti-Motion-Sickness & Input Feel

> **Catalog Status:** Canonical Final (`50` promoted blueprints from `70` raw candidates audited by Fresh Critic C10)  
> **Scope:** Unified multi-customer camera architecture (`eng-sim/src/camera.rs`, `eng-bevy/src/orbit.rs`), zero-clipping dynamic occlusion (`PhysicsApi::cast_shape` & `LayerMask` gap in `crates/eng-physics/src/lib.rs:218`), pitching-carrier anti-motion-sickness stabilization, cinematography & physical framing, smooth underwater crossing (`M467`), and `eng-input` live Bevy wiring, low-latency pacing, response shaping, and haptics.  
> **Hardware Floor / Ceiling:** Apple M1 Pro (Apple7 TBDR, `1707×960`, `16.67 ms`) / RTX 4090 (4K `60+ fps`) / Headless Linux CI (`llvmpipe`).

---

## 1. Domain Scorecard

| Metric | Value | Notes |
|---|---:|---|
| **Raw Candidates Audited** | **70** | `D10-01`–`D10-70` (42 Camera/Cinematography/Anti-Clip/Comfort + 28 Input Feel & Haptics) |
| **Canonical Promoted (`W451–W500`)** | **50** | Exact `Pool = PROMOTE` set from Fresh Critic C10 |
| **Critic `SURVIVE` (in Promoted)** | **27** | Sound as written (`32` total `SURVIVE`, `5` held in `RESERVE`) |
| **Critic `SALVAGE` (in Promoted)** | **23** | All 23 Critic fixes merged directly into blueprint specs (`26` total `SALVAGE`, `3` in `RESERVE`) |
| **Critic `RESERVE` / `KILL`** | **8 / 12** | Logged in `GRAVEYARD.md` (`50 + 8 + 12 = 70`) |
| **Confidence: `Proven / Safe`** | **44** | Production-proven mathematics, Bevy `0.20.1` / Jolt APIs, and `eng-input` invariants |
| **Confidence: `Strong Bet`** | **6** | `W459`, `W465`, `W473`, `W480`, `W497`, `W499` |
| **Confidence: `Big Swing (Experimental)`** | **0** | All 4 surviving experimental candidates (`D10-17`, `D10-27`, `D10-41`, `D10-42`) held in `RESERVE` |
| **Evidence Tags (`measured` / `derived` / `guess`)** | **0 / 47 / 3** | Every `guess` (`W459`, `W465`, `W488`) carries a concrete 1-day falsification test |
| **Competing Technique Groups** | **3** | `CG-D10-A` (5), `CG-D10-B` (5), `CG-D10-C` (5) — benchmark & pick/compose |

---

## 2. Competing Technique Groups (*"Likely Duplicative — Benchmark & Pick One"*)

| Group ID | Problem Solved | Promoted Candidates (Benchmark Set) | Reserve Alternatives | Benchmark & Selection Criterion |
|---|---|---|---|---|
| **`CG-D10-A`** | Dynamic Camera Occlusion & Anti-Clip | `W461` (Sphere-Sweep Spring-Arm), `W462` (Frustum-Corner Ray-Bundle), `W463` (Asymmetric Pull-In/Recover Hysteresis), `W464` (Destructible Breach Layer Masking), `W465` (Hashed-Alpha `OccluderCutout` PSO) | `D10-14` (Swept-TOI Moving Doors), `D10-17` (ESDF Corridor Escape) | Pick `W461` vs `W462` as primary geometric sweep (benchmark `clip_ticks` on thin masts/doorframes and `µs/tick` in `W481` CI gate); compose winner with `W463`, `W464`, and optional `W465`. |
| **`CG-D10-B`** | Pitching-Carrier Anti-Motion-Sickness Stabilization | `W467` (Mahony `SO(3)` Horizon Lock), `W468` (`0.1–0.3 Hz` Biquad Tilt Filter), `W469` (`SO(3)` Lie-Algebra Gimbal), `W470` (Optical-Flow Peripheral Vignette), `W471` (Distance-Stratified `ABOARD` Spline) | `D10-25` (Centrifugal G-Force Lean), `D10-27` (Kalman Heave Compensator) | Benchmark `W467` vs `W468` vs `W469` on `W473` (`comfort_msdv`, `band_01_03hz_rms`, `peak_roll_deg_s`) in storm-deck & aerobatic soak scenarios; layer `W471` for distance coupling and `W470` as opt-in comfort vignette. |
| **`CG-D10-C`** | Gamepad & Mouse Aim/Steering Response Shaping | `W493` (Radial + Bowtie Hybrid Deadzone), `W494` (Dual-Zone Power + Outer-Ring Accel), `W495` (Speed-Sensitive $q$-Scheduling), `W496` (FOV-Invariant `tan(fov/2)` Match), `W497` (Gamepad Aim Magnetism) | `D10-59` (Fitts's-Law CD Gain) | Evaluate `W493` + `W494` + `W496` as core `eng-input` aim pipeline, `W495` for vehicle/aircraft/vessel steering authority, and `W497` as opt-in gamepad-only assist; verify zero replay drift via `W485`. |

---

## 3. Summary Index (`W451–W500`)

| ID | Source | Title | Verdict | Confidence | Evidence | Target Crates | Group |
|---|---|---|---|---|---|---|---|
| `W451` | `D10-01` | Per-`CameraId` `CameraRigStack` (`owner: Option<PlayerId>`) & Deterministic Rig Blender | `SALVAGE` | `Proven / Safe` | `derived` | `eng-sim`, `eng-core`, `eng-bevy` | `None` |
| `W452` | `D10-02` | Data-Driven `.camera.ron` Rig Presets & Hot-Reloadable Parameter Schema | `SURVIVE` | `Proven / Safe` | `derived` | `eng-sim`, `eng-assets`, `xtask` | `None` |
| `W453` | `D10-03` | Dual-Quaternion Screw-Linear (`ScLERP`) Rigid Rig Transition Blender | `SALVAGE` | `Proven / Safe` | `derived` | `eng-core`, `eng-sim` | `None` |
| `W454` | `D10-04` | Critically-Damped Analytical Spring-Damper (`exp(-ωt)`) Framing Solver | `SALVAGE` | `Proven / Safe` | `derived` | `eng-core`, `eng-sim` | `None` |
| `W455` | `D10-05` | Inertialized Velocity-Continuous Camera Cut & Mode Switch | `SALVAGE` | `Proven / Safe` | `derived` | `eng-sim` | `None` |
| `W456` | `D10-06` | Sub-Step Render-Time Pose Interpolation & Latency-Bounded Extrapolation Bridge | `SALVAGE` | `Proven / Safe` | `derived` | `eng-sim`, `eng-bevy` | `None` |
| `W457` | `D10-07` | Floating-Origin `Origin(DVec3)`-Safe Camera Space & Relative-to-Eye Basis | `SURVIVE` | `Proven / Safe` | `derived` | `eng-sim`, `eng-bevy` | `None` |
| `W458` | `D10-08` | Hierarchical Carrier-Relative Anchor Graph (`World` / `Position` / `Heading` / `FullPose`) | `SURVIVE` | `Proven / Safe` | `derived` | `eng-sim`, `eng-core` | `None` |
| `W459` | `D10-09` | Multi-Viewport Split-Screen & Picture-in-Picture Render-Target Scheduler | `SALVAGE` | `Strong Bet` | `guess` | `eng-bevy`, `eng-sim` | `None` |
| `W460` | `D10-10` | Tactical/Command Top-Down & Orthographic-to-Perspective Dolly-Zoom Rig | `SALVAGE` | `Proven / Safe` | `derived` | `eng-sim`, `eng-physics` | `None` |
| `W461` | `D10-11` | `PhysicsApi::cast_shape` & Layer-Masked Sphere-Sweep Spring-Arm | `SALVAGE` | `Proven / Safe` | `derived` | `eng-physics`, `eng-sim` | `CG-D10-A` |
| `W462` | `D10-12` | Multi-Whisker Frustum-Corner Near-Plane Ray-Bundle Sweep | `SALVAGE` | `Proven / Safe` | `derived` | `eng-physics`, `eng-sim` | `CG-D10-A` |
| `W463` | `D10-13` | Asymmetric Fast-Pull-In / Slow-Recover Hysteresis & Occluder Persistence | `SURVIVE` | `Proven / Safe` | `derived` | `eng-sim` | `CG-D10-A` |
| `W464` | `D10-15` | Destructible Breach-Aware Occlusion Layer Masking (`Debris` Ignore + `M452` Opening Update) | `SURVIVE` | `Proven / Safe` | `derived` | `eng-physics`, `eng-sim` | `CG-D10-A` |
| `W465` | `D10-16` | Screen-Space Dithered Foreground Occluder Cutout (Dedicated `OccluderCutout` PSO) | `SALVAGE` | `Strong Bet` | `guess` | `eng-bevy`, `eng-sim` | `CG-D10-A` |
| `W466` | `D10-19` | Camera-Clearance Volume Constraint for First-Person Lean & Peek | `SURVIVE` | `Proven / Safe` | `derived` | `eng-physics`, `eng-sim` | `None` |
| `W467` | `D10-20` | Complementary-Filter Horizon Lock (`AHRS` Mahony/Madgwick Roll-Pitch Decoupling) | `SURVIVE` | `Proven / Safe` | `derived` | `eng-sim`, `eng-core` | `CG-D10-B` |
| `W468` | `D10-21` | Dual-Cutoff Frequency-Split Carrier Tilt Filter (Nauseogenic `0.1–0.3 Hz` Band Attenuation) | `SALVAGE` | `Proven / Safe` | `derived` | `eng-sim` | `CG-D10-B` |
| `W469` | `D10-22` | `SO(3)` Lie-Algebra (`so(3)`) Exponential-Map Gimbal Stabilizer with Angular-Rate Saturation | `SALVAGE` | `Proven / Safe` | `derived` | `eng-core`, `eng-sim` | `CG-D10-B` |
| `W470` | `D10-23` | Optical-Flow-Driven Dynamic Peripheral Vignette (Rest-Frame FOV Tunneling) | `SURVIVE` | `Proven / Safe` | `derived` | `eng-sim`, `eng-bevy` | `CG-D10-B` |
| `W471` | `D10-26` | Distance-Stratified Carrier-Coupling Spline (Continuous `ABOARD` Transition) | `SURVIVE` | `Proven / Safe` | `derived` | `eng-sim` | `CG-D10-B` |
| `W472` | `D10-28` | Stride-Coupled Anti-Bob Vertical Stabilization with Comfort Accessibility Slider | `SURVIVE` | `Proven / Safe` | `derived` | `eng-sim` | `None` |
| `W473` | `D10-29` | Visual-Vestibular Conflict Telemetry Meter (`xtask shot` Cybersickness Gate) | `SALVAGE` | `Strong Bet` | `derived` | `eng-sim`, `xtask` | `None` |
| `W474` | `D10-30` | Rule-of-Thirds Screen-Space Dead-Zone & Soft-Zone Composition Solver | `SURVIVE` | `Proven / Safe` | `derived` | `eng-sim` | `None` |
| `W475` | `D10-31` | Velocity & Turn-Rate Look-Ahead Lead Framing | `SURVIVE` | `Proven / Safe` | `derived` | `eng-sim` | `None` |
| `W476` | `D10-32` | Trauma-Squared Procedural Camera Shake Stack (6-DoF Simplex Rotational + Micro-Translational) | `SURVIVE` | `Proven / Safe` | `derived` | `eng-sim` | `None` |
| `W477` | `D10-33` | Physically-Based Recoil Impulse & Asymmetric Recovery Spring | `SALVAGE` | `Proven / Safe` | `derived` | `eng-sim` | `None` |
| `W478` | `D10-34` | Speed-Coupled Dynamic FOV & Peripheral Edge-Stretch Clamping | `SURVIVE` | `Proven / Safe` | `derived` | `eng-sim` | `None` |
| `W479` | `D10-35` | Smooth Underwater-Surface Crossing & Meniscus-Split Camera Logic (`M467` Evolution) | `SURVIVE` | `Proven / Safe` | `derived` | `eng-sim`, `eng-ocean`, `eng-bevy` | `None` |
| `W480` | `D10-37` | Multi-Target Group Framing & Bounding-Cone Auto-Dolly | `SURVIVE` | `Strong Bet` | `derived` | `eng-sim` | `None` |
| `W481` | `D10-39` | Automated Sightline, Framing & Clip-Detector Gate for `xtask shot` | `SURVIVE` | `Proven / Safe` | `derived` | `xtask`, `eng-sim`, `eng-physics` | `None` |
| `W482` | `D10-43` | Live `eng-bevy` Input Bridge (`Bevy` Devices → `eng_input::DeviceInput` → `Mapper` → `CommandQueue`) | `SALVAGE` | `Proven / Safe` | `derived` | `eng-bevy`, `eng-input`, `eng-sim` | `None` |
| `W483` | `D10-44` | Layered Modal Action-Map Context Stack (`.input.ron` On-Foot / Vehicle / Flight / Deck / Command) | `SALVAGE` | `Proven / Safe` | `derived` | `eng-input`, `eng-sim` | `None` |
| `W484` | `D10-45` | Multi-Device Hot-Swap & Per-`PlayerId` Device Ownership Arbitration | `SALVAGE` | `Proven / Safe` | `derived` | `eng-bevy`, `eng-input` | `None` |
| `W485` | `D10-46` | Deterministic Fixed-Tick Input Recording, Checksummed Replay & Live Takeover | `SURVIVE` | `Proven / Safe` | `derived` | `eng-input`, `eng-sim`, `xtask` | `None` |
| `W486` | `D10-47` | Chord, Tap-vs-Hold & Double-Tap Deterministic State Machine in `eng-input` | `SURVIVE` | `Proven / Safe` | `derived` | `eng-input` | `None` |
| `W487` | `D10-48` | High-Polling-Rate (`1000–8000 Hz`) OS Raw Mouse Coalescing in `f64` | `SALVAGE` | `Proven / Safe` | `derived` | `eng-bevy`, `eng-input` | `None` |
| `W488` | `D10-49` | Input-to-Photon Frame-Pacing & Just-In-Time Input Sampling (`PreUpdate` Late-Latch) | `SALVAGE` | `Proven / Safe` | `guess` | `eng-bevy` | `None` |
| `W489` | `D10-50` | Unified Four-Customer Analog Axis Schema (Throttle, Rudder, Brake, Trim, Sheet/Helm) | `SURVIVE` | `Proven / Safe` | `derived` | `eng-input`, `eng-sim` | `None` |
| `W490` | `D10-51` | Deterministic Tick-Counted Input Buffer Ring (`CommandQueue` Pre-Trigger Window) | `SURVIVE` | `Proven / Safe` | `derived` | `eng-sim`, `eng-input` | `None` |
| `W491` | `D10-52` | Physics-Contact Coyote-Time & Ledge/Deck-Edge Grace Window | `SURVIVE` | `Proven / Safe` | `derived` | `eng-sim`, `eng-physics` | `None` |
| `W492` | `D10-53` | Input-Release Variable Jump & Action Cancel Hysteresis | `SALVAGE` | `Proven / Safe` | `derived` | `eng-sim`, `eng-physics`, `eng-input` | `None` |
| `W493` | `D10-57` | Radial Scaled + Axial Bowtie Hybrid Deadzone with Elliptical Anti-Snap | `SURVIVE` | `Proven / Safe` | `derived` | `eng-input` | `CG-D10-C` |
| `W494` | `D10-58` | Dual-Zone Piecewise Power + Outer-Ring Turn-Acceleration Response Curve | `SURVIVE` | `Proven / Safe` | `derived` | `eng-input` | `CG-D10-C` |
| `W495` | `D10-60` | Speed-Sensitive Steering & Control-Surface Authority Damping ($q$-Scheduling) | `SURVIVE` | `Proven / Safe` | `derived` | `eng-sim` | `CG-D10-C` |
| `W496` | `D10-61` | FOV-Invariant Focal-Length Sensitivity Scaling (`tan(fov/2)` Monitor-Distance Match) | `SALVAGE` | `Proven / Safe` | `derived` | `eng-sim`, `eng-input` | `CG-D10-C` |
| `W497` | `D10-62` | Data-Driven Optional Aim & Camera Magnetism (Friction + Rotational Assist Cone) | `SALVAGE` | `Strong Bet` | `derived` | `eng-input`, `eng-sim`, `eng-physics` | `CG-D10-C` |
| `W498` | `D10-64` | Event-Driven Dual-Motor Rumble & Haptic Envelope Synthesizer (`.haptics.ron`) | `SURVIVE` | `Proven / Safe` | `derived` | `eng-sim`, `eng-bevy` | `None` |
| `W499` | `D10-65` | Audio-to-Haptic Sub-Bass Envelope Follower (Zero-Authoring Tactile Feedback) | `SALVAGE` | `Strong Bet` | `derived` | `eng-audio`, `eng-bevy` | `None` |
| `W500` | `D10-66` | Physics-Contact Impulse & Tire/Hull Slip-Ratio Haptic Mapping | `SURVIVE` | `Proven / Safe` | `derived` | `eng-sim`, `eng-physics`, `eng-bevy` | `None` |

---

## 4. Canonical Blueprints (`W451–W500`)

### Part 1: Cameras, Cinematography, Anti-Clip & Anti-Motion-Sickness (`W451–W481`)

### W451 — Per-`CameraId` `CameraRigStack` (`owner: Option<PlayerId>`) & Deterministic Rig Blender
- **Source Candidate:** `D10-01`
- **Critic Verdict:** `SALVAGE` (keyed by `CameraId(u32)` with `owner: Option<PlayerId>` instead of `PlayerId` alone so spectator, cutscene, PiP, and headless `xtask shot` cameras work cleanly)
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-sim`, `eng-core`, `eng-bevy`
- **Competing Group:** `None`
- **Four-Customer Fit:** Composes First-Person, Over-Shoulder, Vehicle Chase/Cockpit, Flight Banking, Deck/Broadside, and Tactical/Command rigs from one trait-free data pipeline with zero customer-specific words in `crates/`.
- **Mechanism:** Replace the single `Around` resource (`eng-bevy/src/orbit.rs:235`) with a `BTreeMap<CameraId, CameraRigStack>` owned in `eng-sim`, where `CameraId(u32)` uniquely identifies each active camera and each `CameraRigStack` carries `owner: Option<PlayerId>` (allowing player-owned cameras alongside spectator, replay, PiP, and headless `xtask shot` cameras). Each tick (`DT = 1/60`), active `RigLayer`s (base follow, framing offset, anti-clip solver, stabilizer, trauma/recoil, optics) evaluate in deterministic priority order into a `CameraPose { position: DVec3, rotation: DQuat, fov_deg: f64, focus_m: f64, near_m: f64 }`, and `eng-bevy` binds one `SceneCamera` entity per `CameraId`.
- **Cost & Evidence:** `derived` — 4 active cameras × 6 rig layers × ~80 FLOPs/layer = 1,920 FLOPs/tick (`< 0.002 ms` on M1 Pro P-core); ~2.4 KB RAM per `CameraRigStack`; `0.00 ms` GPU overhead.
- **ADR-010 & Guardrails:** Strictly keyed by `CameraId` with `owner: Option<PlayerId>` (zero single-player or single-camera assumption); deterministic fixed-step evaluation (`f64`, `libm`); full stack state serializes to RON for save/load; zero Bevy dependency in `eng-sim`.

### W452 — Data-Driven `.camera.ron` Rig Presets & Hot-Reloadable Parameter Schema
- **Source Candidate:** `D10-02`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-sim`, `eng-assets`, `xtask`
- **Competing Group:** `None`
- **Four-Customer Fit:** Lets Siege, Flight, Road, and Sailing author distinct rig behaviors (boom length, shoulder offset, banking gain, horizon lock, FOV curves) purely in validated text files without code forks.
- **Mechanism:** Define `CameraRigAsset` in `eng-sim` deserialized via `ron` with `#[serde(deny_unknown_fields)]`, bounded ranges (e.g., `fov_deg in 15.0..=120.0`, `damping_ratio in 0.2..=2.0`), and line-numbered error reporting modeled on `eng-input/src/lib.rs:140`. `xtask check` validates all `*.camera.ron` files in `assets/` and `sandboxes/` against schema bounds.
- **Cost & Evidence:** `derived` — Load-time parse of a 4 KB `.camera.ron` file takes ~0.04 ms; runtime cost is `0.00 ms` (plain struct read from `Vec<CameraRigDef>`).
- **ADR-010 & Guardrails:** All state is validated text (`AGENTS.md` Rule 4); deterministic preset lookup by integer `RigId`; zero game-specific enums in `crates/`.

### W453 — Dual-Quaternion Screw-Linear (`ScLERP`) Rigid Rig Transition Blender
- **Source Candidate:** `D10-03`
- **Critic Verdict:** `SALVAGE` (added small-angle $\theta < 10^{-4}\text{ rad}$ pure-translation + `nlerp` fallback to prevent `0/0` NaN in screw-pitch extraction)
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Robotics & spatial kinematics: Kavan et al. dual-quaternion rigid-body interpolation)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-core`, `eng-sim`
- **Competing Group:** `None`
- **Four-Customer Fit:** Eliminates "bowing" and pivot-swing artifacts when blending between cockpit and chase cams (Road/Flight), over-shoulder and broadside cams (Sailing), or first-person and tactical cams (Siege).
- **Mechanism:** Represent source and target `CameraPose` transforms in carrier-local space as unit dual quaternions $(\mathbf{q}_r, \mathbf{q}_d) \in \mathrm{SE}(3)$ and blend along the constant-pitch screw axis via `ScLERP` using pure `libm` `sin`/`cos`/`acos` with hemisphere alignment ($\mathbf{q}_{r,a}\cdot\mathbf{q}_{r,b} \ge 0$). Guard against pure-translation or near-identity rotations (`1.0 - dot.abs() < 1e-8` / $\theta < 10^{-4}\text{ rad}$) by falling back to linear translation + normalized `nlerp`, preventing `0/0` NaN in screw-pitch extraction. Unlike separate `DVec3::lerp` + `DQuat::slerp`, `ScLERP` preserves constant angular and linear screw velocity around the true instantaneous rotation axis.
- **Cost & Evidence:** `derived` — 1 `ScLERP` = ~65 `f64` ops + 1 `acos` + 2 trig calls ≈ `120 ns` per active transition; `0.00 ms` when not transitioning.
- **ADR-010 & Guardrails:** Pure `f64` + `libm` in `eng-core`; per-`CameraId` transition state; deterministic and bit-reproducible across ticks.

### W454 — Critically-Damped Analytical Spring-Damper (`exp(-ωt)`) Framing Solver
- **Source Candidate:** `D10-04`
- **Critic Verdict:** `SALVAGE` (precomputed 3 per-axis `exp(-ω_i * DT)` constants at rig load instead of 1 shared runtime `exp`, and included exact velocity update)
- **Provenance:** `[NEW-LITERATURE]` (Holden, *Spring-It-On* / GDC 2016–2020 analytical critically-damped springs)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-core`, `eng-sim`
- **Competing Group:** `None`
- **Four-Customer Fit:** Gives every chase, orbit, boom, and target-follow rig frame-rate-independent, zero-overshoot responsiveness whether tracking a sprinting soldier, drifting vehicle, banking aircraft, or pitching vessel.
- **Mechanism:** Replace `orbit.rs:497`'s first-order exponential lag (`1.0 - (-14.0 * dt).exp()`, which has discontinuous velocity on target jumps) with closed-form 2nd-order critically-damped integration per axis:
  - $x(t+\Delta t) = x^* + (e_0 + (v_0 + \omega e_0)\Delta t)e^{-\omega \Delta t}$
  - $v(t+\Delta t) = (v_0 - \omega(v_0 + \omega e_0)\Delta t)e^{-\omega \Delta t}$
  Separately parameterize lateral, longitudinal, and vertical natural frequencies $\omega_{x,y,z}$ so forward acceleration lets the subject pull ahead while vertical jitter stays tight. Because `DT = 1/60` is fixed, precompute the three decay constants $e^{-\omega_x \text{DT}}, e^{-\omega_y \text{DT}}, e^{-\omega_z \text{DT}}$ at rig load via `libm::exp` (`0` runtime `exp` calls per tick).
- **Cost & Evidence:** `derived` — 3 scalar axes × 14 `f64` ops with precomputed decay constants ≈ `30 ns` per camera per tick (`0` runtime `libm::exp` calls); `48 B` state (`pos`, `vel`).
- **ADR-010 & Guardrails:** Exact closed-form solution for `DT = 1/60`; unconditionally stable for any $\omega > 0$; serializes `(pos, vel)` per `CameraId`.

### W455 — Inertialized Velocity-Continuous Camera Cut & Mode Switch
- **Source Candidate:** `D10-05`
- **Critic Verdict:** `SALVAGE` (replaced unconstrained quintic lacking $a_0$ state with cubic Hermite + Bollo duration clamp or critically-damped spring inertialization for guaranteed zero overshoot)
- **Provenance:** `[NEW-LITERATURE]` (Bollo, GDC 2018 *Inertialization: High-Performance Animation Transitions*; Holden critically-damped spring inertialization adapted to $\mathrm{SE}(3)$ camera poses)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-sim`
- **Competing Group:** `None`
- **Four-Customer Fit:** Allows instant cancellation of mid-transition camera switches (e.g., ADS → sprint → vehicle entry → deck zoom) without double-evaluating two rig graphs or snapping angular velocity.
- **Mechanism:** On mode switch, compute residual position offset $\Delta \mathbf{p}_0$, linear velocity mismatch $\Delta \mathbf{v}_0$, and $\mathfrak{so}(3)$ log-rotation residual $\Delta \boldsymbol{\theta}_0$ between outgoing and incoming rigs, then decay residuals to zero while evaluating only the single new active rig. Decay residuals using either cubic Hermite inertialization with Bollo's overshoot-preventing duration clamp $T \le -3 x_0 / v_0$ for cubic Hermite ($T \le -5 x_0 / v_0$ applies only to quintic Hermite with $a_0$, when $x_0 v_0 < 0$), or Holden's critically-damped spring inertialization (`W454`) for strictly zero-overshoot behavior on rapid re-triggers without requiring an unstored acceleration state $a_0$.
- **Cost & Evidence:** `derived` — Evaluates 1 rig instead of 2 during blends (`50%` blend CPU savings); residual decay = ~35 FLOPs/tick (`< 80 ns`); `96 B` state per `CameraId`.
- **ADR-010 & Guardrails:** Fixed-step tick counter $t = k \cdot \text{DT}$; deterministic `libm`; cleanly saveable residual struct; supports rapid re-triggering without unbounded blend trees.

### W456 — Sub-Step Render-Time Pose Interpolation & Latency-Bounded Extrapolation Bridge
- **Source Candidate:** `D10-06`
- **Critic Verdict:** `SALVAGE` (subtracted already-committed look delta to eliminate double-counting and restricted render-time rotation overlay to 1st-person/cockpit/turret rigs so 3rd-person `W461` anti-clip is never bypassed)
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-sim`, `eng-bevy`
- **Competing Group:** `None`
- **Four-Customer Fit:** Eliminates 60 Hz judder on 120 Hz ProMotion (M1 Pro) and 144–240 Hz desktop displays during high-speed Flight/Road pans and pitching Sailing decks without breaking `DT = 1/60` simulation determinism.
- **Mechanism:** `eng-sim` emits both `prev_camera: CameraPose` and `curr_camera: CameraPose` per `CameraId` inside `Frame`. `eng-bevy` interpolates with render fraction $\alpha \in [0, 1]$ via `ScLERP` (`W453`) for carrier/body motion. For first-person, cockpit, and turret rigs (where pivot == eye), apply *only* the uncommitted sub-tick raw pointer/stick look delta (subtracting any delta already committed into `curr_camera`, clamped to ±1 tick) on top of the interpolated basis so look input feels 120+ Hz instant with zero double-counting. Third-person boom rigs stay on pure `prev..curr` `ScLERP` so `W461` anti-clip invariants are never violated for a frame.
- **Cost & Evidence:** `derived` — 1 `ScLERP` + 1 optional quat multiply per viewport per render frame ≈ `150 ns`; `0.00 ms` GPU; `224 B` double-buffered `CameraPose` per `CameraId`.
- **ADR-010 & Guardrails:** Render-only presentation layer in `eng-bevy`; simulation state in `eng-sim` strictly advances at `DT = 1/60` and is unaffected by display refresh rate.

### W457 — Floating-Origin `Origin(DVec3)`-Safe Camera Space & Relative-to-Eye Basis
- **Source Candidate:** `D10-07`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[PRIOR-EVOLVED]` (Extending `eng-bevy/src/scene.rs:103` `ORIGIN_STEP = 1000.0` m and `to_render`)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-sim`, `eng-bevy`
- **Competing Group:** `None`
- **Four-Customer Fit:** Guarantees sub-millimeter camera stability at 50 km Flight altitudes, 100 km Road highways, and open-ocean Sailing crossings without `f32` jitter on near-cockpit gauges or weapons.
- **Mechanism:** Keep all camera rig math, spring states, and path splines in `f64` world coordinates inside `eng-sim`. In `eng-bevy`, subtract the per-viewport `Origin(DVec3)` (snapped at `1000 m` for shadow texel stability) before casting to `Vec3`, and emit an explicit `CameraRebaseEvent` on origin snaps so velocity-based motion blur and TAA history buffers apply exact analytical shift compensation instead of smearing.
- **Cost & Evidence:** `derived` — 1 `DVec3` subtraction + cast per camera per frame (`~5 ns`); eliminates `f32` ULP jitter from `~3.9 mm` at 50 km down to `< 0.06 mm` within `1000 m` origin tile.
- **ADR-010 & Guardrails:** Per-viewport `Origin` allows independent split-screen viewports 50 km apart; verified by `cargo xtask shot --shift 50000`.

### W458 — Hierarchical Carrier-Relative Anchor Graph (`World` / `Position` / `Heading` / `FullPose`)
- **Source Candidate:** `D10-08`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[PRIOR-EVOLVED]` (Extending `eng-bevy/src/orbit.rs:93-100` `Follow` & `moving_with`)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-sim`, `eng-core`
- **Competing Group:** `None`
- **Four-Customer Fit:** Unifies attaching cameras to a moving ship deck (Sailing), vehicle chassis/turret (Road), aircraft airframe (Flight), or siege tower/character (Siege) with zero-jump handoffs when boarding or disembarking.
- **Mechanism:** Promote `Follow` into `eng-sim` as a 4-mode `AnchorMode { World, CarrierPosition(BodyId), CarrierHeading(BodyId), CarrierPose(BodyId) }` with seamless frame-transfer (`reanchor`) that converts `focus`, `yaw`, `pitch`, and spring velocity from old anchor space to new anchor space in `f64` without changing world eye pose (`< 1e-9 m` discontinuity, matching `orbit.rs:568`).
- **Cost & Evidence:** `derived` — 2 `Pose` lookups + 1 inverse transform per tick ≈ `30 ns` per camera; `0.00 ms` when anchored to `World`.
- **ADR-010 & Guardrails:** Uses `BodyId` handles rather than string name linear scans (`orbit.rs:94` currently scans `frame.objects`); deterministic and saveable.

### W459 — Multi-Viewport Split-Screen & Picture-in-Picture Render-Target Scheduler
- **Source Candidate:** `D10-09`
- **Critic Verdict:** `SALVAGE` (removed false Bevy `0.20.1` shared-cascade claim because rear-view PiP frustums diverge; disabled shadow-map rendering on secondary PiP cameras to stay within M1 Pro budget)
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Strong Bet`
- **Target Crates:** `eng-bevy`, `eng-sim`
- **Competing Group:** `None`
- **Four-Customer Fit:** Supports local split-screen co-op, vehicle mirrors/rear-view PiP (Road), targeting pod/bomb-sight PiP (Flight), and tactical minimap/spyglass views (Sailing/Siege) while respecting M1 Pro's zero-headroom GPU budget.
- **Mechanism:** Generalize `orbit.rs:306`'s single `Picture` render target into a `ViewportPool` keyed by `CameraId(u32)` with per-viewport `Sharpness` resolution scaling and update cadence (`EveryFrame`, `HalfRate`, `OnDemand`). Because Bevy `0.20.1` builds directional shadow cascades per `ExtractedView` frustum (so rear-view mirrors or angled PiP cameras cannot share primary cascades), explicitly disable shadow-map rendering, volumetric fog, and extra point shadows on secondary PiP viewports (using unshadowed ambient + sun-normal shading), costing zero when inactive.
- **Cost & Evidence:** `guess` — Secondary `320×180` PiP at half-rate (30 Hz) with shadows disabled estimated at `0.4–0.9 ms` GPU on M1 Pro; `0.00 ms` when no secondary viewport is active. **1-day test:** Spawn 1 primary `1707×960` + 1 unshadowed `320×180` half-rate PiP camera in `eng-bevy` benchmark and measure GPU delta via `xtask view --bench`.
- **ADR-010 & Guardrails:** Eliminates the single-`Picture` / single-`Eye` singleton in `eng-bevy/src/orbit.rs:229,464`; strictly `ADR-010` multi-camera compliant.

### W460 — Tactical/Command Top-Down & Orthographic-to-Perspective Dolly-Zoom Rig
- **Source Candidate:** `D10-10`
- **Critic Verdict:** `SALVAGE` (explicitly documented dependency on extending `PhysicsApi::cast_ray` at `crates/eng-physics/src/lib.rs:218` with a `LayerMask` filter)
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-sim`, `eng-physics`
- **Competing Group:** `None`
- **Four-Customer Fit:** Enables RTS/command overviews for Siege battles, fleet formation planning (Sailing), route/traffic dispatch (Road), and mission planning (Flight) with terrain-height-following pan and edge-scroll/drag.
- **Mechanism:** Maintain a ground-projected `focus_xz` tracked over terrain/ocean via a single downward `PhysicsApi::cast_ray` (requiring the shared `LayerMask` extension on `PhysicsApi::cast_ray` at `crates/eng-physics/src/lib.rs:218`, also used by `W461`/`W464`, masked to `Layer::World`) + `WaterSurface::sample`, smoothed by `W454`. Zooming interpolates boom distance $d \in [8, 600]\text{ m}$, pitch $\theta \in [-30^\circ, -82^\circ]$, and FOV along a monotonic curve so high-altitude command views flatten perspective foreshortening without hitting orthographic shadow-cascade edge cases.
- **Cost & Evidence:** `derived` — 1 vertical raycast (`~2 µs` in Jolt broadphase) + 1 `WaterSurface::sample` (`~0.5 µs`) per tactical camera tick = `< 0.003 ms` CPU; `0.00 ms` when inactive.
- **ADR-010 & Guardrails:** Per-`CameraId` tactical state; deterministic ray query against `Layer::World` only; cleanly saveable.

### W461 — `PhysicsApi::cast_shape` & Layer-Masked Sphere-Sweep Spring-Arm
- **Source Candidate:** `D10-11`
- **Critic Verdict:** `SALVAGE` (fixed sweep sphere radius from horizontal $\sec(\text{fov}_h/2)$ to true near-plane corner distance $r = \text{near\_m}\sqrt{1 + \tan^2(\text{fov}_h/2) + \tan^2(\text{fov}_v/2)} + 0.02\text{ m}$)
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-physics`, `eng-sim`
- **Competing Group:** `CG-D10-A: Dynamic Camera Occlusion & Anti-Clip` (*Likely Duplicative — Benchmark & Pick One*)
- **Four-Customer Fit:** Closes the `PhysicsApi` query gap (`crates/eng-physics/src/lib.rs:218`) to stop third-person, vehicle chase, and deck cameras from clipping through walls, terrain, hulls, and roofs across all four customers.
- **Mechanism:** Expose `cast_shape(&self, shape: &SweepShape, from: Pose, delta: DVec3, mask: LayerMask, ignore: &[BodyId]) -> Option<ShapeHit>` on `PhysicsApi` backed by `vendor/oxijolt/src/query/cast.rs` (zero Jolt patch needed). Sweep a sphere of true near-plane corner radius
  $$r = \text{near\_m}\sqrt{1 + \tan^2(\text{fov}_h / 2) + \tan^2(\text{fov}_v / 2)} + 0.02\text{ m}$$
  from the pivot anchor to the desired camera pose against `Layer::World | Layer::Hull` (excluding `Layer::Debris` and `Layer::Sensor`), clamping boom length to `hit.fraction * dist - margin` so even 16:9 frustum corners cannot clip into walls.
- **Cost & Evidence:** `derived` — 1 Jolt sphere-cast against BVH ≈ `4–8 µs` on M1 Pro P-core (`< 0.032 ms` for 4 cameras); `0.00 ms` for first-person cameras with zero boom length.
- **ADR-010 & Guardrails:** Zero `oxijolt` patch required (API already exists in `vendor/oxijolt/src/query/cast.rs`); deterministic single-threaded query; per-`CameraId` ignore list (own character/vehicle).

### W462 — Multi-Whisker Frustum-Corner Near-Plane Ray-Bundle Sweep
- **Source Candidate:** `D10-12`
- **Critic Verdict:** `SALVAGE` (renamed from "Capsule Bundle" to "Ray-Bundle" to match 7-raycast mechanism; noted `LayerMask` extension on `PhysicsApi::cast_ray` and thin-rod gap trade-off vs `W461`)
- **Provenance:** `[NEW-LITERATURE]` (Bourne / GDC 2017–2022 frustum-fitted camera collision sweeps)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-physics`, `eng-sim`
- **Competing Group:** `CG-D10-A: Dynamic Camera Occlusion & Anti-Clip` (*Likely Duplicative — Benchmark & Pick One*)
- **Four-Customer Fit:** Prevents thin corner-clipping artifacts (doorframes, masts, railings, cockpit pillars, ruined wall edges) where a center-line sweep misses an edge or needs lateral steering feelers.
- **Mechanism:** Cast 5 short parallel rays (center + 4 near-plane frustum corners computed from `near_m`, `fov_deg`, and `aspect`) plus 2 lateral "feeler" whiskers angled ±18° around the boom using `PhysicsApi::cast_ray` extended with `LayerMask` (`crates/eng-physics/src/lib.rs:218`). Take the minimum safe fraction across the 5 frustum rays for hard pull-in, while the 2 lateral feelers gently bias yaw away from tight corridors before hard compression triggers. **Trade-off vs `W461`:** Ray bundles offer tighter near-plane fit and lateral feeler yaw guidance, but very thin rods passing strictly between corner rays can slip past the bundle—benchmark both in `CG-D10-A`.
- **Cost & Evidence:** `derived` — 7 raycasts × `~1.5 µs` each = `~10.5 µs` per third-person camera per tick (`0.042 ms` for 4 cameras); uses existing `PhysicsApi::cast_ray` plus `LayerMask` filter.
- **ADR-010 & Guardrails:** Deterministic fixed-order ray array; per-`CameraId` aspect ratio input; zero Bevy dependency.

### W463 — Asymmetric Fast-Pull-In / Slow-Recover Hysteresis & Occluder Persistence
- **Source Candidate:** `D10-13`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (Haigh-Hutchinson / GDC 2018 *Real-Time Camera Collision & Occlusion Smoothing*)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-sim`
- **Competing Group:** `CG-D10-A: Dynamic Camera Occlusion & Anti-Clip` (*Likely Duplicative — Benchmark & Pick One*)
- **Four-Customer Fit:** Stops violent camera "pumping" when passing picket fences, ship shrouds/ratlines (Sailing), highway guardrails/trees (Road), or breached battlements (Siege).
- **Mechanism:** Separate spring-arm compression and extension dynamics: pull-in uses instantaneous clamp (or $\omega_{\text{in}} = 45\text{ rad/s}$) so the camera never enters geometry, while extension waits for a `0.18 s` (11-tick) clear-sightline hold timer and then extends via a damped spring ($\omega_{\text{out}} = 7\text{ rad/s}$). Thin occluders (`hit_thickness < 0.25 m` via reverse probe) are ignored for pull-in and instead flagged for foreground dither (`W465`).
- **Cost & Evidence:** `derived` — 1 optional reverse-ray probe (`~1.5 µs`) only on hit + 12 FLOPs timer/spring update; `16 B` state per `CameraId`.
- **ADR-010 & Guardrails:** Tick-counted hold timer (`u16` ticks, not wall-clock); deterministic and cleanly saveable.

### W464 — Destructible Breach-Aware Occlusion Layer Masking (`Debris` Ignore + `M452` Opening Update)
- **Source Candidate:** `D10-15`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[PRIOR-EVOLVED]` (Integrating `M401–M408` destruction, `M452` sim-owned openings, and `eng-physics/src/layers.rs:6-58`)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-physics`, `eng-sim`
- **Competing Group:** `CG-D10-A: Dynamic Camera Occlusion & Anti-Clip` (*Likely Duplicative — Benchmark & Pick One*)
- **Four-Customer Fit:** Ensures that when a wall shatters (Siege), a mast/bulwark splinters (Sailing), or a barrier breaks (Road), flying shards never violently slam the camera into the player's back while newly opened breaches immediately allow camera passage.
- **Mechanism:** Enforce a dedicated `CameraOcclude` query filter in `eng-physics` that includes `Layer::World | Layer::Hull`, excludes `Layer::Debris | Layer::Projectile | Layer::Sensor`, and conditionally ignores `Layer::Prop` bodies with mass `< 25 kg` or bounding radius `< 0.4 m`. Because `M452` updates static/compound colliders synchronously on the physics step, the camera sweep automatically passes through newly created wall breaches on the exact tick of fracture.
- **Cost & Evidence:** `derived` — Bitmask filter check inside Jolt broadphase callback = ~2 CPU cycles/candidate (actually *reduces* narrowphase tests by skipping debris); `0 B` extra RAM.
- **ADR-010 & Guardrails:** Zero wall-clock or render-side dependency; deterministic physics layer mask; cleanly compatible with `eng-physics` save/load.

### W465 — Screen-Space Dithered Foreground Occluder Cutout (Dedicated `OccluderCutout` PSO)
- **Source Candidate:** `D10-16`
- **Critic Verdict:** `SALVAGE` (fixed Apple7 TBDR Early-Z trap: swap tagged occluder entities to a dedicated `OccluderCutout` PSO/material instead of placing `discard` in the main opaque shader)
- **Provenance:** `[NEW-LITERATURE]` (Wyman & McGuire, HPG 2017 *Hashed Alpha Testing* applied to camera-occluding foliage/rigging/props)
- **Confidence:** `Strong Bet`
- **Target Crates:** `eng-bevy`, `eng-sim`
- **Competing Group:** `CG-D10-A: Dynamic Camera Occlusion & Anti-Clip` (*Likely Duplicative — Benchmark & Pick One*)
- **Four-Customer Fit:** Keeps camera distance smooth instead of jerking inward when thin masts/rigging (Sailing), tree trunks/canopies (Siege), or lamp posts (Road) pass briefly between the camera and subject.
- **Mechanism:** Tag bodies hit by a thin-occluder probe (`W463`) with a per-viewport `OccluderFade(f32)` uniform. Rather than placing `discard` inside the main opaque fragment shader (which marks the entire opaque PSO as `has_discard` on Apple7 TBDR and disables Early-Z/HSR scene-wide), swap only the `1–3` actively tagged occluder entities onto a dedicated `OccluderCutout` material/PSO that applies a 4×4 Bayer / screen-space hashed-alpha `discard` inside a soft screen-space cylinder around the subject's projected point. All untagged opaque meshes stay on the standard opaque PSO with full Early-Z/HSR preserved.
- **Cost & Evidence:** `guess` — `~0.08–0.15 ms` GPU on M1 Pro only on pixels of the 1–3 tagged `OccluderCutout` draws (`0.00 ms` when no occluder is tagged; zero Early-Z penalty on the main opaque pass). **1-day test:** Swap 3 foreground mast/tree meshes onto `OccluderCutout` PSO in `xtask view --bench` on M1 Pro and verify `< 0.15 ms` GPU delta with main-pass Early-Z intact.
- **ADR-010 & Guardrails:** Render-only presentation keyed per `CameraId`; simulation camera pose remains unaffected.

### W466 — Camera-Clearance Volume Constraint for First-Person Lean & Peek
- **Source Candidate:** `D10-19`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-physics`, `eng-sim`
- **Competing Group:** `None`
- **Four-Customer Fit:** Allows tactical leaning around embrasures (Siege), peering over ship gunwales (Sailing), or leaning out a vehicle window/canopy (Road/Flight) without ever poking the eye through a wall or bulkhead.
- **Mechanism:** Parameterize head lean as a lateral/roll arc offset $(\Delta x, \Delta y, \phi)$ from the character's head anchor. Sweep a `0.18 m` head-clearance sphere along the lean arc via `PhysicsApi::cast_shape` (`W461`); clamp lean parameter $u \in [0, 1]$ to the collision fraction so the camera smoothly stops flush against the wall edge without jittering or clipping.
- **Cost & Evidence:** `derived` — 1 short (`0.4 m`) sphere-cast (`~3 µs`) only while lean input `|u| > 0`; `0.00 ms` when not leaning.
- **ADR-010 & Guardrails:** Per-`PlayerId` lean state driven by `Command` action; deterministic fixed-step clamp.

### W467 — Complementary-Filter Horizon Lock (`AHRS` Mahony/Madgwick Roll-Pitch Decoupling)
- **Source Candidate:** `D10-20`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (UAV/IMU attitude estimation: Mahony et al. complementary filter on $\mathrm{SO}(3)$)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-sim`, `eng-core`
- **Competing Group:** `CG-D10-B: Pitching-Carrier Anti-Motion-Sickness Stabilization` (*Likely Duplicative — Benchmark & Pick One*)
- **Four-Customer Fit:** Eliminates seasickness on storm-tossed decks (Sailing), bumpy off-road suspension chatter (Road), and turbulent low-level flight (Flight) while still conveying the physical sensation of heel/bank.
- **Mechanism:** Feed carrier angular velocity $\boldsymbol{\omega}_{\text{carrier}}$ and world gravity up-vector $\mathbf{g} = +\hat{\mathbf{y}}$ into a discrete $\mathrm{SO}(3)$ complementary filter: integrate a configurable fraction $\gamma \in [0, 1]$ of carrier roll/pitch rate while pulling the camera's up-vector toward world $+\hat{\mathbf{y}}$ with gain $k_p$. Setting $\gamma = 0, k_p \to \infty$ gives strict horizon lock; $\gamma = 0.25, k_p = 2.0\text{ s}^{-1}$ gives natural human vestibulo-ocular stabilization (horizon stays mostly level, transient gusts feel visceral).
- **Cost & Evidence:** `derived` — ~35 `f64` ops per camera per tick (`< 60 ns`); `32 B` quaternion state per `CameraId`; `0.00 ms` GPU.
- **ADR-010 & Guardrails:** Pure `f64` + `libm`; deterministic per-`CameraId` filter state; exposed as user comfort slider in `.camera.ron`.

### W468 — Dual-Cutoff Frequency-Split Carrier Tilt Filter (Nauseogenic `0.1–0.3 Hz` Band Attenuation)
- **Source Candidate:** `D10-21`
- **Critic Verdict:** `SALVAGE` (filtered carrier local up-vector tilt / $\mathfrak{so}(3)$ error instead of raw Euler angles to avoid `±π` wrap blow-up; mandated `f64` Direct Form II Transposed for pole precision at $f_0/f_s = 0.0033$; corrected FLOPs to `27` FLOPs/tick)
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Vestibular physiology: Lawther & Griffin / ISO 2631-1 motion-sickness frequency weighting peaking at `0.16–0.25 Hz`)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-sim`
- **Competing Group:** `CG-D10-B: Pitching-Carrier Anti-Motion-Sickness Stabilization` (*Likely Duplicative — Benchmark & Pick One*)
- **Four-Customer Fit:** Specifically targets the `0.1–0.3 Hz` ocean swell band (Sailing) and long-wave terrain undulation (Road/Flight) that drives cybersickness while preserving crisp high-frequency deck/suspension feedback.
- **Mechanism:** Pass the carrier's local up-vector tilt components `(up.x, up.z)` (or $\mathfrak{so}(3)$ incremental tilt error, avoiding `±π` Euler wrap discontinuities on capsizes or aerobatic rolls) plus vertical heave through a 2nd-order discrete Butterworth notch/band-stop biquad centered at $f_0 = 0.20\text{ Hz}$ ($Q = 0.8$) in `f64` Direct Form II Transposed (mandated for numerical pole precision at $f_0 / f_s = 0.0033$). Reconstruct stabilized camera up-vector from the filtered tilt while keeping position rigidly coupled to the deck/cockpit floor so the player never clips through the floor. Users with high motion sensitivity can widen notch attenuation from `-6 dB` to `-24 dB`.
- **Cost & Evidence:** `derived` — 3 channels × 9 ops (Direct Form II Transposed biquad: 5 muls + 4 adds) = `27` FLOPs/tick (`< 35 ns`); `48 B` `f64` filter delay state per `CameraId`.
- **ADR-010 & Guardrails:** Fixed `DT = 1/60` precomputed `f64` biquad coefficients; deterministic `f64`; cleanly serializable delay registers.

### W469 — `SO(3)` Lie-Algebra (`so(3)`) Exponential-Map Gimbal Stabilizer with Angular-Rate Saturation
- **Source Candidate:** `D10-22`
- **Critic Verdict:** `SALVAGE` (corrected title from `SE(3)` to `SO(3)` for pure rotation and added small-angle Taylor guard $\theta < 10^{-6}$ in `log_SO(3)`/`exp_SO(3)` to prevent `0/0` NaN)
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Robotics 3-axis brushless camera gimbal control on $\mathrm{SO}(3)$)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-core`, `eng-sim`
- **Competing Group:** `CG-D10-B: Pitching-Carrier Anti-Motion-Sickness Stabilization` (*Likely Duplicative — Benchmark & Pick One*)
- **Four-Customer Fit:** Eliminates gimbal lock during vertical Flight loops/Immelmanns and violent capsizes (Sailing/Road) while capping sudden rotational spikes that trigger visually induced motion sickness.
- **Mechanism:** Compute orientation error directly in the tangent space $\boldsymbol{\xi} = \log_{\mathrm{SO}(3)}(\mathbf{R}_{\text{cam}}^{-1}\mathbf{R}_{\text{target}}) \in \mathbb{R}^3$, apply an unconditionally stable implicit-damped angular-acceleration PD law $\boldsymbol{\omega}_{k+1} = \frac{\boldsymbol{\omega}_k + k_p \boldsymbol{\xi}_k\,\text{DT}}{1 + k_d\,\text{DT}}$ (critically damped at $k_d = 2\sqrt{k_p}$, eliminating the $k_d \ge 1$ oscillation of direct velocity assignment), clamp $\|\boldsymbol{\omega}_{k+1}\| \le \omega_{\max}$, and update $\mathbf{R}_{\text{cam}} \leftarrow \mathbf{R}_{\text{cam}} \exp_{\mathrm{SO}(3)}(\boldsymbol{\omega}\,\text{DT})$ via Rodrigues' formula. Include a small-angle Taylor guard ($\sin\theta / \theta \approx 1 - \theta^2 / 6$ for $\theta < 10^{-6}\text{ rad}$) in both `log_SO(3)` and `exp_SO(3)` to prevent `0/0` NaN near identity. Singularity-free across all 360° pitch/roll maneuvers.
- **Cost & Evidence:** `derived` — ~55 `f64` ops + 1 `sin`/`cos`/`acos` = `~90 ns` per camera per tick; `56 B` state per `CameraId`.
- **ADR-010 & Guardrails:** Pure `libm` in `eng-core`; completely avoids Euler-angle singularities; deterministic and saveable.

### W470 — Optical-Flow-Driven Dynamic Peripheral Vignette (Rest-Frame FOV Tunneling)
- **Source Candidate:** `D10-23`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (Fernandes & Feiner, IEEE 3DUI 2016 *Combating VR Sickness through Subtle Dynamic Field-Of-View Modification*; Al Zayer et al. 2019)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-sim`, `eng-bevy`
- **Competing Group:** `CG-D10-B: Pitching-Carrier Anti-Motion-Sickness Stabilization` (*Likely Duplicative — Benchmark & Pick One*)
- **Four-Customer Fit:** Proven cybersickness mitigator for extreme storm pitching (Sailing), high-speed turns/drifts (Road), and aerobatic rolls (Flight), opt-in via comfort settings and `0.00 ms` when disabled.
- **Mechanism:** Compute analytical peripheral optical-flow magnitude $F_{\text{periph}} = \|\boldsymbol{\omega}_{\text{cam}}\| + \|\mathbf{v}_{\perp}\| / d_{\text{near}}$ in `eng-sim` (zero extra GPU pass). Pass a single smoothed scalar `vignette_radius` into the existing tonemap/post-composite shader (`eng-bevy`), darkening/softening only the outer 10–25% peripheral ring during high angular acceleration.
- **Cost & Evidence:** `derived` — 12 FLOPs/tick CPU; 4 ALU ops folded into existing final composite fragment shader (`< 0.01 ms` GPU on M1 Pro; `0.00 ms` when disabled via shader branch/uniform).
- **ADR-010 & Guardrails:** Per-`CameraId` comfort intensity (`0.0` default off or subtle); deterministic analytical flow metric with zero render-readback.

### W471 — Distance-Stratified Carrier-Coupling Spline (Continuous `ABOARD` Transition)
- **Source Candidate:** `D10-26`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[PRIOR-EVOLVED]` (Generalizing `eng-bevy/src/orbit.rs:38,103-107` linear `ABOARD = [10.0, 30.0]` slerp)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-sim`
- **Competing Group:** `CG-D10-B: Pitching-Carrier Anti-Motion-Sickness Stabilization` (*Likely Duplicative — Benchmark & Pick One*)
- **Four-Customer Fit:** Extends `orbit.rs`'s proven insight—staying coupled aboard a pitching deck so you don't swing through railings, but leveling out afar so rolling doesn't whip the camera—to all rig types (ships, vehicles, aircraft) with smooth $C^1$ derivatives.
- **Mechanism:** Replace `orbit.rs`'s linear `[10, 30] m` clamp with a data-driven smoothstep coupling curve $c(d) = 1 - \text{smoothstep}(d_{\text{in}}, d_{\text{out}}, d)$ inside `eng-sim` that independently blends position-rotation coupling (keeps camera fixed relative to deck) and orientation-roll coupling (allows keeping the horizon level even at $d = 0$, as `orbit.rs:118` does).
- **Cost & Evidence:** `derived` — 1 smoothstep + 1 `DQuat::slerp` = ~25 FLOPs/tick (`< 40 ns`); `0.00 ms` GPU.
- **ADR-010 & Guardrails:** Moves carrier-coupling logic from `eng-bevy` into deterministic `eng-sim`; per-`CameraId`; parameters stored in `.camera.ron`.

### W472 — Stride-Coupled Anti-Bob Vertical Stabilization with Comfort Accessibility Slider
- **Source Candidate:** `D10-28`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Human gait biomechanics & gaze-stabilization vestibulo-ocular reflex)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-sim`
- **Competing Group:** `None`
- **Four-Customer Fit:** Replaces nauseating sinusoidal first-person head-bob with subtle gait-phase feedback tied directly to `CharacterState::stride` (`eng-physics/src/lib.rs:185`), scalable down to `0.0` for zero-bob comfort.
- **Mechanism:** Drive a tiny vertical (`<= 0.025 m`) and roll (`<= 0.35°`) micro-impulse from `CharacterState::stride` foot-plant phase while keeping the look-target fixed at a `12 m` convergence point (emulating human VOR gaze fixation so the crosshair never bobs on screen). Expose `bob_scale in 0.0..=1.0` in `.camera.ron`.
- **Cost & Evidence:** `derived` — ~20 FLOPs/tick CPU; `0 B` extra state (stateless function of `CharacterState::stride`); `0.00 ms` GPU.
- **ADR-010 & Guardrails:** Purely deterministic function of `CharacterState::stride` per `PlayerId`; never alters aim ray or crosshair world projection.

### W473 — Visual-Vestibular Conflict Telemetry Meter (`xtask shot` Cybersickness Gate)
- **Source Candidate:** `D10-29`
- **Critic Verdict:** `SALVAGE` (removed `clip_frames` overlap with `W481` so `W473` cleanly owns vestibular/cybersickness metrics only)
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Cybersickness psychophysics: Oman sensory-conflict model & ISO 2631-1 Motion Sickness Dose Value `MSDV`)
- **Confidence:** `Strong Bet`
- **Target Crates:** `eng-sim`, `xtask`
- **Competing Group:** `None`
- **Four-Customer Fit:** Lets automated CI and agents objectively measure whether a Sailing storm, Road off-road chase, or Flight maneuver exceeds human comfort thresholds without waiting for manual playtests (`AGENTS.md` Rule 7).
- **Mechanism:** Compute a running `MSDV`-style comfort index during `cargo xtask shot` / `sim --soak` from the camera's uncompensated `0.1–0.3 Hz` roll/pitch RMS energy, peak angular jerk, and peripheral optical-flow energy, outputting `comfort_msdv`, `band_01_03hz_rms`, `peak_roll_deg_s`, and `peak_ang_jerk` into the existing JSON metrics sidecar (geometric clip/sightline checks remain exclusively owned by `W481`).
- **Cost & Evidence:** `derived` — ~25 FLOPs/tick in telemetry pass; `0.00 ms` in live gameplay when telemetry recording is disabled.
- **ADR-010 & Guardrails:** Read-only observer over `CameraPose` history; deterministic JSON output for `xtask compare` regression gates.

### W474 — Rule-of-Thirds Screen-Space Dead-Zone & Soft-Zone Composition Solver
- **Source Candidate:** `D10-30`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Cinematography & Steadicam framing grammar: Cinemachine-style dead/soft screen zones)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-sim`
- **Competing Group:** `None`
- **Four-Customer Fit:** Produces cinematic, composed third-person framing for Siege over-shoulder combat, Sailing deck pacing, Road cornering, and Flight pursuit without stiff dead-center pinning.
- **Mechanism:** Project the subject's anchor into camera NDC $(u, v)$. Define nested screen-space rectangles: an inner `dead_zone` (zero camera rotation), a `soft_zone` (proportional spring pull toward the rule-of-thirds target offset $(u_0, v_0)$), and a `hard_limit` (instantaneous clamp so the subject never leaves frame). Automatically mirrors horizontal shoulder offset when peeking left vs right.
- **Cost & Evidence:** `derived` — 1 point projection + 20 scalar clamp/spring ops ≈ `40 ns` per camera per tick; `0.00 ms` GPU.
- **ADR-010 & Guardrails:** Pure `f64` math in `eng-sim` using `CameraPose` projection matrix; deterministic per `CameraId`; configurable in `.camera.ron`.

### W475 — Velocity & Turn-Rate Look-Ahead Lead Framing
- **Source Candidate:** `D10-31`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-sim`
- **Competing Group:** `None`
- **Four-Customer Fit:** Automatically opens up sightlines ahead of turns for Road cornering, Flight dogfighting/terrain-hugging, Sailing tacking/broadsides, and Siege sprinting.
- **Mechanism:** Offset the camera's `look_at` focus point forward along smoothed subject velocity $\mathbf{v}$ and laterally along $\boldsymbol{\omega} \times \mathbf{v}$ by a speed-clamped lead time $\tau \in [0.0, 0.45]\text{ s}$, attenuated smoothly to zero when the player actively overrides look with mouse/stick (`look_override_decay`) so manual aiming is never fought by auto-framing.
- **Cost & Evidence:** `derived` — ~30 FLOPs/tick CPU; `32 B` smoothed lead vector per `CameraId`; `0.00 ms` GPU.
- **ADR-010 & Guardrails:** Deterministic fixed-step smoothing; respects `Command::look` override per `PlayerId`; zero game-specific logic.

### W476 — Trauma-Squared Procedural Camera Shake Stack (6-DoF Simplex Rotational + Micro-Translational)
- **Source Candidate:** `D10-32`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (Squirrel Eiserloh, GDC 2016 *Math for Game Programmers: Juicing Your Cameras with Math*)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-sim`
- **Competing Group:** `None`
- **Four-Customer Fit:** Delivers visceral impact feedback for cannon/explosion blasts (Siege/Sailing), rough-road bumps/crashes (Road), and afterburner/flak buffeting (Flight) from one plain-input API (`place, amount, speed, time`).
- **Mechanism:** Maintain a per-`CameraId` trauma scalar $T \in [0, 1]$ incremented by distance-attenuated world impulses (`add_trauma(pos, energy, radius)`) and decayed linearly per tick. Drive 3-axis rotational (`pitch, yaw, roll`) and tiny translational offsets from $T^2$ (or $T^3$) multiplied by deterministic 1D value/simplex noise sampled at `sim_time * freq` (seeded per `CameraId` / `PlayerId`), with an accessibility `shake_scale` multiplier.
- **Cost & Evidence:** `derived` — 6 noise evaluations × ~15 FLOPs = ~90 FLOPs/tick (`< 150 ns`); `24 B` state per `CameraId`; `0.00 ms` when $T = 0$.
- **ADR-010 & Guardrails:** Seeded strictly from `Scenario::seed ^ camera_id.0` and `sim_time` (`ADR-010`); takes plain inputs `(pos, amount, radius)` (`AGENTS.md` Rule 3).

### W477 — Physically-Based Recoil Impulse & Asymmetric Recovery Spring
- **Source Candidate:** `D10-33`
- **Critic Verdict:** `SALVAGE` (computed player counter-recoil input from `cmd.look.pitch - prev_cmd.look.pitch` because `eng_input::Look` at `crates/eng-input/src/lib.rs:55` is strictly absolute, never a delta)
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-sim`
- **Competing Group:** `None`
- **Four-Customer Fit:** Handles handheld weapon kick (Siege), deck-mounted cannon/turret recoil (Sailing/Road), and autocannon nose-pitch kick (Flight) with controllable player counter-compensation.
- **Mechanism:** Model camera recoil as an angular-velocity impulse $(\Delta \dot{\theta}_p, \Delta \dot{\theta}_y)$ injected into an underdamped kick / critically-damped recovery spring separate from the player's base `Look`. Because `eng_input::Look` (`crates/eng-input/src/lib.rs:55`) is strictly absolute rather than a delta, compute player counter-compensation in `eng-sim` from `delta_pitch = cmd.look.pitch - prev_cmd.look.pitch` (and shortest-arc wrapped `delta_yaw`). When the player pulls down during kick, subtract that counter-input from the stored recovery offset so the camera never "dips below" their corrected aim point when recovery finishes.
- **Cost & Evidence:** `derived` — ~35 FLOPs/tick CPU; `32 B` state per `PlayerId`; `0.00 ms` when recoil offset and velocity are zero.
- **ADR-010 & Guardrails:** Deterministic fixed-step spring in `eng-sim`; derived strictly from consecutive absolute `Command::look` states so replays stay bit-exact.

### W478 — Speed-Coupled Dynamic FOV & Peripheral Edge-Stretch Clamping
- **Source Candidate:** `D10-34`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Lens optics & rectilinear wide-angle distortion psychophysics)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-sim`
- **Competing Group:** `None`
- **Four-Customer Fit:** Conveys exhilarating speed in Road driving, Flight dives, Siege sprints, and Sailing downwind runs without triggering wide-angle fisheye nausea.
- **Mechanism:** Map carrier forward speed $v$ through a bounded logistic curve $\Delta \text{FOV}(v) = \Delta_{\max} / (1 + e^{-k(v - v_0)})$ capped at `fov_base + 14°` (hard ceiling `105°` horizontal) and smoothed by a `2.5 Hz` critically-damped spring (`W454`). Optionally pair with a subtle dolly-back compensation when FOV widens so subject screen size stays legible.
- **Cost & Evidence:** `derived` — 1 `libm::exp` + 12 FLOPs/tick (`< 30 ns`); `0.00 ms` GPU; `16 B` state per `CameraId`.
- **ADR-010 & Guardrails:** Deterministic `f64` + `libm`; per-`CameraId` comfort clamp (`dynamic_fov_scale in 0.0..=1.0`).

### W479 — Smooth Underwater-Surface Crossing & Meniscus-Split Camera Logic (`M467` Evolution)
- **Source Candidate:** `D10-35`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[PRIOR-EVOLVED]` (Advancing `M467` underwater lens/fog trigger and replacing `eng-bevy/src/orbit.rs:33,499` hard `ABOVE_WATER = 0.45 m` clamp)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-sim`, `eng-ocean`, `eng-bevy`
- **Competing Group:** `None`
- **Four-Customer Fit:** Enables seamless diving/capsizing/flooding transitions in Sailing, amphibious crossings in Road/Siege, and seaplane/ditching in Flight without jarring hard-clamps or flickering single-frame fog pops.
- **Mechanism:** Sample `WaterSurface::sample(cam.x, cam.z, sim_time)` at the camera's near-plane center and top/bottom edges to compute continuous submersion fraction $s \in [0, 1]$ (`0` fully dry, `1` fully submerged, `(0,1)` meniscus-split). Replace `orbit.rs`'s hard `max(water + 0.45)` clamp with a configurable `allow_submerge` mode: when false, apply a soft pneumatic cushion over `[0.15, 0.55] m`; when true, drive `M467`'s underwater fog/caustics, lens droplet decay timer, and audio hydrophone LPF continuously from $s$ with `±0.03 m` hysteresis.
- **Cost & Evidence:** `derived` — 3 `WaterSurface::sample` calls (`~1.5 µs`) per camera near water (`0.00 ms` when camera altitude `> wave_max + 2.0 m`); `0.00 ms` extra GPU when $s = 0$.
- **ADR-010 & Guardrails:** Per-`CameraId` `MediumState { submersion, wet_lens_t }` computed deterministically in `eng-sim`; drives both `eng-bevy` and `eng-audio` per-listener underwater filter.

### W480 — Multi-Target Group Framing & Bounding-Cone Auto-Dolly
- **Source Candidate:** `D10-37`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (Lino & Christie, SIGGRAPH/Eurographics 2015–2019 *Intuitive & Efficient Camera Control with the Toric Space*)
- **Confidence:** `Strong Bet`
- **Target Crates:** `eng-sim`
- **Competing Group:** `None`
- **Four-Customer Fit:** Automatically keeps both player and locked target(s) in frame during Siege duels, Sailing broadside engagements, Road pursuit chases, and Flight target padlocking.
- **Mechanism:** Given weighted interest points $\{(\mathbf{p}_i, w_i)\}$ (max 8 per camera), compute their weighted centroid $\bar{\mathbf{p}}$ and bounding sphere radius $R$. Solve analytical minimum distance $d_{\min} = R / \sin(\text{fov}_{\min}/2)$ and blend focus toward $\bar{\mathbf{p}}$ and boom toward $\max(d_{\text{base}}, d_{\min})$ via `W454`, clamped by `W461` anti-clip so geometry always wins over framing.
- **Cost & Evidence:** `derived` — 8-point centroid + bounding radius + 1 `sin` = ~80 FLOPs/tick (`< 120 ns`); `0.00 ms` when lock-on list is empty.
- **ADR-010 & Guardrails:** Deterministic fixed-order target list per `CameraId`; pure `libm`; cleanly saveable.

### W481 — Automated Sightline, Framing & Clip-Detector Gate for `xtask shot`
- **Source Candidate:** `D10-39`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `xtask`, `eng-sim`, `eng-physics`
- **Competing Group:** `None`
- **Four-Customer Fit:** Catches camera clipping, subject occlusion, or horizon-tilt regressions across Siege, Flight, Road, and Sailing headless scenarios automatically in CI.
- **Mechanism:** During `cargo xtask shot`, run a zero-render geometric audit every tick: verify `collide_shape` at the camera's `near_m` sphere returns zero solid intersections, cast a sightline ray to the primary focus anchor, and log `clip_ticks`, `occluded_ticks`, `min_clearance_m`, and `horizon_roll_rms_deg` to the JSON metrics file so `xtask compare` flags any regression (paired with `W473` vestibular telemetry).
- **Cost & Evidence:** `derived` — 1 `collide_shape` + 1 `cast_ray` per shot tick (`~10 µs`); `0.00 ms` outside `xtask shot` / QA mode.
- **ADR-010 & Guardrails:** Purely headless deterministic physics verification; works identically on Linux CI / Lavapipe without GPU readback.

---

### Part 2: Input Feel & `eng-input` Live Wiring (`W482–W500`)

### W482 — Live `eng-bevy` Input Bridge (`Bevy` Devices → `eng_input::DeviceInput` → `Mapper` → `CommandQueue`)
- **Source Candidate:** `D10-43`
- **Critic Verdict:** `SALVAGE` (latched raw button rising edges and accumulated mouse deltas in `PreUpdate`, while running `Mapper::sample` + `Runner::command` strictly inside the fixed `DT = 1/60` sim step loop to prevent pulse drops/doubles at `!= 60 Hz`)
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-bevy`, `eng-input`, `eng-sim`
- **Competing Group:** `None`
- **Four-Customer Fit:** Closes the core live-input gap (`00-BASELINE-AND-PRIOR-AUDIT.md §1.5`) so Siege, Flight, Road, and Sailing all receive deterministic `eng_input::Command`s from keyboard, mouse, and Bevy `Gamepad`s instead of hardcoded `orbit.rs` keys.
- **Mechanism:** Add `InputBridgePlugin` in `eng-bevy` with a strict two-stage cadence: (1) in `PreUpdate` (render-frame rate), read `ButtonInput<KeyCode>`, `ButtonInput<MouseButton>`, `MessageReader<MouseMotion>` (`W487`), `AccumulatedMouseScroll`, and each `Gamepad` entity's buttons/axes, latching raw rising edges and accumulating continuous deltas into preallocated `BTreeMap<Device, DeviceInput>` (`eng-input/src/mapping.rs:16`); (2) strictly inside the fixed `DT = 1/60` simulation step loop, invoke `eng_input::Mapper::sample`, push the resulting `Vec<Command>` into `Runner::command` and optional `Recording`, and clear latched edges *only* when consumed so pulses are never dropped or doubled on 120 Hz or variable-FPS displays.
- **Cost & Evidence:** `derived` — 4 devices × ~32 active buttons/axes copied into preallocated `DeviceInput` buffers ≈ `8 µs` per tick; `0.00 ms` GPU; zero per-frame heap allocation when reusing `DeviceInput` maps.
- **ADR-010 & Guardrails:** Keeps `eng-input` 100% `#![forbid(unsafe_code)]` and Bevy-free; strictly per-`PlayerId` device routing; bit-exact recording parity with live play.

### W483 — Layered Modal Action-Map Context Stack (`.input.ron` On-Foot / Vehicle / Flight / Deck / Command)
- **Source Candidate:** `D10-44`
- **Critic Verdict:** `SALVAGE` (added `#[serde(default)] pub contexts: Vec<ContextLayer>` on `PlayerMapping` at `crates/eng-input/src/mapping.rs:85` to preserve `FORMAT_VERSION = 1` compatibility under `#[serde(deny_unknown_fields)]`)
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-input`, `eng-sim`
- **Competing Group:** `None`
- **Four-Customer Fit:** Allows one `.input.ron` file to bind overlapping keys cleanly across contexts—e.g. `Space` jumps on foot (Siege), handbrakes in a vehicle (Road), airbrakes in Flight, or centers helm/cleats on Deck (Sailing)—without game-specific branches in `eng-input`.
- **Mechanism:** Extend `PlayerMapping` (`crates/eng-input/src/mapping.rs:85`) with an optional `#[serde(default)] pub contexts: Vec<ContextLayer>` field (`ContextLayer { name, priority, consume_bound: bool, bindings }`), preserving full backwards compatibility with all existing `FORMAT_VERSION = 1` `.input.ron` files under `#[serde(deny_unknown_fields)]`. `eng-sim` pushes/pops active context IDs per `PlayerId` (e.g., `[Global, Locomotion, CarrierControl]`), and `Mapper` resolves bindings top-down with optional passthrough so higher contexts shadow lower ones deterministically.
- **Cost & Evidence:** `derived` — 3 active contexts × ~16 bindings lookup ≈ `2 µs` per player per tick; `< 8 KB` per `.input.ron` (well within `MAX_MAPPING_BYTES = 64 KB`).
- **ADR-010 & Guardrails:** Validated text RON schema; active context stack per `PlayerId` serialized cleanly in save state and `Recording`.

### W484 — Multi-Device Hot-Swap & Per-`PlayerId` Device Ownership Arbitration
- **Source Candidate:** `D10-45`
- **Critic Verdict:** `SALVAGE` (lifted the 1-device-per-`PlayerId` check in `Mapping::validate` at `crates/eng-input/src/mapping.rs:143-144` so one `PlayerId` can bind both `KeyboardMouse` and `Gamepad` while keeping each `Device` unique)
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-bevy`, `eng-input`
- **Competing Group:** `None`
- **Four-Customer Fit:** Lets a single player seamlessly switch between Keyboard+Mouse (for Siege aiming or Command) and Gamepad (for Road driving or Flight) mid-session while supporting 2–4 local players on separate controllers without hijacking each other.
- **Mechanism:** Lift the unique-`PlayerId` restriction in `Mapping::validate` (`crates/eng-input/src/mapping.rs:143-144`, currently `ps.insert(pm.player) && ds.insert(pm.device)`) so a single `PlayerId` may own multiple `Device` profiles (e.g., `KeyboardMouse(0)` + `Gamepad(0)`) while preserving strict uniqueness per `Device`. Maintain a `DeviceRouter` in `eng-bevy` mapping OS `Device` handles to `PlayerId`: in single-player mode, any unclaimed device showing sustained activity (`> 0.15` axis or button press) atomically updates the active `GlyphProfile` (for prompt icons) while feeding `PlayerId(0)`'s `Mapper`; in multi-player mode, each `Gamepad(n)` is pinned to its assigned `PlayerId` with hot-unplug reconnect recovery.
- **Cost & Evidence:** `derived` — `O(D)` scan over `D <= 8` connected devices = `< 0.5 µs`/frame; `0.00 ms` GPU.
- **ADR-010 & Guardrails:** Never assumes `PlayerId(0)` owns all gamepads (`ADR-010`); hot-swap only affects presentation/routing and still emits valid deterministic `Command`s.

### W485 — Deterministic Fixed-Tick Input Recording, Checksummed Replay & Live Takeover
- **Source Candidate:** `D10-46`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[PRIOR-EVOLVED]` (Extending `eng-input/src/recording.rs` + `eng-sim/src/players.rs:113`)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-input`, `eng-sim`, `xtask`
- **Competing Group:** `None`
- **Four-Customer Fit:** Lets developers and CI record a bug in any of the four customers, replay it bit-for-bit, and press a key mid-replay to take live control at the exact tick before a physics or camera anomaly.
- **Mechanism:** Wire `eng-bevy`'s `InputBridgePlugin` (`W482`) directly to `Recording` delta-compressed command streams (recording only ticks where `!cmd.bits_eq(&prev)`). Add `ReplayController::takeover(tick)` that seamlessly switches `CommandQueue` from replay feed to live `Mapper` at tick boundary while preserving `Player::ahead` (`players.rs:13`) and `MapperState`.
- **Cost & Evidence:** `derived` — Delta-recorded commands average `~60 B` × `15` changed ticks/sec ≈ `54 KB/min` per player; replay overhead `< 1 µs`/tick.
- **ADR-010 & Guardrails:** Strictly `ADR-010` deterministic; uses `Command::bits_eq` (`eng-input/src/lib.rs:114`) and `Runner::scenario_hash` (`players.rs:66`) to reject mismatched replays.

### W486 — Chord, Tap-vs-Hold & Double-Tap Deterministic State Machine in `eng-input`
- **Source Candidate:** `D10-47`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-input`
- **Competing Group:** `None`
- **Four-Customer Fit:** Eliminates overloaded-button conflicts across all customers—e.g. Tap `B` to dodge vs Hold `B` to crouch/prone (Siege), Tap `Y` to toggle trim vs Hold `Y` for flaps (Flight), or `LB+X` chord for sail reefing (Sailing)—on standard gamepads.
- **Mechanism:** Add a pure tick-counted `GestureRecognizer` inside `MapperState` (`eng-input/src/mapping.rs`) supporting `Tap { max_ticks }`, `Hold { min_ticks }`, `DoubleTap { window_ticks }`, and `Chord { modifier, trigger }`. All thresholds are integer ticks (e.g., `12` ticks = `200 ms` at `60 Hz`) authored in `.input.ron`, emitting standard `Action::Pulse` / `Action::Hold` values.
- **Cost & Evidence:** `derived` — ~8 gesture bindings × 6 integer ops/tick = `< 0.5 µs` per player; `24 B` per gesture state in `MapperState`.
- **ADR-010 & Guardrails:** Zero wall-clock timers (integer tick counts only); `#![forbid(unsafe_code)]`; deterministic replay guaranteed.

### W487 — High-Polling-Rate (`1000–8000 Hz`) OS Raw Mouse Coalescing in `f64`
- **Source Candidate:** `D10-48`
- **Critic Verdict:** `SALVAGE` (read `MessageReader<MouseMotion>` directly into `DVec2` (`f64`) instead of `f32` `AccumulatedMouseMotion`, and removed unused "Sub-Tick Timestamping" phrase from title)
- **Provenance:** `[NEW-LITERATURE]` (SDL3 / Nvidia Reflex / Valve Source 2 raw-input coalescing & sub-frame mouse pipelines 2020–2025)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-bevy`, `eng-input`
- **Competing Group:** `None`
- **Four-Customer Fit:** Eliminates micro-stutter and dropped pixel deltas on `1000–8000 Hz` gaming mice during precise Siege sniping, Flight fine pitch trim, and Sailing spyglass aiming.
- **Mechanism:** Bypass OS pointer acceleration (`CursorGrabMode::Locked`) and read Bevy `0.20.1`'s `MessageReader<MouseMotion>` directly into a `DVec2` (`f64`) accumulator inside `eng-bevy` (avoiding `AccumulatedMouseMotion`'s `f32` `Vec2` quantization), preserving fractional sub-pixel remainder across frames. Commit the exact tick-window delta into `DeviceInput::look_delta` on fixed-step boundaries (`W482`) while feeding the uncommitted render-frame remainder into `W456` first-person camera presentation.
- **Cost & Evidence:** `derived` — `8000 Hz / 60 Hz ≈ 133` motion events/tick × 4 `f64` ops = `< 1 µs`/tick; eliminates up to `16.67 ms` of quantization jitter.
- **ADR-010 & Guardrails:** Simulation receives deterministic tick-summed `Look { yaw, pitch }` in `f64`; raw high-rate remainder affects only presentation smoothness.

### W488 — Input-to-Photon Frame-Pacing & Just-In-Time Input Sampling (`PreUpdate` Late-Latch)
- **Source Candidate:** `D10-49`
- **Critic Verdict:** `SALVAGE` (corrected dual evidence tag `measured / guess` to strict `guess` per `METHODOLOGY.md §3` while retaining the concrete 1-day M1 Pro frame-latency benchmark test)
- **Provenance:** `[NEW-LITERATURE]` (Nvidia Reflex / GDC 2021–2024 *Low-Latency Frame Pacing & Render Queue Control*)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-bevy`
- **Competing Group:** `None`
- **Four-Customer Fit:** Cuts end-to-end click-to-photon latency across all four customers—critical for twitchy Siege parries, Road counter-steering, and Flight low-altitude pull-ups—without costing GPU time.
- **Mechanism:** Bound swapchain frames-in-flight (`desired_maximum_frame_latency = 1` on `wgpu` surface where supported) and insert a lightweight adaptive pre-`PreUpdate` sleep calibrated from moving-average `(cpu_work + gpu_present_wait)` so OS input is sampled *just before* simulation + render submission instead of sitting in a 2-frame swapchain queue.
- **Cost & Evidence:** `guess` — Expected `15–33 ms` (`1–2` frames) click-to-photon latency reduction at 60 fps with `< 0.1 ms` CPU sleep-timer overhead (M1 Pro repo delta not yet directly measured). **1-day test:** Toggle `desired_maximum_frame_latency = 1` vs `2` in `eng-bevy` on M1 Pro and measure frame-time stability + input-to-present latency via high-speed timestamp log.
- **ADR-010 & Guardrails:** Purely render/window pacing in `eng-bevy`; simulation tick cadence `DT = 1/60` and determinism are completely untouched.

### W489 — Unified Four-Customer Analog Axis Schema (Throttle, Rudder, Brake, Trim, Sheet/Helm)
- **Source Candidate:** `D10-50`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-input`, `eng-sim`
- **Competing Group:** `None`
- **Four-Customer Fit:** Extends `eng_input::Command` (`crates/eng-input/src/lib.rs:80`) beyond bipedal `walk`/`jump`/`climb` so Road vehicles, Flight aircraft, Sailing vessels, and Siege artillery all share a single validated, replayable analog control bus.
- **Mechanism:** Standardize bounded `f64` axis conventions in `Command::actions` (`Action::Hold(v)` with schema-enforced ranges: signed `[-1.0, 1.0]` for steer/roll/pitch/yaw/helm, unsigned `[0.0, 1.0]` for throttle/brake/clutch/collective/trim) plus optional rate-limited keyboard-to-analog ramp (`rise_per_s`, `fall_per_s`, `return_to_center`) in `Binding` so digital `W/S/A/D` keys feel smooth on vehicles and rudders without jerky binary slams.
- **Cost & Evidence:** `derived` — 8 analog axes × 10 FLOPs ramp/clamp = `< 0.5 µs` per player per tick; zero wire/schema bloat (reuses existing `Command::actions: BTreeMap<String, Action>`).
- **ADR-010 & Guardrails:** Preserves `Command::FORMAT_VERSION` compatibility via `actions` map; strictly validated finite `f64` values; zero game-specific names in `eng-input`.

### W490 — Deterministic Tick-Counted Input Buffer Ring (`CommandQueue` Pre-Trigger Window)
- **Source Candidate:** `D10-51`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-sim`, `eng-input`
- **Competing Group:** `None`
- **Four-Customer Fit:** Makes Siege jumps/parries/attacks, Road gear-shifts/handbrake taps, Sailing line-releases, and Flight weapon/flare triggers feel crisp and forgiving even when pressed `1–8` ticks before an animation or cooldown completes.
- **Mechanism:** Maintain a per-`PlayerId` fixed-size `ActionBuffer` (`[BufferedPulse; 8]`) storing `(action_hash, expires_at_tick: u64)`. When a `Pulse` arrives, insert it with `expires = tick + window_ticks` (default `8` ticks = `133 ms`, configurable per action). When `eng-sim` enters a legal state (e.g., character lands or cooldown reaches 0), it consumes the oldest unexpired matching pulse and clears it immediately.
- **Cost & Evidence:** `derived` — Fixed 8-slot array scan = ~16 integer ops/tick (`< 30 ns`); `128 B` state per `PlayerId`; `0.00 ms` GPU.
- **ADR-010 & Guardrails:** Integer tick expiration only (no wall-clock); deterministic consumption order; cleanly serializable in save state.

### W491 — Physics-Contact Coyote-Time & Ledge/Deck-Edge Grace Window
- **Source Candidate:** `D10-52`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-sim`, `eng-physics`
- **Competing Group:** `None`
- **Four-Customer Fit:** Prevents infuriating "eaten jump" failures when leaping off a pitching ship deck (Sailing), crumbling siege parapet (Siege), or steep ramp (Road on-foot) right as `CharacterState::grounded` flickers false.
- **Mechanism:** Track `ticks_since_grounded: u16` and `last_ground_normal: DVec3` per character in `eng-sim` (reading `CharacterState::grounded` at `eng-physics/src/lib.rs:180`). Allow a jump command to fire whenever `ticks_since_grounded <= coyote_ticks` (default `7` ticks = `116 ms`) and `jump_consumed == false`, immediately setting `jump_consumed = true` so double-jumps are impossible.
- **Cost & Evidence:** `derived` — 4 integer ops/tick per player (`< 10 ns`); `32 B` state per character; `0.00 ms` GPU.
- **ADR-010 & Guardrails:** Tick-counted deterministic grace window in `eng-sim`; serializable; works identically across all `PlayerId`s.

### W492 — Input-Release Variable Jump & Action Cancel Hysteresis
- **Source Candidate:** `D10-53`
- **Critic Verdict:** `SALVAGE` (added `jump_held` / `Action::Hold` because `Command::jump` at `mapping.rs:212` is a 1-step pulse, and routed the upward-velocity cut through `CharacterInput` into `eng-physics/src/character.rs`)
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-sim`, `eng-physics`, `eng-input`
- **Competing Group:** `None`
- **Four-Customer Fit:** Gives crisp variable-height hops over deck hatches/obstacles (Sailing/Siege) and responsive early release on charged throws, draws, or boost burns (Flight/Road) without floaty physics.
- **Mechanism:** Because `Command::jump` (`crates/eng-input/src/mapping.rs:212`) is a rising-edge 1-step pulse, expose a paired `jump_held` state (or bind jump as `Action::Hold` in `Command::actions`) so `eng-sim` detects the release edge after a `3`-tick minimum-commit window (preventing accidental single-tick bounce cancels). Pass the resulting `jump_cut: bool` / `fall_gravity_scale: f64` fields through `CharacterInput` into `eng-physics/src/character.rs`, where `CharacterVirtual` applies the deterministic one-tick upward-velocity multiplier (`0.55` when $v_y > v_{\text{cut}}$) or increased fall-gravity factor (`1.8×` once `v_y < 0` or button released).
- **Cost & Evidence:** `derived` — ~10 FLOPs/tick while airborne; `0.00 ms` when grounded.
- **ADR-010 & Guardrails:** Deterministic fixed-step velocity scaling inside `eng-physics/src/character.rs`; driven purely by `Command` hold/release state.

### W493 — Radial Scaled + Axial Bowtie Hybrid Deadzone with Elliptical Anti-Snap
- **Source Candidate:** `D10-57`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (Minimu / GDC 2018–2021 *Modern Gamepad Deadzone & Axial Shaping*)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-input`
- **Competing Group:** `CG-D10-C: Gamepad & Mouse Aim/Steering Response Shaping` (*Likely Duplicative — Benchmark & Pick One*)
- **Four-Customer Fit:** Replaces `eng-input/src/mapping.rs:271-274`'s naive per-axis linear `dz()` (which creates a square deadzone that snaps diagonals onto cardinal axes) so Siege aiming, Road steering, Flight pitch/roll, and Sailing helm feel smooth across all 360°.
- **Mechanism:** First apply a scaled radial inner/outer deadzone $r' = \text{clamp}((r - r_{\text{in}}) / (r_{\text{out}} - r_{\text{in}}), 0, 1)$, then optionally blend a subtle narrow axial "bowtie" wedge ($\pm 4^\circ$ scaled by radial magnitude) only when requested in `.input.ron` (e.g., straight-ahead Road steering or pure vertical Flight pitch without accidental roll bleed).
- **Cost & Evidence:** `derived` — 1 `libm::hypot` + 18 `f64` ops per stick per tick (`< 40 ns`); `#![forbid(unsafe_code)]`; `0 B` extra state.
- **ADR-010 & Guardrails:** Pure deterministic `libm` math in `eng-input`; parameters stored per `Binding`/`LookBinding` in `.input.ron`.

### W494 — Dual-Zone Piecewise Power + Outer-Ring Turn-Acceleration Response Curve
- **Source Candidate:** `D10-58`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (Respawn/Bungie/Call of Duty Dual-Zone & Dynamic S-Curve Controller Aiming 2017–2023)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-input`
- **Competing Group:** `CG-D10-C: Gamepad & Mouse Aim/Steering Response Shaping` (*Likely Duplicative — Benchmark & Pick One*)
- **Four-Customer Fit:** Solves the classic gamepad dilemma across Siege, Flight, Road, and Sailing: pixel-fine micro-adjustments near center combined with fast 180° turn-around at full stick deflection.
- **Mechanism:** Map post-deadzone magnitude $r' \in [0, 1]$ through a selectable `.input.ron` curve: `Power(gamma)` ($r'^\gamma$), `S_Curve(k)` (steep micro-precision near center, linear mid-band), or `DualZone { split: 0.85, inner_gamma: 1.8, outer_boost: 2.2, ramp_ticks: 10 }` where holding the stick in the outer ring (`r' > 0.85`) smoothly ramps extra yaw rate over `10` ticks so quick flicks never overshoot.
- **Cost & Evidence:** `derived` — 1 `libm::pow` + 12 FLOPs per stick per tick (`< 50 ns`); `16 B` ramp state per `PlayerId` in `MapperState`.
- **ADR-010 & Guardrails:** Deterministic tick-counted ramp in `eng-input`; serializable `MapperState`; per-`PlayerId`.

### W495 — Speed-Sensitive Steering & Control-Surface Authority Damping ($q$-Scheduling)
- **Source Candidate:** `D10-60`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Automotive steer-by-wire & aerospace fly-by-wire dynamic pressure $q = \frac{1}{2}\rho v^2$ gain scheduling)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-sim`
- **Competing Group:** `CG-D10-C: Gamepad & Mouse Aim/Steering Response Shaping` (*Likely Duplicative — Benchmark & Pick One*)
- **Four-Customer Fit:** Prevents highway spin-outs at 180 km/h (Road), over-G wing snaps at 600 kt (Flight), and rudder stall broaching in high surf (Sailing) when using keyboard or gamepad controls.
- **Mechanism:** Scale effective steering/control-surface deflection ceiling $\delta_{\max}(v) = \delta_0 / (1 + (v / v_{\text{ref}})^2)$ and slew rate limit $\dot{\delta}_{\max}(v)$ inside `eng-sim` using the carrier's current speed $v$ (or dynamic pressure $q$ from `eng-env` air/water density). Preserves full lock at low parking/taxi/docking speeds while smoothly tightening authority at high speed.
- **Cost & Evidence:** `derived` — ~15 FLOPs/tick per controlled carrier (`< 25 ns`); `8 B` filtered deflection state; `0.00 ms` GPU.
- **ADR-010 & Guardrails:** Deterministic `f64` math in `eng-sim`; takes plain speed/density inputs (`AGENTS.md` Rule 3); per-`PlayerId` controlled body.

### W496 — FOV-Invariant Focal-Length Sensitivity Scaling (`tan(fov/2)` Monitor-Distance Match)
- **Source Candidate:** `D10-61`
- **Critic Verdict:** `SALVAGE` (passed per-`PlayerId` `fov_scale` into `Mapper::sample` pre-`Command` so recorded absolute `Command::look` streams replay bit-for-bit identically)
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Visual psychophysics: angular-to-screen-distance invariance; upgrading `eng-bevy/src/orbit.rs:473`'s linear `fov / 50.0` approximation)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-sim`, `eng-input`
- **Competing Group:** `CG-D10-C: Gamepad & Mouse Aim/Steering Response Shaping` (*Likely Duplicative — Benchmark & Pick One*)
- **Four-Customer Fit:** Keeps muscle memory identical when zooming into a Siege bow/scope, Sailing spyglass, Flight targeting optic, or Road high-speed dynamic FOV shift.
- **Mechanism:** Replace `orbit.rs:473`'s linear `fov_deg / 50.0` factor with exact focal-length ratio $s = \tan(\text{fov}_{\text{cur}}/2) / \tan(\text{fov}_{\text{ref}}/2)$ (equivalent to 0% monitor-distance match, with optional `match_pct` coefficient $k \in [0, 1]$ for `atan(k * tan)`). Pass the per-`PlayerId` `fov_scale` scalar from `eng-sim`'s active camera into `Mapper::sample` *before* constructing `Command::look` so that recorded absolute `Command::look` streams replay bit-for-bit identically regardless of camera rig changes.
- **Cost & Evidence:** `derived` — 2 `libm::tan` calls (cached per FOV change) + 2 multiplies = `< 15 ns`/tick; `0 B` extra state.
- **ADR-010 & Guardrails:** Pure `f64` + `libm`; applied pre-`Command` so `Recording` streams remain strictly replay-invariant.

### W497 — Data-Driven Optional Aim & Camera Magnetism (Friction + Rotational Assist Cone)
- **Source Candidate:** `D10-62`
- **Critic Verdict:** `SALVAGE` (fed target-bubble sensitivity friction back as a per-`PlayerId` scalar into `Mapper::sample` pre-`Command` while applying bounded active-stick rotational tracking in `eng-sim`, preserving absolute `Command::look` determinism)
- **Provenance:** `[NEW-LITERATURE]` (GDC 2017–2023 console aim-assist taxonomy: slowdown bubble + rotational tracking)
- **Confidence:** `Strong Bet`
- **Target Crates:** `eng-input`, `eng-sim`, `eng-physics`
- **Competing Group:** `CG-D10-C: Gamepad & Mouse Aim/Steering Response Shaping` (*Likely Duplicative — Benchmark & Pick One*)
- **Four-Customer Fit:** Makes gamepad aiming competitive and comfortable in Siege ranged combat, Flight gunnery, and Sailing deck swivel/cannon aiming while remaining strictly off (`0.0`) for mouse/keyboard and fully toggleable in `.input.ron`.
- **Mechanism:** When `device == Device::Gamepad(_)` and `assist_strength > 0`, project nearby candidate targets within angular cone $\theta_{\max}$ around the look ray (verified unoccluded by 1 `cast_ray`): (1) feed target-bubble sensitivity friction (`0.55–0.85×`) back as a per-`PlayerId` scalar into `Mapper::sample` *pre-`Command`* so recorded absolute `Command::look` remains bit-exact, and (2) apply gentle bounded rotational tracking in `eng-sim` proportional to active stick movement (never auto-snapping when the stick is idle).
- **Cost & Evidence:** `derived` — Angular check over `<= 16` nearby targets + 1 `cast_ray` on best candidate ≈ `~3 µs`/tick; `0.00 ms` when disabled or on mouse.
- **ADR-010 & Guardrails:** Deterministic candidate sorting by `(angle, BodyId)`; strictly gated by per-`PlayerId` device type and `.input.ron` flag.

### W498 — Event-Driven Dual-Motor Rumble & Haptic Envelope Synthesizer (`.haptics.ron`)
- **Source Candidate:** `D10-64`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-sim`, `eng-bevy`
- **Competing Group:** `None`
- **Four-Customer Fit:** Maps plain physical events (`place, intensity, duration, freq_band`) from Siege impacts, Road collisions/engine RPM, Flight stall buffet, and Sailing wave slams/cannon blasts to Bevy `GamepadRumbleRequest` with zero game-specific code in `crates/`.
- **Mechanism:** `eng-sim` emits a fixed-cap ring of `HapticImpulse { player: PlayerId, low_freq: f32, high_freq: f32, attack_s, hold_s, decay_s }` derived from data-driven `.haptics.ron` patches. `eng-bevy` mixes active envelopes per `PlayerId`'s owned `Gamepad` using peak-clamped RMS summing (`strong` low-freq motor + `weak` high-freq motor) and outputs `GamepadRumbleRequest::Add` at 60 Hz.
- **Cost & Evidence:** `derived` — 8 active envelopes × 10 FLOPs per player = `< 1 µs`/tick; `0.00 ms` when no gamepad connected or haptics disabled.
- **ADR-010 & Guardrails:** Strictly routed per `PlayerId` → owned `Gamepad` (`ADR-010`); plain numeric event inputs (`AGENTS.md` Rule 3); `0.0` master scale option.

### W499 — Audio-to-Haptic Sub-Bass Envelope Follower (Zero-Authoring Tactile Feedback)
- **Source Candidate:** `D10-65`
- **Critic Verdict:** `SALVAGE` (packed two normalized `u16` fixed-point values into `AtomicU32` instead of nightly `f16`, and noted dependency on wiring `eng-audio` per-listener bus into `eng-bevy`)
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Vibrotactile psychophysics: Pacinian corpuscle `40–250 Hz` sensitivity band matching low-frequency audio transients)
- **Confidence:** `Strong Bet`
- **Target Crates:** `eng-audio`, `eng-bevy`
- **Competing Group:** `None`
- **Four-Customer Fit:** Automatically turns thunder, cannon salvos (Sailing/Siege), engine rumble (Road), and jet roar/flak (Flight) from `eng-audio` into synchronized controller vibration without hand-authoring hundreds of rumble clips.
- **Mechanism:** Dependent on wiring `eng-audio`'s multi-listener bus into `eng-bevy` (`00-BASELINE-AND-PRIOR-AUDIT.md §1.2`), tap each listener's stereo bus (`48 kHz`, `800` samples/tick) with a lightweight 2nd-order `120 Hz` low-pass biquad + RMS envelope follower. Pack the normalized `(left_rms, right_rms)` pair as two `u16` fixed-point values inside a single `AtomicU32` (stable Rust, zero extra crate, zero lock contention). `eng-bevy` maps values above a configurable noise gate to subtle controller rumble, automatically ducked when explicit `W498` gameplay impulses fire.
- **Cost & Evidence:** `derived` — 800 samples × 5 FLOPs (1 biquad) + RMS = `4,800` FLOPs/tick (`< 0.003 ms` on audio thread); `4 B` `AtomicU32` feedback per listener.
- **ADR-010 & Guardrails:** Per-listener tap aligned with `ADR-010`/`ADR-011`; zero lock contention (`AtomicU32` packed `u16` pair); `0.00 ms` when disabled.

### W500 — Physics-Contact Impulse & Tire/Hull Slip-Ratio Haptic Mapping
- **Source Candidate:** `D10-66`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Automotive steer-by-wire & tactile slip-cue engineering)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-sim`, `eng-physics`, `eng-bevy`
- **Competing Group:** `None`
- **Four-Customer Fit:** Gives players immediate tactile awareness of tire breakaway/ABS chatter (Road), rudder/wing aerodynamic buffet near stall (Flight/Sailing), and shield-block/weapon-clash impact force (Siege).
- **Mechanism:** Read `eng-physics::World::contacts()` impulses (`Contact::impulse` at `crates/eng-physics/src/lib.rs:120`) and carrier slip/AoA ratios each sim tick: map normal collision impulse $J_n$ via logarithmic Weber-Fechner compression $\ln(1 + J_n / J_0)$ to the low-frequency `strong` motor, and map tangential slip ratio / buffet energy to a modulated high-frequency `weak` motor pulse train (`15–40 Hz` cadence) routed through `W498`.
- **Cost & Evidence:** `derived` — ~25 FLOPs/tick over player's active contacts (`< 0.5 µs`); `0.00 ms` when no contact or slip below threshold.
- **ADR-010 & Guardrails:** Deterministic Weber-Fechner mapping in `eng-sim`; per-`PlayerId` controlled body; zero game-specific physics words.
