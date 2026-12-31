# eng-env
One field of wind and weather: a pure function of seed, place and time. No pictures, no physics engine, no stored state.

**Making this faster, or building on it:** see the proposed savings in [SAVINGS.md](../../docs/SAVINGS.md). Optional. Weather will change while one plays: [LATER.md](../../docs/LATER.md#rules-that-keep-likely-later-games-possible).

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
- Gusts are ten layers of noise that drift with the wind. Every 10 minutes a new pattern fades in over 2 minutes, so nothing repeats.
- Clouds and rain come in patches of four sizes, each layer turned at random, that drift 1.5 times as fast as the wind 10 m up.
- `Clouds` shades the ground and `Fog` lies on it in banks. Both drift, and both are worked out the same on a graphics card.
- `Storm` says when and where lightning strikes, how it flickers and which way its channel goes. Nothing in it draws, sounds or burns.
- `size` in `Moment::wind` averages out gusts smaller than the thing they hit. In the `storm` preset, where the test's mean wind reaches 30 m/s, and at 60 steps per second the wind on a point can jump by 7 m/s in a step, on something 2 m wide by 3.6 and on something 10 m wide by 1.4.
- Surfaces get wet from `rain_mm_h` and dry by `drying_mm_h`. How wet something is has a history, so the game adds that up.
- Files whose gusts could pass 200 m/s are refused.

## Where the formulas come from
Each function in `src/wind.rs`, `src/gusts.rs` and `src/air.rs` names its source. `tests/published.rs` measures the finished field against them, with the formulas written out again.

| Quantity | Source | Measured |
|---|---|---|
| Wind by height | Deaves and Harris 1978 | Within 0.01 m/s from 1 to 1000 m over grass at 20 m/s |
| Sea drag | Garratt 1977, levelling off at 0.0025 as in Donelan et al. 2004 | Within 1 % of Garratt up to 20 m/s |
| Gust strength, 3 to 600 m | Panofsky and Dutton 1984, Hanna 1982 | 94 to 98 % along, 95 to 98 % across, 91 to 98 % up |
| Gust spectrum along, across and up at 3, 10 and 60 m, 10 m/s over grass | Kaimal, as in IEC 61400-1 | 0.82 to 1.18 times, 0.008 to 1.6 Hz |
| Slope for small eddies | Kolmogorov 1941: -1.67 | -1.61 |
| Likeness 3 to 60 m to the side and 10 m up, along gusts | Coherence in IEC 61400-1 | Within 0.02 |
| Share felt by things 2 to 30 m wide | Vickery 1965 | Within 0.02 |
| Strongest 3 s in 10 minutes | Davenport 1964: 1.24 at sea, 1.36 over grass | 1.23 and 1.34 |

## Cost
`cargo bench -p eng-env`, one cloud core: `at` 0.6 to 0.75 µs, `wind` 0.4 µs, `weather` 0.23 µs. While two gust patterns overlap, a fifth of the time, `wind` takes 0.8 µs. 1000 wind queries take 3 to 5 % of a step.

## Limits
- One mean wind for the whole area. Cloud, rain and temperature vary from place to place; wind differs only by height and gusts. No shelter behind hills or buildings.
- Gust patterns drift at the 10 m wind speed at every height, so higher up they pass a fixed point too slowly.
- The slowest gusts high up are too weak in a storm: along the wind at 60 m, 0.008 Hz and 30 m/s they have 0.74 times the published power.
- Wide things feel changes from step to step 30 to 40 % larger than theory says.
- Gusts shorter than about 5 m are up to 1.3 times too strong in the spectrum. Eddies shorter than about 1 m are left out.
- Gusts across and up lose likeness with distance like those along the wind, because IEC 61400-1 only gives that one.
- Neutral air: no thermals, no still nights. Gusts don't conserve air volume, and along and up are unrelated.
- Above 21 m/s sea drag rests on laboratory measurements. Field measurements in hurricanes suggest it even falls above 33 m/s.
