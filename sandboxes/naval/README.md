# Naval
Milestone 1's physics gates: two test hulls, crates, people and a volley at sea.

```sh
cargo xtask sim --soak                       # every gate, 10 simulated minutes each
cargo test -p naval                          # most of them, for half a minute to two
cargo test -p naval --test scenes -- --ignored   # write the scene files again
```

- [`src/lib.rs`](./src/lib.rs) holds the limits. Loosening one is its own pull request, approved by `@saaf1`. A gate marked `known_failure` is played and printed, but doesn't make the command fail.
- [`scenarios/`](./scenarios) holds a scene per gate and the two hulls. They are written by [`tests/scenes.rs`](./tests/scenes.rs), like the `m1` scenes in [`scenarios/`](../../scenarios/README.md). Change them there.
- `lifted_*` scenes keep the forces from before waves pushed ships ([`src/lifted.rs`](./src/lifted.rs)). Only `cargo xtask sim` and the tests play them that way; `shot`, `view` and the rest use the new forces and say so.

## What she sounds like
`cargo run -p naval --bin sound -- out/sail.wav` writes what someone on deck hears in [`sound/sail.scenario.ron`](./sound/sail.scenario.ron). `cargo test -p naval --test sound` measures it.

| File in [`sound/`](./sound) | Holds |
|---|---|
| `sail.scenario.ron` | A brig that starts at 7 m/s and slows down, because nothing drives her yet |
| `ship.around.ron` | Where she meets water and wind, where waves slap her, and what creaks and flaps |
| `sail.sounds.ron` | How that sounds. Everything is made from numbers, so there are no recordings and no rights to clear |

- The bow and her sides follow the speed of the water past them, waves included. The rigging follows the wind up there, less her own speed.
- The wind is the one that would raise the scene's waves, reckoned as in the pictures. Once a sea file names its wind, use that.
- Her joints creak after every few degrees that she leans over, so she is silent in a calm and complains in a rough sea. Loose canvas swings as the wind passes it, faster and harder in a stronger wind. Neither ropes nor canvas are in her model yet.
- Missing: squeaking blocks, straining ropes, echo below deck. Nobody has judged it by ear yet.
