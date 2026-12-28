# Round 24 — Doubts & Deciding Tests (Round 1 Draft)

*Status: Round 1 draft — will sharpen after Round 2 resolves the coarse-grid sluggishness vs parcel-resolution tension.*

## What Most Likely Fails in Round 1
1. **Sluggish "molasses" motion and blunt splashes at 1 m:** A 25–30 cm pure Eulerian CPU grid smears thin 5 cm deck sheets and loses momentum around 20 cm masts and hatch coamings. Human vision detects fluid viscosity strongly from splash irregularity and front speed ([van Assen et al. 2018](https://pmc.ncbi.nlm.nih.gov/articles/PMC5807092/) `[source]`).
2. **Tracer drift from CPU truth:** Passive GPU skin tracers advected on a coarse velocity grid can pile up or separate from the CPU fill boundary during violent wave slams.
3. **CPU multi-ship budget:** Scaling a 3D CPU solver across 4 rolling ships plus 400 crewmen within <1.5 ms CPU time is unverified.

## Three Smallest Deciding Tests (Round 1)
1. **Coarse-Grid vs Adaptive-Parcel 1 m Splash Test:** Compare a 25 cm Eulerian grid against 6,000 adaptive `2x2x2` Linear-APIC parcels in a rolling deck + mast + hatch drop; fail if crest speed lags analytic dam-break by >15% or mast splash reads as jelly at 1 m.
2. **CPU Rust SIMD Micro-Benchmark:** Time 8,000 `2x2x2` APIC parcels on a 30k-cell grid for 2 substeps on 1 M1 Pro performance core; fail if >1.0 ms/frame.
3. **GPU Anisotropic Voronoi-Tear Shader Test:** Render 6,000 stretched parcels + drag-sorted analytical drops into one shared depth/thickness buffer at 1707x960 on M1 Pro; fail if >1.5 ms GPU or if vertical curtain streaks or discrete balls remain visible at 1 m.
