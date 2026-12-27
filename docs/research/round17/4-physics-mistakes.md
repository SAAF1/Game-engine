# Round 17 — Physics & Simulation Mistakes Audit

Audited `eng-sim`, `eng-physics`, `eng-ocean`, `eng-env`, and `eng-core` (plus `vendor/oxijolt` and `glam` 0.33.12 math backends) at `46b0c284`. All six bugs below are 100% proven from code and ranked by severity.

---

### 1. Standing characters stay magnetically glued to a deck plunging faster than `g`
- **Where:** `crates/eng-physics/src/character.rs:45-47, 473-498, 531, 574-579, 857-882` (`[read]` at `46b0c284`)
- **Scenario:** Men on a deck that drops away (plunging faster than `g = 9.81 m/s²` into a wave trough, or sudden drop).
- **Proof:**
  - `slip()` (`:872-876`) puts downward mismatch `slip.y.min(0.0)` into horizontal friction limits `SLIP = 1.5 m/s` (`:47`) and `GRIP = 10.0 m/s²` (`:45`), giving feet downward tensile adhesion.
  - Because `GRIP = 10.0 > GRAVITY = 9.81`, on a deck accelerating down at `-10.0 m/s²`, `follow()` (`:879-882`) pulls `carried.y` down at `10.0 m/s²`, keeping `slip.y == 0` forever — `keep_footing()` (`:857-863`) **never detaches**.
  - At `a_y = -15.0 m/s²` (1.53g), `|slip.y|` grows at `(15 - 10)·DT = 0.0833 m/s` per tick, so `keep_footing()` stays `Some` for **18 ticks (0.30 s)**, teleporting feet down onto the deck via `footing.feet()` (`:475`) + `set_position()` (`:531`). On tick 18, `moved.y = -4.5 m/s` overwrites `self.velocity.y` (`:579`, vs `-2.94 m/s` free fall), flinging them downward on release. A sudden `-1.4 m/s` step drop (`< SLIP`) teleports them down at `84 m/s²` (8.6g) on tick 1.
- **Certainty:** `Certain`
- **Fix:** Apply `GRIP`/`SLIP` horizontally only; detach immediately (`keep_footing` returns `None`) when `ground.y < carried.y - GRAVITY * DT`.

### 2. Buoyancy columns snap discontinuously 0% ↔ 100% at 90° roll (beam ends)
- **Where:** `crates/eng-ocean/src/buoyancy.rs:27-48, 54-62` (`[read]` at `46b0c284`)
- **Scenario:** A ship that rolls right over (crossing 90° heel).
- **Proof:**
  - `buoyancy()` treats each `FloatColumn` as a zero-width 1D segment `[bottom, top]` (`:28-29`), despite `wet_part`'s comment claiming *"so a capsized hull works too"* (`:53`).
  - At 90° roll (`rotation * Y` horizontal), `bottom.y == top.y`. On flat water (`height = 0`), moving `y = +1 mm` → `-1 mm` flips `wet_part()` (`:56-60`) as a Heaviside step from `None` (`share = 0.0`) to `Some((0.0, 1.0))` (`share = 1.0`).
  - On a 5×12 box hull (`HullFloat::box_columns`, 3,500 t, `height = 9 m`, `area = 13.07 m²`), all 12 centerline columns share the same `y`: a 2 mm heave snaps **1,411 m³ = 14.2 MN** (41% of ship weight) and full row drag on/off in one `1/60 s` step, driving violent heave/roll chatter.
- **Certainty:** `Certain`
- **Fix:** Project cross-section width `w = area.sqrt()` onto vertical (`±0.5 * w * (1 - up_y²).sqrt()`), or integrate sub-spheres/voxels so submerged fraction is continuous through 90°.

### 3. Capsizing ships lock fallen crew at 34.4° lean, whip capsules 68.8° at 180°, and flip player yaw 180° at 90°
- **Where:** `crates/eng-physics/src/character.rs:284-305`, `crates/eng-sim/src/facing.rs:29-46`, `crates/eng-sim/src/players.rs:88, 102-107` (`[read]` at `46b0c284`)
- **Scenario:** A ship that rolls right over (90°/180° capsize) with crew/players aboard or overboard.
- **Proof:**
  - **Stuck lean & 180° whip (`character.rs:284-305`):** `board()` clears `self.hull` only on `Layer::World`. At sea, an overboard sailor keeps `self.hull = Some(ship)` forever, tilting their capsule 34.4° (`MAX_LEAN = 0.6 rad`) toward the distant hull. As `mast = rotation * Y` crosses `-Y` (179.9° → 180.0° → 180.1° about `Z`), `Y × mast` crosses `ZERO`, so `.normalize_or(DVec3::X)` (`:301`) snaps `up` from `-34.4°` (`Z`) → `34.4°` (`X`) → `+34.4°` (`Z`) — **68.8° in 2 ticks**.
  - **180° yaw/control flip (`facing.rs:43`, `players.rs:88, 104-105`):** `Facing::step` projects `turned * local` onto XZ via `level()`. Facing abeam (`local = +X`), rolling 89° → 91° flips `(cos 89°, sin 89°, 0)` → `(cos 91°, sin 91°, 0)`, reversing `self.way` **180° in one tick**. Because `turn_along()` passes `ground.or(last)`, an overboard player's camera yaw and WASD basis (`players.rs:88`) stays locked to the hull and inverts 180° at 90°.
- **Certainty:** `Certain`
- **Fix:** Clear `self.hull` and `player.ahead`'s `on` when ungrounded/capsized (blend `up` to `DVec3::Y` past `MAX_LEAN`); rotate `Facing` by world-Y yaw delta instead of projecting a hull-local vector.

### 4. Water inside a hull: `float_objects` ignores `interior_mask`, and `splash` checks `dry` at exterior wave height
- **Where:** `crates/eng-sim/src/sim.rs:362-396, 486-502`, `crates/eng-sim/src/splash.rs:82-92` (`[read]` at `46b0c284`)
- **Scenario:** Water inside a hull (buoyant cargo/boats below waterline in a dry hold; crew/props below high wave crests).
- **Proof:**
  - `find_splashes()` (`sim.rs:489-502`) masks dry holds via `interior_mask`, but `float_objects()` (`sim.rs:362-396`) never checks `self.holds`. Any dynamic object with `float: Some(...)` (stowed boat, buoyant barrel) inside a dry hold below `sea.height` receives full ocean buoyancy and wave drag, slamming into the deckhead.
  - `Meeting::step()` (`splash.rs:89`) queries `(water.dry)(center.with_y(sea.height))` instead of the object's position. For a sailor/crate in a dry hold (`center.y = -2 m`) when a crest rises above `interior_mask` (`sea.height = +2.5 m > +1.5 m`), `center.with_y(+2.5)` is in open air *outside* `interior_mask`, so `dry` returns `false` while `clear < 0` — emitting a **phantom splash inside the dry hold** on any downward velocity `> 0.5 m/s`. *(Separately, `buoyancy.rs` has no swamping/flooding model: all `FloatColumn`s are sealed.)*
- **Certainty:** `Certain`
- **Fix:** Skip buoyancy on columns inside another object's `interior_mask`; in `splash.rs:89`, test `(water.dry)(center)` (or `lowest`) instead of `center.with_y(sea.height)`.

### 5. Unbounded explicit drag in `buoyancy` and `Sails` explodes via sign-flipping instability (`1 - c·dt < -1`)
- **Where:** `crates/eng-ocean/src/buoyancy.rs:47`, `crates/eng-sim/src/sim.rs:350-355`, `crates/eng-sim/src/load.rs:217-223, 246`, `crates/eng-assets/src/check.rs:171-173` (`[read]` at `46b0c284`)
- **Scenario:** Large effective damping step (`c·DT ≥ 2` at fixed `DT = 1/60`, or larger `DT`).
- **Proof:**
  - `buoyancy()` (`:47`) adds unclamped explicit drag `-slip * drag_coeff * mass_share * ...`. Fully wet, velocity scales by `1 - drag_coeff·DT` linearly and `1 - drag_coeff·(Σ r_i² / N)·(m / I)·DT` angularly.
  - Neither `load.rs:246` nor `eng-assets/src/check.rs:172` caps drag: any value `≥ 2/DT = 120 s⁻¹` (or `≥ 60 s⁻¹` in rotation when `m·r²/I = 2`) makes `|1 - c·DT| ≥ 1`, flipping velocity sign with growing amplitude each tick until Jolt rejects the load or explodes. `Sails` (`sim.rs:350-355`) adds similarly unbounded explicit torque `-ρ_air·C_d·wind·area·r²·ω` (`load.rs:217-223`).
- **Certainty:** `Certain`
- **Fix:** Use exponential damping `(1 - exp(-c·DT)) / DT` (or cap drag at `slip·mass_share / DT`) and bound drag/sail values in validation.

### 6. Cross-machine determinism leaks: system `libm` trig in hot loops (plus `glam` & `oxijolt` features)
- **Where:** `Cargo.toml:33, 42`, `crates/eng-sim/src/sim.rs:343`, `crates/eng-physics/src/character.rs:297`, `crates/eng-physics/src/world.rs:203, 298`, `crates/eng-ocean/src/gerstner.rs:10, 181, 204, 271, 292` (`[read]` at `46b0c284`)
- **Scenario:** Two computers with the same start disagreeing (Linux glibc vs macOS libSystem vs Windows; Intel vs AMD vs ARM64).
- **Proof:**
  - `sim.rs:343` calls system `f64::atan2` inside the helm force applied every tick.
  - `Cargo.toml:33` omits `"libm"` on `glam`; verified in `glam-0.33.12/src/f64/math.rs:128-239`, `DVec3::angle_between` (`character.rs:297`, 5 lines above `:302`'s *"Not the system's own sine"* comment!), `DQuat::from_scaled_axis` (`world.rs:203`), and `DQuat::angle_between` (`world.rs:298`) call platform C `f64::acos`/`f64::sin_cos`.
  - Hand-authored `SeaState::waves` (`gerstner.rs:10, 181, 204, 271, 292`) calls system `f64::sin_cos`, `f64::hypot`, and `f64::exp`; `Cargo.toml:42` omits `oxijolt/cross-platform-deterministic` (deferred by `ADR-010`; `rcpss`/`rsqrtss` differs across Intel/AMD/ARM64 per `exact.rs:27`).
- **Certainty:** `Certain`
- **Fix:** Enable `glam`'s `"libm"` feature, switch `sim.rs:343` to `libm::atan2` and `character.rs:297` to `mast.y >= COS_MAX_LEAN`, migrate `gerstner.rs` to `libm::*`, and enable `oxijolt/cross-platform-deterministic` for lockstep.

---

### Verified clean
- **50 km from origin:** `oxijolt` enables `double-precision` (`MAX_POSITION = 1e7 m`), `eng-physics` passes `RVec3` (`f64`) and subtracts origins in `f64` before `f32` casts (`sim.rs:498`), and `eng-ocean`/`eng-env` keep `(x, z)` and phases in `f64`/`i64`.
- **`eng-env` & `eng-core`:** Pure `libm`/IEEE-754 math; safe at negative/huge `t`, calm wind, and 100 km.
- **`eng-ocean` wave signs & threading:** Froude-Krylov `wave_pressure` signs match across `gerstner.rs`, `many.rs`, `chop.rs`, `buoyancy.rs`; `Chop::points(t)` `RwLock` cache and `float_objects` per-hull buffers keep force order deterministic.
- **`eng-physics` same-machine determinism, ladders & `DT`:** `Contacts::update` `HashMap`/`HashSet` loops are order-independent and sorted by `(BodyId, BodyId)`; `solid_shape` 1-child compound uses 0 sub-shape bits (`u32::MAX`, verified in `vendor/oxijolt/src/shape/compound.rs:25`); `Rail::new` detaches climbers cleanly on capsize; `World::step` hardcodes `DT = 1/60` (no `dt = 0` division paths).
