# S2: Ships, crates and cannon

- **Status:** CLAIMED
- **Owner:** Sim lane, same thread as S1
- **Gates:** 4, 6, 7
- **Owns:** `crates/eng-sim/`, `scenarios/`
- **Depends on:** S1, P1, O1

## Goal
The Milestone 1 scene running as pure simulation, passing its physics gates.

## Build
- The test hull and target hull from the [fixed definitions](../../docs/specs/M1-INTERFACES.md#fixed-definitions).
- Scenarios for calm sea, test sea, cannon volley and the full scene.
- Firing as defined in the interfaces: the ball inherits the ship's velocity at the muzzle, and the ship gets the recoil.
- One gate test per physics gate, with short versions in `check` and full ones in `--soak`.

## Done when
- [ ] Gates 4, 6 and 7 pass on the floating hulls
- [ ] The test hull returns to within 1° of level from a 20° heel in calm sea
- [ ] A 10-minute run stays stable
- [ ] Time per simulation step is reported

## Known facts
- Crates on a floating hull never sleep, because buoyancy keeps the hull awake. That is expected; the gate checks that they stay still.
- The test hull needs its ballast. With the centre of mass 5 m below the deck it recovered from a 20° heel to level. At 3 m below it settled at 24°, and at deck height it capsized.

## Progress and result
Built on the P1 and O1 branches. `cargo xtask sim` plays all gate scenes, `--soak` for 10 simulated minutes each. Results of `--soak` on a cloud machine:

| Scene | Result | Limit |
|---|---|---|
| Calm: distance from the waterline | 0.3 mm | 15 cm |
| Calm: fastest crate across the deck | **Fails:** 36 mm/s. About 1 mm/s with 20 velocity steps | 5 mm/s |
| 20 degree heel in calm sea | Back to 0.001 degrees | 1 degree |
| Test sea: heel, height off calm | 8.4 degrees, 1.8 m | 45 degrees, 4 m (our own reading of "bounded") |
| Test sea: crates | None lost. Overlap p99 1.0 mm, single spikes to 156 mm, never over 20 mm for more than 0.03 s | 0.25 s |
| Volley, both ships in the test sea | 100/100, worst error 46 mm | 10 cm |
| Time per step, optimised build | 0.05 to 0.18 ms, longest 2.1 ms | Reported only |

- **Waiting for:** `velocity_steps(20)` in `eng-physics`, asked for through the coordinator, and for P1 and O1 to merge. Then rerun and open the PR.
- **Seen, not explained:** crates in calm sea creep about 0.12 mm/s along the deck, 7 cm in 10 minutes.
- `FireAt` is a new event: a gunner who aims at a point on another ship. A fixed direction would miss as the ships roll.
