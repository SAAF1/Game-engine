# Milestone 1: gate table

- **Status:** Living document. Every number was measured on 2026-12-25 on a cloud machine, unless it says otherwise.
- **What passing means:** [SPEC-M1](./SPEC-M1-sea-legs-and-iron.md#gates). The exact limits for gates 4, 6, 7 and 8 are in [`sandboxes/naval`](../../sandboxes/naval/src/lib.rs).
- After a change, run the command again and update the row. Never copy a number forward.

| # | Gate | State | Today's number | Command that proves it |
|---|---|---|---|---|
| 1 | Architecture | **Pass** | No simulation crate reaches Bevy. The external project builds through git and draws the engine's water | `cargo xtask check` and `cargo xtask external` |
| 2 | CI | **Pass** | All six jobs green on S2's code ([run](https://github.com/SAAF1/Game-engine/actions/runs/51730267469)): Linux, macOS arm64, Windows, `metal` and `dxc`. The Mac runner has a usable virtual GPU ([ADR-004](../decisions/ADR-004-gpu-less-dev-and-fidelity-tiers.md)). Runs on `main` are sometimes cut short by scarce Mac machines | CI |
| 3 | Cooker | **Pass**, Victory not rerun | 36 of 36 cooker tests. The test character is at most 0.001 mm off in Bevy, Victory 0.008 mm: both from [A1](../../collab/tasks/TASK-A1-cooker.md), Victory in a private thread | `npm test --prefix tools/cooker` and `cargo xtask check --all` |
| 4 | Buoyancy | **Pass** | 0.3 mm from the waterline (limit 15 cm). 10 minutes in the rough sea: at most 14.5° of heel and 2.9 m off calm, no NaNs | `cargo xtask sim --soak` |
| 5 | Water agreement | **Pass** | In the test sea, at the origin and 100 km out: 22 mm within 150 m of the camera and 20 mm beside hulls (limit 5 cm). Everywhere else 0.90 pixels through a normal lens and 0.21 through both spyglass lenses (limit 1). Not part of the gate: a steep breeze misses with 1.037 pixels through a normal lens 100 km out, and a long swell isn't measured beside hulls yet: [REQ-gate-5-water](../../collab/requests/REQ-gate-5-water.md) | `cargo test -p eng-bevy --lib -- --nocapture open_water beside_a_hull` |
| 6 | Crates, static deck | **Pass** | All ten asleep within 10 s | `cargo test -p eng-physics --test crates` |
| 6 | Crates, calm sea | **Pass** | 0.3 mm/s (limit 5) | `cargo xtask sim --soak` |
| 6 | Crates, rolling deck | **Pass** | Moving p99 4.1 mm (limit 10), settled p99 1.0 mm (limit 5), largest 18.1 mm, never over 20 mm. 10 minutes: the same | `cargo test -p eng-physics --test crates -- --include-ignored --nocapture` |
| 6 | Crates, rough sea | **Pass** | Four starting places: moving p99 at most 1.7 mm, settled 1.0 mm, largest 12.0 mm, none lost | `cargo xtask sim --soak` |
| 7 | Cannon | **Pass** | 100 of 100 on the plank, worst error 56 mm (limit 10 cm), both hulls moving | `cargo xtask sim --soak` |
| 8 | Character | **Pass** | Seven scenes of 10 minutes: no measurable drift (limit 5 cm), 0% of ticks not grounded, nobody fell. Crates get up to 5 cm into people. No crate leaves the ship | `cargo xtask sim --soak` |
| 9 | Dry hull | **Pass** | 0 water pixels inside, also below deck and at a 69° list | `cargo test -p eng-bevy water -- --nocapture` |
| 10 | Agent tools | **Pass** | `shot`, `compare`, `video` and reopening a snapshot work | `cargo xtask shot scenarios/m1.scenario.ron` |
| 11 | M1 readiness | **Not measured** | The [speed test](https://github.com/SAAF1/Game-engine/releases/tag/speed-test) is published: one line in Terminal, about 4 minutes. It ran twice on GitHub's Mac, which is too slow and uneven to count. Real M1 speed waits for `@saaf1` and doesn't block the milestone | `cargo xtask package --speed-test` |

Gates 4 and 6 to 8 run in [`m1_rough.sea.ron`](../../sandboxes/naval/scenarios/m1_rough.sea.ron): the test sea, `m1.sea.ron`, with waves 1.85 times as high that come more from the side. Since waves push a hull the way real ones do, the test sea alone tilts the test hull by only 6° and hardly moves a crate. Gate 5 uses the test sea. No gate uses the gentle sea of the scene below.
Gates 4, 6, 7 and 8 use the fixed test hull. The brig below is what people see, not what the gates judge.

## The final scene
`scenarios/m1.scenario.ron`: two of the cooker's brigs, ten crates, a broadside of six shots and three people, for 60 s. `m1_stress.scenario.ron` is the same in the full test sea. Checked on every `cargo xtask check`.

| | Gentle sea (waves 0.4 times as high) | Test sea |
|---|---|---|
| Largest heel | 6.0° | 12.2° |
| Shots on target | 6 of 6, worst 7 mm | 6 of 6, worst 19 mm |
| Crates | Stay within 1 mm. One rocks at 12 mm/s | Stay within 4 mm. None falls |
| People, drift while standing | None measurable | None measurable |

- **Contact sheet:** `cargo xtask shot scenarios/m1.scenario.ron` draws ten views: both ships, waterline, deck, below deck, crates, from above, broadside, hits, far water, and a spyglass.
- **Video:** the camera `film` flies a 25 s path. `cargo xtask video scenarios/m1.scenario.ron --camera film --seconds 25`.

### What is missing or doesn't fit yet
- **Guns are missing:** there is no model of a cannon, and no flash or smoke, so a broadside is six small black dots. Their marks show on the target.
- **The three people are the same man,** and he stands upright while the deck tilts.
- **No plank on the target.** The spec's second hull carries a 5 cm plank, but the cooked brig has none. Gate 7 still uses the plank, on the test hull.
