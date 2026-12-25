# `speed-report` Design Notes

## 1. Purpose & Isolation

`tools/speed-report` is a standalone Rust `[workspace]` (with its own `Cargo.lock`) that turns raw `eng-view --benchmark` text files — whether cleanly saved or copy-pasted through chat with quotes, fences, collapsed whitespace, or cut-off lines — into:

1. A **one-page single-run report** starting with the **3 most expensive parts**, followed by diagnostics (VSync cap, thermal drift, validity caveats), whole-frame `p50`/`p99` budgets against `16.7 ms` (60 fps) and `33.3 ms` (30 fps), isolated subsystem costs, GPU pass timings, and an explicit list of missing/truncated sections.
2. A **noise-gated diff** (`speed-report old.txt new.txt`) comparing deltas against between-repeat spread, reporting any delta within the repeat spread as `"no difference"`.

### Why a standalone workspace with only `serde` + `serde_json`?
- Zero Bevy, zero CLI-framework bloat, zero `unsafe` (`#![forbid(unsafe_code)]` + `[lints.rust] unsafe_code = "forbid"`).
- Compiles from scratch in a few seconds on any developer machine or CI runner without touching root `Cargo.toml` or root `Cargo.lock`.
- `--json` gives downstream tooling and scripts a stable, deterministic, `BTreeMap`/`BTreeSet`-ordered schema.

---

## 2. Supported Input Formats & Resilience Strategy

`crates/eng-bevy/src/bench.rs` has evolved through three report generations; `speed-report` parses all three plus multi-run / repeat / ablation concatenations:

| Generation | Origin | Key features parsed |
|---|---|---|
| `Benchmark` (v1) | `origin/main` / `m1/evidence` | `frame time: median ...`, `triangles ...`, budget verdict |
| `Benchmark 2` | Early L1 CI runs (`51754750661`) | `whole frame:`, `graphics card:` 5 GPU pass stages (`gputime.rs`), `passes ... pixels shaded` |
| `Benchmark 3` + `extra.rs` | `origin/m2/l1-benchmark` (`8cd302a`) | `power:`, `waiting for the screen:`, `MAYBE HELD BACK:`, `of all that is the sea`, `camera <name> again, in Medium...` one-change-at-a-time lines (`1920 x 1080`, `2560 x 1600`, `without ...`, `sea without discard`, `surfaces without their noise`, `like the first again`, `its parts p0..p4`, `. Really W x H, the window didn't fit`, `. Never got steady`, `. Maybe held back by the screen's N Hz`, `SKIPPED`, `NOT MEASURED`), plus graceful skip of `bench_physics.rs` (`physics, on ...`) |
| Multi-run / ablation | Concatenated reports or dividers | Multiple resolutions (`1280x720`, `1920x1080`, `2560x1600`), repeats (`--- repeat N ---` / repeated `Benchmark` blocks), part-off runs (`--- without shadows ---`, `off: post`, `flags: --off sea`, `camera deck (without sea): ...`) |

### Line cleaning & graceful degradation
Every line is normalized before matching:
1. Strip `\r`, ANSI CSI escape codes (`\x1b[...`), convert NBSP/tabs to spaces.
2. Strip repeated chat quote prefixes (`>`, `>>`, `│`, `┃`).
3. Strip optional GitHub Actions / ISO-8601 timestamp prefixes (`YYYY-MM-DDTHH:MM:SS(.nnn)Z `).
4. Ignore markdown code fences (```` ``` ````, `~~~`), Bevy `INFO`/`WARN` log lines, progress lines (`camera 1 of 4: ...`), and `saved in ...` / `Press any key...`.
5. Never depend on column alignment or indentation: GPU stage lines are parsed even if chat collapsed leading spaces or cut off the `graphics card:` header line (known `gputime.rs` pass names are recognized directly).
6. Left-to-right partial parsing on truncated lines: if a `whole frame:` line cuts off after `95%`, `median` and `p95` are retained and `missing: 99%, worst` is explicitly recorded.
7. Post-parse missing-section audit: explicitly lists missing headers, missing refresh rates, unavailable GPU timers, missing sea-off passes, unmeasured/gave-up cameras, and missing standard cameras (`water`, `deck`, `both`, `sea`) whenever `scene:` names `benchmark.scenario.ron`.

---

## 3. Mathematical Formulations

### Frame Budgets
- 60 fps budget: $B_{60} = 1000 / 60 \approx 16.6667\text{ ms}$ (labeled `16.7ms`).
- 30 fps budget: $B_{30} = 1000 / 30 \approx 33.3333\text{ ms}$ (labeled `33.3ms`).
- Using the exact rational constants avoids rounding drift (`share_60_pct(1000/60) == 100.0%` identically and `share_60_pct = 2 * share_30_pct`).

### Repeat Aggregation & Noise-Gated Diff
For a camera (or subsystem) measured across $k$ repeats $x_0, \dots, x_{k-1}$ at identical `(resolution, quality, light, off_parts)`:
- Central value: exact median $\tilde{x}$.
- Repeat spread: peak-to-peak range $S = \max_i x_i - \min_i x_i$ for $k \ge 2$ (`None` for $k < 2$).
- Diff threshold between `old` and `new`:
  $$\tau = \max\bigl(S_{\text{old}}, S_{\text{new}}, \epsilon_{\text{fmt}}\bigr)$$
  where $\epsilon_{\text{fmt}} = 0.05\text{ ms}$ for whole-frame times (printed to $0.1\text{ ms}$ by `bench.rs`) and $0.005\text{ ms}$ for GPU pass times (printed to $0.01\text{ ms}$).
- Note that $\max(S_{\text{old}}, S_{\text{new}}) \ge \frac{S_{\text{old}} + S_{\text{new}}}{2}$ for all non-negative spreads, so any delta smaller than or equal to the larger repeat spread — or within overlapping half-ranges — is conservatively classified as `"no difference"`.
- **Why not t-tests or std-dev?** Benchmark runs typically have $k = 3\text{–}5$ repeats with non-Gaussian OS scheduler/thermal tails. Peak-to-peak repeat spread is distribution-free, easy to audit by eye on the printed table, and never underestimates spread at small $k$.
- When both files have $k = 1$ repeat, we do **not** invent a fake spread: we emit a `SINGLE REPEAT ONLY` info diagnostic and gate only on $\epsilon_{\text{fmt}}$.

### Subsystem Isolation & Top-3 Ranking
1. **Ablation runs (`off: X` / `without X`)**: matched per `(ConfigKey, camera)` against baseline:
   $$\Delta_{\text{iso}}(X, c) = \tilde{x}_{\text{base}}(c) - \tilde{x}_{\text{off } X}(c)$$
   Aggregated across matched cameras by median, while also recording the peak camera and combined repeat spread. Signed deltas are preserved honestly (negative deltas are not clamped to zero).
2. **`bench.rs` sea-off pass**: `<v> of all that is the sea` is already `whole_gpu - without_sea_gpu`, aggregated directly as an isolated `sea` (`sea-off`) entry.
3. **`bench.rs` GPU passes (`gputime.rs`)**: aggregated across timed cameras by median; `ships, things, sea and sky` is annotated with `(incl. X.XX ms sea)` when `sea-off` is present so sea cost is visible without double-counting.
4. **Top-3 fallback**: when neither GPU pass timings nor part-off ablation runs exist (such as macOS CI's timerless `Apple Paravirtual device` or v1 `Benchmark` outputs), the top-3 section degrades gracefully to the 3 slowest cameras by whole-frame `p50` and explicitly states why.

---

## 4. Diagnostics Formulations

### VSync / Refresh-Rate Cap
Checked via three complementary signals:
1. **Tight clustering at a refresh period**: compares `p50` against screen refresh divisors $T_k = 1000 k / R$ ($k \in \{1, 2, 3\}$) when `screen:` reports $R\text{ Hz}$, plus standard rates $\{60, 120, 30, 144, 90, 75, 240\}\text{ Hz}$ (covering `16.67 ms`, `8.33 ms`, `33.33 ms`, etc. even when screen rate is missing). A camera is *tightly pinned* if $|p_{50} - T| / T \le 2.5\%$ **and** tail spread is tiny (`p95 - p50 <= max(0.5 ms, 5% * p50)` or `p99 - p50 <= max(1.0 ms, 8% * p50)`), OR if $\ge 2$ distinct cameras lock to the same $T$ with cross-camera spread $\le 3\%$.
2. **Ablation invariance**: if turning off effects produces negligible whole-frame reduction ($|\Delta p_{50}| \le 0.4\text{ ms}$ or $\le 2\%$) while baseline sits near a refresh period, OR while GPU pass time drops by $\ge 0.5\text{ ms}$, OR across $\ge 2$ distinct disabled effects, flag a VSync / frame-rate cap.
3. **`bench.rs` `MAYBE HELD BACK` reconciliation**: if `bench.rs` flagged `MAYBE HELD BACK` on a camera whose `p95`/`p99` spread is actually huge (as seen on macOS CI where `deck` had `p50 = 32.4 ms`, `p95 = 111.4 ms`, `p99 = 149.6 ms`), downgrade to `[INFO]` (`wide spread suggests uncapped jitter`) instead of raising a false hard VSync warning.

### Thermal Throttling / Heat Drift
Evaluated strictly across chronological **repeats of the same `(ConfigKey, camera)`** (never across different cameras, which have different workloads):
- For $k \ge 3$ repeats $y_0, \dots, y_{k-1}$, compute ordinary least squares slope $\hat{\beta}$ (ms/repeat) and Pearson correlation $r$ against repeat index $i$:
  $$\hat{\beta} = \frac{\sum (i - \bar{i})(y_i - \bar{y})}{\sum (i - \bar{i})^2}, \qquad r = \frac{\sum (i - \bar{i})(y_i - \bar{y})}{\sqrt{\sum (i - \bar{i})^2 \sum (y_i - \bar{y})^2}}$$
- Trigger `[WARN] THERMAL THROTTLING / HEAT DRIFT` when:
  - $\hat{\beta} > 0$, $r \ge 0.75$,
  - absolute slowdown $y_{k-1} - y_0 \ge 0.5\text{ ms}$,
  - relative slowdown (first-to-last OR late-half vs early-half) $\ge 5\%$,
  - at least $60\%$ of consecutive repeat steps are non-decreasing (within $-0.05\text{ ms}$).
- For $k = 2$ repeats with $\ge 2$ cameras: trigger only if **every** camera slowed by $\ge 5\%$ and $\ge 0.5\text{ ms}$ with median slowdown $\ge 7\%$, explicitly noting `only 2 repeats — confirm with 3+`.
- **Single-run drift via `bench/extra.rs`**: `extra.rs` re-measures the Medium `1920 x 1080` baseline at the end as `"like the first again"`. If `again - first >= 0.5 ms` and `(again - first) / first >= 5%`, flag `THERMAL THROTTLING / HEAT DRIFT` directly even in a single-run report.
- Cooling-down runs ($\hat{\beta} < 0$) and single-spike noisy runs (low $r$) are cleanly rejected.

---

## 5. Alternatives Considered & Open Questions for Opus

### Alternatives considered
- **Adding `clap` or `regex`**: rejected. Zero-dependency string scanning and arg parsing keeps the tool standalone, instant to build, and strictly within the `serde` + `serde_json` dependency ceiling.
- **Using `bench.rs` directly as a library dependency**: rejected. `bench.rs` lives inside `eng-bevy` (pulling in all of Bevy 0.20.1); decoupling via text format lets `speed-report` parse v1/v2/v3 reports and future ablation runs in milliseconds.

### Open questions for `@claude` (Opus)
1. **Multi-resolution & ablation syntax in future `bench.rs`**: today `eng-view --benchmark` measures one resolution (`1920 x 1080`) with built-in sea-off GPU pass isolation (`of all that is the sea`). When M2 adds multi-resolution sweeps (`1920x1080` + `2560x1600`), repeated runs, or `--off <part>` sweeps in `bench.rs`, should we standardize on `off: <part>` and `repeat: <N>` header lines inside `Benchmark 4`? (`speed-report` already parses both those keys and section dividers.)
2. **Real Apple M1 report**: all genuine `bench.rs` outputs captured so far are from CI virtual/software GPUs (`Apple Paravirtual device`, `Microsoft Basic Render Driver`, `llvmpipe`). Once `@saaf1`'s real M1 `benchmark.txt` lands in `TASK-L1-real-numbers.md`, we should add a sanitized copy as a regression fixture and verify real Metal GPU timestamp output end-to-end.
