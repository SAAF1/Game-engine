# `eng-aero` Design Document

## 1. Architectural Choices

`eng-aero` is structured as a pure-math, stateless, Bevy-free simulation crate following the same architectural discipline as `eng-env` and `eng-ocean`:

1. **Unified Foil Polar Foundation (`polar.rs`):** Sails, underwater keels, aircraft wings, stabilizers, vertical fins, and projectile fletching all share one validated, full-range `[-pi, pi]` `FoilPolar` representation. This guarantees consistent physics and RON config schemas across maritime and aviation games.
2. **Stateless Functional Evaluation:** Neither `SailRig` nor `AirframeAero` mutates internal state during `evaluate(...)`. All runtime inputs (`Pose`, `Motion`, `&dyn WindField`, `SailControl` / `ControlInputs`) are passed explicitly, making evaluations trivially parallelizable across ships/aircraft and reproducible from snapshots.
3. **Direct `eng-env` Coupling via `WindField` Trait:** Rather than copying wind structs or baking `eng-env` into VPP sweeps, `sail.rs` defines a thin `WindField` trait implemented for `UniformWind`, `EnvWind<'a>` (wrapping `&eng_env::Moment` with configurable `surface_y`, gusts toggle, and ISA temperature/altitude air density), and directly for `eng_env::Moment<'_>`. Every query passes a physical `size_m` width so `eng-env` applies Vickery spatial gust filtering accurately for both 10 m square sails and 0.7 m glider wing strips.
4. **Validated Text-Only Configs:** `FoilPolar`, `SailRig`, `HullHydroSpec`, and `AirframeAero` derive `Serialize`/`Deserialize` with `#[serde(deny_unknown_fields)]`, exposing `from_ron`, `to_ron`, and `validate`. Every bound check is written so `NaN` and `±Inf` always fail.

## 2. Mathematical Formulations & Published References

### 2.1 Finite-Aspect-Ratio Polar (`src/polar.rs`)
- **Pre-stall lift (Prandtl lifting-line theory; Anderson, *Fundamentals of Aerodynamics*; Abbott & von Doenhoff, *Theory of Wing Sections*):**
  $$a = \frac{a_0}{1 + \frac{a_0}{\pi e AR}}, \qquad C_{l,\text{pre}}(\alpha) = a \sin(\alpha - \alpha_{0,\text{eff}})$$
- **Pre-stall drag:**
  $$C_{d,\text{pre}}(\alpha) = C_{d0} + \frac{C_{l,\text{pre}}(\alpha)^2}{\pi e AR}$$
- **Reversible camber for soft cloth sails:** Fixed airfoils (`reversible_camber = false`) have constant $\alpha_0$ and $C_{m0}$. Cloth sails (`reversible_camber = true`) billow onto whichever tack wind enters from; we modulate camber smoothly via $\text{fill}(\alpha) = \tanh(\alpha / 0.06)$ so luffing at $\alpha = 0$ yields $C_l(0) = 0$ and port/starboard tacks are exact mirror images.
- **Post-stall bluff-body / flat-plate regime (Hoerner, *Fluid-Dynamic Drag* & *Fluid-Dynamic Lift*):**
  $$C_{l,\text{post}}(\alpha) = k \sin(2\alpha), \qquad C_{d,\text{post}}(\alpha) = C_{d0}\cos^2\alpha + C_{d90}\sin^2\alpha$$
  $$C_{m,\text{post}}(\alpha) = -0.25\,(C_{l,\text{post}}\cos\alpha + C_{d,\text{post}}\sin\alpha)$$
  representing the center-of-pressure shift from $0.25c$ (attached) toward $0.50c$ (fully separated).
- **Stall blend:** Strictly `0.0` inside the attached envelope (preserving exact Prandtl induced drag to machine precision), transitioning smoothly to `1.0` across `stall_width_rad` via a $C^2$ quintic smoothstep $t^3(10 - 15t + 6t^2)$.

### 2.2 Multi-Sail Rig & Blanketing (`src/sail.rs`)
- **3D Apparent Wind:** At each sail's world-space center of effort $\mathbf{p}_{ce}$,
  $$\mathbf{v}_{\text{app}} = \mathbf{v}_{\text{wind}}(\mathbf{p}_{ce}, w_{\text{sail}}) - \left(\mathbf{v}_{\text{ship}} + \boldsymbol{\omega} \times (\mathbf{p}_{ce} - \mathbf{p}_{\text{origin}})\right)$$
  Transforming into body space projects flow perpendicular to the heeled mast axis (`+Y` body), naturally capturing the $\cos^2(\text{heel})$ aerodynamic loss when heeled (Marchaj, *Aero-Hydrodynamics of Sailing*).
- **Reefing:** Scaling by `reef_factor` $f \in [0, 1]$ reduces effective area linearly ($A_{\text{eff}} = f A$) AND lowers vertical center of effort ($y_{ce} = y_{\text{foot}} + c_{ce} H f$), causing heeling moment to drop super-linearly with $f$.
- **Sail-on-sail aerodynamic blanketing:** Two-pass evaluation computes undisturbed kinematics first, then attenuates dynamic pressure on each downwind sail $B$ intersected by an upwind sail $A$'s turbulent wake cone ($r_{\text{wake}}(x) = r_0 + 0.20 x$, Gaussian radial profile $\exp(-2(r_\perp / r_{\text{wake}})^2)$, Schlichting axial decay $(1 + x / (6 r_0))^{-1}$, scaled by obstruction $0.35 + 0.65\sin^2\alpha_A$). Furled sails (`reef_factor == 0`) cast zero shadow.

### 2.3 Hydrodynamic Hull, Keel & Equilibrium VPP (`src/hull_hydro.rs`)
- **ITTC-1957 model-ship correlation line:**
  $$C_f(\text{Re}) = \frac{0.075}{(\log_{10}\text{Re} - 2)^2}, \qquad \text{Re} = \frac{v L_{wl}}{\nu}$$
- **Froude wave-making resistance:**
  $$F_n = \frac{v}{\sqrt{g L_{wl}}}, \qquad v_{\text{hull}} = \sqrt{\frac{g L_{wl}}{2\pi}}, \qquad C_w(F_n) = k_w F_n^4 \left(1 + \left(\frac{F_n}{0.38}\right)^6\right)$$
  Strictly monotonic and $C^\infty$, negligible below $F_n = 0.25$ and forming a realistic wave wall above $F_n = 0.38$.
- **Coupled 3-DOF VPP equilibrium:** Resolves sail and hydrodynamic forces along the course-made-good unit vector $\hat{\mathbf{v}}$ and perpendicular vector $\hat{\mathbf{n}}$ (eliminating frame-projection sign artifacts and guaranteeing exact 2D vector equilibrium $\sum \mathbf{F} = \mathbf{0}$ and energy conservation). Inner damped fixed-point iterations converge `(heel, leeway)` against metacentric righting moment $m g\, GM_t \sin\phi$ and keel lateral lift (`keel_polar`, scaled by $\cos\phi$); an outer deterministic 38-step bisection solves the unique speed root.

### 2.4 Blade-Element Wing & Glider Solver (`src/wing.rs`)
- Each `WingPanel` defines an orthonormal `(chord_hat, normal_hat, span_hat)` basis and subdivides along `span_hat` into `sub_panels` blade-element strips.
- Each strip samples local `v_wind - (v + omega x r_strip)`, giving physically emergent roll damping ($C_{l_p}$), pitch damping ($C_{m_q}$), yaw damping ($C_{n_r}$), and differential tip stall in turns without hand-tuned stability derivative tables.
- Trailing-edge `ControlSurface` deflections shift zero-lift angle ($\Delta\alpha_0 = -\tau \delta$) and pitching moment ($\Delta C_{m0} = c_{m,\delta}\delta$), following thin-airfoil flap theory (Glauert).

## 3. Alternatives Considered & Rejected

1. **Tabulated lookup polars (CSV/interpolated tables) vs. parametric lifting-line + Hoerner model:**
   - *Rejected* as the primary representation because raw wind-tunnel tables rarely cover `[-pi, pi]`, break exact Prandtl induced-drag scaling when designers tweak `aspect_ratio`, and make RON configs bulky and error-prone. Parametric `FoilPolar` is compact, auditable, smooth across `[-pi, pi]`, and still easy to fit to wind-tunnel data.
2. **Vortex-lattice method (VLM) or panel method for wings/sails:**
   - *Rejected* for real-time per-step use: solving an $N \times N$ linear system per ship/aircraft per 60 Hz step is 50–200× slower, struggles with separated post-stall flow (`alpha > 20 deg` where square sails live), and adds little accuracy for game-scale rigs compared to strip theory + analytical wake cones.
3. **Standard-library `f64::sin`/`exp`/`powf` instead of `libm`:**
   - *Rejected* because glibc/macOS libSystem/MSVC differ in last-ULP rounding, breaking cross-platform lockstep/replay determinism (see `eng-env`'s Linux/macOS CI fingerprint).
4. **Separate crates for `eng-sail` and `eng-wing`:**
   - *Rejected*: `docs/specs/OUTLINE-M4-M6.md` explicitly specifies one crate (`eng-aero: lift and drag for sails and wings`), and sharing `FoilPolar` + `WindField` eliminates duplicated math and keeps the engine genuinely general-purpose.

## 4. Integration Contracts

- **`eng-env`:** `eng-aero` consumes `eng_env::Moment` directly via `WindField` (and `EnvWind::new(&moment, surface_y)`). No changes to `eng-env` are required. For ships on `eng-ocean`, callers pass `surface_y = calm_sea_level` (typically `0.0`); for aircraft over terrain, callers pass ground height under the aircraft.
- **`eng-physics`:** Both `RigForces::to_forces_at(pose)` and `AirframeForces::to_forces_at(pose, &airframe)` emit `Vec<eng_core::ForceAt>` in world-space SI newtons. Alternatively, callers can apply `force_world_n` at `pose.position` plus pure `torque_world_nm` (important for wings so quarter-chord `C_m` pitching moments are not lost!).
  - *Note for `eng-physics` wiring:* In real-time ship simulation, `eng-ocean::buoyancy` provides hydrostatic righting moment and vertical heave/pitch/roll restoring forces, while `HullHydroSpec::evaluate_hydro` (or a dedicated keel/rudder `WingPanel` underwater!) can provide longitudinal wave/viscous drag and lateral keel resistance — avoid double-counting horizontal hull drag with `eng-ocean::HullFloat::drag_horizontal`!
- **`eng-bevy`:** `eng-aero` has zero Bevy dependencies. `eng-bevy` will wrap `SailRig` / `AirframeAero` as components, feed `SailControl` / `ControlInputs` from player/AI input, and render debug vectors from `SailBreakdown` / `PanelBreakdown`.

## 5. Performance Notes (Apple M1 vs. RTX Workstation)

- Measured single-core x86_64 `--release` timings:
  - `SailRig::evaluate` (6 sails, `UniformWind`): **2.71 µs**; with live `eng-env::Moment`: **10.46 µs**.
  - `AirframeAero::evaluate` (4 panels / 12 strips, `UniformWind`): **2.19 µs**; with live `eng-env::Moment`: **22.05 µs**.
- Notice ~75–90% of the `eng-env` cost is inside `Moment::wind` + `Moment::weather` per-point sampling (6 queries for the brig, 12 strip queries + 1 fuselage query for the glider).
- **Apple M1 (arm64):** M1 Firestorm cores execute `f64` scalar and `libm` code at roughly 1.1–1.3× the single-core IPC of this cloud x86_64 VM, so expect ~8–9 µs per brig and ~17–19 µs per glider with live gusts — well under 0.15% of a 16.6 ms frame per entity.
- **RTX desktop / high entity counts:** Because `SailRig::evaluate` and `AirframeAero::evaluate` are pure `&self` functions (and `eng_env::Moment` is `Sync`), fleets of 100+ ships or 50+ aircraft scale linearly across CPU threads. For distant LOD ships (> 200 m), swapping `EnvWind::new(&moment, 0.0).mean_only()` skips 10-octave gust noise and drops cost back toward ~3 µs/ship.
- **Optimization opportunity (if ever needed):** `AirframeAero` currently calls `wind.sample` per blade-element strip (12 calls for a 15 m glider). Sampling `Moment::weather` (air density) once at `pose.position` instead of per strip would immediately cut the `eng-env` glider cost by ~30% with negligible accuracy difference over a 15 m span.

## 6. Open Questions for `@claude` (Opus) Review

1. **Runtime Hull Hydrodynamics vs. `eng-ocean::HullFloat`:** `HullHydroSpec` currently provides `evaluate_hydro(speed, leeway, heel)` for VPP verification and scalar queries. When `eng-sim` couples `SailRig` to `eng-physics` + `eng-ocean`, should `eng-aero` also expose a 6-DOF `HullHydroSpec::evaluate_body(pose, motion, water_velocity)` returning world `force_n` + `torque_nm` (including rudder control), replacing `HullFloat::drag_horizontal`, or should `eng-ocean` own submerged drag while `eng-aero` owns only above-water sails + keel lift?
2. **Per-Strip `Moment::weather` Density Sampling:** In `EnvWind::sample`, air density calls `moment.weather(position, surface_y)` on every sail/strip query. Should `EnvWind` cache/evaluate density once per vehicle pose (or accept a fixed ISA density derived from `Moment` once per step) to save ~30% of `eng-env` query time on multi-strip airframes?
3. **Sail-Cloth Coupling in M4:** Once the M4 cloth solver lands, do we want `SailRig` to remain the authoritative rigid-body force model (with cloth meshes driven visually by `SailBreakdown::apparent_wind_body` and `trim_angle_rad`), or should cloth vertices accumulate forces directly using `FoilPolar`? Keeping `SailRig` authoritative for rigid-body propulsion guarantees the M4 10%-of-theory speed gate stays deterministic and independent of cloth mesh tessellation.
4. **Auto-Trim Exposure:** `SailRig::auto_trim` currently optimizes individual sail driving force independently without accounting for blanketing feedback between sails. Is per-sail greedy auto-trim sufficient for AI/player "auto-sheet" helpers, or should we expose a wing-and-wing (goose-wing) rule on dead runs (`TWA > 165 deg`) so fore-and-aft sloops automatically spread jib and mainsail to opposite sides?

## 7. Hostile Audit & Mending Summary

A 10-test hostile suite (`tests/hostile.rs`, commit `c56dbed`) broke 8 cases in `eng-aero`: `isa_air_density` clamped at the `11 km` tropopause (`86.8%` density error at `15 km`); reversible cloth camber fill width (`0.06 rad`) produced `dCl/dalpha = 9.15 /rad > 2*pi` at `alpha = 0`; `AirframeForces::to_forces_at` dropped fuselage parasitic drag and collapsed blade-element strip forces onto panel centers (losing spanwise roll-damping torque); `solve_equilibrium` ran only 8 fixed-point iterations and evaluated aero/hydro at mismatched `(heel, leeway)` (`0.034%` thrust residual); `SailRig::evaluate` and `AirframeAero::evaluate` accepted negative density, `NaN` wind/motion, non-unit quaternions, and `sub_panels == 0`; `FoilPolar::evaluate_with_shift` and `SailRig::auto_trim` emitted `NaN` on non-finite inputs; `AirframeAero::best_glide` searched only `[-4, +14] deg` and missed optimal L/D on pitched or flapped wings; and `HullHydroSpec::solve_leeway` assumed symmetric keels (`4619.9 N` vs `-1500 N` on a cambered NACA 2412 keel) while `evaluate_hydro` propagated `NaN` leeway/heel. All 8 breaks were mended with ISO 2533 geopotential stratosphere density, thin-airfoil-bounded reversible camber fill (`>= 0.18 rad`), per-strip + fuselage `ForceAt` preservation, converged consistent VPP residuals (`<= 32` iterations + final synchronized eval), strict runtime pose/motion/wind/sub-panel guards, NaN-safe polars/auto-trim/hydro, `[-30, +30] deg` glide search, and signed asymmetric keel bisection, while trimming non-test `src/` from `2,297` to `1,823` lines (`-20.6%`) with all 27 tests (`17` unit + `10` hostile) passing. Remaining limits: `AirframeForces::to_forces_at` represents pure quarter-chord `C_m` pitching moments via `torque_world_nm` rather than force couples, and `isa_air_density` models ISO 2533 troposphere + isothermal lower stratosphere (`<= 20 km`) rather than upper-stratosphere temperature inversion above `20 km`.

