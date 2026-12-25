# TASK-L5: Bounced light, the trial

- **Status:** IN PROGRESS
- **Owner:** Render lane, branch `m2/l5-light-trial`. No PR until the coordinator has seen the pictures
- **Question:** do fixed probes that travel with the ship look right on a moving, rolling ship, below deck, and with sails as moving blockers?

## How it works
`crates/eng-light` finds once what every half metre around the ship can see: which sky, and which patches of the ship. Each frame it lights those patches with the sun, sky and sails and fills Bevy's own irradiance volume, which is a child of the ship. A second, huge volume holds the plain sky for everything else.

## Try it
`npm run detailed-ship` in `tools/cooker`, then `ENG_BOUNCE=1 cargo xtask shot scenarios/l5.scenario.ron --camera b_deck` (or `hold`).
Numbers against an exact path tracer: `cargo run --release -p eng-light --bin light-trial -- out/detailed_ship/detailed_ship.glb --sky assets/skies/low_sun.reflections.ktx2`

## Where it stands
Numbers are good on deck (typically 10% off, today 22 to 35%) and usable below deck (29%). Next: pictures in three lights, sails that turn, how it breaks, and the yes or no.
