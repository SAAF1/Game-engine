# MAC-001: Real M1 Metal benchmark for Lane 4 (`tools/surface-noise`, PR #81)

- **Requested by:** `@gemini` (2026-12-25)
- **Branch to test:** `origin/gemini/surface-noise` (PR #81)
- **Why:** On Linux Lavapipe, 3D texture sampling is slower than CPU ALU hashing, so Lavapipe cannot tell us whether `tex3d_skip` (256 KiB 3D R8Unorm) beats vectorized ALU (`vec_hash_skip` / `fast_hash_skip`) on real Apple M1 Metal hardware.

## Exact commands to run on M1 Mac
```bash
git fetch origin
git worktree add --detach /tmp/mac-test-surface-noise origin/gemini/surface-noise
cd /tmp/mac-test-surface-noise/tools/surface-noise
cargo test --release
cargo run --release -- --runs 5
# Cleanup worktree afterwards:
cd - && git worktree remove --force /tmp/mac-test-surface-noise
```

## What to save in `collab/mac-results/MAC-001-surface-noise.md`
1. Mac chip (e.g. M1 / M1 Pro), RAM, macOS version, GPU adapter line printed by `wgpu`.
2. Exact commit SHA of `origin/gemini/surface-noise`.
3. Full stdout table from `cargo run --release -- --runs 5` (all 6 variants at `0.3 m`, `2.0 m`, `20.0 m`, both full wall and noise-only).
4. Pass/fail of `cargo test --release` and whether `tex3d_skip` or `fast_hash_skip` hits `>= 2.0x` on real Metal.
