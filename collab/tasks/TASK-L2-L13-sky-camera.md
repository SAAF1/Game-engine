# TASK-L2-L13: Sky and camera
- **Status:** In progress
- **Owner:** `@claude`
- **Branch:** `m2/l2-l13-sky-camera`, started from `m1/r3-model-loading` (PR #23) with `main` merged in. Rebase once #23 is in.
- **Crates:** `eng-bevy` (`cinema/`, small hooks elsewhere), `tools/sky-cooker`

## Goal
Jobs L2 and L13 of `docs/specs/SPEC-M2-one-breathtaking-scene.md` (on `m1/plan-ahead` until merged).

## Where it stands
- `tools/sky-cooker` turns Poly Haven skies into compressed cubemaps in `assets/skies`: low sun, noon, overcast.
- `crates/eng-bevy/src/cinema/` is the new look. It does nothing unless a scenario has `look:` or `--look` is given.
- `assets/looks/sea.look.ron` holds every number. `scenarios/look.scenario.ron` is the ship scene for it.
- The water shader writes real motion vectors (Ocean was told).

## Next
First pictures, tuning, smear test, evidence, README, checks, PR.
