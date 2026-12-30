# Milestone 1: Sea Legs & Iron

- **Status:** Accepted
- **Goal:** prove the riskiest parts together, early, in one small playable scene.

How it gets built: [build plan](./M1-BUILD-PLAN.md). Exact sizes, sea state and tolerances: [fixed definitions](./M1-INTERFACES.md#fixed-definitions).

## Scope
- A dynamic ~3,500 t hull with a walkable, concave deck and a dry interior (ocean masked out).
- A second floating hull carrying a 5 cm target plank.
- A Gerstner `OceanField` shared by the visuals and our multi-point buoyancy.
- Ten 20 kg crates, one walking character, one cannon firing at 400 m/s.
- `tools/cooker`, `xtask` and the `eng-bevy` bridge.
- Bevy Remote Protocol, dev builds and localhost only.
- A silent dev-only snapshot key (F9): writes a PNG and a text file with camera, seed, time, scene, settings and commit. Nothing appears on screen. A command reopens that view.

**Beside the milestone:** the one-sailor test ([C1](../../collab/tasks/TASK-C1-character-workshop.md), [C2](../../collab/tasks/TASK-C2-character-rendering.md)). No gate depends on it.

**Out of scope:** FFT ocean, sails, breaking wood, weather, audio, crew AI, feedback UI.

## Gates

| # | Gate | Pass means |
|---|---|---|
| 1 | Architecture | Simulation crates have no Bevy dependency. A tiny external project builds against the engine and displays an engine shader. |
| 2 | CI | Checks pass on Linux, macOS arm64 and Windows, including `xcrun metal` and `dxc` shader compilation. The macOS job prints its GPU adapter and tries one render; record the result either way. |
| 3 | Cooker | `victory.glb.gz` and a generated test character load in Bevy 0.20.1. The character is tested in public CI; Victory is private, so it is tested in a cloud thread and only the result is recorded. The character keeps every skin, animation and face shape, and its animated poses match the source within tolerance. |
| 4 | Buoyancy | The hull settles within 15 cm of the calculated waterline and stays bounded for 10 minutes with no NaNs. |
| 5 | Water agreement | Rendered and simulated wave height differ by ≤ 5 cm up to 50 m from the camera, and within 5 m of everything that floats at any distance. Elsewhere by ≤ 50 cm up to 150 m, and by at most three pixels on screen at 1080 lines beyond, also through a spyglass. All of it also 100 km from the world origin. See below. |
| 6 | Crates | See below. No crate passes through the deck or hull. |
| 7 | Cannon | With both hulls moving, 100/100 shots register a hit on the plank at the expected point. The ball may pass through afterwards. |
| 8 | Character | 5 minutes standing and walking in a set sea state with no falls through the deck. Standing drift relative to the deck ≤ 5 cm over 30 s. Report the share of ticks not grounded. |
| 9 | Dry hull | The below-deck view has 0 ocean pixels inside the hull, measured with an ID mask. |
| 10 | Agent tools | `shot`, `compare` and snapshot reopen work. Images are compared with a tolerance on a pinned Mesa version. |
| 11 | M1 readiness | A Mac build is downloadable from CI, stays within the Low budgets, and includes a one-command benchmark. Target: ≥ 60 FPS at 1080p on Low. Reported as "not measured" until `@saaf1` runs it, and **doesn't block the milestone**. |

### Gate 5: water agreement
The limit was 5 cm everywhere. On 2026-12-25 `@saaf1` was asked in chat: "Do you approve all three: the physics library fix, our own sound mixer, and the one-pixel rule for distant water?" and answered "approved all three" (passed on by the coordinator).

**Loosened on 2026-12-27.** It was 5 cm up to 150 m from the camera and one pixel beyond. Finding water that exact cost 114 ms a picture on an M1 Pro, and nobody could see it from the deck. `@saaf1` was asked in chat: "Do you approve loosening the water accuracy rule to 50 cm between 50 and 150 m from the camera and 3 pixels beyond 150 m, only where nothing floats and only if before/after pictures look the same?" and answered: "You have my permission to loosen the accuracy as long as it's not going to have negative repercussions on our ability to do physics later on. […] And number two, as long as it doesn't look bad". So two conditions belong to the gate:
- **Physics never reads the drawn water.** What floats, swims, gets wet or is hit asks `eng-ocean`, which stays exact everywhere. Whatever touches the water gets the 5 cm where it does.
- **It must not look worse.** Before/after pictures, from the deck, zoomed in at a far ship, and moving, have to look the same.

- **Error in pixels:** the difference in height at the same place, divided by what one pixel covers at that distance.
- **Every water pixel counts**, the worst one too, and also on crests seen edge-on.
- **A spyglass** is a lens of 5 or 2.5 degrees. The normal lens is 50 degrees.
- **It is judged on the test sea,** `m1.sea.ron`, at the world's origin and 100 km out, and passes there. A steep breeze still misses by 4% of a pixel, and some of the breeze and the swell isn't measured yet: [`REQ-gate-5-water`](../../collab/requests/REQ-gate-5-water.md).

### Gate 6: crates
Penetration slop is about 1 mm.
- **Static deck:** all crates fall asleep.
- **Floating hull, calm sea:** crates stay at rest relative to the deck, ≤ 5 mm/s. They are **not** expected to sleep, because wave forces keep the hull and everything resting on it awake.
- **Rolling deck (15° roll, 6° pitch):** contact depth p99 ≤ 5 mm once settled, ≤ 10 mm while moving. Always report the maximum. Fail if overlap stays above 20 mm for more than 0.25 s; single impact spikes are allowed.

## Speed of checks
- `cargo xtask check` aims for under 10 s for simulation crates on a warm build. Bevy crates and cold builds take longer and get a separate CI job.
- The 5 and 10 minute runs live in `cargo xtask sim --soak`: on PRs that touch physics, ocean or the character, and at the milestone.

## Early test results (2026-12-24)
Throwaway tests with oxijolt 2.0.1 on Linux x86_64, double precision. They guide the gates; they don't replace them.

| Test | Result |
|---|---|
| 3,500 t body | Refused: `oxijolt` caps mass at 1,000 t |
| Same hull with a 10 kg internal mass unit | Works; hull motion matched a build with the cap raised |
| Compound box hull, 60-point buoyancy, flat sea | Settled about 1 mm from the calculated height |
| Crates on a static deck, slop 1 and 2 mm | Asleep |
| Crates on the floating hull, flat sea, 60 s | Never slept; speed about 0.35 mm/s |
| Crates on the floating hull, waves, 7.8° max tilt, 5 min | p99 1.39 mm, max 86 mm, none lost |
| Standing character, same waves | Stayed aboard; drift up to 4.7 cm; not grounded for about 9% of ticks |
| Standing character, 20° max tilt | Stayed aboard; drift up to 9.7 cm |
| Hull released at a 20° heel, centre of mass 5 m below deck | Returned to level at the calculated 4.36 m draft |
| Same, with the centre of mass 3 m below deck | Settled at a 24° list |
| Same as the first, but buoyancy applied at the bottom of each column | Capsized |
| 400 m/s ball, static 5 cm plank | 100/100 caught with `LinearCast`, 2/100 with `Discrete` |

The character used a very simple controller, so the drift and grounding numbers are a starting point. The drift gate is tight and will need real controller work. Bevy and cooker results are in the [build plan](./M1-BUILD-PLAN.md#measured-on-a-cloud-machine-2026-12-24). Not tested: CoACD on real ships, moving targets, any GPU.
