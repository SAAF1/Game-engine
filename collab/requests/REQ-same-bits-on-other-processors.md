# REQ: The same build gives other bits on another kind of processor

- **Status:** OPEN, to be done when multiplayer needs it, or saves that move between computers
- **From:** Coordinator, found in CI. Facts gathered by the Physics lane
- **Engine revision:** `555bf4f` and later
- **Crate:** `eng-physics`, `eng-ocean`

## Problem
CI's Linux machines give two sets of fingerprints for the same gates. This is no fault: [ADR-010](../../docs/decisions/ADR-010-keep-multiplayer-possible.md) only promises the same bits on the same machine. But a save or a replay goes on differently on another kind of processor.

| Gate | Crates | Waves | `eastus2` | `centralus`, `us-east-1` |
|---|---|---|---|---|
| `calm` | lie still | no | `68ba0f` | `68ba0f` |
| `heel` | none | no | `efe630` | `efe630` |
| `volley` | none | yes | `86da55` | `86da55` |
| `waves_1` | slide and tumble | yes | `eefc53` | `64bcc5` |
| The other nine, with waves and crates | slide and tumble | yes | one set | another |

## Cause
**Very likely Jolt, where something slides.** For friction it uses `MulRSqrtApproximate` (`Jolt/Math/Math.h:119`), and that the instruction `rsqrtss`. Intel and AMD each give their own approximation. Jolt's comment says so: "not bit identical between architectures". It fits the table: only scenes in which things slide differ. **Not proven:** the logs don't name the processors, and we had only one kind to try.

**The system's sine isn't it, but would be next.** `sin`, `cos`, `exp`, `hypot` and `acos` of glibc also depend on the processor. With `GLIBC_TUNABLES=glibc.cpu.hwcaps=-FMA`, 4,133 of 6 million results of `sin_cos` changed. The fingerprints of `calm`, `volley` and `waves_1` to `waves_4` didn't: Jolt takes forces with fewer digits, and that rounds the difference away nearly always. Nearly isn't always.

## Ideas
1. Build Jolt with `cross-platform-deterministic`. That is one feature of `oxijolt` ([ADR-002](../../docs/decisions/ADR-002-jolt-physics-oxijolt.md)). Its cost isn't measured.
2. Use the crate `libm` in simulation crates instead of the system's functions, as `eng-env` does, and forbid the others in `cargo xtask check`.

## Done when
- [ ] CI compares fingerprints between kinds of processors, and they are equal
- [ ] The cost of both ideas is measured on a scene with 100 crates

## Result
*(PR link)*

**Saves too:** a saved game knows its ocean and buoyancy by a checksum of numbers rounded to 5 digits (`Runner::water` in `eng-sim`). On another kind of processor a number on the edge of rounding could refuse a good save, wrongly but safely. When saves are to travel between machines, compare those numbers with a tolerance instead.
