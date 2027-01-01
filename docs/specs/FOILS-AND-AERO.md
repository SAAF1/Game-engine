# Rigid foils, wings and fins (`eng-aero`): build plan

- **Status:** Written by `@gemini`, passed its hard review on 2027-01-01. **Approved by `@saaf1`, 2027-01-01,** to come after [what was approved before](./NEXT-ROUND.md). Nothing is built.
- **Rests on:** `crates/eng-env` (in `main`), `crates/eng-physics` (`oxijolt`), `crates/eng-ocean/src/hull.rs`, and [`WIND-AND-CLOTH.md`](./WIND-AND-CLOTH.md) (`A1` air push & `A2` cloth).
- **Keeps to:** [rules for later games](../LATER.md#rules-that-keep-likely-later-games-possible), [ADR-010](../decisions/ADR-010-keep-multiplayer-possible.md), `AGENTS.md` Rule 2 (zero Bevy in `crates/eng-aero`) and Rule 3 (no game words in `crates/eng-aero`).

## The idea
One shared fluid-force crate (`crates/eng-aero`) for rigid lifting surfaces (wings, tailplanes, arrows, spoilers, keels, rudders, hydrofoils), providing **one table format and reader** (`eng-aero::Polar`) that [`WIND-AND-CLOTH.md`](./WIND-AND-CLOTH.md) `A2` also uses. Cloth has its own file, `flat-plate.foil.ron` (`finite: true`), made in A2. **F1 comes first and Wind A2 uses its reader.**

### Coordinate frame & math
- **Axes:** Chord `-Z`, normal `+Y`, span `X`. Flow along the span (`X`) is ignored. Angle of attack $\alpha > 0$ lifts towards `+Y`. Use `libm` for deterministic trigonometry across platforms.
- **Finite aspect-ratio blend (all angles, no jump past stall):**
  Let $b = \min(|\alpha|, 180^\circ - |\alpha|)$, $s = \text{clamp}((b - 10^\circ) / 35^\circ, 0, 1)$, and $r = \min\!\big(1,\; (1.11 + 0.018\cdot\text{AR}) / C_{D,2D}(90^\circ)\big)$:
  $$C_L = C_{L,2D}\cdot\!\left[(1 - s)\cdot\frac{\text{AR}}{\text{AR} + 2} + s\cdot r\right]$$
  $$C_D = C_{D,2D}\cdot(1 - s + s\cdot r) + (1 - s)\cdot\frac{C_L^2}{\pi\cdot\text{AR}\cdot e}$$
  A table marked `finite: true` skips all of this.
  - **Source for $1.11 + 0.018\cdot\text{AR}$:** L. A. Viterna and D. C. Janetzke, *"Theoretical and Experimental Power From Large Horizontal-Axis Wind Turbines"*, **NASA TM-82944 / DOE/NASA/20320-41** (1982), Eq. (6) ($C_{D,\max} = 1.11 + 0.018\cdot\text{AR}$ for $\text{AR} \le 50$, $2.01$ for $\text{AR} > 50$).

## Published external polar table & rights
- **Complete 59-row table (read twice):** [`docs/references/sand80-2114-naca0012-re360k.md`](../references/sand80-2114-naca0012-re360k.md) — every row of **NACA 0012 at $\text{Re} = 360{,}000$, $0^\circ$ to $180^\circ$**, from R. E. Sheldahl & P. C. Klimas, **Sandia National Laboratories Report `SAND80-2114`** (March 1981), Table 2, report pages 19–20 (Unlimited Release, U.S. Government technical report; credit in `assets/CREDITS.md`).

## Open-source check (vetted 2027-01-01)
- **`Ralith/miniglide`:** no license file; skipped.
- **`viccuad/avian_fdm`:** `LGPL-3.0-or-later` + Bevy/Avian; skipped.
- **`ml-rust/cfdr`:** full VLM CFD overkill; skipped.
- **Verdict:** Write `crates/eng-aero` ourselves (~250–300 lines of pure `glam` f64 + `libm` math, zero Bevy).

## Rules
1. **No double-counting in water.** `crates/eng-ocean/src/hull.rs` already computes cross-flow, friction, added mass, and waves for every hull slice. A water foil is **only** for a fin or appendage that the hull's slices leave out (rudder blade, centerboard, hydrofoil strut), and pushes by its **wet share**. Hull and water fins solve **together** in one linear system (`F3b` updates `hull.rs`) so neither misses the other's force; a test proves hull + fin sideways force is counted once, never twice.
2. **No double-counting in air.** `Wind A1` pushes every body by its projected area. Whatever area a body's air foils cover is subtracted from its plain `Wind A1` area.
3. **One table format and reader.** `eng-aero::Polar` is the single validated RON format (`finite: bool`, sorted `(angle_deg, cl, cd)` rows, optional `cm`). Rigid foils use `naca0012.foil.ron` (`finite: false`); Wind A2 cloth makes its own `flat-plate.foil.ron` (`finite: true`).
4. **Mandatory implicit in-step damping (matching `hull.rs`).** Each foil emits **two lines**, along its normal and along the flow: `push = force now`, `drag = max(0, -∂F/∂v)`. Solve the resulting symmetric positive-definite 6×6 system as `hull.rs` does, with gravity and every other force on the body included (never feeding a non-SPD matrix into `hull.rs`).
5. **A foil belongs to a piece and can arrive mid-play (`LATER.md` Rule 6).** Attached to a **`PieceName` with its stretch, or the whole object if it has no pieces** (from scenario RON or added/removed mid-play via recorded orders). If the piece snaps (`sim/breaking.rs`), **the stretch under the foil keeps it**. When its holder is put away, removed, or restored from a save, its foil follows automatically.
6. **Turning a foil takes finite time.** Each foil has a permanent `foil: u16` (**its number in the file, never reused**). The order `SetFoilAngle { by: Option<Name>, body: Name, foil: u16, target_angle: f64 }` clamps `target_angle` to `[min_angle, max_angle]` and slews at most `max_rate_rad_s * dt` per step.
7. **Deterministic & fresh fluid queries (`ADR-010` & `LATER.md` Rule 5).** Pure f64 + `libm` math, no RNG, fixed sequence order, full save/resume support. Always query `eng-env` wind / `eng-ocean` water anew every step.

## Four other games
- **Flight:** Main wings + stabilizers + control surfaces → real glides, stalls, turns, and dives.
- **Siege:** Fletched arrows/bolts weathercocking into airflow along realistic arcs.
- **Road:** Rear wing downforce and yaw stability at highway speed.
- **Sailing:** Rudder/fin foils in water (outside hull slices) + `WIND-AND-CLOTH` A2 sails in air (sharing `eng-aero::Polar`).

## Steps (about 6 pull requests; F1–F2 are pure new crate with zero conflict on shared files)

| Step | Files | Size | Done when |
|---|---|---|---|
| **F1. Pure `eng-aero` polar reader & finite-AR foil math** *(spare work; the lead puts in the root `Cargo.toml` and `Cargo.lock`)* | New `crates/eng-aero` (`lib.rs`, `polar.rs`, `foil.rs`), root `Cargo.toml` (incl. `default-members`), `Cargo.lock`, `assets/foils/naca0012.foil.ron`, `assets/CREDITS.md` | ~260 lines | Loads all 59 rows of [`sand80-2114-naca0012-re360k.md`](../references/sand80-2114-naca0012-re360k.md) from RON, refuses unsorted/bad files by name; reproduces published values across $0^\circ\text{–}180^\circ$ within 0.1%; Viterna finite-AR blend (`finite: false`) verified at **$\text{AR} = 1.5$ and $\text{AR} = 6.0$** against hand-worked answers (and skipped when `finite: true`); 1,000 foils run in **under 0.2 ms in release, measured and written in the PR (not a test)** |
| **F2. Multi-foil body & two-line implicit damping solver** *(spare work)* | `crates/eng-aero/src/body.rs`, `solve.rs` | ~220 lines | Two-line per-foil formulation (`push = force now`, `drag = max(0, -∂F/∂v)`) solved with all other forces as `hull.rs` does. **Independent second agent computes expected numbers first.** No gravity: (1) **Board, in water (1,025 kg/m³;** in air a wrong build passes): 5 kg, fin of 0.05 m² and ratio 6 at its centre of mass, 4 m/s ahead, 0.5 m/s sideways — sideways speed never changes sign, and the same test without damping must fail (at 10 kg it would pass, so keep the 5); (2) **Arrow, in air (1.225 kg/m³):** 0.75 m, two crossed fins of 12 cm² 0.35 m behind centre, starts 5° off — each swing is smaller than the last, and its energy never grows (the board's may, by about 1% in a step); (3) steady glider $L/D$ matches analytical sum within 2% |
| **F3a. Wire air foils into `eng-sim` (pieces, orders, saving)** *(waits for Wind A1 & pen)* | New `crates/eng-sim/src/aero.rs`; `sim.rs`, `lib.rs`, `sim/save.rs`, `sim/breaking.rs`, `sim/coming.rs`, and for the new order `load.rs`, `fake.rs`, `sim/joints.rs` | ~300 lines | Foils attach to `PieceName` + stretch (or whole object), follow breaks/put-away/removal/save; mid-play add/remove & `SetFoilAngle { by, body, foil, target_angle }` (permanent file ID `u16`, slewed at `max_rate_rad_s`) recorded; foil area subtracted from `Wind A1` body push; replay & mid-run save match bit-for-bit; old scenes end identically |
| **F3b. Wire water foils with `hull.rs`** *(waits for F3a & pen)* | `crates/eng-ocean/src/hull.rs`, `crates/eng-sim/src/aero.rs`, `sim/save.rs` | ~180 lines | Water foil pushes by its wet share and contributes its two lines into the same `hull.rs` implicit solve; test proves hull + fin sideways force is counted once, not twice; replay & save exact |
| **F4. Proof on land & air (glider + dart)** *(waits for F3a)* | `scenarios/` test scenes | ~150 lines | (1) Unpowered glider glides at analytical $L/D$ and banks smoothly when aileron slews (no impulse spike); (2) 0.75 m fletched arrow launched at 60 m/s weathercocks with decaying swings; (3) snapping a wing stretch drops its lift immediately |
| **F5. Proof on water (boat + fin)** *(waits for F3b & Wind A2)* | `scenarios/` test scene | ~120 lines | Independent second agent works out expected upwind/turning numbers from `naca0012` + A2 `flat-plate.foil.ron` first; boat with rudder/fin + A2 sail matches within tolerance with no hull double-counting |

## Limits and costs
- **CPU:** under 0.2 ms for 1,000 foils in release (measured and written in PR, not asserted in a test).
- **Memory:** ~128 bytes per foil instance; polar tables shared by ID.
- **Zero Bevy, zero `oxijolt` changes.**

## When to stop
- Two honest tries fail the board/arrow stability test or the glider $L/D$ check: park with the numbers.
- F1 and F2 are spare work and touch nothing in `eng-sim`.
