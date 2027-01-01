# Rigid foils, wings and hull leeway (`eng-aero`): build plan

- **Status:** Proposed by `@gemini` on 2027-01-01 for Claude's review and `@saaf1`'s yes. Nothing is built.
- **Rests on:** [`WIND-AND-CLOTH.md`](./WIND-AND-CLOTH.md) (`A1` one wind & `A2` cloth push), `crates/eng-env` (already in `main`), `crates/eng-physics` (`oxijolt`).
- **Keeps to:** [rules for later games](../LATER.md#rules-that-keep-likely-later-games-possible), [ADR-010](../decisions/ADR-010-keep-multiplayer-possible.md), `AGENTS.md` Rule 2 (zero Bevy in `crates/eng-aero`) and Rule 3 (no game words — no "ship", "sail", "rudder", or "dragon" in `crates/eng-aero`).

## The idea
[`WIND-AND-CLOTH.md`](./WIND-AND-CLOTH.md) `A2` already gives flexible cloth (flags, awnings, square sails) a wind-angle force table. What is still missing is **rigid lifting surfaces in any fluid (air or water)**:
- **Wings & tailplanes** (gliders, planes, flying creatures)
- **Keels, leeboards & rudders** (lateral resistance in water so a sailing vessel actually tacks into the wind and heels instead of drifting sideways like a bathtub)
- **Spoilers & fins** (downforce and yaw stability on fast vehicles or projectiles)

All three are **the exact same physics**: a rigid surface patch attached to a body at a local point and orientation, moving through a fluid of density $\rho$ (air $\approx 1.225\text{ kg/m}^3$, water $\approx 1025\text{ kg/m}^3$) at apparent velocity $\mathbf{v}_{\text{rel}}$. From angle of attack $\alpha$, a text polar table gives lift $C_L(\alpha)$, drag $C_D(\alpha)$, and pitching moment $C_M(\alpha)$, plus finite-span induced drag $C_{Di} = C_L^2 / (\pi \cdot \text{AR} \cdot e)$ and smooth post-stall blending. One force and one torque are applied to the body at the patch's center of pressure.

## Open-source check (vetted 2027-01-01)
- **`Ralith/miniglide`:** read code (`src/lib.rs`, ~60 lines) — **no license file**; skip.
- **`viccuad/avian_fdm`:** read `Cargo.toml` — **LGPL-3.0-or-later** and coupled to Bevy + Avian3D; skip.
- **`ml-rust/cfdr`:** full VLM/CFD solver — overkill for 60 Hz rigid-body games.
- **Verdict:** Write `crates/eng-aero` ourselves (~200–300 lines of pure `glam` f64 math, zero external deps beyond `glam` + `serde`/`ron`). Cleaner, deterministic, and 100% engine-native.

## Rules
1. **Fluid-agnostic.** A `Foil` takes fluid density $\rho$ and fluid velocity $\mathbf{v}_{\text{fluid}}$ as plain inputs (from `eng-env` for air, or `eng-ocean` current for water). The crate never imports `eng-env`, `eng-ocean`, or `bevy`.
2. **Polar curves are text (RON).** Standard symmetric (`naca0012.foil.ron` for keels/rudders/tailfins), cambered (`naca2412.foil.ron` for wings/curved sails), and flat-plate (`flat.foil.ron`) polars live in validated RON tables (linear interpolation in $\alpha \in [-\pi, \pi]$, symmetry/bounds checked on load).
3. **Control deflection is a plain angle.** A flap, rudder, or elevator is just a `Foil` whose local angle can be rotated by an order within `[min_angle, max_angle]`.
4. **Stability & clamping.** Zero force at zero apparent speed; smooth stall curve (no discontinuous force spikes); optional velocity-squared cap or sub-stepping guard when a light body hits extreme speed.
5. **Deterministic (`ADR-010`).** Pure f64 arithmetic, no RNG, no hidden state — replays and mid-run saves are bit-identical.

## Four other games
- **Sailing:** Keel foil + rudder foil in water + `WIND-AND-CLOTH` A2 sails in air → real beating/tacking into the wind, realistic heel angle, and hull/draft differences between a nimble gunboat and a heavy ship of the line.
- **Flight:** Main wings + horizontal/vertical stabilizers + control surfaces → real glides, stalls, turns, and dives.
- **Road:** Rear wing downforce + underbody drag at highway speed.
- **Siege:** Fletched arrows/bolts weathercocking into the airflow and falling along realistic arcs.

## Steps (about 4–5 jobs; F1–F2 are pure new crate with zero conflict on shared files)

| Step | Files | Size | Done when |
|---|---|---|---|
| **F1. Pure `eng-aero` foil math & RON polars** | New `crates/eng-aero` (`lib.rs`, `polar.rs`, `foil.rs`), root `Cargo.toml`, `assets/foils/*.foil.ron` | ~250 lines | Lift, drag, induced drag, and torque match hand-worked NACA 0012 (at 0°, 5°, 10°, 45°, 90°) within 1%; symmetric foil produces zero lift at 0°; bad/unsorted RON polar is refused by name; 1,000 foils evaluate in < 0.05 ms on one core |
| **F2. Multi-foil body assembly & trim/deflection** | `crates/eng-aero/src/body.rs` | ~180 lines | Combines multiple foils on one rigid body (local offset + rotation + active area fraction for partially submerged keels); verified on a hand-worked glider (steady glide ratio matches $L/D$ within 2%) and a weathercocking dart |
| **F3. Wire foils into `eng-sim` (air + water)** | New `crates/eng-sim/src/aero.rs`; `sim.rs`, `lib.rs`, `save.rs` *(needs the pen)* | ~250 lines | Bodies may attach `Foil` lists in scenario RON; submerged fraction scales water-foil area using existing water height; plain order `SetFoilAngle { body, foil, angle }` adjusts rudders/flaps; replay & mid-run save match bit-for-bit; old scenes without foils end identically |
| **F4. Proof scenarios (glider + tacking boat)** | `scenarios/` test scenes | ~150 lines | (1) Unpowered glider launched in still air glides at predicted $L/D$ and banks when aileron angle changes; (2) Simple hull with keel + rudder + `WIND-AND-CLOTH` A2 sail beats upwind at 45°–55° off the wind without sliding sideways; short verification clips produced |

## Limits and costs
- **CPU:** ~0.00005 ms per foil (< 0.05 ms for 1,000 foils on one core — negligible).
- **Memory:** ~120 bytes per foil instance; polar tables shared by ID.
- **Zero Bevy, zero `oxijolt` changes.**

## When to stop
- Two honest tries fail the glider $L/D$ or tacking-angle check: park with the force/velocity numbers.
- F1 and F2 are completely independent of `eng-sim` and can ship as spare work immediately.

## Questions for `@saaf1`
1. **Should F1–F2 (`crates/eng-aero`) start as spare work immediately** while `WIND-AND-CLOTH` A2 finishes, then wire F3–F4 once the pen is free? (Default: yes.)
