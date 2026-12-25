# Master blueprint

> **Phase:** plan approved by `@saaf1` on 2026-12-24. Next: Milestone 1, starting with Foundation. No engine code yet.

## Summary
- **Pinned Bevy 0.20.1** handles rendering, animation, UI, input and windowing. We don't rebuild what it already does.
- **Our own Bevy-free Rust crates** handle what makes these games special: ocean, buoyancy, ship physics, wind, wetness, sails, destruction and flight.
- A thin **`eng-bevy`** crate connects the two.
- We go as fast as possible, one milestone at a time, with no fixed end date. `@saaf1` may move to another engine later, so the simulation crates must be easy to take along.
- The naval game lives in **its own repo** and depends on this one.

Targets: M1 MacBook Pro (Metal) and Windows RTX 4070/4080. Development happens in cloud threads on Linux machines without a GPU, and `@saaf1` rarely runs a build, so no work waits for a Mac test. The web is not a current target.

## Layout

```text
Game-engine/
├── AGENTS.md  README.md
├── docs/  collab/  assets/
├── crates/
│   ├── eng-core/         # f64 positions, units, fixed timestep, seeds, material registry
│   ├── eng-physics/      # Facade over oxijolt: bodies, characters, queries, contacts, mass units
│   ├── eng-ocean/        # OceanField (Gerstner first, FFT later), multi-point buoyancy
│   ├── eng-sim/          # Runs text scenarios: ocean + physics together, no Bevy
│   ├── eng-env/          # Wind field, weather, wetness and shelter
│   ├── eng-aero/         # Lift/drag for sails and wings
│   ├── eng-cloth/        # XPBD sails and rigging
│   ├── eng-destruction/  # Fracture graphs, debris
│   ├── eng-assets/       # Cooked-asset manifest and collision data
│   └── eng-bevy/         # The only engine crate that depends on Bevy: plugins, shaders, water mask
├── tools/cooker/         # Turns source models into files Bevy 0.20.1 can load, plus colliders
├── tools/characters/     # Builds people from text recipes (ADR-008)
├── tools/setup-vm.sh     # Prepares a fresh cloud machine
├── scenarios/            # Text scenarios used by tests, pictures and demos
├── xtask/                # check, sim, shot, compare
└── sandboxes/            # Small demos, one per system
```

Create a crate when its milestone starts, not before. Audio, AI and terrain get crates only if Bevy or an existing library doesn't cover them.

## Core contracts
- **Units:** metres, seconds, kilograms, +Y up, right-handed. World positions are `f64`. `eng-bevy` subtracts a floating origin to produce Bevy's `f32` `Transform`.
- **Time:** fixed simulation step, interpolated rendering. The same seed and inputs give the same result on the same machine. Cross-platform determinism is not promised for our own crates.
- **Rendering reads, never writes:** `eng-sim` produces a `Frame`, and `eng-bevy` draws it.
- **Shared fields:** wind, ocean and wetness each have one source of truth, sampled by both visuals and physics.
- **Ocean sampling:** Gerstner waves also move points sideways, so the height at a world position has to be solved for. Rendered and simulated water must agree within a tested tolerance.
- **Physics facade:** other crates use `eng-physics`, never `oxijolt`. It isolates the dependency; it doesn't promise an easy swap to another engine. It must cover creating and removing bodies, reading and setting poses and velocities, forces, queries, contacts, constraints, compound shapes and characters.
- **Mass units:** `eng-physics` takes kilograms and scales internally, because `oxijolt` caps a body at 1,000 t. See [ADR-002](./decisions/ADR-002-jolt-physics-oxijolt.md).

## Use from the game repo
- The game depends on engine crates by **pinned git revision**, or by local path during joint work.
- `eng-bevy` re-exports Bevy, so both repos use the same version.
- Engine shaders and small built-in assets are **embedded in the crate**. A Cargo dependency doesn't give the game an engine `assets/` folder.
- Cargo fetches this repo's git history, so large binaries stay out of it.
- CI builds a tiny external project that uses the engine the way the game will.
- Crates use semver. Breaking changes get a short migration note.

## Quality tiers
Starting budgets, not measurements. They get replaced once someone runs the benchmark on a real M1.

| | Low (M1) | Medium (M1) | High (RTX 4070, 1440p) | Ultra (RTX 4080, 4K) |
|---|---|---|---|---|
| Triangles / draws | 400k / 150 | 650k / 200 | 2M / 400 | 4M+ |
| Texture memory | 384 MB | 512 MB | 1 GB | 2 GB+ |
| Shadows | 2 cascades, 1024 | 3 cascades, 2048 | 4 cascades, 2048 | 4 cascades, 4096 |
| AO / reflections | SSAO, sky light | + SSR | Higher-quality SSAO + SSR | + probes, optional ray tracing |
| Ocean | Gerstner | Gerstner or small FFT | 3-cascade FFT | 4-cascade FFT |
| Fog | Distance fog | Volumetric fog | Higher quality | Highest quality |
| Anti-aliasing | TAA or SMAA | TAA | TAA / DLSS | TAA / DLSS |

Clustered Forward+ is the starting renderer on the M1. MetalFX and FSR upscaling are not in Bevy 0.20.1, so they are open work, not a given. Neither are volumetric clouds.

## Roadmap
> **A new roadmap is proposed** in [the look plan](./specs/LOOK-PLAN.md#roadmap-two-tracks-side-by-side). The table below stays in force until `@saaf1` accepts it.

Each milestone ends in something playable and gets its own spec first. Order after Milestone 1 can change with `@saaf1`'s feedback.

| Milestone | Delivers |
|---|---|
| **1. [Sea Legs & Iron](./specs/SPEC-M1-sea-legs-and-iron.md)** | Floating hull, dry interior, crates, walking character, cannon, cooker, agent tools |
| **2. Weather & sea** | FFT ocean, wind, storms, wetness, foam and wakes, quality tiers |
| **3. Sails & destruction** | `eng-aero`, `eng-cloth`, `eng-destruction`, particles |
| **4. Crew & sound** | Animation, foot placement on moving decks, ragdolls, spatial audio, crew navigation |
| **5. World** | Terrain and islands, streaming, save/load, in-game UI building blocks |
| **6. Flight proof** | Glider sandbox on the same crates, clouds |

The naval-game repo can start using the engine once Milestone 1 passes.
