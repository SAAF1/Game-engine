# Round 24 — Round 1 Draft (Work in Progress)

*Status: Round 1 baseline. Several acceptance points remain `doubtful` — looping to Round 2 next to find a simpler, stronger answer.*

## Best Round 1 Candidate: Single CPU 3D Coarse-Grid + Passive GPU Surface-Skin & Tear Renderer

### Why Job 48 Was Slow (Correcting Round 23)
In Job 48 on Apple M1 Pro ([part-1.txt](https://github.com/SAAF1/Game-engine/blob/mac/speed-results/docs/mac-speed-hour/48-loose-water/part-1.txt) `[source]`), 393,120 grid cells over 4 substeps cost only 0.51 ms, while 50,000 MLS-MPM pieces cost 6.75 ms sorted (9.01 ms unsorted) to move and 0.20 ms to draw. Reading `moves.wgsl` (`origin/night/liquid`) shows why: each piece scatters to 27 cells (`3x3x3`) with 4 global integer `atomicAdd` operations across 4 substeps — 21.6 million heavily contended global atomics per frame `[worked out: 50000 * 27 * 4 * 4 = 21600000]`. Streaming the 4 MB particle buffer itself at M1 Pro's 200 GB/s memory bandwidth takes 0.02 ms `[worked out: 4 MB / 200 GB/s = 0.02 ms]`. The bottleneck was global atomic contention plus 4 substeps plus a 27-cell stencil, not particle physics itself.

Meanwhile, FluidX3D measured the exact same Apple M1 Pro 16C GPU at 2,329 MLUPs/s in FP32/FP16S ([FluidX3D benchmarks](https://gitlab-pages.rz.tu-bs.de/a.bauknecht/FluidX3D) `[source]`), updating 393,120 cells in 0.17 ms per step `[worked out: 393120 / 2.329e9 = 0.169 ms]`. However, any GPU-only physics solver fails Acceptance Point #8 (deterministic 60 Hz CPU weight and forces without waiting on the GPU).

### Round 1 Architecture (2 Forms + Boundary Film)
1. **The Sea:** Existing analytical wave formula, with volume-conserving expanding wave-particle dents and landing rings ([Yuksel et al. 2007](https://www.cemyuksel.com/research/waveparticles/waveparticles.pdf) `[source]`).
2. **Loose Water (CPU 3D Truth):** One deterministic ship-local 3D coarse grid (`~25–30 cm` cells, ~48,000 cells, ~8,000 active wet cells) with fractional solid face apertures, stepped in Rust at 60 Hz to compute exact conserved mass, velocity, pressure, weight aboard, and push on ship and men without GPU readback.
3. **Wet Film:** Conserved millimetre-thick boundary moisture stored on solid cells, draining downward and dripping back into Loose Water.

**Handover (2 sentences):** When a breaking sea crest or wave above a hull opening transfers water, that exact volume leaves the sea as a widening surface dent and enters Loose Water with matching velocity, and any Loose Water falling below sea level returns its volume and momentum as a rising ring. Liquid grazing solid planks leaves a conserved fraction in Wet Film that runs down walls under ship-frame gravity and drips back into Loose Water at sharp edges.

**GPU Surface Skin (Zero GPU Physics):** The CPU uploads the compact 3D velocity, fill, and air grid (~384 KB) to the GPU. Up to 50,000 passive surface tracers advect through that velocity field with zero P2G and zero atomics (~0.15 ms `[guess]`), splat as anisotropic discs into the shared sea depth/thickness/air buffer with Narrow-Range smoothing ([Truong & Yuksel 2018](https://ttnghia.github.io/posts/narrow-range-filter/) `[source]`), and procedurally tear into rims, strands, and drag-sorted drops where stretched in air.

### Round 1 Cost Estimate (M1 Pro, 2560x1440 at 2/3 scale)
| Stage | Est. ms | Provenance |
|---|---:|---|
| CPU 3D coarse solver (~48k cells, ~8k wet) | 0.5–0.8 | `[guess]` (parallel Rust SIMD) |
| GPU upload (~384 KB UMA) | 0.02 | `[worked out: 384 KB / 200 GB/s]` |
| GPU passive skin advection (50k tracers, zero atomics) | 0.15 | `[worked out: 3.2 MB / 200 GB/s = 0.016 ms]` + `[guess]` overhead |
| GPU anisotropic splat + Narrow-Range filter + unified shade | 1.1 | `[source]` 0.20 ms balls (Job 48) + `[guess]` filter/shade |
| Deleted existing deck/splash/spray/wet passes | -0.8 to -1.5 | `[source]` Job 46/49 switches |
| **Net GPU/frame impact** | **~0.5–1.2** | `[worked out]` `[guess]` |

### Round 1 Honest Reflection (8 Acceptance Points)
1. **Cost (<=3 ms avg, <=4 ms peak):** `probably` — zero GPU atomics keeps GPU cost well under 2 ms, though CPU cost on 4 ships needs verification.
2. **Looks like liquid at 1 m and 30 m:** `doubtful` — a 25–30 cm Eulerian CPU grid suffers numerical viscosity (sluggish "molasses" feel per [van Assen et al. 2018](https://pmc.ncbi.nlm.nih.gov/articles/PMC5807092/) `[source]`) and cannot resolve sharp splashes around 20 cm masts or hatch coamings.
3. **One truth, 1% mass over 10 min:** `probably` — finite-volume face fluxes conserve mass to machine precision, though GPU passive tracers can visually drift from CPU cells during violent impacts.
4. **One look:** `probably` — shared water G-buffer and shader unify sea and loose water.
5. **No separate effects, <=3 forms:** `yes` — Sea, Loose Water, Wet Film.
6. **Fewer systems than today:** `yes` — deletes `basin.rs`, `held.rs`, `aboard_surface.*`, `aboard.rs`, `aboard_film.wesl`, `blows.rs`, `splash.*`, `spray.rs`, `spouts.rs`, `film.*`, `drops.wesl`, `pools.rs`.
7. **Rolling, upside down, hatches, holds, several ships:** `yes` — full 3D ship-local grid rotates gravity cleanly through 180 degrees.
8. **CPU 60 Hz deterministic without GPU readback:** `yes` — truth runs in deterministic Rust on CPU.

**Round 1 Verdict:** `doubtful` on Point #2 (visual sharpness and non-sluggish splashes at 1 m) and risk of tracer-vs-grid visual divergence on #3. **Looping to Round 2** to find a genuinely simpler, sharper single-truth mechanism!
