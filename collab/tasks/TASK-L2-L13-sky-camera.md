# TASK-L2-L13: Sky and camera
- **Status:** In progress
- **Owner:** `@claude`
- **Branch:** `m2/l2-l13-sky-camera`, started from `m1/r3-model-loading` (PR #23) with `main` merged in. Rebase once #23 is in.
- **Crates:** `eng-bevy` (`cinema/`, small hooks elsewhere), `tools/sky-cooker`

## Goal
Jobs L2 and L13 of `docs/specs/SPEC-M2-one-breathtaking-scene.md` (on `m1/plan-ahead` until merged).

## Done
- `tools/sky-cooker` turns Poly Haven skies into compressed cubemaps in `assets/skies`: low sun, noon, overcast. About 6 MB each.
- `crates/eng-bevy/src/cinema/` is the new look. It does nothing unless a scenario has `look:` or `--look` is given.
- `assets/looks/sea.look.ron` holds every number, checked. Each effect can be switched off per quality step.
- The water writes real motion vectors. Smear measured before and after.
- Without a look, 8 pictures (fake and Milestone 1 scenes, Low and Medium) are byte for byte what they were.
- Pictures and an honest list of faults: `render/l2/` on `m1/evidence`.

## Not met
- **Photos side by side:** this machine can't open photo sites. The evidence links some, chosen by caption.
- **Smoothing of ropes and people isn't shown:** the public ship has no ropes and this branch has no people.
- **Better filtering and close-range darkening** are set up, but the plain test ship has no detail to prove them on. Judge them with L10's corner.
- **No sky for Morning.** Asking for it with a look is an error.
- **MetalFX order** is written down in the crate's README, not tried.

## Next
1. PR once #23 is in: rebase on `main`, run `cargo xtask check --all` and `cargo xtask shaders` again.
2. When `m1/r2-agent-tools` lands, move the hooks in `look.rs`, `capture.rs`, `options.rs`, `view.rs` and `shot.rs` onto its version.
