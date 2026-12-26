# `speed-report`

Standalone CLI and library for parsing, diagnosing, summarizing, and diffing `eng-view --benchmark` text reports (Milestone 2 / L1 real numbers).

- **Standalone `[workspace]`** in `tools/speed-report/Cargo.toml` with its own `Cargo.lock`.
- **Dependencies:** `serde` and `serde_json` only (zero Bevy, zero `unsafe`).
- **Formats supported:** `Benchmark` (v1), `Benchmark 2`, `Benchmark 3` (including multi-scene combined runs, `bench/extra.rs` Medium one-change-at-a-time ablations, and `bench_physics.rs` processor physics sections), plus concatenated multi-resolution, repeated, and part-off ablation pastes.

## Usage

```sh
# Compact one-page report (primary scene/size; starts with Top 3 most expensive parts)
cargo run --manifest-path tools/speed-report/Cargo.toml -- tools/speed-report/fixtures/macos_ci_multi_scene_physics.txt

# Show every scene, size, and quality level present in a multi-scene / multi-size report
cargo run --manifest-path tools/speed-report/Cargo.toml -- --all tools/speed-report/fixtures/macos_ci_multi_scene_physics.txt

# Read pasted text from stdin
pbpaste | cargo run --manifest-path tools/speed-report/Cargo.toml -- -

# Noise-gated diff (deltas within repeat spread are reported as "no difference")
cargo run --manifest-path tools/speed-report/Cargo.toml -- old.txt new.txt

# Structured JSON output
cargo run --manifest-path tools/speed-report/Cargo.toml -- --json run.txt
```

## What It Checks

1. **Scene separation everywhere** — `ConfigKey` includes the `scene:` line so combined multi-scene reports (e.g. `benchmark.scenario.ron` + `benchmark-detailed.scenario.ron`) never merge in tables, Top 3, VSync/heat checks, or two-file diffs.
2. **GPU-first ranking** — whenever a line has a graphics card timer (`graphics card ...`), subsystem costs and Top 3 rank by card time rather than whole-frame wall time (so VSync-capped `16.7 ms (+0.0)` frames do not hide a `4.00 ms` GPU savings). Falls back to whole-frame time only when the card has no timer.
3. **Consistent Top 3 most expensive parts** — chooses one consistent `(scene, size, quality)` configuration, names it in the heading, and ranks strictly within it (never mixing `2560x1600` with `1920x1080`). Falls back transparently to the 3 slowest cameras when neither GPU timers nor ablation runs exist.
4. **Repeat-drift uncertainty (`"like the first again"`)** — prints `"like the first again"` drift beside each ablation table and tags any part whose cost is `<= |drift|` as `"too close to tell"`.
5. **Processor physics section** — parses and displays `physics, on 1 of N processor cores...` rows (median, p95, worst, steps, `%Budget`, status) and diffs them across two files; explicitly names physics under `MISSING / INCOMPLETE` when absent.
6. **Whole-frame table & `NOT VALID` exclusion** — `p50` (median), `p99` (slowest 1%), share of `16.7 ms` (60 fps) and `33.3 ms` (30 fps), and peak-to-peak repeat spread. Cameras marked `NOT VALID` are excluded from medians and GPU pass averages and flagged explicitly.
7. **One-page default + `--all`** — default text output shows the primary `(scene, size, quality)` plus diagnostics, physics, and missing items so even multi-scene + GPU-timer reports fit cleanly on one page (`<= 45` lines); pass `--all` to print every scene and size.
8. **Diagnostics:**
   - **VSync / refresh-rate cap** — detects tight clustering at refresh intervals and/or ablation invariance per scene, reconciling `MAYBE HELD BACK` against actual spread.
   - **Thermal throttling / heat drift** — OLS linear slope + Pearson $r \ge 0.75$ + slowdown ($\ge 5\%$ and $\ge 0.5\text{ ms}$) across repeats of the same `(scene, size, quality, camera)`, plus `"like the first again"` drift (checking GPU time first when available).
   - **Validity caveats** — flags `NOT A SPEED MEASUREMENT`, `NOT FINISHED`, `BATTERY` / `LOW POWER MODE`, window/settle notes, stand-in models, and over-budget scenes.
9. **Resilient parsing & noise-gated diffing** — survives chat quotes, code fences, ANSI codes, CI timestamps, missing headers, and truncated lines; `speed-report old.txt new.txt` classifies `|delta| <= max(old_spread, new_spread)` as `"no difference"`.

## Fixtures & Real Speed Caveat

`fixtures/` contains genuine `eng-view --benchmark` text reports captured from CI and repo evidence plus two synthetic fixtures:

- `fixtures/macos_ci_multi_scene_physics.txt` — genuine multi-scene (`benchmark.scenario.ron` + `benchmark-detailed.scenario.ron`) + `physics` `Benchmark 3` report from GitHub Actions `macos-15` (run `51824589708`, `Apple Paravirtual device`).
- `fixtures/macos_ci_benchmark3.txt` — genuine `Benchmark 3` output from GitHub Actions `macos-15` (run `51798215813`, `Apple Paravirtual device`).
- `fixtures/windows_ci_benchmark2.txt` — genuine `Benchmark 2` output from GitHub Actions `windows-2025` (run `51754750661`, `Microsoft Basic Render Driver` with DX12 GPU pass timings).
- `fixtures/linux_cloud_benchmark1.txt` — genuine `Benchmark` (v1) output from Linux `llvmpipe` (`origin/m1/evidence:render/benchmark-cloud.txt`).
- `fixtures/benchmark3_extra_8cd302a.txt` — synthetic fixture matching exact `bench.rs` + `bench/extra.rs` output with GPU timers, `its parts`, `. Really 2560 x 1500, the window didn't fit`, all 5 ablations, and `like the first again`.
- `fixtures/synthetic_multi_ablation.txt` — synthetic multi-resolution (`1920x1080` + `2560x1600`), 3-repeat, multi-run part-off ablation fixture.

**Cloud/VM speeds mean nothing about a real Apple M1.** Every genuine CI fixture above was produced on software rendering or a virtualized GPU and is flagged `[!] NOT A SPEED MEASUREMENT` by `speed-report`.

## Verification

- **Tests:** 31 integration tests across `tests/review_regressions.rs` (7), `tests/parser_resilience.rs` (6), `tests/analysis_and_diagnostics.rs` (7), `tests/diff_and_cli.rs` (5), and `tests/extra_section.rs` (6). Every test verifies both the real result (passes) and a deliberately damaged/mutated result (fails).
- **Checks:** `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test`.

## Honest Limits

- Single-repeat files have no measured between-repeat spread on baseline cameras; `speed-report old.txt new.txt` warns `SINGLE REPEAT ONLY` and falls back to report precision (`0.05 ms` / `0.005 ms`) rather than inventing a synthetic noise floor (while `extra.rs` ablations use `"like the first again"` drift as their uncertainty floor).
- Thermal throttling requires chronological repeats of the same `(scene, config, camera)` or an `extra.rs` `"like the first again"` line; a single pass across four different cameras cannot prove thermal drift.
- Metal GPU timestamp breakdown on real Apple Silicon (`M1`) has not yet been captured in `fixtures/`; GPU-timer parsing and VSync-capped GPU-first ranking are verified against `crates/eng-bevy/src/bench.rs`, `bench/extra.rs`, `windows_ci_benchmark2.txt`, and targeted synthetic fixtures.
