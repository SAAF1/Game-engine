# REQ: Doors and lifts that the game moves go through people

- **Status:** DONE, `m3/doors-push`
- **From:** the review of [#118](https://github.com/SAAF1/Game-engine/pull/118)
- **Crate:** `eng-physics`, `Character::limit_shove` in `src/character.rs`

## Problem
A kinematic body in `Layer::Prop` pushes people at most 2 cm per step while they stand. A faster one passes through them.

| A door 10 cm thick against someone who stands | After #118 | Before |
|---|---|---|
| 1.0 m/s | Holds | Through |
| 1.3 m/s | 13 cm in | Through |
| 1.5 m/s and more | Through | Through |

Lifts at 2 m/s and carts at 3 m/s carry their riders fine. Bystanders in their way weren't measured.

Also: a boom that turns at 180 degrees/s gets 0.28 m into someone. At 20 and 60 degrees/s it doesn't.

## Direction
Walls and ships already win over the limit. Let everything that isn't `Dynamic` win too, whatever its layer: loose crates are what the limit is for.

## Done when
- [x] A door at 1 to 5 m/s, and a cart and a lift that hit a bystander, push them and don't get in more than 2 cm.
- [x] The tests in `jostling.rs`, `character.rs` and `walls.rs` pass unchanged.

## Result
Everything that isn't loose wins over the limit now. A door and two carts push people at 0.5 to 8 m/s and get in less than 2 cm: `doors_and_carts_push_people` in `tests/walls.rs`. Lifts that come up or down beside or onto someone do the same as a ship's deck would: nobody is thrown, and someone right under one is moved out from under it.

Left as it is: the boom that turns at 180 degrees/s.
