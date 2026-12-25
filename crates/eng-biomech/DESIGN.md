# eng-biomech Design Document

## 1. Purpose & Architectural Position

`eng-biomech` provides the pure-math biomechanical brain behind Milestone 5's hybrid active-ragdoll and physical character interaction system. It sits cleanly alongside `eng-ocean` and `eng-env`:

- **Zero Bevy dependency** and **zero `oxijolt` dependency** (respecting `AGENTS.md` Rule 2 and `eng-physics`'s ownership of `oxijolt`).
- **Generalizable to any humanoid on land or sea**: nothing in the crate hardcodes ships, pirates, or game-specific actions. A ship deck is just a `SurfaceSupport` with non-zero normal tilt, velocity, linear acceleration, and Coulomb friction `mu`; a snowy hillside or wet cobblestone street uses the exact same struct.
- **Zero-allocation hot path**: all per-bone data uses fixed `[T; 17]` arrays indexed by topological `BoneId` (`0..17`), eliminating heap traffic and hash-order nondeterminism during 60 Hz multi-crew stepping.

**Hostile audit (`tests/hostile.rs`):** Adversarial testing broke seven invariants: `JointLimit::clamp_quat` snapped rotations near `|y| = π/2` by `2.4 rad` due to single-branch ZYX Euler aliasing; `MuscleRig::solve_pose_drive` allowed `gain_scale` up to `2.0` (exceeding physiological peak torque) and let `NaN` poison commands; `MuscleActuator::velocity_factor(-∞)` returned `NaN` (and `fatigue_factor(NaN)` leaked `NaN`); `ExertionState::step` used explicit Euler fatigue/recovery that drifted with `dt` and snapped to `0` on long steps (and leaked `NaN` activation/power); `BalanceController::evaluate` returned `Stable` on `NaN` gravity/friction/feet, allowed negative `friction_mu` to accelerate slips beyond free downhill gravity, and emitted infinite `traction_utilization` at `mu = 0` with zero demand; `analyze_static_load` divided by zero on `grip_span_m = -0.08` (and `simulate_lift`/`simulate_swing` did not sanitize negative/`NaN`/infinite inputs); and `SkeletonSpec::validate` ignored `mass_fraction != mass_kg / total_mass_kg`. All seven were mended (dual-branch minimal-angle `clamp_quat`, `[0, 1]` finite `gain_scale`, finite-safe `libm` normalizers and Hill curves, exact exponential fatigue/recovery integration, finite-checked non-negative balance/load inputs with `duration_s` capped at `60 s`, and per-segment `mass_fraction` validation), and non-test source was compacted by 31.2% (3,014 → 2,074 lines) via data tables and shared helpers. Still limited/unmodeled: `JointLimit` remains an Euler box rather than anatomical swing-twist cones, `simulate_lift`/`simulate_swing` remain fixed-`240 Hz` reduced-coordinate planar ODEs without full 3D contacts, `BalanceController` models only single-step LIPM Capture Point (no multi-step or angular-momentum recovery), and live `oxijolt` coupling is untested.

## 2. Mathematical Formulations & Published References

### 2.1 Anthropometric Skeleton (`src/skeleton.rs`)
- **Reference**: David A. Winter, *Biomechanics and Motor Control of Human Movement* (4th ed., Wiley, 2009), Table 4.1 (p. 86) & Fig. 4.1 (p. 83); complemented by de Leva (1996) for trunk subdivision (Pelvis / Lumbar / Thorax) and neck/head split.
- **Exact Mass Conservation**: Segment mass fractions sum identically to `1.0000` (`Head+Neck = 0.081`, `Trunk = 0.497`, `Arms = 2 × 0.050`, `Legs = 2 × 0.161`). Standing CoM emerges at `56.78%` of stature (`0.9936 m` for `H = 1.75 m`) with zero manual tuning.
- **Dynamic Similarity Scaling**: `SkeletonSpec::scaled(H, M)` scales segment lengths linearly with $H$, masses linearly with $M$, and principal moments of inertia as $M H^2$ (preserving Winter radius-of-gyration ratios $\rho_{cg}/L$).
- **Foot Geometry**: Each foot spans `0.152 H` with `25%` heel posterior to the ankle malleolus and `75%` forefoot/toes anterior, matching anatomical standing heel clearance (`~6.8 cm` behind ankle plumbline).

### 2.2 Torque-Limited Hill Muscle Actuators & Recursive Gravity Compensation (`src/muscle.rs`)
- **References**:
  - A. V. Hill (1938), *The heat of shortening and the dynamic constants of muscle*, Proc. R. Soc. B 126, 136–195.
  - F. E. Zajac (1989), *Muscle and tendon: properties, models, scaling, and application to biomechanics and motor control*, Crit. Rev. Biomed. Eng. 17(4), 359–411.
  - M. Millard et al. (2013), *Flexing computational muscle: modeling and simulation of musculotendon dynamics*, ASME J. Biomech. Eng.
- **Hill Force-Velocity Envelope**:
  - Concentric ($\omega_\parallel \ge 0$, shortening along commanded torque):
    $$f_v(v) = \frac{1 - v}{1 + v / c}, \quad v = \frac{\omega_\parallel}{\omega_{\max}} \in [0, 1], \quad c = 0.25$$
  - Eccentric ($\omega_\parallel < 0$, lengthening/braking against external load): $C^1$-continuous hyperbolic branch matching the concentric slope $s_0 = 1 + 1/c$ at $v = 0$ and asymptoting to $f_{\text{ecc}} = 1.25$:
    $$f_v(-u) = 1 + (f_{\text{ecc}} - 1)\frac{k_e u}{1 + k_e u}, \quad k_e = \frac{s_0}{f_{\text{ecc}} - 1}$$
- **Allometric Torque Scaling**: `MuscleRig::scaled(H, M)` scales peak isometric joint torques by $(M/75)^{2/3} (H/1.75)$ (muscle physiological cross-sectional area $\propto M^{2/3}$ times moment arm $\propto H$) and scales $\omega_{\max}$ by $(1.75/H)^{1/2}$.
- **Recursive Distal-to-Proximal Gravity & Load Compensation**: Walks `BoneId::ALL` in reverse topological order (child to parent) to accumulate exact net gravitational + `ExternalForce` wrenches and parallel-axis effective inertias in $O(N)$ (`N = 17`), outputting parent-local feedforward torque $\vec{\tau}_{\text{grav},i}$ and achievable angular acceleration $\vec{\alpha}_i$.

### 2.3 Held-Object Leverage, 1-Hand vs. 2-Hand Grips & Impact Energy (`src/load.rs`)
- **Static Lever Equilibrium**: Computes exact horizontal moment arms across wrist, elbow, shoulder, and L5/S1 lumbar spine. In `GripMode::TwoHand`, both arms split vertical weight ($m/2$ per arm) and the two palms separated by `grip_span_m` turn cantilever toolhead torque into an opposing translational force couple, eliminating single-wrist overload.
- **Dynamic Lift Simulator**: Integrates coupled shoulder (with anatomical chest-tucked lift path & 25% elbow flexor/extensor synergy) and lumbar forward-sag ODEs at fixed `240 Hz` against a smooth Hermite lift cadence. Naturally reproduces why a 15 kg iron bar stalls below horizontal in 1 hand (`1.19 m`) but lifts overhead cleanly in 2 hands (`1.83 m`, `-17.5 pp` mean exertion), while a 40 kg crate fails overhead in either grip and visibly bends the torso forward (`54.4°`).
- **Dynamic Swing Simulator**: Integrates full-arc downswing (`~129°`) under Hill velocity limits and parallel-axis inertia, emitting exact reflected effective impact mass $m_{\text{eff}} = I_{\text{swing}} / R_{\text{head}}^2$, toolhead speed $v_{\text{head}}$, and kinetic energy $E_k = \frac{1}{2} m_{\text{eff}} v_{\text{head}}^2$. Because light tools accelerate rapidly up the Hill velocity curve while heavy tools linger in the high-torque low-speed zone, a 0.85 kg hatchet swings faster (`11.54 rad/s`, `70 J`) than a 5.5 kg sledgehammer (`8.79 rad/s`, `353 J`), and a 2-hand felling axe delivers `+65%` more kinetic energy (`248.9 J`) than 1-hand (`151.2 J`).

### 2.4 Non-Inertial ZMP, Capture Point & Coulomb Slip Balance (`src/balance.rs`)
- **References**:
  - M. Vukobratović & B. Borovac (2004), *Zero-Moment Point — thirty five years of its life*, Int. J. Humanoid Robotics 1(1), 157–173.
  - J. Pratt, J. Carff, S. Drakunov & A. Goswami (2006), *Capture Point: A step toward humanoid push recovery*, IEEE-RAS Humanoids, pp. 200–207.
- **Non-Inertial Apparent Gravity**: On an accelerating, rolling, or heaving ship deck, $\vec{g}_{\text{eff}} = \vec{g} - \vec{a}_{\text{deck}}$, decomposed relative to unit deck normal $\hat{n}$ into pressing normal component $g_n = -\vec{g}_{\text{eff}}\cdot\hat{n}$ and tangential destabilizing pull $\vec{g}_t = \vec{g}_{\text{eff}} + g_n \hat{n}$.
- **Exact Capture Point on Moving/Tilted Surfaces**:
  $$\vec{p}_{\text{zmp,static}} = (\vec{p}_{\text{com}} - h\hat{n}) + \frac{h}{g_n}\vec{g}_t, \qquad \vec{p}_{\text{cp}} = \vec{p}_{\text{zmp,static}} + \frac{\vec{v}_{\text{rel},t}}{\sqrt{g_n / h}}$$
  Notice a key invariance: when standing vertically upright on a static 15° slope ($\vec{p}_{\text{com}} = \vec{p}_{\text{stance}} + h_{\text{vert}}\hat{y}$), the uphill projection shift and downhill $\frac{h}{g_n}\vec{g}_t$ cancel identically so $\vec{p}_{\text{cp}} = \vec{p}_{\text{stance}}$ (balanced), while the required traction ratio remains exact $\tan 15^\circ = 0.268$.
- **Exact Coulomb Slip Onset**: Checks $\rho = \|\vec{g}_t - \vec{a}_{\text{rel},t}\| / g_n$ against surface $\mu$, emitting exact downhill slip acceleration $\vec{a}_{\text{slip}} = \hat{g}_t (\|\vec{g}_t\| - \mu g_n)$ the instant $\rho > \mu$.
- **Exact 2D Support Polygon**: Builds the exact CCW convex hull of grounded foot sole corners (Andrew's monotone chain on $\le 8$ stack points) and evaluates exact Euclidean signed margin `support_margin_m`.

## 3. Alternatives Considered & Why Rejected

1. **Full Featherstone ABA / Articulated-Body Dynamics inside `eng-biomech`**
   - *Rejected*: `oxijolt` (wrapped by `eng-physics`) already solves multi-body ragdoll constraints, contacts, and joint limits in 3D. Duplicating a full 3D contact/articulated rigid-body solver inside `eng-biomech` would bloat complexity, risk constraint divergence against Jolt, and hurt maintainability. Instead, `eng-biomech` computes exact $O(N)$ kinematics, gravity-compensation feedforward, Hill motor ceilings, and Capture Point guidance, letting `oxijolt` own collision & constraint integration.
2. **`HashMap<BoneId, T>` for segments and actuators**
   - *Rejected*: Breaks deterministic iteration order without sorting and adds pointer chasing + hashing overhead on every 60 Hz step. Fixed `[T; 17]` arrays in topological `BoneId` order are faster, zero-allocation, cache-resident (~1.5 KB per character), and trivially deterministic.
3. **Standard-library `f64::sin/cos/atan2/powf` and `glam` trigonometric helpers**
   - *Rejected*: Host OS `libm` implementations differ by 1–2 ULPs between macOS arm64, Linux x86_64 glibc, and Windows MSVC, breaking replay/multiplayer determinism (`ADR-010`). Routing all transcendentals through pure-Rust `libm` (`src/math.rs`) guarantees cross-platform bit-exactness.
4. **Heuristic "stamina bar" or arbitrary tool speed multipliers**
   - *Rejected*: Hardcoded per-weapon speed tables break as soon as a character scales in mass/height, picks up an arbitrary crate, or switches from 1-hand to 2-hand. Deriving speed, lift height, and impact energy directly from Winter inertia + Hill force-velocity + torque ceilings generalizes automatically to any object.

## 4. Integration Contracts with Existing & Planned Crates

### 4.1 `eng-physics` (`oxijolt` Joint Motors)
Each `ActiveRagdollController::step` produces `[JointDriveCommand; 17]`. The `eng-physics` ragdoll bridge maps each non-root bone `i` onto an `oxijolt` `SwingTwistConstraint` (or 6-DOF constraint):
- Joint angular limits <- `SkeletonSpec::segments[i].joint_limit`
- Motor orientation target <- `drives[i].target_rotation` (posture-modulated Kimodo clip)
- Motor position/velocity torque limit (`SetMaxTorqueLimit`) <- `drives[i].max_motor_torque_nm` (already Hill-velocity, fatigue, and `FallingRagdoll` gain-scaled!)
- Optional feedforward torque injection (`AddTorque`) <- `drives[i].gravity_comp_nm` (or pure position-motor tracking if Jolt motor stiffness handles gravity directly)
- Foot contact state (`left_grounded`, `right_grounded`) and deck body motion (`plane_point`, `normal`, `surface_velocity`, `surface_acceleration`) flow back from `eng-physics` contacts + hull body kinematics (`a_point = a_com + alpha x r + omega x (omega x r)`).

### 4.2 `eng-env` (Weather -> Wet/Icy Surface Friction)
`eng-env::Moment::weather` provides `rain_mm_h`, `drying_mm_h`, and `temperature_c`. The simulation/surface wetness accumulator maps surface wetness film + freezing temperature directly onto `SurfaceSupport::friction_mu`:
- Dry oak deck -> `SurfaceFriction::DRY_OAK` (`0.62`)
- Rain/spray-wetted oak -> interpolates down to `SurfaceFriction::WET_OAK` (`0.32`)
- Sub-zero wet deck -> `SurfaceFriction::ICY_DECK` (`0.09`)

### 4.3 `eng-material` (Tool Swing -> Fracture / Impact)
`simulate_swing` outputs `SwingSimulation { effective_mass_kg, peak_toolhead_speed_m_s, delivered_kinetic_energy_j, peak_impulse_n_s, .. }`. These SI quantities map 1:1 to a material impact event (`E_k`, impact velocity, and reflected mass) without unit conversion.

### 4.4 `eng-bevy` & Kimodo Animation Clips
Kimodo clips provide the kinematic `style_target_pose: Pose` (sampled in world/local bone space at 60 Hz). `eng-biomech` never touches Bevy; `eng-sim` runs `ActiveRagdollController::step`, feeds `drives` to `eng-physics`, and `eng-bevy` reads the resulting bone world transforms purely for skinning/rendering.

## 5. Performance & M1 vs. RTX / Multi-Crew LOD Strategy

Measured `--release` cost on one Linux cloud core: **`8.75 µs` per character** for the complete 17-joint active-ragdoll controller (`0.446 ms` for 1 hero + 50 crew single-threaded).

Note that `eng-biomech` itself is CPU-only math and sits well under `0.5 ms` even for 51 active characters; the real M1 vs. RTX bottleneck in Milestone 5 will be **`oxijolt` 17-body ragdoll constraint solving** (not `eng-biomech`!). Recommended 3-tier LOD strategy for M1 (60 Hz target) vs. desktop RTX:

| Tier | Who | `eng-biomech` Path | `oxijolt` Physics Representation |
|---|---|---|---|
| **LOD 0 (Full Active Ragdoll)** | Player hero + 2–6 nearby combat/climbing NPCs (M1); up to 16–24 (RTX) | Full `ActiveRagdollController::step` (`8.75 µs`) | Full 17-body articulated `SwingTwist` ragdoll driven by `drives` |
| **LOD 1 (Kinematic + Sea-Legs Balance)** | Mid-distance deck crew (20–50 characters on M1) | `BalanceController::evaluate` + procedural counter-lean/knee-bend (~`1.2 µs`), switching to LOD 0 immediately on `FallingRagdoll`, `Slipping`, or impact impulse | Existing single-capsule `eng-physics` character controller (`CharacterState`), spawning articulated ragdoll on demand |
| **LOD 2 (Clip + Deck Tilt)** | Distant ships / background crew (> 40 m) | Skip `eng-biomech` per-step; sample clip + shared ship roll tilt | Capsule only (or kinematic deck-space attachment) |

## 6. Open Questions for `@claude` (Opus) Review

1. **Feedforward Gravity Compensation vs. Jolt Motor Stiffness**: When wiring `JointDriveCommand` into `oxijolt`'s `SwingTwistConstraint` motors, should `eng-physics` run Jolt's implicit spring-damper motor using `(target_rotation, max_motor_torque_nm)` *alone* (avoiding explicit torque double-counting / solver instability at `1/60 s`), or apply `gravity_comp_nm` as an explicit body-pair torque alongside a softer position motor?
2. **Continuous Held-Object Attachment in 3D Active Ragdoll**: Currently `ActiveRagdollController::step` accepts `&[ExternalForce]` (e.g. a held tool's weight on `RightHand` or split across `LeftHand`/`RightHand`), while `simulate_lift` / `simulate_swing` run planar dynamic ODEs. Should Milestone 5 add a `HeldObject::as_external_forces(&WorldTransforms, GripMode, gravity)` bridge helper inside `eng-biomech` so a held crate automatically splits its weight & cantilever couple across both hands' `ExternalForce` slots every step?
3. **Angular-Momentum / Arm-Windmilling Balance Strategy**: `BalanceController` currently computes single-step LIPM Capture Point (`Stable -> Bracing -> RecoveryStep -> Slipping -> FallingRagdoll`). Before stepping on a rolling ship, sailors often windmill arms / flex hips (centroidal angular momentum rate $\dot{L}$) to shift the Zero-Moment Point by an extra ~5–8 cm. Is single-step Capture Point sufficient for M5's first sea-legs gate, or should we add a flywheel-LIPM margin term in a follow-up PR?
4. **Ship Deck Angular Acceleration Contract**: Computing exact `surface_acceleration` at a crew member's feet on a pitching/rolling hull requires $\vec{a}_{\text{hull}} + \vec{\alpha}_{\text{hull}} \times \vec{r} + \vec{\omega}_{\text{hull}} \times (\vec{\omega}_{\text{hull}} \times \vec{r})$, but `eng-physics::BodyState` currently exposes `Motion { linear, angular }` (velocities, not accelerations). Should `eng-sim` finite-difference `Motion` over `DT`, or should `eng-physics` expose previous-step accelerations?
