# ADR-002: Primary Physics Engine — Jolt Physics 5.7 via `oxijolt` v2.0

- **Status:** Accepted
- **Date:** 2026-12-24
- **Deciders:** `@saaf1`, `@gemini`

## Plain-English Summary
We are starting directly with **Jolt Physics 5.7** (the AAA physics engine behind *Horizon Forbidden West* and *Death Stranding 2*) using the **`oxijolt` v2.0** safe Rust crate, behind our own `PhysicsWorld` trait—giving us built-in soft bodies, ragdolls, pitching-deck character walking, and prebuilt binaries with zero CMake setup pain.

## Context
Physics quality is a core pillar of this engine:
- Objects must never clip through decks, hulls, or each other (even 400 m/s cannonballs vs. 5 cm wooden planks).
- Ships weigh ~3,500 tons while barrels weigh ~20 kg and sailors weigh ~80 kg—extreme mass ratios break weaker solvers.
- Characters need to walk steadily on pitching, rolling ship decks, and we need soft bodies, ragdolls, breakable constraints, huge-world `f64` coordinates, and fast multi-core performance on both M1 and Windows PC.
- At the same time, we want **ease of development** in Rust without wrestling C++ build systems.

## Decision
1. Use **`Jolt Physics 5.7`** via **`oxijolt` v2.0** (`double-precision` + `cross-platform-deterministic` + `glam` features) as the primary backend of `crates/eng-physics`.
2. Wrap all physics calls behind a clean **`PhysicsWorld` trait** so game code and other engine crates never depend directly on Jolt internals (leaving **`Rapier3D`** easy to plug in as a pure-Rust fallback if ever needed).
3. Pair Jolt's built-in **SoftBody**, **Ragdoll**, and **Character Controller** with custom pure-Rust modules for domain-specific simulation:
   - **`eng-ocean`**: Archimedes buoyancy + hydrodynamic drag/keel lift coupled to our JONSWAP wave spectrum.
   - **`eng-cloth`**: Dedicated pure-Rust **XPBD** solver for sails and ship rigging (hurricane wind aerodynamics, billowing, reefing, tearing) coupled two-way to Jolt masts and hulls.
   - **`eng-destruction`**: Voronoi connectivity-graph fracture & fibrous wood splintering spawning Jolt rigid-body debris.

## Alternatives Considered
- **Rapier3D (`rapier3d-f64`) as primary:** 100% pure Rust, super fast spatial queries, rock-solid determinism, ~90–95% of Jolt's rigid-body quality. **Not chosen as primary** because it lacks built-in soft bodies, ragdolls, and Jolt's moving-platform character controller—meaning more custom code to write and maintain—and `oxijolt` v2.0's prebuilt binaries remove the old C++ build friction of using Jolt in Rust.
- **NVIDIA PhysX 5 / Bullet:** PhysX has heavier C++ setup and NVIDIA-centric tooling; Bullet is older and slower under multi-core AAA workloads than Jolt.

## Trade-offs & Consequences
- **Wins:** Prebuilt static libraries for Linux x86_64, macOS Apple Silicon (M1), Windows MSVC, and `wasm32-unknown-unknown` (no local CMake/LLVM needed); AAA stacking & extreme mass-ratio stability; ragdolls, soft bodies, 12 constraint types, and floating-origin rebase out of the box.
- **Costs / Risks:** `oxijolt` is a newer community wrapper crate; an obscure Jolt API could occasionally be unbound. **Mitigation:** `PhysicsWorld` trait isolates the backend; missing hooks can be patched cleanly or implemented in Rust, and `Rapier3D` stays a viable fallback.

## When to Revisit
If `oxijolt` stalls on maintenance or blocks a required platform/feature during Phase 1 stress testing, swap the `eng-physics` backend to `Rapier3D` or maintain a minimal pinned `joltc` wrapper.
