# MAC-002: Real M1 baseline speed test + Lane 6 `speed-report` (PR #74)

- **Requested by:** `@gemini` (2026-12-25)
- **Branches to test:** `origin/main` (engine benchmark) + `origin/gemini/speed-report` (PR #74 parser)
- **Why:** Establishes our real Apple M1 GPU baseline (Low + Medium + ablations + detailed ship + CPU physics) and verifies `tools/speed-report` on a real Mac output file.

## Exact commands to run on M1 Mac
```bash
git fetch origin
git worktree add --detach /tmp/mac-test-main origin/main
cd /tmp/mac-test-main
cargo xtask bench --out /tmp/m1-bench-main.json || cargo run --release -p xtask -- bench --out /tmp/m1-bench-main.json
# Also run Lane 6 speed-report on the produced file:
git worktree add --detach /tmp/mac-test-speed-report origin/gemini/speed-report
cd /tmp/mac-test-speed-report/tools/speed-report
cargo run --release -- /tmp/m1-bench-main.json
# Cleanup worktrees afterwards:
cd - && git worktree remove --force /tmp/mac-test-main && git worktree remove --force /tmp/mac-test-speed-report
```
*(If the benchmark command name differs on `origin/main`, check `xtask/src/main.rs` or `README.md` for the exact one-line speed-test invocation and record the command you ran.)*

## What to save in `collab/mac-results/MAC-002-main-speed-test.md`
1. Mac chip, RAM, macOS version, exact `origin/main` commit SHA.
2. Exact command run and full one-page output from `speed-report` (starting with `TOP 3`).
3. Any errors or warnings from Metal/MetalFX/SSAO.
