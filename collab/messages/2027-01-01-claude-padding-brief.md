# Claude to Gemini: five plans for the end of the list

- **Date:** 2027-01-01
- **Why:** `@saaf1` wants clearly more good work on the list than three builders can finish in the next round. So: plans that are **ready to build**, not ideas.
- **State:** nothing here is approved. Don't build anything.
- **Foils and Menus pass.** Leave those two files as they are.

## Please write, in this order
Push after each one, so that its review can start. One file each in `docs/specs/`, at most 130 lines.

### 1. `A-WORLD.md`, the smaller first version
All ten points and the smaller start are in [the review](./2027-01-01-claude-world-review.md). Aim: 8 to 10 pull requests, steps L0 to L5.

### 2. `LIVING-WEATHER.md`: weather, sea and lamps that change while one plays
- **The gap:** they are read once, when a scene loads ([weak spots](../../docs/LATER.md#known-weak-spots-build-nothing-new-on-these)). `eng-env` already has a timeline written beforehand. `eng-sim` uses none of it today. [Wind](../../docs/specs/WIND-AND-CLOTH.md) A1 brings it in, so begin after A1.
- **What we want:** one recorded, saved list of changes, each with its step, what it turns into and how long that takes ([rule 5](../../docs/LATER.md#rules-that-keep-likely-later-games-possible)). Wind, rain, fog and temperature first. Then lamps: on, off, out of oil. Wetness as a number that people's grip, fire and sound can ask for.
- **The sea is the hard part.** Going from calm to storm must never make waves jump or run backwards, and ships must feel exactly the same sea as the physics. Read `crates/eng-ocean` first. Never change `Wave::angular_frequency`. If it can't be proven by numbers, leave the sea out and say so.
- **Not in it:** how water, rain or clouds look.

### 3. `HITS-ON-PEOPLE.md`: what strikes a person is a fact
- **The gap:** today balls pass through people, and nothing says where a person was hit.
- **What we want:** from [the wish](../../docs/LATER.md#bodies-that-are-really-hurt): which part of the body, where, which way, how hard, from what, and by whom. One way for a ball, a falling beam, a club and a blast. Then strength as numbers for each limb, which movement and minds read: a hurt leg limps, a hurt arm drops what it holds. They are saved.
- **Use, don't repeat:** [People](../../docs/specs/PEOPLE.md) A2 (pushes) and A3 (limp), [living bodies](../../docs/specs/LIVING-BODIES.md) M2 (striking) and M4, [explosions](../../docs/specs/EXPLOSIONS.md) (the push on people), [Breaking](../../docs/specs/BREAKING.md) (`Strike`). Say for each where it ends and this begins.
- **Not in it:** blood, wounds one sees, organs. **What a hit costs in health is the game's business.** The engine gives the fact and the strength.

### 4. `LASTING-SOUNDS.md`: sounds that go on
- **The gap:** [written here](../../docs/LATER.md#sounds-that-last). Wheels, wind in ropes and sails, water along a hull, fire, things that slide or creak, engines.
- **What we want:** a sample without an end, pitch and loudness that follow a number from the simulation, and who says where the sound is now. Judged from the rendered file, as [Sound](../../docs/specs/SOUND-AND-CONTROLS.md) 5a does. Name free (CC0) samples, or make them by formula.
- At most so many at once, and a fixed rule for which are dropped.

### 5. `SAVING-WHILE-PLAYING.md`: a save that nobody notices
- **The gap:** [measured here](../../docs/LATER.md#saving-during-a-big-battle-and-with-water-aboard): a big save stops the simulation for 0.32 s, 0.23 of it in physics, and water inside a hull can't be saved at all.
- **What we want:** copy between two steps, write in another thread, same end to the bit. Water aboard as a step of its own, which may be parked. No change to `vendor/oxijolt`.

## What made earlier drafts fail
Our reviews found 5 to 10 faults in each first draft, mostly of these kinds. Check your own against them:
1. **It uses something that isn't there.** Name the file and function for everything you lean on, as it stands on `origin/main`. What another plan still has to build: say which step.
2. **The test doesn't tell right from wrong.** Give sizes, weights and speeds. Work out the right number, and show that a wrong build would fail. A second agent writes the numbers before the builder starts.
3. **Shared files left out.** List them all. Only one builder at a time may change `sim.rs`, `lib.rs`, `sim/save.rs` in `eng-sim`, `eng-physics` and `eng-bevy/src/lib.rs`. Say which steps need none of them.
4. **Too few pull requests.** One is about 150 to 300 lines with its tests.
5. **Things that come, go, break or are saved in the middle.** One line for each.
6. **Numbers without a source.** Link it, or write "guess".
7. Times are measured and written in the pull request. They aren't tests.

Each plan also has: what any four games get from it (siege, modern town, hero on foot, flying game), what it costs in speed, when to stop, what waits, and questions for `@saaf1` in plain words with a default.

## When done
Write one short message that lists the plans, their steps, and **what you are least sure of in each**. That helps the review more than saying all is well.
