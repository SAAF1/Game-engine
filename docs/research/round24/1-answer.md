# Round 24 — Best Answer: One CPU Adaptive-Parcel Liquid, One Unified GPU Skin

## Why Our Mac Test Was Slow — And the Simpler Way Out

Job 48 on Apple M1 Pro ([part-1.txt](https://github.com/SAAF1/Game-engine/blob/mac/speed-results/docs/mac-speed-hour/48-loose-water/part-1.txt) `[source]`) revealed the real bottleneck: 393,120 grid cells over 4 substeps cost just 0.51 ms, while 50,000 MLS-MPM pieces cost 6.75 ms sorted (9.01 ms unsorted) to move and 0.20 ms to draw as balls. Reading night/liquid's shader overturns Round 23's assumption that particles are inherently too slow on M1 Pro: each piece wrote 4 global atomic integer adds to 27 cells across 4 substeps — 21.6 million contended global atomics per frame `[worked out: 50000 * 27 * 4 * 4 = 21600000]`, whereas streaming the 4 MB particle buffer at 200 GB/s takes 0.02 ms `[worked out: 4 MB / 200 GB/s = 0.02 ms]`.

Fixing GPU atomics still fails Acceptance Point 8: weight aboard and forces on ship and crew must be known on the processor 60 times a second, identical across machines, without waiting for the graphics card. Pairing GPU liquid with a 2D CPU deck solver recreates the two-truth hodgepodge we must eliminate.

**The simpler way is to delete GPU fluid simulation and 2D deck heightfields altogether.** Run **one** deterministic 3D fluid on the processor in Rust with sparse wet bricks and adaptive parcel volumes, and let the graphics card do only what takes ~1 ms: fuse sea and loose water into one optical skin that thins, tears into strands, and breaks into drops.

## One System, Three Forms, Two-Sentence Handover

All water lives in three conserved forms tracked in exact integer millilitres:
1. **The Sea:** Our existing analytical wave formula plus volume-conserving expanding wave-particle dents and rings ([Yuksel et al. 2007](https://www.cemyuksel.com/research/waveparticles/waveparticles.pdf) `[source]`).
2. **Loose Water:** One CPU pool of 3D parcels carrying position, velocity, integer millilitres, trapped air, and a birth material coordinate. Inside each ship, parcels couple on a ship-local 15 cm sparse 3D grid (wet 4x4x4 bricks only, fitting in CPU L2 cache), stepped once at 60 Hz using 2x2x2 trilinear FLIP/APIC transfers, a warm-started 3-level multigrid pressure solve, static cut-cell wall openness ([Batty et al. 2007](https://www.cs.ubc.ca/~rbridson/docs/batty-siggraph2007-variationalcoupling.pdf) `[source]`), and non-negative wall pressure for clean separation off ceilings ([Chentanez & Müller 2011](https://www.researchgate.net/publication/221697699_A_Multigrid_Fluid_Pressure_Solver_Handling_Separating_Solid_Boundary_Conditions) `[source]`). Submerged parcels at least two cells deep merge up to 27 L (30 cm) and split smoothly to 0.5–1 L (8–10 cm) before surfacing, keeping peak 40 m³ floods at ~10,000–12,000 parcels (3,000–5,000 average). Outside ships, the same parcels skip the grid and fly ballistically with wind drag.
3. **Wet Film:** A conserved millimetre thickness on static solid-boundary grid cells (~30 KB/ship) that runs down walls under ship gravity, darkens and glosses wood directly in the hull shader, dries slowly, and drips back into Loose Water at overhangs.

**Exact handover:** When a breaking crest, solid hit, or sea above a hull opening tears water from the sea, that exact integer millilitre volume is subtracted as a widening wave-particle dent and born as Loose Water parcels with matching velocity, and Loose Water falling below sea level returns its volume and momentum as a rising ring. Loose Water grazing planks leaves a conserved millimetre thickness in Wet Film that slides down walls under gravity and drips back into Loose Water at downward edges.

## One Storm Wave, Crest to Hold

1. **Crest breaks:** Where water speed exceeds 0.85 of crest speed ([Barthelemy et al. 2015](https://arxiv.org/abs/1508.06002) `[source]`), the crest carves a moving negative wave-particle dent and births Loose Water parcels with trapped air and shared birth coordinates.
2. **Over the rail with zero seam:** Rising into the ship's 1.5 m outer collar, sea pressure feeds Loose Water over the rail at orbital speed. Sea mesh and coherent Loose Water ellipsoids — flattened along the grid's density gradient and shear instead of balls or vertical sausages ([Bournemouth 2023](https://eprints.bournemouth.ac.uk/37974/1/Anisotropic-screen-space-rendering-for-particle-based-f_2023_Computers---Gra.pdf) `[source]`) — write into one shared depth, thickness, air, and velocity buffer, fuse through two Narrow-Range passes ([Truong & Yuksel 2018](https://ttnghia.github.io/posts/narrow-range-filter/) `[source]`), and run one sea shader.
3. **Across deck, round the mast, tearing into drops:** In ship space, the 15 cm cut-cell grid splits flow around masts and guns while 2–3 ray-SDF substeps on fast drops stop plank tunneling. Stretched airborne sheets tear their 3D thickness via a material-space Voronoi retraction mask (rounded 3D rims aligned across adjacent parcels into curved strands), expanding within 25 m into drag-sorted Gamma drops ([Villermaux 2020](https://www.cambridge.org/core/journals/journal-of-fluid-mechanics/article/fragmentation-versus-cohesion/B21FBC08A4C64585FFE4D594316B5AF4) `[source]`). Aerated parcels lift 3D foam; receding 2 cm aprons flatten into overlapping discs and hand final millimetres to Wet Film.
4. **Down the hatch, into the hold, back to sea:** Open hatches and scuppers are open grid faces. Hold water merges to 27 L interior parcels (~1,500 parcels for 40 tonnes) while giving exact CPU weight, roll torque, and crew drag. Water draining overboard raises a positive sea ring.

## Cost on Apple M1 Pro (2560x1440 at 1707x960)

| Stage | Avg (5k) | Peak (12k) | Provenance |
|---|---:|---:|---|
| CPU: 2x2x2 adaptive FLIP/APIC + multigrid + Wet Film (1 core/ship; 4 parallel on 8 P-cores) | 0.45 ms | 1.10 ms | `[worked out]` from Node JS 1-thread 3x3x3 MLS-MPM on Ryzen 5 7600X: 8k = 4.49 ms ([flow-mpm-fluid](https://github.com/mauupa0/flow-mpm-fluid/blob/main/README.md) `[source]`), ÷3.375 (8 vs 27), ÷2.5–3x Rust SIMD, +0.25–0.35 ms L2 multigrid |
| CPU: Sea collar + Wave Particles (<2k) | 0.05 ms | 0.10 ms | `[worked out]` from 100k = 5.87 ms on GeForce 7900 ([Yuksel 2007](https://www.cemyuksel.com/research/waveparticles/waveparticles.pdf) `[source]`) |
| GPU: Upload surface parcels (192–528 KB) | 0.02 ms | 0.04 ms | `[worked out: 528 KB / 200 GB/s = 0.003 ms]` + dispatch `[guess]` |
| GPU: Narrow-band ellipsoid + Voronoi splat | 0.25 ms | 0.45 ms | `[worked out]` Job 48 M1 Pro 50k balls = 0.20 ms `[source]`, ~5x fewer surface parcels ([Oliveira & Paiva 2022](https://sites2.icmc.usp.br/apneto/pub/nbssf-cgf22.pdf) `[source]`), ~2x ALU `[guess]` |
| GPU: 2-pass Narrow-Range + thickness smooth | 0.45 ms | 0.55 ms | `[guess]`, anchored to 1.16 ms render at 1440x900 on Radeon RX 6950 XT ([flow-mpm-fluid](https://github.com/mauupa0/flow-mpm-fluid/blob/main/README.md) `[source]`) |
| GPU: Unified shade delta + <25 m micro-drops | 0.75 ms | 1.35 ms | `[guess]` (0.40–0.70 ms loose-over-ship shade + 0.35–0.65 ms drop splat/beads) |
| **Gross GPU total** | **1.47 ms** | **2.39 ms** | `[worked out]` `[guess]` |
| **Deleted passes** (deck, wet, spray, splash, film) | **-0.80 ms** | **-1.20 ms** | `[source]` Job 46/49 M1 Pro: 0.5–0.8 ms deck + 0.56–0.63 ms wet lookups ([notes.txt](https://github.com/SAAF1/Game-engine/blob/mac/speed-results/docs/mac-speed-hour/notes.txt)) |
| **Net GPU (CPU net 0.15–0.75 ms parallel)** | **~0.7 ms** | **~1.2 ms** | Even serial CPU+GPU net is ~0.9–2.0 ms (budget <=3 / <=4 ms) |

## What Gets Deleted
Deletes basin, flow, trade, held, aboard_surface, aboard, aboard_film, film, wet, blows, splash, drops, spray, spouts, pools, and all four paused trial branches (night/liquid, night/deck, night/swell, night/splash) — replacing ~10 systems with one CPU solver and one GPU skin pass.

## Eight Acceptance Points
1. **Cost (<=3 / <=4 ms net):** `yes` — ~0.7 / ~1.2 ms net GPU (~0.9–2.0 ms even adding CPU serially).
2. **Looks like liquid at 1 m and 30 m:** `probably` — crisp FLIP/APIC motion, grid-flattened sheets, flow ripples, and material-aligned Voronoi-rim tearing supply the visual cues humans read as water ([van Assen et al. 2018](https://pmc.ncbi.nlm.nih.gov/articles/PMC5807092/) `[source]`); 1 m torn-sheet quality needs video proof.
3. **One truth, <1% mass over 10 min, no leaks:** `yes` — integer millilitres give zero drift; incompressible projection plus substepped SDF advection stops explosions and plank leaks.
4. **One look:** `yes` — shared water buffer, Narrow-Range fusion across the collar, and one sea shader.
5. **No separate effects, <=3 forms, 2-sentence handover:** `yes` — Sea, Loose Water, and Wet Film only.
6. **Fewer systems:** `yes` — deletes ~15 files across ~10 separate systems.
7. **Rolling, upside down, hatches, holds, several ships:** `yes` — 3D ship-local grid handles 180-degree capsize and parallel ships natively.
8. **Deterministic 60 Hz CPU physics without GPU wait:** `yes` — 100% of truth runs deterministically in Rust on CPU; weight, torque, and drag on 400 men are direct array lookups.

**Overall chance: ~70%.** It hangs on whether material-aligned 3D Voronoi-rim tearing on 8–10 cm ellipsoids looks truly liquid at 1 m and whether 12,000 adaptive 2x2x2 parcels plus 3-level multigrid stay under 1.5 ms on one M1 Pro CPU core.
