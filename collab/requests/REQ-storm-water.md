# REQ: Water that breaks, splashes and wets things

- **Status:** IN PROGRESS: [`TASK-night-water.md`](../tasks/TASK-night-water.md)
- **From:** `@saaf1`, looking at a storm on a Mac on 2026-12-27, build affb6b4a (branch `claude/relaxed-mccarthy-flg182`)
- **Crate:** `eng-bevy` (`water/`, `surface/`), later the simulation too

## Problem
In `@saaf1`'s words: "waves on land are a F- minus, waves crashing against the hull of the ship are C-, also theres no sea foam, water in general seems not to be textured, boxes falling into water dont even make a splash. Why do the waves in heavy storm have no curl, where it curves in on itself and breaks? The waves dont seem to splash on the ship and make it wet, things are either generated in a state of being wet on game load or never get wet. Water isn't really acting like particles, more like cloth which is moving."

| # | What `@saaf1` sees | Why | Kind |
|---|---|---|---|
| 1 | A solid white wall of water on the beach | From reading, `shore.rs` sets `run_up` to half the open-sea wave height, and `swash` in `water.wesl` adds that at any depth. In a gale that lets metres of water stand where the beach is almost dry. The foam pattern is laid on from above, so it stretches into streaks on the steep face | Bug. Made for a fresh breeze, never looked at in a storm |
| 2 | Crates and cannonballs vanish without a splash | Nothing tells the picture that something hit the water. Only bows and wave crests throw spray | Missing |
| 3 | Waves meet the hull too calmly | Spray comes from the bow alone. The sides and the stern get a wet line and thin foam | Missing |
| 4 | The deck never gets wet from waves | `film.rs` wets the outer planks and the beach, and lets them dry. Deck, sails, people and cargo know only one wetness for the whole scene | Missing |
| 5 | White patches instead of foam, water without fine detail | Foam is a flat pattern without thickness. The small ripples are there but are lost when pictures are smoothed over time (`TASK-L8b-richer-water.md`). `m2/l8d-sharp-water` and `m2/l7e-chop` hold unfinished work on it | Unfinished |
| 6 | No curl | The sea is one height per place, which can't hang over. That also makes it cheap, and lets ships float on exactly what is drawn | By design |
| 7 | Water has no memory | Ripples from a splash, a wake that rocks a boat and foam that drifts need the "layer for disturbed water" in [`OUTLINE-M4-M6.md`](../../docs/specs/OUTLINE-M4-M6.md#4-living-wind-and-sea) | Planned for Milestone 4 |

## Proposed order
1, then 2 to 4 as one piece, then 5. After that, 6 and 7.

- **2 to 4 share one thing:** "something met the water here, this hard, this wide". It throws drops, leaves a ring of foam, and wets what the drops reach.
- **6, only where it shows:** separate curling waves near the camera on beaches. Out at sea most storm waves spill down their front, so foam and spray do more there. The height that ships float on doesn't change.
- **Not proposed:** a sea made of particles. That is far too dear for a whole sea in real time, on any computer. Particles are for spray and splashes.

## Reproduction
`scenarios/live_sunset.scenario.ron` with `wind_speed_10m: 20.0` in its sea, from the camera `shore`. For 2, drop a crate beside the ship.

## Done when
- [ ] 1: a test that water at the edge of the beach never stands higher than a real wave could, at 5, 10 and 20 m/s
- [ ] 2 to 4: a clip of a crate dropped in the sea, a wave against the side, and the deck getting wet and drying
- [ ] 5: before/after pictures from 2 m and 50 m away
- [ ] `@saaf1` grades each one again

## Result
