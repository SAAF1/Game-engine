# Liquid
Water as pieces that press and push on each other, worked out on the graphics card. The trial of [ONE-WATER](../../../../../docs/specs/ONE-WATER.md). **Nothing uses it yet.** It needs only `wgpu`, no Bevy.

| File | Does |
|---|---|
| `mod.rs` | `Liquid`: a box, its walls, its pieces. `feel` says what pulls and turns, `move_on` adds steps to the card's work |
| `moves.wgsl` | A step in four parts: empty the cells, pieces `give` to them, `push_cells`, pieces `take` from them |
| `balls.rs`, `balls.wgsl` | Draws pieces as plain balls into a picture of its own, to look and to measure |
| `timing.rs` | How long moving and drawing take: `eng-view <any scenario> --mac-test x --benchmark report.txt`, without a window |
| `trial.rs`, `tests.rs` | A burst dam with a post and a hatch, and the proofs |

## How it works
- **Method:** MLS-MPM (Hu and others 2018, "A moving least squares material point method"), laid out as in [WebGPU-Ocean](https://github.com/matsuoka-601/WebGPU-Ocean) (MIT, Copyright (c) 2025 matsuoka-601). Written anew here. Cells add up in whole numbers, because not every card can add fractions from many places at once.
- **One round over pieces and cells for each step, not two:** how full the water is comes back with the speeds, is moved on by how fast it draws together, and pushes in the next step.
- **Walls** are a distance for each cell. They count as full of water and push back. Without that, water at rest crept up every wall for ever.
- **Steps:** the proofs use 480 a second for pieces of 5 cm. The dam also ran as it should with 240. The speed of sound is 16 m/s, so water 1 m deep is squeezed by 4%.

## What is proven
In software, without a graphics card, with pieces of 5 cm:
- A burst dam reaches four marks within 10% of what Martin and Moyce measured in 1952. **Their numbers are from memory** and need checking. It is behind at the first mark (9.7%) and then as fast.
- After 12 s water is level within 7.5 cm, and as many pieces are there as at first.
- Shaken and turned hard, no piece gets through a wall, a post or a slab two cells thick.

## Not good yet
- The drawn surface lies up to half a cell too low, because the uppermost pieces pack closer. The skin has to add that.
- Walls thinner than two cells can leak.
- No air, no border to the sea, no way for pieces to be born or to leave.
