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
- **MetalFX order** is written down in the crate's README, not tried.

## Next
1. Merge into `main`. `m2/l2b-golden-sky` (golden evening, haze, Morning) and `m2/water-taa` (sharper near water) build on this.
2. Ask `@saaf1`: the scanned low sun is white-yellow, the old computed one was orange. `film.warmth` or another scan changes that.
3. A walking person's step depends on earlier pictures: `character/person.rs`, for whoever owns it.
4. When the sea of L7 lands, its shader needs last picture's positions too, as `phases_before` gives them now.

## Second round: `m2/l2b-golden-sky`
From the branch above, which is being reviewed and stays as it is.
- Done: `golden.look.ron`, a warm evening with broken clouds. Its sun was behind a cloud, so the sun's color comes from another scan at the
  same height. A Morning sky. Haze in the color of the sky, in place of Bevy's fog. A third of the grain. Tuned on `m2/together` with the
  detailed ship: no sail is burnt out.
- Seen there, not mine: ropes thinner than a pixel break into dashes. Shaded sails let no sunlight through.
- `@saaf1` chooses between the two evenings.
- `cargo xtask check --all` and `shaders` passed. Pictures: `render/l2b/` on `m1/evidence`.
- Next: open the PR after the one for `m2/l2-l13-sky-camera`.
- At the next merge of `main`: #23 replaced `is_close` in `look.rs`. Close-ups now get one more shadow map over the nearest 2 m, and the others
  never move. Medium in the look files already uses 4 maps, the most Bevy has, so it must go to 3 plus the close one. `cinema/mod.rs`
  (`spread`, `watch_for_close_ups`) must follow.

## Third round: `m2/water-taa`, sharper water near the camera
From `m2/l2b-golden-sky`.
- Cause confirmed: smoothing over frames took a third of the near water's detail. Frozen water loses nothing. Ripples run over the waves, so
  motion vectors can't follow them.
- Cure: a surface that writes alpha 2 keeps less history (`cinema/smooth.wesl`, which replaces Bevy's `taa.wesl`), and the water draws finer ripples.
- Ocean put alpha 2 into `water.wesl` (14e9e32), so the shorter history is live. **It isn't sharper to the eye yet:** the review of #120 measured
  3.42 without and 3.40 with it near the camera, and 0.3% of the pixels differ by more than 5 levels. The finer ripples are still missing.
- Checked: `check --all` before the last fix (a file name in `shaders.rs`), then lint, the `eng-bevy` tests and `shaders` again.
- Not tested: the real man's hair. It can't trigger the change, because its alpha never exceeds 1.

## For the merge into `main` (from the Sim lane)
- If the root `Cargo.toml` ends up with `libm` twice, keep one. Git reports no conflict, but Cargo refuses the file.
- `m3/g1-optional-sea` makes the sea optional. The skies in `assets/skies` have a sea painted below the horizon, which also lights things from
  below. On land that is wrong: it needs ground there instead. Haze takes its color from the sky above the horizon, so it is fine.

## Restart note, 2026-12-26
**Paused on 2026-12-26 at 22:42 UTC, `@saaf1` reviews first.** State: `m2/l5-bounced-light` holds `golden_warm`, finer drizzle, the bow's spray in stills and
two tests. `check --all` passed on 41cfa39e; `shaders` was stopped halfway. Next: merge `main`, `shaders`, open the PR. Sim still has to say if smoothing smears their sea.

1. PRs #69 and #120 are done (#120 approved, the coordinator merges it).
2. In #120: `turn` now also turns a sky with a sun and its light. In `golden-behind.look.ron` the sun
   stands behind her on the left. `golden.look.ron` stays as it was, with the sunset seen from the deck. `@saaf1` chooses.
   Pictures: `render/sky-for-owner` on `m1/evidence`. Left: her shaded side is gray, not warm.
   `warmth` doesn't cure it: from 0.02 on it turns the sky lilac. It needs light bounced off sea and clouds. 
3. `m2/l5-bounced-light`, next PR: `golden_warm`, a test that the turned sky follows the turned sun, drizzle that doesn't pop at the edges of ropes.
4. Overcast, 2026-12-26: her wood is nearly black where the plate's is orange-brown. **Not the wetness:** the hull band is 52 of 255 with wetness 0.4 and
   with 0 (plate 66), the bowsprit 66 and 73 (plate 135). It's the dry colors, for Assets. The drizzle is finer now and starts 4 m from the eye.
5. The overcast sails' streaks are in their texture: with wetness 0 they look the same. The coordinator tells Assets.

## Warmer shade on the ship: the cheapest honest first step (2026-12-26)
Asked as a start on L5. L5 itself waits for `@saaf1` at the decision point, and it isn't what is missing here.
- **The sea can't warm her shaded side.** Worked out for the golden sky, on an upright wall: the sun's glitter gives a wall that faces the sun about
  8,000 lux of warm light, and one turned 120 degrees or more away nothing. The sea there mirrors the blue half of the sky.
- **What is missing is lit clouds opposite the sun.** The shade gets 73% as much red as green and 142% as much blue. On the plate big lit clouds stand there.
- **Step 1, no new pass and no cost, done:** first a sky with lit clouds all round. Of 51 sky-only scans at Poly Haven, `table_mountain_2` fits best
  (sun at 7 degrees, 88% red, 119% blue in the shade). It lights her well but looks milky and plain, so it isn't used. Better: the same golden scan on
  warmer film, `golden_warm`, only in `golden-behind.look.ron`. Shaded band, red to green: 1.27 before, 1.48 now, 2.01 on the plate. Still half as
  bright as the plate's (67 against 136 of 255). The rest is her dark paint, and light a real evening wouldn't give.
- **Step 2, if wanted:** the glitter's light on the sunny side. It is missing today, because the sun is left out of the sky that lights things.
- **L5, later:** light from the sunlit deck and sails onto rails and people.

## Fourth round: `m2/l2c-overcast`, beside plate 9
From `m2/water-taa`. Colder, deeper clouds from the same scan, real blacks, corners that ground things. Each light may have its own `grade`.
- Pictures, numbers and the faults that remain, worst first: `render/l2c/` on `m1/evidence`.
- Round two: drizzle, wet surfaces, air that stays clear near the camera, a sky as gray and as deep as the plate's on both sides.
  Wetness makes grass shine like a mirror (`surface.wesl`), so it stays low (0.2). Also left: the lowest sky is 20 levels too bright, drizzle falls through roofs.
- Still pictures average their frames evenly after a cut. Render's `m2/l2-fewer-pixels` builds on the smoothing with its own pass.
- Corner darkening is stronger in every light now. Noon and golden were looked at too, and gain from it.
- Order of the branches: `m2/l2-l13-sky-camera` (PR #69), `m2/l2b-golden-sky`, `m2/water-taa`, `m2/l2c-overcast`. Each contains the one before.

## Next: review of `m2/l2-l13-sky-camera` at 1e798f2 (fix there, then merge up through the branches)
Fixed in PR #69, except the open box.

MUST
- [x] **The studio gives wrong pictures in a scene with a look.** `cinema/mod.rs` sets the sun once at `PostStartup`, but turns the sky with the
  light that is asked for. `snap --light noon` leaves the ship in evening sun, `--off shadows` keeps shadows, and Low then `--quality medium`
  gets no lead-up (15% of pixels differ). Load sky and sun again together, or refuse. Run `light_the_world` again when `Look` or `Without`
  changes. Decide `run_up` per picture in `capture.rs`.
- [x] **Sky files accept broken suns:** lux NaN or negative, color 0, elevation NaN. They must be finite and in range, and the height check
  must fail on NaN (`cinema/mod.rs`, `cinema/file.rs`).
- [x] Merge `main`. Medium has three shadow maps, plus the one for close-ups.

SHOULD
- [x] When the origin moves, smoothing starts over: one frame of brighter ropes, and water detail jumps by 38%. Shift last frame's camera and
  objects by the same step.
- [x] A shot depends on what was asked before it (1.5% of pixels), and time 0 has no motion. Replay the lead-up, or warn in `shots.json`.
- [x] "99% of the water's detail" holds only against one frame. Against 9 times the pixels it is 67%. Correct the evidence and wherever it is
  repeated.
- [x] `m2/water-taa`: a small test that water keeps less history, and one that both shaders mean the same alpha.

Water: don't use `water.patch` from the evidence where there is a shore. Alpha 2 draws dark streaks in the shallows, so Ocean adds alpha up
instead. Ocean's `m2/l8b-richer-water` still lacks the finer ripples (1.5 instead of 0.5 times `view.mip_bias`).

Then the light, the biggest gap in the picture (`sim/together/r2-a-golden-beside-target.jpg` on `m1/evidence`, against plate 1):
- The sun low behind her on the left in view A, a bright hazy horizon, big lit clouds all round. Ours is lit from the front under plain blue.
  Horizon at left (158,163,166), the plate's (234,204,163). Find a CC0 scan like that.
- A paler `sun_color` than (1.65, 0.89, 0.21). Haze that brightens the horizon and softens the far hills.
- Overcast: the review saw it before the fourth round (too bright, too pink, top of the sky 207 against 195). Compare again. It suggests
  `ev100` near 11.2.
