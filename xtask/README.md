# xtask
`cargo xtask <command>`, the same locally and in CI.

| Command | Does |
|---|---|
| `check` | Format, dependency rules, lint and tests for everything without Bevy. `--all` adds Bevy |
| `shot <scenario> [--fake] [--large]` | Pictures in `out/shot` |
| `shaders` | Compiles our shaders with `xcrun metal` or `dxc`. On Linux it only translates them |
| `sim`, `compare` | Stubs, tasks S1 and R2 |

xtask never depends on Bevy. Commands that draw start a program from `eng-bevy`.
