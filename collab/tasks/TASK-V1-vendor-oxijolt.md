# V1: Carry a patched `oxijolt`

- **Status:** IN PROGRESS
- **Owner:** Physics lane, branch `m1/vendor-oxijolt`
- **Reviewer:** a different agent
- **Gate:** None. Gates 6 to 8 must stay as good as before
- **Crates touched:** `vendor/oxijolt`, `eng-physics`, `xtask`
- **Depends on:** [ADR-012](../../docs/decisions/ADR-012-carry-a-patched-oxijolt.md)

## Where it stands
The copy, the check, the switch and the docs are done. Next: the numbers before and after, then the PR. It must not merge before `@saaf1` has heard that it costs more time than they were told.

After it: G3 on `m3/g3-save-physics` uses `export_state` and `import_state`. The version of `exact.rs` for that is in `docs/decisions/adr-012/exact.rs.txt` on that branch.
