# Energy in a snapped stick
Worked out without the engine by `expected.py` (half a minute); the test reads `sticks.ron`. Oak, no gravity.

| | Scene | Load | Left after tearing | Tearing | Breaks at | Free | Flies |
|---|---|---|---|---|---|---|---|
| A | 60 x 60 mm, hit 1.4 m out, 12 kg at 9 m/s | 2571 N | 236 J ± 20 % | 43 J | outer bolt | 5.18 kg | 27-340 J |
| B | 50 x 80 mm, hit 0.5 m out, 20 kg at 8 m/s | 6667 N | 88 J ± 45 % | 48 J | outer bolt | 5.76 kg | 44-445 J |
| C | 50 x 50 mm, bolted both ends, 15 kg at 10 m/s | 4220 N | 222 J ± 12 % | 30 J | middle | none | 0-290 J |
| D | as A, 1 m/s | holds | | | | | |

- Loads are good to 10 %. Energies are for a slow push; beam pieces of 50, 25 and 12.5 mm agree with the formulas.
- A, B: the spread is the bolts. If they clamp, 205 and 50 J; if the stick turns in them, 267 and 119 J.
- C: one bolt cannot clamp: at 18 MPa a 50 mm grip holds about 560 of the 2083 N m needed. So it turns.
- C clamped: same energy, twice the load, breaks at the bolts first, and 3.6 kg may come free.
- D: the blow brings 6 J and A needs 248 J or more. Struck, it reaches 16-23 of 100 MPa.
- **A real blow differs.** The stick is still shaking when it breaks. Left after tearing would be:
  A 21-161 J, B 124-202 J, C 201 J (104 clamped). Only C, turning, agrees with the slow push.
  Use these `stored_j` only for an engine that works it out as a slow push.
- Flies, most: all that is left goes into the piece, plus its share of the blow while moving with the striker; 10 % added.
- Flies, least: flight and turning the struck piece already had at the break, less 20 %. Trembling is not counted.
- Left out: bolt holes, splinters, dents, damping, gravity, crushing of the bent side at 18 MPa.
- Assumed: shear stiffness 0.8 GPa (adds 1-6 % energy), squeeze stiffness under the blow 1 GPa.
