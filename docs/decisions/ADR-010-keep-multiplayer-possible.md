# ADR-010: Keep multiplayer possible without building it

- **Status:** Accepted by `@saaf1` on 2026-12-25. Asked "Do you approve the new plan, with the gorgeous ship and shore scene next?", they answered "Yes execute everything"
- **Date:** 2026-12-25
- **Deciders:** `@saaf1`

## Summary
We don't build networking now. We follow five rules and keep two automatic tests, so that adding it later is work and not a rewrite. The same rules give us save games, replays and exact bug reports.

## Context
`@saaf1` wants to reuse the engine for other games and asked for this option to stay open. Multiplayer is expensive to add late, mostly because game logic gets tangled with one player's screen, keyboard and clock.

What we already have: the simulation runs without a renderer, in fixed steps. The same inputs give the same result on the same machine. `oxijolt` can save and restore the physics state. Waves are a pure function of time, so a sea never has to be sent.

## Decision
1. **One door for input.** Everything a player or an AI does enters `eng-sim` as a small message with a step number and a player number.
2. **Never one player.** No API may assume a single player, camera or listener.
3. **Only the simulation changes the world.** Pictures, sound and UI read it and send messages.
4. **Stable ids, and all state can be saved.** No simulation state may live only in Bevy.
5. **Seeds and simulated time only.** Weather, wind and chance never read a real clock or an unseeded random source. New sea spectra stay pure functions of seed and time.

Two tests guard this in `check`:
- **Two players** in one scene, each with their own inputs.
- **Save, restart, go on:** stop halfway, restore in a new process, and end with the same fingerprint as an uninterrupted run.

If we ever build it, the model is one computer in charge and the others following. Every computer working out the same result by itself would need identical results across systems, which we don't promise.

## Alternatives considered
- **Build it now:** no planned game needs it, and it slows every feature.
- **Ignore it:** cheapest today, and the usual way to lose the option.
- **Identical results on all systems:** `oxijolt` has a setting for it, but our own code and every library would have to follow it too.

## Consequences
- **Good:** saves, replays, and bugs that repeat exactly.
- **Cost:** about 4 jobs in Milestone 3 (G2 and G3), which saves and replays need anyway, and some discipline.
- **Not covered:** hiding network delay, matchmaking, cheating, or hundreds of players.

## Revisit if
A planned game needs multiplayer, or a rule blocks something important.
