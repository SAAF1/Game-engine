# S2: Ships, crates and cannon

- **Status:** OPEN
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
*(keep this current: what is done, what is next, PR link, evidence)*
