# TASK: gun flash, smoke and fire

- **Status:** Started 2026-12-28. `@saaf1`: the water is good enough, "I really just want to move on to like cannon, smoke, and fire."
- **Branch:** `night/smoke`, from `claude/relaxed-mccarthy-flg182`. Owner of the plan: the lead session. Part of [Milestone 5](../../docs/specs/OUTLINE-M4-M6.md).

## Goal of the first round
One ship fires one broadside, gun after gun. In the picture: a tongue of fire at each muzzle for a blink, thick white smoke that rolls out, is lit orange from inside by the flash and by the sun from outside, leaves the gun, drifts with the wind, thins into a grey veil and is gone after about 90 s. The flash lights the ship's side, the sails, the sea and the men.

What it should look like, invented pictures on branch `gemini/pictures`, `docs/research/pictures/`: `b/01-gunsmoke-*.jpg` (0.1 s to 90 s of one gun) and `e/01-broadside-line.jpg`, `e/02-smoke-bank-flash.jpg` (a battle). Put ours beside them.

## One thing, not three
The [design we had](../../docs/research/round19/2-smoke.md) hands smoke from puffs to a map to a box of haze. Three systems with seams between them is what went wrong with [the water on deck](../../docs/specs/ONE-WATER.md). So start with **one: puffs**, from birth to the last veil. Add a second only if a number from the Mac or a picture shows that puffs can't do it, and ask the lead first.

- **A source gives plain inputs:** where, which way, how much, how fast, how hot, how long, what color, how wide. A gun, a chimney, a burning sail, dust and a whale's breath are all the same thing with other numbers. No word of guns in `crates/`. In a scenario it is an event tied to an object, like `Launch`; in code, a list by the name of its source, like `Tossed` in `water/splash.rs`.
- **Nothing is remembered between pictures.** Where each puff is, how large and how thin follows from its source, the wind and the time, as with `Tossed`. A replay and a jump in time look the same.
- **Look of a puff:** the stored pictures lit from six sides, `f/smoke-64-*.png` (64 steps) and `f/gunfire-16-*.png` (fire and first smoke, 16 steps). `f/proof-*.jpg` show them. Blend between steps, turn and mirror them, so that no two are alike. They thin out by age, because their last step isn't empty.
- **Light:** the sun or moon, the sky, and a short list of flashes (at most 16, ranked by how much they do on screen). A flash is our own number, **not a Bevy lamp:** one lamp makes every unseen man move again (`place_things` in `scene.rs`). Surfaces, sails, skin and the sea read the same list; nothing in the list costs next to nothing. Smoke in the shade of other smoke is darker on that side, or a broadside looks like cotton wool.
- **Drawing:** at half the size of the scene's picture, like the rain, joined back with sharp edges at masts and ropes. Soft where a puff meets something solid, and near the eye. Work for each pixel has a limit, so that standing inside the cloud can't stop the picture. Ships fight at 100 to 1,000 m: far puffs stay, with less work each.
- **Later, only keep it possible:** things that burn for minutes (fire is the same puff, hot for longer), rain that washes smoke down, smoke that hides men and ships from the simulation, sound, rings on the water from the blast.

## Budget
At most 1.5 ms of the Mac's card at 2560×1440 on `Medium`, from outside and from inside the cloud, and nothing measurable when nothing smokes. Add a part to `--mac-test` that tells it with and without.

## Steps
1. The event, the list and puffs with the stored pictures, lit by sun and sky. A scene `broadside.scenario.ron`: the detailed ship, ten guns or so, 0.2 to 0.5 s apart, breeze, low sun; cameras beside the muzzles, 150 m off, 500 m off, on deck, inside the smoke. **Push a first picture as soon as there is one, even if it is ugly.**
2. The flash: fire at the muzzle, light inside the smoke and on ship, sails, sea and men.
3. Drift, thinning, shade of smoke on smoke, joining at ropes. Pictures at 0.1, 0.3, 1, 3, 10, 30 and 90 s beside the invented ones.
4. Measured on the Mac. Then four ships.

## Rules for this round
- Usage is short. Read only what you touch: `water/splash.rs` (a list without memory), `cinema/rain.rs` and `rain.wesl` (a half-size picture and how it is joined), `cinema/join.rs`, `eng-sim/src/lib.rs` and `load.rs` (events). No agents of your own, no research round.
- Record the stored pictures in `assets/CREDITS.md` before copying them in. Only the ones you use.
- Fast tests for the event and for the list. `cargo xtask check` before you hand over, not after each step.
- Risks on the Mac that Linux hides: `pow` of a negative number, `smoothstep` of no width, 0/0, `discard`. Linux in turn crashes on loops that are left early with 4 samples.
