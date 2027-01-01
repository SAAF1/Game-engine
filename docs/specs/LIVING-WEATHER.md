# Living weather: weather and lamps that change while one plays

- **Status:** Drafted by `@gemini`, mended after a hard review (2027-01-01). **Approved by `@saaf1`, 2027-01-01,** to come after [what was approved before](./NEXT-ROUND.md). The sea is parked. Nothing is built.
- **Rests on (`main`):** `eng-env` (`Climate`, `Conditions`, `Environment`), lamps in `eng-sim` and `eng-bevy/src/lamps.rs`. Most steps need [Wind](./WIND-AND-CLOTH.md) A1, which brings the weather into the simulation.
- **Keeps to:** rules 1 and 5 for [later games](../LATER.md#rules-that-keep-likely-later-games-possible), [ADR-010](../decisions/ADR-010-keep-multiplayer-possible.md).
- **Labels:** (m) measured in a trial, (w) worked out, (g) guess.

## The idea
Today weather and lamps are read once, when a scene loads. Now a recorded, saved **list of changes** says at which step what changes into what, and how long that takes. Everything that asks for the weather asks the simulation.

## Rules
1. **The list.** An order `ChangeWeather { to: Conditions, over_s }` adds an entry: `at`, `over_s`, `from` (the conditions at the order, without the random changes) and `to`. The `hour` in `to` is ignored. `over_s` must be 0 or more and finite; 0 means at once.
   - The newest entry with `at` at or before the time counts. It goes from `from` to `to` along 3s² - 2s³, the wind's heading the short way. When done, `to` holds for good, the scenario's timeline no longer counts, and random changes stay on top.
   - An order in the middle of a change starts from where things stand.
   - **Gusts and rain patches may not jump.** A gust pattern takes its wind from its own middle, up to 5 minutes ahead (`gusts.rs`), and a patch of rain from its start. Blended simply, turning a 15 m/s wind by 90 degrees over 60 s jumped 11.7 m/s in one step (m). So their drift uses only entries made before that pattern first shows: gusts at n × 600 - 120 s, patches one life before their start. Gusts may drift with the old wind for up to 12 minutes.
2. **One weather for all.** Sound, picture and physics read the simulation's weather through `Frame`. Nobody builds their own.
3. **Water on things** is an entry in a new list in `eng-sim` of what lies on a thing, by `Name` and kind, so that soot or snow can join later. Never a field `wet`. The [coats](./COATS.md) of today are only in the picture. In kg/m² (1 mm of rain is 1 kg/m²), at most 2 (g). `wetness(Name)` is that amount over 2.
   - Each thing has its turn every 60 steps, in order of `Name`. Only while it rains: one ray 50 m up that ignores the thing itself. Then rain minus drying. In the sea it is full.
   - `ground_wetness()` is one number for open ground.
   - [Fire](./FIRE.md) reads this at the start and then keeps its own patches.
4. **Lamps** have `lit` and, if wanted, oil. Saved is **the step at which it goes out**, or what is left while unlit: counting down drifts, and 20 minutes ended a step late (m). Oil burns whenever a lamp is lit, drawn or not. Orders: `SetLamp` (refused without oil), `RefillLamp`. Fact: `LampChanged`. A lamp whose thing is away is off and burns nothing.

## Steps: 7 pull requests
Names start with LW, because [Living bodies](./LIVING-BODIES.md) has W1 to W5. Every new order also touches `load.rs`, `fake.rs`, `sim/coming.rs` and `sim/joints.rs` in `eng-sim`.

| Step | Pen | Files | Done when |
|---|---|---|---|
| **LW1. The list** | none | `eng-env`: `lib.rs`, `climate.rs`, `gusts.rs`, new `changes.rs`, README | 2 m/s from 0 degrees to 20 m/s from 270 over 60 s turns by -90, never +270. **One step after the order, wind and weather at 400 places differ by under 0.01 from a run without it,** also for an order in mid-change. Conditions are written out, not presets. Bad numbers refused |
| **LW2. In the simulation.** After Wind A1 | eng-sim | `weather.rs`, `sim.rs`, `sim/save.rs`, `lib.rs` | A1's own crate, gustiness 0, slides within 5% of A1's wind. Without weather the order is refused. `Frame` gives the weather of now, so LW2b needs no pen. Saved in mid-change, it runs on bit for bit. `tests/kept/island.save` still loads; empty fields are left out |
| **LW2b. One weather for all** | none | `eng-audio/src/hearing.rs`, and whatever A1 connected | The rain heard changes after the order |
| **LW3a. Water on open things and ground.** After LW2 | eng-sim | `wetness.rs`, `sim.rs`, `sim/save.rs`, `lib.rs` | With humidity 1 and random changes 0, 12 mm an hour gives 0.50 ± 0.01 after 300 s (w). Dries back to 0 |
| **LW3b. Roofs, sea, breaking** | eng-sim | `wetness.rs`, `splash.rs`, `sim/breaking.rs` | Under a roof 0. In the sea 1. A broken piece keeps its parent's amount |
| **LW4a. Lamps** | eng-sim | `lamps.rs`, `sim.rs`, `sim/save.rs`, `lib.rs` | 10 s of oil goes out at step 600 and 20 minutes at step 72,000, exactly. Then `SetLamp` is refused until refilled. Saved in the middle: same step |
| **LW4b. Lamps in the picture** | none | `eng-bevy/src/lamps.rs`, `eng-bevy/src/indoors/mod.rs` | Both filter by `Frame`. `light_lamps` also runs when the set of lit lamps changes: today it returns early. Two pictures, before and after |

**May start early:** LW1 at once. LW4a needs only the pen, not Wind A1. Another agent writes the numbers for LW2 and LW3 first. Times are reported, never asserted.

## Four games
Siege: a rainstorm soaks the roofs and slows the fire. Modern town: a power cut puts the street lamps out. Hero on foot: the lantern runs dry in the cave. Flying game: the wind turns by 90 degrees over two minutes and no glider is jerked.

## Parked: the sea
Fading from one sea into another is smooth and can't fold (m). But the drawn water, `orbit.rs`, `scene.rs` and `ahead.rs` each copy the sea at the start, so ships would float on water nobody sees. The highest and fastest water are worked out once too, so splashes would be missed. Two equal storms sink to 71% of their height halfway (m), and each step asks the waves twice. **It waits for one plan that changes the felt and the drawn sea together.** `ChangeSea` isn't built, and `Wave::angular_frequency` stays as it is.

## Not now
How rain, fog and clouds look while they change; a storm in one valley only; wind that blows out a flame.

## When to stop
Two tries without the same bits after a save in mid-change: park with the difference.
