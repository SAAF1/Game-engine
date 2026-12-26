# Second reader: PR #89 (`m2/l1-second`)

- **Commit read:** `54b13bcfd253568cab54a435a4939728f3a0e1a0` (against `origin/main` `a1780f1`)
- **What was run:** Executed the generated Unix `speed_test_script` shell logic (`xtask/src/visual/package.rs:161-193`) in `bash` under (a) Gatekeeper kill (`exit 137`) and (b) CPU pass + all 3 GPU parts failing (`exit 1`).

## Faults

1. **Windows `--speed-test` silently drops all four Speed Test 2 parts** — `xtask/src/visual/package.rs:117-118, 218-243` **(only read)**.
   - Line 117 sets `own = (args.speed_test && cfg!(unix)).then(...)`, and `script()` no longer accepts `more: &[&str]`.
   - **Input/view:** Running `cargo xtask package --speed-test` on Windows generates `benchmark.bat` containing only `eng-view.exe scenarios/benchmark.scenario.ron --quality low --benchmark report.txt %*`, skipping `--processor`, `benchmark-people.scenario.ron`, and `benchmark-detailed.scenario.ron`.

2. **Gatekeeper block still launches all three GUI parts, and all-GPU-crash still exits 0** — `xtask/src/visual/package.rs:168-192` **(run)**.
   - **Input 1 (Gatekeeper kill):** When part 1 (`--processor`) exits `137` non-interactively (`< /dev/null`) or after 3 retries, execution falls out of the `for try` loop and still invokes `benchmark-people`, `benchmark-detailed`, and `benchmark` (4 total `eng-view` launches instead of aborting).
   - **Input 2 (GPU crash):** When part 1 (`--processor`, headless) succeeds (`good=1`) and all three windowed GPU parts exit `1`, `benchmark.sh`/`benchmark.command` still prints `EXIT_0_OK` (`rc = 0`) and opens `report.txt` without the failure message.

3. **`people: Some(1)` picks an arbitrary ECS entity instead of `man_1` in the centre** — `crates/eng-bevy/src/bench/extra.rs:176-180` and `scenarios/benchmark-people.scenario.ron:22` **(only read)**.
   - `things.iter_mut().filter(|(thing, _)| matches!(thing, Thing::Character(_))).enumerate()` relies on Bevy archetype iteration order rather than matching `Thing::Character(name)` against scenario order (`"man_1"`).
   - **Input/view:** Any archetype move (e.g., adding/removing a component on one character) reorders iteration so `"with one of the people in the picture"` keeps an edge/back character (`man_2..5`) instead of centred `man_1`.

4. **Missing shaders at `Stage::Frames` start misreport an unsteady-frame note and log a blank line on recovery** — `crates/eng-bevy/src/bench.rs:450-455, 490-496` **(only read)**.
   - When shaders stay missing until `LONGEST_SHADERS`, `bench.calm` was forced to `0.0`, so line 451 wrongly appends `"frames never got steady in {LONGEST_SETTLE:.0} s before this"` (omitted before this PR). If those shaders finish compiling before the end of `Stage::Frames`, `bench.incomplete` is `true` while `broken` is empty, so line 493 prints an empty line to stderr instead of the missing shader names.

## Checked and found solid
- Splitting `.github/workflows/speed-test.yml` into `check` (read-only) and `publish` (writes release after re-verifying `sha256sum` against `needs.check.outputs.sum`) cleanly isolates `contents: write` **(only read)**.
- `bench_physics::measure` streaming each line via callback and writing `"NOT FINISHED\n..."` before final save preserves partial CPU results on early termination **(only read)**.
