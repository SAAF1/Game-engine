# Foundation

- **Status:** DONE
- **Owner:** Coordinator, alone
- **Gates:** 1, 2
- **Owns:** Everything, until it merges
- **Depends on:** Plan approval

## Goal
A skeleton that builds, so every lane can start at once without waiting for each other.

## Build
- Cargo workspace, Rust 1.97.1 and Bevy `=0.20.1` pins, build settings from the [build plan](../../docs/specs/M1-BUILD-PLAN.md#measured-on-a-cloud-machine-2026-12-24).
- Shared dependencies in the root `[workspace.dependencies]`, so every lane writes `workspace = true` and gets the same version: `glam` 0.33 (`f64`, `serde`), `serde`, `ron`, `thiserror`, `clap`, `image`, `bevy` `=0.20.1`, and `oxijolt` `=2.0.1` (`double-precision`, `glam033`).
- Crates from the [interfaces](../../docs/specs/M1-INTERFACES.md): `eng-core` complete; `eng-ocean`, `eng-physics`, `eng-assets` and `eng-sim` with the agreed types and empty implementations.
- Empty but building `eng-bevy` and `tools/cooker`, and the module files each lane owns, so nobody has to edit shared files.
- For the Characters lane: an empty `character` module in `eng-bevy`, plus `tools/characters/` and a stub `sandboxes/portrait/`.
- Fakes: flat water, and a source of moving `Frame`s with a hull, crates, a character and a projectile, and a small hand-written model manifest with an interior mask.
- A minimal headless Bevy render of a fake `Frame` to PNG.
- `cargo xtask check`, with subcommand files for `sim`, `shot` and `compare` already wired to stubs.
- A check that fails if a simulation crate depends on Bevy.
- GitHub Actions: Linux full check; Windows and macOS build, tests and native shader compilers; macOS prints its GPU adapter and tries one render. Cache builds.

## Done when
- [x] `cargo xtask check` passes on all three systems
- [x] A PNG of the fake frame is attached to the PR
- [x] The macOS GPU result is recorded in ADR-004
- [x] A deliberate Bevy dependency in `eng-core` makes the check fail

## Progress and result
[PR #3](https://github.com/SAAF1/Game-engine/pull/3). A fresh reviewer read it; all nine findings were fixed.

- `check` takes 1.4 s warm and never builds Bevy. `check --all` takes about 20 s warm. First Bevy build here: 13 min 47 s.
- Bevy inside `eng-core` fails the check, with the path to it. So does a Bevy crate in `default-members`.
- A shader that doesn't compile makes `shot` and `shaders` fail. So does one the scene never uses.
- Bevy 0.20.1 shaders are **WESL** files. Older WGSL import examples don't apply.
- Merged together with S1, whose CI run was green on Linux, macOS and Windows, with `xcrun metal` and `dxc`.
