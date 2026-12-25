# eng-ik Design & Architecture

This document records the mathematical formulations, architectural trade-offs, integration contracts, performance characteristics, and open questions for `crates/eng-ik` (M3 Job G5 & Gate 6 in `docs/specs/SPEC-M3-any-game.md`).

---

## 1. Module Architecture

```
crates/eng-ik/src/
  error.rs      IkError (thiserror) + finite / positive / range / unit-vector / quat validators
  math.rs       Pure-libm deterministic vector, Shepperd basis->quat, SLERP, quintic & critically-damped helpers
  two_bone.rs   Exact analytical 3D 2-bone limb IK with C^1 asymptotic soft-extension damping
  foot_lock.rs  Moving-frame foot-locking, look-ahead ground probes, ankle ROM alignment, pelvis drop, Gate 6 audit
  ladder.rs     Procedural 50-90 deg ladder climbing 4-limb IK on static or rolling MovingFrames
  blend.rs      6-state critically-damped locomotion weight blender + SLERP/NLERP pose & additive layer blending
  lib.rs        Re-exports + 17 textbook, Gate 5/6, RON, error-path, and bit-exact determinism tests
```

All public symbols obey **M3 Gate 1** (zero domain-specific or game-specific vocabulary) and **no-Bevy simulation isolation** (dependencies are strictly `eng-core`, `glam`, `libm`, `ron`, `serde`, `thiserror`).

---

## 2. Mathematical Formulations & Published References

### 2.1 Pure-`libm` Determinism (`src/math.rs`)
Standard `f64::sin`, `f64::cos`, `f64::acos`, `f64::atan2`, and `f64::exp` in Rust's `std` call the host OS C math library (`glibc` on Linux, `libSystem` on macOS, `UCRT` on Windows), which can differ by 1 ULP across platforms. Because `glam::DQuat::from_axis_angle` and `glam::DQuat::slerp` call `std` trig internally, `eng-ik` routes **every** transcendental and quaternion construction through pure-Rust `libm`:
- Basis-to-quaternion extraction uses **Shepperd's branch-optimal method** (Shepperd 1978, *Quaternion from Rotation Matrix*, J. Guidance and Control 1(3):223–224) with `libm::sqrt`, avoiding trigonometric conversion entirely.
- Flexion angles use `libm::atan2(|e1 x e2|, e1 . e2)` rather than `acos(e1 . e2)` to preserve full 53-bit mantissa precision near straight (`0 rad`) and fully folded (`pi rad`) configurations.

### 2.2 Analytical 2-Bone Limb IK & $C^1$ Soft-Extension Damping (`src/two_bone.rs`)
Reference: Aristidou, Lasenby, Chrysanthou & Shamir (2018), *Inverse Kinematics Techniques in Computer Graphics: A Survey*, Computer Graphics Forum 37(6); Kenwright (2012).

Given segment lengths $L_1, L_2 > 0$, maximum reach $L_{\max} = L_1 + L_2$, raw target distance $d_{\text{raw}} = \|\mathbf{t} - \mathbf{r}\|$, and soft threshold $d_{\text{soft}} = r_s L_{\max}$ ($r_s \in (0.5, 1.0]$, default $0.985$):

1. **Asymptotic soft-extension reach** ($C^1$-continuous at $d_{\text{soft}}$, strictly $< L_{\max}$ for all finite $d_{\text{raw}}$):
   $$d_{\text{eff}}(d) = \begin{cases} \max(d, d_{\min}) & d \le d_{\text{soft}} \\ d_{\text{soft}} + \Delta_a \left(1 - \exp\!\left(-\dfrac{d - d_{\text{soft}}}{\Delta_a}\right)\right) & d > d_{\text{soft}} \end{cases}$$
   where $\Delta_a = 0.99\,(L_{\max} - d_{\text{soft}})$.
   - Continuity: $d_{\text{eff}}(d_{\text{soft}}^+) = d_{\text{soft}}$ and $d'_{\text{eff}}(d_{\text{soft}}^+) = e^0 = 1 = d'_{\text{eff}}(d_{\text{soft}}^-)$.
   - Strictly bounded: $\sup_d d_{\text{eff}}(d) = d_{\text{soft}} + 0.99\,(L_{\max} - d_{\text{soft}}) < L_{\max}$, preventing exact collinearity (`bend_angle == 0`) or division-by-zero pops even at arbitrary over-reach.
   - Zero error (`< 1e-9 m`) for all reachable targets inside $d_{\text{soft}}$.

2. **Law of Cosines reconstruction**:
   $$\cos\alpha = \text{clamp}\!\left(\frac{L_1^2 + d_{\text{eff}}^2 - L_2^2}{2 L_1 d_{\text{eff}}},\, -1,\, 1\right), \quad \sin\alpha = \sqrt{\max(0,\, 1 - \cos^2\alpha)}$$
   $$\mathbf{m} = \mathbf{r} + L_1 (\cos\alpha\,\hat{\mathbf{u}} + \sin\alpha\,\hat{\mathbf{p}}_\perp), \quad \mathbf{e} = \mathbf{r} + d_{\text{eff}}\,\hat{\mathbf{u}}$$
   Bone world rotations are computed by aligning the bind frame $(\hat{\mathbf{a}}_b, \hat{\mathbf{p}}_b)$ to $(\hat{\mathbf{a}}_w, \hat{\mathbf{p}}_w)$ using the constant IK-plane normal $\hat{\mathbf{n}} = \text{norm}(\hat{\mathbf{u}} \times \hat{\mathbf{p}}_\perp)$ so bone twist remains smooth even near full extension.

### 2.3 Moving-Frame Foot-Locking & Pelvis Vertical Drop (`src/foot_lock.rs`)
1. **Platform-local anchoring:** Mirrors `eng-physics`'s `Footing` architecture (`crates/eng-physics/src/character.rs`). When a foot enters `Stance::Planted`, its sole contact point, surface normal, and heading are stored in the supporting `MovingFrame`'s local coordinates. On every step, the target is reconstructed via `frame.point_to_world(anchor_local)`. Even under simultaneous heave, surge, sway, $\pm 15^\circ$ roll, and $\pm 10^\circ$ pitch, planted foot slide is mathematically `0.0000 mm` (`<< 20 mm` Gate 6).
2. **Zero-parallax upright drift metric:** A subtle failure mode on rolling platforms occurs if nominal hip-to-foot drift is measured in the tilted platform's XZ plane: an upright pelvis `0.88 m` above a $15^\circ$-rolled floor shifts laterally by `0.88 * sin(15 deg) = 22.8 cm` in platform-local XZ even while standing still directly over the ankles. `eng-ik` avoids this completely by measuring nominal horizontal drift strictly perpendicular to `char_up` in world space (`diff - char_up * diff.dot(char_up)`) and projecting ground probe origins down along `-char_up` to sole level before applying stride lead.
3. **Riser-clearing $C^1$ swing arc:** For normalized swing phase $u \in [0, 1]$, horizontal and chord progression use the $C^2$ quintic smoothstep $s(u) = 6u^5 - 15u^4 + 10u^3$, while vertical lift adds:
   $$\Delta y_{\text{lift}}(u) = \left(h_{\text{clear}} + \frac{1}{2}|y_{\text{end}} - y_{\text{start}}|\right) \cdot 16 u^2 (1 - u)^2$$
   At mid-swing ($u = 0.5$), the sole reaches $\max(y_{\text{start}}, y_{\text{end}}) + h_{\text{clear}}$, cleanly clearing both ascending and descending `20 cm` stair risers with zero lift-off and touch-down vertical velocity.
4. **Exact quadratic pelvis drop:** To guarantee that the lowest planted foot never floats on stairs, $30^\circ$ slopes, or rolling decks, let $d_{\text{allow}} = r_s (L_1 + L_2) - m_{\text{margin}}$ and split $\mathbf{r}_i = \mathbf{H}_i - \mathbf{A}_i$ into vertical $v_i = \mathbf{r}_i \cdot \hat{\mathbf{u}}$ and horizontal $h_i^2 = \|\mathbf{r}_i - v_i \hat{\mathbf{u}}\|^2$. For each planted leg with $h_i < d_{\text{allow}}$:
   $$\Delta y_i = \min\!\left(0,\, \sqrt{d_{\text{allow}}^2 - h_i^2} - v_i\right)$$
   Downward drop is applied immediately (preventing single-frame float on step-downs or roll gusts); upward recovery smooths exponentially (`pelvis_rise_tau_s = 0.08 s`).
5. **Post-IK Gate 6 telemetry:** `FootSolver` audits the **post-IK reconstructed sole** (`leg_ik.end_pos - ankle_height * foot_up`), never the raw target, so any reachability failure or pelvis-drop deficit immediately surfaces in `max_planted_vertical_error_m` and `max_planted_slide_m`.

### 2.4 Procedural Ladder Climbing (`src/ladder.rs`)
Matches M3 Gate 5 (`50 deg ..= 90 deg` ladder pitch on a platform rolling `15 deg`):
- Orthonormal platform-local basis:
  $$\hat{\mathbf{r}}_{\text{up}} = \sin(\theta)\,\hat{\mathbf{y}} - \cos(\theta)\,\hat{\mathbf{f}}, \quad \hat{\mathbf{n}}_{\text{out}} = \cos(\theta)\,\hat{\mathbf{y}} + \sin(\theta)\,\hat{\mathbf{f}}, \quad \hat{\mathbf{r}}_{\text{right}} = \hat{\mathbf{r}}_{\text{up}} \times \hat{\mathbf{n}}_{\text{out}}$$
- Contralateral 2-rung periodic cycle (`Left Foot + Right Hand` vs `Right Foot + Left Hand`) with `12%` dwell at each half-cycle boundary, guaranteeing at least 2 gripping limbs at every instant and 4-point double support during transitions.
- Knee and elbow pole hints point along $+\hat{\mathbf{n}}_{\text{out}}$ with outward lateral flare so joints clear rails and rungs (`> 105 mm` minimum clearance measured across `50..90 deg` and `-15..+15 deg` roll).

### 2.5 Locomotion Blending & Skeletal Pose Blending (`src/blend.rs`)
- **Critically-damped smoothing:** Uses the exact closed-form analytical solution of a critically-damped harmonic oscillator (Lowe, *Game Programming Gems 4*, 2004) with $\omega = 2 / \tau$ and `libm::exp(-omega * dt)`. Unconditionally stable for any $\Delta t \ge 0$, $C^1$-smooth, and re-normalized each step so $\sum w_i = 1.0$ to `< 1e-12`.
- **Multi-clip pose blending:** 2 active clips use exact shortest-path `libm` SLERP; 3+ active clips use dominant-weight hemisphere-aligned NLERP (order-independent and sign-consistent across quaternion double cover). Both allocating (`blend_poses`, `apply_additive_layer`) and zero-allocation (`blend_poses_into`, `apply_additive_layer_into`) APIs are provided.

---

## 3. Alternatives Considered & Why Rejected

| Decision | Alternative Considered | Why Rejected |
|---|---|---|
| **Analytical 2-bone IK** | FABRIK / CCD / Damped Least Squares Jacobian | Iterative solvers need 5–15 iterations to approach sub-millimetre accuracy, can oscillate near singularities, and cost 5–10x more CPU for 2-bone human limbs. Analytical law-of-cosines is $O(1)$, exact to `< 1e-12 m` in one pass, and gives exact closed-form $C^1$ soft-extension control. |
| **Platform-local foot anchors (`MovingFrame`)** | World-space foot pinning with velocity integration (`pos += v * dt`) | Velocity integration accumulates rotational drift (`omega x r`) and 1-frame phase lag on a rolling deck, easily exceeding Gate 6's `2 cm` ceiling during a 10 s soak. Storing anchors in `MovingFrame` local space gives `0.0000 mm` exact lock. |
| **Immediate downward pelvis drop + smoothed upward rise** | Symmetric exponential damping on pelvis height | Symmetric lag causes transient foot float on the frame a character steps down a `20 cm` stair or encounters a sudden roll wave. Asymmetric immediate-drop / smooth-rise guarantees zero float while keeping upward recovery smooth and weighty. |
| **Pure-`libm` math helpers** | Using `glam::DQuat::from_axis_angle` / `slerp` directly | `glam` delegates trig to `std` (host OS `libm`), breaking bit-exact Linux-vs-macOS replay determinism (M3 Gate 2/3). |
| **Zero-allocation `_into` pose API** | Always returning `PoseClip` with fresh `Vec` | 50 characters × 2 blends/step × 60 Hz = 6,000 heap allocations/second. Providing `_into` keeps the hot ECS loop allocation-free while keeping the ergonomic `PoseClip`-returning helpers for tools and tests. |

---

## 4. Integration Contracts

### 4.1 With `eng-core` & `eng-physics` (G4 -> G5)
- `MovingFrame::from_pose(body_id, eng_core::Pose)` wraps the supporting body's pose directly from `eng-physics` (`Character`'s grounded body pose).
- **Per-step pipeline:**
  1. Read character capsule nominal pelvis world pose, facing `DQuat`, platform-relative horizontal velocity `velocity_local`, `grounded`, `crouch_ratio`, and `climbing` state from `eng-physics`.
  2. Call `FootSolver::probe_points_world(frame, pelvis, rot, vel_local)` to obtain `(left_probe, right_probe)`.
  3. Cast two short vertical rays (or `0.06 m`-radius foot sphere casts) in `eng-physics` downward from `probe + 0.45 * up` to `probe - 0.55 * up` to produce `(left_ground, right_ground): (GroundHit, GroundHit)`.
  4. Call `FootSolver::step(dt, &frame, &input)` -> `LowerBodySolution`.
  5. Feed `LocomotionInput` into `LocomotionBlender::step(dt, &loco_input)` -> `LocomotionWeights`.
  6. If `climbing`: call `solve_ladder_ik(&ladder_spec, &frame, &climb_phase, &rig)` -> `LadderTargets`.

### 4.2 With `eng-bevy/src/animation/` (Job G5)
- `eng-bevy` samples clip tracks (`idle`, `walk`, `run`, `crouch`, `climb`, `airborne`) into reusable `PoseClip` buffers, blends via `blend_poses_into`, optionally overlays upper-body interaction deltas via `apply_additive_layer_into`, then overwrites:
  - Pelvis joint translation `+= solution.pelvis_offset_y * char_up`,
  - Left/right femur & tibia rotations from `solution.left.leg_ik` / `solution.right.leg_ik`,
  - Left/right foot world rotations from `solution.left.foot_rotation` / `solution.right.foot_rotation`,
  - On ladders, all 4 limb bone rotations + torso pose from `LadderTargets`.
- Casts `DVec3`/`DQuat` to `f32` `Vec3`/`Quat` only at the final Bevy `Transform` write boundary, preserving full `f64` determinism in simulation state.

### 4.3 With Future `eng-biomech`
- `ClimberRig` and `FootLockConfig` share standard anthropometric lengths (`upper_leg_len_m`, `lower_leg_len_m`, `upper_arm_len_m`, `lower_arm_len_m`, ankle ROM limits) that can be populated directly from a biomechanical character archetype config or fatigued/injured ROM clamps (e.g. tightening `max_ankle_pitch_rad` or `step_trigger_distance_m`).

---

## 5. Performance Notes (M1 vs x86_64 / RTX)

- Measured on a single cloud x86_64 core (`--release`): **50 full-body characters** (40 moving-deck walkers + 10 rolling-ladder climbers + 24-joint 3-clip SLERP/NLERP + masked additive layer) take **`336.28 us` per 60 Hz step** (`6.73 us`/character, **2.02%** of a `16.67 ms` frame).
- **Apple Silicon (M1/M2/M3):** `eng-ik` is 100% CPU scalar `f64` + `libm` with tiny per-character working state (~600 bytes per `FootSolver`, fitting entirely inside L1 cache). On M1 P-cores (higher single-thread IPC and faster `fsqrt` throughput than cloud virtual x86_64), 50 characters are expected to run in **~180–250 us** (~1.1–1.5% of a 60 Hz frame) on a single core, and scale linearly across Bevy's parallel task pool if hundreds of characters are active.
- **GPU / RTX:** Zero GPU work; all bone transforms upload as standard skeletal skinning palettes alongside Bevy's existing skinned mesh pipeline.

---

## 6. Open Questions for `@claude` (Opus) Review

1. **Animation-driven vs procedural foot-lock hints:** `FootSolver` currently determines `Planted <-> Swing` purely procedurally from horizontal/yaw drift (which works with zero authored clips and guarantees Gate 6 out of the box). When G5 integrates authored glTF locomotion clips, should `LowerBodyInput` also accept an optional `lock_hint: Option<(bool, bool)>` (from baked foot-contact curves) to synchronize procedural lift/plant transitions with authored stride timing, or should procedural stance drive stride phase playback?
2. **Dual-platform bridging:** Should `LowerBodyInput` eventually allow distinct `MovingFrame`s for left and right feet (`left_frame`, `right_frame`) so a character standing astride a dock and a rolling gangway locks each foot to its own moving body? The math generalizes cleanly (each `FootState` already stores `platform_id`), at the cost of passing two frames instead of one.
3. **Foot-roll / toe-pivot sub-joint:** Currently `FootSolver` outputs ankle joint position + foot sole orientation (`foot_rotation`). Would G5 benefit from an optional heel-strike / toe-off pitch curve during the first/last 15% of swing (`ToePivot` extension), or keep `eng-ik` strictly at ankle-level and handle toe cosmetics in `eng-bevy`?
4. **Crouch pelvis integration:** When a 1.8 m character crouches through a 1.5 m opening (Gate 5), `eng-physics` lowers the capsule height (and therefore `pelvis_nominal_world`). Our `FootSolver` automatically flexes the knees deeper without needing extra drop. Should `FootLockConfig` also expose a minimum knee-clearance / squat knee-flare parameter for deep crouch stances?

---

## 7. Hostile Audit & Mending Summary

A hostile test suite (`tests/hostile.rs`, 11 tests) broke 9 cases in the initial `eng-ik` implementation: running at `5.5 m/s` on a `30°` slope slid `71.51 mm` (and `51.91 mm` in the `dt/2` ramp and `243.12 mm` in a 10,000-step soak) because strict double-support prevented the stance foot from lifting during rapid strides; running at `4.5–5.5 m/s` produced `0` flight-phase frames; a physical `24 cm` heel-to-toe sole clipped `200.0 mm` into `20×28 cm` stair risers; rotating a scene by compound yaw+pitch+roll diverged by `471 mm` because velocity projection and swing lift hardcoded local `+Y`; `1e-200 m` bone lengths underflowed into `NaN` via an unsafe clamp; a `1000 m/s` impulse dragged a planted foot `149.1 m`; and a sudden `5 m` cliff drop planted a foot `4.54 m` below leg reach. All 9 breaks were mended by allowing overlapping running swings (`>= 3.0 m/s`) with speed-scaled stride lead so runners enter a genuine recurring flight phase while walking remains strictly grounded, enforcing a reachability invariant that lifts or rejects any foot outside `pelvis_allowable_reach_m` (fixing slopes, cliffs, and `1000 m/s` steps), adding multi-point `sole_length_m` (`0.24 m`) tangent-plane tread fitting plus asymmetric lift-first/advance-first $C^2$ stair swing arcs in `step_with_probe`, projecting velocity and swing lift against `char_up_local` for exact 3D SO(3) invariance, enforcing `MIN_BONE_LEN_M = 1e-6` with NaN-safe `clamp` and cancellation-free local bone directions for `100 km` precision, and trimming unused/duplicate APIs (`FootSide`, `LowerBodyInput`, dead helpers) to cut `src/` from `3,590` to `2,551` lines without weakening any of the 17 original unit tests. What is still wrong or limited: multi-point sole fitting is 1D (heel-to-toe along `char_fwd`, not a 2D convex foot polygon against sideways stair edges or narrow ledges) and only runs in `step_with_probe` (direct `step` callers must pre-filter hits), `FootSolver` still tracks one `MovingFrame` per step rather than bridging two independently moving platforms simultaneously, swinging shins/knees do not raycast around overhanging obstacles, and procedural gait timing is not yet coupled to authored animation foot-lock curves.

