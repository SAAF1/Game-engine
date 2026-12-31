# Hard review: a place for a game's own rules

Plan: `docs/specs/GAME-RULES.md`. Code: `rev-main` at c1782eac. Paths below are in that code unless they start with `docs/`.
Every number is **measured** here (release build, a shared 4-core machine) unless it says **guessed**.

## Verdict: build after these changes

The core idea holds. In a throwaway crate the wrapper took 82 lines. Six small games and the existing sea battle ran on it, saved and loaded in the middle, and replayed without rules, all with the same bits. Nothing in it blocks scripting, networking or minds. But the text of the plan contains one step that can't work as written, two silent failures, a claim that is half true, and no way for a score to get out. All are cheap to fix now and expensive once games use the trait.

## Blocking faults

### 1. `load` can't be used again when a save is loaded
Plan, step 2: "`load` reads the game's files, names players and announces models." After a load that fails. `set_players` is refused after step 0 (`crates/eng-sim/src/players.rs:28-31`). Tried: `Err("players have to be named before the first step")`.

**Change:** "`load` only reads files. It gives back the rules, the players' names and the models as data. The wrapper hands those to `Sim` at a new start only. After a load they come from the save."

### 2. A game dies at its first order after `duration`
Every order must lie before the scenario's end (`crates/eng-sim/src/load.rs:182-190`), though `Sim::step` itself goes on. Tried with a scene of 5 s: the gate opened, then the order to close it at 6 s stopped the run. Without orders the same scene ran on to 10 s. A `duration` of 1e6 or 1e9 s works; infinity is refused.

**Change:** add to step 2: "A game's scenario has a `duration` longer than anybody plays, for instance 1e6. The wrapper refuses to load a scenario under one hour, unless the caller says it is a test." No change to `eng-sim` is needed.

### 3. A wrong name does nothing, and nobody is told
Plan, step 2: "An order that makes no sense stops the run." That is true only for things like a number that isn't one. A misspelt name gives `Answer::Gone`, the same as something that really went. Turning a fixed thing gives `Answer::Refused`. For live orders both only land in `answers()` (`crates/eng-sim/src/sim.rs:391-419`). Tried: `[Gone, Refused("only what is Kinematic can be turned")]`, and the run went on. A builder's typing mistake looks like "the gate doesn't open", and no check of step 2 sees it.

**Change:** "After each step the wrapper reads the answers. `Refused` stops the run and names the rules and the order. `Gone` is kept in a list `Ruled::missed`. The tests of a game demand that it is empty, or name what may be in it. At load, every name in the game's file must be in the scenario." It must also say: "If one order of a list is refused by `order`, the run is over." The orders before it are already queued; tried, the gate still turned.

### 4. "The window and pictures take it unchanged" is half true
The library does: `view<S: SimApi + Send>` (`crates/eng-bevy/src/view.rs:124`). The programs don't: `eng-view.rs:219` and `eng-shot.rs:67` name `Sim` and `FakeSim`. So `cargo xtask shot`, `compare` and `video` can't show a game with rules. Two more limits:
- The window normally runs the simulation in a thread that hands over only a `Frame` (`crates/eng-bevy/src/ahead.rs:23` and below). What rules know never gets there.
- `SimApi` has no way in for commands, orders or a recording. `docs/specs/SOUND-AND-CONTROLS.md` step 1 says its `Steered` "also takes a game with rules, which then records". Neither plan says through which functions, or who records. Two builders will guess differently.

**Change:** replace the sentence by: "It implements `SimApi`, so the functions of `eng-bevy` take it. Our programs don't: they show a game by playing its recording in plain `Sim`. `Ruled` has the functions `command`, `order`, `record_to` and `step`. `Ruled` alone records. `Steered` calls `command` and never records a game with rules itself." Put the same sentence into `SOUND-AND-CONTROLS.md`.

### 5. No way out for a score, a message, a sound or "game over"
Most of the six games needed one. The plan lists "scores on screen" under "what waits", which is fine for the drawing. But the trait has no place to say it, so every game would invent one, and a recording in plain `Sim` can never show it because the rules aren't asked.

**Change:** `step` also gets a second list, `told: &mut Vec<Told>`. `Told` is a text, a player or everybody, and perhaps a place. It is only of this step, changes nothing in the world, and isn't in the save. The wrapper hands it out. Drawing and playing it stays for later. About 15 lines (guessed).

### 6. Rules can't tell what hit what, except by breaking rule 5
Contacts name bodies by `BodyId`. The functions between a body and a name are private to the crate (`crates/eng-sim/src/register.rs:174` and `:179`). The flying game had to use the place in `bodies()`, which the plan's rule 5 forbids. The same goes for the speed of a thing and for what a person stands on.

**Change:** step 1 also builds two read-only functions on `Runner`: the `Name` of a body, and the body of a `Name`. Both facts exist already, so about 15 lines (guessed). They must go into `players.rs` or a new file with its own `impl Runner`; a new file needs one line in `lib.rs`, so whoever holds the pen must agree.

## Smaller faults

7. **`Turn` counts from where the thing is now** (`sim.rs`, `Turn`), not from where it was made. Opened by 90 degrees and turned back by 90 after half a second, the gate rested at -45. The plan for step 3 must say: "a gate that is moving takes no new order", or keep the angle in the rules.
8. **"Ten random steps" is a weak check.** Planted: the timer is left out of the save. With four openings in 25 s one save finds it in 61% of steps, so ten by chance nearly always do. With one opening in 60 s one save finds it in 8%, and ten miss it in 42% of runs. It also can't be repeated without a seed. Change: "saved at every 20th step". The whole check took seconds.
9. **The replay check can't find a fault in rules.** It plays recorded orders, so it was "same" for all planted faults. It is a good check of the wrapper. Add: "Played again with the same commands and the rules asked anew, the orders are the same bits." That finds clocks and unseeded chance.
10. **"One from other rules is refused"**: by what? Say: the name of the rules, plus a hash of the game's own files. `scenario_hash` doesn't cover those. A changed version of the rules needs a number that the author raises. That is also what question 3 ("changed too much") must mean.
11. **`Sim::resume` can say that it isn't exact.** The plan doesn't say what the wrapper does then. Say: hand the fact on, don't refuse.
12. **Recording after a load** isn't mentioned. It works: a new recording that begins at that step replayed from the save with the same bits. Say so.
13. **Step 0.** No command is known before the first step, so nothing can be pressed there. Say it in the "done when" of step 1.
14. **Whose answers are these?** `answers()` is in the order of all orders. If a mind or a test gives orders too, rules can't find theirs. Say: rules' orders come first, and the wrapper hands them their own answers.
15. **Step 4, "the same orders, bit for bit, as before".** The engine promises equal bits only on one machine (`docs/decisions`, ADR-010), so a file of old orders isn't a fair judge. Say: "the old code stays in the test folder until the merge, and both run in one test."
16. **"Joints change `players.rs` too"** is true, but on the branch `claude/joints-5`, not in main yet (a few lines about the hash). `docs/specs/JOINTS.md` doesn't mention it.
17. **"No shared file"** isn't quite so. Steps 2 and 3 add to the root `Cargo.toml` and `Cargo.lock`. The new crate and sandbox must also go into `default-members` there, or the fast `cargo xtask check` never runs their tests.
18. **Looking up by text is slow.** See the costs. Say: "the wrapper offers one map from name to place, made once each step."

## The games

| Game | Result | What rules couldn't read | What they couldn't order | Had to remember |
|---|---|---|---|---|
| a) Lever and gate | Works. 24 of 24 saves the same | The angle of the gate by name, only through the list | "Turn to this angle" | Timer, counts |
| b) Siege, a wall shot down | Works. 24 shots, 9 of 9 saves | When something counts as fallen: rules compare with the start | Nothing | Start places, score, shots |
| c) Race, three laps, two players | **On foot it works:** 3 laps to 2, won after 119.8 s, 9 of 9 saves. **With cars it doesn't** | Speed by name | A wheel. `Steer` knows only points of a course, `Drive` one force, and nothing grips sideways. My cars slid off the field or stood still in all settings tried. `set_players` takes only people | Laps, next gate |
| d) Hero, key, door, enemy | Works. 19 of 19 saves | A way round obstacles, so the enemy walks straight | Health and messages have no way out | Key, door, times caught |
| e) Flying, fuel, checkpoint | Works after a fashion: 4 crashes, 15 of 15 saves | Which thing hit which, by name (fault 6) | Turning force. Going back to a whole earlier world: only `Away` and `Back` of single things | Fuel, checkpoint |
| f) Sea battle | **Works.** 98 orders, the same bits as the old code, same world after 55 s. Won at step 1199 before and 1200 now, as the plan expects. 6 of 6 saves the same | Nothing | Nothing | Ships, captains, chance, spent balls, orders |

Common to all: "who is near" is a loop over the frame and is cheap. Spawning and removing exist. **Restart** is missing for all: rules can't ask for it. It belongs in `Told` ("start again"), and whoever runs the game loads the save.

Vehicles need an order that pushes, or wheels. That is no fault of this plan. It should say so under "what waits", or somebody will promise a racing game on it.

## Costs, with 1,000 things at rest and 100 people

| What | ms for each step |
|---|---|
| The step itself | 1.08 |
| 1,000 look-ups by text in the frame | 1.06 |
| 1,000 look-ups by `Name`, `Frame::object` | 0.25 |
| 1,000 look-ups by `Name`, `Register::entry` (its place there isn't always today's) | 0.02 |
| One map made once, then 1,000 look-ups | 0.05 |
| One pass with a distance to each | 0.002 |
| What players want, without any change to `eng-sim` | 0.015 |
| The step with 1,000 `Drive` orders (most could do nothing) | 1.32 |

A save is 2.6 MB and takes 50 ms, a load 96 ms. Nearly all of that is `Sim`'s own. A race of 200 s with orders in every step makes a recording of about 5 MB, so rules should give an order only when it changes.

## Planted faults

| Fault | Save check | Replay check | Found? |
|---|---|---|---|
| Timer missing in the save | 90 of 149 saves differ | same | Yes, but by luck if the state is rare (fault 8) |
| One press counts twice | 0 of 149 | same | Only by step 3's counts written down first |
| Rules read the computer's clock | 63 of 149 | same | Yes |
| Misspelt name in an order | not run | not run | The engine only answers `Gone`. Step 3's angle would find it, step 2 wouldn't |

Correction to myself: my first list of ten steps was picked by hand to miss the timer fault. Measured fairly, ten by chance do find it in a lively game. The weakness is real only for things that happen rarely.

## Size and order
- **Own crate: yes.** It is small, but it needs no pen for the shared files, and plain `Sim` stays free of it.
- **Steps 1 and 2 can be one.** What players want is about 10 lines, not 80, and I got it with no change at all by asking a scratch recording. Separate pull requests still make sense only if `players.rs` is busy.
- **The 80-90% version** is: wrapper, save, record, `told`, and the gate as its test. About 90 lines of code and 200 of tests (tests guessed). That is steps 1 to 3. Step 4 changed about 200 lines here, near the plan's 250. It gives saving in battles and is the best proof, but no game waits for it.
- **Later choices.** Scripts: fine, they give the same list of orders. One computer in charge: fine, others need the orders and `told`. Minds: their answers come late, so they need the function `order` on `Ruled` (fault 4).

## What a builder alone would have to guess
Where the game's file lies (say: beside the scenario, with its name in the scenario's place). How the file is found again on load. What `step` returns. Who records. What happens on `Refused`, `Gone` and "not exact". What "other rules" means. Whether rules see step 0. Who judges "someone else wrote down first" in step 3: say which agent, and that the numbers are in the pull request before the rules are.

## Proposed text for the steps

### 1. Rules can see what players want, and what hit what
- **Build,** read-only, on `Runner`: for a player's number, whom they move and their command for the coming step (an old command is carried on as in `Runner::record`). The `Name` of a body and the body of a `Name`.
- **Files:** `crates/eng-sim/src/players.rs`, `tests/players.rs`. Ask whoever owns `eng-sim`.
- **Size:** about 40 lines and 80 of tests.
- **Done when:** one press is seen in exactly one step, a held key in all, two players never mix, nothing is seen at step 0, also after saving and loading. A ball that hits a wall is found by both names.

### 2. The wrapper
- **Build:**
  - The trait `Rules`. `load` only reads files, beside the scenario, and gives back the rules, players' names and models. `step` reads `&Sim` and its own answers, and fills two lists: orders, and `told` (text, for whom). Its state is text.
  - `Ruled<R>`: ask, order, record, step, read the answers. Functions: `command`, `order`, `record_to`, `step`, `told`, `missed`, `save`, `resume`. It alone records. A recording can begin after a load.
  - It hands players and models to `Sim` only at a new start.
  - `Refused`, or an error from `order`, ends the run and names the rules and the order. `Gone` goes into `missed`.
  - A scenario shorter than an hour is refused unless the caller says it is a test.
  - One map from name to place, made once each step.
  - The save holds a version, a checksum, the name and number of the rules, a hash of their files, their state, and the untouched text of `Sim::save`.
  - It implements `SimApi`. Our programs show a game by its recording.
- **Files:** new `crates/eng-rules`; the root `Cargo.toml`, also its `default-members`; `Cargo.lock`.
- **Size:** about 150 lines and 250 of tests.
- **Done when,** with small rules that use a timer, a seed and two players:
  - saved at every 20th step and loaded, the world and the rules end with the same bits
  - the recording ends the same in plain `Sim`
  - with the same commands and the rules asked again, the orders are the same bits
  - rules that do nothing end like plain `Sim`
  - a misspelt name is in `missed`, and turning a fixed thing ends the run with a message that names both
  - a damaged save, one of other rules, and one with a changed game file are each refused with their own message
  - a timer left out of the save on purpose, and a press seen twice on purpose, each make a test fail. The pull request shows it.

### 3. A small game on land
As it stands, with these changes: every name in the game's file is checked at load. A gate that is moving takes no new order. The agent who reviews writes down counts and angles in the pull request before the rules are written. `missed` is empty at the end. Also `default-members`.

### 4. The battle moves over
As it stands, with this change: "The old code stays in the test folder until the merge. One test runs both on the same machine and compares orders and world bit by bit. Saved at every 500th step, it ends the same."

### What waits (add)
Vehicles that a player steers: they need an order that pushes, or wheels. Going back to a checkpoint of the whole world from inside the rules.

## What I couldn't check
- No window, picture or Bevy build. What is said about `eng-bevy` is read, not run.
- Cars. After more than two tries they stay open. The laps were tested on foot.
- A battle with loose water aboard, which can't be saved (`crates/eng-sim/src/sim/save.rs:102-106`).
- Other machines, and the later steps of joints and breaking.
- The proposed `told`, `missed` and `Name` functions were not built. Their sizes are guesses.

