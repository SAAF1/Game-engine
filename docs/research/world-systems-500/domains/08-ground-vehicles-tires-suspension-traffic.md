# Domain 08 (`W351–W400`): Ground Vehicles, Tires, Tracks, Suspension, Crumpling & 500-Vehicle Convoy/Traffic

> **Catalog Status:** Final Canonical Domain Catalog (audited by Fresh Critic `C08`, all 31 promoted `SALVAGE` fixes merged)  
> **ID Range:** `W351–W400` (50 promoted blueprints out of 70 audited candidates; 8 reserved, 12 killed)  
> **Architectural Baseline:** Save-safe `M355` explicit-rig architecture (`vendor/oxijolt.patch:83-91`, `crates/eng-physics/src/exact.rs:49-55, 239` `constraint_count == 0`, zero Jolt `Vehicle` UB), `PhysicsApi` (`crates/eng-physics/src/lib.rs:96-132, 203-231`), deterministic `DT = 1/60`, multi-observer `ObserverAnchor` (`M206`), `ADR-010` & `ADR-012`.

---

## 1. Domain Scorecard

| Metric | Count |
|---|---:|
| **Raw Candidates Audited (`D08-01`..`D08-70`)** | **70** |
| **Promoted to Final Catalog (`W351–W400`)** | **50** |
| **Critic Verdicts (Promoted)** | **19 `SURVIVE` + 31 `SALVAGE`** |
| **Excluded (`RESERVE` / `KILL`)** | **8 `RESERVE` + 12 `KILL` (`GRAVEYARD`)** |
| **Confidence Breakdown (Promoted)** | **41 `Proven / Safe` · 7 `Strong Bet` · 2 `Big Swing (Experimental)`** |
| **Evidence Tag Breakdown (Promoted)** | **43 `derived` · 7 `guess` · 0 `measured`** |
| **Competing Technique Groups** | **3 (`CG-D08-A`, `CG-D08-B`, `CG-D08-C`)** |

---

## 2. Competing Technique Groups (*"Likely Duplicative — Benchmark & Pick One"*)

| Group ID | Problem Domain | Competing Entries | Benchmark & Selection Guidance |
|---|---|---|---|
| **`CG-D08-A`** | Tire-Surface Friction & Slip Model | `W357` (Pacejka MF-5.2), `W358` (Fiala/Dugoff Brush + Relaxation), `W359` (TMeasy 5-Parameter), `W360` (Implicit Coulomb Rigid-Rim) | **Likely Duplicative — Benchmark & Pick One** among `W357`/`W358`/`W359` as the single pneumatic tire solver (`W359` minimizes `.vehicle.ron` authoring burden; `W358` avoids transcendentals; `W357` offers classic motorsport curves). Keep `W360` alongside the chosen pneumatic winner for non-pneumatic wooden/iron-shod wagons, gun carriages, and blown-out bare rims. |
| **`CG-D08-B`** | 500-Vehicle Traffic & Convoy LOD | `W390` (3-Tier LOD Orchestrator), `W391` (Zero-Pop Handoff), `W392` (IDM + MOBIL Micro), `W393` (LWR/CTM Macro), `W394` (GPU-Instanced Fleet Renderer) | **Likely Duplicative — Benchmark & Pick One** tier boundary and representation budget: benchmark whether 500 vehicles fit directly in pure `W392` IDM + `W394` instancing (`~0.015 ms` CPU) or require the full 3-tier `W390`/`W391`/`W393` macro CTM cascade for `50 km` regional worlds. |
| **`CG-D08-C`** | Chassis Crumpling & Wheel Detachment | `W383` (Bounded Kelvinlets `M434`), `W384` (Pre-Baked Modal Crumple Zones), `W385` (Elasto-Plastic XPBD Space-Frame), `W386` (Bent-Axle Wobble & Wheel Detachment) | **Likely Duplicative — Benchmark & Pick One** primary chassis mesh deformation path (`W384` for instanced fleet scale vs. `W383` for arbitrary hit locations vs. `W385` for hero-only structural collapse). `W386` is orthogonal hub/wheel failure and pairs with any chosen chassis crumple winner. |

---

## 3. 50-Row Summary Table (`W351–W400`)

| ID | Source | Verdict | Confidence | Evidence | Competing Group | Title |
|---|---|---|---|---|---|---|
| `W351` | `D08-01` | `SALVAGE` | `Proven / Safe` | `guess` | None | Save-Safe Raycast/Force-Driven `M355` Ground-Vehicle Core |
| `W352` | `D08-02` | `SALVAGE` | `Proven / Safe` | `guess` | None | Multi-Ray Contact-Patch Fan vs. Zero-Patch Swept-Cylinder Wheel Cast |
| `W353` | `D08-04` | `SALVAGE` | `Proven / Safe` | `derived` | None | Deterministic `4×240 Hz` Sub-Stepped Tire & Suspension Integrator with 6-DOF Local Proxy |
| `W354` | `D08-06` | `SALVAGE` | `Proven / Safe` | `derived` | None | Carrier-Relative Vehicle Grounding on Pitching Decks & Moving Platforms |
| `W355` | `D08-07` | `SALVAGE` | `Proven / Safe` | `derived` | None | Sleep-Gated Vehicle Physics Island & `0.00 ms` Parked State |
| `W356` | `D08-08` | `SALVAGE` | `Proven / Safe` | `derived` | None | Floating-Origin `f64` Vehicle State & Rebase-Safe Contact Memory |
| `W357` | `D08-09` | `SALVAGE` | `Proven / Safe` | `derived` | `CG-D08-A` | Pacejka Magic Formula (MF-5.2) Combined-Slip Tire Model |
| `W358` | `D08-10` | `SALVAGE` | `Proven / Safe` | `derived` | `CG-D08-A` | Physical Fiala/Dugoff Brush Tire Model with First-Order Relaxation Length |
| `W359` | `D08-11` | `SALVAGE` | `Proven / Safe` | `derived` | `CG-D08-A` | TMeasy 5-Parameter Semi-Empirical Tire Model for Artist-Friendly `.vehicle.ron` |
| `W360` | `D08-12` | `SURVIVE` | `Proven / Safe` | `derived` | `CG-D08-A` | Anisotropic Implicit-Damped Coulomb Friction Tire for Rigid-Rim Wagons & Gun Carriages |
| `W361` | `D08-13` | `SALVAGE` | `Strong Bet` | `derived` | None | Bekker-Wong Pressure-Sinkage & Janosi-Hanamoto Soil-Shear Terramechanics |
| `W362` | `D08-14` | `SALVAGE` | `Strong Bet` | `derived` | None | Reece Bulldozing Drag & Rut-Wall Lateral Confinement Model |
| `W363` | `D08-15` | `SALVAGE` | `Strong Bet` | `derived` | None | Hydroplaning & Aquaplaning Wedge Lift Coupled to `eng-env` Rain & Puddles |
| `W364` | `D08-16` | `SALVAGE` | `Proven / Safe` | `derived` | None | Unified Surface-Material Friction & Rolling-Resistance Table (`.surface.ron`) |
| `W365` | `D08-18` | `SURVIVE` | `Strong Bet` | `derived` | None | ISO-8608 Procedural Micro-Roughness & Cobblestone Impulse Filter |
| `W366` | `D08-19` | `SALVAGE` | `Big Swing (Experimental)` | `derived` | None | Local Persistent Mud/Snow Rut-Depth Ring Buffer Feeding Back to Trailing Axles |
| `W367` | `D08-21` | `SURVIVE` | `Proven / Safe` | `derived` | None | Closed-Form Suspension Kinematics (Double-Wishbone, MacPherson, Solid-Axle, Leaf-Spring) |
| `W368` | `D08-22` | `SALVAGE` | `Proven / Safe` | `derived` | None | Velocity-Asymmetric Bilinear Dampers & Progressive Rubber Bump-Stops |
| `W369` | `D08-23` | `SURVIVE` | `Proven / Safe` | `derived` | None | Cross-Axle Anti-Roll Bar (Sway Bar) Torsional Coupling |
| `W370` | `D08-25` | `SURVIVE` | `Proven / Safe` | `derived` | None | Coupled Engine-Clutch-Gearbox-Flywheel Powertrain ODE |
| `W371` | `D08-26` | `SALVAGE` | `Proven / Safe` | `derived` | None | Open, Torsen, Viscous & Locking Differentials + AWD Torque Vectoring |
| `W372` | `D08-27` | `SURVIVE` | `Proven / Safe` | `derived` | None | Ackermann Steering Geometry, Speed-Sensitive Ratio & Caster Self-Aligning Torque |
| `W373` | `D08-28` | `SALVAGE` | `Proven / Safe` | `derived` | None | Slip-Ratio ABS, Traction Control (TCS) & Friction-Bounded Bicycle-Model Yaw-Rate ESP |
| `W374` | `D08-29` | `SALVAGE` | `Strong Bet` | `derived` | None | Discrete Gain-Scheduled LQR Path-Tracking & Drift-Recovery AI Driver |
| `W375` | `D08-30` | `SURVIVE` | `Proven / Safe` | `derived` | None | Aerodynamic Drag, Axle-Split Downforce & `eng-env` Crosswind Gust Yaw Coupling |
| `W376` | `D08-32` | `SALVAGE` | `Strong Bet` | `derived` | None | 2-DOF Quarter-Car Unsprung Wheel-Hop ODE & Acoustic Thump Triggering |
| `W377` | `D08-33` | `SALVAGE` | `Proven / Safe` | `guess` | None | Continuous-Track Multi-Roadwheel `M355` Bogie & Catenary Belt Tension Model |
| `W378` | `D08-34` | `SURVIVE` | `Proven / Safe` | `derived` | None | Wong Tracked Skid-Steering Turning-Resistance Moment & Neutral-Pivot Dynamics |
| `W379` | `D08-37` | `SALVAGE` | `Proven / Safe` | `derived` | None | Constraint-Free Baumgarte-Stabilized Articulated Hitch, Fifth-Wheel & Pintle-Hook Coupler |
| `W380` | `D08-38` | `SURVIVE` | `Proven / Safe` | `derived` | None | Draft-Pulled & Hand-Pushed Wheeled Wagon / Cart Dynamics with Turntable Front Axle |
| `W381` | `D08-39` | `SALVAGE` | `Proven / Safe` | `derived` | None | Oleo-Pneumatic Aircraft Landing Gear, Shimmy Damper & Arresting-Hook Rig |
| `W382` | `D08-40` | `SURVIVE` | `Proven / Safe` | `derived` | None | Recoil-Mounted Wheeled Gun Carriage, Hydro-Pneumatic Slide & Breeching-Tether Grounding |
| `W383` | `D08-44` | `SALVAGE` | `Proven / Safe` | `guess` | `CG-D08-C` | Bounded Regularized Kelvinlet Plastic Chassis Crumpling Linked to `M434` & `M401` |
| `W384` | `D08-45` | `SALVAGE` | `Proven / Safe` | `guess` | `CG-D08-C` | Low-Rank Pre-Baked Modal Crumple Zones (`16 B` GPU Uniform Deformation) |
| `W385` | `D08-46` | `SALVAGE` | `Big Swing (Experimental)` | `guess` | `CG-D08-C` | Elasto-Plastic XPBD Space-Frame Beam Crumple Sub-Solver for Hero Vehicles |
| `W386` | `D08-47` | `SURVIVE` | `Proven / Safe` | `derived` | `CG-D08-C` | Progressive Bent-Axle Wobble & Shear-Threshold Clean Wheel Detachment |
| `W387` | `D08-49` | `SALVAGE` | `Proven / Safe` | `derived` | None | Campbell Energy-Absorbing Crashworthiness Restitution & Post-Step Crush-Impulse Accounting |
| `W388` | `D08-50` | `SURVIVE` | `Proven / Safe` | `derived` | None | Localized Subsystem Hitboxes (Engine, Radiator, Fuel, Driveshaft) & Functional Degradation |
| `W389` | `D08-51` | `SURVIVE` | `Proven / Safe` | `derived` | None | Collapsed-Corner Undercarriage & Wheel-Hub Skid-Point Ground Drag + Spark Triggers |
| `W390` | `D08-54` | `SURVIVE` | `Proven / Safe` | `derived` | `CG-D08-B` | 3-Tier Deterministic Vehicle LOD (`M355` Near / Kinematic IDM Mid / LWR-CTM Macro Far) |
| `W391` | `D08-55` | `SALVAGE` | `Proven / Safe` | `derived` | `CG-D08-B` | Zero-Pop Velocity, Yaw-Rate & Equilibrium-Sag Tier Promotion/Demotion Handoff |
| `W392` | `D08-56` | `SALVAGE` | `Proven / Safe` | `derived` | `CG-D08-B` | Intelligent Driver Model (IDM) + MOBIL Lane-Changing Microscopic Traffic Kernel |
| `W393` | `D08-57` | `SURVIVE` | `Proven / Safe` | `derived` | `CG-D08-B` | Lighthill-Whitham-Richards (LWR) / Daganzo Cell Transmission Model (CTM) Macro Traffic |
| `W394` | `D08-58` | `SALVAGE` | `Proven / Safe` | `guess` | `CG-D08-B` | Single-Draw GPU-Instanced Mid/Far Vehicle Fleet with Analytic Wheel Spin & Pitch |
| `W395` | `D08-59` | `SURVIVE` | `Proven / Safe` | `derived` | None | Anisotropic Least-Cost Terrain Road, Highway & Trail Graph Synthesizer |
| `W396` | `D08-60` | `SALVAGE` | `Proven / Safe` | `derived` | None | $G^2$-Continuous Clothoid (Euler-Spiral) Lane & Intersection Centerlines |
| `W397` | `D08-61` | `SURVIVE` | `Proven / Safe` | `derived` | None | Deterministic Space-Time Intersection Reservation & Virtual Signal Scheduler |
| `W398` | `D08-62` | `SURVIVE` | `Proven / Safe` | `derived` | None | String-Stable CACC Convoy Formation, Accordion-Damping & Ambush Reaction FSM |
| `W399` | `D08-64` | `SALVAGE` | `Proven / Safe` | `derived` | None | Terrain-Conforming Road-Deck Cut-and-Fill Embankment & Crown Collider Stamping |
| `W400` | `D08-66` | `SURVIVE` | `Strong Bet` | `derived` | None | Incremental D* Lite Dynamic Rerouting Around Craters, Fallen Trees & Wrecks |

---

## 4. Detailed Canonical Blueprints (`W351–W400`)

### W351 — Save-Safe Raycast/Force-Driven `M355` Ground-Vehicle Core
- **Source Candidate:** `D08-01`
- **Critic Verdict:** `SALVAGE`
- **Provenance:** `[PRIOR-EVOLVED]` (advances `M355` explicit-rig architecture against `vendor/oxijolt.patch:83-91` and `crates/eng-physics/src/exact.rs:49-55, 239` Jolt `Vehicle` Wall #7 UB trap)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-vehicle` (new, no Bevy), `eng-physics`, `eng-sim`
- **Competing Group:** None (baseline `M355` foundation)
- **Four-Customer Fit:** Road (cars/trucks/buses), Siege (wagons/catapults/tanks), Flight (wheeled landing gear/runway tugs), Sailing (deck gun carriages/dock carts).
- **Mechanism:** Represent each active vehicle as a single dynamic `BodyId` chassis in `eng-physics` with zero Jolt constraints (`constraint_count == 0` in `exact.rs:239`), completely bypassing Wall #7 (`oxijolt` uninitialized C++ `Wheel::mContact*` bytes during `SaveState`). Extend `PhysicsApi` with a layer-masked `cast_ray_filtered(from, to, mask, ignore)` (zero `oxijolt.patch` required) so wheel queries hit only `World | Hull | Prop` and ignore `Layer::Debris` and `Layer::Projectile`. Each tick, `eng-vehicle` queries ground contact per wheel corner, integrates suspension normal force and tire longitudinal/lateral impulses inside the `W353` (`4×240 Hz`) sub-step (or implicit damping) for stiff-spring and low-speed stability at `DT = 1/60`, and applies the net force/torque at wheel contact points. All wheel spin, slip, and compression state lives in plain `serde` RON structs.
- **Cost & Evidence:** `guess` — 4–8 rays × 24 active vehicles = `96–192` raycasts/tick; estimated `~1.5 µs`/raycast in Jolt BVH (`0.14–0.29 ms`/tick on M1 Pro P-core, unmeasured); `~512 B` RAM/vehicle (`12 KB` for 24 vehicles); `0.00 ms` when no vehicles active. **1-day falsification benchmark:** measure 192 layer-filtered raycasts/tick against a loaded scene BVH on M1 Pro.
- **ADR-010 & Guardrails:** Zero `oxijolt.patch` changes (`ADR-012` compliant); `World::save`/`World::load` (`exact.rs:49-107`) remains bit-exact and UB-free; fixed `DT = 1/60`, deterministic `BodyId` iteration order.

### W352 — Multi-Ray Contact-Patch Fan vs. Zero-Patch Swept-Cylinder Wheel Cast
- **Source Candidate:** `D08-02`
- **Critic Verdict:** `SALVAGE`
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-physics`, `eng-vehicle`
- **Competing Group:** None
- **Four-Customer Fit:** Road (curbs/potholes), Siege (rubble/trench lips), Flight (runway expansion joints/carrier arrestor cables), Sailing (deck planks/hatch coamings).
- **Mechanism:** Single vertical raycasts snag on vertical curb faces and drop into narrow gaps. Expose existing `vendor/oxijolt/src/query/cast.rs` `cast_shape` (cylinder/sphere) on `PhysicsApi` (zero `oxijolt.patch` needed) for hero vehicles, paired with a 5-ray longitudinal/lateral fan fallback on `cast_ray_filtered` (`W351`) for mid-priority active vehicles, blending contact normal by penetration weight to smoothly climb obstacles up to `0.45 R`. Matching `crates/eng-physics/src/world.rs:355-358`, `PhysicsApi::cast_shape` MUST collect all hits and sort deterministically by `(fraction, BodyId, SubShapeId)` before selecting/blending to avoid Jolt save/load closest-hit tie-flipping.
- **Cost & Evidence:** `guess` — 5-ray fan = `5×` single ray (`~7.5 µs`/wheel, `0.03 ms`/car); cylinder `cast_shape` estimated `~8–12 µs`/wheel (`0.04 ms`/car, `0.48 ms` for 12 hero vehicles) on M1 Pro (unmeasured). **1-day falsification benchmark:** time 48 swept-cylinder BVH casts/tick on M1 Pro and verify bit-identical hit lists across save/load.
- **ADR-010 & Guardrails:** Pure read-only query against `PhysicsWorld`; deterministic hit ordering via sorted `(fraction, BodyId, SubShapeId)`; zero-patch compliant.

### W353 — Deterministic `4×240 Hz` Sub-Stepped Tire & Suspension Integrator with 6-DOF Local Proxy
- **Source Candidate:** `D08-04`
- **Critic Verdict:** `SALVAGE`
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-vehicle`, `eng-physics`
- **Competing Group:** None
- **Four-Customer Fit:** All four customers (stiff racing/landing-gear springs, iron-rimmed wagons, heavy armored suspension).
- **Mechanism:** Stiff vehicle springs (`k = 60–150 kN/m`) and low-speed tire slip relaxation diverge or jitter at `60 Hz`, and simple linear velocity extrapolation across sub-steps fails to feed spring/damper/tire reactions back into chassis motion. Instead, inside each `eng-sim` `60 Hz` tick, initialize a lightweight local 6-DOF proxy body `(pos, rot, lin_vel, ang_vel)` from `PhysicsApi::body()` and `PhysicsApi::inverse_inertia()` (`lib.rs:208`). Sub-step the wheel-spin, slip-relaxation, spring-damper, and proxy-body velocity ODEs `4×` (`dt_sub = 1/240 s`) against cached raycast contact planes, then apply the net accumulated `Δv` / `Δω` impulse to the Jolt `BodyId` once per `60 Hz` step.
- **Cost & Evidence:** `derived` — 4 sub-steps × (4 wheels × 80 FLOPs + 6-DOF proxy update ~60 FLOPs) × 24 vehicles = `~36.5k FLOPs` (`~0.018 ms` on M1 Pro P-core); zero extra Jolt raycasts or broadphase work.
- **ADR-010 & Guardrails:** Pure `f64` deterministic loop with fixed `SUBSTEPS = 4`; state is exact at `60 Hz` boundaries for `World::save` and replay fingerprints.

### W354 — Carrier-Relative Vehicle Grounding on Pitching Decks & Moving Platforms
- **Source Candidate:** `D08-06`
- **Critic Verdict:** `SALVAGE`
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-vehicle`, `eng-physics`
- **Competing Group:** None
- **Four-Customer Fit:** Sailing (wheeled gun carriages & cargo carts on rolling decks), Flight (aircraft carrier landings/deck tractors), Road (car ferries, flatbed transporters), Siege (siege towers on rollers).
- **Mechanism:** When a wheel raycast hits a non-static `BodyId` (`carrier_id`), compute the carrier's point velocity $v_c = v_{\text{cm}} + \omega \times r_c$ and evaluate tire slip relative to $v_{\text{wheel}} - v_c$. Before applying equal-and-opposite reaction impulses $(-J, -r_c \times J)$ to the carrier body (so heavy braking or cannon recoil visibly heels a ship or rocks a ferry), guard on `carrier_state.mass.is_some()` (`lib.rs:103`) because static/kinematic ferries and decks return `mass: None`. Clear `carrier_id` cleanly if the carrier body is despawned mid-sim.
- **Cost & Evidence:** `derived` — 1 velocity lookup + 2 cross products per wheel contact (`~24 FLOPs`/wheel = `<0.002 ms` for 24 vehicles); `0.00 ms` on static ground (`carrier_id == Static`).
- **ADR-010 & Guardrails:** Uses deterministic `BodyId` ordering when applying paired reaction impulses; stores `carrier_id: Option<BodyId>` in saveable wheel state.

### W355 — Sleep-Gated Vehicle Physics Island & `0.00 ms` Parked State
- **Source Candidate:** `D08-07`
- **Critic Verdict:** `SALVAGE`
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-vehicle`, `eng-sim`, `eng-physics`
- **Competing Group:** None
- **Four-Customer Fit:** Road (hundreds of parked cars in towns), Siege (parked supply wagons/artillery parks), Flight (parked aircraft on aprons), Sailing (lashed deck carriages).
- **Mechanism:** Maintain a compact bitset of `Awake` vs `Parked` vehicles. When linear speed `< 0.02 m/s`, angular speed `< 0.01 rad/s`, handbrake engaged, and carrier stationary for `30` ticks, transition the vehicle to `Parked`: because `M355` chassis have zero Jolt wheel constraints, simply skipping raycasts on a dynamic body would let Jolt gravity drop it onto its belly collider. Instead, freeze the chassis body as asleep/zero-gravity (or `BodyKind::Kinematic` at `ParkedPose`) while keeping its hull collider active to receive incoming `PhysicsApi::contacts()` / `M401` `Blow` wake triggers, skipping all wheel raycasts, suspension ODEs, and drivetrain ticks (`0.00 ms`). Restore `Dynamic` deterministically on contact impulse above threshold, `Blow`, carrier motion, or driver command.
- **Cost & Evidence:** `derived` — bitset scan for 500 parked vehicles = `8 × u64` words (`<0.001 ms`); saves `100%` of raycast/ODE cost (`~0.015 ms` saved per parked vehicle).
- **ADR-010 & Guardrails:** Sleep timer, `ParkedPose`, and bitset live in `eng-vehicle` RON save state; wake order sorted by `VehicleId` so multi-vehicle pileups are bit-deterministic.

### W356 — Floating-Origin `f64` Vehicle State & Rebase-Safe Contact Memory
- **Source Candidate:** `D08-08`
- **Critic Verdict:** `SALVAGE`
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-vehicle`, `eng-physics`, `eng-bevy`
- **Competing Group:** None
- **Four-Customer Fit:** Flight (50 km runway/terrain spans), Road (cross-country highways), Siege (multi-km battlefields), Sailing (archipelago voyages).
- **Mechanism:** Store all persistent vehicle world points (previous contact points for slip velocity, hitch anchors, rut-memory cursors, spline origins) in `DVec3` (`f64`) relative to world origin. Expose a translation-only rebase hook on `PhysicsApi` (wrapping `PhysicsWorld::rebase` at `rebase.rs:142`, avoiding `BodyError::RestrictedDofs`) so `eng-vehicle` shifts cached local-frame contact points atomically by `ORIGIN_STEP = 1000.0 m` without creating phantom `1000 m` velocity spikes on rebase ticks. Because `rebase.rs:225-227` invalidates prior `save_state` snapshots, enforce at least one `step()` after rebase before calling `World::save`.
- **Cost & Evidence:** `derived` — rebase hook shifts `~8 DVec3` per active vehicle = `192 DVec3` adds for 24 vehicles (`<0.001 ms` on rare rebase ticks); `0.00 ms` on normal ticks.
- **ADR-010 & Guardrails:** Verified compatible with `eng-bevy/src/scene.rs:103` `ORIGIN_STEP = 1000.0 m` and `xtask shot --shift`; preserves `f64` precision up to `MAX_POSITION = 1e7 m`.

### W357 — Pacejka Magic Formula (MF-5.2) Combined-Slip Tire Model
- **Source Candidate:** `D08-09`
- **Critic Verdict:** `SALVAGE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Automotive Vehicle Dynamics — Pacejka 2012 *Tire and Vehicle Dynamics*)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-vehicle`
- **Competing Group:** `CG-D08-A` (Tire-Surface Friction & Slip Model)
- **Four-Customer Fit:** Road (sports/passenger/truck tires on asphalt/gravel/ice), Flight (high-speed touchdown tires), Siege (armored wheeled carriers), Sailing (dock tractors).
- **Mechanism:** Compute pure longitudinal force $F_{x0}(\kappa, F_z)$ and lateral force $F_{y0}(\alpha, \gamma, F_z)$ via $D\sin(C\arctan(B x - E(B x - \arctan(B x))))$ with load-sensitive peak friction $\mu(F_z) = \mu_0 (F_z/F_{z0})^{-c}$, then combine via friction-ellipse weighting $G_{x\alpha}, G_{y\kappa}$ and pneumatic trail aligning torque $M_z$. Surface multipliers (`W364`) scale $B$ (stiffness) and $D$ (peak grip). Because clamping `v_ref = max(|v_x|, 0.5)` alone causes low-speed lateral CFL jitter and downhill creep under locked brakes, smoothly blend Pacejka output below `|v| < 0.5 m/s` into a velocity-clamped implicit Coulomb friction impulse $|J| \le \mu F_z \Delta t$ solved against corner effective mass $m_{\text{eff}}$.
- **Cost & Evidence:** `derived` — 2× `atan` + `sin` + ellipse weighting + low-speed blend ≈ `70 FLOPs`/wheel × 4 sub-steps × 4 wheels × 24 cars = `27k FLOPs` (`~0.013 ms` on M1 Pro using `libm`).
- **ADR-010 & Guardrails:** Uses `libm` deterministic transcendentals (`Cargo.toml` pins `libm 0.2.16`); unconditionally jitter-free and creep-free at `v = 0`.

### W358 — Physical Fiala/Dugoff Brush Tire Model with First-Order Relaxation Length
- **Source Candidate:** `D08-10`
- **Critic Verdict:** `SALVAGE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Automotive Dynamics — Dugoff 1970 / Pacejka Brush Model)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-vehicle`
- **Competing Group:** `CG-D08-A` (Tire-Surface Friction & Slip Model)
- **Four-Customer Fit:** Road (all pneumatic vehicles), Flight (crosswind landing gear crabbing), Siege (wheeled transports), Sailing (wheeled deck equipment).
- **Mechanism:** Model the contact patch as elastic bristles of stiffness $(C_\kappa, C_\alpha)$ with adhesion zone transitioning to sliding Coulomb friction at critical slip $\theta = \frac{1}{3\mu F_z}\sqrt{(C_\kappa \kappa)^2 + (C_\alpha \tan\alpha)^2}$. Integrate the first-order transient slip deflection ODE $\sigma \dot{\alpha}_t + |v_x|\alpha_t = |v_x|\alpha$ using exact exponential integration $\alpha_t^{n+1} = \alpha + (\alpha_t^n - \alpha)e^{-|v_x|\Delta t/\sigma}$ or unconditionally stable implicit Euler $\alpha_t^{n+1} = \frac{\alpha_t^n + (|v_x|\Delta t/\sigma)\alpha}{1 + |v_x|\Delta t/\sigma}$ (avoiding explicit Euler instability at high speed where $|v_x|\Delta t/\sigma \to 2$), ensuring smooth steering from `0` to `80+ m/s`.
- **Cost & Evidence:** `derived` — zero trig (`sqrt` + rational polynomials + implicit Euler relaxation) ≈ `40 FLOPs`/wheel × 4 sub-steps × 4 wheels × 24 cars = `15.4k FLOPs` (`~0.007 ms` on M1 Pro); `~1.7×` faster than Pacejka.
- **ADR-010 & Guardrails:** Stores 2 `f64` transient slip states per wheel in RON; deterministic `f64` arithmetic; requires only 4 physical parameters per tire.

### W359 — TMeasy 5-Parameter Semi-Empirical Tire Model for Artist-Friendly `.vehicle.ron`
- **Source Candidate:** `D08-11`
- **Critic Verdict:** `SALVAGE`
- **Provenance:** `[NEW-LITERATURE]` (Rill 2019 *Road Vehicle Dynamics: Fundamentals and Modeling with MATLAB*, 2nd ed. 2020)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-vehicle`, `eng-assets`
- **Competing Group:** `CG-D08-A` (Tire-Surface Friction & Slip Model)
- **Four-Customer Fit:** Road (diverse vehicle archetypes), Flight (aircraft tires), Siege (heavy wheeled rigs), Sailing (deck carts).
- **Mechanism:** Parameterize each tire purely by 5 human-readable curve landmarks per load tier—initial slope $dF_0$, peak force/slip $(F_M, s_M)$, and full-slide force/slip $(F_S, s_S)$—evaluated via rational/cubic Hermite segments over normalized combined slip $s = \sqrt{(s_x/\hat{s}_x)^2 + (s_y/\hat{s}_y)^2}$. Eliminates Pacejka's opaque 15+ magic coefficients while retaining realistic peak-then-drop drift feel. Below `|v| < 0.5 m/s`, blend smoothly into the same velocity-clamped implicit Coulomb hold (`|J| <= mu * F_z * dt`) as `W357` so resting and creeping vehicles never jitter or slide downhill under locked brakes.
- **Cost & Evidence:** `derived` — piecewise rational/cubic eval + low-speed blend ≈ `46 FLOPs`/wheel × 4 sub-steps × 4 wheels × 24 cars = `17.7k FLOPs` (`~0.008 ms` on M1 Pro); `.vehicle.ron` schema shrinks by `~60%`.
- **ADR-010 & Guardrails:** Pure rational `f64` math (no trig); 100% text-driven RON tuning (`AGENTS.md` Rule 4); deterministic across ticks.

### W360 — Anisotropic Implicit-Damped Coulomb Friction Tire for Rigid-Rim Wagons & Gun Carriages
- **Source Candidate:** `D08-12`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Classical Mechanics / Contact Friction)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-vehicle`
- **Competing Group:** `CG-D08-A` (Tire-Surface Friction & Slip Model)
- **Four-Customer Fit:** Siege (wooden-wheeled wagons, siege engines, gun carriages), Sailing (wooden-truck deck cannons), Flight (tail-skids), Road (antique/damaged rim-only driving).
- **Mechanism:** Non-pneumatic iron-shod wooden wheels and bare rims lack pneumatic slip angles; instead, apply low rolling-resistance drag $F_r = C_{rr} F_z$ along wheel heading and high-stiffness lateral Coulomb clamping $|F_y| \le \mu_{\text{lat}} F_z$ solved implicitly against wheel hub mass $m_{\text{eff}}$ so heavy wagons never jitter or creep sideways on sloped hills or pitching decks.
- **Cost & Evidence:** `derived` — `18 FLOPs`/wheel × 4 wheels × 40 wagons = `2.9k FLOPs` (`~0.002 ms` on M1 Pro).
- **ADR-010 & Guardrails:** Zero transcendentals; exact impulse clamping guarantees unconditional stability at `DT = 1/60` even with `0.0 m/s` rest velocity.

### W361 — Bekker-Wong Pressure-Sinkage & Janosi-Hanamoto Soil-Shear Terramechanics
- **Source Candidate:** `D08-13`
- **Critic Verdict:** `SALVAGE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Terramechanics — Wong 2010 *Terramechanics and Off-Road Vehicle Engineering*; Bekker 1969)
- **Confidence:** `Strong Bet`
- **Target Crates:** `eng-vehicle`, `eng-env`
- **Competing Group:** None
- **Four-Customer Fit:** Siege (muddy fields, sandy beaches, snow marches), Road (off-road mud/gravel/sand/snow), Flight (unimproved dirt/snow airstrips), Sailing (beached boat trailers).
- **Mechanism:** On deformable soils (`mud`, `sand`, `snow`), compute contact pressure using $p = \max(p_{\text{inflate}} + p_{\text{carcass}}, F_z / A_{\text{patch}})$ for pneumatic tires (or flat-plate load for tracks), Bekker-Wong sinkage $z = \min\!\left(\left(\frac{p}{k_c/b + k_\phi}\right)^{1/n},\; 0.45 R\right)$ (clamped against the $k_\phi \to 0$ saturated-mud singularity), compaction rolling resistance computed from the **clamped** sinkage $R_c = \min\!\left(b\frac{k_c/b + k_\phi}{n+1} z_{\text{clamped}}^{n+1},\; 0.55 F_z\right)$ (bounding compaction drag below `0.55×` wheel weight even in saturated `k_φ = 1e4` mud), and Janosi-Hanamoto shear traction $\tau(j) = (c + p\tan\phi)(1 - e^{-j/K})$. Because `eng-env` currently lacks stateful per-surface wetness, drive soil cohesion $c$ and stiffness $k_\phi$ softening from `Weather::rain_mm_h` / `drying_mm_h` or D01/D09 wetness masks.
- **Cost & Evidence:** `derived` — 2 `pow` + 1 `exp` (`libm`) ≈ `90 FLOPs`/wheel × 4 wheels × 16 off-road vehicles = `5.8k FLOPs` (`~0.004 ms` on M1 Pro); `0.00 ms` on rigid surfaces (asphalt/wood/cobble).
- **ADR-010 & Guardrails:** Deterministic `libm::pow`/`exp`; soil parameters $(k_c, k_\phi, n, c, \phi, K)$ live in `.surface.ron`; zero terrain mesh mutation required.

### W362 — Reece Bulldozing Drag & Rut-Wall Lateral Confinement Model
- **Source Candidate:** `D08-14`
- **Critic Verdict:** `SALVAGE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Soil Mechanics — Reece 1965 / Terzaghi Passive Earth Pressure)
- **Confidence:** `Strong Bet`
- **Target Crates:** `eng-vehicle`
- **Competing Group:** None
- **Four-Customer Fit:** Siege (heavy artillery/wagons bogging in mud), Road (deep snow/sand bogging & rut tramlining), Flight (soft-field landing rollouts), Sailing (beach haul-outs).
- **Mechanism:** When Bekker-Wong sinkage $z > 0.03\text{ m}$ (`W361`), add frontal bulldozing resistance $R_b = b \left(c z K_c + \frac{1}{2}\gamma_s z^2 K_\gamma\right)$ opposing wheel motion—strictly clamping its impulse $|R_b|\Delta t \le m_{\text{eff}}|v|$ so deep mud never reverses wheel velocity in a single sub-step—and a lateral rut-wall restoring force proportional to sinkage depth $z$ and heading misalignment, forcing vehicles to climb out of deep mud/snow ruts instead of sliding freely sideways.
- **Cost & Evidence:** `derived` — `24 FLOPs`/wheel active only when $z > 0.03\text{ m}$ (`<0.001 ms` for 16 vehicles); `0.00 ms` on hard surfaces.
- **ADR-010 & Guardrails:** Pure algebraic function of `W361` sinkage $z$ and `.surface.ron` soil density $\gamma_s$; passive impulse clamp guarantees zero energy injection; deterministic and stateless.

### W363 — Hydroplaning & Aquaplaning Wedge Lift Coupled to `eng-env` Rain & Puddles
- **Source Candidate:** `D08-15`
- **Critic Verdict:** `SALVAGE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (NASA Tire Hydroplaning — Horne & Dreher 1963)
- **Confidence:** `Strong Bet`
- **Target Crates:** `eng-vehicle`, `eng-env`
- **Competing Group:** None
- **Four-Customer Fit:** Road (rainstorms, flooded roads, puddles), Flight (wet runway landing hydroplaning), Siege/Sailing (flooded causeways, wet wooden decks).
- **Mechanism:** Compute local water-film thickness $h_w$ from `eng-env` `rain_mm_h`, road drainage slope, and puddle porosity mask (`E183`). Above the SI critical hydroplaning speed $v_p = 1.76\sqrt{p_{\text{tire}}\text{ [kPa]}}$ in `m/s` (e.g., `220 kPa` → `26.1 m/s` = `94 km/h`, modulated by tread depth; converting Horne & Dreher's `6.34` `km/h` constant to SI `m/s`), hydrodynamic wedge lift $F_{\text{hydro}} = \min(c_h \rho_w v^2 h_w,\; 0.95 F_z)$ offloads the tire contact patch without launching wheels airborne, collapsing lateral/braking grip and adding splash drag while triggering D09 spray plumes.
- **Cost & Evidence:** `derived` — `18 FLOPs`/wheel when `h_w > 0.5 mm` (`<0.001 ms` for 24 vehicles); `0.00 ms` in dry weather.
- **ADR-010 & Guardrails:** Reads deterministic `eng-env` `weather(pos)` + puddle mask; strict SI units matching `eng-physics/src/lib.rs:2`; zero RNG; save-safe.

### W364 — Unified Surface-Material Friction & Rolling-Resistance Table (`.surface.ron`)
- **Source Candidate:** `D08-16`
- **Critic Verdict:** `SALVAGE`
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-vehicle`, `eng-assets`, `eng-physics`
- **Competing Group:** None
- **Four-Customer Fit:** All four customers (asphalt, mud, gravel, sand, snow, ice, cobblestones, wooden decks).
- **Mechanism:** Extend `eng-physics::RayHit` (`lib.rs:126-131`, currently `{ body, point, normal, distance }`) with `surface: SurfaceId(u8)` (default `0`) backed by per-body and per-heightfield-splat surface metadata in `eng-physics`. Map each `SurfaceId` to a validated `.surface.ron` entry containing dry/wet grip multipliers $(\mu_{\text{dry}}, \mu_{\text{wet}})$, rolling resistance $C_{rr}$, Bekker-Wong soil params, ISO-8608 roughness class, and acoustic/VFX material IDs. Wetness interpolates smoothly between dry and wet rows using `eng-env` rain/drying state.
- **Cost & Evidence:** `derived` — `256 × 64 B = 16 KB` L1-resident LUT; `O(1)` array index per wheel raycast (`<0.001 ms`).
- **ADR-010 & Guardrails:** Pure text RON table (`AGENTS.md` Rule 4); zero game-specific material names in `crates/`; checksummed on load.

### W365 — ISO-8608 Procedural Micro-Roughness & Cobblestone Impulse Filter
- **Source Candidate:** `D08-18`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (ISO 8608:2016 Mechanical Vibration — Road Surface Profiles)
- **Confidence:** `Strong Bet`
- **Target Crates:** `eng-vehicle`
- **Competing Group:** None
- **Four-Customer Fit:** Road (cobblestones, gravel washboard, cracked asphalt), Siege (stone roads, plank bridges), Flight (rough grass/dirt strips), Sailing (wooden deck planking seams).
- **Mechanism:** Instead of tessellating collision meshes to `2 cm` to feel cobblestones or washboard gravel, evaluate a deterministic 1D spatial sum-of-cosines height perturbation $\delta z(s)$ parameterized by the surface's ISO-8608 PSD class $(G_d(n_0), w)$ and wheel travel distance $s$, injecting $\delta z$ and $\delta\dot{z}$ directly into the suspension damper and unsprung hub (`W376`).
- **Cost & Evidence:** `derived` — 4-octave spatial cosine sum via `libm::cos` ≈ `28 FLOPs`/wheel (`0.003 ms` for 24 vehicles); saves `>95%` static collider triangle count on cobble streets.
- **ADR-010 & Guardrails:** Driven strictly by deterministic world-space position + `SurfaceId` seed; zero mesh dependency; repeatable across replays.

### W366 — Local Persistent Mud/Snow Rut-Depth Ring Buffer Feeding Back to Trailing Axles
- **Source Candidate:** `D08-19`
- **Critic Verdict:** `SALVAGE`
- **Provenance:** `[NEW-LITERATURE]` (Hetherington & Littleton / Azimi et al. 2019–2023 Real-Time Deformable Terrain Ruts)
- **Confidence:** `Big Swing (Experimental)`
- **Target Crates:** `eng-vehicle`, `eng-bevy` (D09 trail consumer)
- **Competing Group:** None
- **Four-Customer Fit:** Siege (muddy army columns), Road (snow/sand/mud off-roading), Flight (soft-field ski/wheel tracks), Sailing (wet beach landings).
- **Mechanism:** Maintain a sparse `64×64` tiled `u8` rut-depth ring buffer (`0.25 m` texels, `16×16 m` tiles, capped at 64 active tiles) keyed to the multi-observer `ObserverAnchor` set (`M206`, no single-camera assumption) and stamped by Bekker-Wong sinkage (`W361`). Evict tiles strictly deterministically by sorting on `(last_touched_tick, tile_x, tile_z)`. Trailing rear axles and following convoy vehicles sample the rut buffer to reduce compaction resistance (pre-compacted soil) while increasing lateral rut confinement, and upload dirty tiles to D09 for parallax/normal-map wheel ruts—never mutating Jolt's static `HeightGround`.
- **Cost & Evidence:** `derived` — 64 active tiles × `64² × 1 B` = `256 KB` RAM; 1 bilinear lookup + stamp per wheel = `~0.005 ms` CPU; `0.00 ms` on rigid surfaces.
- **ADR-010 & Guardrails:** Multi-observer `ObserverAnchor` residency + deterministic `(last_touched_tick, tile_x, tile_z)` LRU eviction (`ADR-010`); `BTreeMap` storage for compact RLE RON saves; zero `HeightGround` mutation (`W2`/`exact.rs` safe).

### W367 — Closed-Form Suspension Kinematics (Double-Wishbone, MacPherson, Solid-Axle, Leaf-Spring)
- **Source Candidate:** `D08-21`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Automotive Suspension Design — Milliken & Milliken *Race Car Vehicle Dynamics*)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-vehicle`, `eng-bevy` (visual control-arm poses)
- **Competing Group:** None
- **Four-Customer Fit:** Road (cars/trucks/SUVs), Siege (leaf-spring wagons/armored cars), Flight (trailing-link & oleo struts), Sailing (sprung dock carts).
- **Mechanism:** Replace expensive multi-body control-arm constraints with analytical cubic polynomials per suspension archetype mapping jounce $z$ to camber $\gamma(z)$, track-width scrub $\Delta y(z)$, bump-steer $\delta(z)$, and anti-dive/anti-squat pitch-force angle $\theta_{\text{anti}}$. `eng-bevy` reads exact $(z, \gamma, \delta)$ to pose visual wishbones, leaf bows, and live axles with zero physics-solver overhead.
- **Cost & Evidence:** `derived` — 4 cubic Horner evals = `20 FLOPs`/wheel (`0.002 ms` for 24 vehicles); saves `16–24` Jolt constraints per vehicle (preserving `exact.rs:239`).
- **ADR-010 & Guardrails:** Archetype coefficients stored in `.vehicle.ron`; pure deterministic functions of suspension compression $z$.

### W368 — Velocity-Asymmetric Bilinear Dampers & Progressive Rubber Bump-Stops
- **Source Candidate:** `D08-22`
- **Critic Verdict:** `SALVAGE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Suspension Engineering — Dixon *The Shock Absorber Handbook*)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-vehicle`
- **Competing Group:** None
- **Four-Customer Fit:** Road (all street/rally/truck dampers), Flight (hard touchdown absorption), Siege (heavy off-road carriages), Sailing (deck shock mounts).
- **Mechanism:** Model each shock absorber with 4 distinct slopes: low-speed bump $c_{b,\text{lo}}$, high-speed blow-off bump $c_{b,\text{hi}}$ (preventing harsh spikes over sharp rocks), low-speed rebound $c_{r,\text{lo}}$, and high-speed rebound $c_{r,\text{hi}}$, plus progressive cubic bump-stop/rebound-strap forces near travel limits `[z_min, z_max]`. Integrate high-speed dampers using an implicit damping factor inside `W353` (`4×240 Hz`) and clamp bump-stop impulse against corner effective mass so hard `10 m/s` landings cannot overshoot travel limits or inject energy.
- **Cost & Evidence:** `derived` — branchless `min`/`max` bilinear clamp + implicit damper factor + clamped cubic stop ≈ `18 FLOPs`/wheel (`<0.001 ms` for 24 vehicles).
- **ADR-010 & Guardrails:** All damper knee velocities and bump-stop rates in `.vehicle.ron`; unconditionally stable under `W353` 240 Hz sub-stepping.

### W369 — Cross-Axle Anti-Roll Bar (Sway Bar) Torsional Coupling
- **Source Candidate:** `D08-23`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Vehicle Dynamics — Gillespie *Fundamentals of Vehicle Dynamics*)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-vehicle`
- **Competing Group:** None
- **Four-Customer Fit:** Road (cars/trucks/buses cornering balance), Siege (high-CoG armored cars/wagons), Flight (wide-track landing gear roll stiffness).
- **Mechanism:** Pair left/right wheels on each axle with a torsional stiffness $k_{\text{arb}}$ adding $+k_{\text{arb}}(z_R - z_L)$ to the left wheel and $-k_{\text{arb}}(z_R - z_L)$ to the right wheel. Allows soft vertical springs for rough-terrain compliance while tuning front/rear roll-moment distribution to control understeer vs. oversteer balance.
- **Cost & Evidence:** `derived` — `4 FLOPs`/axle × 2 axles × 24 vehicles = `192 FLOPs` (`<0.0001 ms`).
- **ADR-010 & Guardrails:** Pure algebraic coupling inside `W353` sub-step; single `f64` parameter per axle in `.vehicle.ron`.

### W370 — Coupled Engine-Clutch-Gearbox-Flywheel Powertrain ODE
- **Source Candidate:** `D08-25`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Automotive Powertrain Modeling)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-vehicle`, `eng-audio` (RPM/load telemetry)
- **Competing Group:** None
- **Four-Customer Fit:** Road (cars/trucks/motorcycles), Siege (motorized tanks/tractors), Flight (propeller/taxiing ground-roll coupling).
- **Mechanism:** Integrate engine angular speed $\omega_e$ with a RON-defined torque curve $\tau_e(\omega_e, \text{throttle})$, friction/pumping braking torque, viscous/Coulomb clutch torque $\tau_c(\omega_e - \omega_{\text{in}})$, discrete gear ratios with shift-cut delay, and reflected wheel inertia $I_{\text{eq}} = I_e + I_w / (r_g r_f)^2$. Exports continuous `(rpm, load, boost, gear)` to D04 procedural engine audio.
- **Cost & Evidence:** `derived` — `35 FLOPs`/sub-step × 4 sub-steps × 24 vehicles = `3.4k FLOPs` (`~0.002 ms`); `48 B` powertrain state per vehicle.
- **ADR-010 & Guardrails:** Implicit clutch coupling prevents high-gear oscillation; exact `(omega_e, gear, shift_timer, clutch)` saved in RON.

### W371 — Open, Torsen, Viscous & Locking Differentials + AWD Torque Vectoring
- **Source Candidate:** `D08-26`
- **Critic Verdict:** `SALVAGE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Driveline Engineering)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-vehicle`
- **Competing Group:** None
- **Four-Customer Fit:** Road (RWD/FWD/AWD/4x4 trucks), Siege (6x6/8x8 off-road carriers, tracked cross-drive), Flight (powered nose-gear tugs).
- **Mechanism:** Split input driveshaft torque $\tau_{\text{in}}$ across left/right (and front/rear center) outputs via closed-form differential modes: Open ($50/50$), Torsen (torque bias ratio $TBR$ limited by slower wheel's traction), Viscous ($\Delta\tau = k_v(\omega_L - \omega_R)$), and Spool/Locked. For `Spool/Locked` mode, use exact 1-step inertia-weighted impulse speed equality ($\Delta\omega_L$ and $\Delta\omega_R$ weighted by $I_L, I_R$ to enforce $\omega_L' = \omega_R'$) rather than a stiff penalty spring that oscillates at `240 Hz`. Prevents one-wheel-spin helplessness when one side hits ice or mud.
- **Cost & Evidence:** `derived` — `16 FLOPs`/diff × 3 diffs × 4 sub-steps × 24 vehicles = `4.6k FLOPs` (`~0.002 ms`).
- **ADR-010 & Guardrails:** Pure `f64` algebraic torque split / exact impulse lock; selectable per-axle in `.vehicle.ron`; deterministic.

### W372 — Ackermann Steering Geometry, Speed-Sensitive Ratio & Caster Self-Aligning Torque
- **Source Candidate:** `D08-27`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Vehicle Steering Kinematics)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-vehicle`, `eng-input`
- **Competing Group:** None
- **Four-Customer Fit:** Road (cars/trucks/buses), Flight (steerable nose-gear with castoring free-swivel mode), Siege (turntable wagon front axles).
- **Mechanism:** Map steering input $\delta_{\text{cmd}}$ to inner/outer wheel angles via exact Ackermann cotangent relation $\cot\delta_{\text{out}} - \cot\delta_{\text{in}} = W/L$ (tunable anti-Ackermann factor for racing), scale max steer angle by speed curve so keyboard/gamepad steering stays controllable at `180 km/h`, and compute steering-rack self-aligning torque from caster + pneumatic trail for natural drift counter-steer assist and haptics (D10).
- **Cost & Evidence:** `derived` — `24 FLOPs`/vehicle/tick (`<0.001 ms` for 24 vehicles).
- **ADR-010 & Guardrails:** Uses `libm::atan`/`tan`; deterministic response to `eng-input` quantized commands.

### W373 — Slip-Ratio ABS, Traction Control (TCS) & Friction-Bounded Bicycle-Model Yaw-Rate ESP
- **Source Candidate:** `D08-28`
- **Critic Verdict:** `SALVAGE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Automotive Active Safety — Bosch ESP / Rajamani *Vehicle Dynamics and Control*)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-vehicle`
- **Competing Group:** None
- **Four-Customer Fit:** Road (modern passenger/commercial vehicles), Flight (anti-skid aircraft wheel brakes on wet/icy runways).
- **Mechanism:** Per-wheel ABS modulates brake pressure when longitudinal slip $\kappa < \kappa_{\text{abs}}$ (`-0.12`); TCS trims throttle when driven-wheel slip exceeds $\kappa_{\text{tcs}}$; ESP computes desired yaw rate from the kinematic bicycle model bounded by the available tire friction limit, $|\dot{\psi}_{\text{ref}}| = \min\!\left(\left|\frac{v_x \delta}{L(1 + K_u v_x^2)}\right|,\; \frac{\mu g}{\max(|v_x|, 1.0)}\right)$, and applies corrective single-corner brake pulses when $|\dot{\psi} - \dot{\psi}_{\text{ref}}|$ exceeds deadband—preventing ESP from aggressively locking inside wheels chasing dry-asphalt yaw rates on ice.
- **Cost & Evidence:** `derived` — `32 FLOPs`/vehicle/tick (`<0.001 ms` for 24 vehicles); toggleable per vehicle in `.vehicle.ron` (`0.00 ms` on classic/unassisted vehicles).
- **ADR-010 & Guardrails:** Stateless/1-tick-filtered deterministic feedback; zero RNG; works identically for player and AI drivers.

### W374 — Discrete Gain-Scheduled LQR Path-Tracking & Drift-Recovery AI Driver
- **Source Candidate:** `D08-29`
- **Critic Verdict:** `SALVAGE`
- **Provenance:** `[NEW-LITERATURE]` (Spielberg et al. 2019–2021 *Science Robotics* / IEEE T-CST; Kong et al. 2015–2019 Path-Tracking Control)
- **Confidence:** `Strong Bet`
- **Target Crates:** `eng-vehicle`, `eng-traffic`
- **Competing Group:** None
- **Four-Customer Fit:** Road (high-speed AI drivers, chases, convoys), Siege (supply wagon drivers on narrow mountain roads), Flight (autonomous runway taxiing).
- **Mechanism:** Replace brittle Pure-Pursuit steering for active `M355` AI vehicles with a closed-form 4-state lateral-error/heading-error LQR controller (gain-scheduled by speed $v_x$ and surface grip $\mu$) plus 3-step curvature lookahead speed planning—explicitly avoiding iterative online QP/MPC solvers. Enables AI vehicles to hold lanes smoothly on wet asphalt, recover from tail-out slides on gravel, and brake accurately for hairpin turns.
- **Cost & Evidence:** `derived` — 4-state dot product + 3 curvature lookaheads ≈ `45 FLOPs`/AI vehicle × 24 active physics AI = `1.1k FLOPs` (`<0.001 ms`).
- **ADR-010 & Guardrails:** Pure deterministic `f64` gain-scheduled LQR control law; zero iterative QP solver; cleanly saveable.

### W375 — Aerodynamic Drag, Axle-Split Downforce & `eng-env` Crosswind Gust Yaw Coupling
- **Source Candidate:** `D08-30`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-vehicle`, `eng-env`, `eng-aero` (`M251`)
- **Competing Group:** None
- **Four-Customer Fit:** Road (high-speed cars, tall box trucks buffeted on bridges), Flight (ground-roll aero transition before liftoff), Siege (tall covered wagons/siege towers in storms), Sailing (deck-parked gear in gales).
- **Mechanism:** Sample relative air velocity $v_{\text{rel}} = v_{\text{chassis}} - \text{eng\_env::wind}(p, y_0, L)$ once per active vehicle, applying quadratic drag $\frac{1}{2}\rho C_d A |v_{\text{rel}}| v_{\text{rel}}$, front/rear axle downforce loads (modifying tire $F_z$), and side-force at the vehicle's center-of-pressure offset so tall trucks and covered wagons visibly lean and weathervane in gusts.
- **Cost & Evidence:** `derived` — 1 `eng-env::wind()` call + `28 FLOPs` per active vehicle = `~0.015 ms` for 24 vehicles.
- **ADR-010 & Guardrails:** Uses stateless deterministic `eng-env` `wind()` (`lib.rs:32-65`); zero Bevy dependency.

### W376 — 2-DOF Quarter-Car Unsprung Wheel-Hop ODE & Acoustic Thump Triggering
- **Source Candidate:** `D08-32`
- **Critic Verdict:** `SALVAGE`
- **Provenance:** `[NEW-LITERATURE]` (Jazar 2017 *Vehicle Dynamics* / Quarter-Car Unsprung Resonance)
- **Confidence:** `Strong Bet`
- **Target Crates:** `eng-vehicle`, `eng-audio`
- **Competing Group:** None
- **Four-Customer Fit:** Road (washboard gravel hop, pothole slam), Flight (rough-strip landing gear chatter), Siege (heavy spoked wheels bouncing over cobbles).
- **Mechanism:** Give each wheel corner an explicit unsprung hub mass $m_u$ coupled between tire vertical stiffness $k_t$ (ground contact) and main suspension $(k_s, c_s)$ (chassis) inside the `240 Hz` (`1508 rad/s` vs. `~80 rad/s` wheel-hop natural frequency) sub-step (`W353`). Because high $c_s / m_u$ or bump-stops destabilize explicit Euler, integrate using symplectic (semi-implicit) Euler with an implicit damper factor $1 / (1 + c_s \Delta t / m_u)$. Captures authentic `10–15 Hz` wheel-hop traction loss on washboard roads and emits exact hub-impact energy impulses to `eng-audio` for realistic suspension thuds.
- **Cost & Evidence:** `derived` — `14 FLOPs`/wheel × 4 sub-steps × 4 wheels × 24 cars = `5.4k FLOPs` (`~0.002 ms`); `16 B`/wheel (`z_u, v_u`).
- **ADR-010 & Guardrails:** Symplectic Euler + implicit damper factor guarantees stability at `240 Hz` (`1508 rad/s`); `(z_u, v_u)` saved in RON.

### W377 — Continuous-Track Multi-Roadwheel `M355` Bogie & Catenary Belt Tension Model
- **Source Candidate:** `D08-33`
- **Critic Verdict:** `SALVAGE`
- **Provenance:** `[PRIOR-EVOLVED]` (extends `M355` save-safe rig to tracked vehicles without Jolt `TrackedVehicleController` Wall #7 UB)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-vehicle`, `eng-bevy` (visual track UV/link scroll)
- **Competing Group:** None
- **Four-Customer Fit:** Siege (tanks, tracked siege carriers), Road (bulldozers, excavators, snowcats), Flight (tracked Arctic aircraft tugs).
- **Mechanism:** Mount `5–7` independent torsion-bar roadwheel layer-filtered raycasts (`W351`) per side onto a single `M355` chassis `BodyId`, all coupled to a shared left/right track belt angular velocity $\omega_L, \omega_R$ driven by rear sprockets. Distribute ground contact normal load across grounded roadwheels to compute belt tension and feed exact roadwheel offsets + catenary upper-run sag to `eng-bevy` GPU instanced track links or UV-scrolled treads.
- **Cost & Evidence:** `guess` — 12 roadwheel rays × 8 active tracked vehicles = `96` raycasts (estimated `~0.14 ms` at `1.5 µs`/raycast on M1 Pro, unmeasured); `~1.1 KB` state/vehicle; zero Jolt constraints (`exact.rs:239` safe). **1-day falsification benchmark:** time 96 tracked roadwheel raycasts/tick on M1 Pro.
- **ADR-010 & Guardrails:** Zero `oxijolt.patch` changes (`W1`/`W7` safe); bit-exact RON save of roadwheel compressions and `(omega_L, omega_R)`.

### W378 — Wong Tracked Skid-Steering Turning-Resistance Moment & Neutral-Pivot Dynamics
- **Source Candidate:** `D08-34`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Terramechanics — Wong 2010 *Theory of Ground Vehicles* Ch. 6)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-vehicle`
- **Competing Group:** None
- **Four-Customer Fit:** Siege (tracked tanks/carriers pivoting in place), Road (bulldozers, skid-steer loaders, tracked snow vehicles).
- **Mechanism:** Compute tracked skid-steering yaw moment from the lateral shear distribution along track contact length $L_t$: turning resistance moment $M_r = \frac{1}{4}\mu_{\text{lat}} W L_t \cdot f(L_t/B)$ shifts the instantaneous center of rotation forward under high lateral acceleration. Supports both clutch-brake steering (one track braked) and regenerative double-differential neutral pivot ($\omega_L = -\omega_R$) with surface-dependent mud/asphalt turning effort.
- **Cost & Evidence:** `derived` — 5-point Gauss-Legendre longitudinal shear integral per track ≈ `55 FLOPs`/side × 8 tanks = `0.9k FLOPs` (`<0.001 ms`).
- **ADR-010 & Guardrails:** Pure deterministic `f64` quadrature; couples directly to `W361` soil shear and `W364` `.surface.ron`.

### W379 — Constraint-Free Baumgarte-Stabilized Articulated Hitch, Fifth-Wheel & Pintle-Hook Coupler
- **Source Candidate:** `D08-37`
- **Critic Verdict:** `SALVAGE`
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-vehicle`, `eng-physics`
- **Competing Group:** None
- **Four-Customer Fit:** Road (semi-trailers, boat/utility trailers), Siege (artillery limbers, supply wagon trains), Flight (aircraft tow-bars), Sailing (dockyard trailers).
- **Mechanism:** Couple a tractor `BodyId` and trailer `BodyId` without violating `exact.rs:239` (`constraint_count == 0`) using a `4×240 Hz` sub-stepped (`W353`) projected impulse coupler at the hitch ball/fifth-wheel point. Compute the exact 6-DOF hitch effective mass $m_{\text{eff}}^{-1} = m_A^{-1} + m_B^{-1} + (r_A \times n)^T I_A^{-1} (r_A \times n) + (r_B \times n)^T I_B^{-1} (r_B \times n)$ via `PhysicsApi::inverse_inertia()` (`lib.rs:208`), apply clamped Baumgarte position-error bias velocity ($\beta = 0.2$, clamped so `>10:1` tractor/trailer mass ratios never destabilize), enforce explicit yaw/pitch/roll angular stop impulses (preventing jackknife interpenetration), and release the hitch above breakaway shear force.
- **Cost & Evidence:** `derived` — `75 FLOPs`/hitch × 4 sub-steps × 16 trailers = `4.8k FLOPs` (`~0.002 ms` on M1 Pro); `64 B`/hitch state.
- **ADR-010 & Guardrails:** Zero Jolt constraints; exact `(tractor_id, trailer_id, coupled, latch_health)` in RON; deterministic `BodyId` impulse ordering.

### W380 — Draft-Pulled & Hand-Pushed Wheeled Wagon / Cart Dynamics with Turntable Front Axle
- **Source Candidate:** `D08-38`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-vehicle`, `eng-sim`
- **Competing Group:** None
- **Four-Customer Fit:** Siege (horse-drawn supply wagons, hand-pushed carts, battering carriages), Road (historic/rural carts, hand trucks), Sailing (dockside cargo carts).
- **Mechanism:** Model non-motorized wheeled vehicles by accepting a plain external pull/push force vector `(place, force)` at the tongue/shaft hitch (from draft animals, biped pushers, or winches—zero game-specific coupling). Rotate the front turntable bolster angle $\theta_{\text{bolster}}$ dynamically toward the tongue alignment with castor damping and lock stops (`±75°`), paired with rigid-rim Coulomb wheels (`W360`).
- **Cost & Evidence:** `derived` — 4 rays + `30 FLOPs` bolster ODE per wagon = `~0.007 ms`/wagon (`0.17 ms` for 24 active wagons).
- **ADR-010 & Guardrails:** Takes plain `(place, force)` input per `AGENTS.md` Rule 3; `theta_bolster` and angular rate saved in RON; zero Jolt constraints.

### W381 — Oleo-Pneumatic Aircraft Landing Gear, Shimmy Damper & Arresting-Hook Rig
- **Source Candidate:** `D08-39`
- **Critic Verdict:** `SALVAGE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Aerospace Structures — Currey *Aircraft Landing Gear Design*)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-vehicle`, `eng-aero` (`M251`)
- **Competing Group:** None
- **Four-Customer Fit:** Flight (tricycle/taildragger aircraft touchdown, crosswind rollout, carrier landings), Sailing (carrier deck arrestor cables).
- **Mechanism:** Replace linear coil springs on aircraft gear struts with a polytropic gas-spring law $F_g(s) = F_0 (V_0 / (V_0 - A s))^\gamma$ (`\gamma \approx 1.35`) clamped strictly to $A s \le 0.92 V_0$ with a bounded mechanical bottom-out stop (preventing the `NaN`/`inf` pole at $A s \ge V_0$), paired with implicit/clamped velocity-squared hydraulic orifice damping $c_{\text{oil}} \dot{s}|\dot{s}|$ (preventing velocity reversal on hard carrier slams). Includes a castoring nose/tail-wheel shimmy damper and an arresting-hook raycast/cable-tension model that smoothly decelerates an aircraft over `~90 m` on a pitching carrier deck (`W354`).
- **Cost & Evidence:** `derived` — 3–4 gear rays + `44 FLOPs`/strut (`~0.008 ms`/aircraft); `0.00 ms` once retracted (`gear_deployed == 0.0`).
- **ADR-010 & Guardrails:** Pure `f64` polytropic math via `libm::pow` with hard `0.92 V_0` pole guard; zero cost in cruise flight; integrates cleanly with `eng-aero` lift offload.

### W382 — Recoil-Mounted Wheeled Gun Carriage, Hydro-Pneumatic Slide & Breeching-Tether Grounding
- **Source Candidate:** `D08-40`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-vehicle`, `eng-sim`
- **Competing Group:** None
- **Four-Customer Fit:** Sailing (deck cannon carriages with breeching ropes on rolling ships), Siege (field artillery carriages with ground spades & recoil slides), Road (towed trailers/equipment).
- **Mechanism:** Represent wheeled weapon/equipment carriages as a 2-wheel or 4-truck `M355` rig accepting arbitrary recoil impulse inputs `(dir, impulse_ns)`. Include a 1-DOF barrel/cradle recoil-recuperator slide ODE, an optional ground-spade plow anchor (`W362` high backward resistance, low forward resistance), and a taut catenary/elastic breeching rope clamping maximum rearward travel on pitching decks (`W354`).
- **Cost & Evidence:** `derived` — 4 truck rays + `35 FLOPs` recoil/tether ODE = `~0.008 ms`/active carriage; `0.00 ms` when lashed/parked (`W355`).
- **ADR-010 & Guardrails:** Zero game-specific names in `crates/` (uses generic `RecoilCarriage` + `TetherLimit`); deterministic RON state.

### W383 — Bounded Regularized Kelvinlet Plastic Chassis Crumpling Linked to `M434` & `M401`
- **Source Candidate:** `D08-44`
- **Critic Verdict:** `SALVAGE`
- **Provenance:** `[PRIOR-EVOLVED]` (connects Round 2 `M434` Kelvinlets + `M401–M408` `Blow` pipeline directly to ground-vehicle chassis)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-vehicle`, `eng-sim` (`M401`/`M434`), `eng-bevy`
- **Competing Group:** `CG-D08-C` (Chassis Crumpling & Wheel Detachment)
- **Four-Customer Fit:** Road (car/truck fenders, bumpers, hoods), Siege (armored plates, wooden wagon panels), Flight (aircraft fuselage/wing-tip belly scrapes), Sailing (carriage frames).
- **Mechanism:** When a vehicle receives a collision or blast `Blow` (`M401`) above yield threshold $J_{\text{yield}}$, append a compact regularized Kelvinlet pinch/grab/dent kernel (`32 B`: local center, impulse vector, radius $\epsilon$, plastic depth) to the vehicle's bounded ring buffer (max 16 kernels). `eng-bevy` evaluates the active Kelvinlets in the vertex shader (`0.00 ms` on undamaged vehicles via zero-count branch/material variant) and clamps displacement inside rigid cabin/roll-cage exclusion boxes.
- **Cost & Evidence:** `guess` — `16 × 32 B = 512 B` per damaged vehicle; vertex shader adds `~24` ALU ops/kernel × 16 = `384` ALU ops on `~4k` hero chassis verts (estimated `~0.04 ms` on M1 Pro Apple7 GPU for 4 damaged hero cars, unmeasured; `0.00 ms` on undamaged cars). **1-day falsification benchmark:** time 16-kernel Kelvinlet vertex shader on 4× `4k`-vertex vehicles on M1 Pro Apple7 GPU.
- **ADR-010 & Guardrails:** Kernel list is pure deterministic `f32`/`f64` RON data; identical on CPU (for wheel-well clearance checks) and GPU; zero mesh re-upload.

### W384 — Low-Rank Pre-Baked Modal Crumple Zones (`16 B` GPU Uniform Deformation)
- **Source Candidate:** `D08-45`
- **Critic Verdict:** `SALVAGE`
- **Provenance:** `[NEW-LITERATURE]` (O'Brien / James & Pai / Modern 2018–2024 Real-Time Crash Morph-Target Compression)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker`, `eng-vehicle`, `eng-bevy`
- **Competing Group:** `CG-D08-C` (Chassis Crumpling & Wheel Detachment)
- **Four-Customer Fit:** Road (500-vehicle fleet crash damage on M1 Pro), Siege (standardized wagons/tanks), Flight (fuselage gear-up scrape zones).
- **Mechanism:** During `tools/cooker` baking, synthesize 8 localized structural collapse displacement modes (front-L/C/R, rear-L/C/R, side-L/R, roof) stored as compressed octahedral/16-bit vertex deltas in a secondary vertex stream. At runtime, `eng-vehicle` integrates 8 scalar zone plastic strains $d_0..d_7 \in [0, 1]$ (`8 × u16 = 16 B` per vehicle) from impact impulses, blending crumple morphs + crease normal-map intensity in a single instanced draw call. Gate morph-buffer fetches behind a uniform `any_damage` (`any(d > 0)`) branch so undamaged vehicles pay `0.00 ms` vertex-stream bandwidth.
- **Cost & Evidence:** `guess` — `16 B` instance uniform; 8 `fma` ops + 8 compressed morph-target vertex fetches per vertex when damaged (unmeasured M1 Pro Apple7 bandwidth cost; `0.00 ms` on undamaged vehicles via `any_damage` gate); `0.00 ms` CPU mesh work; works inside instanced traffic (`W394`). **1-day falsification benchmark:** measure vertex-stream bandwidth of 32 damaged instanced vehicles on M1 Pro Apple7 GPU.
- **ADR-010 & Guardrails:** Deterministic strain accumulators in RON; zero dynamic allocation; fully compatible with `tools/cooker` LODs and `meshoptimizer` (`E265`).

### W385 — Elasto-Plastic XPBD Space-Frame Beam Crumple Sub-Solver for Hero Vehicles
- **Source Candidate:** `D08-46`
- **Critic Verdict:** `SALVAGE`
- **Provenance:** `[NEW-LITERATURE]` (Macklin et al. 2016–2020 XPBD / BeamNG-Inspired Reduced-Order Frame Mechanics)
- **Confidence:** `Big Swing (Experimental)`
- **Target Crates:** `eng-vehicle`, `eng-bevy`
- **Competing Group:** `CG-D08-C` (Chassis Crumpling & Wheel Detachment)
- **Four-Customer Fit:** Road (hero crash-test/stunt vehicles), Siege (destructible wooden siege frames/wagons), Flight (crumpling airframe struts).
- **Mechanism:** Embed a coarse `32–48` node, `90–140` beam elasto-plastic XPBD truss inside hero vehicles (active only during/after high-energy impacts, sleeping at `0.00 ms` otherwise). External collision impulses enter the XPBD truss via post-step `PhysicsApi::contacts()` (`lib.rs:230`) distributed to the nearest truss nodes. Beams deform elastically up to yield strain $\varepsilon_y$, permanently shorten/buckle beyond $\varepsilon_y$, and fracture above $\varepsilon_f$; visual chassis panels skin to the truss nodes via precomputed barycentric weights, uploading skinned hero-chassis vertices to GPU over UMA only while the truss is actively deforming (`0.00 ms` upload once asleep).
- **Cost & Evidence:** `guess` — 4 XPBD iterations × 120 beams × 25 FLOPs = `12k FLOPs`/hero vehicle (`~0.015 ms` CPU when actively deforming); **1-day falsification test:** slam a 40-node XPBD truss into a rigid wall at `25 m/s` at `DT = 1/60` and verify zero NaN/inversion and `<0.05 ms` step time.
- **ADR-010 & Guardrails:** Runs inside `eng-vehicle` (zero Jolt constraints); node rest-length plastic offsets serialize cleanly to RON; automatically sleeps 60 ticks post-impact.

### W386 — Progressive Bent-Axle Wobble & Shear-Threshold Clean Wheel Detachment
- **Source Candidate:** `D08-47`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-vehicle`, `eng-physics`, `eng-sim` (`M401`)
- **Competing Group:** `CG-D08-C` (Chassis Crumpling & Wheel Detachment)
- **Four-Customer Fit:** Road (side-impact crashes, curb slams), Siege (broken wagon wheels, damaged gun-carriage axles), Flight (hard-landing gear collapse).
- **Mechanism:** Accumulate lateral and vertical hub overload above yield force into per-wheel plastic camber/toe bend $(\Delta\gamma_p, \Delta\delta_p)$ and hub wobble phase—immediately causing steering pull, tire scrub, and visual wheel oscillation. When cumulative overload or an `M401` `Blow` exceeds hub shear strength, disable that corner's raycast tire (`detached = true`) and spawn a rolling cylinder/sphere `BodyId` (`Layer::Debris`) with matched linear and angular momentum.
- **Cost & Evidence:** `derived` — `16 B` hub-damage state per wheel; `0.00 ms` until impact; detached wheel adds 1 standard Jolt dynamic body (`~0.005 ms`).
- **ADR-010 & Guardrails:** Spawned wheel `BodyId` uses deterministic `VehicleId` + corner index ordering; `(bent_camber, bent_toe, detached)` saved in RON.

### W387 — Campbell Energy-Absorbing Crashworthiness Restitution & Post-Step Crush-Impulse Accounting
- **Source Candidate:** `D08-49`
- **Critic Verdict:** `SALVAGE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Automotive Crashworthiness — Campbell 1974 *Energy Basis for Collision Severity*)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-vehicle`, `eng-physics`
- **Competing Group:** None
- **Four-Customer Fit:** Road (realistic inelastic car crashes without pinball bounce), Siege (splintering wagon collisions), Flight (hard gear-up belly impacts).
- **Mechanism:** Because `PhysicsApi` (`lib.rs:203-231`) has no pre-solve contact listener to intercept Jolt impulses mid-step, configure vehicle chassis colliders with `BodyDesc::restitution = 0.05` up front so Jolt resolves high-speed impacts inelastically natively without billiard-ball bounce. Post-step, read `PhysicsApi::contacts()` `Contact::impulse` (`lib.rs:120`) for impacts exceeding `\Delta v > 4 m/s`, evaluate Campbell's linear crush stiffness law $F(x) = A + Bx$ to map dissipated plastic crush energy $E_p = \int F\,dx$ directly into `W383`/`W384` deformation zones, and log peak occupant G-load telemetry for audio/camera shake (D04/D10).
- **Cost & Evidence:** `derived` — `20 FLOPs` per collision event (`<0.001 ms` even during multi-car pileups); `0.00 ms` when not colliding.
- **ADR-010 & Guardrails:** Pure deterministic post-step impulse accounting using existing `PhysicsApi::contacts()`; zero `oxijolt.patch` needed; zero RNG; save-safe.

### W388 — Localized Subsystem Hitboxes (Engine, Radiator, Fuel, Driveshaft) & Functional Degradation
- **Source Candidate:** `D08-50`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-vehicle`, `eng-sim` (`M401`), `eng-bevy`
- **Competing Group:** None
- **Four-Customer Fit:** Road (smoking radiators, leaking oil/fuel, broken driveshafts), Siege (damaged engines/axles/ammo chests), Flight (engine/gear hydraulic failure).
- **Mechanism:** Map internal chassis bounding sub-boxes to `M401` `PartId`s (`Engine`, `Radiator`, `FuelTank`, `Gearbox`, `Diff_F/R`). Penetrating projectiles or deep front-zone crush (`W383`/`W384`) degrade subsystem health: radiator damage raises engine overheat ODE, driveshaft break disconnects axle torque (`W371`), and fuel/oil leaks paint low-friction `SurfaceId::Oil` slicks onto the surface buffer (`W366`) and ignite via `M458` fire CA.
- **Cost & Evidence:** `derived` — 6 `u8` subsystem health bytes per vehicle; evaluated only on `Blow` or crush events (`0.00 ms` idle).
- **ADR-010 & Guardrails:** Pure data-driven `PartId` table in `.vehicle.ron`; deterministic degradation state saved in RON.

### W389 — Collapsed-Corner Undercarriage & Wheel-Hub Skid-Point Ground Drag + Spark Triggers
- **Source Candidate:** `D08-51`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-vehicle`, `eng-audio`, `eng-bevy` (D09 sparks)
- **Competing Group:** None
- **Four-Customer Fit:** Road (three-wheeled sparking escapes, flat-tire rim grinding), Siege (dragging broken wagon axle), Flight (gear-up belly-landing sparks).
- **Mechanism:** When a wheel detaches (`W386`), punctures to the rim, or suspension collapses, activate a hard undercarriage/hub skid raycast at that corner with metal-on-stone/asphalt Coulomb friction ($\mu \approx 0.45$, zero lateral grip advantage) and emit continuous `(pos, vel, material_pair, normal_force)` scrape events to D09 spark particles and D04 metallic scrape audio.
- **Cost & Evidence:** `derived` — reuses the disabled wheel's existing raycast slot (`0.00 ms` net physics delta); `0.00 ms` on intact vehicles.
- **ADR-010 & Guardrails:** Deterministic scrape threshold (`normal_force > 500 N && speed > 1.5 m/s`); zero extra raycasts.

### W390 — 3-Tier Deterministic Vehicle LOD (`M355` Near / Kinematic IDM Mid / LWR-CTM Macro Far)
- **Source Candidate:** `D08-54`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-traffic` (new, no Bevy), `eng-vehicle`, `eng-sim`
- **Competing Group:** `CG-D08-B` (500-Vehicle Traffic & Convoy LOD)
- **Four-Customer Fit:** Road (500-vehicle city/highway traffic), Siege (500-wagon army supply trains), Flight (dense ground traffic visible from altitude), Sailing (port/coastal road networks).
- **Mechanism:** Partition all ground vehicles around the `ObserverAnchor` set (`M206` multi-observer safe) into 3 deterministic tiers: **Tier 0 (`<= 24` vehicles within `120 m` or player/combat-touched):** full `M355` `eng-vehicle` physics; **Tier 1 (`<= 200` vehicles, `120–600 m`):** 1D lane-spline kinematic IDM+MOBIL (`W392`) with analytic suspension pitch/roll; **Tier 2 (`500+` vehicles, `> 600 m`):** macroscopic LWR/CTM density cells (`W393`).
- **Cost & Evidence:** `derived` — Tier 0 (`24 × 0.015 ms = 0.36 ms`) + Tier 1 (`200 × 0.0004 ms = 0.08 ms`) + Tier 2 (`500` cells `× 20 FLOPs = 0.005 ms`) = **`~0.45 ms` total CPU** for 500+ vehicles on M1 Pro.
- **ADR-010 & Guardrails:** Driven by `ObserverAnchor` list (no single-camera/single-player assumption); deterministic hysteresis band (`115 m / 130 m`) prevents tier thrashing; all 3 tiers serialize to RON.

### W391 — Zero-Pop Velocity, Yaw-Rate & Equilibrium-Sag Tier Promotion/Demotion Handoff
- **Source Candidate:** `D08-55`
- **Critic Verdict:** `SALVAGE`
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-traffic`, `eng-vehicle`, `eng-physics`
- **Competing Group:** `CG-D08-B` (500-Vehicle Traffic & Convoy LOD)
- **Four-Customer Fit:** Road (seamless approaching highway traffic), Siege (approaching supply convoys), Flight (low-altitude flybys transitioning ground convoys).
- **Mechanism:** When promoting a Tier 1 spline vehicle to Tier 0 `M355` physics, pre-solve each wheel corner's static/dynamic equilibrium suspension compression $z_{\text{eq},i} = (F_{z0,i} + \Delta F_{\text{pitch/roll},i})/k_{s,i}$ using that corner's static load $F_{z0,i}$ from chassis CoG longitudinal/lateral weight distribution (not total chassis weight $m_c g$ per wheel), set initial wheel angular speeds $\omega_w = v / R$, match chassis `(pos, quat, vel, ang_vel)` from the clothoid curvature $\kappa(s)$, and seed the LQR AI driver (`W374`). On demotion, project back onto the nearest lane spline only when grounded and aligned (`|yaw_err| < 15°`).
- **Cost & Evidence:** `derived` — `~80 FLOPs` + 4 ground-height raycasts per handoff (`~0.008 ms`/transition, max 4 handoffs/tick = `0.032 ms`).
- **ADR-010 & Guardrails:** Deterministic handoff queue sorted by `VehicleId`; wrecked/off-road vehicles stay pinned to Tier 0 or parked sleep (`W355`) rather than snapping onto lanes.

### W392 — Intelligent Driver Model (IDM) + MOBIL Lane-Changing Microscopic Traffic Kernel
- **Source Candidate:** `D08-56`
- **Critic Verdict:** `SALVAGE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Traffic Flow Theory — Treiber, Hennecke & Helbing 2000 IDM; Kesting et al. 2007 MOBIL)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-traffic`
- **Competing Group:** `CG-D08-B` (500-Vehicle Traffic & Convoy LOD)
- **Four-Customer Fit:** Road (realistic stop-and-go waves, overtaking, highway cruising), Siege (multi-column wagon marches & overtaking couriers), Flight (visible realistic highway flow from air).
- **Mechanism:** Store Tier 1 vehicles in SoA lane-sorted arrays `(s, v, lane_id, target_v, accel)` and integrate Treiber's IDM $\dot{v} = a\left[1 - (v/v_0)^\delta - (s^*(v, \Delta v)/s_{\text{gap}})^2\right]$ with Kesting's MOBIL lane-change incentive $\tilde{a}_c - a_c + p(\tilde{a}_n - a_n + \tilde{a}_o - a_o) > \Delta a_{\text{th}}$. Strictly clamp $s_{\text{gap}} \ge 0.1\text{ m}$, $\dot{v} \ge -9.0\text{ m/s}^2$, and $v \ge 0$ so sudden lane cut-ins or stopped wrecks never trigger $1/s_{\text{gap}}^2$ overflow or negative-velocity reversal. Produces authentic phantom traffic jams, courteous merges, and aggressive overtakes with zero collision-solver cost.
- **Cost & Evidence:** `derived` — `~64 FLOPs`/vehicle × 500 vehicles = `32k FLOPs` (`~0.015 ms` on M1 Pro P-core); `48 B`/vehicle (`24 KB` total, L1-cache resident).
- **ADR-010 & Guardrails:** Fixed-step `DT = 1/60` `f64` integration; deterministic lane-index sort order; `100%` RON saveable.

### W393 — Lighthill-Whitham-Richards (LWR) / Daganzo Cell Transmission Model (CTM) Macro Traffic
- **Source Candidate:** `D08-57`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Traffic Flow Theory — Daganzo 1994/1995 Cell Transmission Model)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-traffic`
- **Competing Group:** `CG-D08-B` (500-Vehicle Traffic & Convoy LOD)
- **Four-Customer Fit:** Road (city/regional rush-hour waves across `50 km` networks), Siege (theater-scale supply convoy flow between depots), Flight (consistent traffic density across fast aerial travel).
- **Mechanism:** Discretize distant road edges (`> 600 m` from observers) into `100 m` CTM cells holding vehicle density $\rho_i$ with a triangular fundamental diagram $Q(\rho) = \min(v_f \rho, Q_{\max}, w(\rho_{\text{jam}} - \rho))$, advancing flux conservatively via CFL-safe ($v_f \Delta t = 3.5\text{ m} \le 100\text{ m}$) Godunov updates $\rho_i^{t+1} = \rho_i^t + \frac{\Delta t}{\Delta x}(q_{i-1/2} - q_{i+1/2})$. When an observer approaches a cell, deterministically materialize discrete Tier 1 vehicles from the cell's fractional accumulator using `(edge_id, cell_idx, sim_tick)` hash (with optional platoon-phase modulation directly in the spawn accumulator).
- **Cost & Evidence:** `derived` — `2,000` road cells (`200 km` of roads) × `18 FLOPs` = `36k FLOPs` (`~0.018 ms` at `10 Hz` macro sub-rate = `0.003 ms`/tick amortized); `16 KB` RAM.
- **ADR-010 & Guardrails:** Strictly conservative vehicle-count bookkeeping; deterministic hash spawning with zero ambient RNG; cleanly saveable.

### W394 — Single-Draw GPU-Instanced Mid/Far Vehicle Fleet with Analytic Wheel Spin & Pitch
- **Source Candidate:** `D08-58`
- **Critic Verdict:** `SALVAGE`
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-bevy`, `eng-traffic`
- **Competing Group:** `CG-D08-B` (500-Vehicle Traffic & Convoy LOD)
- **Four-Customer Fit:** Road (500 visible cars/trucks on highways), Siege (500 supply wagons/troop transports), Flight (high-altitude moving ground traffic + night headlight streams).
- **Mechanism:** Pack Tier 1/visible Tier 2 vehicles into a `64 B` GPU instance buffer per archetype (`mat3x4` world-to-origin-relative transform, `wheel_phase`, `steer_angle`, `pitch_roll_accel`, `color_tint_and_lights_u32`, `damage_packed`). A tiny vertex-shader offset rotates wheel sub-meshes by `wheel_phase`, tilts chassis by acceleration pitch/roll, and lights emissive brake/headlights—rendering 500 vehicles in `<10` instanced draw calls. Explicitly disable dynamic point-shadow casting on Tier 1/2 instanced traffic to protect Job 101's `10.5 ms` shadow ceiling on M1 Pro.
- **Cost & Evidence:** `guess` — `500 × 64 B = 32 KB` GPU buffer upload/frame; `~10` draw calls × `~150` LOD2 tris/vehicle = `75k` tris (estimated `~0.25 ms` on M1 Pro Apple7 TBDR, unmeasured; `0.00 ms` when culled by Hi-Z `E267`). **1-day falsification benchmark:** render 500 instanced LOD2 vehicles with point shadows disabled on M1 Pro TBDR and confirm `<0.35 ms` GPU cost.
- **ADR-010 & Guardrails:** Strictly render-only consumer of `eng-traffic` state; uses `Origin`-relative `Vec3` (`scene.rs:103`) for jitter-free floating-origin rendering.

### W395 — Anisotropic Least-Cost Terrain Road, Highway & Trail Graph Synthesizer
- **Source Candidate:** `D08-59`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (Galin et al. 2010–2019 *Procedural Generation of Roads* / Eurographics Anisotropic Pathing)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker` (offline world assembly), `eng-traffic`
- **Competing Group:** None
- **Four-Customer Fit:** Road (highways, mountain switchbacks, country lanes), Siege (muddy supply trails, medieval roads), Flight (scenic road networks below), Sailing (coastal harbor roads).
- **Mechanism:** Synthesize `.roadgraph.ron` connecting settlements/waypoints over any terrain heightfield using anisotropic A* minimizing grade penalty ($>8\%$ switchback preference), curvature, water-crossing bridge cost, and forest/cliff cut-fill cost. Automatically classifies edges into `Highway`, `Arterial`, `DirtTrail`, or `Bridge` with lane counts and speed limits.
- **Cost & Evidence:** `derived` — offline cook step (`0.00 ms` runtime); `200 km` road graph serializes to `~120 KB` `.roadgraph.ron`.
- **ADR-010 & Guardrails:** Pure text `.roadgraph.ron` artifact (`AGENTS.md` Rule 4); deterministic given terrain + seed; zero runtime path-synthesis spikes.

### W396 — $G^2$-Continuous Clothoid (Euler-Spiral) Lane & Intersection Centerlines
- **Source Candidate:** `D08-60`
- **Critic Verdict:** `SALVAGE`
- **Provenance:** `[NEW-CROSS-DOMAIN]` (Highway Civil Engineering — Bertolazzi & Frego 2015–2018 *Fast Clothoid Fitting*)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-traffic`, `tools/cooker`
- **Competing Group:** None
- **Four-Customer Fit:** Road (smooth highway off-ramps & turns), Siege (sweeping wagon roads), Flight (runway taxiway fillets).
- **Mechanism:** Represent every lane segment as an arc-length-parameterized clothoid (curvature $\kappa(s) = \kappa_0 + \kappa' s$) evaluated via 5-term Fresnel polynomial approximations. Because a 5-term Fresnel polynomial loses `<1 mm` accuracy past $|\Delta\theta| > 1.0\text{ rad}$, enforce automatic clothoid segment subdivision in `tools/cooker` whenever $|\Delta\theta| > 1.0\text{ rad}$ (tight hairpins and roundabouts). Guarantees exact $G^2$ curvature continuity at road joins so neither Tier 1 kinematic vehicles nor Tier 0 LQR drivers (`W374`) experience lateral-acceleration snaps at segment seams.
- **Cost & Evidence:** `derived` — 5-term Fresnel Horner eval = `26 FLOPs`/query (`0.007 ms` for 500 vehicles); `48 B` per clothoid segment.
- **ADR-010 & Guardrails:** Pure `f64` algebraic Fresnel polynomial (zero iterative arc-length inversion); exact deterministic `pos(s), tangent(s), kappa(s)`.

### W397 — Deterministic Space-Time Intersection Reservation & Virtual Signal Scheduler
- **Source Candidate:** `D08-61`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (Dresner & Stone 2008 / Levin & Rey 2017–2022 Conflict-Point Intersection Control)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-traffic`
- **Competing Group:** None
- **Four-Customer Fit:** Road (signalized urban intersections, 4-way stops, roundabouts), Siege (uncontrolled muddy crossroads, bridge bottlenecks), Flight (runway/taxiway hold-short intersections).
- **Mechanism:** Precompute pairwise lane conflict points inside each junction in `.roadgraph.ron`. Vehicles approaching a junction request a deterministic `[t_enter, t_exit]` slot on each crossed conflict point (gated by traffic-light phase if signalized, or priority/FIFO on dirt crossroads). Deadlock-free cycle breaker yields lowest-priority edge if occupancy stalls for `> 10 s`.
- **Cost & Evidence:** `derived` — `~12` conflict points/junction × `32` active junctions × `16` ops = `6.1k` ops (`~0.004 ms` on M1 Pro); `0.00 ms` on unoccupied junctions.
- **ADR-010 & Guardrails:** Deterministic `(VehicleId, arrival_tick)` tie-breaking; signal phases derived strictly from `sim_time`; reservation table serializes to RON.

### W398 — String-Stable CACC Convoy Formation, Accordion-Damping & Ambush Reaction FSM
- **Source Candidate:** `D08-62`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (Ploeg et al. 2014 / Guanetti et al. 2018 *Annual Reviews in Control* — String-Stable CACC)
- **Confidence:** `Proven / Safe`
- **Target Crates:** `eng-traffic`, `eng-vehicle`
- **Competing Group:** None
- **Four-Customer Fit:** Siege (disciplined supply/artillery/armored columns), Road (escort convoys, bus/truck platoons), Flight (convoy targets moving coherently on roads).
- **Mechanism:** Group convoy vehicles under a `ConvoyGroup` running a **constant time-headway** feed-forward Cooperative Adaptive Cruise Control law ($e_i = x_{i-1} - x_i - L - s_0 - h_t v_i$, $a_i = k_p e_i + k_d \dot{e}_i + \alpha a_{i-1}$ with $h_t \ge 0.6\text{ s},\, \alpha = 0.7$) that satisfies string stability $|H(j\omega)| = \left|\frac{\alpha(j\omega)^2 + k_d j\omega + k_p}{(1 + h_t k_d)(j\omega)^2 + (k_d + h_t k_p)j\omega + k_p}\right| \le 1$ (fixed-gap $h_t = 0$ is string-unstable for all $\alpha < 1$), eliminating the classic "accordion rubber-banding" of naive follow-the-leader AI. Exposes plain `FormationMode` transitions (`Column`, `CloseUp`, `Halt`, `Disperse`, `Bypass`) triggered by external threat/damage events.
- **Cost & Evidence:** `derived` — `18 FLOPs`/convoy member × 100 convoy vehicles = `1.8k FLOPs` (`~0.001 ms`).
- **ADR-010 & Guardrails:** Zero game-specific words in `crates/` (generic `ConvoyGroup` + `FormationMode`); deterministic state machine saved in RON.

### W399 — Terrain-Conforming Road-Deck Cut-and-Fill Embankment & Crown Collider Stamping
- **Source Candidate:** `D08-64`
- **Critic Verdict:** `SALVAGE`
- **Provenance:** `[NEW-ARCHITECTURE]`
- **Confidence:** `Proven / Safe`
- **Target Crates:** `tools/cooker`, `eng-physics`
- **Competing Group:** None
- **Four-Customer Fit:** Road (banked highways, crowned country roads, drainage ditches), Siege (raised stone causeways, sunken lanes), Flight (flat graded airstrips on hilly terrain).
- **Mechanism:** During terrain tile cooking, stamp each `.roadgraph.ron` clothoid's cross-section (superelevated bank, `2%` drainage crown, shoulder, cut/fill embankment slope) directly into the tile's `u16` `HeightGround` (`ground.rs:10-130`) and surface-splat mask (`W364`). Scope crown/embankment stamping strictly to high-resolution local tiles with `<= 1 m` grid spacing (`F26` `256 m` tiles), since coarse `8 m` heightfields alias narrow road shoulders into sawtooth ramps. Guarantees zero Z-fighting, zero floating road skirts, and exact tire contact against road banking without extra collision meshes.
- **Cost & Evidence:** `derived` — offline cook step (`0.00 ms` runtime); `0` extra runtime collision triangles or draw calls.
- **ADR-010 & Guardrails:** Respects `HeightGround` `3.9 km` tile and `±1950 m` limits (`ground.rs:10-130`) and `<= 1 m` tile-spacing rule; deterministic heightfield checksum.

### W400 — Incremental D* Lite Dynamic Rerouting Around Craters, Fallen Trees & Wrecks
- **Source Candidate:** `D08-66`
- **Critic Verdict:** `SURVIVE`
- **Provenance:** `[NEW-LITERATURE]` (Koenig & Likhachev D* Lite / 2018–2024 Dynamic Road-Network Replanning)
- **Confidence:** `Strong Bet`
- **Target Crates:** `eng-traffic`, `eng-sim` (`M401`/`M440`/`M446`)
- **Competing Group:** None
- **Four-Customer Fit:** Road (accident pileups, blocked lanes), Siege (shell craters `M446`, felled trees `M440`, collapsed walls blocking supply roads), Flight (bombed bridges halting convoys).
- **Mechanism:** When destruction (`M401`/`M440`/`M446`) or a stopped wreck blocks a lane segment, mark the affected `.roadgraph.ron` lane edge as `Obstructed(clearance_m)` (or `Blocked` if bridge destroyed). Active convoys and Tier 1/2 traffic run a budgeted incremental D* Lite repair (`<= 64` node expansions/tick) to switch lanes around partial wrecks or detour via alternate roads/off-road bypasses.
- **Cost & Evidence:** `derived` — `64` heap pops × `25` ops = `1.6k` ops (`~0.005 ms`/tick capped budget); `0.00 ms` when road graph is unmodified.
- **ADR-010 & Guardrails:** Deterministic `BTreeMap` priority queue tie-broken by `NodeId`; obstruction flags saved in RON.
