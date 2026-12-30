# Build plan: a place for a game's own rules

- **Status:** Approved by `@saaf1` on 2026-12-30 **on one condition:** it first survives the same hard review as the other plans, with its riskiest parts tried out. That review is running. Nothing built. Brick 6 of the [engine plan](./ENGINE-PLAN.md#the-bricks-in-order).
- **Built for:** agents working alone. A machine judges.

## The idea
The engine moves things and says what happened. A game decides what it means: this lever opens that gate, three laps win.

**Rules are asked once before each step.** They read the simulation and what players want, then give orders, as a script does. Nothing else they do changes the world. What they remember is saved. A replay plays the recorded orders and never asks them.

Orders, recording and replay exist. Missing are a common wrapper, a save that also holds the game's memory, and a way to see that a player pressed "use".

## Rules
1. **A wrapper, not a part of `Sim`.** A game without rules uses plain `Sim` and pays nothing.
2. **A crate of its own,** `crates/eng-rules`, without Bevy. No step changes `sim.rs`, `lib.rs` or `save.rs` in `eng-sim`.
3. **Nothing hidden.** Only simulated time, and seeds that are saved. No clock, no files while running.
4. **Never one player.**
5. **Things go by their lasting `Name`** or the scenario's text, never by a place in a list.
6. **No game words in the crate.** Health, score and team belong to games.
7. One pull request for each step. Another agent reviews.

## The steps

### 1. Rules can see what players want
- **Build:** a read-only function on `Runner`. For a player's number it gives whom they move and their command for the coming step. An old command is carried on as in `Runner::record`: held keys stay, single presses are over.
- **Files:** `crates/eng-sim/src/players.rs`, `tests/players.rs`. No shared file. Joints change `players.rs` too, so begin after their merge and ask whoever owns `eng-sim`.
- **Size:** about 80 lines.
- **Done when:** one press is seen in exactly one step, a held key in all, two players never mix, also after saving and loading.

### 2. The wrapper
- **Build:**
  - The trait `Rules`: `load` reads the game's files, names players and announces models. `step` reads `&Sim` and adds orders to a list. Its state can be written as text.
  - `Ruled<R>` holds a `Sim`, the rules and, if wanted, a `Recording`. Each step: ask, order, record, step.
  - It implements `SimApi`, so the window and pictures take it unchanged.
  - `save` and `resume`: one text with a version, a checksum, the rules' state and the untouched text from `Sim::save`.
  - An order that makes no sense stops the run and names the rules. One that comes too late gets an ordinary answer.
- **Files:** new `crates/eng-rules`, the root `Cargo.toml`. No shared file.
- **Size:** about 400 lines, half of them tests.
- **Done when,** with small rules that use a timer, a seed and two players:
  - saved at ten random steps and loaded, the world and the rules end with the same bits
  - the recording ends the same in plain `Sim` without the rules
  - rules that do nothing end like plain `Sim`
  - a damaged save, or one from other rules, is refused with a clear message.

### 3. A small game on land
- **Build:** `sandboxes/gate`. Whoever of two people stands near a lever and presses "use" opens a gate, by the order `Turn`, which exists. It closes after five seconds. The rules count each person's openings. Numbers and names stand in a text file.
- **Files:** the new sandbox, the root `Cargo.toml`. No shared file, no joints needed.
- **Size:** about 350 lines.
- **Done when:** scripted commands give the counts and gate angles that someone else wrote down first, also when saved while the gate is open. The rules' code has under 100 lines.

### 4. The battle moves over
- **Build:** `sandboxes/skirmish` becomes rules. Captains, guns and random numbers can be saved. It keeps its list of orders, which shows battles in videos.
- **Files:** only `sandboxes/skirmish`. No shared file.
- **Size:** about 250 lines changed.
- **Done when:** the test battle gives the same orders, bit for bit, as before. Saved in the middle, it ends the same. Its end may be noticed one step later.
- **Limit:** ships with loose water aboard still can't be saved.

## When to stop
- After two tries nobody can say why the old and new battle differ. Steps 1 to 3 stay, the battle stays as it was.
- Rules can't read something they need: add one plain fact, never a function for one game.
- Rules need to change the world without an order: an order is missing. Write a [request](../../collab/requests/README.md).

## What waits
Scripting languages, quests, scores on screen, tags in scenarios, taking over in the middle of a replay (from a save it works), and [minds](../LATER.md), which later enter by the same door.

## Questions for `@saaf1`
Nothing waits for these. Without an answer the default is built.
1. **One set of rules for each running game?** Default: yes.
2. **Does a game keep its own data about things ("this lever opens that gate") in its own file, not in the scenario?** Default: yes.
3. **Is an old save refused if the game's rules have changed too much for it?** Default: yes, with a clear message.
