# L7: Spectral sea

- **Status:** IN PROGRESS
- **Owner:** the L7 thread
- **Gates:** Milestone 2's 7 and 8
- **Owns:** `crates/eng-ocean/`, and in `crates/eng-bevy/src/water/`: `sea.rs`, `tests/wind.rs` and small edits elsewhere
- **Branch:** `m2/l7-spectral-sea`, no PR yet

## Goal
A real wind-sea spectrum instead of three waves, the same for physics and pictures.

## Done when
- [x] Spectrum, swell, checks, and a quick exact sum on the CPU: [eng-ocean](../../crates/eng-ocean/README.md#a-sea-made-by-a-wind)
- [x] Drawn against simulated height within 5 cm up to 150 m: `water/tests/wind.rs`. Worst 41 mm. Straight down from 100 m misses it: 133 mm, 0.4 pixels
- [ ] Milestone 1's physics gates on the new sea: `crates/eng-sim/tests/wind_sea.rs`
- [ ] Every older gate and test still passes (`cargo xtask check --all`)
- [ ] Before and after pictures on `m1/evidence` under `ocean/l7/`: noon, sunset and overcast, from water level and a deck

## To go on from here
- **Now:** the first pictures looked no better than the old sea, only combed: 64 ripples between 10 m and 4 cm are far too few. Replacing them by three small tiles of slopes (`water/ripples.rs`), transformed on the CPU each frame. Ripples only tilt the light, so nothing measured so far changes.
- A cloud machine first needs: `mold mesa-vulkan-drivers libvulkan1 libwayland-dev libxkbcommon-dev libxkbcommon-x11-0 libudev-dev libasound2-dev libx11-dev pkg-config`
- Then the unticked boxes above, in order. `GATE_NUMBERS` in the eng-ocean README is waiting for the second.
- Pictures: `cargo xtask shot scenarios/sea.scenario.ron --stand-ins --light sunset`. For "before", point its `sea` at `m1.sea.ron`.
- Reference photos, public domain, NOAA: [force 5](https://commons.wikimedia.org/wiki/File:Beaufort_scale_5.jpg), [force 6](https://commons.wikimedia.org/wiki/File:Beaufort_scale_6.jpg). `m2.sea.ron` is force 6.
- "Wind speed" means the same here and in `eng-env`: `wind_speed_10m`, 10 minute mean, 10 m up. Directions are where it blows to.
