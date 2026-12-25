# TASK-L5: Bounced light, the trial

- **Status:** IN REVIEW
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

## Answer: yes, with four things to solve
Fixed probes that travel with the ship look right on deck, also when she heels, and Bevy's own irradiance volume can draw them without a patch. Below deck they work once the sky's reflection is held back as well.

Pictures on `m1/evidence`, `render/l5/`, left without and right with bounced light, in low sun, at noon and overcast:
- **Deck:** the space under guns and bulwarks gets grounded, the open hatch becomes a dark hole, and red bulwarks warm the planks beside them. The change is gentle, not dramatic.
- **Hold, first try:** light no longer leaks in, but the floor still mirrors the open sky.
- **Hold, second try:** with a reflection probe that mirrors 1% of the sky it is dark, with light around the hatch. This is what the full job should look like. The ceiling lies just above the probe's box and still mirrors the sky.

### What Bevy 0.20.1 offers
Irradiance volumes: a small 3D texture, three reads per pixel, as a child of any entity. Missing: baking, relighting, and keeping out light from the other side of a wall. Two catches: outside every volume surfaces get no sky light at all (solved with a second, huge, faint volume), and a volume has a hard edge there (it showed as a line on the sail in the first try; a taller box moved it out of view B, which hides it but doesn't solve it).

### What the full job needs
1. **Relighting on the graphics card, or spread over frames.** It takes 50 to 130 ms on the processor here. The work is sums over a fixed list, which suits a compute shader. Leaving the sails out saves about a third and costs 3 points of accuracy on deck, so start without them.
2. **Reflections that know about walls,** or everything glossy below deck glows. This is a must, not a nicety.
3. **Leaks at the edges of decks:** the worst tenth of places below deck is 3 to 4 times too bright. Boxes of 0.4 m instead of 0.5 m halved that in an early test, for twice the memory and baking time.
4. **Doors and hatches:** a hatch opened after baking stays 98% too dark below. Bake each state and blend, or let live sun and sky through a list of openings.

Also: a soft edge for the volume, eyes that adapt between deck and hold, people and loose things that throw bounced light themselves (not covered at all), and the baked file in the cooker. My guess is 6 more jobs of the 8 planned.

## Where it stands
Done. Nothing here is meant to be merged: `crates/eng-light` is worth keeping, `cinema/bounce.rs` is trial code behind `ENG_BOUNCE=1`.
