# Code of others that we carry

`oxijolt` 2.0.1 with [our patch](./oxijolt.patch), as decided in [ADR-012](../docs/decisions/ADR-012-carry-a-patched-oxijolt.md). MIT or Apache-2.0, see the two licence files here. The published crate leaves them out, so they come from [its repository](https://github.com/pockerhead/oxijolt) at `v2.0.1`.

| File | What |
|---|---|
| `oxijolt/` | The published crate, patch applied |
| `oxijolt.patch` | All we changed |
| `oxijolt.published` | Git's hash of every published file. `cargo xtask check` takes the patch off again and compares |

The patch does three things:
- `PhysicsWorld::export_state` and `import_state`, and `CharacterState::from_bytes`: Jolt's state as bytes, for exact saves.
- `BodySettings::manifold_reduction`: a switch for Jolt's merging of contacts, on as published. `eng-physics` turns it off for bodies made of parts, so crates no longer rock for ever where parts of a deck meet at an angle.
- For [joints](../docs/specs/JOINTS.md):
  - `PhysicsWorld::constraint_ids_in_jolt_order`: Jolt's own list of joints, in which exact saves write them.
  - `BodyMut::set_collision_group_quietly`: says who passes through whom without waking everybody near.
  - `BodyMut::check_shape_without_constraints`: whether a body could take a new shape once its joints are off, asked before they are.
  - `PhysicsWorld::step_adding_up`: a step that also says how hard joints held in all its rounds, and in which all that they hold together wakes together. Meanwhile no world can be made or dropped, see its comment.

`eng-physics` uses it by path, so games that take the engine through git get the patched one as well. `oxijolt-sys`, which holds Jolt itself, comes from crates.io as always.

**Never edit `oxijolt/` alone.** Change it, write the patch again as below, and say why in the ADR.

## Windows needs two settings
`oxijolt-sys` downloads a ready-made Jolt. The one for Windows was built without its speed flags: even adding two vectors is a function call, and a crowd that looked around took 3 ms a step instead of 0.4. A build from source has the same fault, because the `cmake` crate [drops the flags](https://github.com/rust-lang/cmake-rs/issues/240) unless it is told which build program to use. So whoever builds this engine on Windows, or a game that uses it, installs CMake and sets, for good and not only for one command:

```sh
JOLTC_PREBUILT=off
CMAKE_GENERATOR=Visual Studio 18 2026
```

The second is the name with the star in `cmake --help`. Not Ninja: Jolt then leaves out the faster processor instructions. After changing it, run `cargo clean -p oxijolt-sys`. CI sets both for its Windows checks. Linux and the Mac get a fast one. Look again with each new version.

## A new version
With the new crate unpacked in `/tmp/new` (outside any git repository) and still unpatched:

```sh
rm -r vendor/oxijolt && cp -r /tmp/new vendor/oxijolt
vendor=$PWD/vendor
(cd /tmp/new && find . -type f | sed 's#^\./##' | LC_ALL=C sort | while read -r file; do
  echo "$(git hash-object --no-filters "$file") $file"; done) > vendor/oxijolt.published
(cd /tmp && cp -r new patched && cd patched && git apply "$vendor/oxijolt.patch" && cp -r . "$vendor/oxijolt/")
git diff --no-index /tmp/new /tmp/patched   # becomes vendor/oxijolt.patch, with a/ and b/ instead of the two folders
```

Check the crate you unpacked against its checksum on crates.io. Then raise the version in the root `Cargo.toml`, compare Jolt's `SaveState` functions with what `eng-physics` expects of them, and run `cargo xtask check --all` and the slow physics tests.

We haven't offered the patch to `oxijolt`. That would be a public post in `@saaf1`'s name, so it needs its own yes.
