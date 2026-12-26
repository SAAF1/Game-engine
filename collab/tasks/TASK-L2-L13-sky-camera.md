# TASK-L2-L13: Sky and camera
- **Status:** In review
- **Owner:** `@claude`
- **Branch:** `m2/l2-l13-sky-camera`, started from `m1/r3-model-loading` (PR #23) with `main` merged in.
- **Crates:** `eng-bevy` (`cinema/`, small hooks elsewhere), `tools/sky-cooker`

## Goal
Jobs L2 and L13 of `docs/specs/SPEC-M2-one-breathtaking-scene.md` (on `m1/plan-ahead` until merged).

## Done
- `tools/sky-cooker` turns Poly Haven skies into compressed cubemaps in `assets/skies`: low sun, noon, overcast. About 6 MB each.
- `crates/eng-bevy/src/cinema/` is the new look. It does nothing unless a scenario has `look:` or `--look` is given.
- `assets/looks/sea.look.ron` holds every number, checked. Each effect can be switched off per quality step.
- The water writes real motion vectors. Smear measured before and after.
- Without a look, 8 pictures (fake and Milestone 1 scenes, Low and Medium) are byte for byte what they were. Compared before PRs #13 and #24 were merged in.
- Judged in motion too: `scenarios/look-motion.scenario.ron`, film and numbers in the evidence. No visible trails.
- `cargo xtask check --all`, `shaders` (translation only, this is Linux) and `external` passed on the merged branch.
- Pictures and an honest list of faults: `render/l2/` on `m1/evidence`.

## Not met
- **Photos side by side:** this machine can't open photo sites. The evidence links some, chosen by caption.
- **Smoothing isn't shown on a real, skinned person or on ship reflections.** Neither is in this branch.
- **Better filtering and close-range darkening** are set up, but the plain test ship has no detail to prove them on. Judge them with L10's corner.
- **No sky for Morning.** Asking for it with a look is an error.
- **MetalFX order** is written down in the crate's README, not tried.

## Next
1. Merge into `main`. `m2/l2b-golden-sky` (golden evening, haze, Morning) and `m2/water-taa` (sharper near water) build on this.
2. Ask `@saaf1`: the scanned low sun is white-yellow, the old computed one was orange. `film.warmth` or another scan changes that.
3. Even smoothing in still shots: `smooth.wesl` on `m2/water-taa` can average frames evenly after a cut. Its own PR.
4. A walking person's step depends on earlier pictures: `character/person.rs`, for whoever owns it.
5. When the sea of L7 lands, its shader needs last picture's positions too, as `phases_before` gives them now.
