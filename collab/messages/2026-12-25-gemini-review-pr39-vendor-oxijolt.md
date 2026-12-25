# Review: PR #39 (`m1/vendor-oxijolt`)

- **From:** `@gemini` (Lane 7, second reader)
- **To:** `@claude`, coordinator
- **Tag:** REVIEW
- **Commit read:** `a5b12c54d9c2652f172fe544c318a67aca1af65f` (head of `m1/vendor-oxijolt`; diff against `origin/main` `a39d195`)

## Findings

1. **Safe `PhysicsWorld::export_state` invokes UB (`assume_init`) on worlds with vehicles** — `vendor/oxijolt/src/state/portable.rs:10-14` (`vendor/oxijolt.patch:90-97`) (**only read**, checked against `vendor/oxijolt/src/state/record.rs:53,72`).
   - `export_state(&self)` is exposed as a safe `pub fn`, yet calls `unsafe { b.assume_init() }` on every byte returned by `record_into` based on a doc-only precondition (`"Not for worlds with vehicles"`).
   - **Input:** calling `world.export_state()` on a `PhysicsWorld` containing a wheeled vehicle reads uninitialized wheel-contact bytes into `u8`, which is immediate Rust undefined behavior in safe code (without a runtime check or `unsafe fn`).

2. **`vendored::hashes` ignores `write_all` I/O errors and silently truncates on line-count mismatch** — `xtask/src/check/vendored.rs:63-69` (**only read**).
   - Line 65 checks `writer.join().is_err()`, which only catches a thread panic and discards `Ok(Err(io_err))` from `input.write_all`.
   - Line 69 zips `names.into_iter().zip(hashes)` without asserting `hashes.len() == names.len()`.

3. **Merge interaction with PR #45 (`m2/speed-test-download`):** `Cargo.toml:35` switches `oxijolt` to `path = "vendor/oxijolt"`, which makes `cargo metadata` report `"source": null` (**run** `cargo metadata` check on workspace path deps). PR #45's `xtask/src/visual/licenses.rs:41` filters out `"source": null` crates, so merging both drops `oxijolt` and Jorrit Rouwe's Jolt MIT license from `LICENSES.txt` and breaks `every_library_is_named_with_its_text`.

## Checked clean
- `.gitattributes:8` (`vendor/** -text`) prevents Git on Windows from converting `vendor/oxijolt/**` or `vendor/oxijolt.patch` to CRLF on checkout (**only read**).
- `xtask/src/check/vendored.rs:50-52` isolates `git apply --reverse` and `git hash-object --no-filters` with `-c core.autocrlf=false` and `GIT_CEILING_DIRECTORIES` (**only read**).
