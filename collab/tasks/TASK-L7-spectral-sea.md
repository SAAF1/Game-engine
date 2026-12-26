# L7: Spectral sea

- **Status:** IN REVIEW
- **Owner:** the L7 thread
- **Gates:** Milestone 2's 7 and 8
- **Owns:** `crates/eng-ocean/`, and in `crates/eng-bevy/src/water/`: `sea.rs`, `tests/wind.rs` and small edits elsewhere
- **Branch:** `m2/l7-spectral-sea`

## Goal
A real wind-sea spectrum instead of three waves, the same for physics and pictures.

## Done when
- [x] Spectrum, swell, checks, and a quick exact sum on the CPU: [eng-ocean](../../crates/eng-ocean/README.md#a-sea-made-by-a-wind)
- [x] Drawn against simulated height within 5 cm up to 150 m: `water/tests/wind.rs`. Worst 42 mm in 22 views of 360 lines, 48 mm at 1080 lines. Further away it missed gate 5 until the grid in view (`m2/l7d-view-grid`)
- [x] Milestone 1's physics gates on the new sea: `crates/eng-sim/tests/wind_sea.rs`. Seeds were picked so that crates do reach the people; 72 runs over 12 seeds never failed for another reason
- [x] Every older gate and test still passes (`cargo xtask check --all`)
- [x] Before and after pictures on `m1/evidence` under `ocean/l7/`: noon, sunset and overcast, from water level and a deck

## To go on from here
- **Paused on 2026-12-26 for the owner's review.** #29 is approved and the coordinator merges it. The short waves are on `m2/l7e-chop`: they draw and move ships soundly in the 12 m/s sea (10 mm nearby, 0.82 pixels through 2.5 degrees, 10 mm beside hulls, motion vectors right). A full `check --all` hasn't run on that branch.
- **Next there:** (1) 20 m/s over 20 km misses the gate, up to 5.5 pixels from 3 m up at 2.5 degrees; rare pixels, so probably a crest the walk steps over. (2) 30 m/s now passes every lens (0.74 pixels, 12 mm), so correct its row in REQ-gate-5-water and the load warning. (3) The water tests got slower with chop. (4) Write down the motion buffer's 11 MB, 67 MB in all. (5) Then the full check, notes and the PR.
- **Now:** PR #29 (`m2/l7-spectral-sea`) holds everything on top of `main`: the wind's sea, whitecaps by wind, the grid in view (how it works is at the top of `view_grid.rs`), quicker water tests (#121), and #88. Its first review is answered; the same reviewer reads the fixes next.
- **After it:** the short waves on `m2/l7e-chop`: they work in physics and pictures. Still to do there: merge #29's last fixes, the full check, pictures, notes.
- **Not done:** a wind's sea with a shore keeps the mesh. The grid could also draw hand-written seas, which would cure the rough test sea in [REQ-gate-5-water](../requests/REQ-gate-5-water.md). The Render lane asks for true motion of the water in the motion vectors.
- **Then short waves of 2 to 10 m with real shape:** one repeating tile of heights, worked out once on the CPU and read by physics and pictures. Rerun the physics gates.
  The grid can carry them: near rings are at most 2 to 4 m apart now and need to be closer for this.
- **Later:** Low could use fewer points (`FAR_ERROR`). Time on a real GPU is not measured.
- A cloud machine first needs: `mold mesa-vulkan-drivers libvulkan1 libwayland-dev libxkbcommon-dev libxkbcommon-x11-0 libudev-dev libasound2-dev libx11-dev pkg-config`
- Pictures: `cargo xtask shot scenarios/sea.scenario.ron --stand-ins --light sunset`. For "before", point its `sea` at `m1.sea.ron`.
- Reference photos, public domain, NOAA: [force 5](https://commons.wikimedia.org/wiki/File:Beaufort_scale_5.jpg), [force 6](https://commons.wikimedia.org/wiki/File:Beaufort_scale_6.jpg). `m2.sea.ron` is force 6.
- "Wind speed" means the same here and in `eng-env`: `wind_speed_10m`, 10 minute mean, 10 m up. Directions are where it blows to.
