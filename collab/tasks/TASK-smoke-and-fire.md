# TASK: gun flash, smoke and fire

- **Status:** Stopped. **The [plan of round 26](../../docs/research/round26/3-plan.md) replaces what is said here on air, drawing and steps**, once `@saaf1` has said yes. Started 2026-12-28. `@saaf1`: the water is good enough, "I really just want to move on to like cannon, smoke, and fire."
- **Branch:** `night/smoke`, from `claude/relaxed-mccarthy-flg182`. Owner of the plan: the lead session. Part of [Milestone 5](../../docs/specs/OUTLINE-M4-M6.md).

## Goal of the first round
One ship fires one broadside, gun after gun. In the picture: a tongue of fire at each muzzle for a blink, thick white smoke that rolls out, is lit orange from inside by the flash and by the sun from outside, leaves the gun, drifts with the wind, thins into a grey veil and is gone after about 90 s. The flash lights the ship's side, the sails, the sea and the men.

What it should look like, invented pictures on branch `gemini/pictures`, `docs/research/pictures/`: `b/01-gunsmoke-*.jpg` (0.1 s to 90 s of one gun) and `e/01-broadside-line.jpg`, `e/02-smoke-bank-flash.jpg` (a battle). Put ours beside them.

## Smoke is carried by air that is really computed
Changed 2026-12-28, after the first picture. The first plan played stored pictures of smoke on cards and remembered nothing. `@saaf1` asked whether that repeats the fake effects that failed with the water, and whether particles moved by physics, grouping and ungrouping, can be cheap enough. The lead agreed and stopped it. Commit a5d82af0 on `night/smoke` holds that version, only to compare with.

**One system with two halves that need each other:**

- **The air:** a box of cells (start with 128 × 64 × 128 of 0.4 m) on the graphics card. Air has speed and heat, is pushed by the blast, rises when hot, goes with the wind of `eng-env` at the box's edges, can't be squeezed (pressure, solved coarse to fine) and can't pass through the ship or the sea. A moving ship drags it along. What swirls smaller than a cell is lost by such a box, so carry its strength along as one more number and give it back as small swirls to what the air carries.
- **The smoke:** many small pieces (start with 60,000), each with an amount of smoke, a heat and a size that grows as it mixes. The air carries them. They push back through heat and speed. No piece ever follows a path written by us.
- **Grouping:** near the eye and young, pieces are small and many. Old and thin ones join into fewer, larger ones, at last into the cells themselves, with the total amount kept. A second box of the same kind with cells four times as large comes only after the first one looks right.
- **Fire is the same pieces while they are hot.** They glow by their heat, so the tongue, its rim and its end follow from cooling. No picture of a flame.
- **Drawing:** pieces are summed into cells of smoke, light is swept through them once from the sun and once for the sky, and the eye steps through them at half size or less (the half-size picture and its joining stay). So the shade inside, smoke on smoke and light on it are one calculation. Fine ragged edges come from the pieces near the eye, not from one pattern laid over everything.
- **A source gives plain inputs:** where, which way, how much, how fast, how hot, how long, what color, how wide. The event `Smoke` and the list `Smokes` stay. A gun, a chimney, a burning sail, dust: other numbers. No word of guns in `crates/`.
- **A flash** is our own number from the hot pieces of a source (at most 16), **not a Bevy lamp:** one lamp makes every unseen man move again (`place_things` in `scene.rs`).
- **The air can be swapped.** Pieces, light and drawing ask only how the air moves at a place, how hot it is and whether something solid is there. [Round 26](../../docs/research/round26/1-own-ideas.md) looks for better ways to answer that, and for recipes that make any explosion.
- **Fixed steps**, so that a scenario gives the same picture each time however many pictures are drawn. Nothing in the simulation reads it back yet. Keep that possible: smoke that hides ships from a gunner, hot air that fills a sail.

**What is not computed, and we say so:** gas leaves a gun at hundreds of metres a second, far too fast for such cells. For about the first tenth of a second the source feeds the box what a known law for a turbulent jet gives a few widths ahead of the muzzle. From there on it is the air.

**Why this isn't the water again:** water needs a sharp skin a few centimetres thin, which cells of 20 cm can't hold. Smoke has no skin. Its likely faults are other ones: blurred, or too slow. So both are tried first.

## Budget
At most 3 ms of the Mac's card at 2560×1440 on `Medium` while a broadside smokes, from outside and from inside the cloud, spread evenly over the pictures so that it doesn't stutter, and nothing when nothing smokes. Nobody has measured it yet. Add a part to `--mac-test` that tells air, pieces, light and drawing apart.

## Steps
1. **Trial, the smallest that can fail:** one gun, wind, sea and ship as solid things, air and pieces, plain light. Pictures at 0.1, 0.3, 1, 3 and 10 s beside `b/01-gunsmoke-*.jpg`, and a short film. **Stop and send it.**
2. The same on the Mac: the milliseconds of each part, and pictures.
3. **Lead and `@saaf1` decide here.** Better than a5d82af0 and affordable: go on. Otherwise stop, before anything is built on it.
4. Fire, flash on ship, sails, sea and men, the whole broadside, smoke drawn through sails and rigging. Then grouping, the large box and four ships.

## Rules for this round
- Usage is short. Read only what you touch: `water/beads/` (`engine.rs`, `hand.rs`, `drawer.rs`: fixed steps on the card, inside the scene), `cinema/rain.rs` and `rain.wesl` (a half-size picture and how it is joined), `cinema/join.rs`, `eng-sim/src/lib.rs` and `load.rs` (events). No agents of your own, no research round.
- Record the stored pictures in `assets/CREDITS.md` before copying them in. Only the ones you use.
- Fast tests for the event and for the list. `cargo xtask check` before you hand over, not after each step.
- Risks on the Mac that Linux hides: `pow` of a negative number, `smoothstep` of no width, 0/0, `discard`. Linux in turn crashes on loops that are left early with 4 samples.
