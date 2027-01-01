# Living weather: weather, sea and lamps that change while one plays

- **Status:** First draft by `@gemini` (2027-01-01). Not approved. Nothing is built.
- **Rests on (`origin/main`):** `crates/eng-env/src/lib.rs` (`Environment`, `Moment`, `Weather { rain_mm_h, drying_mm_h, visibility_m, temperature_c, humidity }`), `crates/eng-env/src/climate.rs` (`Climate`, `Conditions`), `crates/eng-ocean/src/gerstner.rs` (`Wave::angular_frequency`, `SeaState`, `GerstnerOcean`), `crates/eng-ocean/src/lib.rs` (`WaterSurface`, `WaterSample`, `WaterBelow`), `crates/eng-sim/src/sim.rs:55` (`ocean: Option<Box<dyn WaterSurface>>`), `crates/eng-sim/src/lib.rs:83,131` (`Lamp`), `crates/eng-bevy/src/lamps.rs` (`light_lamps`, `changed::area_changed`).
- **Waits on:** [`WIND-AND-CLOTH.md`](./WIND-AND-CLOTH.md) **A1** (brings `eng-env` into `eng-sim` and asks wind anew each step).
- **Keeps to:** [rule 5](../LATER.md#rules-that-keep-likely-later-games-possible) (saved, recorded list of changes), [ADR-010](../decisions/ADR-010-keep-multiplayer-possible.md), `AGENTS.md` Rule 2 & 3.
- **Not in this plan:** How water, rain, fog, or clouds look on screen (GPU water shader blending and rain/cloud visuals belong to rendering; see *What waits*).

## The idea
Today weather, sea, and lamps are read once when a scene loads. This plan replaces static setup with one **recorded, saved list of changes** in `eng-sim`: each change names its step, what it turns into, and how long the transition takes. Wind, rain, fog, temperature, wetness, lamps, and the simulation sea all move smoothly from recorded orders and replay bit-for-bit.

## Rules
1. **One recorded change log (`WeatherLog`).** A `ChangeWeather { target: Conditions, over_s: f64 }` order appends `(step, target, over_s)` to a saved list. `eng-env` evaluates the base `Climate` timeline, then smoothly blends toward each recorded change using smoothstep $w(s) = 3s^2 - 2s^3$ over `over_s` (must be $\ge 0$ and finite; invalid values are refused). A new change arriving mid-blend starts from the current blended `Conditions` so nothing ever jumps.
2. **Weather fields first.** Wind speed, wind heading (shortest arc), gustiness, cloud cover, `rain_mm_h`, `clear_visibility_m`, `temperature_c`, and `humidity` all transition through the same `Conditions` blend and are queried via `eng-env`'s `Moment` each step.
3. **Wetness as a plain number (`0.0..=1.0`).**
   - Exposed things and a ground wetness value integrate `rain_mm_h` and `drying_mm_h` from `eng-env::Weather`:
     $$\Delta w = \frac{\text{rain\_mm\_h} - \text{drying\_mm\_h}}{3600 \cdot S} \Delta t$$
     with saturation depth $S = 2.0\text{ mm}$ (guess; 10 mm/h rain saturates in 12 min), clamped to `[0, 1]`. Submersion or splash sets `w = 1.0`. Sheltered (roofed) things receive `rain_mm_h = 0` and still dry.
   - Exposed via `wetness(name) -> f64` and `ground_wetness(x, z) -> f64` so people's grip, `FIRE`, and sound can read it without owning weather.
4. **Lamps as live simulation state.** Each `Lamp` gains `lit: bool` (default `true`) and `oil_s: Option<f64>` (`None` = endless). While `lit`, `oil_s` counts down by $\Delta t$ each step; at `0.0`, `lit` becomes `false` and a `LampChanged { name, lit, out_of_oil }` fact is emitted. Orders: `SetLamp { name, lit }` (refused if out of oil) and `RefillLamp { name, oil_s }`. `eng-bevy/src/lamps.rs` reads live `lit` from `Frame` and calls `area_changed` on flip so cached lamp shadows update.
5. **The sea: smooth amplitude cross-fade, never changing `Wave::angular_frequency`.**
   - Changing a wave's `wavelength` or `angular_frequency` while time $t$ runs shifts $\omega(t) t$ by $t\dot{\omega}$, making crests jump or run backwards at large $t$.
   - Instead, `BlendedOcean` in `crates/eng-ocean` holds two immutable `GerstnerOcean` states ($A$ and $B$, both validated with $\text{fold} < 1$) and blends their **outputs** with smoothstep $w(s) = 3s^2 - 2s^3$ over `over_s >= 10.0` s (guess; refused if `< 10.0` unless both seas are identical):
     - Height: $h = (1 - w) h_A + w h_B$.
     - Exact vertical velocity: $v_y = (1 - w) v_{y,A} + w v_{y,B} + \dot{w}(h_B - h_A)$, where $\dot{w} = \frac{6s(1-s)}{\text{over\_s}}$ is $0$ at both ends.
     - Horizontal velocity, `normal` (renormalized), and `WaterBelow` blend with $(1-w, w)$.
   - **Mathematical proof:**
     1. Every wave in $A$ and $B$ keeps its fixed $\omega = \sqrt{gk}$ → **zero backward motion** at any $t$ (even $t = 100{,}000\text{ s}$).
     2. Convex fold bound: $(1 - w)\text{fold}_A + w\,\text{fold}_B < 1$ → **never folds**.
     3. Bounded velocity overshoot: calm → 1 m sine wave ($\lambda = 40\text{ m}$, $c = 7.90\text{ m/s}$) over 60 s has $|\dot{w}(h_B - h_A)| \le \frac{1.5}{60} \cdot 1.0 = 0.025\text{ m/s}$ (0.3% of wave speed).
   - Once $s = 1$, $A$ is dropped and `BlendedOcean` collapses back to a single `GerstnerOcean` (zero lasting cost). A `ChangeSea { sea: SeaState, over_s: f64 }` order records `(step, sea, over_s)` in the save log.

## Come, go, break, and save in the middle
- **Come / go:** a newly born or loaded thing starts at `wetness = 0.0` (or its saved value when brought back from *Away*). A lamp attached to a thing that is removed or put away turns off and stops burning oil while *Away*; bringing it back restores its saved `lit` and `oil_s`.
- **Break:** broken pieces inherit their parent's `wetness`; a lamp mounted on a broken-off piece moves with that piece or extinguishes if its mount is destroyed.
- **Save mid-transition:** `Runner::save` writes the full `WeatherLog`, `SeaLog`, per-thing `wetness`, and per-lamp `(lit, oil_s)` so `Runner::resume` mid-blend matches uninterrupted play bit-for-bit.

## Four other games
- **Siege:** A sudden rainstorm wets wooden roofs and slows fire spread while fog cuts visibility mid-battle.
- **Modern town:** Streetlamps switch off when power fails; rain makes pavement wet for grip and footsteps.
- **Hero on foot:** A lantern runs out of oil after 20 minutes in a cave until refilled; a squall rolls in and clears.
- **Flying game:** Wind shifts heading smoothly by 90° over 2 minutes without snapping a glider's airspeed.

## Steps (6 pull requests; W1 & W4 need zero shared `eng-sim` files)
Shared files needing the pen: `eng-sim/src/{lib.rs, sim.rs, sim/save.rs}`, `eng-bevy/src/lib.rs`.

| Step | Pen? | Files | Lines (g) | Done when |
|---|---|---|---|---|
| **W1. `eng-env` recorded `WeatherLog` blend** | Spare | `crates/eng-env/src/{lib.rs, climate.rs, log.rs}` | ~200 | Smoothstep blend from `calm` (2 m/s, 0°) to `storm` (20 m/s, 270°) over 60 s turns the short way (-90°, never +270°); mid-blend override has < 0.01 m/s step jump; invalid/NaN/negative `over_s` refused |
| **W2. Wire `ChangeWeather` into `eng-sim` & save** *(after WIND A1)* | Pen | `crates/eng-sim/src/{weather.rs, sim.rs, lib.rs, sim/save.rs}` | ~220 | Order changes wind/rain/fog/temp live; 10 kg crate stays still at 5 m/s wind and slides once wind crosses worked-out threshold during a 30 s ramp; save at $t = 15\text{ s}$ + resume matches bit-for-bit |
| **W3. Surface & ground wetness** | Pen | `crates/eng-sim/src/{wetness.rs, sim.rs, sim/save.rs, lib.rs}` | ~200 | Exposed surface in 12 mm/h rain ($S = 2\text{ mm}$) reaches `w = 0.50 ± 0.01` at 300 s (wrong build using unscaled rate hits 1.0 in 1 s); roofed surface stays 0.0; dries back to 0.0 under `drying_mm_h`; broken piece inherits `w`; saves bit-identically |
| **W4. `eng-ocean` `BlendedOcean` (math & physics proof)** | Spare | `crates/eng-ocean/src/{blend.rs, lib.rs}` | ~220 | Calm → 1 m sine ($\lambda = 40\text{ m}$, $T = 5.06\text{ s}$) over 60 s at $t = 10{,}000\text{ s}$: crest travels forward at $7.90 \pm 0.05\text{ m/s}$ (wrong build shifting $\omega$ runs backwards); max $|\Delta h/\Delta t - v_y| < 10^{-3}\text{ m/s}$; `fold < 1` at all $s$; `over_s < 10` refused |
| **W5. Wire `ChangeSea` into `eng-sim` & buoyancy proof** | Pen | `crates/eng-sim/src/{sim.rs, sim/save.rs, lib.rs}` | ~180 | 5,000 kg floating box transitions calm → 1 m swell over 60 s with peak vertical accel < 0.3 m/s² (no jump); `buoyancy` and `flying.rs` sample identical `WaterSurface`; mid-blend save + resume matches bit-for-bit |
| **W6. Live lamps (`lit`, `oil_s`, orders) + `eng-bevy` hook** | Pen | `crates/eng-sim/src/{lamps.rs, sim.rs, sim/save.rs, lib.rs}`, `crates/eng-bevy/src/lamps.rs` | ~240 | Lamp with `oil_s = 10.0` extinguishes at step 600, emits `LampChanged(out_of_oil: true)`, refuses `SetLamp(true)` until `RefillLamp`; `eng-bevy` toggles light & calls `area_changed`; mid-burn save + resume exact |

**Proof rule:** Second agent writes the expected numbers for W2, W3, W4, W5 before the builder starts. Measure step timings in the PR description; never assert times in tests.

## Limits and costs
- **Steady state (no active blend):** 1 `GerstnerOcean`, 1 `Moment` per step — zero extra cost over today.
- **During a sea blend:** 2× `WaterSurface::sample` cost temporarily, collapsing to 1× as soon as `over_s` finishes.
- **Wetness & lamps:** O(active things / lamps), a few floats per entry.

## What waits
- Blending the GPU water shader's wave buffer (`crates/eng-bevy/src/water/sea.rs`) and visual rain/cloud transitions to match `BlendedOcean`.
- Per-tile local weather overrides (e.g., storm in one valley, sun in another).
- Wind blowing out unshielded flames (`FIRE` integration).

## When to stop
- If a `BlendedOcean` transition at $t = 10{,}000\text{ s}$ ever moves crests backwards or spikes hull acceleration: stop and park W4–W5; W1–W3 and W6 still ship cleanly without the sea.
- Two tries fail bit-exact mid-blend save/resume: park with the diff.

## Questions for `@saaf1`
1. **Default saturation depth (`S = 2.0 mm`) & minimum sea transition (`over_s >= 10 s`):** okay as starting defaults? (Default: yes.)
2. **Ship W1–W3 & W6 first if GPU sea-surface visual blending waits for a rendering pass?** (Default: yes — physics sea still blends cleanly in W4–W5.)
