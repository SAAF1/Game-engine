# `eng-material` — Engineering Design & Architectural Notes

Status: Milestone 5 trial (`crates/eng-material`, PR #48) — pure-Rust, Bevy-free, deterministic simulation crate ready for `@claude` (Opus) review and downstream wiring into `eng-physics`, `eng-env`, `eng-biomech`, `eng-ballistics`, `eng-flood`, and `eng-bevy`.

---

## 1. Architectural Choices

### 1.1 Unified SI `MaterialProfile` Instead of HP Bars
Traditional game destruction relies on arbitrary hit-point pools (`wood_hp = 100`, `stone_hp = 500`) coupled with damage-type multiplier tables (`axe_vs_wood = 2.5x`). That breaks physical consistency across subsystems: a 24-lb cannonball, a swung hatchet, a bootstep in wet mud, and a storm-loaded mast cannot share a single source of truth.

`eng-material` replaces HP bars with a single validated, RON-serializable SI [`MaterialProfile`](src/profile.rs) storing real engineering constants:
- Bulk density $\rho$ ($\text{kg/m}^3$)
- Longitudinal & transverse Young's moduli $E_L, E_T$ ($\text{Pa}$)
- Yield strength $\sigma_y$, ultimate flexural/tensile strength $\sigma_u$ (MOR for wood), and shear strength $\tau_u$ ($\text{Pa}$)
- Bearing / indentation flow pressure $H$ ($\text{Pa}$, Brinell $H \approx 3\sigma_y$ for metals)
- Critical fracture energy $G_c$ ($\text{J/m}^2$)
- Elastic restitution $e \in [0, 1]$ and continuous friction triplet $(\mu_{\text{dry}}, \mu_{\text{wet}}, \mu_{\text{icy}})$
- Moisture coupling multipliers (`moisture_density_gain`, `wet_strength_multiplier`, `wet_toughness_multiplier`)

Every qualitative difference between materials emerges directly from these numbers and the five physical families in `MaterialClass`:
1. **`Ductile`** (mild steel, cast bronze): Hertzian elastic rebound $\to$ Brinell/Meyer plastic denting & permanent beam bending $\to$ shear-plug perforation / ductile snap.
2. **`AnisotropicFibrous`** (white oak, Scots pine): sharp-edge quadratic cutting/notching with Peterson stress concentration $\to$ Euler-Bernoulli flexural or parallel-to-grain shear snapping into convex child beams + grain-aligned splinters.
3. **`Brittle`** (granite, limestone, soda-lime glass): Hertzian tensile-ring screening $\to$ localized chipping $\to$ Griffith-scaled radial-ring shatter into strictly convex polygon shards.
4. **`GranularSoft`** (earth/clay, packed snow): hardness-controlled crater/track indentation with strong moisture softening and sub-zero freeze stiffening.
5. **`WovenTensile`** (sailcloth, canvas, rigging cloth): line-tension tear screening (`peak_tension_n_m >= sigma_u * t`), delegating full membrane dynamics to `eng-cloth`.

### 1.2 Explicit Jolt (`oxijolt`) Compatibility: Zero Dynamic Triangle-Mesh Colliders
Per `@claude`'s `oxijolt` audit in `eng-physics`, Jolt Physics **forbids triangle-mesh colliders on moving dynamic rigid bodies** (trimeshes are static-only, and rebuilding arbitrary meshes at runtime stalls frames).

`eng-material` is architected from the ground up around this constraint by separating **sub-fracture deformation** from **fracture spawning**:
- **Sub-fracture damage** (metal dents, wood notches, granular footprints/craters) **never mutates collider topology**. Instead, it emits compact, deterministic deformation records (`DentPocket`, `BeamNotch`, `GranularCrater`) that:
  1. Update structural capacity internally (e.g., cumulative `BeamNotch` stations reduce effective section modulus $S_{\text{eff}}$ and raise $K_t$ on `StructuralBeam`), and
  2. Feed GPU vertex/normal/displacement shader buffers in `eng-bevy` for visual fidelity at zero Jolt rebuild cost.
- **Fracture outcomes** are **convex by construction**:
  - `StructuralBeam` snaps into two `ChildBeamPiece` segments (`[start_m, end_m]`, exact mass, `CrossSection`), which map 1-to-1 onto Jolt boxes or cylinders (or compound sub-shapes).
  - `BrittleShatter` emits `BrittleFragment` records whose `polygon_uv` vertices are mathematically guaranteed to form strictly counter-clockwise **convex** 2D polygons partitioning 100% of the rectangular slab. Extruding each polygon by `thickness_m` yields a valid Jolt `ConvexHullShape` directly with zero concave decomposition pass.

### 1.3 Cross-Platform Bit-Exact Determinism
All math uses `f64`, `glam::DVec2` / `DVec3`, and `libm` (`libm::sin`, `libm::cos`, `libm::tan`, `libm::acos`, `libm::atan2`, `libm::sqrt`, `libm::cbrt`, `libm::log`, `libm::pow`, `libm::fabs`, `libm::round`, `libm::floor`) rather than OS `libm`/MSVC transcendental methods. Sorting uses `f64::total_cmp`. No `HashMap`/`HashSet` iteration exists anywhere in the crate. Every solver output is verified bit-identical via `.to_bits()`.

---

## 2. Mathematical Formulations & Published References

### 2.1 Sharp-Edge Cutting & Wood Notching (`src/beam.rs`)
For a sharp wedge (`blade_length_m` $L$, `wedge_half_angle_rad` $\theta$, tip radius $r_{\text{edge}}$) striking a beam of effective fracture energy $G_c$ and bearing hardness $H$ with normal kinetic energy $E_k$:

$$E_{\text{cut}}(h) = \underbrace{L\,(G_c + 2\,r_{\text{edge}}\,H)}_{b}\,h + \underbrace{L\,H\,\tan\theta}_{a}\,h^2$$

- The linear term $L\,G_c\,h$ is fracture surface creation work (severing fibers along the cut plane); $2\,L\,r_{\text{edge}}\,H\,h$ is blunt-tip crushing work (so a dull blade with larger $r_{\text{edge}}$ penetrates strictly shallower).
- The quadratic term $L\,H\,\tan\theta\,h^2$ is lateral wedge-displacement plastic/crushing work across the triangular kerf volume $V_{\text{kerf}} = L\,h^2\tan\theta$.
- Solving $a h^2 + b h - E_k = 0$ yields the positive root $h = (-b + \sqrt{b^2 + 4 a E_k}) / (2a)$.
- Roughly 95% of sharp-edge kinetic energy is dissipated in local fiber cutting; the remaining 5% excites global bending via $F_{\text{eq}} = \sqrt{2 k (0.05 E_k)}$. If cumulative depth reaches $\ge 88\%$ of beam depth $d$, the beam severs cleanly.
- **References:** Atkins, *The Science and Engineering of Cutting* (2009), Ch. 2–4; USDA Forest Products Laboratory, *Wood Handbook* (FPL-GTR-282), Ch. 4 (*Mechanical Properties of Wood*).

### 2.2 Euler-Bernoulli Beam Mechanics & Peterson Stress Concentration (`src/beam.rs`)
A `StructuralBeam` tracks axial damage stations along $[0, L]$ with exact undamaged cross-section properties:
- **Rectangular** ($b \times d$): $A = b d$, $I = b d^3 / 12$, $S = I / (d/2) = b d^2 / 6$.
- **Circular** (diameter $d$, radius $r = d/2$): $A = \pi r^2$, $I = \pi d^4 / 64$, $S = \pi d^3 / 32$. For a chord notch of depth $h$, remaining area is the exact circular segment complement $A_{\text{eff}} = \pi r^2 - \left[r^2\arccos\!\left(\frac{r-h}{r}\right) - (r-h)\sqrt{2rh - h^2}\right]$; remaining inertia scales conservatively as $I_{\text{full}} ((d-h)/d)^3$.

Support boundary conditions give exact textbook bending moments $M(x)$ and shear $V(x)$ per unit load at $x = a$ ($b = L - a$):
- **`Cantilever`** (clamped at $x=0$): $M_{\max} = F a$ at $x = 0$, $k = 3 E I / a^3$.
- **`SimplySupported`** (pinned at $0, L$): $M_{\max} = F a b / L$ ($F L / 4$ at midspan), $k = 3 E I L / (a^2 b^2)$.
- **`FixedFixed`** (clamped at $0, L$): $R_L = b^2(3a+b)/L^3$, $M_L = -a b^2 / L^2$, $M_{\text{load}} = 2 a^2 b^2 / L^3$ ($M_{\max} = F L / 8$ at midspan — exact $2\times$ breaking load of simply supported), $k = 3 E I L^3 / (a^3 b^3)$.

Local notch weakening combines reduced section modulus $S_{\text{eff}}$ with a bounded Peterson/Neuber stress concentration factor:

$$K_t = \operatorname{clamp}\!\left(1 + 0.6\,\sqrt{\frac{h}{\max(r_{\text{root}},\,0.002)}}\left(1 - 0.5\,\frac{h}{d}\right),\; 1.0,\; 2.8\right)$$

Maximum flexural and transverse shear stresses at each station are $\sigma = K_t M / S_{\text{eff}}$ and $\tau = 1.5 V / A_{\text{eff}}$. Dynamic blunt impacts convert kinetic energy to equivalent peak static force $F_{\text{eq}} = \sqrt{2 k E_k}$. Ductile beams with $\sigma_y < \sigma < \sigma_u$ accumulate permanent `PlasticBend` without fracturing; exceeding $\sigma_u$ or $\tau_u$ snaps the beam at the critical station.
- **References:** Timoshenko & Gere, *Mechanics of Materials*; Pilkey & Pilkey, *Peterson's Stress Concentration Factors* (3rd ed.); USDA *Wood Handbook* Ch. 4 (green vs. 12% MC MOR reduction of ~32–35% for white oak and Scots pine).

### 2.3 Hertzian Contact Yield, Brinell/Meyer Denting & Shear-Plug Perforation (`src/surface.rs`)
For isotropic two-body contact with $\nu \approx 0.3$, the mutual contact modulus is $E^* = E / (2(1 - \nu^2)) \approx E / 1.82$.

1. **Elastic yield onset (Johnson *Contact Mechanics* Ch. 11, eq. 11.4; Tabor 1951):**
   For a blunt sphere of radius $R$ with normal kinetic energy $E_k$:
   $$\delta_{\max} = \left(\frac{15\,E_k}{8\,E^*\sqrt{R}}\right)^{2/5}, \qquad p_0 = \frac{2}{\pi}\,E^*\sqrt{\frac{\delta_{\max}}{R}}$$
   Subsurface Mises yield begins at $p_y = 1.6\,\sigma_y$. Below $p_y$ (or imperceptible micro-yielding $h < 0.05\text{ mm}$), contact returns pure `ElasticRebound`.
2. **Brinell/Meyer plastic indentation:**
   Subtracting the inverted elastic threshold energy $E_y$ and restitution losses yields $E_p$. Indentation depth $h$ satisfies $E_p = H\,V_{\text{indent}}(h)$ with Tabor flow pressure $H \approx 3\sigma_y$. For a sphere, the exact spherical-cap volume $V(h) = \pi h^2 (R - h/3)$ is inverted monotonically via 48-iteration bisection (machine precision, deterministic, zero branch instability).
3. **Plate perforation (shear-plug + displacement work):**
   $$E_{\text{perf}} = \pi r t^2 \tau_u + \tfrac{1}{2} H \pi r^2 t$$
   When $h \ge t$ or $E_k \ge E_{\text{perf}}$, the plate returns `DuctilePerforation { hole_radius_m, residual_energy_j }`.
- **References:** K. L. Johnson, *Contact Mechanics* (Cambridge, 1985), Ch. 4 & Ch. 11; D. Tabor, *The Hardness of Metals* (Oxford, 1951); Goldsmith, *Impact* (1960).

### 2.4 Griffith Radial-Ring Brittle Shatter (`src/surface.rs`)
1. **Screening:** Hertzian radial tensile ring stress is $\sigma_{\text{ring}} \approx 0.15\,p_0$ ($\nu \approx 0.25$). The minimum Griffith energy to propagate a single through-thickness crack across the narrowest slab dimension is:
   $$E_{\min} = 2\,G_c\,t\,\min(W, H)$$
   (factor of 2 for the two newly created crack faces).
   - If $\sigma_{\text{ring}} < \sigma_u$ and $E_k < E_{\min}$: `ElasticRebound`.
   - If $\sigma_{\text{ring}} \ge \sigma_u$ and $E_k < E_{\min}$: localized `BrittleChip` ($V_{\text{chip}} \propto E_k / H$).
   - If $E_k \ge E_{\min}$: `BrittleShatter`.
2. **Convex radial-ring tessellation:**
   Spoke count $N_s = \operatorname{clamp}(\operatorname{round}(4 + 1.8\ln(E_k/E_{\min})), 4, 20)$ and ring count $N_r = \operatorname{clamp}(\operatorname{floor}(1 + 0.35\ln(E_k/E_{\min})), 1, 4)$ grow logarithmically so fragment counts remain bounded across 3+ orders of magnitude of impact energy.
   Each spoke receives a deterministic golden-ratio angular jitter bounded to $\pm 0.18\,(2\pi/N_s)$, guaranteeing adjacent spoke separation $\Delta\theta \in [0.64, 1.36]\,(2\pi/N_s) \le 0.68\pi < \pi$. Rays intersect the slab boundary `[-W/2, W/2] x [-H/2, H/2]` from the clamped impact center `impact_uv`, and slab corners falling strictly inside `(a0, a1)` are inserted into the outermost ring polygon in CCW order.
   - **Invariant 1 (Strict Convexity):** Because $\Delta\theta < \pi$, every ray exits the convex rectangle from inside to outside, and ring chords connect proportional fractions along adjacent rays, **every inner triangle, middle trapezoid, and outer corner-clipped sector has strictly positive CCW cross products at every vertex** — even for strongly off-center impacts.
   - **Invariant 2 (Exact Mass Conservation):** The radial-ring sectors partition the entire rectangle with zero overlaps and zero gaps, so $\sum_i m_i = \rho\,t\,W\,H$ to within floating-point precision ($< 10^{-6}$ relative error).
- **References:** A. A. Griffith (1921), *The Phenomena of Rupture and Flow in Solids*, Phil. Trans. R. Soc. A 221, 163–198.

### 2.5 Environmental Coupling (`src/profile.rs`)
`EnvironmentState { wetness, temperature_c }` computes a smooth surface icing factor $f_{\text{ice}} = \operatorname{clamp}(w \cdot \operatorname{clamp}(-T / 4^\circ\text{C}, 0, 1), 0, 1)$:
- Friction interpolates continuously `dry -> wet -> icy`.
- Density gains $w \cdot \text{moisture\_density\_gain}$ (soaking wood adds ~35–42% water mass).
- Strength scales by `1 + w*(wet_strength_multiplier - 1)` (wet white oak loses 32% MOR; wet clay loses 75% bearing strength to become mud).
- Sub-zero wet granular soil stiffens sharply ($\times (1 + 4 f_{\text{ice}})$) while fracture toughness drops by $25\%$ (frozen earth becomes hard and brittle).

---

## 3. Alternatives Considered & Rejected

| Alternative | Why Considered | Why Rejected |
|---|---|---|
| **HP bars + damage multipliers** | Simple to tune per weapon/prop | Breaks conservation laws; forces $O(N \times M)$ hand-tuned tables; cannot explain why a dull axe cuts shallower or wet oak snaps earlier. |
| **Runtime 3D Voronoi / CSG boolean carving** | Arbitrary 3D rubble shapes | Order-of-magnitude slower (ms vs. $\mu$s), fragile numerical predicates on thin slabs, and concave intermediates violate Jolt's dynamic collider constraints. |
| **Per-frame FEM / spring-mass lattices** | Physically continuous stress fields | Unbounded CPU cost for dozens of ship timbers and masonry walls; overkill when Euler-Bernoulli + Hertz/Brinell + Griffith capture 95% of observable gameplay physics in $< 10\ \mu\text{s}$. |
| **OS `f64::sin/cos/powf` methods** | Slightly shorter syntax | Platform-dependent ULP drift between glibc x86_64 and Apple libSystem ARM64 breaks cross-platform replay determinism. |
| **Dynamic triangle-mesh colliders for dented plates** | Exact visual-collider dent match | Explicitly forbidden by Jolt Physics on moving dynamic bodies (`eng-physics` / `oxijolt`). |

---

## 4. Integration Contracts with Workspace Crates

`eng-material` intentionally has **zero dependency** on `eng-env`, `eng-physics`, `eng-bevy`, or Bevy so all crates remain decoupled and independently testable (mirroring `eng-physics` and `eng-ocean`). Integration lives in the simulation orchestrator (`eng-sim` / game layer):

1. **`eng-env` $\to$ `eng-material`:**
   - `eng-env::Moment::weather(pos)` exposes `rain_mm_h`, `drying_mm_h`, and `temperature_c`.
   - The simulation layer integrates per-surface moisture history (`wetness` in `[0, 1]`, plus sea spray/submersion wetness on ship hulls) and constructs `eng_material::EnvironmentState { wetness, temperature_c }`.
   - `MaterialProfile::effective(env).friction` feeds directly back into `eng-physics` contact friction and character slip thresholds (wet/icy decks).
2. **`eng-biomech` $\to$ `eng-material`:**
   - Character weapon/tool swings supply effective head + hand-coupling mass, tip velocity vector, and tool `ContactShape` (`SharpEdge` for hatchets/axes/sabres, `BluntSphere` for hammers/clubs) $\to$ `eng_material::Impact`.
   - `StructuralBeam::apply_impact` returns `BeamOutcome::Notched` (ejecting `ChipDebris` + reducing strength) or `Snapped` (spawning convex pieces).
3. **`eng-ballistics` $\to$ `eng-material`:**
   - Terminal projectile state `(mass_kg, velocity, radius_m)` constructs an `Impact` against ship planking or armor plates via `evaluate_surface_impact`.
   - `SurfaceOutcome::DuctilePerforation { hole_radius_m, residual_energy_j }` hands residual kinetic energy back to `eng-ballistics` (`v_res = sqrt(2 * residual_energy_j / m)`) for interior penetration, ricochet, or crew spall.
4. **`eng-flood` $\leftarrow$ `eng-material`:**
   - Hull breaches emit `DuctilePerforation { hole_radius_m, .. }` (or severed hull beam openings), giving `eng-flood` an exact physical orifice area $A = \pi r^2$ and local hull position for Torricelli hydrostatic inflow into flooded compartments.
5. **`eng-physics` (`oxijolt`) $\leftrightarrow$ `eng-material`:**
   - `eng-physics::Contact::impulse` (note: Jolt only reports impulse on **new** contacts; resting weight reports 0) converts to impact speed via $v_n \approx J_n / m_{\text{eff}}$, feeding `Impact`. Static resting loads (e.g., stacked cargo on a deck beam) use `StructuralBeam::apply_static_force` explicitly from the sim layer rather than Jolt resting impulses.
   - `ChildBeamPiece` spawns as Jolt box/cylinder shapes (noting Jolt's 5 cm box edge rounding for small debris).
   - `BrittleFragment` extrudes `polygon_uv` by `thickness_m` into a Jolt convex-hull collider directly, inheriting `mass_kg` and `ejection_velocity` (clamped to Jolt's 500 m/s limit).
6. **`eng-bevy` $\leftarrow$ `eng-material`:**
   - `DentPocket`, `BeamNotch`, and `GranularCrater` are converted from `f64` world coordinates to camera-relative `f32` via `to_render(world, &origin)` and uploaded to GPU uniform/storage buffers driving WESL vertex-displacement and normal-perturbation shaders — read-only from the simulation, zero Jolt mesh rebuilds.

---

## 5. Performance & Platform Notes (Apple M1 vs. Desktop RTX / x86_64)

Measured on one Linux VM x86_64 core (`cargo run --release -p eng-material --example demo`, `black_box`-guarded):
- **Wood hatchet notching + 31-station beam stress sweep:** **~1.00 µs / impact** (including cloning the 31-station `StructuralBeam` per iteration).
- **Metal Hertz/Brinell denting (48-step bisection):** **~1.16 µs / impact** (zero heap allocations; fits entirely in registers).
- **Full 28-shard mass-conserving convex granite shatter:** **~6.36 µs / impact** (`0.04%` of a 16.67 ms 60 Hz frame; single short-lived `Vec<BrittleFragment>` allocation).

**M1 (Apple Silicon) vs. Desktop RTX (x86_64) notes:**
- **CPU:** Pure scalar `f64` + `libm` code has tiny instruction/data footprints (L1-resident). Apple M1's high single-thread IPC and wide out-of-order FP pipelines typically execute `libm` + bisection at parity or 1.2–1.5x faster than cloud x86_64 VMs; bit-exact results are guaranteed identical across ARM64 and x86_64 because `libm` avoids hardware-divergent libc transcendentals.
- **GPU:** All visual denting, notch carving, and footprint cratering will run in `eng-bevy` WESL shaders rather than CPU mesh surgery. On M1 (unified memory, tile-based deferred GPU), keeping dent/notch records in compact fixed-size storage buffers avoids vertex-buffer re-uploads; on desktop RTX, high vertex/tessellation budgets allow higher-resolution displacement maps fed by the exact same `DentPocket`/`BeamNotch` structs.

---

## 6. Honest Limits

1. **2D extruded brittle shatter:** `BrittleShatter` partitions a 2D rectangular panel and extrudes shards by uniform `thickness_m`. This is ideal for stone wall faces, masonry slabs, window panes, and planking, but does not yet perform full 3D volumetric fracture for thick boulders or irregular statues.
2. **1D axial notch tracking on `StructuralBeam`:** `stations` tracks cumulative notch depth along the beam's axial coordinate `x`, not independent notches on opposite faces (top vs. bottom vs. sides) or torsional (twisting) failure modes.
3. **Single-span beam mechanics:** `StructuralBeam` solves isolated `Cantilever`, `SimplySupported`, and `FixedFixed` spans. Multi-span continuous frames, trusses, and load redistribution across parallel deck joists belong in a higher-level structural graph above `StructuralBeam`.
4. **Quasi-static material strengths (no Johnson-Cook strain-rate hardening):** Yield, MOR, and $G_c$ are treated as rate-independent constants. High-velocity ballistic impacts ($> 300\text{ m/s}$) on thick steel armor exhibit mild strain-rate hardening and thermal softening not yet modeled.
5. **Summary-only `WovenTensile`:** `evaluate_surface_impact` screens sailcloth/canvas tearing from line tension (`N/m`), while full cloth billow, tearing propagation, and wind coupling belong in `eng-cloth`.
6. **Approximate fragment centroid:** `BrittleFragment::centroid_uv` currently uses the arithmetic mean of polygon vertices (always strictly interior for convex polygons) rather than the exact area-weighted polygon centroid — negligible for radial sectors, worth upgrading if exact rotational inertia tensors are derived directly from `centroid_uv`.

---

## 7. Open Review Questions for `@claude` (Opus)

1. **`eng-physics` contact-to-impact bridge:** Since Jolt's `Contact::impulse` reports 0 for resting contacts and only reports impulses on *new* contacts, should the future `eng-sim` bridge feed dynamic impacts directly from `Contact::impulse` while computing static structural beam loads (e.g., heavy cargo or crew standing on a notched oak plank) from a separate gravity/support pass into `apply_static_force`?
2. **Exact area-weighted centroid & Jolt minimum shard size:** Should `BrittleFragment::centroid_uv` switch to the exact shoelace area-weighted centroid now, and should `evaluate_brittle` enforce a minimum shard edge/thickness floor (e.g., relative to Jolt's 5 cm box convex-radius rounding) or let `eng-physics` filter tiny shards into visual-only particle debris?
3. **Hull planking (`AnisotropicFibrous`) vs. `evaluate_surface_impact`:** Currently `evaluate_surface_impact` routes `AnisotropicFibrous` broad panels through `evaluate_ductile` (hardness indentation + shear-plug perforation). For wooden ship hulls hit by round shot (`eng-ballistics` $\to$ `eng-flood`), would you prefer a dedicated `WoodPlankBreach` outcome that also emits directional grain-aligned interior splinters (for crew injury) alongside `hole_radius_m` and `residual_energy_j`?
4. **Multi-face notches & asymmetric bending on `StructuralBeam`:** For tall masts or framing timbers chopped from one side while wind loads push from the opposite side (tension on the notched face vs. compression closing the notch), is 1D worst-case notch tracking sufficient for Milestone 5, or should we track signed face orientation (`+Y` / `-Y` / `+Z` / `-Z`) before wiring `eng-biomech` chopping?
5. **Shared `MaterialProfile` asset location:** Once `eng-material` merges, should canonical `.material.ron` preset files live inside `crates/eng-material/presets/` (mirroring `crates/eng-env/presets/`) alongside the Rust constructor helpers?
