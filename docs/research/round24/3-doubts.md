# Round 24 — Doubts & Three Smallest Deciding Tests

## What Most Likely Fails

1. **Close-up liquid breakup at 1 m (highest risk):** Representing a storm wave at 1 m with 8–10 cm (0.5–1 L) surface parcels flattened into grid-oriented anisotropic ellipsoids and torn by a parcel-local 3D Voronoi thickness mask could still fail the human eye. If the Voronoi rims do not align smoothly across neighbouring parcels, a breaking sheet over the rail or around a mast will read as overlapping spotted pancakes or jittery holes rather than continuous curved strands pinching into drops.
2. **CPU single-core budget at 40 m³ peak (second risk):** Our 0.85 ms CPU estimate for 12,000 adaptive 2x2x2 FLIP/APIC parcels plus a 3-level warm-started multigrid solve on ~12,000 wet cells is worked out from a JavaScript 3x3x3 MLS-MPM benchmark rather than measured in Rust on M1 Pro. If cache misses in sparse brick hashing, adaptive split/merge bookkeeping, or cut-cell pressure smoothing push one peak ship above ~2.5 ms CPU (or 4 ships past ~4 ms wall time), the main physics thread will miss 60 Hz.
3. **Calm shallow puddles and thin walls on a 15 cm grid (third risk):** A 2–5 cm receding sheet on a gently rolling deck lives entirely inside the bottom layer of 15 cm cells. If FLIP velocity noise causes shallow puddles to buzz or bead up instead of gliding flat and handing off smoothly to Wet Film, or if 12 m/s impacts leak across 5 cm bulwarks and deckheads during a 180-degree capsize, Acceptance Points 2, 3, and 7 fail.
4. **Sea-to-rail optical fusion and GPU filter cost (fourth risk):** Blending analytical sea depth with ellipsoid depth across the 1.5 m hull collar can leave a faint brightness step or halo if screen-space Narrow-Range filter radius is mis-scaled, and full-screen smoothing at 1707x960 on M1 Pro has not yet been timed in our engine.

---

## Three Smallest Deciding Tests (Most Doubtful First)

### Test 1 — 1 m Tearing-Sheet Visual Falsification (GPU Shader Prototype, ~2 hours)
- **Setup:** Drop 4,000 synthetic 8 cm (0.5 L) anisotropic ellipsoids oriented by density gradient and velocity shear over a static rail, mast, and open hatch in front of our existing sea mesh, writing into one shared depth/thickness/air buffer with 2-pass Narrow-Range smoothing, 3D Voronoi-rim thickness tearing, and close-range (<25 m) analytical drag-sorted micro-drops. Record a 5-second clip from 1 m and 20 m on M1 Pro at 2560x1440 (2/3 internal scale).
- **Deciding numbers:** **Fail** if gross GPU render cost exceeds **1.8 ms** on M1 Pro, or if `@saaf1` spots discrete balls, vertical curtain streaks, flat textured pancakes, or a visible seam where sea meets overtopping water at 1 m.

### Test 2 — CPU Rust Sparse Adaptive 2x2x2 FLIP/APIC Stress Test (Headless Rust Benchmark, ~2 hours)
- **Setup:** Build a standalone Bevy-free Rust test of one rolling 29 m ship envelope (15 cm sparse 4x4x4 bricks, Batty cut-cell faces, 1 step at 60 Hz, warm-started 3-level multigrid with non-negative wall pressure, integer-mL split/merge between 27 L interior and 0.5 L surface parcels) loaded with a 40 m³ rogue wave plus 10 m³ flooding a hold, running 4 ships in parallel on M1 Pro.
- **Deciding numbers:** **Fail** if single-ship peak step exceeds **1.5 ms** on one performance core (or 4 ships exceed **2.0 ms** wall time), if two runs on different CPUs diverge in ship water mass or torque, or if dam-break front speed misses analytic speed by more than **10%**.

### Test 3 — 10-Minute Storm, Shallow Puddle & Capsize Leak Proof (Headless + Short Clip, ~1 hour)
- **Setup:** Run Test 2's solver for 36,000 steps (10 simulated minutes) through storm waves, draining to a 2 cm deck apron, and rolling cleanly to 180 degrees upside down with an open hatch and 5 cm bulwarks.
- **Deciding numbers:** **Fail** if total conserved mass (Loose Water + Wet Film + logged sea exchange) drifts by more than **0.1%** (10x stricter than the 1% spec), if **any single parcel** tunnels through a 5 cm solid plank, or if a resting 3 cm deck pool jitters by more than **5 mm** vertically.
