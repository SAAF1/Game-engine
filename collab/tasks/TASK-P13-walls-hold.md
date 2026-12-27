# P13: Walls and ships keep people out

- **Status:** IN REVIEW
- **Owner:** Physics lane, branch `m3/walls-hold`
- **Reviewer:** a different agent
- **Crates touched:** `eng-physics`
- **Ticket:** `REQ-character-tunnels-through-walls.md`, on `gemini/breaker-hunt`

`limit_shove` keeps people from being thrown aside by things that get into them. It took the way a wall stopped them for such a shove, and put them back into the wall.

Now what only takes motion away is no shove, and nobody is put back into a wall or ship. People also no longer shake against what pushes them. The tests are in `tests/walls.rs`.

What people can walk on doesn't count for that, or a heavy crate throws them downhill.

Left over: [doors and lifts that the game moves](../requests/REQ-moving-props-go-through-people.md).
