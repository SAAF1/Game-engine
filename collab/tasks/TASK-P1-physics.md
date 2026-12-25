# P1: Physics crate

- **Status:** IN REVIEW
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
- [x] A 3,500 t body can be created and responds correctly to a known force
- [x] Scaled and unscaled results match for a body under 1,000 t
- [x] Static-deck crates sleep
- [x] Rolling-deck crates pass gate 6
- [x] 100/100 cannonballs hit a moving kinematic plank
- [x] Two runs with the same inputs are identical
- [x] Removing bodies mid-run is safe

## Known facts
- See the limits and test numbers in [ADR-002](../../docs/decisions/ADR-002-jolt-physics-oxijolt.md) and the [spec](../../docs/specs/SPEC-M1-sea-legs-and-iron.md#early-test-results-2026-12-24).
- `oxijolt` keeps its vector and quaternion rotation helpers private; convert to glam.
- Convert outputs too: `Contact.impulse` and anything else with mass in it must be multiplied by 10 on the way out.
- Turn on `oxijolt`'s `glam033` feature. Bevy 0.20.1 uses glam 0.33, so types convert directly.
- A recentred hull needs `Shape::new_offset_center_of_mass`, because Jolt otherwise works out the centre of mass from the shape.

## Progress and result
Done on `m1/P1-physics`. Run `cargo test -p eng-physics -- --nocapture` for the numbers.

| Check | Result (2026-12-25, cloud machine) |
|---|---|
| Rolling deck, 8 starting phases, 30 s each | First 5 s: p99 2.3 to 7.0 mm, max 144 mm. After that: p99 at most 1.14 mm, max 9.34 mm |
| Longest overlap over 20 mm | 0.033 s |
| Rolling deck, 10 minutes | After 5 s: p99 1.01 mm, max 1.95 mm. No crate left the deck |
| Static deck | All ten asleep within 10 s |
| Cannon, moving kinematic plank | 100/100, worst error 15.8 mm |

Choices the spec left open:
- **Deck periods:** 10 s roll, 7 s pitch, turning about the hull's centre of mass.
- **"While moving"** is read as the first 5 s, when the stacks topple. A five-high stack can't stand at 15 degrees.
- **8 position steps** instead of Jolt's 2. With 2, some starting phases reached p99 13.6 mm.
- **Impulse of a swept ball** comes from its change of momentum. Jolt's own estimate was up to 80 times too small.
- **Characters** are basic here; P2 does them properly.
