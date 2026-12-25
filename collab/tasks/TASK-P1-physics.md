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
| Rolling deck, crates moving over 0.1 m/s, 8 starting phases of 30 s | p99 1.0 to 4.1 mm by phase, limit 10 mm. Max 18.1 mm |
| Same, once settled (after 5 s) | p99 at most 1.0 mm, limit 5 mm. Max 5.4 mm |
| Longest overlap over 20 mm | None |
| Rolling deck, 10 minutes | Moving p99 4.1 mm. No crate left the deck |
| Hull floating in calm water, 5 stack positions | Fastest crate after 5 s: 0.55 mm/s, limit 5 mm/s |
| Static deck | All ten asleep within 10 s |
| Cannon, moving kinematic plank | 100/100, worst error 9.2 mm |
| Time per step, hull and ten crates | About 0.1 ms, on one thread |

Choices the spec left open:
- **Deck periods:** 10 s roll, 7 s pitch, turning about the hull's centre of mass.
- **4 collision steps per `DT`.** With one, crates that fell over sank up to 144 mm in for a step or two, and the moving p99 was up to 42 mm. Sliding crates were fine (under 8 mm). Continuous collision for crates changed nothing, because Jolt doesn't sweep rotation. A larger speculative distance alone helped, but not in every phase.
- **20 velocity steps**, found by the Sim lane. With Jolt's 10, stacks kept rocking on a floating hull: up to 12 mm/s here, and 42 mm/s with one collision step. 40 was calmer still (0.05 mm/s) but isn't needed.
- **One thread.** Same results as with Jolt's thread pool in half the time for this scene (0.10 against 0.23 ms). Worth measuring again when scenes hold hundreds of moving things.
- **Rounded edges.** Jolt rounds box edges, so the visible corner of a crate can sink further into the deck than its contact depth says. The reviewer measured a worst p99 of 13.4 mm, and 22 mm once, while crates tumbled. The gate measures contact depth, so this isn't a failure.
- **Depths count touching pairs only.** Pairs with a gap over 0.1 mm are left out, and a pair counts once per `DT`, at its deepest.
- **Impulse of a new contact** is computed here for the two bodies alone. For a swept ball it is its change of momentum. Jolt's own estimate was up to 80 times too small for those.
- **Characters** are basic here; P2 does them properly.
