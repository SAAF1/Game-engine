# Land
Rolling ground from a height map, a house to walk into and a few crates, with no sea.

```sh
cargo test -p land             # walks over the hills and into the house, and against every wall
cargo run -p land              # three pictures in out/land
```

- `src/lib.rs` is the scene, on `eng-physics` alone. `src/main.rs` draws it with the water plugin left out.
- It doesn't use `eng-sim` yet, because a scenario must name a sea. Making the sea optional is job G1.
- Colours and shapes are placeholders, and so is the person.
