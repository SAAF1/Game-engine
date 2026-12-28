# Round 24 — Doubts & Three Smallest Deciding Tests

## What Most Likely Fails

1. **1 m close-up look of density-guided micro-drops and post-fusion tearing (highest risk):** Each 4 L (15.9 cm) CPU parcel spawns 8–12 GPU micro-drops riding the continuous 25 cm CPU RGBA16F velocity-and-density grid, then fuses in screen space before flow-advected cellular erosion carves holes and ligaments in thin airborne sheets. Up close at 1 m, two visual defects could still spoil the illusion: (a) if micro-drops pull too weakly up the continuous density gradient, fast splashes over a rail or mast may drift visibly apart from CPU mass; if they track too rigidly, they may reveal their 25 cm underlying grid spacing; (b) if flow-advected cellular erosion reads as a flat 2D noise cutout instead of glossy 3D retracting liquid rims, the owner will spot the trick immediately.
2. **Single-core CPU peak time at 10,000 parcels (second risk):** Our 0.60 ms average / 1.90 ms peak estimate on one M1 Pro performance core is worked out from a JavaScript 3x3x3 MLS-MPM benchmark ([flow-mpm-fluid](https://github.com/mauupa0/flow-mpm-fluid/blob/main/README.md) `[source]`) rather than measured in Rust on M1 Pro. If random L2 cache misses during 2x2x2 P2G/G2P, 2-substep SDF queries, or 16 SOR sweeps push a 40 m³ rogue wave above ~2.5 ms on one core (squeezing ships, 400 crew, and Bevy ECS), we must split one hero ship's P2G/G2P deterministically across 2–4 P-cores (~40 extra lines of fixed-order reduction).
3. **Shallow 4–8 cm deck puddles and 5 cm planks on a 25 cm grid (third risk):** On a flat 25 cm grid, a 4 cm receding deck puddle occupies only the bottom fifth of one cell row. If 1-iteration cell-pair separation plus speed-blended FLIP/PIC makes calm puddles jitter, break into 30 cm islands, or fail to thin smoothly into Wet Film, or if 12 m/s impacts tunnel through 5 cm bulwarks or stick to inverted deckheads during a 180-degree capsize, Acceptance Points 2, 3, and 7 fail.
4. **Sea-to-rail optical fusion and full-frame filter cost (fourth risk):** Narrow-Range smoothing at 1707x960 across the combined sea mesh and GPU micro-drop buffer is unmeasured on our M1 Pro engine. A brightness step across the 1.5 m collar, or filter plus shading exceeding ~2.2 ms gross GPU, would break Point 4 or Point 1.

---

## Three Smallest Deciding Tests (Most Doubtful First)

### Test 1 — 1 m G2P Micro-Drop & Post-Fusion Tearing Proof (GPU Shader Prototype, ~3 hours)
- **Setup:** Drive 1,500 synthetic 4 L parcels over a static rail, 45 cm mast, and open hatch in front of our analytical sea mesh using a continuous 25 cm RGBA16F velocity-and-density grid. Expand surface parcels into 16,000 atomic-free G2P micro-drops (density-gradient-guided ellipsoids for coherent sheets, un-blurred Villermaux drops for tearing edges), fuse sea and drops in one buffer with 2-pass Narrow-Range smoothing plus flow-advected post-fusion cellular tearing, and film 5 seconds from 1 m and 25 m on M1 Pro at 2560x1440 (2/3 scale).
- **Deciding numbers:** **Fail** if gross GPU cost (G2P + splat + 2-pass filter + shade delta) exceeds **2.2 ms** on M1 Pro, or if the owner spots 16–25 cm grouping, vertical curtain streaks, flat cutout holes, or a sea-to-rail seam at 1 m.

### Test 2 — Headless Rust Flat-Grid 2x2x2 FLIP + 16-SOR Benchmark (CPU Only, ~2 hours)
- **Setup:** Build a Bevy-free ~250-line Rust benchmark of one 30x9x6 m ship grid (25 cm flat array = 103,680 cells, static face-openness bytes, static 5 cm ship SDF, uniform 4 L parcels, 2x2x2 FLIP/APIC with speed-blended PIC damping, 16 warm-started SOR sweeps with non-negative wall pressure, 1-iter pair separation) loaded with a thin 8 cm 10 m³ deck wave (2,500 parcels) and a 40 m³ rogue wave (10,000 parcels), running 4 ships on 4 M1 Pro P-cores.
- **Deciding numbers:** **Fail** if 10 m³ average exceeds **0.9 ms** or 40 m³ peak exceeds **2.2 ms** on one P-core (before multi-core split), if two runs on different CPUs diverge by even 1 bit in ship water weight or torque, or if dam-break front speed misses analytic speed by more than **12%**.

### Test 3 — 10-Minute Storm, Shallow Puddle & 180-Degree Capsize Test (Headless + Clip, ~1 hour)
- **Setup:** Run Test 2 for 36,000 frames (10 simulated minutes) through repeated storm waves, draining to a 4 cm deck puddle over Wet Film, then rolling 180 degrees upside down with an open hatch and 5 cm bulwarks.
- **Deciding numbers:** **Fail** if conserved integer-mL mass drifts over **0.1%** (10x tighter than the 1% spec), if **any parcel** leaks through a 5 cm solid plank, if a resting 4 cm puddle jitters vertically over **5 mm**, or if inverted deck water hangs stuck to the ceiling longer than **0.15 s**.
