# Round 24 — Best Answer: One Flat-Grid CPU Liquid, One Atomic-Free GPU Skin

## Why Our Mac Test Was Slow — And the Simpler Way Out

Job 48 on Apple M1 Pro ([part-1.txt](https://github.com/SAAF1/Game-engine/blob/mac/speed-results/docs/mac-speed-hour/48-loose-water/part-1.txt) `[source]`) exposed the true bottleneck: 393,120 grid cells over 4 substeps took just 0.51 ms, while 50,000 MLS-MPM pieces took 6.75 ms sorted (9.01 ms mixed) to move and only 0.20 ms to draw as balls. Reading night/liquid's shader disproves Round 23's claim that particles are inherently slow on M1 Pro: each piece issued 4 global integer atomic adds across 27 cells over 4 substeps — 21.6 million contended global atomics per frame `[worked out: 50000 * 27 * 4 * 4 = 21600000]`, whereas streaming 4 MB at 200 GB/s takes 0.02 ms `[worked out: 4 MB / 200 GB/s = 0.02 ms]`. The vertical curtain streaks came from stretching falling spheres up to 3.5x along screen velocity.

Fixing GPU atomics still fails Acceptance Point 8: ship weight, roll torque, and crew push must be known deterministically on the processor 60 times a second, identical across machines, without waiting for the graphics card. Running a separate GPU fluid beside a 2D CPU deck solver recreates two conflicting truths that drift apart within seconds ([flow-mpm-fluid](https://github.com/mauupa0/flow-mpm-fluid/blob/main/README.md) `[source]` measured 6.9 cells of CPU-versus-GPU drift after 3,000 steps).

**The simpler way needs only three small textbook pieces — zero multigrid, zero sparse brick hashing, zero particle split/merge, and zero GPU atomics:**
1. **One flat-array 3D CPU fluid (~250 lines of Rust):** uniform 4 L parcels on a fixed 25 cm ship-local grid (103,680 cells = 1.66 MB, fitting seven times inside M1 Pro's 12 MB per-cluster L2 cache ([Apple M1](https://en.wikipedia.org/wiki/Apple_M1) `[source]`)), stepped once at 60 Hz with 2x2x2 trilinear FLIP/APIC transfers and 16 sweeps of warm-started over-relaxed Gauss-Seidel (SOR) over wet cells only.
2. **One atomic-free GPU fine-skin pass (~50 lines):** every visible surface or airborne CPU parcel renders as 8–12 persistent GPU micro-drops (0.3–0.5 L) that read the CPU velocity grid and static ship distance field with zero atomics and zero second pressure solve, staying bound to their parent parcel's exact lifetime and local envelope.
3. **One shared screen-space water skin:** Sea mesh and fine Loose Water pieces write into one combined depth, thickness, velocity, and air buffer, fuse through two Narrow-Range passes ([Truong & Yuksel 2018](https://ttnghia.github.io/posts/narrow-range-filter/) `[source]`), carve curved strands on thin airborne sheets via continuous flow-advected cellular erosion, and run one sea shader.

## Why It Is One System (Three Forms, Two-Sentence Handover)

All water lives in three conserved forms counted in exact integer millilitres:
1. **The Sea:** Our analytical wave formula plus volume-conserving expanding wave-particle dents and rings ([Yuksel et al. 2007](https://www.cemyuksel.com/research/waveparticles/waveparticles.pdf) `[source]`).
2. **Loose Water:** One CPU pool of uniform 4,000 mL parcels (15.9 cm wide, 4 per full 25 cm cell — matching standard FLIP density with zero cell-volume mismatch). Because every parcel is fixed at 4 L with no deep-water merging, a thin 8 cm, 10 m³ storm wave across the deck is always exactly 2,500 parcels `[worked out: 10000 / 4 = 2500]` and a 40 m³ peak rogue wave is always exactly 10,000 parcels `[worked out: 40000 / 4 = 10000]`. Inside each ship, parcels couple on the flat 25 cm grid using static precomputed face-openness bytes (hatches, gun ports, scuppers, masts), a static 5–10 cm ship distance field, and one pass of local cell-pair separation to spread shallow 5 cm puddles evenly. Because deck and hold water is only 1–10 cells deep below the zero-pressure free surface, warm-started SOR reduces pressure error by over 99% in 16 sweeps without multigrid `[worked out: 0.74^16 = 0.008 at 10-cell depth]`. Clamping wall pressure non-negative lets water detach cleanly from inverted ceilings during a capsize. Outside ships, parcels skip the grid and fly ballistically. The GPU micro-drops carry no mass or solver of their own — they are strictly view-time optical subdivision of Loose Water, driven by the CPU grid's velocity.
3. **Wet Film:** A conserved integer-millilitre thickness on static hull boundary faces (~30 KB per ship) that slides down planks under ship-frame gravity, darkens and glosses wood in a single hull-shader lookup, dries slowly, and drips back into a 4 L Loose Water parcel when runoff pools at an overhang.

**Exact handover:** When a breaking crest, solid impact, or sea above a hull opening tears water from the sea, that exact integer-millilitre volume is subtracted as a widening wave-particle dent and born as uniform 4 L Loose Water parcels with matching velocity, and Loose Water falling below sea level returns its volume and momentum as a rising ring. Loose Water grazing planks transfers conserved millilitres into Wet Film, which slides down wood under ship gravity and drips back into Loose Water at downward edges.

## One Storm Wave, Crest to Hold

1. **Crest to collar:** Where orbital speed exceeds 0.85 of crest speed ([Barthelemy et al. 2015](https://arxiv.org/abs/1508.06002) `[source]`), the sea carves a negative wave-particle dent and births 4 L Loose Water parcels carrying trapped air. In the 1.5 m hull collar, sea pressure feeds parcels over the rail at wave velocity.
2. **Seamless over the rail:** Sea mesh and surface micro-drops — flattened into thin sheet discs along the CPU density-grid normal rather than vertical streaks ([Bournemouth 2023](https://eprints.bournemouth.ac.uk/37974/1/Anisotropic-screen-space-rendering-for-particle-based-f_2023_Computers---Gra.pdf) `[source]`) — enter one shared water buffer and fuse across the rail through two Narrow-Range passes, shaded by one sea shader.
3. **Across deck, tearing at 1 m:** On the 25 cm grid, static ship distance-field collisions (2 substeps for fast drops > 6 m/s) split flow around the 45 cm mast without plank tunneling. As airborne sheets stretch and thin, continuous world-space flow-advected cellular erosion carves smooth curved ligaments out of the already-fused thickness buffer (zero per-disc seams), while the smallest Villermaux-sized micro-drops ([Villermaux 2020](https://www.cambridge.org/core/journals/journal-of-fluid-mechanics/article/fragmentation-versus-cohesion/B21FBC08A4C64585FFE4D594316B5AF4) `[source]`) bypass depth smoothing and peel away in the wind as crisp 1–3 px sparkling spray. Trapped air whitens directly into foam; receding 4 cm aprons spread smoothly and hand final millilitres to Wet Film.
4. **Through the hatch, upside down, back to sea:** Open hatches and scuppers are open grid faces. Water drops into the hold, updates exact CPU weight, heel torque, and crew drag directly from parcel arrays, drains overboard to raise a sea ring, and detaches cleanly from the inverted deck if the brig capsizes.

## Cost on Apple M1 Pro (2560x1440 drawn at 1707x960)

| Stage | Avg (10 m³) | Peak (40 m³) | Provenance |
|---|---:|---:|---|
| CPU: Advect + 2-substep SDF + pair spread + collar + Wet Film + forces (2.5k / 10k parcels) | 0.19 ms | 0.54 ms | `[worked out]` 2.5k–10k parcels, 24 ns SDF + 12 ns pair check + <2k wave particles ([Yuksel 2007](https://www.cemyuksel.com/research/waveparticles/waveparticles.pdf) `[source]`: 100k = 5.87 ms on GeForce 7900) |
| CPU: 2x2x2 FLIP P2G + G2P (flat L2 array) | 0.25 ms | 1.00 ms | `[worked out]` from 1-thread Node JS 3x3x3 MLS-MPM on Ryzen 5 7600X: 8k = 4.49 ms ([flow-mpm-fluid](https://github.com/mauupa0/flow-mpm-fluid/blob/main/README.md) `[source]`), ÷3.375 (8 vs 27), ÷2.5 Rust vs JS, ×1.5 safety |
| CPU: 16 warm-started SOR sweeps (2k / 4.5k wet cells in L1/L2) | 0.16 ms | 0.36 ms | `[worked out]` 2k–4.5k active cells × 16 sweeps × ~5 ns/cell on 3.23 GHz Firestorm core |
| **Gross CPU (1 P-core/ship; 4 parallel on 8 P-cores)** | **0.60 ms** | **1.90 ms** | Runs in parallel with GPU; net CPU ~0.25 / ~1.50 ms after deleting basin (~0.3 ms `[source: ONE-WATER.md]`) |
| GPU: Upload parcels + 829 KB FP16 grid + Wet Film | 0.03 ms | 0.05 ms | `[worked out: 1.18 MB / 200 GB/s = 0.006 ms]` + dispatch `[guess]` |
| GPU: Atomic-free G2P fine skin (20k / 60k micro-drops) | 0.10 ms | 0.20 ms | `[worked out]` 2.88 MB stream = 0.014 ms; scaled from Job 48 M1 Pro 393k grid cells = 0.128 ms/step `[source]` ×4 ALU |
| GPU: Shared water buffer splat (20k / 60k ellipsoids) | 0.22 ms | 0.42 ms | `[worked out]` Job 48 M1 Pro 50k balls = 0.20 ms, 100k = 0.32 ms `[source]`, ×1.8 ellipsoid+MRT `[guess]` |
| GPU: 2-pass Narrow-Range depth + half-res thickness smooth | 0.45 ms | 0.55 ms | `[guess]`, anchored to 1.16 ms full render at 1440x900 on RX 6950 XT ([flow-mpm-fluid](https://github.com/mauupa0/flow-mpm-fluid/blob/main/README.md) `[source]`) + half-res thickness ([Babylon.js](https://doc.babylonjs.com/features/featuresDeepDive/particles/fluid_renderer/fluid_implementation) `[source]`) |
| GPU: Unified shade delta + post-fusion tearing + Wet Film fetch | 0.55 ms | 0.95 ms | `[guess]` (0.50–0.85 ms loose-over-ship pixels + 0.05–0.10 ms hull wet lookup) |
| **Gross GPU total** | **1.35 ms** | **2.17 ms** | `[worked out]` `[guess]` |
| **Deleted GPU passes** | **-0.80 ms** | **-1.10 ms** | `[source]` Job 46/49 M1 Pro: 0.5–0.8 ms deck + 0.56–0.63 ms wet ([notes.txt](https://github.com/SAAF1/Game-engine/blob/mac/speed-results/docs/mac-speed-hour/notes.txt)) |
| **Net GPU (and worst-case serial CPU+GPU net)** | **~0.55 ms (0.80 ms)** | **~1.07 ms (2.57 ms)** | Budget <= 3.0 ms avg, <= 4.0 ms peak |

## Deleted Systems
Deletes basin, flow, trade, held, aboard_surface, aboard, aboard_film, film, wet, blows, splash, drops, spray, spouts, pools, and all four trial branches (night/liquid, night/deck, night/swell, night/splash).

## Eight Acceptance Points
1. **Cost (<=3 / <=4 ms net):** `yes` — ~0.55 ms avg / ~1.07 ms peak net GPU (~0.80 / ~2.57 ms even added serially with net CPU).
2. **Liquid look at 1 m and 30 m:** `probably` — 20k–60k G2P surface micro-drops + post-fusion continuous cellular sheet tearing + un-blurred wind-drag spray hit the four perceptual cues of water ([van Assen et al. 2018](https://pmc.ncbi.nlm.nih.gov/articles/PMC5807092/) `[source]`); needs 1 m video proof.
3. **One truth, <1% mass over 10 min, no leaks:** `yes` — integer millilitres give zero drift; GPU micro-drops carry no mass or separate solver; substepped static SDF prevents plank leaks.
4. **One look:** `yes` — Sea mesh and Loose Water share one depth/thickness/air buffer, Narrow-Range fusion across the collar, and one shader.
5. **No separate effects, <=3 forms, 2-sentence handover:** `yes` — Sea, Loose Water, and Wet Film only; foam, spray, splashes, and drips all emerge from Loose Water state.
6. **Fewer systems:** `yes` — replaces ~15 files across ~10 disconnected systems with 3 small, flat building blocks.
7. **Rolling, upside down, hatches, holds, several ships:** `yes` — ship-local 3D flat grid with non-negative wall pressure handles 180-degree capsize and 4+ ships in parallel on 8 P-cores.
8. **Deterministic 60 Hz CPU physics without GPU wait:** `yes` — 100% of mass, torque, and crew push comes from a single-core-per-ship deterministic Rust loop with zero GPU readback.

**Overall chance: ~75%.** It hangs on whether tethered GPU micro-drops plus post-fusion cellular tearing read as seamless sheets and strands at 1 m without visible grouping around their 16 cm parent parcels, and whether our Rust flat-array FLIP loop stays under 2 ms on one M1 Pro core at 10,000 peak parcels.
