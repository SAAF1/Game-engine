# eng-ocean
Waves (`WaterSurface`) and `buoyancy`, as pure math. Knows nothing about physics engines or rendering.

| Need | Use |
|---|---|
| Read and check a sea file | `SeaState::from_ron` |
| Height, normal and velocity of the water anywhere | `GerstnerOcean::sample`, or `FlatWater` in tests |
| The forces on a hull for one step | `buoyancy` |
| Columns for a box-like hull | `HullFloat::box_columns` |
| Where calm water should reach on the hull | `HullFloat::waterline` |
| A wave's direction, wavenumber and frequency, for the shader | Methods on `Wave` |

- The wave formula is shared with the water shader. It is in the [interfaces](../../docs/specs/M1-INTERFACES.md#eng-ocean).
- `velocity` is that of the water itself, not of the wave shape.
- **Waves push along the slope of their pressure,** not only up, and less the deeper a column reaches (`WaterSurface::below`). Pushed only upwards, ships rolled about 2.5 times too far. The hull itself still doesn't disturb the waves.
- Drag fades in over the first tenth of a column, so touching the water doesn't jerk the hull.
- Columns are lines without width, so a hull lying at exactly 90° gets or loses each column's lift in one jump.
- `drag_vertical` is also what damps rolling. Too little makes a hull roll hard in waves near its own rhythm.
- `cargo bench -p eng-ocean` times the work for a 60-column hull.
