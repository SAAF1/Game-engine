# S1: Scenario runner

- **Status:** OPEN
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
- [ ] A broken scenario gives an error an agent can act on
- [ ] Same seed, same result, twice
- [ ] The [example scenario](../../docs/specs/M1-INTERFACES.md#example-files) runs
- [ ] Metrics cover gates 4, 6, 7 and 8

## Progress and result
*(keep this current: what is done, what is next, PR link, evidence)*
