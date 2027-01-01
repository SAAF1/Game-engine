# xtask
`cargo xtask <command>`, the same locally and in CI.

| Command | Does |
|---|---|
| `check` | Format, dependency rules, no game words in the engine's public names, lint and tests for everything without Bevy. `--all` adds Bevy. CI shares the work with parts such as `--part 1/5` and checks with `--joined` that every test ran once. `--tests-of`, `--few-water` and `--only` do less, for changes that [can't affect the rest](../tools/checks/README.md) |
| `shot <scenario> [--fake] [--large]` | Pictures in `out/shot` |
| `view <scenario> [--fake]` | The same in a window, with a free camera |
| `external` | Builds and runs `tools/external-project`, which gets the last commit through git |
| `shaders` | Compiles our shaders with `xcrun metal` or `dxc`. On Linux it only translates them |
| `studio <scenario> [--fake]`, `snap` | Keeps a scene loaded, and takes a picture of it in about 2 s |
| `compare <scenario> [--fake] [--before <commit>]` | Before, after and changed pixels in `out/compare/result`. Fails if a picture changed |
| `sheet <pictures or folders>` | One labelled picture of many |
| `video <scenario> --camera <name> [--sounds <folder>] [--ears <person>]` | An MP4 that plays on phones, with sound if a folder says [what things sound like](../crates/eng-bevy/README.md#sound-in-videos) |
| `reopen <file>.snapshot.ron` | Draws a view that F9 saved again and checks that it matches |
| `package` | What people download, in `out/package`. Fails if it contains tools for agents |
| `sim [scenario] [--soak]` | Plays the physics gates in `sandboxes/naval/scenarios`. `--soak` plays 10 minutes each |
| `same [scenarios] [--before <commit>]` | Plays every scenario with this version and with `main`, on this computer, and fails if one ends differently. The new version also has to play the old one's recordings and go on from its physics saves. Needs the models in `out/` ([how to make them](../tools/cooker/README.md)). A change on purpose gets a line in [`changed.txt`](./src/sim/changed.txt) |

xtask never depends on Bevy. Commands that draw start a program from `eng-bevy`.
