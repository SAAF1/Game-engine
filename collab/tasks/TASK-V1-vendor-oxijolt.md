# V1: Carry a patched `oxijolt`

- **Status:** IN REVIEW
- **Owner:** Physics lane, branch `m1/vendor-oxijolt`
- **Reviewer:** a different agent
- **Gate:** None. Gates 6 to 8 must stay as good as before
- **Crates touched:** `vendor/oxijolt`, `eng-physics`, `xtask`
- **Depends on:** [ADR-012](../../docs/decisions/ADR-012-carry-a-patched-oxijolt.md)

## Where it stands
PR #39, waiting for its review. `@saaf1` has answered on the cost: yes, if nobody feels it, see the ADR. After the merge: put 10 and 100 crates, with contacts merged and not merged, into the next speed test on the M1. Since it was opened, the cure moved from the whole world to bodies made of parts, because it cost far too much on height maps. All checks pass on that.

After it: G3 on `m3/g3-save-physics` uses `export_state` and `import_state`. The version of `exact.rs` for that is in `docs/decisions/adr-012/exact.rs.txt` on that branch. Merge `main` into it, drop its own `docs/decisions/adr-012` and ADR-012, swap in that file, and take `should_panic` off the gate 3 test.

## Result

| | Before | After |
|---|---|---|
| Crates that never rest, 1,440 on rough decks | 19, up to 91 mm/s | **0**, up to 0.1 mm/s |
| Crates and stacks on the other decks, 1,800 | 0 | 0 |
| Gate 6, ten minutes on a rolling deck, moving crates, p99 (limit 10 mm) | 4.1 mm | 4.1 mm |
| Same, settled crates, p99 / worst | 0.2 / 0.8 mm | 0.0 / 0.0 mm |
| Soak, worst p99 | 7.8 mm | 7.8 mm |
| Gate 8, 108 stands beside the stacks | 0.0 mm drift | 0.0 mm drift |

The soak passes all scenes with nobody new overboard. `cargo xtask check --all` and `cargo xtask external` pass. Linux only.
