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
