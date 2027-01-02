# eng-rules

Where a game's own rules plug in. Plan: [a place for a game's own rules](../../docs/specs/GAME-RULES.md), step 2.

**Before you change this:** read [LATER.md](../../docs/LATER.md#rules-that-keep-likely-later-games-possible). Answers from outside, such as from an AI model, are to come in through `Now` one day.

## How it works
Before each step, `Ruled` asks the game's `Rules` what should happen. They read a `Now`: the simulation with what players want, and what became of their own last orders. They fill two lists: orders, and what they say (`Told`). Then `Ruled` gives the orders, records, steps and reads the answers.

A game writes one type with `Rules`: what it remembers, how to read its file, what to do in a step, and its memory as text. Everything else is here.

| To | Use |
|---|---|
| start a game | `Ruled::<MyRules>::load(file)`, and `load_short` in tests with a scenario under an hour |
| play a scenario without a game | `Ruled::plain(scenario, players)` |
| pass on what players press | `command`, before `step` |
| order something from elsewhere | `order`. It comes after the rules' own. A senseless one is refused there, or lands in `missed()`, and the run goes on |
| record | `record_to(new_recording("name")?)`, also after a load. Then `recording()` |
| show what was said | `told()` after each `step` |
| save and go on | `save()` and `resume(file, text)` |

## What to know when writing rules
- **Chance needs a seed that is saved, and time is `now.time()`.** A clock, or a file read while running, makes a replay or a loaded game differ. Everything that isn't in `save` is forgotten.
- **Use `now.called("gate")` or `now.named(name)`** to find things. They search one map, made once in each step and only if asked. Looking through the lists of the frame by text is slow.
- **A misspelt name isn't an error.** The order lands in `missed()`, like one for something that has gone. So look up every name in `load`, and say in the game's tests what may be in `missed()`.
- **An order of the rules that makes no sense ends the run.** The error names the rules and the order.
- **Give an order only when something changes.** Each is recorded.
- Raise `NUMBER` when older saves no longer fit.

## Limits
- **An order from outside can still end the run in odd cases:** `Add` with a `push` harder than physics takes, and `Change` of a thing that is pushed or swung when its new body is far lighter or has its middle far out. `Turn` and `Drive` are judged when they are given. And the scenario's own events still end it if they can't happen any more, such as a shot from something that an order made too fast.
- `Walk` with a `height` that is no number is neither refused nor reported.
- Our programs don't take a game's rules. They show a game by playing its recording.
- Ships with loose water aboard can't be saved yet, as in `eng-sim`.
- Rules are code of the game, so nothing stops them when they loop for ever. The program hangs in that step.
- Nothing limits how many orders they give in a step. Each costs time and a line in the recording.
- `missed()` keeps the first 1,000. `misses()` counts all.
