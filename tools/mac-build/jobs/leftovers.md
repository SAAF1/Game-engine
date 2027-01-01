Five small repairs in tools, each its own commit. Do them in this order and stop wherever the room ends: each has to stand by itself. Nothing in crates/ except what point 5 needs. No check may get weaker.

1. tools/checks/test_affected.py, about line 28, names `crates/eng-bevy/src/bench/bigger.rs`, which has moved. Use a file that exists, and let the test fail when a file it names is gone.
2. tools/cooker accepts some versions of Node that have no `zstdCompressSync` (23.7.0, for one) and then breaks in the middle. Refuse at the start, by looking for the function itself, and say which Node to get.
3. tools/checks/affected.py: a change in crates/eng-assets/tests/wall.pieces.ron should also run the cooker's tests, which compare that file with tools/cooker/wall.build.json. Leave this out if the file isn't on your branch.
4. `cargo xtask same --help` starts a run instead of showing the help, and `cargo xtask check --part 2/3` without `--all` fails. Look whether that is still so, then mend it.
5. The stopwatch of eng-bevy (crates/eng-bevy/src/bench) has no switch for the number of threads, see docs/specs/BATTLE-SPEED.md. Add one only if the README or that plan says how it should look.

Before you finish: cargo xtask check, the tests of tools/checks and of tools/cooker.
