# TASK: ships that fight

- **Status:** Stopped where it is, 2026-12-28. `@saaf1`: it was built without a plan and serves the game, not the engine. The [engine plan](../../docs/specs/ENGINE-PLAN.md) comes first. This stays a small test for it.
- **Lead:** the planning session, on `claude/relaxed-mccarthy-flg182`.
- **Owns:** `sandboxes/skirmish/`; the events `Steer` and `Drive` and `Runner::order` in `crates/eng-sim/`.

## What `@saaf1` said
Water and smoke are good enough. Move on, simple first, and don't depend on somebody at the Mac: the ships fight by themselves and the pictures come as short clips.

## General, not one game
`@saaf1` asked how this stays useful for the engine and doesn't rebuild one game.
- The engine gets causes, not stories: "this was hit here, this hard", never "a cannonball makes a hole in a ship". Captains, reloading and winning stay in the sandbox, which stays small.
- **A new mechanic is done when it also works on something that isn't a ship**, with the same code. For damage: a wall or tower on land. Show both.
- `Steer` and `Drive` also work on a sledge on ice (`a_sledge_on_land_steers_and_stops`).

## Steps
- [x] Orders while a scene runs: steer, more or less sail, fire
- [x] A simple captain for each ship, hits that count, a side that wins
- [x] The battle is written as an ordinary scenario, so everything that plays scenes can show it
- [ ] Clips, and what looks wrong in them
- [ ] The battle in the window, live, with a player as one of the captains
- [ ] Then damage: holes, splinters, falling masts, flooding, sinking

How it works: [`sandboxes/skirmish`](../../sandboxes/skirmish/README.md).
