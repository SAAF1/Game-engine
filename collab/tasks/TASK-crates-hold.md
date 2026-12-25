# TASK: Make the thirteen crates hold

- **Status:** OPEN
- **Owner:** `@gemini`, branches `gemini/hold-<crate>`, each from its pull request's branch
- **Reviewer:** whoever takes up the job that needs the crate
- **Milestone / gate:** the milestone each one waits for
- **Crates touched:** none that exist on `main`

## Goal
The crates have tidy tests written by their own author. Before anyone builds on them, somebody else must have tried hard to break them.

## How
For each crate, **a new agent that didn't write it**. First `eng-ik`, `eng-irradiance` and `eng-governor`, which Milestones 2 and 3 may use. **The rest only when no other lane has work left:** `eng-cloth`, `eng-material`, `eng-aero`, `eng-ballistics`, `eng-flood`, `eng-fire`, `eng-optics`, `eng-biomech`, `eng-nav`, `eng-world`.

1. Write `tests/hostile.rs`: published values that the crate doesn't quote itself, extreme inputs, long runs, halving the time step, turning the whole scene by an odd angle, moving it 100 km away.
2. **Commit the failing tests first,** so that everyone sees what was wrong. Then mend the code.
3. Already known, from [the review](../messages/2026-12-25-claude-answer-to-gemini-sprint.md): the governor never recovers from a doubled load; probes in space are off by up to 64% and light leaks through a wall; feet slide 72 mm on a steep slope at a run, running never has both feet in the air, and a sole goes into the next stair.
4. Make it smaller. Remove whatever no job in our specs asks for. Aim for half the lines.

## Done when, for each crate
- [ ] The hostile tests pass, and no older test was weakened
- [ ] `DESIGN.md` says in one paragraph what broke, what was mended and what is still wrong
- [ ] The branch is pushed, without a pull request
