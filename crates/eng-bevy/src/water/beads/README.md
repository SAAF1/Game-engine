# Beads

Draws the loose water of [ONE-WATER](../../../../../docs/specs/ONE-WATER.md). Always on, aboard bodies whose scenario says `loose: ()`, such as [`storm_loose`](../../../../../scenarios/storm_loose.scenario.ron). It takes the place of what is guessed to lie aboard. The processor moves pieces of about two litres. Here the graphics card draws each as 4 to 64 beads joined to one skin. Beads hold no water, decide nothing, are read by nobody and stay within 45 cm of their piece.

| File | Does |
|---|---|
| `mod.rs` | What comes in after each step: a `Moment` of pieces and the cells they moved through |
| `engine.rs` | The way into the scene: which loose water the eye sees, when it is moved and drawn, and the mesh its skin is colored on. The switch is `LooseWater` |
| `hand.rs` | Records what the simulation says in its fixed steps, so that it is the same however many pictures are drawn |
| `field.rs` | What is in every cell, kept from step to step, so that only what changed is looked at. Water over an edge as narrow as a rail or a hatch's rim doesn't lie, whatever the cells say: beads show it |
| `sheets.rs` | Pieces that fall side by side are one sheet: each gets a flat patch that reaches to its neighbours, thinner the farther apart they are, and none beyond 55 cm. On the processor; what it costs isn't measured |
| `damp.rs` | Which spots the water has wetted: what it touches, what sticks to the walls by the simulation's count, and what runs down from there. It dries within 75 s. Only for the eye. [`surface/soaked.rs`](../../surface/soaked.rs) brings it to wood and iron. `--loose-wets-nothing` leaves it out |
| `open.rs` | How much of the sky each cell sees, and where: a hold is dark, and water in it mirrors the hold |
| `handfuls.rs` | How many beads each piece gets: more near the eye, none for water that lies or is inside full water |
| `hidden.rs` | Which water the eye can't see for walls and decks: it gets no beads |
| `move.wgsl` | Tells small cells of 6 cm where the beads are, then moves them. On a sheet they lie side by side on their piece's patch as long strands. Falling water goes with the cells and with its piece's stretch and spin. A bead pulled too far, or thin and in the wind, lets go: it flies alone with drag and begins again in its piece when it lands or is 45 cm away |
| `level.rs`, `level.wgsl` | Water that lies gets no beads: it is one smooth surface through the levels of the cells, drawn into the same depth and sums. Water falling onto it is not counted. Foam is streaks drawn out along the flow, which its speed carries and which thin out as the cells lose air |
| `beads.wgsl` | At half size, twice: first plates of dense white beads into a depth buffer with no color, so that the card hides what is hidden, then the sums of what lies before the front or within 14 cm behind it. Clear and thin beads hide nothing, otherwise they cut holes into the level. A falling bead is drawn larger than it is so that it joins, but counts only the water it holds, so a sheet of 1 cm is clear. A strand carries its own streaks of air and frays at its ends: a pattern from outside would curl around its bumps. Distances are summed as 1 / metres, which stays exact before an empty sky |
| `skin.wgsl` | Which tiles of 16 by 16 pixels hold water; nothing after that looks at the others. Then one distance from the sums, evened out without crossing edges, and from it normal, thickness and air. The scene's depth goes in after the plates, because a shader that writes depth stops early hiding |
| `drops.wgsl` | Beads that are alone, as lenses at full size: what is behind them upside down, smeared along their way as a camera would |
| `lit.wesl` | Colors at full size with the sea's own light, ripples and foam, inside the scene's transparent pass. Leaves out lying water that has no floor straight below it, because the cells of 20 cm are coarser than the wood. What falls fast takes in air, and has torn to strings where it is thinner than a few millimetres |
| `color.wgsl`, `stage.rs`, `scene.wgsl` | A stand-in for the engine with a plain sky and wooden boxes. Only for trials |
| `card.rs` | The graphics card without a window, and buffers on it |
| `drawer.rs` | Buffers, pictures and passes |
| `tray.rs` | A tray with rail, post and hatch for tests: pours water into a `Tank` of `eng-ocean` |
| `timing.rs` | The Mac test `--mac-test z`: the tray, one way of drawing after the other. `--mac-test i` compares it with the old guess in a real scene with loose water. Give it `--from` a second at which there is any (24 for `storm_loose`); each line of the report says how many pieces there were |

`--loose-without edges,falls,rests,smooth` draws parts the older way, to see what each one does:

| Name | What it is |
|---|---|
| `edges` | Water that moves is less clear the faster it goes, and wood is darker along its edge |
| `falls` | Falling water stays together where the cells hold enough of it, and is murkier |
| `rests` | Only water that has come to rest gets the level surface, and no shore around fewer than 3 wet cells |
| `smooth` | Evening out skips pixels where the water already lies smooth |

Pictures: `BEADS=<folder> cargo test -p eng-bevy --features dev --lib beads -- --ignored`. `VIEWS`, `FIRST`, `LAST`, `EVERY`, `WIDTH`, `LITRES`, `DRAWS`, `STIRS`, `RIDES` (`true` or `false`), `MOST`, `WET` (`true` or `false`) and `COARSE` change them, see `tests.rs`.

Not there yet:
- Thin water that runs out over the planks looks like a gray haze, not like a clear film with a sharp edge.
- A lone piece in a sheet's place is still a white ball, and where sheets cross there are thin outlines.
- A third of the size far away. `Spares::coarse` sets it for the whole picture, only to measure it.
- Sheets over the rail, spray and rain are still the older ones, drawn beside this.
