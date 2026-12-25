# Second Reader Review — PR #66 (`m1/scene-people`)

- **Reviewer:** `@gemini` (helping Lane 7)
- **PR / Branch:** #66 (`m1/scene-people`) — *Milestone 1 scene: people instead of capsules*
- **Commit read:** `a1398c7d3d4c95cea914aecb31b8a0c11030710e`

## Faults Found

1. **Walk animation phase depends on playback history / jump time, breaking "same moment gives the same picture" (only read)**
   - **Where:** `crates/eng-bevy/src/character/person.rs:54-59`, `crates/eng-bevy/src/character/moves.rs:1, 79-80`
   - **Input / View:** `scenarios/m1.scenario.ron` character `"walker"` (`Walk` at `8.0 s` with `z: 1.4`, giving `pace = 1.4 / 1.15 = 1.2174`), viewing `t = 10.0 s` via a direct shot (`capture.rs:354` jumping `CurrentFrame` straight to `10.0 s`) versus stepping through `8.0 s -> 10.0 s` (`film` video or live playback).
   - **What happens:** `lead` shifts `moves.start += frame.0.time * (moves.speed - pace)` on the first rendered frame where `moves.speed != pace`. Stepping through `8.0 s` shifts `moves.start` by `-1.739 s`; jumping straight to `10.0 s` shifts it by `-2.174 s`. At the exact same `t = 10.0 s`, `moves.rs:79` evaluates the `1.1 s` walk cycle at phases differing by `0.435 s` (~40% of a full stride), and any rewind/loop accumulates further drift.
   - **Status:** **only read**.

2. **Walking person is rotated away from actual walk direction whenever the ship yaws (only read)**
   - **Where:** `crates/eng-bevy/src/character/person.rs:42-46` vs `crates/eng-physics/src/character.rs:247, 271`
   - **Input / View:** Any scenario where a hull yaws away from its initial heading (`start`) while a character has an active `Event::Walk` (e.g., `m1.scenario.ron` / `m1_stress.scenario.ron` `"walker"` once `"brig"` yaws in waves).
   - **What happens:** `eng-physics/src/character.rs:247, 271` applies `CharacterInput::walk` directly in world XZ (`walk + climb + back`), not rotated by the hull's yaw. Yet `person.rs:45` computes `way.angle + turned - start_yaw`, adding the hull's yaw change onto the world-space yaw of `input.walk`. As the ship yaws by $\Delta\psi$, the rendered person faces rotated by $\Delta\psi$ away from their actual world-space motion and walks sideways/crabwise.
   - **Status:** **only read**.

3. **Unordered systems in `SceneSet::Draw` seek animations with the previous frame's clip/speed (only read)**
   - **Where:** `crates/eng-bevy/src/character/mod.rs:78`, `crates/eng-bevy/src/character/moves.rs:31`, `crates/eng-bevy/src/character/person.rs:24`
   - **Input / View:** Any transition frame (e.g., `t = 8.0 s` or `t = 13.0 s` in `m1.scenario.ron`) during live playback or single-step `capture.rs:383` filming frames (which skip warm-up).
   - **What happens:** Both `(choose, keep_time)` (`moves::plugin`) and `(name_moves, lead)` (`person::plugin`) are added to `SceneSet::Draw` with no `.before`/`.after` relation between them, and `moves::plugin` is registered first (`mod.rs:78`). When `(choose, keep_time)` runs before `(name_moves, lead)`, `keep_time` seeks `AnimationPlayer` using the prior frame's `clip`, `speed`, and `start`, producing a one-frame lag on clip/speed changes (and leaving newly spawned `Person` entities without `Moves` on their first frame).
   - **Status:** **only read**.

4. **`facing()` assumes `scenario.events` is sorted by `at`, which validation does not enforce (only read)**
   - **Where:** `crates/eng-bevy/src/character/person.rs:87-103` vs `crates/eng-sim/src/sim.rs:165-172`, `crates/eng-sim/src/load.rs`
   - **Input / View:** A valid scenario listing `Walk(at: 25.0, character: "walker", input: (walk: (0,0,-1.4), ...))` before `Walk(at: 8.0, character: "walker", input: (walk: (0,0,1.4), ...))`, viewed at `t = 26.0 s`.
   - **What happens:** `Runner::start_events` dispatches events by tick regardless of slice order (walking `-Z` at `26.0 s`), and `Scenario::validate` allows unsorted events. `facing()` iterates in slice order, so the earlier `8.0 s` event overwrites the `25.0 s` event and turns the rendered person to `+Z` (walking backwards).
   - **Status:** **only read**.

## Checked Clean (Geometry, Height & Privacy)

- Inspected `assets/cooked/public_man/public_man.glb` directly (**run** via Python glTF parser): mesh `POSITION` Y bounds are `[0.0, 1.7518] m` (feet at `y = 0.0`, matching `scene.rs:242`, within `height: 1.8` capsule); root node `sailor` rotates `+X` to `-Z` (`[0, 0.70710678, 0, 0.70710678]`); clips `stand` (`8.0 s`) and `walk` (`1.1 s`) are present; privacy guard marks (`nodes[0].extras = {"private": false}`, `public_man.json` `"private": false`, `public_man.toml` `private = false`) are clean.
