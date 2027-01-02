# Build plan: a place for a game's own rules

- **Status:** Approved by `@saaf1` on 2026-12-30 on condition that it survives a hard review. **Review passed the same day,** after three rounds by agents who didn't write it ([the first](../research/game-rules-review/README.md) tried it on six games). Built so far: step 1, step 2 in [`eng-rules`](../../crates/eng-rules/README.md), and step 3 in [`sandboxes/gate`](../../sandboxes/gate/README.md). Brick 6 of the [engine plan](./ENGINE-PLAN.md#the-bricks-in-order).
- **Built for:** agents working alone. A machine judges.

## The idea
The engine moves things and says what happened. A game decides what it means: this lever opens that gate, three laps win.

**Rules are asked once before each step.** They read the simulation and what players want, then give orders, as a script does. Nothing else they do changes the world. What they remember is saved. A replay plays the recorded orders and never asks them.

Orders, recording and replay exist. Missing are a common wrapper, a save that also holds the game's memory, and a way to see that a player pressed "use".

## Rules
1. **A wrapper, not a part of `Sim`.** A game without rules uses plain `Sim` and pays nothing.
2. **A crate of its own,** `crates/eng-rules`, without Bevy. No step changes `sim.rs`, `lib.rs` or `save.rs` in `eng-sim`, except that step 1 adds names to what `Frame` reports.
3. **Nothing hidden.** Only simulated time, and seeds that are saved. No clock, no files while running.
4. **Never one player.**
5. **Things go by their lasting `Name`** or the scenario's text, never by a place in a list.
6. **No game words in the crate.** Health, score and team belong to games.
7. **Nothing goes wrong in silence.** A misspelt name or an order that can't be carried out is said aloud.
8. One pull request for each step. Another agent reviews.

## The steps

### 1. Rules can see what players want, and what hit what
- **Build,** read-only, on `Runner`:
  - For a player's number: whom they move, and their command for the coming step. An old command is carried on as in `Runner::record`: held keys stay, single presses are over.
  - The `Name` of a body, and the body of a `Name`. Without them rules can't say which thing hit which.
  - **The lasting `Name` in the reports** that have only an everyday name or a number today: in `Impact` for the ball and for what it hit, and in `Frame` for people, in the order of `characters`. A text can go to another thing once its own is gone. The old fields stay, and nothing else about the reports changes. `Frame` is part of every saved game, so the new fields are optional when read. After loading an older save, people's names are filled in from the register (`know_again` in `coming.rs`), or the two lists would fall out of step.
- **Files:** `crates/eng-sim/src/players.rs`, `tests/players.rs`, and for the names `lib.rs`, `sim.rs`, `sim/coming.rs`, `fake.rs`, `tests/saving.rs` and `crates/eng-bevy/src/play.rs`, which builds both. Ask whoever has the pen for `eng-sim`.
- **Size:** about 90 lines and 130 of tests.
- **Done when:** one press is seen in exactly one step, a held key in all, two players never mix, nothing is seen before the first command, and one given for step 0 is seen in step 0, also after saving and loading. A ball that hits a wall is found by both names, also when an earlier thing had the wall's everyday name. An older save with people and an impact in it still loads, and its people's names stand in the right order. Old scenes end the same.

### 2. The wrapper
- **Build:**
  - The trait `Rules`. `load` takes the game's own file and only reads. It gives back the scenario's path, every file it read, the rules, the players' names and the models as data. `step` takes **one struct** with what it may read, `&Sim` and the answers to its own last orders, and fills two lists: orders, and `told`. One struct, so that answers from outside, such as from an AI model, can be added later without touching every game ([rule 2 there](../LATER.md#rules-that-keep-likely-later-games-possible)). Don't build those now. Its state can be written as text.
  - `told` is what the game wants to say in this step: a text, for one player or all, perhaps with a place. Score, message, a sound, "game over", "start again". It changes nothing in the world and isn't saved. Showing it comes later.
  - `Ruled<R>` asks, orders, records, steps and reads the answers. Its functions: `command`, `order`, `record_to`, `step`, `told`, `missed`, `save`, `resume`, and for reading `sim` and `recording`. **It alone records.** A recording may begin after a load.
  - `NoRules` comes with the crate, for a plain scenario. It starts from a scenario's path and the players' names, and the scenario may be short. [Playing in the window](./SOUND-AND-CONTROLS.md) always drives a `Ruled`, so there is one way in for commands.
  - Rules' orders go before those given through `order`. How many they are is in the save, and so is `missed`. So rules always get their own answers.
  - Players and models go to `Sim` only at a new start. After a load they come from the save.
  - **Wrong orders:** if an order of the rules is `Refused`, or `Sim` won't take it, the run ends with an error that names the rules and the order. One from outside never ends it: a senseless one is refused when it is given, and a `Refused` one goes into `missed`. `Gone`, `NotNow`, `NotReady` and `Full` go into the list `missed`, with the order and the reason. A game's tests say what may be in it.
  - `Sim` refuses orders after a scenario's `duration`. So `Ruled` refuses a scenario under one hour, unless the caller says it is a test. A game writes 1e6 s.
  - Finding things by text is slow (1 ms for 1,000). One map from name to place is made once in each step.
  - The save: a version, a checksum, the name and number of the rules, a hash of the files that `load` named, the rules' state, and the untouched text of `Sim::save`. If `Sim::resume` says it isn't exact, that is handed on, not refused.
  - It implements `SimApi`. **Our programs don't take a game's rules:** they show such a game by playing its recording. Only `eng-view --play` drives a `Ruled`, with `NoRules`.
- **Files:** new `crates/eng-rules`; the root `Cargo.toml`, also its `default-members`, or the fast check never runs its tests; `Cargo.lock`. No shared file of the simulation.
- **Size:** about 150 lines and 250 of tests.
- **Done when,** with small rules that use a timer, a seed and two players:
  - saved at every 20th step and loaded, the world and the rules end with the same bits
  - the recording ends the same in plain `Sim` without the rules
  - with the same commands and the rules asked anew, the orders are the same bits
  - `NoRules` ends like plain `Sim`
  - what was told is handed out in exactly that step
  - a misspelt name is in `missed`, and turning a fixed thing ends the run with a message that names both
  - a damaged save, one of other rules and one with a changed game file are each refused with their own message
  - **planted on purpose,** each makes a test fail, shown in the pull request: a timer left out of the save, a press seen twice, a clock read by the rules.

### 3. A small game on land
- **Build:** `sandboxes/gate`. Whoever of two people stands near a lever and presses "use" opens a gate, by the order `Turn`, which exists. It closes after five seconds. The rules count each person's openings. Numbers and names stand in a text file, and every name in it is checked when loading.
- `Turn` counts from where the thing is now. So a gate that is moving takes no new order.
- **Files:** the new sandbox, the root `Cargo.toml` with `default-members`. No shared file, no joints needed.
- **Size:** about 350 lines.
- **Done when:** scripted commands give the counts and gate angles that **the reviewer wrote into the pull request before the rules were written,** also when saved while the gate is open. `missed` is empty at the end. The rules' code has under 100 lines.

### 4. The battle moves over
- **Build:** `sandboxes/skirmish` becomes rules. Captains, guns and random numbers can be saved. It keeps its list of orders, which shows battles in videos. In the trial it worked with the same 98 orders. The program first writes the arranged scene and a small file that names it and the battle's files. `load` gets that small file.
- **Files:** only `sandboxes/skirmish`. No shared file.
- **Size:** about 250 lines changed.
- **Done when:** the old code stays in the test folder until the merge, and one test runs both on one machine: same orders and same world, bit for bit. Saved at every 500th step, it ends the same. Its end may be noticed one step later.
- **Limit:** ships with loose water aboard still can't be saved.

## When to stop
- After two tries nobody can say why the old and new battle differ. Steps 1 to 3 stay, the battle stays as it was.
- Rules can't read something they need: add one plain fact, never a function for one game.
- Rules need to change the world without an order: an order is missing. Write a [request](../../collab/requests/README.md).

## What waits
Scripting languages, quests, showing on screen what was `told`, tags in scenarios, taking over in the middle of a replay (from a save it works), and [minds](../LATER.md), which later enter by the same door.

**Cars and other things that a player steers.** No order pushes a thing the way a wheel does, so a race works on foot only. That belongs to the engine, not to rules: see [Later](../LATER.md).

**Going back to a checkpoint of the whole world from inside the rules.** They say "start again", and whoever runs the game loads the save.

## Questions for `@saaf1`
Nothing waits for these. Without an answer the default is built.
1. **One set of rules for each running game?** Default: yes.
2. **Does a game keep its own data about things ("this lever opens that gate") in its own file, not in the scenario?** Default: yes.
3. **Is an old save refused if the game's rules have changed too much for it?** Default: yes, with a clear message. Whoever changes the rules raises their number.
