# eng-ocean
Waves (`WaterSurface`) and `buoyancy`, as pure math. Knows nothing about physics engines or rendering.

| Need | Use |
|---|---|
| Read and check a sea file | `SeaState::from_ron` |
| A sea made by a wind | `wind` in the sea file, see [below](#a-sea-made-by-a-wind) |
| Height, normal and velocity of the water anywhere | `GerstnerOcean::sample`, or `FlatWater` in tests |
| The forces on a hull for one step | `buoyancy` |
| Columns for a box-like hull | `HullFloat::box_columns` |
| Where calm water should reach on the hull | `HullFloat::waterline` |
| Loose water in anything that moves: on a deck, in a hold, a pool, a bucket | `basin::Basin`. `Basin::add` pours some in, `Felt` says what the holder feels, `Basin::show` fills `basin::Held` for whoever draws it |
| All loose water as pieces of 2 l in a box with walls and openings, in any position. [`eng-sim`](../eng-sim/README.md) gives one to an object that has `loose`. See [One water](../../docs/specs/ONE-WATER.md) | `pieces::Tank`: `put` water in, `step` with a `Felt`, read `pieces`, `left`, `wet`, `at`, `push` and the `book`. `waters` gives level, fill, speed and air of each cell with water, `down` which way is down. `stand` tells it what stands outside one of its `doors` |
| Water torn off and flying, from anything to anything, and the book of it | `lumps::Lumps`: `tear` takes it out of a `Form`, `land` gives all or part of it to another, `Lump::at` is its path, for shaders too |
| A wave's direction, wavenumber and frequency, for the shader | Methods on `Wave` |

- The wave formula is shared with the water shader. It is in the [interfaces](../../docs/specs/M1-INTERFACES.md#eng-ocean).
- `velocity` is that of the water itself, not of the wave shape.
- **Waves push along the slope of their pressure,** not only up, and less the deeper a column reaches (`WaterSurface::below`). Pushed only upwards, ships rolled about 2.5 times too far. The hull itself still doesn't disturb the waves.
- Drag fades in over the first tenth of a column, so touching the water doesn't jerk the hull.
- Columns are lines without width, so a hull lying at exactly 90° gets or loses each column's lift in one jump.
- `drag_vertical` is also what damps rolling. Too little makes a hull roll hard in waves near its own rhythm.
- **Loose water** (`basin`) is the full shallow water equations at second order. [Its tests](tests/basin.rs) compare it with known answers: a swing takes the right time within 0.1%, a burst dam runs right within 2%. It is one layer: it can't fold over or leave the floor.
- **Pieces** (`pieces`) are FLIP with a pressure that only pushes. [Its tests](tests/pieces.rs): not a millilitre is lost in ten minutes of rolling, it lies level within 2 cm upright, at 60 degrees and upside down, weighs what it should within 5%, and gives the same number on every run. Over a broken dam comes 88 to 105% of what Ritter's solution says. `eng-view --mac-test y` times it.
  - Its limits: a hole of a single 20 cm cell lets through three quarters of what it should, one of two cells nine tenths. Pieces in a cell that isn't full lie low in it, up to 10 cm under the level that `at` gives, so draw still water by `at`.
  - The sea outside a door is a height, not pieces: it holds back what is inside, comes in by the usual weir formula where it stands higher, and takes away for good what runs out.
- `cargo bench -p eng-ocean` times the work for a 60-column hull.

## A sea made by a wind
A sea file holds either `waves`, written by hand, or `wind`. [`m2.sea.ron`](../../scenarios/m2.sea.ron) is the example. Wrong values are refused with a reason. A trial for job L7 of the proposed Milestone 2 plan.

**What ships feel is a sum of waves, not a grid transform.** `WindSea::waves` cuts the spectrum into 96 waves, plus 16 for each swell. Each has its own length and direction, so nothing ever repeats, and the CPU and the GPU add up the same list with the same [formula](../../docs/specs/M1-INTERFACES.md#eng-ocean). A grid repeats every tile, and the CPU would have to work out the whole grid, or another sea.

| Part | From |
|---|---|
| Energy by wave length | JONSWAP: Hasselmann et al. 1973. Swell has the same shape, only narrower: Goda 1983 |
| Longest fetch allowed | Where JONSWAP reaches the fully developed sea of Pierson and Moskowitz 1964 |
| Directions | `sech²` spreading: Donelan, Hamilton and Hui 1985, with Banner 1990 for short waves |
| Swell's spread | Goda's `s_max` = 75, about 9°, for swell that has come a long way |
| `rows`, off unless a sea file asks | No measurement: moves the longest wind waves towards swell's peak and spread, at the same height |
| Steepness of the smallest ripples | Cox and Munk 1954. Only in pictures |

- **Physics feels waves of 10 m and longer** (`SHORTEST_FELT`), and only those move the drawn surface. Shorter ones only tilt the light, so only they may depend on quality. `WindSea::density` describes them, and `eng-bevy` draws them from tiles. What physics leaves out has a standard deviation of about 8 cm in `m2.sea.ron`, and more near a coast in a gale: 14 cm at 30 m/s over 2 km. A wind too light for such waves leaves ships in flat water. Small boats need more thought.
- **How CPU and GPU agree:** phases are worked out in `f64` relative to the render origin, and the shader adds the same waves in `f32`. What is left is the drawn triangles cutting off curves. Measured from pixels up to 150 m away: at worst 48 mm, at 1080 lines; 42 mm in 22 more views of 360 lines of two seas, also straight down from 130 m, 140 km from the world's origin and after an hour. The gate is 50 mm.
- **Wind speed** is the project's one meaning, U10: the mean wind 10 m above the water, without gusts (`wind_speed_10m`), as in `eng-env`. Headings are where it blows to.
- **Every machine gets the same sea.** Only plain arithmetic, square roots and `libm` are used, and a test compares the exact bits.
- **Heights:** JONSWAP's spectrum adds up to about 30% more than its own separate height law. We use the spectrum as published. At the longest fetch it therefore ends up higher than a fully developed sea: 11.6 m at 20 m/s, where Pierson and Moskowitz give 9.0 m. The shipped sea is within a few percent of theirs.
- **Sharp waves lower the mean level a little,** because their crests are narrow and their troughs wide: 25 cm at 20 m/s and the longest fetch.
- **Folding:** the crests of a hundred waves never all meet, so the rule for waves written by hand would be far too strict. Folding must instead be at least 7 standard deviations away.
- **Not covered:** shallow water. The shared formula is for deep water.

**Cost** of `m2.sea.ron` (112 waves), measured on a shared cloud machine with `cargo bench`:

| Work | Time | Share of a 60 Hz step |
|---|---|---|
| One sample | 1.8 µs | |
| 600 samples | 1.05 ms | 6.3% |
| A hull of 60 columns, with buoyancy | 0.23 ms | 1.4% (0.04 ms with three waves) |
