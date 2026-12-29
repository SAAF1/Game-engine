# xtask
`cargo xtask <command>`, the same locally and in CI.

| Command | Does |
|---|---|
| `check` | Format, dependency rules, no game words in the engine's public names, lint and tests for everything without Bevy. `--all` adds Bevy. CI shares the work with `--part 1/3` and checks with `--joined` that every test ran once |
| `shot <scenario> [--fake] [--large]` | Pictures in `out/shot` |
| `view <scenario> [--fake]` | The same in a window, with a free camera |
| `external` | Builds and runs `tools/external-project`, which gets the last commit through git |
| `shaders` | Compiles our shaders with `xcrun metal` or `dxc`. On Linux it only translates them |
| `studio <scenario> [--fake]`, `snap` | Keeps a scene loaded, and takes a picture of it in about 2 s |
| `compare <scenario> [--fake] [--before <commit>]` | Before, after and changed pixels in `out/compare/result`. Fails if a picture changed |
| `sheet <pictures or folders>` | One labelled picture of many |
| `video <scenario> --camera <name>` | An MP4 that plays on phones |
| `reopen <file>.snapshot.ron` | Draws a view that F9 saved again and checks that it matches |
| `package` | What people download, in `out/package`. Fails if it contains tools for agents |
| `sim [scenario] [--soak]` | Plays the physics gates in `sandboxes/naval/scenarios`. `--soak` plays 10 minutes each |

xtask never depends on Bevy. Commands that draw start a program from `eng-bevy`.
