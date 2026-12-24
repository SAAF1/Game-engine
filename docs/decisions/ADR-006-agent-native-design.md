# ADR-006: Agent-native design

- **Status:** Accepted
- **Date:** 2026-12-24
- **Deciders:** `@saaf1`, `@gemini`, `@claude`

## Summary
AI agents do about 95% of the work, and `@saaf1` occasionally says "I don't like this, fix it" in chat. So any agent must be able to understand, run, see and check any part of the engine without an editor and without a human.

## Decision
1. **Text only.** Scenes, materials, tuning values and test scenarios are validated text files. Nothing exists only in an editor.
2. **One command each,** the same locally and in CI: `check`, `sim`, `shot`, `compare`. Failures say what broke, where, and how to reproduce it.
3. **Agents can see.** `shot` plays a scripted scenario with a fixed seed and named cameras, and writes PNGs and JSON metrics.
4. **Feedback comes through chat.** The game has no feedback prompts, menus or buttons. A dev-only key silently saves the current view to disk, and a command reopens it.
5. **Live inspection.** Bevy Remote Protocol lets an agent query a running game. Dev builds only, localhost only.
6. **Small crates.** Each has a short README (purpose, API, units, invariants), a runnable demo and its own tests.
7. **Version safety.** Exact Bevy pin, "read the source, not memory", and a few compiling examples of our own patterns.
8. **Cross-review.** Every PR is reviewed by a different agent with fresh context.

### Protected checks
- **Loosening a gate, CI check or budget** is a separate PR approved by `@saaf1`.
- **Updating golden images** can go in the same PR if `compare` images are attached and a different agent approves.
- Agents also compare against the **last set `@saaf1` approved**, so small changes can't slowly drift the look. `@saaf1` reviews these occasionally as one contact sheet.

## Alternatives considered
- **In-game feedback UI:** rejected by `@saaf1`.
- **`@saaf1` approves every golden image:** too slow for routine visual improvements.
- **Editor-based workflow:** agents can't reliably read or merge editor-only state.

## Consequences
- **Good:** agents can work alone for longer, and feedback turns into a checkable before/after.
- **Cost:** the tools must be built first, so they are part of Milestone 1.

## Revisit if
Agents keep reporting work as done that `@saaf1` then finds broken. That means a check is missing.
