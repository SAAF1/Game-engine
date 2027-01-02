# TASK: Builder 3, sound, wind, people and rules

- **Status:** OPEN
- **Owner:** one builder thread
- **Reviewer:** a fresh agent for each part
- **Files that are yours:** `crates/eng-audio`, `crates/eng-input`, `crates/eng-env`, the new crate for cloth, `crates/eng-bevy/src/character`, `xtask` for new commands
- **Ask the lead before touching:** `crates/eng-sim`, `crates/eng-physics`. You need **the pen** for them, and get it for one small pull request at a time, between two parts of builder 1
- **Depends on:** nothing for the first two rows

## Goal
The systems beside breaking: scenes one can hear, wind that pushes, people who stumble and hold on, and a place for a game's own rules. The plans: [Battle speed](../../docs/specs/BATTLE-SPEED.md), [Sound and controls](../../docs/specs/SOUND-AND-CONTROLS.md), [Wind](../../docs/specs/WIND-AND-CLOTH.md), [People](../../docs/specs/PEOPLE.md), [Rules](../../docs/specs/GAME-RULES.md).

## In this order
- [x] **Battle speed 1,** the stopwatch: `cargo xtask sim --parts`, with [first numbers](../../docs/specs/BATTLE-SPEED.md#1-a-stopwatch-and-four-fixed-scenes). Builder 1 needs it for steps 2 and 3
- [x] **Sound 3, 4 and 5a.** From then on every clip has sound
  - [x] 3, far sounds come later and big things sound big, and 4, `Hearing` in `eng-audio`. On `build/sound-3-4`
  - [x] 5a, sound in videos: `cargo xtask video --sounds <folder>`. On `build/sound-5a`
- [x] **Wind A3 and A4,** the net and its picture, in a crate of its own
  - [x] A3, the net alone: [`eng-cloth`](../../crates/eng-cloth/README.md). On `build/wind-a3`. Its clip came with A4
  - [x] A4, the net drawn: `nets` in [`eng-bevy`](../../crates/eng-bevy/README.md#nets). [196](https://github.com/SAAF1/Game-engine/pull/196)
- [x] **Wind A4b,** thin things that hang, lie and whip: ropes, cables, chains, strips. One way for all, from text. [#197](https://github.com/SAAF1/Game-engine/pull/197). Only the sums: nothing in a scene has one yet, so nothing draws them
- [ ] **People A1,** feet. The footprints are the small first pull request and need the pen
  - [ ] After them a smooth place beside the exact one, for pictures. Seen from within, crouching and stairs are sudden too
- [ ] **Rules 1 to 3**
  - [x] 1, rules can see what players want and what hit what. [#204](https://github.com/SAAF1/Game-engine/pull/204)
  - [ ] 2, rules run beside the simulation, in saves, recordings and replays. On `build/ground-rules2`
- [ ] **Wind A1, A2 and A5.** With the pen
- [ ] **Wind A6,** ropes and ties
- [ ] **People A2 and A5,** pushes and holding
- [ ] **Rules 4,** then **Sound 1, 2 and 5b:** controls, and sound in the window
  - [ ] Sound 1, built on `build/ground-sound1`. Waits for Rules 1 and 2
  - [ ] Sound 2, a walk through a scenario, seen, recorded and filmed: on top of it on `build/ground-sound2`
  - [ ] Sound 5b, sound in the window: on top of that on `build/ground-sound5b`
- [ ] **People A3, A6, A4, A7:** limp, carrying, getting up, water

Ask for the pen a part ahead, with a line on which files and how much, and build all that can be built without it first. While you wait for it, take the next row that needs none.

## Known facts
- Only the parts with a right answer: part A of Wind and of People. How cloth and people *look* (part B) isn't approved.
- What the reviews of [rules](../../docs/research/game-rules-review/README.md) and [sound](../../docs/research/sound-and-controls-review/README.md) found by trying is already in the plans. Read them before changing a number.
- `eng-bevy` depends on `eng-audio` since Sound 5a, and not yet on `eng-input`.
- Bevy's own pinned source counts, not memory. `cargo xtask check --all` builds the code for speakers, but no machine here has a sound card.
- **Pull request 100 isn't in `main`.** For A1, take from it what passes the tests, and write the rest.
- The crate test in [`character.rs`](../../crates/eng-physics/tests/character.rs) stays as it is. If A2 can't pass it, that is a question for the lead.
- At most 20 people are limp at once. 20 cost 3.4 ms a step, 100 cost 21.
- Room for things that last or move while they sound: [LATER.md](../../docs/LATER.md). Don't build it.
- When there is too much going on at once, you pause first. Push what you have, and note here where you are.

## For all three builders
- Read first: [how we build](../../docs/specs/HOW-WE-BUILD.md), [the order and the rules for a round alone](../../docs/specs/NEXT-ROUND.md), then only the plan of the row you are on, to the end, and the README of each crate you touch.
- **Read two short lists in LATER.md:** [what must stay possible](../../docs/LATER.md#rules-that-keep-likely-later-games-possible) and [what nothing new may rely on](../../docs/LATER.md#known-weak-spots-build-nothing-new-on-these). `cargo xtask check` prints which of them your files touch.
- Branches from `main`, named `build/ground-<part>`. One pull request a part. At most two open, the second standing on the first.
- **Test here before you push, and push once.** Every push throws away a round that is running. All fixes after a review go in one push. The first check says what your change will run; `Check everything` on its own line in the pull request's text runs it all.
- Tell the lead in one message when a pull request is ready, with its number, what it does, its measured cost, and its clip or picture. The lead sends a reviewer and merges. Go on at once with the next part.
- **The expected answers come first,** from an agent that isn't you. You may not change them. If you think one is wrong, say why and let the lead decide.
- Two honest tries, then park it with a clip and what went wrong, and take the next row.
- What we make to test with is a plain test piece: quick, small, never dressed up. No stock of assets.
- Never loosen a test, a limit or a check, and never change one of these to pass. What needs `@saaf1`'s yes goes to the lead as one plain question, and you go on with something else.
- Helpers work and clean up only in folders of their own.
- Below, tick each part with its pull request number, and push at least every hour. If your thread is lost, the next one starts from this file.
