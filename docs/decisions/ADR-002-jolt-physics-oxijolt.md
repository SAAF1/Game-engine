# ADR-002: Jolt Physics 5.7 via `oxijolt` 2.0.1

- **Status:** Accepted. [ADR-012](./ADR-012-carry-a-patched-oxijolt.md) adds a small patch of ours
- **Date:** 2026-12-24
- **Deciders:** `@saaf1`, `@gemini`, `@claude`

## Summary
Use Jolt through the `oxijolt` crate, behind our own `eng-physics` facade. It has the features ships and sailors need. It is also a very young crate, so we pin it and test it hard.

## Decision
1. Pin `oxijolt` 2.0.1 with `double-precision`. Turn on `cross-platform-deterministic` only if something needs it.
2. Only `eng-physics` touches `oxijolt`. It takes and returns kilograms, newtons and metres.
3. **Scale mass internally: 1 Jolt mass unit = 10 kg**, applied to every mass, force, torque, impulse, inertia, density and character strength. This raises the ceiling to 10,000 t.
4. Set penetration slop to about 1 mm (Jolt's default is 20 mm).
5. Write our own buoyancy, sails (XPBD) and fracture logic.

## Limits we know about
- **1,000 t mass cap** (`limits::MAX_MASS`), enforced by the wrapper. A 3,500 t hull is refused without the scaling above.
- **Buoyancy** takes one flat water surface per call, so long hulls in waves need our multi-point version.
- **Continuous collision** sweeps movement, not rotation. Fine for round shot, not for spinning debris.
- **Nothing resting on a floating hull sleeps**, because wave forces keep the hull awake. Lashed or fixed cargo should be part of the hull shape, and loose props need a budget.

Test numbers are in [the Milestone 1 spec](../specs/SPEC-M1-sea-legs-and-iron.md#early-test-results-2026-12-24).

## Alternatives considered
**Rapier** is pure Rust and much more established, but lacks Jolt's ragdolls, soft bodies and full character controller. `oxijolt`'s [own comparison](https://github.com/pockerhead/oxijolt/blob/main/docs/comparison.md) used oxijolt **1.0.0 with Jolt 5.6**, not the version we pin:

| Scene | Result |
|---|---|
| Box stacks | Rapier 1.9–2.2× faster |
| Large pyramid | Rapier 1.3–1.85× faster, but its deepest boxes sank 47 cm; only oxijolt stayed within quality bounds |
| Fixed joints | oxijolt 1.1–2.1× faster |
| Ball joints, 8–16 threads | Rapier 3.4–4.3× faster |
| Capsule heap | 12 of 3,008 capsules went through the ground in oxijolt |
| Plank towers | Collapse in oxijolt |
| Memory, 4 threads | oxijolt uses 36–54% of Rapier's |

Overall, each kept 7 of 10 scenes within bounds at matched settings.

**PhysX 5 and Bullet** were not evaluated in depth.

## Consequences
- **Good:** character controller, compound shapes, ragdolls and soft bodies without writing them ourselves.
- **Risk:** the crate was first published in October 2026. If it stalls, we fork it. Moving to Rapier would be real work, not a drop-in swap.

## Revisit if
A Milestone 1 physics gate can't be met, or the crate stops being maintained.
