# eng-ballistics — Design & Architecture

## 1. Architectural Choices

`eng-ballistics` is structured as a pure, stateless simulation library split into four orthogonal domains:

1. **`error.rs` + `math.rs`**: Strict `thiserror` error taxonomy (`BallisticsError`) and `libm`-only scalar/vector primitives. Every transcendental (`sin`, `cos`, `sincos`, `exp`, `log`, `pow`, `atan2`, `asin`, `acos`, `tanh`, `hypot`, `sqrt`) passes through `libm` so Linux x86_64, macOS ARM64, and Windows x86_64 produce identical IEEE-754 bit patterns.
2. **`projectile.rs`**: Data-driven, RON-serializable `ProjectileSpec` with strict `validate()` guards (rejecting `NaN`, `±Inf`, non-positive mass/caliber/area/density, out-of-range restitution/obliquity, and non-monotonic custom Mach tables). Built-in historical presets cover naval round shot (12-pdr, 24-pdr), tumbling chain shot, grapeshot, `.69` smoothbore musket ball, English warbow arrow, 60-kg siege boulder, and 105 mm rifled G1 shell.
3. **`trajectory.rs`**: Classical 4th-order Runge-Kutta (RK4) integrator advancing `(position, velocity, angular_velocity)` simultaneously, outputting watertight contiguous `SweptSegment { start, end, t_start, t_end }` records ready for Jolt `LinearCast` / `eng-physics::World::raycast` CCD. Supports three zero-allocation atmospheric backends via enum dispatch (`WorldAtmosphere::{Vacuum, Uniform, Env}`), plus monotonic fire-control solvers (`solve_elevation_for_range` and `solve_firing_solution`).
4. **`terminal.rs`**: Closed-form terminal impact evaluators for water surfaces (`evaluate_water_skip`) and solid structural plates/planking/masonry (`evaluate_penetration`), returning exact post-impact kinematics, energy dissipation, spray mass, and rear-face splinter-cone data.

---

## 2. Mathematical Formulations & Published References

### 2.1 Aerodynamic Drag (Mach + Reynolds)
- **Force**: $\mathbf{F}_d = -\frac{1}{2} \rho A C_d(\mathrm{Ma}, \mathrm{Re}) \|\mathbf{v}_{\text{rel}}\| \mathbf{v}_{\text{rel}}$, where $\mathbf{v}_{\text{rel}} = \mathbf{v} - \mathbf{v}_{\text{wind}}$.
- **Mach curves**: Interpolated with Fritsch–Carlson (1980) monotone cubic Hermite splines (`C¹`-continuous, zero Gibbs/Runge overshoot across the steep transonic wave-drag rise):
  - `SphereTransonic`: Calibrated to **D. G. Miller & A. B. Bailey (1979)**, *"Sphere drag at Mach numbers from 0.3 to 2.0 at Reynolds numbers approaching $10^7$"*, J. Fluid Mech. 93(3), 449–464, and **D. E. Carlucci & S. S. Jacobson (2018)**, *Ballistics: Theory and Design of Guns and Ammunition* (Ch. 9). Rough cast-iron spheres remain near $C_d \approx 0.47$ subsonically (surface roughness suppresses the laminar drag crisis), rise smoothly across $\mathrm{Ma}\ 0.65 \to 1.35$ to $C_d \approx 0.96$, and settle toward $0.91\text{–}0.94$ above $\mathrm{Ma}\ 2$.
  - `G1Standard`: Classical Mayevski / Ingalls / Siacci ogive-cylinder artillery shell curve (`base_cd = 0.23` subsonic, transonic peak `~0.60` at $\mathrm{Ma}\ 1.15$, tapering to `~0.42` at $\mathrm{Ma}\ 2.0$).
  - Low-Reynolds viscous correction: Schiller–Naumann (1933) term $\frac{24}{\mathrm{Re}}(1 + 0.15\,\mathrm{Re}^{0.687})$ exponentially blended out for $\mathrm{Re} > 10^4$ so high-speed artillery sits purely on the Newtonian/Mach curve while slow/tiny debris remains well-behaved. `MachDragCurve::Constant` bypasses both corrections for exact analytical quadratic-drag testing.

### 2.2 Magnus Spin Force & Spin Decay
- **Force**: $\mathbf{F}_m = \frac{1}{2} \rho A r C_m (\boldsymbol{\omega} \times \mathbf{v}_{\text{rel}})$ with $r = d/2$ (Robins 1742; Magnus 1852; Carlucci & Jacobson Ch. 10).
- **Coordinate sign verification** (right-handed Y-up, forward `-Z`):
  - Backspin ($\boldsymbol{\omega} = +\omega \hat{\mathbf{x}}$): $(+\hat{\mathbf{x}}) \times (-\hat{\mathbf{z}}) = +\hat{\mathbf{y}}$ (upward lift, extended range).
  - Topspin ($\boldsymbol{\omega} = -\omega \hat{\mathbf{x}}$): $(-\hat{\mathbf{x}}) \times (-\hat{\mathbf{z}}) = -\hat{\mathbf{y}}$ (downward curve, shortened range).
  - Counter-clockwise sidespin viewed from above ($\boldsymbol{\omega} = +\omega \hat{\mathbf{y}}$): $(+\hat{\mathbf{y}}) \times (-\hat{\mathbf{z}}) = -\hat{\mathbf{x}}$ (curves left).
- **Spin damping**: $\dot{\boldsymbol{\omega}} = -\lambda_\omega \boldsymbol{\omega}$ integrated directly inside the RK4 state vector.

### 2.3 Humid-Air Atmosphere Bridge (`EnvAtmosphere`)
- Queries `eng_env::Moment::wind` (or `mean_wind`) and `Moment::weather` (temperature and humidity).
- Computes barometric pressure via ISO 2533 troposphere lapse ($L = 0.0065\ \mathrm{K/m}$ up to 11 km), saturation vapor pressure via **Alduchov & Eskridge (1996)** (matching `eng-env/src/air.rs`), humid-air density via ideal gas mixture ($\rho = (p - p_v)/(R_d T) + p_v/(R_v T)$), speed of sound $a = \sqrt{\gamma R_d T}$, and dynamic viscosity via Sutherland's law.

### 2.4 Fire-Control Elevation & 3D Windage Solvers
- **Scalar merit function**: For a given elevation $\theta$, integrates until radial distance $r = R_{\text{target}}$ (with safeguarded Newton + RK4 substepping to `< 1e-7 m`) and returns $y(R_{\text{target}}) - y_{\text{target}}$ (with a continuous floor fallback if a shot stalls short of $R$). This handles level, uphill ($\Delta y > 0$), downhill ($\Delta y < 0$), ascending, and descending impacts identically.
- **Bracketing + bisection**: 30 golden-section evaluations locate the peak-merit angle $\theta_{\text{peak}}$; if `merit < 0`, returns `Err(BallisticsError::SolverFailed)` cleanly. Otherwise, 48 bisection steps converge `LowAngle` on $[\theta_{\text{los}}, \theta_{\text{peak}}]$ or `HighAngle` on $[\theta_{\text{peak}}, \pi/2 - 0.02]$ to `< 1e-11 rad`.
- **3D Windage lead (`solve_firing_solution`)**: Outer fixed-point bearing loop (up to 8 iterations, typically converges in 3–4) rotates firing azimuth upwind by the measured landing bearing error until 3D miss `< 1 mm`.

### 2.5 Birkhoff / Rosellini Water-Skip Physics
- **References**:
  - **G. Birkhoff et al. (1944)**, *"Ricochet Off Water"*, AMP Memo 42.4M / OSRD 3992.
  - **W. Johnson & S. R. Reid (1975)**, *"Ricochet of spheres off water"*, Int. J. Mech. Sci. 17.
  - **I. M. Hutchings (1976)**, *"The ricochet of spheres and cylinders from the surface of water"*, Int. J. Mech. Sci. 18.
  - **C. Clanet, F. Hersen & L. Bocquet (2004)**, *Nature* 427, 29; **L. Rosellini et al. (2005)**, *"Skipping stones"*, Am. J. Phys. 73.
- **Critical grazing angle**:
  $$\theta_{\text{crit}}(v) = K \sqrt{\frac{\rho_w}{\rho_p}} \sqrt{\max\!\left(0,\ 1 - \left(\frac{v_{\min}}{v}\right)^2\right)}, \quad v_{\min}^2 = \frac{2 m g}{\rho_w A C_L}$$
  With $K = 22^\circ$ (`0.3840 rad`), cast-iron round shot ($\rho_p = 7200\ \mathrm{kg/m^3}$) on seawater ($\rho_w = 1025\ \mathrm{kg/m^3}$) yields $\theta_{\text{crit}} = 8.30^\circ$ (matching 18th-century naval skip-fire tables of `7–10°`), lead yields `6.61°`, and granite stone yields `13.68°`.
- **Plunge entry**: Potential-flow sphere added mass $m_{\text{added}} = \frac{1}{2} \rho_w V_p = \frac{1}{2}(\rho_w/\rho_p)m$ conserves momentum on water entry, followed by instantaneous hydrodynamic drag deceleration $a_{\text{drag}} = \frac{\frac{1}{2}\rho_w A C_{d,w} v^2}{m + m_{\text{added}}}$.

### 2.6 Solid Oblique Ricochet & Poncelet / de Marre Penetration
- **References**:
  - **J.-V. Poncelet (1829)**, *Cours de mécanique industrielle*; **I. Didion (1848)**, *Traité de Balistique* (Metz 1834 oak and masonry ordnance trials).
  - **Sir H. Douglas (1820 / 1855)**, *A Treatise on Naval Gunnery* (Woolwich 24-pdr oak penetration tables).
  - **J. de Marre (1886)**, *Mémorial de l'Artillerie de la Marine* (metallic armor plate formula).
  - **USDA Forest Products Laboratory**, *Wood Handbook* Table 4-3 (seasoned white oak parallel-to-grain crushing strength `45–51 MPa`).
- **Poncelet depth & exact residual velocity**:
  $$P_n = \frac{m}{2 A b} \ln\!\left(1 + \frac{b v_n^2}{a}\right), \qquad v_{n,\text{res}} = \sqrt{\max\!\left(0,\ \frac{(a + b v_n^2)\exp(-2 A b T / m) - a}{b}\right)}$$
  Calibrating white oak directly to its physical crushing strength ($a = 4.5\times 10^7\ \mathrm{Pa}$, $b = 100\ \mathrm{kg/m^3}$) simultaneously matches Douglas's 1820 tables at **all three historical checkpoints**: `1.04 m` at point-blank (`400 m/s`), `0.57 m` at `500 m` (`286 m/s`), and `0.33 m` at `915 m` (`215 m/s`).

---

## 3. Alternatives Considered & Why Rejected

| Decision | Alternative Considered | Why Rejected |
|---|---|---|
| **RK4 integrator** | Symplectic Euler / Velocity Verlet | Drag is velocity-dependent (non-Hamiltonian); RK4 gives 4th-order accuracy at fixed `dt = 1/60 s` (vacuum exact to `< 1e-12`, quadratic drag `< 1e-6`) without needing micro-substeps. |
| **Enum dispatch (`WorldAtmosphere<'a>`)** | `Box<dyn AtmosphereField>` trait object | Avoids heap allocation and vtable indirection in hot 500-projectile loops while still supporting Vacuum, Uniform, and live `eng-env::Moment` cleanly. |
| **Hoisted weather + 3 wind samples/step** | 5 full `sample_air` calls per RK4 step | Benchmarking revealed 5× `eng-env` gust+weather queries took `3.84 ms` / 500 shots. Weather patches span 10 km (`< 0.05%` density change per 6 m step) and `p2`/`p3` differ by `O(dt^2)`, so hoisting weather once/step and sharing midpoint wind cuts cost `2.05×` (`1.87 ms`) while preserving `O(dt^4)` accuracy. |
| **Merit `y(r=R) - target_y` for elevation solver** | Landing range `R(theta) - R_target` | Landing-range root-finding breaks down for uphill targets (`dh > 0`) when shallow shots never reach `target_y`, and misses ascending-branch hits. `y(r=R) - target_y` is smooth and monotonic for all `dh` and both `LowAngle`/`HighAngle` branches. |
| **Poncelet primary + de Marre helper** | Empirical Thor/FATE tables per weapon | Poncelet requires only two physical material constants `(a, b)` per material (directly map-able from `eng-material` yield/crushing strength and density), scales naturally across arrows/muskets/cannonballs/boulders, and gives an exact analytical residual velocity. |

---

## 4. Integration Contracts with Existing Crates

- **`eng-env`**: Already bridged directly (`BallisticWorld::from_env_moment(&moment, surface_y)`). Callers construct one `Moment<'_>` per fixed tick in `eng-sim` and pass it read-only to all airborne projectiles (thread-safe, zero interior mutability).
- **`eng-ocean`**: `WaterImpactSurface::from_wave_sample(sample.normal, sample.velocity)` maps 1:1 onto `eng_ocean::WaterSample { height, normal, velocity }` without adding a crate dependency cycle (when `eng-sim` detects a `SweptSegment` crossing `sample.height`, it invokes `evaluate_water_skip`).
- **`eng-physics`**: Each `TrajectorySample.segment` (`start`, `end`) feeds directly into `eng_physics::World::raycast` (or Jolt `LinearCast` with `Layer::Projectile`). On hit (`RayHit { body, point, normal, distance }`), `eng-sim` looks up the hit body's material/thickness, calls `evaluate_penetration`, applies the momentum impulse `m * (v_in - v_out)` to the struck dynamic hull body via `eng-physics`, and either despawns (embed), continues the projectile with `residual_velocity` (perforate + spawn splinter cone), or redirects it with `exit_velocity` (ricochet).
- **`eng-material`** *(upcoming sibling crate)*: `PenetrationTarget` is deliberately decoupled as a flat RON-serializable struct. Once `eng-material` lands, `eng-sim` can construct `PenetrationTarget` directly from a material's compressive strength (`poncelet_a_pa`), density (`density_kg_m3`, `poncelet_b_kg_m3`), and fracture toughness (`splinter_factor`).
- **`eng-bevy`**: Consumes `TrajectorySample.state` for mesh/tracer transforms and consumes `WaterSkipOutcome` (`spray_mass_kg`) and `PenetrationOutcome` (`splinter_cone_half_angle_rad`, `splinter_mass_kg`) to drive GPU particle plumes, wood-splinter bursts, and acoustic events.

---

## 5. Performance Notes (Apple M1 vs. Desktop RTX / x86_64)

- **Pure CPU scalar `f64` workload**: Ballistics does not touch the GPU; performance is bounded purely by single-thread `libm` FP64 throughput (and easily parallelizable across cores with Rayon in `eng-sim` because every projectile step is completely independent and read-only on `BallisticWorld`).
- **Measured on cloud x86_64 core (`--release`)**:
  - `Uniform ISA + Magnus`: `335 ns / shot` (`0.17 ms` for 500 shots).
  - `eng-env Mean Wind Shear`: `1.04 µs / shot` (`0.52 ms` for 500 shots).
  - `eng-env Full 3D Storm Gusts`: `3.74 µs / shot` (`1.87 ms` for 500 shots).
- **Apple M1 expectations**: M1 Firestorm cores execute FP64 arithmetic and `libm` polynomial approximations ~1.2–1.5× faster per clock than cloud vCPUs, putting 500 full-gust shots around `~1.2–1.5 ms` on one core (and `< 0.4 ms` across 4 P-cores).
- **Recommended LOD tiering for large naval broadsides**:
  - Hero cannonballs / shells / player arrows: `with_gusts(true)` (full 3D storm turbulence).
  - Massed grapeshot / canister swarms (200–1000 pellets): `with_gusts(false)` (full Deaves–Harris wind shear at `1 µs / pellet`, saving 3.6× CPU).

---

## 6. Open Questions for `@claude` (Opus)

1. **Multi-layer hull / composite penetration API**: Should `eng-ballistics` provide a convenience `evaluate_layered_penetration(spec, v_in, normal, &[PenetrationTarget])` for copper-sheathed oak hulls or ironclad wrought-iron-over-teak (HMS *Warrior*) armor, or should `eng-sim` loop over collider hits from `eng-physics` raycasts?
2. **Fire-control solver cost during AI broadsides**: `solve_firing_solution` runs ~120–170 trial trajectories (~2–5 ms in `--release` for 800 m cannon fire). Should AI gun captains cache a quantized `(range, delta_y, wind_speed)` firing table per gun class per weather change, or run `solve_firing_solution` asynchronously/staggered across ticks (1 gun aimed per tick)?
3. **6-DOF aerodynamic arrow/shell alignment**: For rendering arrows and rifled shells, is tangent-aligned orientation (`velocity.normalize()`) sufficient in M4, or should `ProjectileState` carry an optional `orientation: DQuat` / yaw-angle state for feathered arrow weathercocking into crosswinds?
4. **Water-skip spin coupling**: Currently `evaluate_water_skip` uses translational velocity and Birkhoff density scaling; should we expose an optional spin-lift term (backspin increasing $\theta_{\text{crit}}$ by 1–2° per Belden et al. 2016) or keep water-skip purely a function of `(ProjectileSpec, impact_velocity, WaterImpactSurface)`?
