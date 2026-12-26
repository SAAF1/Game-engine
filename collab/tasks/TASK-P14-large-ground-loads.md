# P14: Saved worlds with very wide ground load again

- **Status:** IN REVIEW
- **Owner:** Physics lane, branch `m3/large-ground-loads`
- **Reviewer:** a different agent
- **Crates touched:** `eng-physics`
- **Ticket:** `REQ-world-load-large-ground-compound.md`, on `gemini/breaker-hunt`

A save with ground wider than about 1,990 m, or with peaks of 1,000 m, didn't load if something of several parts lay on it. Loading looked for those parts in a box as big as the ground, and Jolt makes no box that big. Now it looks around the thing itself when that is smaller.
