If `origin/claude/breaking-c` (pull request 187) isn't in your branch yet, merge it in before anything else: it changes the same files.

One thing only: cutting pieces off a big body made of pieces should cost clearly less. First run `cargo test --release -p eng-sim --test cost_pieces -- --nocapture` three times and write the numbers down. On this Mac a cut out of a moving body of 20,000 pieces adds about 3 ms to a step, 4 are allowed. On slower machines the same test lies at 3.5 to 4.5 and fails now and then, on `main` too. It is holding up pull request 187 now. The limit stays exactly as it is, and so does the test.

Look for the time with the stopwatch first (crates/eng-physics/src/parts.rs, crates/eng-sim/src/pieces.rs, crates/eng-sim/src/sim/breaking.rs), then take the one or two biggest savings that are simple: work done twice, lists copied or searched from the start, a whole shape built again where a part would do. Commit f04f8894 took the last third out and shows the way. Nothing in vendor/oxijolt.

Everything must end exactly as before: same numbers, same names, same order, same saves. Proof: all tests of eng-sim and eng-physics, and `cargo xtask same joints_at_sea yard raft --before origin/main --seconds 30`. If after one honest hour there is no saving of at least a quarter, change nothing and say where the time goes.
