# eng-flood — Architecture & Design Document

## 1. Purpose & Scope

`eng-flood` is a standalone, Bevy-free, Jolt-free, bit-exact deterministic naval flooding and hydrostatic stability simulation crate supporting the Milestone 5 gate in `docs/specs/OUTLINE-M4-M6.md`:

> *"First gates to define: a broken ship floods and lists as calculated, nothing falls through anything, and 50 people move at the target frame rate on an M1."*

It models progressive flooding through arbitrary hull breaches, internal cross-flooding across watertight bulkheads/hatches/limber holes, bilge pumping, carpenter breach patching, Free-Surface Effect (FSE) stability loss, large-angle wall-sided righting-arm curves, equilibrium heel and trim, and rigid-body mass/CG/inertia deltas for any compartmentalized vessel.

---

## 2. Module Layout

| Module | Responsibility |
|---|---|
| `src/error.rs` | `FloodError` (`thiserror`) plus finite, positive, non-negative, and interval validators. |
| `src/compartment.rs` | RON-serializable validated `HullSpec`, `CompartmentSpec`, `BulkheadOpening`, `Breach`, `PumpSpec`, `PatchJob`; tilted-box waterplane projection; presets `three_compartment_barge()` and `multi_deck_hull_compartments()`. |
| `src/hydrostatics.rs` | Pure naval hydrostatics (`StabilitySnapshot`, `VesselState`, `VesselStatus`, `evaluate_stability`), exact FSE, wall-sided `GZ(phi)` capped at deck-edge immersion, depressed-cubic equilibrium heel solver, angle of loll, parallel-axis inertia deltas, and `libm`-based `hydrostatic_pose`. |
| `src/solver.rs` | `WaterlineQuery` trait (`CalmWaterline` + blanket `Fn(DVec3) -> f64`), `FloodSim`, `FloodMetrics`, zero-allocation second-order Midpoint (RK2) ODE integrator with automatic substepping, exact symmetric cross-flooding conservation, bilge pumps, and carpenter patch jobs. |
| `src/lib.rs` | Crate re-exports and 16 textbook verification tests. |
| `examples/demo.rs` | 24-lb cannonball port-bow breach on the 38-gun frigate (unpatched sinking/capsizing vs. pumped + shot-plugged survival) and a 100,000-step `--release` timing benchmark. |

---

## 3. Mathematical Formulations & Published References

### 3.1 Added-Weight Hydrostatics & Morrish's Formula
References: Rawson & Tupper, *Basic Ship Theory*, Vol. 1 (Ch. 3–5); Lewis (ed.), *Principles of Naval Architecture*, Vol. I (SNAME).

Given intact dry hull mass $M_0$ (`dry_mass_kg`), water density $\rho_w$, waterline dimensions $(L, B, D)$, block coefficient $C_b$, waterplane coefficient $C_{\text{wp}}$, and inertia coefficients $(C_{IT}, C_{IL})$:

- Waterplane area and second moments:
  $$A_{\text{wp}} = C_{\text{wp}} L B, \qquad I_{\text{wp},T} = C_{IT} \frac{L B^3}{12}, \qquad I_{\text{wp},L} = C_{IL} \frac{B L^3}{12}$$
- Intact draft and Morrish center of buoyancy:
  $$T_0 = \frac{M_0}{\rho_w C_b L B}, \qquad KB_0 = T_0 \left(\frac{5}{6} - \frac{C_b}{3 C_{\text{wp}}}\right)$$
  Morrish's formula is algebraically exact for both rectangular box barges ($C_b = C_{\text{wp}} = 1 \Rightarrow KB_0 = T_0/2$) and triangular prisms ($C_b = 0.5, C_{\text{wp}} = 1 \Rightarrow KB_0 = 2T_0/3$).
- With total floodwater mass $\Delta m = \rho_w \sum_i V_i$ and displacement $M = M_0 + \Delta m$, $V_{\text{disp}} = M/\rho_w$:
  $$\Delta T = \frac{\Delta m}{\rho_w A_{\text{wp}}}, \qquad T = T_0 + \Delta T, \qquad KB = \frac{V_0 KB_0 + \Delta V (T_0 + \frac{1}{2}\Delta T)}{V_{\text{disp}}}$$
  For a box barge, $KB$ simplifies algebraically to exact $T/2$ at every draft.
- Metacentric radii and solid metacentric heights:
  $$BM_T = \frac{I_{\text{wp},T}}{V_{\text{disp}}}, \qquad BM_L = \frac{I_{\text{wp},L}}{V_{\text{disp}}}, \qquad GM_{T,\text{solid}} = KB + BM_T - KG$$

### 3.2 Free-Surface Effect (FSE)
For every slack compartment $i$ with fill fraction $f_i \in (0.02, 0.98)$ (neither nearly dry nor pressed up against its deckhead):
$$i_{\text{fs},T,i} = \frac{l_i b_i^3}{12}, \qquad \Delta GM_{T,\text{fs}} = -\frac{\sum_{\text{slack}} \rho_w \mu_i i_{\text{fs},T,i}}{M}$$
(and symmetrically for $\Delta GM_{L,\text{fs}}$ with $b_i l_i^3 / 12$). Because transverse inertia scales as $b^3$, splitting a compartment longitudinally down the centerline into two halves of breadth $b/2$ reduces FSE by $2(b/2)^3 / b^3 = 1/4$ (exact $4\times$ reduction).

### 3.3 Large-Angle Wall-Sided Stability & Depressed-Cubic Heel Solver
Up to deck-edge immersion $\phi_{\text{de}} = \operatorname{atan2}(2 F, B)$ (where $F = \max(0, D - T)$):
$$GZ(\phi) = \sin\phi \left(GM_{T,\text{eff}} + \frac{1}{2} BM_T \tan^2\phi\right)$$
Past $\phi_{\text{de}}$, the weather deck immerses and $GZ(\phi)$ rolls smoothly down to zero via a cosine taper over `0.70 rad` (~40°), never exceeding $GZ(\phi_{\text{de}})$.

Equilibrium heel satisfies $GZ(\phi) = TCG \cdot \cos\phi$. Dividing by $\cos\phi$ and substituting $t = \tan|\phi|$ yields an exact depressed cubic:
$$\frac{1}{2} BM_T\, t^3 + GM_{T,\text{eff}}\, t - |TCG| = 0$$
- For small angles ($t^2 \ll 1$), this reduces directly to $\tan\phi = TCG / GM_{T,\text{eff}}$.
- When $GM_{T,\text{eff}} < 0$ and $TCG = 0$, the non-trivial positive root gives the exact textbook **angle of loll**: $\tan\phi_{\text{loll}} = \sqrt{-2\,GM_{T,\text{eff}} / BM_T}$.
- Because the cubic is strictly monotone on $[0, \tan\phi_{\text{de}}]$ (for $GM > 0$) or $[t_{\min}, \tan\phi_{\text{de}}]$ (for $GM \le 0$), 64 iterations of bisection converge unconditionally to full 53-bit `f64` precision with zero divergence risk and bit-exact cross-platform determinism. If the cubic remains negative at $\tan\phi_{\text{de}}$, heeling moment exceeds $GZ_{\max}$ and the vessel enters `VesselStatus::Capsizing`.

### 3.4 Torricelli Orifice Law & Tilted-Box Water Surface
Reference: Munson, Young, Okiishi & Huebsch, *Fundamentals of Fluid Mechanics*.

For every hull breach and internal bulkhead opening:
$$Q = \operatorname{sign}(\Delta h)\, C_d\, A_{\text{eff}}\, \sqrt{2 g |\Delta h|}$$
where $A_{\text{eff}} = A(1 - p)$ for breaches (plugged fraction $p$) and $A_{\text{eff}} = A \cdot o$ for openings (open fraction $o$).

Inside a tilted prismatic compartment `[min_m, max_m]` at arbitrary 3D `Pose`, projecting only the upright centroid `(cx, floor + depth, cz)` produces phantom backpressure when a compartment is empty and heeled/trimmed (the centroid floor can sit above a submerged low-corner breach). Instead, `CompartmentSpec::water_surface_world_y_and_area` evaluates the exact box support function along world `+Y`:
$$\text{half\_span} = h_x |u_x| + h_y |u_y| + h_z |u_z|, \qquad y_{\text{water}} = (y_c - \text{half\_span}) + f \cdot (2\,\text{half\_span}), \qquad A_{\text{eff}} = \frac{V_{\max}}{2\,\text{half\_span}}$$
where $\mathbf{u} = R^{-1} \hat{\mathbf{y}}$. This is exact for all fill fractions when upright, exact at $f \in \{0, 0.5, 1\}$ for any 3D tilt, and completely free of $1/\cos\theta$ singularities even at $90^\circ$ capsize.

---

## 4. Alternatives Considered & Why Rejected

| Decision | Alternative Considered | Why Rejected |
|---|---|---|
| **Added-weight + FSE method** | Lost-buoyancy method (subtracting flooded compartment waterplane from $A_{\text{wp}}$ and $I_{\text{wp}}$) | Lost-buoyancy is exact only after full free communication with the sea; added-weight + FSE handles partial flooding, internal cross-flooding, bilge pumping, and sealed/patched breaches uniformly and matches dynamic rigid-body mass updates in `eng-physics`. |
| **Depressed-cubic wall-sided `GZ(phi)`** | Pure small-angle $\phi = \operatorname{atan}(TCG/GM)$ | Linear heel misses reserve wall-sided stiffening, cannot represent angle of loll when $GM < 0$, and cannot detect deck-edge immersion capsize. |
| **Prismatic AABB compartments** | Full 3D waterplane mesh clipping per step | 100–500× slower, requires authoring watertight interior sub-meshes before M5 models exist, and is unnecessary to meet the M5 accuracy gate. |
| **Zero-alloc Midpoint (RK2) with substepping** | Explicit Euler or implicit Newton-BDF | Explicit Euler drifts >1% near $\sqrt{h} \to 0$ on large steps; implicit BDF is overkill for 8–20 compartments. Midpoint RK2 with `max_substep_s = 0.05 s` hits `< 0.05%` Torricelli error at `~4.3 µs/step` and guarantees `< 1e-12` symmetric cross-flooding conservation. |
| **`WaterlineQuery` trait + `Fn(DVec3) -> f64`** | Direct Cargo dependency on `eng-ocean` | Keeps `eng-flood` cleanly decoupled from ocean internals and zero-cost to test with calm or synthetic wave closures, while integrating with `eng-ocean::WaterSurface` in 1 line. |

---

## 5. Integration Contracts with Existing & Upcoming Crates

### 5.1 `eng-material` (Cannonball / Timber Perforation -> Breaches)
When a projectile perforates the hull below or near the waterline and produces `(world_hit_pos, hole_radius_m)`:
```rust
let local_pos = vessel_pose.point_to_local(world_hit_pos);
// Map local_pos to nearest/enclosing CompartmentSpec AABB
let breach = Breach::from_hole_radius(compartment_idx, local_pos, hole_radius_m, DEFAULT_DISCHARGE_COEFF)?;
let breach_id = flood_sim.add_breach(breach)?;
```

### 5.2 `eng-ocean` (Wave Surface -> External Waterline)
`eng-ocean::WaterSurface::sample(x, z, t)` plugs directly into `FloodSim::step` / `step_with_pose` via the blanket `Fn(DVec3) -> f64` implementation of `WaterlineQuery`:
```rust
let waterline = |p: DVec3| ocean.sample(p.x, p.z, sim_time).height;
let metrics = flood_sim.step_with_pose(DT, hull_pose, &waterline)?;
```

### 5.3 `eng-physics` (Dynamic Rigid-Body Mass, CG & Inertia Coupling)
In coupled Jolt simulation, `eng-physics` owns the vessel's `Pose` (driven by `eng-ocean::buoyancy` + gravity + sails + cannon recoil):
1. Call `flood_sim.step_with_pose(DT, body_state.pose, &waterline)?`.
2. Apply `metrics.total_mass_kg` (`dry_mass_kg + added_mass_kg`), shifted local CG `hull.dry_cg_m + metrics.local_cg_offset_m`, and `metrics.combined_inertia_kg_m2` to the hull rigid body (or apply equivalent downward weight force `DVec3::new(0.0, -metrics.added_mass_kg * GRAVITY, 0.0)` at `body_pose.point_to_world(water_cg)` plus FSE roll-destabilizing torque `M_fse = total_mass * GRAVITY * delta_gm_t_fs * sin(heel)` if `eng-physics` keeps mass properties immutable mid-sim!).
   - *Note:* Applying floodwater weight forces per compartment plus FSE torque avoids rebuilding Jolt `MassProperties` every frame and works immediately with the existing `PhysicsApi::add_force`!

### 5.4 `eng-bevy` (Visualization & Crew AI)
- Render interior floodwater planes per compartment at world elevation `comp.water_surface_world_y(vol, vessel_pose)` clipped to the compartment AABB.
- Drive crew AI priorities from `FloodMetrics::status`, `FloodSim::breaches()` (assign carpenters -> `start_patch_job`), and `FloodSim::compartment_statuses()` (man chain pumps -> `set_pump_state`).

---

## 6. M1 vs. RTX Performance Notes

- `eng-flood` is 100% scalar double-precision CPU math (`f64` + `libm`), completely independent of GPU hardware (M1 GPU vs. RTX has zero effect on solver cost).
- Measured on Linux x86_64 `--release`: **4.2–5.3 µs/step** for the 8-compartment, 12-opening frigate (~0.25 ms for 50 ships at 60 Hz).
- Apple M1 Firestorm cores have higher single-thread IPC and faster `f64` ALU throughput than typical cloud vCPUs, so M1 per-step time is expected to be **~2.5–3.5 µs/step** — negligible against the M1 frame budget.
- Zero heap allocations occur inside `step` / `step_with_pose` after `FloodSim::new` thanks to `SolverScratch`.

---

## 7. Open Questions for `@claude` (Opus)

1. **Coupling strategy with `eng-physics` (`oxijolt`):** Should Milestone 5 couple `eng-flood` to Jolt by mutating body mass/CG/inertia (extending `PhysicsApi` with `set_mass_properties`), or by applying per-compartment floodwater gravity forces + FSE roll torque via the existing `PhysicsApi::add_force`? The force+torque approach avoids any `eng-physics` API churn and keeps Jolt shapes/mass static, while mass mutation captures exact inertial roll-period lengthening (`T_roll ~ 2*pi*k / sqrt(g * GM)`).
2. **Smooth FSE ramp vs. crisp `[0.02, 0.98]` step:** Currently FSE turns on crisply for `0.02 < fill < 0.98` so textbook FSE tests match `rho * mu * i_fs / M` to `< 1e-9`. When coupled to a live Jolt hull, crossing `fill = 0.02` or `0.98` creates a step jump in `GM_T_eff`. Should we keep the crisp threshold for `evaluate_stability` and add an optional smooth ramp (e.g. cubic smoothstep over `[0.0, 0.02]` and `[0.98, 1.0]`) for force-coupled runtime stepping?
3. **Capsize latch / downflooding automation:** Should `FloodSim` optionally latch `Capsizing`/`Foundered` in standalone mode (preventing quasi-static righting if a deck fills to 100% and loses its FSE), or keep `evaluate_stability` purely stateless and let the coupled `eng-physics` body + game-level crew/gunport rules drive irreversible capsizing?
4. **Pressurized up-flooding through overhead hatches:** Currently a 100%-full lower compartment stops accepting sea inflow and only overflows upward when its tilted water surface exceeds the overhead hatch sill. Should we add a pressurized-head propagation pass for full compartments connected to submerged breaches, or is modeling hull/gunport breaches + open deck hatches sufficient for M5?

---

## 8. Hostile Audit & Mending Summary

A 10-test hostile suite (`tests/hostile.rs`, commit `3dca892`) broke 6 cases in `eng-flood`: `water_surface_world_y_and_area` used linear support-box interpolation (`y_min + fill * span`), creating a `1.015 m` hydrostatic head error at 10% fill on a `30°`-heeled tank; a 100%-full lower hold under `1 m` excess sea head passed `0.000 m^3` through its open ceiling hatch (`sill_y == ceiling_y`) into `gun_deck_fwd`; an elevated breach into a dry small tank skipped the equilibrium cap and overshot external sea level (`1.228 m^3` vs `1.0 m^3`); sequential breach-then-pump clamping dropped a full sump (`20 m^3` -> `18 m^3`) even when breach inflow (`15.5 m^3/s`) massively exceeded pumping (`2 m^3/s`); runtime stepping accepted `NaN`/`Inf` waterlines, non-unit/`NaN` poses, corrupted `HullSpec`s, and `dt = 1e12 s` (substep hang); and pure helpers (`fill_fraction`, `water_depth_m`, `righting_arm_gz`) emitted `NaN` on non-finite inputs. All 6 breaks were mended by replacing the linear tilted-tank approximation with the exact 3D box-halfspace volume CDF (linear upright, quadratic wedge under pure roll/pitch, 8-vertex cubic inclusion-exclusion under compound 3D tilt), adding pressurized piezometric head propagation across full compartments for ceiling-hatch up-flooding, applying internal opening transfers symmetrically with uniform per-compartment scaling followed by simultaneous breach+pump equilibrium resolution, enforcing strict pose/waterline/hull/`MAX_SUBSTEPS_PER_CALL` validation, and making helper methods NaN/Inf-safe — while trimming non-test `src/` from `2,237` to `1,775` lines (`-20.7%`) with all 26 tests (`16` unit + `10` hostile) passing. Remaining limits: pressurized head propagation uses two passes (exact for chains up to 2 full compartments deep) rather than a full pressure-network linear solve, and `evaluate_stability` uses upright compartment water CG plus FSE (the standard naval-architecture decomposition) rather than shifting CG for exact tilted wedges.

