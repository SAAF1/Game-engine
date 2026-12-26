# P13: Walls and ships keep people out

- **Status:** IN PROGRESS
- **Owner:** Physics lane, branch `m3/walls-hold`
- **Reviewer:** a different agent
- **Crates touched:** `eng-physics`
- **Ticket:** `REQ-character-tunnels-through-walls.md`, on `gemini/breaker-hunt`

`limit_shove` keeps people from being thrown aside by things that get into them. It took the way a wall stopped them for such a shove, and put them back into the wall.

Now what only takes motion away is no shove, and nobody is put deeper into a wall or ship than Jolt left them. The tests are in `tests/walls.rs`.

**To pick up again:** the slow physics tests and `cargo xtask sim --soak` have to run, then open the PR. After that, the second ticket: `REQ-world-load-large-ground-compound.md`, its own PR.
