# Round 26 Air-Solver Proof Trial

Fair offline 3D comparison of four air-moving solvers (`truth`, `rival_b`, `rival_c`, `solver_e`) across three torture cases (`case1_gun_wall`, `case2_fireball`, `case3_dust_floor`) with identical Lagrangian smoke pieces, thermodynamics, lighting, and volumetric rendering.

## Build & Run
```bash
g++ -O3 -fopenmp -march=native -std=c++17 docs/research/round26/trial/sim.cpp -o /tmp/r26_sim
/tmp/r26_sim /tmp/r26_frames docs/research/round26/trial/metrics.json
python3 docs/research/round26/trial/make_sheet.py --frames /tmp/r26_frames --metrics docs/research/round26/trial/metrics.json --out docs/research/round26/proof-sheet.jpg --clean-frames
```

Outputs:
- `docs/research/round26/proof-sheet.jpg` — 4×9 comparison sheet (< 1 MB)
- `docs/research/round26/trial/metrics.json` — per-solver timing, wall penetration, centroid/spread, peak speed, and enstrophy metrics
