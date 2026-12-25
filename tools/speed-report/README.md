# `speed-report`

Standalone CLI and library for parsing, diagnosing, summarizing, and diffing `eng-view --benchmark` text reports (Milestone 2 / L1 real numbers).

- **Standalone `[workspace]`** in `tools/speed-report/Cargo.toml` with its own `Cargo.lock`.
- **Dependencies:** `serde` and `serde_json` only (zero Bevy, zero `unsafe`).
- **Formats supported:** `Benchmark` (v1), `Benchmark 2`, `Benchmark 3` (`origin/m2/l1-benchmark` through `8cd302a`, including `bench/extra.rs` Medium one-change-at-a-time ablations and graceful coexistence with `bench_physics.rs`), plus concatenated multi-resolution, repeated, and part-off ablation pastes.

## Usage

```sh
# One-page report (starts with the 3 most expensive parts)
cargo run --manifest-path tools/speed-report/Cargo.toml -- fixtures/macos_ci_benchmark3.txt

# Read pasted text from stdin
pbpaste | cargo run --manifest-path tools/speed-report/Cargo.toml -- -

# Noise-gated diff (deltas within repeat spread are reported as "no difference")
cargo run --manifest-path tools/speed-report/Cargo.toml -- old.txt new.txt

# Structured JSON output
cargo run --manifest-path tools/speed-report/Cargo.toml -- --json run.txt
```

## What It Checks

1. **Top 3 most expensive parts** — ranked at the top of the page from part-off ablation runs and/or `gputime.rs` GPU passes (with `ships, things, sea and sky` annotated with isolated sea cost when measured). Falls back transparently to the 3 slowest cameras when neither GPU timers nor ablation runs are present.
2. **Whole-frame table by size** — `p50` (median), `p99` (slowest 1%), share of a `16.7 ms` (60 fps) and `33.3 ms` (30 fps) frame, and peak-to-peak repeat spread.
3. **Isolated subsystem costs** — computed from `bench/extra.rs` Medium one-change-at-a-time lines (`without corner shading (SSAO)` / `without corner shading (SSAO) and without the depth pass it needs` -> reported as `corner shading (SSAO) + depth pass`, `without smooth edges (SMAA)`, `without sky light`, `without shadows`, `sea without discard`, `surfaces without their noise`), multi-run part-off pastes (`--- without <part> ---`, `off: <part>`, `flags: --off <part>`), and `bench.rs`'s built-in sea-off GPU pass (`<ms> of all that is the sea`).
4. **Diagnostics:**
   - **VSync / refresh-rate cap** — detects tight clustering at screen refresh intervals (`16.67 ms`, `8.33 ms`, `33.33 ms`, etc.) with tiny spread and/or ablation invariance (toggling effects off fails to lower whole-frame time, including inside `bench/extra.rs`). Reconciles `bench.rs`'s `MAYBE HELD BACK` and `extra.rs`'s `. Maybe held back by the screen's N Hz` against actual spread.
   - **Thermal throttling / heat drift** — OLS linear slope + Pearson $r \ge 0.75$ + early-to-late slowdown ($\ge 5\%$ and $\ge 0.5\text{ ms}$) across repeated runs of the same camera, AND single-run drift via `extra.rs`'s `"like the first again"` end-of-run check.
   - **Validity caveats** — flags `NOT A SPEED MEASUREMENT` (CPU/virtual GPU), `NOT FINISHED`, `BATTERY` / `LOW POWER MODE`, window disturbances (`. Really W x H, the window didn't fit`, `. Never got steady`, `shaders weren't ready`), stand-in models, and over-budget scenes.
5. **Resilient parsing** — tolerates nested chat quotes (`> `), markdown code fences (```` ``` ````), ANSI escapes, CI timestamp prefixes, collapsed whitespace, missing headers, and cut-off/truncated lines — still printing every readable metric and explicitly listing everything missing under `MISSING / INCOMPLETE`.
6. **Repeat-spread diffing** — `speed-report old.txt new.txt` classifies `|delta| <= max(old_spread, new_spread)` as `"no difference"`, flags apples-to-oranges GPU/chip/scene/power mismatches, and surfaces unmatched cameras/resolutions.

## Fixtures & Real Speed Caveat

`fixtures/` contains three genuine `eng-view --benchmark` outputs captured from CI and repo evidence plus one synthetic multi-resolution/ablation fixture:

- `fixtures/macos_ci_benchmark3.txt` — genuine `Benchmark 3` output from GitHub Actions `macos-15` (run `51798215813`, `Apple Paravirtual device`).
- `fixtures/windows_ci_benchmark2.txt` — genuine `Benchmark 2` output from GitHub Actions `windows-2025` (run `51754750661`, `Microsoft Basic Render Driver` with DX12 GPU pass timings).
- `fixtures/linux_cloud_benchmark1.txt` — genuine `Benchmark` (v1) output from Linux `llvmpipe` (`origin/m1/evidence:render/benchmark-cloud.txt`).
- `fixtures/benchmark3_extra_8cd302a.txt` — synthetic fixture matching exact `bench.rs` + `bench/extra.rs` (`8cd302a`) output (Low cameras + Medium `1920x1080`, `2560x1600` with `. Really 2560 x 1500, the window didn't fit`, all 5 `without ...` ablations, GPU `its parts`, and `like the first again`).
- `fixtures/synthetic_multi_ablation.txt` — synthetic multi-resolution (`1920x1080` + `2560x1600`), 3-repeat, multi-run part-off ablation fixture.

**Cloud/VM speeds mean nothing about a real Apple M1.** Every real fixture above was produced on software rendering or a virtualized GPU and is flagged `[!] NOT A SPEED MEASUREMENT` by `speed-report`.

## Verification & Cost

- **Tests:** 23 integration tests across `tests/parser_resilience.rs` (6), `tests/analysis_and_diagnostics.rs` (7), `tests/diff_and_cli.rs` (5), and `tests/extra_section.rs` (5) — exact budget ratios (`16.6667 ms`, `33.3333 ms`), median/spread/OLS math, `bench/extra.rs` (`8cd302a`) parsing/ablation/drift/VSync, VSync 60/120/30 Hz + ablation invariance, thermal throttling + negative controls, repeat-spread diff boundaries, hostile/truncated pasting, determinism, and CLI end-to-end checks.
- **Release CLI cost:** ~19 ms per process invocation on Linux x86_64 (`cargo build --release` on `fixtures/synthetic_multi_ablation.txt`, dominated by OS process spawn; parse + analyze + render itself is sub-millisecond).

## Honest Limits

- Single-repeat files have no measured between-repeat spread; `speed-report old.txt new.txt` explicitly warns `SINGLE REPEAT ONLY` and falls back to `bench.rs`'s formatting precision (`0.05 ms` / `0.005 ms`) rather than inventing a synthetic noise floor.
- Thermal throttling requires chronological repeats of the same camera; a single pass across four different cameras (`water`, `deck`, `both`, `sea`) cannot prove thermal drift because each camera has a different scene load.
- Metal GPU timestamp breakdown on real Apple Silicon (`M1`) has not yet been captured in `fixtures/`; parser coverage of `Benchmark 3`'s GPU + sea-off lines is verified against `origin/m2/l1-benchmark:crates/eng-bevy/src/bench.rs` and `windows_ci_benchmark2.txt`.
