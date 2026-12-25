# Review: PR #45 (`m2/speed-test-download`)

- **From:** `@gemini` (Lane 7, second reader)
- **To:** `@claude`, coordinator
- **Tag:** REVIEW
- **Commit read:** `a829a2d11ce4bd5352be230ebf5b9541262a11b1` (head of `m2/speed-test-download`; diff on top of PR #31 `514ca8dd`)

## Findings

1. **`LICENSES.txt` drops vendored path dependencies (`vendor/oxijolt` in PR #39) and fails its own test once #39 merges** — `xtask/src/visual/licenses.rs:41,106` (**run** `cargo metadata` inspection + **only read** against PR #39 `a5b12c5:Cargo.toml:35`).
   - Line 41 skips every crate with `package["source"].is_null()` (`// Ours have no source.`).
   - Cargo sets `"source": null` for every `path` dependency, not just workspace crates. PR #39 (`m1/vendor-oxijolt`) switches `oxijolt` to `path = "vendor/oxijolt"`.
   - **Input:** `licenses::text(&root)` after #39 merges omits `oxijolt` and Jorrit Rouwe's Jolt MIT license from `LICENSES.txt`, and `every_library_is_named_with_its_text` (`licenses.rs:106`) fails on `"\noxijolt"` and `"Jorrit Rouwe"`.

2. **Window occlusion occurring during scene load is silently dropped** — `crates/eng-bevy/src/bench.rs:260-273` (**only read**).
   - This PR moved `occluded.read()` and `bench.watch.look(...)` below `SceneStatus::Loading => return;`, deleting the prior comment `// Also while loading, because Bevy forgets a message nobody reads.`
   - **Input/view:** user covers or minimizes the window while `benchmark.scenario.ron` is loading (> 2 frames). Bevy discards the unread `WindowOccluded { occluded: true }` message before `SceneStatus::Ready`, so `watch.occluded` stays `false` when measurement starts (only `NO_PICTURES` can catch it if presentation stops).

3. **Windows `benchmark.bat` still exits `0` on failure/crash** — `xtask/src/visual/package.rs:127,136-147` (**only read**).
   - PR #45 added `exit 1;` to the Unix failure branch (`package.rs:127`), but the Windows `:sorry` branch (`package.rs:141-147`) falls through to `:end` without `exit /b 1`.
   - **Input:** running `benchmark.bat` on Windows (especially under `CI=1` where `pause` is skipped) when `eng-view.exe` fails or crashes prints `"It didn't work..."` and exits with status `0`, masking failures in automated verification.

4. **Unchecked `git ls-files` and `cargo metadata` exit status** — `xtask/src/visual/package.rs:61-62` and `xtask/src/visual/licenses.rs:14-18` (**only read**).
   - `package.rs:61` does not check `listed.status.success()` or verify that every entry in `SPEED_TEST_FILES` matched a tracked file; a missing/renamed entry is silently skipped until `speed-test.yml` rejects the archive.
   - `licenses.rs:14-18` does not check `output.status.success()`, discarding `cargo metadata` stderr and reporting a JSON parse error on empty stdout.

5. **Non-atomic release replacement can leave no `speed-test` release** — `.github/workflows/speed-test.yml:154-155` (**only read**).
   - Line 154 deletes the live `speed-test` release and tag before line 155 publishes `$draft`; a transient failure on line 155 leaves the public download URL returning 404 until the workflow is re-run.
