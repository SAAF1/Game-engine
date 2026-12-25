# Integration

- **Status:** OPEN
- **Owner:** Coordinator
- **Gates:** All
- **Owns:** Everything except the Characters paths, after the other lanes finish
- **Depends on:** All tasks except C1 and C2, which may still be running

## Goal
One polished, playable scene, with every gate reported honestly.

## Build
- The full scene: both ships, water, crates, a walking character and the cannon, playable in a window.
- Fix problems that only show up when everything runs together.
- Run every gate and the long tests.
- A fresh-context visual review of the contact sheet: scale, lighting, water, floating objects, clipping, flicker.
- Check the plan against what was learned, and draft the Milestone 2 spec.

## Done when
- [ ] A gate table with a number and evidence for each: passed, failed or not measured
- [ ] Contact sheet and a short video sent to `@saaf1` in chat
- [ ] The Mac build and its benchmark are ready, with one-line instructions
- [ ] Docs match the code

## Progress and result
*(keep this current: what is done, what is next, PR link, evidence)*

- **Scene and gate table prepared** by the Sim lane: [gate table](../../docs/specs/M1-GATE-TABLE.md), which also lists what doesn't fit yet. Pictures: `sim/` on `m1/evidence`.
