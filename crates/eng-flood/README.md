# eng-flood

Standalone, Bevy-free, bit-exact deterministic naval compartment flooding, hull breach inflow, and hydrostatic stability simulation crate. Implements the Milestone 5 naval flooding gate (*"a broken ship floods and lists as calculated"*) for any compartmentalized vessel (barges, boats, brigs, frigates, submarines).

## Units & Axes

- **SI units throughout:** `m`, `kg`, `s`, `N`, `Pa`, `J`, `rad` (`f64`, `glam::DVec2`, `glam::DVec3`).
- **Hull-local frame** (right-handed, Y-up, matching `eng-core`):
  - `+X` = starboard, `-X` = port
  - `+Y` = up from keel baseline (`y = 0` keel, `y = depth_m` weather/freeboard deck)
  - `-Z` = forward (bow), `+Z` = aft (stern)
- **Sign conventions:**
  - `heel_rad > 0`: heel to starboard (`+X` dips down, caused by `TCG > 0`); `heel_rad < 0`: heel to port.
  - `trim_rad > 0`: trim by the stern (`+Z` dips down, caused by `LCG > LCB`); `trim_rad < 0`: trim by the bow.

## Public API

| Need | Use |
|---|---|
| Load & validate a vessel spec from RON | `HullSpec::from_ron`, `HullSpec::to_ron`, `HullSpec::validate` |
| Built-in validated vessel presets | `three_compartment_barge()`, `multi_deck_hull_compartments()` |
| Evaluate static hydrostatics, FSE, & `GZ(phi)` | `evaluate_stability`, `evaluate_vessel_stability`, `StabilitySnapshot::righting_arm_gz` |
| Construct equilibrium world pose | `hydrostatic_pose` |
| Run progressive flooding / pumping / patching | `FloodSim::new`, `FloodSim::step`, `FloodSim::step_with_pose` |
| Open a hull breach (e.g. from cannon hole radius) | `Breach::from_hole_radius`, `FloodSim::add_breach` |
| Start carpenter patching or control pumps/doors | `FloodSim::start_patch_job`, `FloodSim::set_pump_state`, `FloodSim::set_opening_open_fraction` |
| Query wave or calm external waterline | `WaterlineQuery` (implemented for `CalmWaterline` and any `Fn(DVec3) -> f64`) |
| Render internal water planes in world space | `CompartmentSpec::water_surface_world_y` |

## Demo & Benchmark

Simulates a 24-lb cannonball port-bow breach below the waterline on the 8-compartment 38-gun frigate (comparing unpatched sinking/capsizing vs. manned chain pumps + carpenter shot-plug survival) and benchmarks 100,000 60 Hz steps:

```bash
CARGO_TARGET_DIR=/tmp/cargo-target-eng-flood cargo run --release -p eng-flood --example demo
```

## Textbook Verification Checks

All 16 tests in `cargo test -p eng-flood` verify published naval-architecture and fluid-mechanics equations without weakening tolerances:

| Check | Textbook Equation | Measured / Enforced Accuracy |
|---|---|---|
| Torricelli instantaneous orifice discharge | $Q = C_d A \sqrt{2 g (h_{\text{ext}} - h_{\text{int}})}$ | `< 0.1%` relative error |
| Torricelli analytical compartment fill time | $t = \frac{2 A_c}{C_d A_o \sqrt{2g}}(\sqrt{h_0} - \sqrt{h_1})$ | `< 0.5%` relative error (`RK2` at 60 Hz) |
| Hydrostatic draft sinkage (barge & frigate) | $\Delta T = \Delta m / (\rho_w A_{\text{wp}})$ | `< 1e-9 m` (`< 1e-12` exact algebra) |
| Box-barge $KB$, $BM_T$, $BM_L$ | $KB = T/2,\; BM_T = B^2/(12T),\; BM_L = L^2/(12T)$ | `< 1e-12 m` |
| Off-center port wing flooding list angle | $\tan\phi = \frac{m_{\text{flood}} y_{\text{off}}}{M_{\text{total}} GM_{T,\text{eff}}}$ | `~0.33%` wall-sided vs. linear (`< 1%` gate); linear field `< 1e-12` |
| Free-Surface Effect (FSE) | $\Delta GM_{\text{fs}} = -\sum \rho_w \mu_i i_{\text{fs},i} / M_{\text{total}}$ | `< 1e-9 m` |
| Longitudinal centerline bulkhead FSE reduction | $2 (B/2)^3 / B^3 = 1/4$ (exact $4\times$ reduction) | `< 1e-12` ratio error |
| Wall-sided righting arm & angle of loll | $GZ(\phi) = \sin\phi (GM + \frac{1}{2} BM \tan^2\phi),\; \tan\phi_{\text{loll}} = \sqrt{-2 GM / BM}$ | `< 1e-12 m` |
| Bulkhead cross-flooding mass conservation | $\sum m_i(t) = \text{const}$ | `< 1e-12` relative mass drift |
| Added mass & inertia tensor (parallel-axis) | $I' = I_{\text{own}} + m \|d\|^2$ | `< 1e-6 kg·m²` |
| Bit-exact cross-run determinism | Identical `f64::to_bits()` across 1,200 waved multi-breach steps | Exact `0` ULP difference |

## Cost

Measured in `--release` via `examples/demo.rs` on the 8-compartment, 12-opening, 2-pump 38-gun frigate at 60 Hz (`DT = 1/60 s`, 100,000 steps, zero per-step heap allocations):

- **~4.2–5.3 µs / step** (~188,000–237,000 steps/sec on a single CPU thread).
- Simulating 50 compartmentalized vessels simultaneously takes **~0.25 ms / frame** (~1.5% of a 16.67 ms 60 Hz frame budget).

## Honest Limits

- **Prismatic compartments & wall-sided hydrostatics:** Compartments are axis-aligned boxes in hull-local space, and hull hydrostatics use constant waterplane coefficients (`C_wp`, `C_IT`, `C_IL`) with the wall-sided `GZ(phi)` curve capped at deck-edge immersion. Extreme bow/stern flare or tumblehome near the sheer line is approximated rather than integrated from a full 3D hull surface mesh.
- **Quasi-static vs. dynamic sloshing:** Free-surface effect models the static lateral liquid shift (`delta_GM_fs`), not resonant wave-period sloshing momentum inside partially filled tanks.
- **No air-pocket compression:** Floodable compartments are assumed vented to atmosphere (inflow stops when a compartment reaches `max_flood_volume_m3`, rather than trapping compressed air bubbles).
- **Stateless capsize in `evaluate_stability`:** `evaluate_stability` is a pure function of current floodwater distribution with no roll inertia or capsize latch; dynamic roll trajectories and irreversible capsizing belong in the coupled `eng-physics` rigid body.
