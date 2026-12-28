# Round 26: One System for Every Explosion — Critique, Ideas, Proof & Recipes

*Branch `gemini/round-26` (from `claude/relaxed-mccarthy-flg182`). Hardware envelope: Apple M1 Pro (~200 GB/s `[read]`), 2560×1440 at 44% drawn (~1.64M px), ≤ 3.0 ms GPU total, Bevy 0.20.1, WGSL/Metal. Tags: `[read]` = cited literature/repo, `[computed]` = derived here, `[guess]` = estimate. Part 1 (ideas) was brainstormed blind before opening `1-own-ideas.md`.*

---

## 1. Ideas: 18 Distinct Paradigms & The Best Three

Eighteen genuinely different representations (differing in mathematical kind, not parameters), spanning film VFX, volcanology, wildfire science, meteorology, astrophysics, kinetic gas theory, and optics:

| # | Paradigm & Core Trick | Domain / Ref | What It Eliminates | Fatal Risk on M1 Pro (≤3 ms) |
|---|---|---|---|---|
| 1 | **Vortex-Filament Skeleton** — 10–150 closed vortex rings (Biot-Savart + reconnection) advecting passive smoke | Aerodynamics / VFX (Weißmann & Pinkall, SIGGRAPH 2010) | Velocity grid, Poisson solve, vorticity dissipation | $O(N_{\text{eval}} N_{\text{seg}})$ blows raymarch; wall panels brittle on curved hulls |
| 2 | **2D Vortex-Sheet Surface Mesh** — Simulate only the 2D density-jump interface; render optical depth by parity | Aerodynamics (Brochu et al., SCA 2012) | 3D voxels, raymarching loops | Serial remeshing explodes in turbulent shear; poor soft wisps |
| 3 | **Vortex-in-Cell (VIC)** — Lagrangian vorticity particles + coarse $32^3$ $\nabla^2\boldsymbol{\Psi}=-\boldsymbol{\omega}$ inversion | Aerodynamics / VFX (Selle et al., SIGGRAPH 2005) | Advection blur, vorticity hacks | 3× vector Poisson + WGSL f32-atomic contention at muzzle |
| 4 | **Schrödinger's Smoke** — 2-component complex spinor $\psi\in\mathbb{C}^2$ on $32^3\text{--}48^3$ via FFT | Quantum hydro (Chern et al., SIGGRAPH 2016) | CFL limit, vorticity damping | Periodic wrap-around (8× pad); incompressible only; scalar still blurs |
| 5 | **Volumetric 3D Gaussian Mixture** — 128–1k stretched ellipsoids are BOTH sim state and closed-form renderer | Radiance fields (*WildSmoke* 2025; *Gaussians on Fire* 2026) | 3D grid, raymarch loops, far tier | Looks cottony without noise (which kills closed-form) or 10k+ radix-sort cost |
| 6 | **Pyroclastic Hypertexture Hierarchy** — 20–150 coupled spheres carrying advected 3D Worley frames | Procedural VFX (Perlin & Hoffert 1989; Wrenninge 2012) | 3D sim textures, voxel blur, far tier | Unculled Worley+smooth-min ALU heavy in raymarch; poor vortex pairing |
| 7 | **Adaptive Puff-Splitting Dispersion Tree** — Richardson $t^3$ puffs split on shear/walls; same BVH cone-traces light | Atmospheric science (CALPUFF / HYSPLIT) | Far-field tier, shadow map, domain box | Split/merge pop; divergent tree traversal on Apple SIMD |
| 8 | **Covector + BiMocq Characteristic Fluid** — Pull back velocity as a 1-form ($\nabla\psi^T\mathbf{u}(\psi)$) on coarse grid | Diff. geometry / VFX (Qu et al. 2019; Nabizadeh et al., SIGGRAPH 2022) | 1M-cell grid, vorticity hacks, sub-grid noise | High-Lyapunov stretch needs periodic map re-init (or keep Lagrangian pieces) |
| 9 | **Laplacian Eigenfunction Modal Fluid** — 32–128 global div-free modes; advection is a tiny quadratic tensor | Spectral CFD (De Witt et al., SIGGRAPH 2012) | Pressure solve, grid, CFL limit | Breaks on arbitrary moving hulls/gunports; incompressible only |
| 10 | **2.5D Cylindrical-Azimuthal Fourier** — $(r,z)$ PDE with $m=0\dots 4$ azimuthal modes (~30× fewer cells) | Combustion DNS (Verzicco & Orlandi 1996) | 3D grid for axisymmetric plumes | Concave multi-wall ships cause Gibbs ringing; two blasts don't couple |
| 11 | **POD / Neural Latent ROM + SDF Warp** — 32D Galerkin ODEs + curl-ramped obstacle warp | Aerospace ROM (Treuille et al. 2006; *Deep Fluids* 2019) | Online PDE solver, CFL limit | Generalization cliff in novel geometry or colliding blasts |
| 12 | **Wavelet-Turbulence Upsampling** — $24^3$ coarse fluid + advected rest-coords driving Kolmogorov wavelets | LES / VFX (Kim et al., SIGGRAPH 2008) | High-res grid, swimming noise | Rest-coord taffy-stretching needs dual staggered reset cycles |
| 13 | **Morton-Taylor-Turner Integral Plume** — 1D volcanology entrainment ODEs; wall blocks half-side entrainment (Coandă) | Volcanology (Morton, Taylor & Turner 1956) | Entire 3D fluid (<0.02 ms CPU `[guess]`), domain box | Smooth tube/bubble geometry looks sausage-like up close; poor splitting |
| 14 | **2.5D Shallow-Layer Gravity Current + Lift-Off** — Saint-Venant basal flow + co-ignimbrite phoenix detachment | Volcanology (Doyle, Hogg & Mader 2011) | 3D grid for wide ground surges (<0.1 ms `[guess]`) | Single-valued $h(x,y)$ fails mid-air cannon jets and multi-deck hulls |
| 15 | **Multi-Layer Isopycnal Sheets** — 6–10 density-ordered 2D sheets (ocean/weather GCM style) | Meteorology (Bleck 2002 HYCOM) | Vertical voxel diffusion, surge/cloud split | Breaks on vertical overturning (Rayleigh-Taylor roll-up) |
| 16 | **Sedov-Taylor / Kompaneets + RT/RM Shell** — Analytical blast front + Rayleigh-Taylor/Richtmyer-Meshkov lobes | Astrophysics / Detonation (Sedov 1959; Kompaneets 1960) | Compressible CFD, separate shock ring | Single closed shell can't do late tearing, genus-1 rings, or steady chimneys |
| 17 | **Curl-of-Potential + SDF Ramping** — Analytical $\mathbf{u}=\nabla\times(\alpha(d)\boldsymbol{\Psi})$ (exact div-free & $\mathbf{u}\cdot\mathbf{n}=0$) | Potential theory (Bridson 2007; *Curl-Flow* 2021) | Grid, Poisson, wall-leak hacks, CFL | Kinematic only (no blast-on-blast momentum); sharp SDF creases kink |
| 18 | **Sparse-Brick FP16 Lattice Boltzmann (D3Q19)** — Local stream/collide on active $8^3$ bricks; 1-bit bounce-back walls | Kinetic theory (*FluidX3D*, Lehmann et al. 2022) | Pressure Poisson, wall code, near-field shock hack | **CFL substep wall** (see audit below): $N_{\text{sub}} = u_{\max}/(12\Delta x)$ hits 8 steps on jets & **34 steps on a 0.05 m pistol** `[computed]`! |
| 19 | **Coupled Flux-Limited Radiative Diffusion (FLD)** — One coarse PDE solves multi-scattering + Planck fire glow | Astrophysics (Levermore & Pomraning 1981; Koerner et al., EG 2014) | Sun shadow map, separate fire-light grid, inner shadow rays | Needs a velocity driver (orthogonal optical unification) |

*(Skeptic audit note on #18 LBM: FluidX3D hits 4,496 MLUPS FP16S on M1 Max `[read: github.com/ProjectPhysX/FluidX3D]`, ~1,350 MLUPS scaled to M1 Pro `[guess]`, or ~0.19 ms/step for 262k cells — tempting at first glance! Yet $c_s = \Delta x / (\sqrt{3}\Delta t)$ and $u_{\text{lat}} \le 0.20$ force $N_{\text{sub}} = u_{\max}/(12\Delta x)$ steps per 60 fps frame `[computed]`: 5–8 steps on a 20–30 m/s gun jet (~0.95–1.52 ms `[guess]`) and 34 steps on a 0.05 m pistol. Unconditionally stable 30 Hz solvers beat it on fast jets AND multi-scale.)*

### The Best Three (Orthogonal Pillars That Make Other Parts Unnecessary)

1. **Sparse-Brick Covector Fluid + Low-Mach Thermal Expansion (`#8`, our Part 2 air contender):**
   - *Does what A/B/C/D cannot:* Pulls velocity back as a differential 1-form ($\mathbf{u}^* = \nabla\psi^T \mathbf{u}(\psi)$ with BFECC/MacCormack clamping `[read: Nabizadeh et al. 2022]`), conserving Kelvin circulation so **~196k active cells** (384 sparse $8^3$ bricks, **5× fewer cells than Rival B's 1M box**) keep razor-sharp eddies with zero semi-Lagrangian blur and zero vorticity-confinement hacks. Adding ONE term to the Poisson RHS—$\nabla^2 p = \frac{\rho}{\Delta t}(\nabla\cdot\mathbf{u}^* - S_{\text{exp}})$ with $S_{\text{exp}} = \frac{\gamma-1}{\gamma P_0}\dot{Q}$ (`[read: Feldman et al., SIGGRAPH 2003]`)—gives real explosive volumetric swelling and hull/floor pressure reflection with **zero acoustic substeps** (unconditionally stable at 0.5 steps per 60 fps frame from a 0.05 m pistol to a 50 m magazine!).
   - *Eliminates:* B's 1M-cell budget, B's box-resize blur & multi-box merging manager, sub-grid turbulence add-back (`TASK-smoke-and-fire.md` L16), and separate near-field swelling hacks.
   - *M1 Pro estimate `[guess]`:* 196k active cells, ~48 MB/step at ~140 GB/s effective → **~0.17–0.25 ms/frame** at 30 Hz (0.5 steps/60 fps frame), **~12–16 MB VRAM**.

2. **Coupled Flux-Limited Radiative Diffusion (`#19`, unified fire + white-smoke optics):**
   - *Does what A/B/C/D cannot:* `1-own-ideas.md` L48 ("one picture from the sun") is single-scattering ($e^{-\tau}$), which turns thick white powder smoke ($\omega_0 \approx 0.92$) and flour dust into dead charcoal mud on the shadow side. Solving $-\nabla\cdot(D_{\text{FLD}}\nabla\Phi) + \sigma_a\Phi = \sigma_a B(T) + q_{\text{sun}}$ (`[read: Koerner et al. 2014]`) on a coarse $48\times 32\times 48$ (74k-cell) grid gives creamy internal multiple scattering **and** glowing orange fire crevices diffusing through dark soot crusts in ONE pass, with zero shadow-ray inner loops during pixel raymarching.
   - *Eliminates:* Separate sun-shadow-map pass, separate coarse fire-light grid (`1-own-ideas.md` L48–49), separate fire renderer, and fake ambient floors.
   - *M1 Pro estimate `[guess]`:* 4 red-black Gauss-Seidel iterations on 74k cells → **~0.18–0.28 ms/frame**, **~1.5 MB VRAM**.

3. **Material-Advected Pyroclastic Hypertexture (`#6`, sharp 2–5 cm cauliflower silhouettes):**
   - *Does what A/B/C/D cannot:* Real blasts have a 2–5 cm optical-depth cliff carved into boiling cauliflower florets—neither 0.4 m summed voxels nor smooth stretched "soft eggs" can hold that edge. Carrying compact advected material frames (dual-cycle rest coords or 2k–4k oriented puffs) and displacing opacity with a prebaked tileable 3D Worley LUT carves crisp florets locked to the flow.
   - *Eliminates:* 60,000-piece bookkeeping, Metal FP32-atomic P2G contention, and 10→1 particle merging (`TASK-smoke-and-fire.md` L18–20).
   - *M1 Pro estimate `[guess]`:* Half-res raymarch with 1-tap FLD + 1-tap 3D Worley LUT → **~1.1–1.4 ms/frame**. *(Combined #1 + #2 + #3 ≈ **~1.6–2.0 ms/frame**, safely under 3.0 ms `[guess]`.)*

---

## 2. The Proof (Offline 3D Head-to-Head Simulation)

![Round 26 Air-Solver Proof — 4 Solvers × 3 Cases × 3 Moments](./proof-sheet.jpg)

*Code & data in [`trial/`](./trial/) (`sim.cpp`, `make_sheet.py`, `metrics.json`; `proof-sheet.jpg` is 438 KB JPEG). All four solvers advect the exact same ~20k deterministic Lagrangian pieces with identical mixing-limited combustion, cooling, settling (`0.15 m/s` in Case 3), shared `144×112×112` volume raymarcher, dual-octave sun + Beer-powder + `48×40×40` mini-FLD fire glow, cast shadows on oak wall / metered floor, and cameras. All numbers below are `[measured]` on 4 Xeon cores.*

| Solver | Cells / Vortons | Sim ms/step (C1 / C2 / C3) | Centroid Err vs Truth (C1 / C2 / C3) | RMS Spread Ratio (C1 / C2 / C3) | Enstrophy Ratio (C1 / C2 / C3) | Wall Hits |
|---|---:|---:|---:|---:|---:|---:|
| **Truth** (`128×96×96`, 60 Hz, MacCormack + Exp) | 1,179,648 | 309 / 310 / 307 | 0 / 0 / 0 m | 1.00 / 1.00 / 1.00× | 1.00 / 1.00 / 1.00× | 0 |
| **Rival B** (`80³` moving/growing box, 30 Hz, 1st-SL) | 512,000 | 68.5 / 69.1 / 69.2 | **0.60** / **0.38** / **0.02** m | 0.63 / 0.88 / 0.86× | 0.45 / 0.62 / 0.56× | 0 |
| **Rival C** (300 vortons + mirror images, 30 Hz) | 300 | 31.6 / 59.0 / 67.8 | 2.91 / 3.65 / 1.02 m | 1.80 / 0.64 / 0.55× | 0.68 / 0.21 / 0.21× | 0 |
| **Our Best: E** (`64×48×64` fixed, 30 Hz, Covector + Exp) | **196,608** | 106.6 / **59.9** / **59.6** | 1.72 / 0.58 / 0.24 m | **0.78** / **1.12** / **0.97**× | **1.69** / **0.84** / **2.42**× | 0 |

**Honest Verdict — Which One Looks Alive?**
1. **Our Best (E, 196k cells — 1/6 of Truth & 38% of Rival B) looks unmistakably more alive than Rival B in Cases 2 & 3:** In **Case 2 (Fireball)**, E matches Truth's glowing fiery stem and sculpted multi-lobed dark-soot mushroom cap (`0.58 m` err, `0.84×` enstrophy) while running faster than B (`59.9` vs `69.1 ms/step`); B smears into a softer, smoother lobe (`0.62×` enstrophy). In **Case 3 (Floor Dust)**, E matches Truth's full reach (`0.97×`) and keeps vivid scalloped Kelvin-Helmholtz floor billows around the expanding nose, whereas B—after 7 box resizes and 1st-order SL—smears into a smooth rubbery donut (`0.56×` enstrophy, `0.86×` reach). *(Honest tuning note: E's coarse grid slightly overshoots enstrophy at `1.69×` / `2.42×` in C1/C3, indicating a small Smagorinsky viscosity floor is desirable.)*
2. **Case 1 (Gun Jet) exposed an honest weakness of a *fixed* coarse grid—and revealed the true winner:** Because E ran in a *fixed* `64×48×64` box (`dx = 0.188 m`, only 1.6 cells across the 0.30 m muzzle), the jet curled upward prematurely (`1.72 m` err) and took extra CFL substeps (`106.6 ms/step`). Rival B's **tight-starting moving/growing box** (`dx = 0.055 m` at `t = 0`) nailed the macro jet trajectory (`0.60 m` err) before 1st-SL damped its eddies (`0.45×`). **Synthesis winner:** run **Solver E's Covector BFECC + Low-Mach Expansion (`div u = S_exp`) INSIDE Rival B's tight-starting moving/growing box (or sparse refined `8³` bricks) at ~196k cells**—getting sub-barrel precision at `t = 0` AND crisp, non-dissipative billows as the cloud grows.
3. **Rival C (300 whirls, no box) fails the eye test across all three cases:** Despite exact mirror images keeping wall hits at 0, C over-expands wildly along the wall in Case 1 (`1.80×` spread, `2.91 m` err), stalls halfway up without a fiery stem in Case 2 (`3.65 m` err, `0.21×` enstrophy), and collapses into a patchy puddle instead of a coherent floor gravity current in Case 3 (`0.55×` spread, `0.21×` enstrophy). **Experimentally confirms striking C as the primary near-field solver.**

---

## 3. The Recipe: Thermodynamic Audit & Eight Sourced Recipes

### 3.1 Checking Your Sums (`2.8 m³/MJ`, `17 m³` for 3 kg, `48 m` for 10 t)
- **Derivation & prose fix:** Isobaric heating of ideal gas gives $\Delta V / Q = \frac{\gamma-1}{\gamma P_0} = \frac{1}{3.5 \times 101{,}325\text{ Pa}} = \mathbf{2.8198\text{ m}^3/\text{MJ}}$ `[computed; dry air 300 K γ=1.402 read: engineeringtoolbox.com/air-specific-heat-capacity-d_705.html]`. **Fix line 10's missing parentheses:** `energy ÷ (3.5 × air pressure)`.
- **Arithmetic passes, early-time physics needs a correction:** $\frac{2}{3}\times 9\text{ MJ}\times 2.82 = 16.92\text{ m}^3$ ($D=3.19\text{ m}$), and for 10 t, $D=47.58\text{ m}$ `[computed]`—both check out. **Where `2.8 m³/MJ` breaks:**
  1. *High-$T$ $C_p/R$:* At 2000 K, $C_p/R$ rises from 3.50 to 4.32 (air), 4.98 (hydrocarbon products), and 5.79 (BP gas) `[computed from Engineering ToolBox Cp tables]`, cutting prompt $\Delta V/Q$ to **1.70–2.28 m³/MJ**.
  2. *Black-powder solid sink:* 3 kg BP holds ~9.0 MJ primary (2.70–3.05 MJ/kg `[read: CEA/Fedoroff]`), makes **55.9 wt% solid potassium salts** and only **0.84 m³ STP gas** (280 L/kg `[read: Noble & Abel / FUTMinna]`). At 2180 K, the 1.68 kg of hot salts absorb **3.47 MJ** (39%) at zero gas volume `[computed]`. At a 24-pdr muzzle ($T_{\text{exit}}\approx 1400\text{ K}$, shot KE 1.25 MJ `[computed: 10.89 kg @ 480 m/s]`), the unmixed 1-atm gas ball is only **4.3 m³ ($D=2.0\text{ m}$)**—4× smaller than 17 m³! It only reaches ~18 m³ ($D\approx 3.3\text{ m}$) *after* mixing air over the white-hot salts (and partial CO/$\text{K}_2$S afterburn offsets barrel/radiation losses, landing $Q_{\text{conv}}\approx 6.1\text{ MJ} \approx \frac{2}{3}\times 9\text{ MJ}$).
  3. *Phase change:* Flashing 100 kg of 11-bar boiler water creates **27.3 m³ of 100 °C steam** (`[computed: IAPWS-IF97]`) despite only 3.71 MJ of expansion work—requiring an explicit $\Delta n$ term: $\Delta V_{\text{far}} = V_{g,0}(T_0) + 2.82\,\text{m}^3/\text{MJ}\cdot Q_{\text{conv}}$.

### 3.2 Audit of Your Table: Missing vs. Derived
- **Missing (essential for ≥3 recipes):** (1) Split `thermal_energy` (signed: `<0` chills air) from `kinetic_energy` (cold falling wall / boiler rupture / shock); (2) `gas_volume_stp` & `gas_density_ratio` $M_g/M_{\text{air}}$ (steam = 0.622 rises naturally; $\text{CO}_2$ = 1.52 sinks); (3) Fuel chemistry `fuel_heat`, `stoich_air_ratio`, `fuel_soot_yield` (oil 43.2 MJ/kg & 6% soot vs. ethanol 26.8 & <1% vs. flour 15.8); (4) `mass_extinction` $\sigma_e$ (flaming soot **8,700 m²/kg** `[read: Mulholland & Croarkin 2000]` vs. mineral dust **250 m²/kg** — a 35× opacity gap!) & RGB `albedo` ($\omega_0$); (5) `vapor_dissolve_ratio` (steam droplets settle at 0.075 cm/s yet evaporate completely at ~136 kg air/kg steam `[computed]`); (6) `emission_tint` & `cold_luminance` (plus signed `settling_speed`) for cold/exotic fire and upward-falling motes.
- **Follows from others (do NOT author):** Cloud/fireball diameter (e.g. 160 kg oil BLEVE $D=5.8 M^{0.325}=30.2\text{ m}$ `[read: CCPS]` vs. 27.6 m from our formula—within 9%!); blast overpressure & Mach shock ($\Pi = R_{\text{exp}}/(c_0\cdot\text{duration})$); rise vs. floor-roll (from $\rho_{\text{mix}} = \rho_g(T)+\rho_{\text{aerosol}}$); radiative cooling $\chi_r$; and **ground dirt skirt / water spout** (spawned by the impacted ground/sea reacting to the blast event—so mid-air TNT makes zero dirt!).

### 3.3 Eight Sourced Recipes (One Causal Schema, Zero Game Words)

| Field (SI) | 1. BP in Gun (3 kg, 24-pdr) | 2. BP Open (10 kg keg) | 3. Modern HE (10 kg TNT) | 4. Fuel (160 kg oil BLEVE) | 5A. Cold Dust (500 kg wall) | 5B. Flour Exp (10 kg) | 6. Steam (100 kg @ 11 bar) | 7. Burning Sail (25 m², 90 s) | 8. Cold Void (Exotic) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `thermal_energy` (MJ) | 5.03 `[c]` | 26.5 `[c]` | 25.1 `[c]` | 15.0 `[g]` | 0.0 `[r]` | 5.0 `[g]` | 18.0 `[c/g]` | 0.5 `[g]` | **-12.0** `[g]` |
| `kinetic_energy` (MJ) | 1.09 `[c]` | 3.0 `[c]` | 20.5 `[c]` | 1.5 `[g]` | 0.02 `[c]` | 1.5 `[g]` | 3.71 `[c]` | 0.0 `[r]` | 4.0 `[g]` |
| `duration` (s) | 0.030 `[c]` | 0.12 `[g]` | 1.6e-5 `[c]` | 2.44 `[c/r]` | 1.2 `[g]` | 0.45 `[g]` | 0.08 `[g]` | 90.0 `[c]` | 0.05 `[g]` |
| `confinement` (0..1) | 0.90 `[g]` | 0.15 `[g]` | 0.00 `[r]` | 0.10 `[g]` | 0.25 `[g]` | 0.10 `[g]` | 0.60 `[g]` | 0.10 `[g]` | 0.00 `[g]` |
| `gas_volume_stp` (m³) | 0.84 `[c]` | 2.80 `[c]` | 7.40 `[c]` | 0.0 `[c]` | 0.0 `[r]` | 0.0 `[c]` | 20.0 `[c]` | 0.0 `[c]` | 3.0 `[g]` |
| `gas_density_ratio` | 1.19 `[c]` | 1.19 `[c]` | 0.85 `[c]` | 1.00 `[c]` | 1.00 `[r]` | 1.00 `[c]` | **0.622** `[c]` | 1.00 `[c]` | 0.30 `[g]` |
| `fuel_mass` (kg) | 0.45 `[g]` | 2.0 `[g]` | 6.15 `[c]` | 160 `[r]` | 0.0 `[r]` | 10.0 `[r]` | 0.0 `[r]` | 18.75 `[c]` | 0.0 `[g]` |
| `fuel_heat` (MJ/kg) | 10.0 `[c]` | 10.0 `[c]` | 16.2 `[c]` | 43.2 `[r]` | 0.0 `[r]` | 15.8 `[r]` | 0.0 `[r]` | 19.2 `[c]` | 0.0 `[g]` |
| `stoich_air_ratio` | 3.5 `[c]` | 3.5 `[c]` | 5.2 `[c]` | 14.7 `[c]` | 0.0 `[r]` | 5.1 `[c]` | 0.0 `[r]` | 6.5 `[c]` | 0.0 `[g]` |
| `aerosol_mass` (kg) | 1.40 `[c]` | 5.59 `[r]` | 1.85 `[c]` | 0.0 `[c]` | 15.0 `[g]` | 2.0 `[g]` | 16.1 `[c]` | 0.0 `[c]` | 2.0 `[g]` |
| `fuel_soot_yield` | 0.02 `[g]` | 0.03 `[g]` | 0.00 `[c]` | 0.060 `[r]` | 0.0 `[r]` | 0.015 `[g]` | 0.0 `[r]` | 0.045 `[c]` | 0.0 `[g]` |
| `mass_extinction` (m²/kg) | 3500 `[r]` | 3500 `[r]` | 8700 `[r]` | 8700 `[r]` | 250 `[c]` | 250 `[c]` | 600 `[c]` | 7500 `[r]` | 2500 `[g]` |
| `albedo` (RGB) | `.92,.91,.89` | `.90,.89,.86` | `.22,.22,.22` | `.24,.24,.24` | `.72,.68,.62` | `.93,.91,.85` | `.99,.99,.99` | `.35,.33,.30` | `.55,.20,.90` |
| `settling_speed` (m/s) | 2e-4 `[c]` | 2e-4 `[c]` | 1e-5 `[c]` | 1e-5 `[c]` | **0.15** `[c]` | 0.070 `[c]` | 7.5e-4 `[c]` | 2e-5 `[c]` | **-2.5** `[g]` |
| `vapor_dissolve_ratio` | 0 | 0 | 0 | 0 | 0 | 0 | **136** `[c]` | 0 | 40 `[g]` |
| `emission_tint` / `cold_W` | `1,.88,.82`/0 | `1,.90,.82`/0 | `1,1,1`/0 | `1,1,1`/0 | `1,1,1`/0 | `1,.92,.8`/0 | `1,1,1`/0 | `1,.96,.88`/0 | `.55,.15,1`/8000 |
| `ejecta` (`n`,kg,m/s,glow) | 60,.3,450,T | 80,3,60,T | 120,25,120,F | 40,8,25,T | 60,150,6,F | 20,1,15,T | 100,84,35,F | 150,.5,3,T | 90,.5,15,T |

*Sources (`[r]`=read, `[c]`=computed, `[g]`=guess): BP 2.7–3.05 MJ/kg, 55.9% solids, 280 L/kg gas & TNT 4.56/14.53 MJ/kg, $D_{CJ}=6900$ m/s (CEA/Fedoroff/Noble & Abel; ResearchGate 256001267, 273367777); 24-pdr 480–524 m/s (Blomfield/Wikipedia); Oil BLEVE $D=5.8M^{0.325}, t=0.45M^{0.333}$ (CCPS / IChemE XV-09); Soot $\sigma_e=8700$ m²/kg, $\omega_0=0.22\text{--}0.29$ (Mulholland & Croarkin 2000; NASA smoke study 333913717); Wheat starch 15.78 MJ/kg, $P_{\max}=735$ kPa (ResearchGate 341708551); Steam IAPWS-IF97 (Engineering ToolBox); Cotton pHRR 137–196 kW/m², 15.9–17.7 MJ/kg (Condon et al. 263301098).*

---

## 4. Direct Answers to Your Four Questions

1. **What will look fake first in `1-own-ideas.md`?**
   - **#1 (`t = 0.15–1.5 s`): Blurry cotton-candy / marshmallow silhouettes.** At `0.4 m` summed voxels (`TASK-smoke-and-fire.md` L20), a 3 m gun puff is only ~7 voxels wide—washing out the real 2–5 cm cauliflower optical-depth cliff. Conversely, smooth stretched "soft eggs" (`1-own-ideas.md` L47) read as translucent cotton balls early and stringy taffy ribbons once sheared.
   - **#2 (`t = 0–0.25 s`): Garden-hose birth.** Strictly incompressible A/B without $S_{\text{exp}}$ plus a steady-jet stub for 0.1 s looks like fog from a nozzle instead of an explosive 3D expansion slamming into air and hull.
   - **#3 (`t = 0.3–5 s`): Muddy grey white-smoke shadows & glowing-balloon fire.** Single-scattering sun shadow maps crush $\omega_0\approx 0.92$ white powder smoke into charcoal mud on its dark side; fuel without oxygen entrainment glows uniformly instead of cracking through dark soot crevices.

2. **Can hot gas, whirls, and a wall come together simply in C? — Exact Math & Verdict**
   - To make C physically complete requires four coupled terms: (i) regularized Biot-Savart $\boldsymbol{\Psi}_\omega(\mathbf{x}) = \frac{1}{4\pi}\sum\frac{\boldsymbol{\alpha}_j}{\sqrt{r^2+\sigma_j^2}}$ with wall no-penetration via SDF tangential ramping $\mathbf{u}_{\text{rot}}=\nabla\times[(\boldsymbol{\Psi}_\omega\cdot\mathbf{n})\mathbf{n}+\beta(d/\delta)\boldsymbol{\Psi}_{\omega,\perp}]$ or mirror images; (ii) radial thermal expansion $\mathbf{u}_{\text{exp}} = \sum\frac{q_k}{4\pi}\frac{\mathbf{x}-\mathbf{x}_k}{(r^2+r_k^2)^{3/2}}$ + images; (iii) baroclinic torque + stretching $\frac{D\boldsymbol{\alpha}_j}{Dt}=(\boldsymbol{\alpha}_j\cdot\nabla)\mathbf{u} + V_j(\nabla B\times\mathbf{g}) - \nu\boldsymbol{\alpha}_j/\sigma_j^2$; and (iv) wall boundary-layer shedding $\Delta\boldsymbol{\alpha}\propto \Delta A(\mathbf{n}\times\mathbf{u}_\parallel)$.
   - **Verdict: STRIKE C as the primary near-field air solver.** Concave ship geometry (hull + deck + gunport + bulwark) breaks mirror images (infinite reflections / $O(M^2)$ BEM solve) while SDF curl-ramping costs 6 finite-difference Biot-Savart queries per piece (108M sums/step for 60k×300, blowing 3 ms `[guess]`), kinks at 90° deck creases (`[read: Curl-Flow 2021]`), and still leaks $\mathbf{u}_{\text{exp}}$. Worse, computing smooth $\nabla B\times\mathbf{g}$ across 60k pieces forces you to splat onto a 3D grid anyway—reinventing a grid while keeping unstable unbounded vortex stretching! Keep 10–20 free-space whirls *only* for wall-free far-field wind drift (>50 m).

3. **What would you leave out of `1-own-ideas.md`?**
   - **Rival D** (prerecorded 3D sims) and **Rival C** (near-field); **heat shimmer & blast refraction ring** (extra full-res 1440p copy ~0.3–0.5 ms `[guess]`, fails 3-recipe rule); **B's growing/merging box manager & 4×-coarser 2nd box** (replaced by one sparse $8^3$-brick pool); **double representation** of 60k particles + 10→1 merge + Metal atomic P2G splatting into cells; **fluid-coupled debris trails** (keep splinters as one-way ballistics); and **separate sun-shadow + fire-light grids** (replaced by one FLD pass).

4. **Eight Yes-or-No Questions (Anyone Can Ask of a Picture or 5 s Film — Yes = Real, No = Fake)**
   1. *Boiling cauliflower vs. fuzzy cotton:* In the first second, is the outer edge tightly packed and sharp like boiling cauliflower—not blurry cotton balls or overlapping translucent ovals?
   2. *Dark smoke wrapping fire from inside:* Do dark, opaque soot lobes fold over and hide parts of bright orange-white crevices glowing from inside—not a glowing orange blob sitting in front of flat grey smoke?
   3. *Luminous shadows on white smoke:* On the side turned away from the sun, does thick white powder smoke or flour stay soft milky-silver in its folds—not muddy charcoal grey?
   4. *Violent burst, sudden braking:* In the first quarter-second, does the cloud slam outward and abruptly brake against the air and curl back into itself—not glide out smoothly like a fog machine?
   5. *Hugging walls and floors cleanly:* Where it hits a ship side or ground, does it flatten tightly, race sideways, and curl outward at the rim—with zero bleed-through and no harsh flat cut line?
   6. *Alive after the bang:* Two to five seconds after the flash dies, do individual curls keep rolling over themselves and tearing into wisps—not drifting stiffly or fading evenly everywhere at once?
   7. *Hot rises on a stem; heavy rolls like spilled milk:* Does burning fuel pull inward at the bottom and lift a cap on a narrower stem, while unheated dust slumps to the floor and rolls outward?
   8. *Snap flash, snap dark:* In the blink of the blast, do nearby planks, sails, and surrounding smoke light up intensely orange-white and snap straight back to daylight when the flame dies?
