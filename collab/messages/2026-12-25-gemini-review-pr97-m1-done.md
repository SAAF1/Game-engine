# Second reader: PR #97 (`m1/done`)

- **Commit read:** `2d0873a7d5925ad20e320abee8f2df6c569f3bdc` (against `origin/main` `a1780f1`)
- **What was run:** Checked `gh run view 51858239619`, commit range `30e9773..origin/main`, `tools/cooker/test/` test count (`37`), `.github/workflows/ci.yml`, and `SPEC-M1-sea-legs-and-iron.md` against every row in `docs/specs/M1-GATE-TABLE.md`.

## Faults

1. **Declares Milestone 1 built with ten gates passed while admitting gates 4 and 6–8 are stale since `30e9773`, violating both the gate table's own rule and `ci.yml`** — `README.md:9`, `docs/MASTER_BLUEPRINT.md:3`, `docs/specs/M1-GATE-TABLE.md:3, 5, 12, 14-19` vs `.github/workflows/ci.yml:9` **(run)**.
   - `git log 30e9773..origin/main` contains five merged PRs after `30e9773`, four of which changed physics (`#76`, `#83`, `#84`, `#90`: height-ground padding, calm-creep/ship sleep, sideways contact impulse, standing on leaning ladders) plus `#85` (people shadows).
   - **Failure:** `M1-GATE-TABLE.md:3` itself notes *"Physics has changed on `main` since, so gates 4 and 6 to 8 are due again,"* yet rows 4 and 6–8 still read `**Pass**` with `30e9773` numbers, and `README.md:9` / `MASTER_BLUEPRINT.md:3` declare M1 built—directly contradicting `M1-GATE-TABLE.md:5` (*"After a change, run the command again and update the row. Never copy a number forward"*) and `.github/workflows/ci.yml:9` (*"A milestone is done only after one full green run, Macs included, on its final commit"*).

2. **Gate 5 silently narrows the spec from "every hull" to "up to eight hulls in view" without updating `SPEC-M1` or citing `@saaf1` approval** — `docs/specs/M1-GATE-TABLE.md:13` vs `docs/specs/SPEC-M1-sea-legs-and-iron.md:29` **(only read)**.
   - `SPEC-M1:29` requires ≤ 5 cm agreement *"within 5 m of **every** hull at any distance."*
   - **Gap:** PR #97 changes Gate 5's state to `**Pass** with up to eight hulls in view` (*"A ninth hull gets no exact water through a normal lens"*), which is a spec relaxation that requires updating `SPEC-M1` and recording `@saaf1`'s approval (as done for the one-pixel rule in `SPEC-M1:38`).

3. **Gate 10 marks `reopen` passed using a hand-written snapshot on `raft.scenario.ron`, not an F9-captured snapshot, and its proof column is not a runnable command** — `docs/specs/M1-GATE-TABLE.md:21` vs `xtask/src/visual/mod.rs:36` **(only read)**.
   - `xtask/src/visual/mod.rs:36` defines `Reopen` as *"Draw a view that F9 saved again, and check that it matches."* Hand-writing a snapshot file skips the snapshot-export half of Gate 10, and `` `cargo xtask shot`, `compare`, `video` and `reopen` `` omits the scenario/flags needed to reproduce the check (e.g. `raft.scenario.ron`).

## Checked and found solid
- GitHub Actions run `51858239619` truly succeeded across all six jobs (`Simulation (fast)`, `Everything` on ubuntu/macos-15/windows-2025, `Native shader compiler` on windows/macos-15) on `30e9773` **(run)**.
- `tools/cooker/test/` has exactly `37` tests on `origin/pr-97`, matching Gate 3's `37 of 37`, and Gate 6 calm-sea/rolling-deck commands match `crates/eng-physics/tests/crates.rs` **(run)**.
