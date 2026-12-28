# Liquid
Water as pieces that press and push on each other, worked out on the graphics card. The trial of [ONE-WATER](../../../../../docs/specs/ONE-WATER.md). It needs only `wgpu`, no Bevy. Only [`close_up/`](../close_up/) uses it, with `--close-up`; it is off otherwise.

| File | Does |
|---|---|
| `mod.rs` | `Liquid`: a box, its walls, its pieces. `feel` says what pulls and turns, `move_on` adds steps to the card's work |
| `moves.wgsl` | A step in four parts: empty the cells, pieces `give` to them, `push_cells`, pieces `take` from them |
| `columns.rs` | Walls from a map of columns: floors, slabs, gaps |
| `following.rs`, `following.wgsl` | Pieces are born, leave, and stay near what a flat map says: how much water, how fast |
| `balls.rs`, `balls.wgsl` | Draws pieces as plain balls into a picture of its own, to look and to measure |
| `timing.rs` | How long moving and drawing take: `eng-view <any scenario> --mac-test x --benchmark report.txt`, without a window |
| `trial.rs`, `tests.rs` | A burst dam with a post and a hatch, and the proofs |

## How it works
- **Method:** MLS-MPM (Hu and others 2018, "A moving least squares material point method"), laid out as in [WebGPU-Ocean](https://github.com/matsuoka-601/WebGPU-Ocean) (MIT, Copyright (c) 2025 matsuoka-601). Written anew here. Cells add up in whole numbers, because not every card can add fractions from many places at once.
- **One round over pieces and cells for each step, not two:** how full the water is comes back with the speeds, is moved on by how fast it draws together, and pushes in the next step.
- **Walls** are a distance for each cell. They count as full of water and push back. Without that, water at rest crept up every wall for ever.
- **Steps:** the proofs use 480 a second for pieces of 5 cm. The dam also ran as it should with 240. The speed of sound is 16 m/s, so water 1 m deep is squeezed by 4%.

## In a ship (`close_up/`)
- **A close-up, never a second truth.** How much water is on deck and how fast it runs comes from `held.rs`, and what comes over the rail from `blows.rs`. Nothing is read back.
- `site.rs` turns the hull's floors into walls, 10 m long around the wave. `mod.rs` wakes that box when a wave comes over a rail within 40 m of the eye, and lets it sleep 12 s after the last one.
- `draw.rs`, `pieces.wesl`, `skin.wesl`: pieces go into a picture of distance and one of thickness, air and speed. Both are evened out. One material then colors each pixel with the sea's light.
- To see it: `eng-shot <scenario> --close-up --film <camera> --start 25.8 --seconds 3`. Below 5 pictures a second every step counts as a jump, and no pieces come over.

## What is proven
In software, without a graphics card, with pieces of 5 cm:
- A burst dam reaches four marks within 10% of what Martin and Moyce measured in 1952. **Their numbers are from memory** and need checking. It is behind at the first mark (9.7%) and then as fast.
- After 12 s water is level within 7.5 cm, and as many pieces are there as at first.
- Shaken and turned hard, no piece gets through a wall, a post or a slab two cells thick.

## Not good yet
- The drawn surface lies up to half a cell too low, because the uppermost pieces pack closer. The skin has to add that.
- Walls thinner than two cells can leak.
- Air is only carried along. Pieces take none in.
- **The close-up in a ship is unfinished and paused** ([film](../../../../../docs/pictures/2026-12-28-liquid/wave-over-the-rail-unfinished.mp4)). Falling water shows regular upright streaks, there are no drops where it tears, and the lumps it should replace are still drawn too. Pieces also hit the lid of the box, 4.1 m up. 10 minutes aboard without gain or loss is untested.
- **Moving costs too much, and it is the pieces, not the cells.** On an M1 Pro, 4 steps take 0.51 ms for 393,120 cells alone, and 6.75 ms with 50,000 pieces sorted by cell (9.0 mixed up). Drawing them as balls takes 0.20 ms. The numbers are in `docs/mac-speed-hour/48-loose-water/part-1.txt` on the branch `mac/speed-results`. The close-up in a ship has not been timed.
