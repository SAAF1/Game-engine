Finish part c of docs/specs/BREAKING.md. It is built on the branch you start from, and a reviewer found five faults in it. Commit 7ca5198e mends them, but nobody has looked at that commit, and the builder ran out of room before running the checks again. No new features.

1. `git merge origin/main` first. Main has a newer part b than this branch: a break there costs about a third less (`Kit::beside` and `Kit::grounded` in crates/eng-sim/src/pieces.rs, `parts_of_loose` in sim/breaking.rs, `Body::with_inertia` in crates/eng-physics/src/world.rs), and `PartTimes` is another thing than `Parts`. If main has no `Kit::beside` yet, leave the merge out and say so. Keep both sides: main's speed and this branch's new abilities. The test `cost_pieces` of eng-physics or eng-sim must stay within its limits, which may not change.
2. For each of the five faults see whether the commit really mends it, and add a test that fails without the mending where there is none:
   - A blow beside an old notch: untouched wood next to it must meet the blow at full thickness, not at the average of what lies under the blade.
   - The limit of about 200 loose bits must also work when a whole volley comes loose in one step and nothing snaps afterwards.
   - The throwaway script target-tmp-edit.py must be gone.
   - Something heavy with a narrow tip, such as a 3 kg pick with a 1 cm tip, must not count as metres long, neither in wood nor in sand.
   - The pane that doesn't break through the order `Strike` must stand as a known limit in docs/specs/BREAKING.md and the README.
3. Run the eng-sim and eng-physics tests, `cargo xtask check --all`, and `cargo xtask same --before origin/main --seconds 30` on five old scenes.

You hold the pen for sim.rs, lib.rs and save.rs in eng-sim. vendor/oxijolt may not be changed.

Your last message describes the whole of part c, not only this job.
