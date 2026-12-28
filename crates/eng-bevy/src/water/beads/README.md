# Beads

Draws the loose water of [ONE-WATER](../../../../../docs/specs/ONE-WATER.md), test 1. Off: nothing in the engine uses it yet. The processor moves pieces of about two litres. Here the graphics card draws each as 4 to 64 beads joined to one skin. Beads hold no water, decide nothing, are read by nobody and stay within 45 cm of their piece.

| File | Does |
|---|---|
| `mod.rs` | What comes in after each step: a `Moment` of pieces and the cells they moved through |
| `handfuls.rs` | How many beads each piece gets: more near the eye, more for falling than for lying water |
| `move.wgsl` | Tells small cells of 6 cm where the beads are, then moves them. Falling water goes with the cells of the pieces, spreads over the room its piece has and draws together where the small cells are fullest. It is not stretched along its speed. Lying water is put on the level read from the cells |
| `beads.wgsl` | At half size: the nearest bead, then the sums of all within 14 cm behind it |
| `skin.wgsl` | One distance from those sums, evened out without crossing edges, then normal, thickness and air |
| `color.wgsl` | Colors at full size. A stand-in until the sea's own function does it |
| `drawer.rs` | Buffers, pictures and passes |
| `stand_in.rs` | Moves pieces like the [prototype](../../../../../docs/research/deep-water/prototype/), only until `eng-ocean` has them |
| `timing.rs` | The Mac test: `--mac-test z` |

Pictures: `BEADS=<folder> cargo test -p eng-bevy --features dev --lib beads -- --ignored`. `VIEWS`, `FIRST`, `LAST`, `EVERY`, `WIDTH`, `LITRES`, `DRAWS` and `STIRS` change them, see `tests.rs`.
