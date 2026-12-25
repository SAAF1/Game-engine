# TASK-L5: Bounced light, the trial

- **Status:** IN PROGRESS
- **Owner:** Render lane, branch `m2/l5-light-trial`. No PR until the coordinator has seen the pictures
- **Question:** do fixed probes that travel with the ship look right on a moving, rolling ship, below deck, and with sails as moving blockers?

## How it works
`crates/eng-light` finds once what every half metre around the ship can see: which sky, and which patches of the ship. Each frame it lights those patches with the sun, sky and sails and fills Bevy's own irradiance volume, which is a child of the ship. A second, huge volume holds the plain sky for everything else.

## Try it
`npm run detailed-ship` in `tools/cooker`, then `ENG_BOUNCE=1 cargo xtask shot scenarios/l5.scenario.ron --camera b_deck` (or `hold`).
Numbers against an exact path tracer: `cargo run --release -p eng-light --bin light-trial -- out/detailed_ship/detailed_ship.glb --sky assets/skies/low_sun.reflections.ktx2`

## Measured, 25 December
Light on surfaces against an exact path tracer, in low sun. "Typical" is the middle error in % of the part's mean light.

| | On deck | Below deck | Under the hatch |
|---|---|---|---|
| Today, sun abeam to heeled 20 degrees | 27 to 56% | about 60 times too bright | |
| Bounced light, same cases | 13 to 19% | 15 to 25%, but the worst tenth leaks: 3 to 4 times | 3 to 4% |
| Sails left out of the light | 16% | 22% | 4% |
| Hatch opened after baking it closed | 14% | | 98% too dark |

Baked in 9 to 18 s on 4 cores. The texture is 1.1 MB, the baked data 46 MB unpacked. Three texture reads per pixel, plus three for the plain sky where both volumes reach. Relighting takes 50 to 130 ms on one busy test machine with 4 cores, each frame: too slow as it is.

## Where it stands, 14:10 UTC
Pictures of view B and of the hold in low sun, noon and overcast are being drawn, with and without (`out` folder only). Next: look at them, put them on `m1/evidence` in `render/l5/`, write the yes or no, send it to the coordinator. The hold is drawn with `--look assets/looks/hold.look.ron`, which exposes for eyes used to the dark.
