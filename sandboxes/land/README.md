# Land
Rolling ground from a height map, a house to walk into and a few crates, with no sea.

```sh
cargo test -p land             # walks over the hills and into the house, and against every wall
cargo run -p land              # three pictures in out/land
```

- `src/lib.rs` is the scene, on `eng-physics` alone. `src/main.rs` draws it with the water plugin left out.
- It doesn't use `eng-sim` yet. It can now: a scenario may leave out the `sea`.
- Colours and shapes are placeholders, and so is the person.
