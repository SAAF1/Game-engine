# TASK: ships that fight

- **Status:** Two and four ships fight by themselves, 2026-12-28. Next: look at pictures of it, then let a player take command.
- **Lead:** the planning session, on `claude/relaxed-mccarthy-flg182`.
- **Owns:** `sandboxes/skirmish/`; the events `Steer` and `Drive` and `Runner::order` in `crates/eng-sim/`.

## What `@saaf1` said
Water and smoke are good enough. Move on, simple first, and don't depend on somebody at the Mac: the ships fight by themselves and the pictures come as short clips.

## Steps
- [x] Orders while a scene runs: steer, more or less sail, fire
- [x] A simple captain for each ship, hits that count, a side that wins
- [x] The battle is written as an ordinary scenario, so everything that plays scenes can show it
- [ ] Clips, and what looks wrong in them
- [ ] The battle in the window, live, with a player as one of the captains
- [ ] Then damage: holes, splinters, falling masts, flooding, sinking

How it works: [`sandboxes/skirmish`](../../sandboxes/skirmish/README.md).
