# eng-ballistics

Pure-Rust, Bevy-free, bit-exact deterministic external and terminal ballistics for land and naval projectiles (smoothbore round shot, chain shot, grapeshot, musket balls, warbow arrows, siege boulders, and rifled artillery shells).

## Purpose

Provides high-fidelity projectile flight, fire-control targeting, water-skip ricochet, and solid-structure penetration without coupling to any renderer or rigid-body engine. Bridges [`eng-env`](../eng-env) (3D boundary-layer wind shear, gusts, temperature, humidity) and [`eng-ocean`](../eng-ocean) / [`eng-physics`](../eng-physics) / future `eng-material` cleanly through pure data types and swept line segments.

## Units & Axes

- **SI units everywhere**: `m`, `kg`, `s`, `N`, `Pa`, `J`, `K`, `rad`, `rad/s`, `kg/m³`.
- **Right-handed Y-up**: `+Y` up, `-Z` north (azimuth `0 rad`), `+X` east (azimuth `+π/2 rad`, clockwise from north, matching `eng-env` and `eng-ocean`).
- **Bit-exact determinism**: All math uses `f64`, `glam::DVec3`, and `libm` (`libm::sin`, `libm::cos`, `libm::sincos`, `libm::sqrt`, `libm::exp`, `libm::log`, `libm::pow`, `libm::atan2`, `libm::asin`, `libm::acos`, `libm::hypot`, `libm::tanh`). No platform-dependent `f64` transcendentals and no `HashMap` iteration dependencies.

## Public API

| Need | API |
|---|---|
| Projectile specs & presets (RON-validated) | `ProjectileSpec::{from_ron, to_ron, validate, drag_coeff, round_shot_12lb, round_shot_24lb, musket_ball_69cal, longbow_arrow, siege_boulder, rifled_shell, chain_shot_12lb, grapeshot_ball}` |
| Mach / Reynolds drag curves | `MachDragCurve::{Constant, SphereTransonic, G1Standard, SubsonicBluff, Table}` |
| Atmospheric world | `BallisticWorld::{vacuum, isa_sea_level, uniform, from_env_moment}`, `UniformWind`, `EnvAtmosphere` |
| RK4 flight integration & CCD segments | `step_rk4`, `step_rk4_unchecked`, `simulate_to_plane`, `ProjectileState`, `TrajectorySample`, `SweptSegment` |
| Fire-control elevation & windage lead | `solve_elevation_for_range`, `solve_firing_solution`, `TrajectoryBranch`, `ElevationSolution` |
| Water-skip ricochet vs. plunge | `evaluate_water_skip`, `critical_water_skip_angle_rad`, `WaterImpactSurface`, `WaterSkipOutcome` |
| Solid ricochet & Poncelet / de Marre penetration | `evaluate_penetration`, `poncelet_penetration_depth_m`, `de_marre_penetration_depth_m`, `PenetrationTarget::{white_oak, douglas_fir, limestone, granite, mild_steel, from_ron}`, `PenetrationOutcome` |

## Demo & Benchmark

```bash
cargo run --release -p eng-ballistics --example demo
```

Prints:
1. Full 24-pdr naval long gun range table (`0°–10°` elevation, range, flight time, impact velocity, apex, oak penetration depth, and 0.45 m frigate hull perforation verdict).
2. Birkhoff / Rosellini water-skip grazing angle sweep (`1°–25°`).
3. English warbow arrow vs. `.69` musket crosswind drift + 800 m 3D uphill fire-control solution in live `eng-env` wind shear.
4. `--release` microsecond RK4 benchmark for 500 simultaneous airborne projectiles.

## Textbook & Historical Verification

Verified by 16 unit and integration tests (`cargo test -p eng-ballistics`):

| Quantity | Reference / Formula | Measured Accuracy |
|---|---|---|
| Vacuum range, apex & flight time (`15°, 45°, 70°`) | $R = v^2 \sin(2\theta)/g$, $H = v^2 \sin^2\theta / (2g)$ | `< 1e-8 m` and `< 1e-8 s` (RK4 + Hermite/Newton plane refinement) |
| Quadratic drag transient & terminal velocity | $v_t = \sqrt{2 m g / (\rho A C_d)}$, $v(t) = v_t \tanh(g t / v_t)$ | `< 1e-6` relative error at `t = 10 s`; `< 0.1%` at terminal speed |
| Transonic sphere & G1 Mach drag rise | Miller & Bailey (1979); Carlucci & Jacobson Ch. 9 | Sphere `C_d = 0.470` (`150 m/s`) rising smoothly across `Ma 0.7–1.2` to `0.955` (`450 m/s`); G1 peaks `~0.60` at `Ma 1.15` |
| Magnus spin force & right-hand-rule drift | $\mathbf{F}_m = \frac{1}{2} \rho A r C_m (\boldsymbol{\omega} \times \mathbf{v}_{\text{rel}})$ | Initial acceleration exact to `< 1e-3 m/s²`; exact mirror symmetry `< 1e-6 m` for `±Y` sidespin; spin decay `< 1e-6` |
| 3D fire-control solver (`800 m`, `+15 m` uphill, `15 m/s` crosswind) | Monotonic elevation bisection + upwind azimuth lead | `3D miss < 0.001 m` (well under `0.5 m` budget), verified by independent RK4 re-simulation |
| Water-skip ricochet (`24-pdr`, `350 m/s`, calm sea) | Birkhoff (1944); Hutchings (1976); Rosellini et al. (2005) | Critical angle `8.30°`; skips at `5°` retaining `86.1%` speed (`13.0 kg` spray); plunges at `9°–25°` (`35,122 m/s²` drag decel) |
| 24-pdr oak hull penetration (`0 m`, `500 m`, `915 m`) | Poncelet (1829); Metz (1834); Douglas *Naval Gunnery* (1820) | `1.04 m` at `400 m/s` (point-blank), `0.57 m` at `500 m` (`286 m/s`); perforates `0.45 m` hull (`291 m/s` residual); embeds in `1.5 m` bulwark; ricochets at `78°` obliquity |
| Wrought-iron / mild-steel armor limit (`24-pdr`, `400 m/s`) | Poncelet vs. de Marre (1886) / Shoeburyness trials | Poncelet `46.8 mm` vs. de Marre `44.8 mm` (agree within `4.3%`) |
| Bit-exact cross-platform determinism | IEEE-754 `f64::to_bits()` across `eng-env` + RK4 + skip + oak | 22/22 `u64` bit patterns identical across independent runs |

## Cost

Measured via `cargo run --release -p eng-ballistics --example demo` (500 simultaneous airborne spinning 24-pdr shots, 200 RK4 steps at `dt = 1/60 s`, single CPU core):

| Atmospheric Mode | 500 Projectiles / Frame | Per Projectile Step | Share of 16.67 ms Frame |
|---|---:|---:|---:|
| Uniform ISA + Wind + Magnus | `167.5 µs` | `335 ns` | `1.01%` |
| Live `eng-env` Mean Wind Shear | `517.7 µs` | `1,035 ns` | `3.11%` |
| Live `eng-env` Full 3D Storm Gusts | `1,868.2 µs` | `3,736 ns` | `11.21%` |

## Honest Limits

- **3-DOF point-mass + spin vector (not 6-DOF rigid body)**: Models translational flight plus Magnus spin and exponential spin decay, not pitch/yaw nutation, yaw-of-repose drift of rifled shells, or aerodynamic weathercock torque of arrows in sudden crosswind gusts.
- **No Coriolis / Eötvös acceleration**: Negligible below `~2–3 km` naval/black-powder ranges; would matter for `> 10 km` modern naval artillery.
- **No underwater trajectory integration**: `WaterSkipOutcome::Plunge` returns exact entry velocity (with potential-flow added mass) and initial hydrodynamic drag deceleration, leaving sustained underwater drag/buoyancy stepping to the caller or physics layer.
- **No dynamic multi-layer composite armor**: Layered oak + iron sheathing must currently be evaluated by sequentially invoking `evaluate_penetration` on each layer using the previous layer's `residual_velocity`.
- **Single-step `eng-env` weather hoisting**: Within one `dt` RK4 step, temperature/humidity/air density from `Moment::weather` are sampled once at step start while wind velocity is sampled at `k1`, midpoint `k2/k3`, and `k4`. Accurate to `< 0.05%` over `dt = 1/60 s` (weather patches are 10 km wide), but callers using huge `dt > 1 s` should split steps.
