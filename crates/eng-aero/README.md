# eng-aero

Pure-Rust, Bevy-free, deterministic aerodynamics and hydrodynamics for sailing rigs, ship hulls/keels, and winged airframes.

## Purpose

`eng-aero` is Milestone 4's general-purpose aerodynamic and hydrodynamic force solver. It serves both maritime vessels (multi-sail rigs with reefing, sail-on-sail wind-shadow blanketing, ITTC-1957 hull resistance, and equilibrium VPP polars) and fixed-wing flying/gliding craft (blade-element multi-panel wings, control surfaces, rotational damping, and steady glide solvers), sharing one unified full-range `[-pi, pi]` foil polar model.

## Units & Axes

- **SI units throughout:** `m`, `kg`, `s`, `N`, `Pa`, `N*m`, `rad`.
- **Coordinate frame (matching `eng-core` and `eng-env`):** right-handed Y-up (`+Y` up, `-Z` forward/bow/nose/north, `+X` starboard/right/east).
- **Wind vectors:** point in the direction the air moves *to* (matching `eng_env::Moment::wind`).
- **Determinism:** all transcendental math uses pure-Rust `libm` (`sin`, `cos`, `sincos`, `sqrt`, `exp`, `log10`, `pow`, `atan2`, `tanh`, `remainder`) and fixed slice traversal orders for bit-exact results across platforms.

## Public API

| Need | Use |
|---|---|
| Full-range `[-pi, pi]` lift/drag/moment polar + 7 presets | `FoilPolar`, `PolarSample` (`square_sail`, `fore_and_aft_jib`, `gaff_mainsail`, `naca_0012`, `naca_2412`, `high_camber_wing`, `keel_foil`) |
| Uniform or `eng-env` wind fields | `WindField`, `UniformWind`, `EnvWind`, `impl WindField for eng_env::Moment` |
| Multi-sail rig forces, torques, blanketing, reefing & auto-trim | `SailSpec`, `SailControl`, `SailRig` (`square_rigged_vessel`, `fore_and_aft_sloop`), `RigForces`, `RigForces::to_forces_at` |
| Hull viscous + wave drag, keel leeway & equilibrium VPP polar | `HullHydroSpec` (`displacement_hull`, `sloop_hull`), `ittc_1957_cf`, `solve_equilibrium`, `compute_sailing_polar`, `PolarPoint` |
| Multi-panel fixed-wing, control surfaces, damping & glide solver | `WingPanel`, `ControlSurface`, `ControlInputs`, `AirframeAero`, `AirframeForces`, `steady_glide`, `best_glide` |
| Text-only validated configs | `from_ron` / `to_ron` / `validate` on `FoilPolar`, `SailRig`, `HullHydroSpec`, `AirframeAero` |

## Demo

```bash
cargo run --release -p eng-aero --example demo
```

Prints full `45..=180 deg` sailing polars at 10 m/s true wind for the square-rigged displacement vessel (`SailRig::square_rigged_vessel` + `HullHydroSpec::displacement_hull`) and 12 m fore-and-aft sloop, a 15 m sailplane steady glide `L/D` sweep, and release microsecond step timings.

## Textbook Checks

Every check below is verified by `cargo test -p eng-aero` (17 unit/integration tests):

| Quantity | Reference | Measured |
|---|---|---|
| NACA 0012 finite-wing lift slope (`e = 1, AR = 6`) | Prandtl lifting-line `2*pi / (1 + 2/AR)` | `< 1e-6` relative error (finite-diff) / `< 1e-12` analytic |
| Pre-stall induced drag `C_di` | Prandtl `C_l^2 / (pi * e * AR)` | `< 1e-12` across all 4 rigid-foil presets |
| Symmetric foil odd/even parity & `C_d(90 deg) = C_d90` | Abbott & von Doenhoff; Hoerner | `< 1e-12` across `[-pi, pi]` |
| ITTC-1957 skin-friction line | ITTC-1957 (`Re = 1e7 -> 0.00300`, `Re = 1e8 -> 0.002083`) | Exact to `< 1e-12` (`< 1%` of rounded `0.00207` table) |
| Downwind sailing equilibrium vs. closed-form drag balance | M4 gate: within 10% of theory | `< 0.1%` speed error (`< 1e-6` force residual) |
| Square-rigged vessel polar (`TWS = 10 m/s`, `v_hull = 6.61 m/s`) | Marchaj; historical square-rigger polars | `0.00 m/s` at `0 deg` TWA; `5.35 m/s` (`10.39 kt`) peak reach; `3.36 m/s` blanketed dead run |
| Winged glider steady glide `L/D` | Pure-wing analytical `C_l / C_d` & `\|F\| = m*g` | `< 1e-6` relative error; 15 m sailplane `L/D_max = 26.23` |
| Bit-exact determinism | Identical `f64::to_bits()` across repeats + `eng-env::Moment` | Exact bit match on all forces, torques & VPP outputs |

## Cost

Measured via `cargo run --release -p eng-aero --example demo` (50,000 iterations each, single Linux x86_64 cloud core):

| Workload | Measured Cost |
|---|---|
| `SailRig::evaluate` (6 sails + blanketing, `UniformWind`) | **2.71 µs / step** |
| `SailRig::evaluate` (6 sails + blanketing, live `eng-env::Moment` gusts + weather) | **10.46 µs / step** |
| `AirframeAero::evaluate` (4 panels / 12 strips, `UniformWind`) | **2.19 µs / step** |
| `AirframeAero::evaluate` (4 panels / 12 strips, live `eng-env::Moment` gusts + weather) | **22.05 µs / step** |

At 60 Hz (`16,667 µs` per step), a 6-sail brig driven by live `eng-env` turbulence costs ~0.06% of a frame; 50 ships take ~0.52 ms on one core.

## Honest Limits

- **Quasi-steady aerodynamics:** no unsteady Wagner/Theodorsen circulation lag, added air mass, or dynamic stall hysteresis (important for violent gust transients or flapping wings, negligible for ships and steady gliders).
- **Lumped sail panels:** each sail is evaluated at its center of effort rather than per-cloth-vertex; cloth solvers in M4 can still query `FoilPolar` or distribute wind loads while `SailRig` drives rigid-body propulsion, or replace lumped forces once cloth-to-rig coupling is built.
- **No jib-mainsail slot circulation boost:** sail-on-sail interaction models turbulent wake blanketing (momentum deficit) cleanly, but does not model potential-flow slot upwash enhancement between overlapping headsails and mainsails.
- **Displacement hull VPP only:** `HullHydroSpec` models displacement hulls with Froude wave walls; planing hulls, foiling catamarans, and added resistance in steep waves (`eng-ocean` wave orbital motion) are out of scope for the static VPP.
- **Incompressible low-Mach flow:** no Prandtl-Glauert compressibility correction or transonic wave drag (valid up to ~Mach 0.3 / ~100 m/s).
- **No ground effect or downwash lag:** wing panels do not alter downwash angle on aft horizontal tails (tail incidence is set statically), and proximity to the ground/sea does not reduce wing induced drag.
