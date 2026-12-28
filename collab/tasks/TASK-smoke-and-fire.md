# TASK: gun flash, smoke and fire

- **Status:** In work, by the lead. Look approved, film and speed next. Started 2026-12-28. `@saaf1`: the water is good enough, "I really just want to move on to like cannon, smoke, and fire."
- **Branch:** `claude/relaxed-mccarthy-flg182`; `night/smoke` is merged. Owner of the plan: the lead session. Part of [Milestone 5](../../docs/specs/OUTLINE-M4-M6.md).

## Goal of the first round
One ship fires one broadside, gun after gun. In the picture: a tongue of fire at each muzzle for a blink, thick white smoke that rolls out, is lit orange from inside by the flash and by the sun from outside, leaves the gun, drifts with the wind, thins into a grey veil and is gone after about 90 s. The flash lights the ship's side, the sails, the sea and the men.

What it should look like, invented pictures on branch `gemini/pictures`, `docs/research/pictures/`: `b/01-gunsmoke-*.jpg` (0.1 s to 90 s of one gun) and `e/01-broadside-line.jpg`, `e/02-smoke-bank-flash.jpg` (a battle). Put ours beside them.

## How, steps and budget
In the [plan of round 26](../../docs/research/round26/3-plan.md): soft puffs from recordings, one form of smoke, 1.5 ms. The plan with computed air that stood here is dropped.

1. Done: one gun by day and at night with a fire behind it. `@saaf1`: looks like smoke.
2. A film of it moving and thinning out, and the time of a full battle on the Mac.
3. Cut puffs if it is too slow.
4. Other recipes, a shadow on ship and sea: later.

## Rules for this round
- Usage is short. Read only what you touch: `water/beads/` (`engine.rs`, `hand.rs`, `drawer.rs`: fixed steps on the card, inside the scene), `cinema/rain.rs` and `rain.wesl` (a half-size picture and how it is joined), `cinema/join.rs`, `eng-sim/src/lib.rs` and `load.rs` (events). No agents of your own, no research round.
- Record the stored pictures in `assets/CREDITS.md` before copying them in. Only the ones you use.
- Fast tests for the event and for the list. `cargo xtask check` before you hand over, not after each step.
- Risks on the Mac that Linux hides: `pow` of a negative number, `smoothstep` of no width, 0/0, `discard`. Linux in turn crashes on loops that are left early with 4 samples.
