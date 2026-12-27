# Live scene for a Mac

`@saaf1` asked for the ship at sunset to look around in on their own Mac. No game in it.

- The scene is `scenarios/live_sunset.scenario.ron`. `eng-view --around` has the camera for the mouse (`crates/eng-bevy/src/orbit.rs`), and sails on after the end of the scenario.
- `scenarios/live_sunset.tour.ron` lists the stops for the space bar. `crates/eng-bevy/src/show.rs` has the tour and the keys that switch light, quality and effects.
- `cargo xtask package --live` packs it. It needs the ship, shore and man in `out/` first: see 2C in [`docs/LIVE-SCENE.md`](../../docs/LIVE-SCENE.md).
- `.github/workflows/live-scene.yml` builds it on a Mac when `.github/live-scene.txt` changes on this branch. The result is an artifact of the run, not a release.
- It stands on `m2/evening-pictures`, which never goes into `main`. The helm in `eng-sim`, `orbit.rs` and the package option could go in as their own PR.

Known: she sails her course whatever the wind says. The near water is soft, the spray looks like torn paper, and the man's sleeve and hand need work.
