# The picture test of the puffs

One cannon, two tries, one evening. Recordings of a smoke simulation (`grid.cpp`, `sim.py`), lit from six sides
(`relight.py`), cut and packed (`pack.py`). `toy.py` lays 40 of them out without the engine, in seconds.

Run in one folder with `old/ahead.webp` and `old/behind.webp`, the first recordings, whose steps of fire are kept:
`g++ -O3 -march=native -fopenmp -shared -fPIC grid.cpp -o grid.so`, then for 1 to 4 `sim.py $i rho/$i.npy` and
`relight.py $i 110`, then `pack.py <out>`.

The parts marked TRY in `crates/eng-bevy/src/smoke/` are only for this test. Nothing here was timed on a Mac.
