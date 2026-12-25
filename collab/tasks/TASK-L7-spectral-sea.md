# L7: Spectral sea

- **Status:** IN REVIEW
- **Owner:** the L7 thread
- **Gates:** Milestone 2's 7 and 8
- **Owns:** `crates/eng-ocean/`, and in `crates/eng-bevy/src/water/`: `sea.rs`, `tests/wind.rs` and small edits elsewhere
- **Branches:** `m2/l7-spectral-sea`, then `m2/l7b-whitecaps`

## Goal
A real wind-sea spectrum instead of three waves, the same for physics and pictures.

## Done when
- [x] Spectrum, swell, checks, and a quick exact sum on the CPU: [eng-ocean](../../crates/eng-ocean/README.md#a-sea-made-by-a-wind)
- [x] Drawn against simulated height within 5 cm up to 150 m: `water/tests/wind.rs`. Worst 41 mm in 22 views
- [x] Milestone 1's physics gates on the new sea: `crates/eng-sim/tests/wind_sea.rs`. Seeds were picked so that crates do reach the people; 72 runs over 12 seeds never failed for another reason
- [x] Every older gate and test still passes (`cargo xtask check --all`)
- [x] Before and after pictures on `m1/evidence` under `ocean/l7/`: noon, sunset and overcast, from water level and a deck

## To go on from here
- **PR #29** (`m2/l7-spectral-sea`): in review. **Don't push there before the coordinator's verdict.** Then one push with: the review's findings, the clashes with #24 in `grid.rs` and `mod.rs` (branch `m2/together` shows how), and in `eng-sim/tests/wind_sea.rs` at most 5 tries, with every skipped sea visible in CI's log.
- **Second PR** (`m2/l7b-whitecaps`, no PR yet): foam coverage by wind, sharp crests on short waves, gate 5 from 4 to 20 m/s. The mirror and wake (`m2/l8a-living-water`) are merged in, and all water tests pass. Next: judge 10 s sequences at 3, 7, 12 and 20 m/s, name what looks wrong, evidence pictures, PR.
- Merge order for `water/`: #26, L8a, #29, L7b, L2.
- L7 writes where and how much water breaks (`breaking` in the shader), the Ocean lane how foam looks and lingers.
- A cloud machine first needs: `mold mesa-vulkan-drivers libvulkan1 libwayland-dev libxkbcommon-dev libxkbcommon-x11-0 libudev-dev libasound2-dev libx11-dev pkg-config`
- Then the unticked boxes above, in order. `GATE_NUMBERS` in the eng-ocean README is waiting for the second.
- Pictures: `cargo xtask shot scenarios/sea.scenario.ron --stand-ins --light sunset`. For "before", point its `sea` at `m1.sea.ron`.
- Reference photos, public domain, NOAA: [force 5](https://commons.wikimedia.org/wiki/File:Beaufort_scale_5.jpg), [force 6](https://commons.wikimedia.org/wiki/File:Beaufort_scale_6.jpg). `m2.sea.ron` is force 6.
- "Wind speed" means the same here and in `eng-env`: `wind_speed_10m`, 10 minute mean, 10 m up. Directions are where it blows to.
