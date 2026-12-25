# S1: Scenario runner

- **Status:** IN REVIEW
- **Owner:** Sim lane
- **Gates:** 4 (with fakes)
- **Owns:** `crates/eng-sim/`, `scenarios/`, `xtask/src/sim/`
- **Depends on:** Foundation

## Goal
`Sim`, implementing `SimApi` from the [interfaces](../../docs/specs/M1-INTERFACES.md): loads a text scenario and runs ocean and physics together.

## Build
- Loading with clear errors: file, line, and what was expected.
- The step order: sample the ocean, apply buoyancy, step physics, build the `Frame`.
- Scenario events: walking and firing.
- `cargo xtask sim <scenario>`: JSON metrics for every number the gates need. `--soak` for long runs.
- Fakes until P1 and O1 merge, then the real ones.

## Done when
- [x] A broken scenario gives an error an agent can act on
- [x] Same seed, same result, twice
- [x] The [example scenario](../../docs/specs/M1-INTERFACES.md#example-files) runs
- [x] Metrics cover gates 4, 6, 7 and 8

## Progress and result
Done on fakes. `World`, `GerstnerOcean` and `buoyancy` are wired in, so `cargo xtask sim <scenario>` starts working without changes here once P1 and O1 merge. Until then it needs `--fake`.

- **Errors:** every problem in a file is listed with its line. Misspelt fields are errors, because serde would otherwise skip them silently.
- **Metrics:** [`metrics.rs`](../../crates/eng-sim/src/metrics.rs) explains each number. Gate 6's "moving" follows the [fixed definitions](../../docs/specs/M1-INTERFACES.md#fixed-definitions), and a crate that lands counts as moving in the step it hits. A shot is on target within 10 cm of the expected point; telling the plank from the hull beside it is up to the gate, because contacts don't say which part they hit. Standing drift starts half a second after a walk ends.
- **Tested with fakes only:** contacts, impacts and expected hits use a scripted wall. Nothing has collided for real yet.
- **For S2:** check that Jolt reports a swept hit's point against the target as it stands after the step, which the hit error assumes. A wrong guess costs up to one step of the target's movement. Then add `scenarios/gates/`, which `cargo xtask sim` without a scenario plays.
