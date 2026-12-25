# eng-fire Design Document

Architectural rationale, mathematical formulations, integration contracts, performance budgets, and open questions for review by `@claude` (Opus).

---

## 1. Architectural Choices

### 1.1 Arbitrary 3D Combustion Graph (`CombustionWorld`) Instead of a 2D/3D Voxel Grid
Fire in this engine must work uniformly across **flat land** (dry grass, campfires, buildings) and **3D multi-deck naval vessels** (oak planking, overhead tarred canvas sails, masts, lower sheltered gun decks, stone galley hearths).

- A 2D heightmap grid cannot represent stacked decks, masts, or sails vertically above a burning plank.
- A dense 3D voxel grid wastes >95% of its cells on empty air and binds fire resolution to world-aligned axes (breaking immediately when a ship pitches, rolls, and yaws).
- **Chosen design:** `CombustionWorld` stores a flat `Vec<FuelNode>` (arbitrary 3D positions, surface areas, exposure flags, and material profiles) connected by explicit `Vec<HeatLink>` edges carrying `distance_m`, `contact_area_m2`, `radiative_area_m2`, and `view_factor`. A convenience constructor `CombustionWorld::grid(...)` builds regular 2D terrain/deck patches in one call, while ships and buildings attach arbitrary 3D links (`deck -> mast -> sail`, `lower deck -> upper deck`).
- **Determinism & allocation hygiene:** All pairwise link fluxes accumulate synchronously into reusable `CombustionScratch` buffers before node temperatures update, guaranteeing order-independent results and zero per-step heap allocations in steady state.

### 1.2 Lagrangian Gaussian Thermal Puff Solver (`SmokeSim`) Instead of 3D Eulerian CFD
PR #43 Plate 05 showcases broadside cannon smoke, battle smog drifting across hundreds of metres of open water, and wind-advected plumes.

- A 3D Eulerian Navier-Stokes smoke grid at 0.5 m resolution over a 300 m x 60 m x 300 m sea battle requires `43 million` voxels — completely infeasible on CPU and prohibitive in VRAM/bandwidth on an Apple M1 GPU.
- **Chosen design:** `SmokeSim` tracks up to `max_puffs` (default `2048`) Lagrangian 3D isotropic Gaussian thermal puffs. Each puff conserves suspended particulate mass $M_i$, expands via Morton-Taylor-Turner turbulent air entrainment and Pasquill-Gifford atmospheric dispersion, rises via Boussinesq thermal buoyancy, and drifts directly in `eng-env`'s 3D gusting wind field.
- **Dual-use optical field:** Because every puff has an exact analytical Gaussian concentration profile, the exact same puff list drives:
  1. **Gameplay & AI visibility:** `ray_transmittance` (midpoint quadrature) and `ray_transmittance_exact` (closed-form `libm::erf` line integral, ~20 us across 500 puffs).
  2. **Rendering (`eng-bevy`):** puff centers, radii, temperatures, and soot darkness factors upload directly as GPU billboard / volumetric impostor instance buffers or feed a coarse camera-frustum froxel fog volume.

---

## 2. Mathematical Formulations & Published References

### 2.1 Exothermic Combustion & Heskestad Flame Height
When `combustible == true`, `fuel_kg > 0`, `T >= T_ignition`, and `wetness < extinguish_wetness`:

$$\dot{m} = \dot{m}'' \, A \, f_{\text{wet}} \, f_{\text{fuel}} \, f_{\text{rain}}, \qquad \dot{Q}_{\text{comb}} = \dot{m} \, \Delta H_c$$

- $f_{\text{wet}} = 1 - w / w_{\text{ext}}$ linearly suppresses pyrolysis as moisture approaches `extinguish_wetness`.
- $f_{\text{rain}} = \exp(-\kappa \, \dot{m}''_{\text{rain}} / \dot{m}''_{\text{crit}})$ models flame-zone steam inerting using Rasbash (1962) / Tamanini (1976) critical water application flux ($\dot{m}''_{\text{crit}} \approx 0.010\text{ kg/(m}^2\text{·s)} = 36\text{ mm/h}$ for wood cribs).
- Mean luminous flame height uses **Heskestad (1984)** (*Engineering Relations for Fire Plumes*, Fire Safety Journal 7:25–32):

$$L_f = \max\left(0,\; 0.235 \, \dot{Q}_{\text{kW}}^{2/5} - 1.02 \, D\right), \qquad D = \sqrt{\frac{4 A}{\pi}}$$

### 2.2 Radiative, Conductive, and Wind-Tilted Convective Transfer
Across every `HeatLink(a, b)`:

1. **Stefan-Boltzmann radiation** (CODATA 2018 $\sigma = 5.670374419 \times 10^{-8}\text{ W/(m}^2\text{·K}^4)$):
   $$Q_{\text{rad}} = \varepsilon_{\text{eff}} \, \sigma \, A_{\text{rad}} \, F_{a \to b} \, (T_a^4 - T_b^4)$$
   Strictly antisymmetric across $(a, b)$, conserving closed-system energy to machine precision.
2. **Solid thermal conduction** (harmonic mean conductivity for two materials in series):
   $$Q_{\text{cond}} = \frac{2 k_a k_b}{k_a + k_b} \frac{A_c}{d} (T_a - T_b)$$
3. **Wind-tilted & buoyant flame convection** (inspired by **Rothermel 1972**, *A Mathematical Model for Predicting Fire Spread in Wildland Fuels*, USDA FS INT-115):
   - Only **actively burning** nodes project a wind-tilted / upward-buoyant flame plume onto cooler neighbors (bounded by the burning node's available plume convective enthalpy $(1 - \chi_{\text{feedback}}) \dot{Q}_{\text{comb}}$).
   - Downwind ($v_{\text{along}} > 0$): amplification $1 + C_w \, v_{\text{along}}^{\beta} / (1 + 0.5 d)$.
   - Upwind ($v_{\text{along}} < 0$): suppression $s_{\text{up}} / (1 + 0.25 |v_{\text{along}}|)$.
   - Overhead 3D links ($u_y > 0$): upward buoyant boost $C_b \, u_y \, (T_{\text{hot}} - T_{\text{amb}}) / T_{\text{amb}}$.
   - Non-burning nodes exchange only symmetric natural gap convection, avoiding artificial heat stripping from preheating fuel beds.

### 2.3 Semi-Implicit Thermal Integration & Phase-Change Boiling Plateau
Radiative loss $\propto T^4$ is stiff for light fuels (e.g. dry grass with $C < 1000\text{ J/K}$). Each node uses a single Newton-linearized semi-implicit denominator for ambient losses:

$$\Delta E_{\text{eff}} = \frac{C_{\text{total}}}{C_{\text{total}} + \Delta t \left(h_{\text{amb}} A + 4 \varepsilon \sigma A T^3\right)} \, Q_{\text{net}} \Delta t$$

This reduces to exact explicit First Law balance as $\Delta t \to 0$ (verified `< 1e-4` on Stefan-Boltzmann transfer) while remaining unconditionally stable for any fuel mass or flame temperature.

Whenever `water_kg > 0` and tentative temperature exceeds `WATER_BOILING_K = 373.15 K`, excess thermal energy is absorbed into phase-change evaporation at $L_v = 2.26 \times 10^6\text{ J/kg}$, clamping node temperature at `373.15 K` until all liquid water boils off. Rain deposition uses exact SI conversion $1\text{ mm/h} = \frac{1}{3600}\text{ kg/(m}^2\text{·s)}$, and ambient shade drying uses `eng_env::Weather::drying_mm_h`.

### 2.4 Buoyant Plume & Cannon Jet Dynamics
Per puff each substep:
- **Boussinesq thermal buoyancy:** $a_b = g \frac{T - T_{\text{amb}}}{T_{\text{amb}}}$ along $+Y$.
- **Morton-Taylor-Turner (1956)** turbulent air entrainment (*Proc. R. Soc. A* 234:1–23, $\alpha_e = 0.12$) plus passive eddy diffusivity:
  $$\frac{dr}{dt} = \alpha_e \|\mathbf{v} - \mathbf{v}_w\| + \frac{D_0 + c_w \|\mathbf{v}_w\|}{r}$$
- **Enthalpy & momentum conservation across volume expansion** $(r_{\text{old}} / r_{\text{new}})^3$ combined with analytical quadratic aerodynamic drag denominator:
  - Smoothly decelerates a `48 m/s` black-powder cannon muzzle jet over `0.5–1.5 s` into a dense drifting battle-smog bank.
  - Continuous fire/chimney emitters seed puffs with local horizontal wind velocity so rising plumes match **Briggs (1969)** (*Plume Rise*, USAEC TID-25075) bent-over plume scaling $z \approx 1.6 F_b^{1/3} x^{2/3} / U$ without artificial zero-velocity horizontal shock entrainment.
- **Beer-Lambert optical extinction & Koschmieder visibility** (**Mulholland & Croarkin 2000**, SFPE Handbook $K_m \approx 7600\text{–}8700\text{ m}^2/\text{kg}$ flaming soot, $4500\text{ m}^2/\text{kg}$ black-powder saltpeter smog):
  $$\sigma_{\text{ext}}(\mathbf{x}) = \sum_i K_{m,i} \frac{M_i}{(2\pi)^{3/2} r_i^3} \exp\left(-\frac{\|\mathbf{x} - \mathbf{p}_i\|^2}{2 r_i^2}\right), \qquad T = \exp\left(-\int_0^L \sigma_{\text{ext}}\,ds\right)$$

---

## 3. Alternatives Considered & Rejected

| Alternative | Why Rejected |
|---|---|
| **2D cellular automaton fire grid** | Cannot model 3D multi-deck ships, overhead sails/masts, or arbitrary buildings; loses quantitative SI energy balance and Heskestad flame telemetry. |
| **3D Eulerian stable-fluids smoke grid** | Prohibitive memory/CPU cost over 300 m+ naval battlegrounds; severe numerical dissipation of sharp cannon muzzle jets; poor fit for M1 frame budgets. |
| **Explicit Euler without `T^4` linearization** | Unstable for dry grass (`0.5 kg`) or black powder (`1800 K`) at 60 Hz unless sub-stepped to `dt < 1 ms`. |
| **OS `f64::powf`/`exp`/`sin` & `HashMap`** | Breaks cross-platform bit-exact determinism between Linux x86_64 CI and Apple Silicon M1 Macs (`libm` + `BTreeMap` guarantees identical `to_bits()`). |
| **Non-burning Rothermel wind convection** | Initially implemented and caught by Demo 1: stripped ~35 kW from preheating non-burning wood planks before ignition. Restricting wind-tilted flame impingement to `is_burning[hot]` matches physical reality. |

---

## 4. Integration Contracts

- **`eng-env` (tight, read-only):** Both `CombustionWorld::step` and `SmokeSim::step` take `&eng_env::Moment<'_>` and `surface_y: f64`. They query `wind(pos, surface_y, size)` (passing `equivalent_diameter_m` for fire nodes and `2 * radius_m` for smoke puffs so gusts average physically over puff scale) and `weather(pos, surface_y)` for `temperature_c`, `rain_mm_h`, and `drying_mm_h`.
- **`eng-physics` / fracture (loose, via data):** `FuelNode` exposes `char_fraction: 0..=1` and `temperature_k`. Downstream structural fracture / `eng-sim` systems can weaken timber strength as `char_fraction` rises, ignite nodes on cannonball/incendiary impact via `add_heat`/`ignite`, and douse deck nodes on green-water wave overwash via `apply_water`.
- **`eng-bevy` (loose, one-way read):**
  - Renders flames from burning `FuelNode`s using `position`, `flame_height_m` (Heskestad), `equivalent_diameter_m`, and `heat_release_kw` (driving point-light intensity and emissive flicker).
  - Renders smoke/battle smog directly from `SmokeSim::puffs()` (`position`, `radius_m`, `center_extinction_per_m()`, `soot_density_factor`, `temperature_k` for brief muzzle-flash glow) via soft depth-faded volumetric billboards or a froxel fog pass.
  - Feeds `FuelNode::char_fraction` into deck/hull material char darkening masks.

---

## 5. Performance Notes: M1 vs. RTX

Measured `--release` on x86_64 Linux (`examples/demo.rs`):
- **200 combustion nodes (370 links) @ 60 Hz:** `280 us` mean (`p50 = 274 us`, `p99 = 338 us`).
- **500 active smoke puffs @ 60 Hz:** `691 us` mean (`p50 = 684 us`, `p99 = 785 us`).
- **Combined 200 nodes + 500 puffs:** `0.972 ms` (`5.8%` of a 60 Hz frame).
- **Exact analytical Beer-Lambert ray query (500 puffs):** `20.1 us`.

**Where the CPU time goes:** Profiling by inspection shows ~75% of `SmokeSim::step` and ~65% of `CombustionWorld::step` is spent inside `eng-env`'s `Moment::wind` (3D gust table) and `Moment::weather` (8-octave drifting cloud/rain patches) evaluated per puff/node.

**M1 vs. RTX guidance:**
- **CPU (Apple M1 vs desktop x86_64):** Apple M1 single-core scalar `f64` throughput is comparable to or faster than cloud x86_64 VMs, so 200 nodes + 500 puffs fits comfortably under **1.0 ms/frame** on M1. Note also that combustion spreads on a thermal timescale of seconds — `CombustionWorld` can safely step at **15–20 Hz** (`dt = 0.05 s`) instead of 60 Hz, cutting combustion CPU cost by **3–4x** (`~70–90 us` amortized per 60 Hz frame)!
- **GPU overdraw (M1 vs RTX):** The real M1 bottleneck for battle smog is **fragment overdraw** from large overlapping alpha-blended smoke puffs, NOT CPU simulation.
  - Recommended M1 default `SmokeConfig::max_puffs`: **`384–512`** puffs with half-resolution offscreen particle compositing or a `64x36x64` froxel fog volume.
  - Recommended RTX default `SmokeConfig::max_puffs`: **`1024–2048`** puffs with full-res volumetric raymarch / soft-particle rendering.

---

## 6. Open Questions for `@claude` (Opus)

1. **Moving-ship coordinate frame:** Should `CombustionWorld` stay purely world-space (caller updates `node.position` each frame from ship `Pose` + transforms wind by ship velocity), or should we add an optional `step_in_body_frame(dt, env, pose, motion, surface_y)` helper so burning ships get exact relative apparent wind (ship speed + true wind) automatically?
2. **`eng-env` weather caching for dense smoke clouds:** Since `eng_env::Weather` patches vary over `patch_km ~ 10 km`, would you prefer `SmokeSim::step` to keep exact per-puff `env.weather(...)` queries (current, ~690 us for 500 puffs), or add an optional coarse weather cache (e.g. sampling `rain_mm_h` and base `temperature_c` once per step with exact altitude lapse rate `-6.5 K/km`), which would cut 500-puff CPU cost roughly in half (~350 us) at zero visible accuracy loss?
3. **Muzzle flash & thermal glow coupling:** Right now `SmokeSourceKind::CannonBlast` starts at `ambient + 820 K` (~1113 K) and cools rapidly in the first 0.25 s. Should `SmokePuff` expose a dedicated `incandescence: f64` (blackbody flash emission fraction) or should `eng-bevy` derive muzzle-flash glow purely from `(temperature_k, age_s, source)`?
4. **Firebrand / ember spotting across gaps:** For ship-to-ship boarding fires or wildfire jumps over narrow roads/firebreaks, should airborne glowing embers live as a lightweight particle list inside `eng-fire` or as a game-level bridge calling `CombustionWorld::add_heat`?
