# eng-env
One field of wind and weather: a pure function of seed, place and time. No pictures, no physics engine, no stored state.

| Need | Use |
|---|---|
| Read and check a weather file | `Climate::from_ron`, or `Climate::preset` for one in [`presets/`](./presets) |
| The field for one seed | `Environment::new` |
| Everything at one time. Make one per step | `Environment::at` |
| Velocity of the air anywhere, with gusts | `Moment::wind` |
| Wind without gusts | `Moment::mean_wind`, `wind_speed_10m`, `wind_direction` |
| Cloud, rain, drying, sight, temperature, humidity | `Moment::weather` |

**Wind speed** in files and in `wind_speed_10m` is the mean over 10 minutes, 10 m above the surface, without gusts. Sea spectra call it U10. Headings are where the air moves *to*, degrees clockwise from north (-Z), as for waves.

## What it does
- Answers are the same bits in any order, on any thread and for any time, also before 0. `tests/field.rs` holds a fingerprint that CI compares on Linux and macOS.
- Gusts are eight layers of noise that drift with the wind. Every 10 minutes a new pattern fades in over 2 minutes, so nothing repeats.
- `size` in `Moment::wind` averages out gusts smaller than the thing they hit. At 26 m/s and 60 steps per second the wind on a point can jump by 7 m/s in a step, on something 10 m wide by 1 m/s.
- Surfaces get wet from `rain_mm_h` and dry by `drying_mm_h`. How wet something is has a history, so the game adds that up.

## Where the formulas come from
Each function in `src/wind.rs`, `src/gusts.rs` and `src/air.rs` names its source. `tests/published.rs` measures the finished field against them.

| Quantity | Source | Measured |
|---|---|---|
| Wind by height | Deaves and Harris 1978, sea drag from Garratt 1977 | Within 0.01 m/s from 1 to 1000 m |
| Gust strength | Panofsky and Dutton 1984, Hanna 1982 | 93 to 98 % along, 94 to 97 % across, 86 to 98 % up |
| Gust spectrum | Kaimal, as in IEC 61400-1 | 0.82 to 1.18 times, 0.008 to 1.6 Hz |
| Slope for small eddies | Kolmogorov 1941: -1.67 | -1.58 |
| Likeness 3 to 60 m apart | Coherence in IEC 61400-1 | Within 0.04 |
| Strongest 3 s in 10 minutes | Davenport 1964: 1.24 at sea, 1.36 over grass | 1.23 and 1.34 |

## Cost
`cargo bench -p eng-env`, one cloud core: `at` 0.4 µs, `wind` 0.3 µs, `weather` 0.13 µs. While two gust patterns overlap, a fifth of the time, `wind` takes 0.6 µs. 1000 wind queries take 2 to 4 % of a step.

## Limits
- One mean wind for the whole area. Cloud, rain and temperature vary from place to place; wind differs only by height and gusts. No shelter behind hills or buildings.
- Gust patterns drift at the 10 m wind speed at every height.
- Neutral air: no thermals, no still nights. Gusts don't conserve air volume, and along and up are unrelated.
- Eddies shorter than about 2 m are left out.
