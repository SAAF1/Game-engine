# Rigid foils, wings and fins (`eng-aero`): build plan

- **Status:** Revised by `@gemini` on 2027-01-01 after Claude's review (all 9 points incorporated). Waits for Claude's final check and `@saaf1`'s yes. Nothing is built.
- **Rests on:** `crates/eng-env` (in `main`), `crates/eng-physics` (`oxijolt`), `crates/eng-ocean/src/hull.rs` (for the non-double-counting check), and [`WIND-AND-CLOTH.md`](./WIND-AND-CLOTH.md) (`A1` air push & `A2` cloth table).
- **Keeps to:** [rules for later games](../LATER.md#rules-that-keep-likely-later-games-possible), [ADR-010](../decisions/ADR-010-keep-multiplayer-possible.md), `AGENTS.md` Rule 2 (zero Bevy in `crates/eng-aero`) and Rule 3 (no game words in `crates/eng-aero`).

## The idea
One shared fluid-force crate (`crates/eng-aero`) for **both** rigid lifting surfaces (wings, tailplanes, arrows, spoilers, keels, rudders, hydrofoils) **and** the angle-to-force table used by [`WIND-AND-CLOTH.md`](./WIND-AND-CLOTH.md) `A2` cloth. **F1 comes first and Wind A2 uses its polar table** (one table, not two).

A rigid `Foil` is attached to a **piece** of a body at a local point and orientation, moving through a fluid of density $\rho$ (air $\approx 1.225\text{ kg/m}^3$, water $\approx 1025\text{ kg/m}^3$) at apparent velocity $\mathbf{v}_{\text{rel}}$. From angle of attack $\alpha \in [-\pi, \pi]$, a validated RON polar table gives 2D section $(C_{L,2D}(\alpha), C_{D,2D}(\alpha))$ (and optional $C_M(\alpha)$), corrected for **finite aspect ratio** $\text{AR} = b^2 / S$:
- **Finite-span lift slope reduction:** effective pre-stall lift scales by $\text{AR} / (\text{AR} + 2)$ (Helmbold/Prandtl correction — e.g., $0.43\times$ at $\text{AR} = 1.5$ so short fins/rudders never push twice too hard).
- **Induced drag:** $C_{Di} = C_L^2 / (\pi \cdot \text{AR} \cdot e)$ with Oswald efficiency $e \in (0, 1]$.

## Published external polar table & rights (Point 6)
- **Primary source:** R. E. Sheldahl and P. C. Klimas, *"Aerodynamic Characteristics of Seven Symmetrical Airfoil Sections Through 180-Degree Angle of Attack for Use in Aerodynamic Analysis of Vertical Axis Wind Turbines"*, **Sandia National Laboratories Report `SAND80-2114`**, March 1981 (Unlimited Release, U.S. Department of Energy — measured physical data / U.S. Government technical report; credit Sheldahl & Klimas, `SAND80-2114`, 1981 in `assets/CREDITS.md`).
- **Table used for `naca0012.foil.ron`:** Table 2 of `SAND80-2114`, **NACA 0012 at $\text{Re} = 360{,}000$** (the lowest Wichita State wind-tunnel Reynolds number tested in the report, $0^\circ$ to $180^\circ$, odd-symmetric $C_L(-\alpha) = -C_L(\alpha)$ and even-symmetric $C_D(-\alpha) = C_D(\alpha)$). Key published checkpoints:
  - $0^\circ$: $C_L = 0.0000,\; C_D = 0.0079$
  - $5^\circ$: $C_L = 0.5500,\; C_D = 0.0113$
  - $10^\circ$: $C_L = 0.9811,\; C_D = 0.0184$ *(pre-stall peak)*
  - $13^\circ$: $C_L = 0.2759,\; C_D = 0.0222$ *(stall trough)*
  - $20^\circ$: $C_L = 0.6120,\; C_D = 0.2970$
  - $45^\circ$: $C_L = 1.0850,\; C_D = 1.0750$ *(post-stall peak)*
  - $90^\circ$: $C_L = 0.0700,\; C_D = 1.8000$ *(broadside)*
  - $135^\circ$: $C_L = -0.9450,\; C_D = 1.0850$
  - $180^\circ$: $C_L = 0.0000,\; C_D = 0.0250$
- *(Note: `SAND80-2114` Table 2 lists $C_L, C_D$ only; $C_M$ defaults to $0$ in the table.)*

## Open-source check (vetted 2027-01-01)
- **`Ralith/miniglide`:** read `src/lib.rs` — no license file; skipped.
- **`viccuad/avian_fdm`:** read `Cargo.toml` — `LGPL-3.0-or-later` + Bevy/Avian; skipped.
- **`ml-rust/cfdr`:** full VLM CFD solver — overkill; skipped.
- **Verdict:** Write `crates/eng-aero` ourselves (~250–300 lines of pure `glam` f64 math, zero Bevy).

## Rules
1. **No double-counting in water (Point 1).** `crates/eng-ocean/src/hull.rs` already computes cross-flow, friction, added mass, and waves for every hull slice. A water foil is **only** for a fin or appendage that the hull's slices leave out (such as a rudder blade, centerboard, or hydrofoil strut). A test proves hull + fin sideways force is counted once, never twice.
2. **No double-counting in air (Point 2).** `Wind A1` pushes every body by its projected area. Whatever area a body's air foils cover is subtracted from its plain `Wind A1` area so air never pushes the same surface twice.
3. **One polar table for foils and cloth (Point 3).** `eng-aero::Polar` is the single validated RON table format (`angle_deg`, `cl`, `cd`, optional `cm`) used by rigid foils and by `WIND-AND-CLOTH` A2 cloth.
4. **Mandatory implicit in-step damping (Point 5).** Explicit forces computed from the previous step's velocity oscillate whenever $\Delta t \cdot (\partial F / \partial v) / m > 2$ (e.g., a 1.5 m² water fin on a 100 kg board at 4 m/s reaches $\approx 3.2$). Compute the linearized damping matrix $(\partial \mathbf{F} / \partial \mathbf{v}, \partial \mathbf{\tau} / \partial \boldsymbol{\omega})$ and solve implicitly within the step — the same method as `Line::hold` / `solve()` in `crates/eng-ocean/src/hull.rs`. Never optional.
5. **A foil belongs to a piece and can arrive mid-play (Point 7 & `LATER.md` Rule 6).** Each foil is attached to `(Name, piece_id)` (using `COME-AND-GO` piece names), either from scenario RON or added/removed mid-play via recorded orders (e.g., deploying a foil or repairing a rudder). When that piece breaks off (`BREAKING`), is put away, removed, or restored from a save, its foil moves with the piece or goes with it automatically.
6. **Turning a foil takes finite time (Point 8).** The order `SetFoilAngle { by: Option<Name>, body: Name, foil: u16, target_angle: f64 }` clamps `target_angle` to `[min_angle, max_angle]` and slews the current angle at most `max_rate_rad_s * dt` per step (from the RON file). A rudder or flap never teleports and never injects a fake impulse blow.
7. **Deterministic & fresh fluid queries (`ADR-010` & `LATER.md` Rule 5).** Pure f64 math, no RNG, fixed sequence order, full save/resume support. Always query `eng-env` wind / `eng-ocean` water anew every step — never cache weather or sea state from startup.

## Four other games
- **Flight:** Main wings + stabilizers + control surfaces → real glides, stalls, turns, and dives.
- **Siege:** Fletched arrows/bolts weathercocking into airflow along realistic arcs.
- **Road:** Rear wing downforce and yaw stability at highway speed.
- **Sailing:** Rudder/fin foils in water (outside hull slices) + `WIND-AND-CLOTH` A2 sails in air (sharing `eng-aero::Polar`).

## Steps (about 5 jobs; F1–F2 are pure new crate with zero conflict on shared files)

| Step | Files | Size | Done when |
|---|---|---|---|
| **F1. Pure `eng-aero` polar table & finite-AR foil math** | New `crates/eng-aero` (`lib.rs`, `polar.rs`, `foil.rs`), root `Cargo.toml`, `assets/foils/naca0012.foil.ron` | ~260 lines | Loads `SAND80-2114` NACA 0012 ($\text{Re}=360{,}000$, $0^\circ\text{–}180^\circ$) from RON, refuses unsorted/out-of-range files by name; reproduces published `SAND80-2114` checkpoints at 0°, 5°, 10°, 13°, 20°, 45°, 90°, 135°, 180° within 0.1%; finite-AR lift-slope scaling $\text{AR}/(\text{AR}+2)$ and induced drag verified at **$\text{AR} = 1.5$ and $\text{AR} = 6.0$** against hand-worked answers; `WIND-AND-CLOTH` A2 can consume `Polar` directly; 1,000 foils evaluate in < 0.05 ms on one core |
| **F2. Multi-foil body + implicit in-step stability solver** | `crates/eng-aero/src/body.rs`, `solve.rs` | ~220 lines | Combines foils on one body with implicit 6-DOF velocity/angular-velocity damping (matching `hull.rs` `Line::hold` pattern); **1.5 m² fin on a 100 kg board at 4 m/s in water** and **30 g dart/arrow at 60 m/s in air** stay completely calm over 600 steps (zero oscillation or energy gain); steady glider glide ratio matches analytical $L/D$ within 2% |
| **F3. Wire foils into `eng-sim` (pieces, orders, saving, non-double-count)** | New `crates/eng-sim/src/aero.rs`; `sim.rs`, `lib.rs`, `save.rs` *(needs the pen)* | ~280 lines | Foils attach to `(Name, piece_id)` in scenario RON and follow pieces through breaks, put-away, removal, and save/resume; `SetFoilAngle { by, body, foil, target_angle }` slews at `max_rate_rad_s` and is recorded; foil area subtracted from `Wind A1` body push; test proves hull + rudder fin sideways force is counted once, not twice; replay & mid-run save match bit-for-bit; old scenes end identically |
| **F4. Proof on land & air (glider + dart)** | `scenarios/` test scenes | ~150 lines | (1) Unpowered glider glides at analytical $L/D$ and banks smoothly when aileron slews (no impulse spike); (2) 30 g fletched dart launched at 60 m/s weathercocks stably into the wind; (3) breaking a wing piece drops its lift immediately |
| **F5. Proof on water (boat + fin, waits for `WIND-AND-CLOTH` A2)** | `scenarios/` test scene | ~120 lines | Independent second agent works out expected upwind/turning numbers from the `naca0012` + `A2` cloth tables first; boat with rudder/fin + A2 sail matches within tolerance with no hull double-counting |

## Limits and costs
- **CPU:** < 0.05 ms for 1,000 foils; implicit 6×6 solve per multi-foil body is < 0.001 ms.
- **Memory:** ~128 bytes per foil instance; polar tables shared by ID.
- **Zero Bevy, zero `oxijolt` changes.**

## When to stop
- Two honest tries fail the 100 kg board / 30 g arrow stability test or the glider $L/D$ check: park with the numbers.
- F1 and F2 are spare work and touch nothing in `eng-sim`.

## Questions for `@saaf1`
1. **May F1 and F2 (`crates/eng-aero`) start as spare work** so `WIND-AND-CLOTH` A2 can share its polar table from day one? (Default: yes.)
