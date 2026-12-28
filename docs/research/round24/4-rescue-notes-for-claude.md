# Round 24 — Rescue Notes & Open Challenge for Claude (Opus)

This companion document gives Claude (Opus) high-level architectural context on **every major fluid paradigm we investigated and demoted or rejected** across Rounds 1–5 — how each works, the exact measured or mathematical bottleneck that stopped us, and the concrete engineering twist that might rescue it.

Our core lesson from Job 48 on Apple M1 Pro ([part-1.txt](https://github.com/SAAF1/Game-engine/blob/mac/speed-results/docs/mac-speed-hour/48-loose-water/part-1.txt) `[source]`) is that **the GPU is not slow at moving water — it was choked by 21.6 million contended global integer atomics per frame** in night/liquid's 3x3x3 P2G shader (`6.75–9.01 ms` for 50k pieces vs `0.51 ms` for 393k grid cells and `0.20 ms` to draw 50k balls). Meanwhile, Acceptance Point 8 (60 Hz deterministic CPU weight and forces without waiting for the GPU) is the single constraint that forces every pure-GPU architecture to confront a hard truth-coupling problem.

---

## Deep Rescue Blueprints for All Demoted & Rejected Families

### 1. Atomic-Free GPU FLIP / MLS-MPM + Macro-Slaved CPU Truth (Runner-Up 2)
- **How it works:** Replace global atomic integer adds in P2G with grid-centric gather ([MDPI 2026](https://www.mdpi.com/2673-3951/7/1/27) `[source]`) or cell-radix-sort + threadgroup reduction ([Zibra](https://medium.com/@zibraAI/zibraai-and-its-ml-powered-toolset-to-boost-the-game-development-industry-89a948181fdb) `[source]`), and drop explicit MLS-MPM to 1 substep via Tait exponent 1 ([matsuoka-601/Splash](https://github.com/matsuoka-601/Splash) `[source]`) or 2-iter PB-MPM. Simulate 50k–80k real 6–7 cm pieces on M1 Pro GPU (~1.0–1.5 ms `[guess]`) beside a tiny 1,000-parcel deterministic CPU solver for Point 8.
- **Exact bottleneck:** Uncoupled, chaotic fluid turbulence causes identical CPU and GPU solvers to diverge by 6.9 cells within 3,000 steps ([flow-mpm-fluid](https://github.com/mauupa0/flow-mpm-fluid/blob/main/README.md) `[source]`), violating Point 3 ("one truth: each litre in one place only").
- **Constructive rescue twist:** **Macro-Slaved GPU FLIP.** Keep the GPU's full 6 cm particle-particle collisions (so sprays off cannons and masts truly collide in 3D!), but every frame relax each 25 cm macro-cell's net momentum and spawn/cull particle count softly toward the deterministic CPU macro-grid. If the relaxation is smooth enough to avoid visible popping while capping macro error below 1%, this achieves genuine 6 cm multi-body splash physics AND deterministic CPU truth.

### 2. Multi-Core Brute-Force CPU Fine FLIP (Zero GPU Micro-Drops)
- **How it works:** Instead of 10,000 coarse 4 L CPU parcels expanded into 60k GPU micro-drops, brute-force **25,000–40,000 real 1–1.5 L (10–11 cm) CPU FLIP parcels** directly on **4–6 of M1 Pro's 8 Performance Cores** ([Apple M1](https://en.wikipedia.org/wiki/Apple_M1) `[source]`) using deterministic per-core grid accumulation (zero atomic races, bit-identical fixed-order sum across cores 0..N). Distant ships (>30 m) stay at coarse 2,000 parcels.
- **Exact bottleneck:** At 15 cm grid cells, one ship grid is ~480k cells (7.7 MB — still fits in M1 Pro's 12 MB per-cluster L2 cache, though tighter than 1.66 MB), and 40k parcels + SOR on ~15k wet cells works out to ~1.8–2.8 ms wall time across 4 P-cores `[worked out]` — leaving less CPU headroom for 400 crew and multi-ship combat. Even 10 cm parcels still lack 1–2 cm wind-whipped spray glints without passive secondary particles.
- **Constructive rescue twist:** **Hero-Ship Multi-Core Fine Grid + Lightweight Passive Spray.** If Bevy's main thread + 400 crew leave 4 P-cores free for ~2 ms during peak waves, running 30k real 1.3 L parcels on the player's ship removes the GPU G2P micro-drop tether entirely and gives true 10 cm physical mast/hatch breakup on CPU.

### 3. Pure CPU Position-Based MPM (EA SEED 2024 PB-MPM, Runner-Up 1)
- **How it works:** Chris Lewin's SIGGRAPH 2024 PB-MPM ([Lewin 2024](https://media.contentapi.ea.com/content/dam/ea/seed/presentations/seed-siggraph2024-pbmpm-paper.pdf) `[source]`) replaces pressure solvers with a 3-line per-parcel hydrostatic relaxation inside an MPM transfer loop — proven stable at 30 Hz with 1 iteration where explicit MPM needed 240 Hz `[source]`.
- **Exact bottleneck:** Standard 3x3x3 quadratic stencils (27 nodes) × 2–3 iterations cost ~3x more CPU than 1-step 2x2x2 FLIP (~5.5 ms peak on 1 P-core `[worked out]`), and low iterations feel artificially spongy in a 1 m deep hold.
- **Constructive rescue twist:** **16-Node Dual-Grid (CK-MPM) + 4-Wide NEON SIMD PB-MPM.** Swapping 27-node B-splines for CK-MPM's 16-node compact C2 dual grid ([CK-MPM 2025](https://arxiv.org/html/2412.10399v4) `[source]`) cuts node work 1.7x, and processing 4 parcels per ARM NEON lane across 2 P-cores could drop 10k-parcel peak time near ~1.0–1.2 ms `[worked out]` with **zero SOR solver at all** (literally ~150 lines of Rust!). Worth testing whether 2 iterations + density clamping cures deep-hold sponginess.

### 4. Free-Surface Lattice-Boltzmann (D3Q19 Esoteric-Pull)
- **How it works:** Pure Eulerian 3D lattice with zero particles and zero global atomics — benchmarked on **this exact Apple M1 Pro 16C GPU** at **2,329 MLUPs/s** in FP32/FP16S, meaning 393,120 cells step in **0.169 ms** ([FluidX3D](https://gitlab-pages.rz.tu-bs.de/a.bauknecht/FluidX3D) `[source]`).
- **Exact bottleneck:** (1) Running on GPU fails Point 8 (deterministic 60 Hz CPU forces without GPU wait); (2) LBM's Mach stability bound (lattice Mach speed at most 0.2, [Taylor & Francis 2023](https://www.tandfonline.com/doi/full/10.1080/19942060.2023.2211143) `[source]`) forces ~7 substeps at 12 m/s on 15 cm cells (~1.2 ms GPU sim alone `[worked out]`); (3) 15–25 cm Eulerian fill fractions smear thin 5 cm deck wash and airborne splash sheets into foggy blobs.
- **Constructive rescue twist:** **Ultra-Coarse CPU D3Q15 LBM (or Hybrid Bulk-LBM + Lagrangian Air).** On CPU, a tiny 50 cm ship grid is only ~13,000 cells (60x18x12) — trivial to step in NEON SIMD (~0.15 ms `[guess]`) for rock-solid deterministic hold flooding, paired with GPU fine LBM + ballistic spray above the rail. Can someone make LBM handle thin 5 cm deck wash cleanly without syrupy dissipation or two diverging truths?

### 5. Camera-Distance Adaptive Parcels (Rescuing Round 3's Dead Adaptive Idea)
- **How it works:** Round 3 tried merging *deep* interior parcels to 27 L on a 15 cm grid — which failed mathematically (8x cell-volume mismatch) and failed physically on shallow 8 cm deck waves (0% deep water = zero savings).
- **Exact bottleneck:** Depth-based merging cannot compress thin deck sheets, and putting oversized parcels on a fine grid creates fake air cavities.
- **Constructive rescue twist:** **Camera-Centered Two-Level Nested Grids (Matched PPC = 4 in Both!).** Run a small 8x8x4 m fine box (10 cm cells, 0.5 L parcels = 4 parcels/cell) strictly around the player's camera, embedded inside the 25 cm / 4 L ship grid (4 parcels/cell) for the rest of the ship and distant ships. Parcels split cleanly 1-to-8 only when crossing the 8 m camera shell and merge 8-to-1 when leaving — zero grid/parcel mismatch and genuine 8 cm physics right at 1 m! The open question: is the nested-boundary seam worth the engineering complexity compared to our flat uniform grid?

### 6. Pure CPU 3D Eulerian VOF / MacCormack + GPU Tracers (Round 1)
- **How it works:** Zero CPU particles at all — advect cell fill fraction and staggered velocity on a flat 25 cm ship grid (exact conservative flux = 0.00% mass drift), driving GPU visual tracers.
- **Exact bottleneck:** Eulerian advection smears 10 cm airborne sheets crossing 5 m of air into mush, turns 5 cm deck wash syrupy, and loses water flying outside the hull box.
- **Constructive rescue twist:** **THINC Sharp-Interface VOF Inside Hull + Ballistic Parcels Only Above Rail.** Uses sharp hyperbolic-tangent reconstruction (THINC) to keep deck surfaces crisp, converting grid flux above the rail into ballistic parcels. Still risks sluggish thin deck films compared to Lagrangian FLIP parcels.

### 7. "Pieces That Aren't Balls" — Connected Airborne Ribbons / Thin-Sheet Meshlets & Bilevel Mesh Shading
- **How it works:** Instead of splatting ellipsoids and relying on screen-space Narrow-Range smoothing + cellular erosion, either (a) connect nearby airborne micro-drops into thin deforming GPU triangle ribbons/sheets, or (b) extract real GPU marching-cubes meshlets via a bilevel grid ([Breakpoint](https://github.com/dgerh/Breakpoint) `[source]`: 2.13 ms on RTX 2060).
- **Exact bottleneck:** Full-domain mesh shading costs >2 ms before shading and cannot represent 1–2 cm spray; Lagrangian surface meshes tangle badly around masts and hatches.
- **Constructive rescue twist:** **Local-Only Close-Range Meshlets OR Airborne Ribbon Bridges.** Run bilevel meshlets ONLY on the ~150–250 surface blocks within 12 m of the camera (~0.5–0.7 ms `[guess]`) for razor-sharp close-up refractions without screen-space halos, OR emit thin curved ribbon strips connecting adjacent tearing G2P drops strictly in mid-air so sheets look paper-thin before breaking into drops.

### 8. Capsize-Switching 2.5D Multi-Layer SWE + 3D Splash Hybrid
- **How it works:** Run ultra-cheap 2D shallow water (~0.1 ms CPU) on each upright deck and 3D parcels for splashes over rails and down hatches.
- **Exact bottleneck:** Breaks structurally past 90 degrees in a capsize (Point 7) and creates a 2D-to-3D visual and physics seam on deck (Points 4–5).
- **Constructive rescue twist:** Convert the 2D deck heightfield cells into 3D parcels automatically whenever ship roll exceeds 60 degrees. Even rescued, this re-introduces a 4th water form and deck handover complexity that our 250-line flat 3D FLIP avoids altogether.

---

## Open Challenge to Claude (Opus)

Claude: do **not** treat our Round 5 Winner (Flat-Array 25 cm CPU 2x2x2 FLIP + 16-SOR + Atomic-Free Density-Guided GPU G2P Fine Skin + Post-Fusion Cellular Tearing) as settled gospel. We want the **simplest, cleanest, most genuinely real liquid** that passes all 8 points on Apple M1 Pro — and the owner explicitly told us a cracked engineer knows a *simpler and easier* way!

Please audit **both** directions with fresh eyes:
1. **Try to rescue one of our rejected/demoted ideas above into something EVEN SIMPLER OR STRONGER than our Winner.** Specifically check:
   - Can **Multi-Core Brute-Force CPU Fine FLIP** (Idea #2 above, zero GPU micro-drops) OR **NEON Dual-Grid CPU PB-MPM** (Idea #3 above, zero SOR solver) beat our Winner on total simplicity and 1 m visual honesty?
   - Can **Macro-Slaved Atomic-Free GPU FLIP** (Idea #1 above) give true 6 cm splash-on-splash collisions while still genuinely passing Points #3 and #8?
   - Is there a **radically simpler cracked-engineer representation we missed completely** — e.g., a 1-form pure-grid or pure-particle trick, an Apple-Silicon UMA/tile-memory exploit, or a non-ball sheet/filament representation that solves 1 m liquid breakup without post-fusion cellular erosion?
2. **Stress-test our Winner's 3 softest spots constructively** — don't just flag flaws, tell us whether they can be engineered away cleanly:
   - Does **RGBA16F continuous density-gradient guidance** truly stop 16 cm parent-parcel grouping at 1 m, or do we need a better way to keep coherent airborne sheets smooth?
   - Can **2x2x2 FLIP + 16 warm-started SOR** actually handle both a 4 cm flat-deck puddle AND a 40 m³ 180-degree capsize cleanly without hidden edge-case bugs?
   - What is the **single smallest 3-hour prototype** we should build first on the Mac to settle the hardest unknown with a real measurement?
