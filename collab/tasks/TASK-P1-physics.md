# P1: Physics crate

- **Status:** OPEN
- **Owner:** Physics lane
- **Gates:** 6 (static and rolling deck), 7 (single hull)
- **Owns:** `crates/eng-physics/`
- **Depends on:** Foundation

## Goal
`World`, implementing `PhysicsApi` from the [interfaces](../../docs/specs/M1-INTERFACES.md) on `oxijolt` 2.0.1.

## Build
- Every method, except characters may be basic until P2.
- Mass scaling hidden inside the crate: 1 Jolt unit = 10 kg, for masses, forces, impulses, inertia and character strength.
- Penetration slop of 1 mm.
- Collision layers, so projectiles, debris and sensors behave sensibly.
- Contacts in a deterministic order.

## Done when
- [ ] A 3,500 t body can be created and responds correctly to a known force
- [ ] Scaled and unscaled results match for a body under 1,000 t
- [ ] Static-deck crates sleep
- [ ] Rolling-deck crates pass gate 6
- [ ] 100/100 cannonballs hit a moving kinematic plank
- [ ] Two runs with the same inputs are identical
- [ ] Removing bodies mid-run is safe

## Known facts
- See the limits and test numbers in [ADR-002](../../docs/decisions/ADR-002-jolt-physics-oxijolt.md) and the [spec](../../docs/specs/SPEC-M1-sea-legs-and-iron.md#early-test-results-2026-12-24).
- `oxijolt` keeps its vector and quaternion rotation helpers private; convert to glam.
- Convert outputs too: `Contact.impulse` and anything else with mass in it must be multiplied by 10 on the way out.
- Turn on `oxijolt`'s `glam033` feature. Bevy 0.20.1 uses glam 0.33, so types convert directly.
- A recentred hull needs `Shape::new_offset_center_of_mass`, because Jolt otherwise works out the centre of mass from the shape.

## Progress and result
*(keep this current: what is done, what is next, PR link, evidence)*
