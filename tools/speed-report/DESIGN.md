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
| `Benchmark 3` + `extra.rs` + `bench_physics.rs` | `origin/m2/l1-benchmark` (`b1130e8`) | Multi-scene combined runs (`benchmark.scenario.ron`, `benchmark-detailed.scenario.ron`, `benchmark-people.scenario.ron`), `power:`, `waiting for the screen:`, `MAYBE HELD BACK:`, `note: NOT VALID, ...`, `of all that is the sea`, `camera <name> again, in Medium...` one-change-at-a-time lines (including `"like the first again"` drift), and full `physics, on 1 of N processor cores...` parsing & display |
| Multi-run / ablation | Concatenated reports or dividers | Multiple scenes and resolutions (`1280x720`, `1920x1080`, `2560x1600`), repeats (`--- repeat N ---` / repeated `Benchmark` blocks), part-off runs (`--- without shadows ---`, `off: post`, `flags: --off sea`, `camera deck (without sea): ...`) |

### Line cleaning & graceful degradation
Every line is normalized before matching:
1. Strip `\r`, ANSI CSI escape codes (`\x1b[...`), convert NBSP/tabs to spaces.
2. Strip repeated chat quote prefixes (`>`, `>>`, `│`, `┃`).
3. Strip optional GitHub Actions / ISO-8601 timestamp prefixes (`YYYY-MM-DDTHH:MM:SS(.nnn)Z `).
4. Ignore markdown code fences (```` ``` ````, `~~~`), Bevy `INFO`/`WARN` log lines, progress lines (`camera 1 of 4: ...`), and `saved in ...` / `Press any key...`.
5. Never depend on column alignment or indentation: GPU stage lines are parsed even if chat collapsed leading spaces or cut off the `graphics card:` header line (known `gputime.rs` pass names are recognized directly).
6. Left-to-right partial parsing on truncated lines: if a `whole frame:` or physics line cuts off mid-line, readable prefixes are retained and every missing field is explicitly recorded.
7. Post-parse missing-section audit: explicitly lists missing headers, missing refresh rates, unavailable GPU timers, missing sea-off passes, absent `physics, on ...` sections, `NOT VALID` exclusions, unmeasured/gave-up cameras, and missing standard cameras (`water`, `deck`, `both`, `sea`) whenever `scene:` names `benchmark.scenario.ron`.

---

## 3. Mathematical Formulations

### Frame Budgets & Scene Separation
- 60 fps budget: $B_{60} = 1000 / 60 \approx 16.6667\text{ ms}$ (labeled `16.7ms`).
- 30 fps budget: $B_{30} = 1000 / 30 \approx 33.3333\text{ ms}$ (labeled `33.3ms`).
- Every grouping key is `ConfigKey = (scene, width x height, quality, light)` so distinct scenes (e.g. `benchmark.scenario.ron` vs `benchmark-detailed.scenario.ron`) never merge in medians, spreads, ablations, Top 3, VSync/heat checks, or diffs.
- Any camera or extra entry marked `NOT VALID` is excluded from medians, repeat spreads, and GPU pass averages, and explicitly listed as excluded.

### Repeat Aggregation, Drift Uncertainty, & Noise-Gated Diff
For a camera (or subsystem) measured across $k$ valid repeats $x_0, \dots, x_{k-1}$ at identical `(scene, resolution, quality, light, off_parts)`:
- Central value: exact median $\tilde{x}$.
- Repeat spread: peak-to-peak range $S = \max_i x_i - \min_i x_i$ for $k \ge 2$ (`None` for $k < 2$).
- **`"like the first again"` uncertainty (`bench/extra.rs`)**: for each `extra` block, let $d = x_{\text{again}} - x_{\text{first}}$ (on GPU time when card-timed, else frame time). Print $d$ beside the ablation table, and tag any subsystem with $\text{cost} \le |d|$ as `"too close to tell"`.
- Diff threshold between `old` and `new`:
  $$\tau = \max\bigl(S_{\text{old}}, S_{\text{new}}, \epsilon_{\text{fmt}}\bigr)$$
  where $\epsilon_{\text{fmt}} = 0.05\text{ ms}$ for whole-frame times and $0.005\text{ ms}$ for GPU pass / physics times (and $S$ incorporates `"like the first again"` uncertainty $|d|$ on `extra.rs` ablations).
- When both files have $k = 1$ repeat, we do **not** invent a fake spread: we emit a `SINGLE REPEAT ONLY` info diagnostic and gate only on $\epsilon_{\text{fmt}}$.

### GPU-First Ranking, Consistent Top 3, & One-Page Default
1. **GPU-first ranking**: whenever an ablation line (either `bench/extra.rs` or multi-run `--- without X ---`) has a graphics card timer, its `cost_ms` is computed from GPU card time (`CostMetric::GpuCard`), not whole-frame wall time. This ensures a VSync-capped run (`16.7 ms (+0.0)` frame while GPU drops `10.00 -> 6.00 ms`) still ranks `shadows` at `4.00 ms`. Whole-frame time (`CostMetric::WholeFrame`) is used only when no GPU timer exists.
2. **One consistent `(scene, size, quality)` for Top 3 and default one-page view**: `select_primary_config` chooses one configuration with the richest part-cost evidence (GPU-timed ablations > frame ablations > GPU passes > sea-off > measured cameras/repeats), names it right in the `TOP 3` heading, and filters default `WHOLE FRAME`, `ISOLATED SUBSYSTEMS`, and `GPU PASSES` tables to that config so even multi-scene + GPU-timer + physics reports fit cleanly on one page (`<= 45` lines). Passing `--all` shows every scene and size.
3. **Physics section (`bench_physics.rs`)**: parsed into `PhysicsSection` / `PhysicsSummary`, displayed in its own `PHYSICS` table (median, p95, worst, steps, `%Budget`, status), diffed in `PHYSICS DIFF`, and explicitly listed under `MISSING / INCOMPLETE` when absent.

---

## 4. Diagnostics Formulations

### VSync / Refresh-Rate Cap
Checked per `(scene, config)` via three complementary signals:
1. **Tight clustering at a refresh period**: compares `p50` against screen refresh divisors $T_k = 1000 k / R$ ($k \in \{1, 2, 3\}$) when `screen:` reports $R\text{ Hz}$, plus standard rates $\{60, 120, 30, 144, 90, 75, 240\}\text{ Hz}$.
2. **Ablation invariance**: if turning off effects produces negligible whole-frame reduction ($|\Delta p_{50}| \le 0.4\text{ ms}$ or $\le 2\%$) while baseline sits near a refresh period, OR while GPU pass time drops by $\ge 0.5\text{ ms}$, OR across $\ge 2$ distinct disabled effects, flag a VSync / frame-rate cap.
3. **`bench.rs` `MAYBE HELD BACK` reconciliation**: downgrades wide-spread `MAYBE HELD BACK` markers to `[INFO]` instead of raising a false hard VSync warning.

### Thermal Throttling / Heat Drift
Evaluated strictly across chronological repeats of the same `(scene, resolution, quality, light, camera)`:
- For $k \ge 3$ repeats $y_0, \dots, y_{k-1}$: OLS slope $\hat{\beta} > 0$, Pearson $r \ge 0.75$, slowdown $\ge 0.5\text{ ms}$ and $\ge 5\%$, $\ge 60\%$ non-decreasing steps.
- For $k = 2$ repeats with $\ge 2$ cameras: every camera slowed by $\ge 5\%$ and $\ge 0.5\text{ ms}$ with median $\ge 7\%$.
- **Single-run drift via `bench/extra.rs`**: checks `"like the first again"` GPU drift first (catching heating even under VSync cap), then frame drift ($\ge 0.5\text{ ms}$ and $\ge 5\%$), per scene.

---

## 5. Verification & Open Questions

- **Mutation / damaged-result rule**: every integration test pairs its verification predicate against both the genuine output (must pass) and a deliberately damaged result (must fail), guaranteeing each test actively catches regressions.
- **Real Apple M1 report**: once a real Apple M1 `benchmark.txt` with Metal GPU timers lands, add a sanitized copy as a regression fixture to verify real Metal timestamp numbers end-to-end.
