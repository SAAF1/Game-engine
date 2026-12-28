# Round 24 — Doubts & Three Smallest Deciding Tests

## What Most Likely Fails

1. **Close-up tearing look at 1 m (highest risk):** Flattening 8–10 cm (0.5–1 L) surface parcels into grid-oriented ellipsoids and carving holes via a material-space 3D Voronoi thickness mask could still betray its coarse particle count up close. If violent impacts around a mast or rail stretch material coordinates unevenly, adjacent Voronoi rims may misalign and read as overlapping spotted discs or flickering holes instead of continuous curved strands pinching into drops.
2. **CPU single-core budget at 40 m³ peak (second risk):** Our 1.10 ms CPU estimate for 12,000 adaptive 2x2x2 FLIP/APIC parcels plus a 3-level warm-started multigrid solve on ~12,000 wet cells is worked out from a JavaScript 3x3x3 MLS-MPM benchmark rather than measured in Rust on M1 Pro. If sparse brick hashing, split/merge bookkeeping, or cut-cell pressure smoothing push one peak ship above ~2.5 ms CPU (or 4 parallel ships past ~3 ms wall time), the 60 Hz physics step will miss frame budget.
3. **Shallow puddles and thin planks on a 15 cm grid (third risk):** A 2–5 cm receding deck sheet lives entirely inside the bottom layer of 15 cm cells. If FLIP velocity noise makes calm pools buzz or bead up before handing off to Wet Film, or if 12 m/s impacts tunnel across 5 cm bulwarks or deckheads during a 180-degree capsize, Acceptance Points 2, 3, and 7 fail.
4. **Sea-to-rail optical fusion and filter cost (fourth risk):** Blending analytical sea depth with ellipsoid depth across the 1.5 m hull collar can leave a brightness step or halo if the Narrow-Range filter radius is mis-scaled, and full-frame smoothing at 1707x960 on M1 Pro is unmeasured in our engine.

---

## Three Smallest Deciding Tests (Most Doubtful First)

### Test 1 — 1 m Tearing-Sheet Visual Falsification (GPU Shader Prototype, ~2 hours)
- **Setup:** Drop 4,000 synthetic 8 cm (0.5 L) anisotropic ellipsoids oriented by density gradient and velocity shear over a static rail, mast, and open hatch in front of our sea mesh, writing into one shared depth/thickness/air buffer with 2-pass Narrow-Range smoothing, material-space 3D Voronoi-rim tearing, and close-range (<25 m) drag-sorted micro-drops. Film 5 seconds from 1 m and 20 m on M1 Pro at 2560x1440 (2/3 scale).
- **Deciding numbers:** **Fail** if gross GPU render cost exceeds **1.8 ms** on M1 Pro, or if the owner spots discrete balls, vertical curtain streaks, spotted pancake artifacts, or a visible sea-to-rail seam at 1 m.

### Test 2 — CPU Rust Adaptive 2x2x2 FLIP/APIC Stress Test (Headless Benchmark, ~2 hours)
- **Setup:** Run a Bevy-free Rust test of one rolling 29 m ship (15 cm sparse 4x4x4 bricks, Batty cut-cell faces, 1 step at 60 Hz, warm-started 3-level multigrid with non-negative wall pressure, integer-mL split/merge between 27 L interior and 0.5 L surface parcels) loaded with a 40 m³ rogue wave plus 10 m³ flooding a hold, running 4 ships in parallel on M1 Pro.
- **Deciding numbers:** **Fail** if one peak ship exceeds **1.5 ms** on one performance core (or 4 ships exceed **2.0 ms** wall time), if two runs on different CPUs diverge in ship water weight or torque, or if dam-break front speed misses analytic speed by more than **10%**.

### Test 3 — 10-Minute Storm, Shallow Puddle & Capsize Proof (Headless + Clip, ~1 hour)
- **Setup:** Step Test 2 for 36,000 frames (10 simulated minutes) through storm waves, draining to a 2 cm deck apron, and rolling to 180 degrees upside down with an open hatch and 5 cm bulwarks.
- **Deciding numbers:** **Fail** if total conserved mass (Loose Water + Wet Film + sea exchange) drifts over **0.1%** (10x tighter than the 1% spec), if **any parcel** leaks through a 5 cm solid plank, or if a resting 3 cm pool jitters over **5 mm** vertically.
