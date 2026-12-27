# REQ: Mistakes in the physics when a ship rolls over, a deck drops away or a hold is below the waves

- **Status:** OPEN, to be done before crews fight and ships sink
- **From:** Gemini, [round 17, job 4](../../docs/research/round17/4-physics-mistakes.md). The lead read the code for number 1 and agrees. Numbers 2 to 5 still need a test that shows them
- **Engine revision:** `46b0c284`
- **Crate:** `eng-physics`, `eng-ocean`, `eng-sim`

## Problem
1. **Feet stick to a deck that falls faster than a man would.** `character.rs`: `slip()` lets the grip of the feet (10 m/s²) also pull downward, and that is more than gravity. He should come off the deck.
2. **A ship on its side jumps in the water.** `buoyancy.rs` treats each float column as a line. At 90° of heel it goes from dry to fully wet within a millimeter.
3. **A ship that rolls over turns people the wrong way.** `character.rs`, `facing.rs`: someone overboard keeps leaning with the ship, and the view flips by 180° when the deck passes 90°.
4. **Things in a dry hold float and splash.** `sim.rs`, `splash.rs`: buoyancy doesn't ask whether something is inside a hull, and the splash asks at the height of the sea instead of where the thing is.
5. **Very strong drag can blow up.** `buoyancy.rs`, `load.rs`: a drag of 120 or more per second turns the speed around at every step. No file of ours comes near that, so a check when loading is enough.

The sixth finding, other bits on other computers, is [REQ-same-bits-on-other-processors](./REQ-same-bits-on-other-processors.md).

## Done when
- [ ] Each of the five has a test that fails today, or is struck out as not true
- [ ] The physics gates pass without looser limits
