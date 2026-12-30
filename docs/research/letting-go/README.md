# Trial of "when something lets go"

The trial behind [rule 10 of Breaking](../../specs/BREAKING.md#10-when-something-lets-go), 2026-12-30. Outside the engine. `things.txt` holds nine unlike things for `trial.py` and `bent.py`; the sums never ask which one it is. The other scripts have their few numbers inside. Run from this folder with Python and numpy.

| File | Does |
|---|---|
| `trial.py` | The rule against springs and masses, for all nine |
| `bent.py` | The same for bent things, finer |
| `stays.py` | What loses its load without breaking |
| `physics.py` | What a rope that is itself a spring holds and throws |
| `whip.py` | The net at 60 pictures a second, six ways |
| `bench.rs` | What 20 whipping ropes cost |

Not tried: the engine itself, a rocking floor, real films. The numbers of the materials are round guesses. `whip.py` leaves a file `whip.npy` of 6 MB; don't commit it.
