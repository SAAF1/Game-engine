The first half of step W1 of the plan for living bodies, approved by `@saaf1`. The plan isn't in your checkout. Read it with `git show origin/claude/relaxed-mccarthy-flg182:docs/specs/LIVING-BODIES.md`: "Tried", the rules of part 1, the row and the right answers of W1. A trial that already works is at `git show origin/claude/relaxed-mccarthy-flg182:tools/mac-build/jobs/ways-1-trial.txt`. It shows how the library is called and which settings held. Take the calls from there, not the style.

Build only this, small and finished:
1. A new crate `crates/eng-ways`. No Bevy, no eng-sim, no eng-physics. Around `navmesh-rs`, pinned to exactly `=0.2.7`, without its default features, with std, recast, detour, polyref64 and **libm**. None of the library's types are visible from outside: it may be swapped one day.
2. In: triangles in metres (f64), each group with a lasting `Name`, and the size of a person. The crate sorts them by name and number itself. Out: a map in squares of 4 m, cells of 4 cm, half width 28 cm, height 1.8 m, steps up to 0.3 m, slopes as steep as our people can walk. One width and one height for now, but taken as plain numbers.
3. **One fixed grid of the world,** never taken from the bounds of what was built. A place where no one can stand is no error.
4. When groups come, change or go: work out from their old and new bounds which squares to make again, and make only those. This choice is the part where bugs hide. Never find the squares by comparing with a fresh map.
5. Work is counted: so many squares a call, the rest waits in a fixed order.
6. One function for a route between two places, or "no way", enough for the tests. No links, no gates, no people.

Not in it: turning our physics shapes into triangles, saving, anything in eng-sim or eng-physics, pictures.

Right answers, as tests: 200 doorways from 0.5 to 1.2 m, turned and shifted, all open from 0.75 m and none at 0.60 or less. The house of the trial: a way up the stairs, and none once they are gone. 1,000 random changes, half of them exactly on the edges of cells: the repaired map equals a fresh one, byte for byte. Look whether that fits into 20 seconds in the fast build of tests, otherwise keep 100 in the normal tests and the 1,000 behind `#[ignore]`, and say so. The same input in another order gives the same map.

Measure and write into the README: the house, one square again, one route. The README needs a line that names docs/LATER.md, like the other crates' have. Write the licence of the library (MIT or Apache-2.0, and zlib for what was translated from Recast and Detour) where the repo lists its other libraries. `cargo xtask check` knows the crates by name: add the new one wherever that is needed, without loosening anything. Task file: none yet, skip the tick.
