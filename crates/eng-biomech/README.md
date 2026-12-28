# eng-biomech

Pure-Rust, Bevy-free, bit-exact deterministic humanoid biomechanics and hybrid active-ragdoll controller. Generalizes to any humanoid character on land or at sea (sloped terrain, icy decks, rolling/pitching/heaving ships), emitting physics-engine-agnostic joint motor commands (`target_rotation`, clamped `torque_nm`, and dynamic `max_motor_torque_nm`) ready for `oxijolt` or standalone headless verification.

## Units & Coordinate System

- **SI units everywhere**: metres (`m`), kilograms (`kg`), seconds (`s`), newtons (`N`), newton-metres (`N·m`), joules (`J`), watts (`W`), radians (`rad`).
- **Right-handed Y-up**: `+X` right, `+Y` up, `-Z` forward/north (matches `eng-core` and `eng-physics`).
- **Determinism**: all transcendental operations (`sin`, `cos`, `sincos`, `atan2`, `asin`, `acos`, `sqrt`, `pow`, `tan`) route through pure-Rust `libm`, and all per-bone storage uses fixed `[T; 17]` arrays in topological order (`BoneId::ALL`), guaranteeing bit-exact results (`to_bits()`) across platforms.

## Public API

| Need | Use |
|---|---|
| 17-segment Winter (2009) adult or scaled humanoid skeleton | `SkeletonSpec::adult_default`, `SkeletonSpec::scaled(height_m, mass_kg)`, `SkeletonSpec::from_ron` |
| Forward kinematics, whole-body CoM, momentum & KE | `Pose::standing`, `compute_fk`, `whole_body_com`, `whole_body_momentum` |
| Hill force-velocity actuators, PD + gravity compensation & fatigue | `MuscleRig::adult_default`, `MuscleRig::solve_pose_drive`, `ExertionState` |
| Held-object leverage, 1-hand vs. 2-hand lift & swing impact energy | `HeldObject`, `GripMode`, `analyze_static_load`, `simulate_lift`, `simulate_swing` |
| Moving/tilting/wet deck ZMP, Capture Point & Coulomb slip balance | `SurfaceSupport` (`moving_deck`, `sloped`, `flat_ground`), `SurfaceFriction`, `FootSupport`, `BalanceController::evaluate` |
| One-call per-character active-ragdoll tick | `ActiveRagdollController::step` |

## Demo & Benchmark

```bash
cargo run --release -p eng-biomech --example demo
```

## Textbook Verification Suite (`16 passed; 0 failed`)

| Check | Textbook / Physical Gate | Measured Result |
|---|---|---|
| Winter (2009) anthropometric mass sum | $\sum_{i=1}^{17} m_i = M$ across 54–95 kg scaled builds | Exact to `< 1e-12 kg` (75.000000 kg) |
| Standing whole-body CoM height | Adult textbook band `~55%–57%` of stature $H$ | `56.78%` (`0.9936 m` at `H = 1.75 m`); soles at `0.0000 m`, crown at `1.7500 m` |
| Rigid-body FK momentum & KE | $\vec{P} = M\vec{v}$, $K = \frac{1}{2}Mv^2 + \frac{1}{2}\vec{\omega}\cdot\vec{L}$ | Exact to `< 1e-10` |
| Static lever-arm torque equilibrium | $\tau = m g L \cos\theta$ across `0°–90°` & 3D recursive grav-comp | Exact to `< 1e-9 N·m` (static), `< 1e-6 N·m` (3D FK) |
| Hill (1938) force-velocity curve | Isometric `1.0`, concentric strictly monotonic to `0.0`, eccentric `-> 1.25` | Verified across 20 concentric samples + eccentric asymptote |
| Metabolic fatigue & aerobic recovery | Sustained 12 kg hold fatigues & weakens; rest recovers | Verified over 8 s load + 8 s rest at 60 Hz |
| 1-Hand vs. 2-Hand lift (15 kg iron bar) | 2-hand lifts higher & with lower shoulder exertion than 1-hand | 1H: `1.191 m` (`-34.8°`, `NO` overhead, `91.8%` mean exert) vs. 2H: `1.830 m` (`+79.7°`, `YES` overhead, `74.3%` mean exert) |
| Heavy 40 kg crate spinal sag | Fails 1-hand overhead & sags lumbar spine forward | 1H/2H both fail overhead; 2H spine lean `54.4°` vs. `0.7°` hatchet |
| Tool swing velocity & impact energy | 2-hand axe beats 1-hand $E_k$; light hatchet faster $\omega$ than sledgehammer | Hatchet 1H `11.54 rad/s` (`70.0 J`), Axe 1H `151.2 J` vs. 2H `248.9 J`, Sledge 2H `8.79 rad/s` (`353.3 J`) |
| Calm level deck stability | Level dry oak (`mu = 0.62`) stays `Stable` | `Stable`, heel support margin `+0.0684 m` |
| 18° rolling deck & lateral wave sway | Capture Point exits support polygon -> downhill `RecoveryStep` | `RecoveryStep(Right)` strictly downhill (`x = +0.38 m` at 18° roll) |
| 15° slope wet/dry/icy slip gate | $\tan 15^\circ = 0.268$ vs. dry `0.62`, wet `0.32`, icy `0.09` | Dry `Stable`, Wet `Bracing` (`83.7%` util), Icy `Slipping` (exact downhill `a = 1.686 m/s²`, err `< 1e-9`) |
| Extreme shove / negative-G wave drop | Transitions to `FallingRagdoll` with scaled motor gains | `motor_gain_scale = 0.15` verified on both 5 m/s shove & `-12 m/s²` drop |
| RON round-trip & validation | Rejects `NaN`, `Inf`, negative mass/torque/friction, inverted limits | All 5 config types round-trip & reject invalid inputs |
| Bit-exact determinism | Identical `to_bits()` across repeated full runs | 100% bit-exact across FK, balance, drives, fatigue, lift & swing |

## Cost (`--release`, single cloud CPU core)

Measured via `cargo run --release -p eng-biomech --example demo` (100,000 iterations of full `ActiveRagdollController::step`: FK + CoM + centroidal momentum + 2D convex-hull Capture Point balance + 17-joint recursive gravity compensation + Hill-clamped PD + exertion step):

- **Per character**: **`8.75 µs`** (`8,750 ns`)
- **1 Hero + 50 Crew (51 characters)**: **`0.446 ms`** per 60 Hz frame (**`2.68%`** of a `16.67 ms` frame budget, single-threaded, zero heap allocations per step).

## Honest Limits

- **Reduced-coordinate lift/swing simulators**: `simulate_lift` and `simulate_swing` integrate planar coupled multi-joint ODEs (shoulder + elbow synergy + lumbar sag), not a full 17-body constrained Jolt ragdoll. They are designed for fast gameplay queries, balance tuning, and feeding impact energy into fracture solvers; full 3D collision-resolved active ragdolls come from driving `oxijolt` joint motors with `ActiveRagdollController::step`.
- **Single-step Capture Point**: `BalanceController` uses the Linear Inverted Pendulum (constant-height) single-step Capture Point. Multi-step recovery, flywheel/arm-windmilling angular momentum recovery, and hand-railing grabs are not modeled yet.
- **No self-collision or muscle-tendon elasticity**: Hill actuators model rigid-tendon torque-velocity envelopes and fatigue, not series elastic tendon recoil or inter-limb capsule self-collision (handled by `eng-physics` / `oxijolt`).
- **Deck acceleration input**: `SurfaceSupport::surface_acceleration` must be supplied by the caller (e.g. differentiating deck body velocity + $\vec{\alpha}\times\vec{r} + \vec{\omega}\times(\vec{\omega}\times\vec{r})$ from `eng-physics`).
