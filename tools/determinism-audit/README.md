# determinism-audit

Standalone cross-platform determinism and `libm` static auditor supporting **M3 P10 (same bits on other processors)**.

Pure safe Rust (`#![forbid(unsafe_code)]`), own workspace and `Cargo.lock`, depending only on `serde` and `serde_json`.

## Usage

Run from `tools/determinism-audit/`:

```sh
cargo run --release                      # Audit default 6 sim crates against repo root
cargo run --release -- --json            # Machine-readable JSON report
cargo run --release -- --check           # Exit code 1 if any Error-severity finding exists (CI gate)
cargo run --release -- --crates eng-env  # Audit a subset of crates
cargo test                               # Run all positive + damaged-input negative tests
```

## What It Checks

The lexer strips line comments (`//`), nested block comments (`/* ... /* ... */ ... */`), string/raw/byte/C-string literals, char literals (without misparsing `'a` lifetimes), and `#[cfg(test)]` / `#![cfg(test)]` test-only items before matching:

1. **`glam-missing-libm`** (`Error`): Checks root and crate `Cargo.toml` manifests for `glam` declarations missing the `"libm"` feature.
2. **`std-transcendental`** (`Error`): OS-libm-backed float methods/paths (`.sin()`, `.cos()`, `.tan()`, `.sin_cos()`, `.asin()`, `.acos()`, `.atan()`, `.atan2()`, `.sinh()`, `.cosh()`, `.tanh()`, `.asinh()`, `.acosh()`, `.atanh()`, `.exp()`, `.exp2()`, `.exp_m1()`, `.ln()`, `.ln_1p()`, `.log()`, `.log2()`, `.log10()`, `.powf()`, `.cbrt()`, `.hypot()`, plus `f64::*`/`f32::*` forms). `libm::*` calls are accepted cleanly.
3. **`glam-std-trig`** (`Error`, suppressed once `glam` enables `"libm"`): `glam` trig/quaternion/rotation methods (`angle_between`, `angle_to`, `from_rotation_arc*`, `from_axis_angle`, `from_euler`, `from_scaled_axis`, `from_rotation_x/y/z`, `from_angle`, `slerp`, `to_axis_angle`, `to_euler`, `to_scaled_axis`, `rotate_towards`).
4. **`nondet-collection`** (`Error`): `HashMap`, `HashSet`, `RandomState` (per-process random SipHash iteration order).
5. **`wall-clock-or-entropy`** (`Warning` for `Instant::now`/`SystemTime::now`; `Error` for `UNIX_EPOCH`, `thread_rng()`, `OsRng`, `getrandom`, `rayon::`, `.par_iter()`).
6. **`hardware-fma`** (`Error`): `.mul_add()` and `f64::mul_add` / `f32::mul_add` (rounds differently on FMA vs non-FMA x86_64/ARM64 targets unless software `libm::fma` or explicit `a * b + c` is used).

## Real Audit of `origin/main` (`a1780f1`)

Scanned **38** source files across `crates/{eng-core,eng-env,eng-ocean,eng-physics,eng-sim,eng-audio}/src/` plus `Cargo.toml` manifests:

- **Workspace `glam` `"libm"` feature:** **MISSING** (`Cargo.toml:32`)
- **Total findings:** **50** (**48 errors**, **2 warnings**)

### Summary by Crate

| Crate | Findings | Status on `origin/main` |
|---|---:|---|
| `eng-core` | 0 | Clean |
| `eng-env` | 0 | Clean (`libm::*` already used throughout; 0 false positives) |
| `workspace` (`Cargo.toml`) | 1 | `glam` missing `"libm"` feature |
| `eng-ocean` | 5 | `gerstner.rs` uses `.sin_cos()` and `.hypot()` |
| `eng-sim` | 7 | `fake.rs` (`.sin()`, `from_rotation_x/z`), `metrics.rs` (`angle_between`, `Instant::now`) |
| `eng-audio` | 17 | `limiter.rs`, `mixer.rs`, `player.rs`, `synth.rs`, `weather.rs` std math; `speakers.rs` (`Instant::now`) |
| `eng-physics` | 20 | `character.rs` & `contacts.rs` (`HashMap`/`HashSet`), `climbing.rs` (`.hypot()`), `character.rs`/`world.rs` (`glam` trig) |

### Summary by Category

| Category | Count |
|---|---:|
| `std-transcendental` | 26 |
| `nondet-collection` | 11 |
| `glam-std-trig` | 10 |
| `wall-clock-or-entropy` | 2 |
| `glam-missing-libm` | 1 |
| `hardware-fma` | 0 |

### Complete Findings Table & M3 P10 Remediation

| File : Line | Sev | Category | Symbol | Remediation for M3 P10 |
|---|---|---|---|---|
| `Cargo.toml:32` | ERR | `glam-missing-libm` | `glam` | Add `"libm"` to `[workspace.dependencies] glam` (`features = ["f64", "libm", "serde"]`) — resolves all 10 `glam-std-trig` sites in one change |
| `crates/eng-ocean/src/gerstner.rs:7` | ERR | `std-transcendental` | `.sin_cos()` | Replace with `libm::sincos(self.heading_deg.to_radians())` |
| `crates/eng-ocean/src/gerstner.rs:137` | ERR | `std-transcendental` | `.sin_cos()` | Replace with `libm::sincos(w.k * (w.dx * x + w.dz * z) - w.omega * t + w.phase)` |
| `crates/eng-ocean/src/gerstner.rs:168` | ERR | `std-transcendental` | `.hypot()` | Replace with `libm::hypot(mx, mz)` (or `(mx * mx + mz * mz).sqrt()`) |
| `crates/eng-ocean/src/gerstner.rs:175` | ERR | `std-transcendental` | `.hypot()` | Replace with `libm::hypot(nx, nz)` |
| `crates/eng-ocean/src/gerstner.rs:180` | ERR | `std-transcendental` | `.hypot()` | Replace with `libm::hypot(ex, ez)` |
| `crates/eng-physics/src/character.rs:19` | ERR | `nondet-collection` | `HashMap`, `HashSet` | Replace with `BTreeMap` / `BTreeSet` (or verify keys never drive iteration order) |
| `crates/eng-physics/src/character.rs:252` | ERR | `glam-std-trig` | `.angle_between()` | Fixed automatically by enabling `glam` `"libm"` feature |
| `crates/eng-physics/src/character.rs:257` | ERR | `glam-std-trig` | `::from_axis_angle()` | Fixed automatically by enabling `glam` `"libm"` feature |
| `crates/eng-physics/src/character.rs:265` | ERR | `glam-std-trig` | `::from_rotation_arc()` | Fixed automatically by enabling `glam` `"libm"` feature |
| `crates/eng-physics/src/character.rs:287` | ERR | `glam-std-trig` | `::from_rotation_arc()` | Fixed automatically by enabling `glam` `"libm"` feature |
| `crates/eng-physics/src/character.rs:665` | ERR | `glam-std-trig` | `::from_rotation_arc()` | Fixed automatically by enabling `glam` `"libm"` feature |
| `crates/eng-physics/src/character.rs:841` | ERR | `nondet-collection` | `HashMap` | Replace `centers: HashMap<oxijolt::BodyId, DVec3>` with `BTreeMap` (keyed by `BodyId::raw()`) |
| `crates/eng-physics/src/character.rs:843` | ERR | `nondet-collection` | `HashSet` | Replace `loose: HashSet<oxijolt::BodyId>` with `BTreeSet` |
| `crates/eng-physics/src/climbing.rs:66` | ERR | `std-transcendental` | `.hypot()` | Replace with `libm::hypot(spot.out, spot.side)` |
| `crates/eng-physics/src/climbing.rs:129` | ERR | `std-transcendental` | `.hypot()` | Replace with `libm::hypot(spot.out, spot.side)` |
| `crates/eng-physics/src/contacts.rs:6` | ERR | `nondet-collection` | `HashMap`, `HashSet` | Replace with `BTreeMap` / `BTreeSet` |
| `crates/eng-physics/src/contacts.rs:22` | ERR | `nondet-collection` | `HashMap` | Replace `Before = HashMap<oxijolt::BodyId, Approach>` with `BTreeMap` |
| `crates/eng-physics/src/contacts.rs:56` | ERR | `nondet-collection` | `HashSet` | Replace `touching: HashSet<SubShapeIdPair>` with `BTreeSet` |
| `crates/eng-physics/src/contacts.rs:58` | ERR | `nondet-collection` | `HashSet` | Replace `sleeping: HashSet<SubShapeIdPair>` with `BTreeSet` |
| `crates/eng-physics/src/contacts.rs:64` | ERR | `nondet-collection` | `HashMap` | Replace `seen` with `BTreeMap` |
| `crates/eng-physics/src/contacts.rs:69` | ERR | `nondet-collection` | `HashMap` | Replace `changes` with `BTreeMap` |
| `crates/eng-physics/src/world.rs:143` | ERR | `glam-std-trig` | `::from_scaled_axis()` | Fixed automatically by enabling `glam` `"libm"` feature |
| `crates/eng-physics/src/world.rs:261` | ERR | `glam-std-trig` | `.angle_between()` | Fixed automatically by enabling `glam` `"libm"` feature |
| `crates/eng-sim/src/fake.rs:23` | ERR | `std-transcendental` | `.sin()` | Replace with `libm::sin(t * 0.9)` |
| `crates/eng-sim/src/fake.rs:24` | ERR | `glam-std-trig`, `std-transcendental` | `::from_rotation_z()`, `.sin()` | Enable `glam/libm` and replace `.sin()` with `libm::sin(t * 0.7)` |
| `crates/eng-sim/src/fake.rs:25` | ERR | `glam-std-trig`, `std-transcendental` | `::from_rotation_x()`, `.sin()` | Enable `glam/libm` and replace `.sin()` with `libm::sin(t * 0.5)` |
| `crates/eng-sim/src/metrics.rs:166` | WARN | `wall-clock-or-entropy` | `Instant::now` | Benchmark wall-clock timing only (does not feed into simulation state; keep isolated from outputs) |
| `crates/eng-sim/src/metrics.rs:590` | ERR | `glam-std-trig` | `.angle_between()` | Fixed automatically by enabling `glam` `"libm"` feature |
| `crates/eng-audio/src/limiter.rs:34` | ERR | `std-transcendental` | `.exp()` | Replace with `libm::exp(-1.0 / (RECOVER * f64::from(rate)))` |
| `crates/eng-audio/src/mixer.rs:37` | ERR | `std-transcendental` | `.log10()` | Replace with `libm::log10(f64::from(peak).max(1e-10))` |
| `crates/eng-audio/src/player.rs:69` | ERR | `std-transcendental` | `.powf()` | Replace with `libm::pow(10.0, self.level_db / 20.0)` |
| `crates/eng-audio/src/player.rs:208` | ERR | `std-transcendental` | `.log10()` | Replace with `libm::log10(strength)` |
| `crates/eng-audio/src/player.rs:267` | ERR | `std-transcendental` | `.log10()` | Replace with `libm::log10(far)` |
| `crates/eng-audio/src/player.rs:269` | ERR | `std-transcendental` | `.powf()` | Replace with `libm::pow(bank.walls.cutoff_hz.min(clear) / clear, blocked)` |
| `crates/eng-audio/src/speakers.rs:75` | WARN | `wall-clock-or-entropy` | `Instant::now` | Sound-card watchdog (only compiled under `speakers` feature; does not affect `Player::record`) |
| `crates/eng-audio/src/synth.rs:28` | ERR | `std-transcendental` | `.exp()` | Replace with `libm::exp(-TAU * hz * dt)` |
| `crates/eng-audio/src/synth.rs:56` | ERR | `std-transcendental` | `.ln()` | Replace with `libm::log(1000.0)` |
| `crates/eng-audio/src/synth.rs:62` | ERR | `std-transcendental` | `.sin()`, `.exp()` | Replace with `libm::sin(TAU * hz * t) * libm::exp(fading(fade) * t)` |
| `crates/eng-audio/src/synth.rs:78` | ERR | `std-transcendental` | `.exp()` | Replace with `libm::exp(fading(noise.fade) * t)` |
| `crates/eng-audio/src/synth.rs:109` | ERR | `std-transcendental` | `.sin()` | Replace with `libm::sin(angle)` |
| `crates/eng-audio/src/synth.rs:110` | ERR | `std-transcendental` | `.cos()` | Replace with `libm::cos(std::f64::consts::PI * x / reach)` |
| `crates/eng-audio/src/weather.rs:33` | ERR | `std-transcendental` | `.powf()` | Replace with `libm::pow(10.0, db / 20.0)` |
| `crates/eng-audio/src/weather.rs:44` | ERR | `std-transcendental` | `.powf()` | Replace with `libm::pow(bank.walls.cutoff_hz.min(RAIN_HZ) / RAIN_HZ, covered)` |
| `crates/eng-audio/src/weather.rs:72` | ERR | `std-transcendental` | `.exp()` | Replace with `libm::exp(-dt / FOLLOW)` |

*(Note: lines containing two distinct symbols — `character.rs:19`, `contacts.rs:6`, `fake.rs:24`, `fake.rs:25`, `synth.rs:62` — are grouped in one row above and counted as 2 individual findings each, summing to **50 findings total: 48 errors, 2 warnings**.)*

## Honest Limits

- **Token-level, not type-resolved (`rustc` HIR):** A user-defined type with a custom `.sin()` or `.slerp()` method would be flagged until audited; conversely, a transitive dependency (such as C++ `oxijolt`/Jolt Physics or `std::f64` inside a third-party crate) is outside the Rust source scan and must be verified with cross-architecture golden checksum tests (x86_64 Linux vs. Apple Silicon M1).
- **IEEE 754 `sqrt`:** Hardware `f64::sqrt` (`sqrtsd` / `fsqrt`) is correctly rounded to 0.5 ULP by IEEE 754 and therefore intentionally NOT flagged.
- **Compiler FMA contraction:** Rust's default LLVM codegen does not contract separate `a * b + c` into FMA unless `-C target-feature=+fma` / fast-math flags are explicitly passed; this tool flags explicit `.mul_add()` calls.
