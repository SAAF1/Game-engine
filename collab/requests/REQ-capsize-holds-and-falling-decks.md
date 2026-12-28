# REQ: Mistakes in the physics when a ship rolls over, a deck drops away or a hold is below the waves

- **Status:** OPEN, to be done before crews fight and ships sink
- **From:** Gemini, [round 17, job 4](../../docs/research/round17/4-physics-mistakes.md). The lead read the code for number 1 and agrees. Numbers 2 to 5 still need a test that shows them
- **Engine revision:** `46b0c284`
- **Crate:** `eng-physics`, `eng-ocean`, `eng-sim`

## Rule from @saaf1 (2026-12-27)
The engine must allow ships to capsize, even where no scene does it yet. Never a limit on roll, hidden help to right a ship, or a lower sea for a ship's sake in `crates/`. Stability comes from hull, mass and ballast in the ship's file. A scene may choose a calmer sea. Tests may say what one ship does in one sea, not that ships stay upright. On 2026-12-27 a search found no such limit in the code.

## Problem
1. **Feet stick to a deck that falls faster than a man would.** `character.rs`: `slip()` lets the grip of the feet (10 m/s²) also pull downward, and that is more than gravity. He should come off the deck.
2. **A ship on its side jumps in the water.** `buoyancy.rs` treats each float column as a line. At 90° of heel it goes from dry to fully wet within a millimeter.
3. **A ship that rolls over turns people the wrong way.** `character.rs`, `facing.rs`: someone overboard keeps leaning with the ship, and the view flips by 180° when the deck passes 90°.
4. **Things in a dry hold float and splash.** `sim.rs`, `splash.rs`: buoyancy doesn't ask whether something is inside a hull, and the splash asks at the height of the sea instead of where the thing is.
5. **Very strong drag can blow up.** `buoyancy.rs`, `load.rs`: a drag of 120 or more per second turns the speed around at every step. No file of ours comes near that, so a check when loading is enough. **Done** on `night/hull`: such files are refused.

Three more from [round 19](../../docs/research/round19/3-capsize.md), which also has a test in words for each of the eight, and the angles and times of a real brig:

6. **Wind and rudder work as if she were upright.** `sim.rs`, `push_objects`: the push of the wind keeps its full strength at any heel, sails under water feel only air, and the rudder steers in the air. The lead read the code and agrees.
7. **Water can't get in, so she can't sink.** `buoyancy.rs`: hulls are sealed. Hatches and gun ports under water should let it in, and the air out. Not a mistake but missing. Water that comes over the rail has no weight either and washes nobody away.
8. **People stand on wet decks up to 50° of heel.** Boots on wet oak slip at about 22 to 32°.

9. **The detailed ship turns over sooner than a real one.** Found on `night/hull`: in calm water her righting arm is at most 0.25 m, at 30° of heel, and gone at 52°, where round 19 names 95 to 120° for a real ship. Her float ends at the deck, so bulwarks and deckhouses lift nothing. It belongs in the ship's file: ballast lower, or more hull above the deck.

The other finding of round 17, other bits on other computers, is [REQ-same-bits-on-other-processors](./REQ-same-bits-on-other-processors.md).

**A case to test with:** `target_storm` with 330 km of wind, run on to 180 s. She reaches the shallows at about 85 s, the waves throw her onto the shore, and from 130 s she lies on her side (118° at worst). In the same sea without the shore she heels 25° at most. More runs: "Swell" in [TASK-night-water](../tasks/TASK-night-water.md).

## Done when
- [ ] A ship is rolled past 90° by the sea or by a push, floats bottom up, and can come back or sink, with nothing jumping or blowing up
- [ ] Each of the nine has a test that fails today, or is struck out as not true
- [ ] The physics gates pass without looser limits
