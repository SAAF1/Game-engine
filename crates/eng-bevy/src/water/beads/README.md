# Beads

Draws the loose water of [ONE-WATER](../../../../../docs/specs/ONE-WATER.md), test 1. Off: nothing in the engine uses it yet. The processor moves pieces of about two litres. Here the graphics card draws each as 4 to 64 beads joined to one skin. Beads hold no water, decide nothing, are read by nobody and stay within 45 cm of their piece.

| File | Does |
|---|---|
| `mod.rs` | What comes in after each step: a `Moment` of pieces and the cells they moved through |
| `handfuls.rs` | How many beads each piece gets: more near the eye, none for water that lies or is inside full water |
| `move.wgsl` | Tells small cells of 6 cm where the beads are, then moves them. Falling water goes with the cells and with its piece's stretch and spin. A bead pulled too far, or thin and in the wind, lets go: it flies alone with drag and begins again in its piece when it lands or is 45 cm away |
| `level.rs`, `level.wgsl` | Water that lies gets no beads: it is one smooth surface through the levels of the cells, drawn into the same depth and sums. Water falling onto it is not counted. Foam is a net that its speed carries and that thins out as the cells lose air |
| `beads.wgsl` | At half size, twice: first plates of dense white beads into a depth buffer with no color, so that the card hides what is hidden, then the sums of what lies before the front or within 14 cm behind it. Clear and thin beads hide nothing, otherwise they cut holes into the level. Distances are summed as 1 / metres, which stays exact before an empty sky |
| `skin.wgsl` | One distance from those sums, evened out without crossing edges, then normal, thickness and air. The scene's depth goes in after the plates, because a shader that writes depth stops early hiding |
| `drops.wgsl` | Beads that are alone, as lenses at full size: what is behind them upside down, smeared along their way as a camera would |
| `color.wgsl` | Colors at full size. A stand-in until the sea's own function does it |
| `drawer.rs` | Buffers, pictures and passes |
| `tray.rs` | A tray with rail, post and hatch for tests: pours water into a `Tank` of `eng-ocean` |
| `timing.rs` | The Mac test: `--mac-test z`. Switches the savings (`Spares`) on one after the other |

Pictures: `BEADS=<folder> cargo test -p eng-bevy --features dev --lib beads -- --ignored`. `VIEWS`, `FIRST`, `LAST`, `EVERY`, `WIDTH`, `LITRES`, `DRAWS`, `STIRS`, `RIDES` (`true` or `false`), `MOST`, `LEVEL`, `PLATES` and `COARSE` change them, see `tests.rs`.
