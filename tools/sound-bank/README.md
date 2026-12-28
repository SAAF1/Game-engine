# sound-bank

Physics-grounded procedural sound banks (`banks/ship.sounds.ron` and `banks/land.sounds.ron`) for [`eng-audio`](../../crates/eng-audio/README.md), together with an acoustic analyzer, published modal-ratio verifier, and deterministic WAV tour renderer.

Dependencies: only `eng-audio` (by path), `serde`, and `ron` — zero extra crates, zero downloaded audio files.

## Usage

Run from `tools/sound-bank/`:

```sh
cargo run --release -- analyze   # Print measured acoustic tables & published modal ratio checks
cargo run --release -- verify    # Same, exiting non-zero on any target or ratio failure
cargo run --release -- tours     # Render tours/ship-tour.wav & tours/land-tour.wav + listening guides
cargo run --release -- all       # Run analyze + verify + tours (default)
cargo test                       # Run all 14 positive + negative/damaged-case verification tests
```

## Measured Acoustic Tables (at 1 m, open calm space, `Player::record`, 48 kHz)

- **Fade `T60` (s):** Schroeder backward-integrated energy decay curve (M. R. Schroeder, *J. Acoust. Soc. Am.* **37**(3), 409–412, 1965), extrapolated from −5 to −35 dB (`T30`) or −5 to −25 dB (`T20`).
- **Centroid (Hz):** Power-weighted spectral centroid (energy center of gravity over 20–18,000 Hz); higher values indicate brighter timbre.
- **Loudness (dBFS):** Peak sliding 125 ms RMS window (IEC 61672 Fast-like temporal integration), averaged across all 4 variants.
- **Var Spread (dB):** `max − min` loudness across all 4 distinct variants (must be `<= 3.0 dB` for every footstep surface).
- **Min Spec Diff (dB):** Minimum pairwise RMS dB difference across 16 energy-normalized log-spaced frequency bands (40 Hz–14 kHz) over all 6 pairs of the 4 variants.
- **Min Wave Diff:** Minimum pairwise `1 − max_{|lag|<=1ms} |corr(a, b)|` across all 6 pairs of variants.

### Ship Bank — [`banks/ship.sounds.ron`](./banks/ship.sounds.ron)

| Sound | T60 (s) | Centroid (Hz) | Loud (dBFS) | Peak | Var Spread | Min Spec Diff | Min Wave Diff | Top Tone (Hz) | Published Basis |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---|
| `step-wood` | 0.102 | 248.6 | -30.4 | 0.258 | 1.14 dB | 2.60 dB | 0.072 | 163 | Bucur (2006) Ch. 5; Fletcher & Rossing (1998) Ch. 3 |
| `step-wet-wood` | 0.084 | 1022.5 | -31.6 | 0.265 | 1.82 dB | 1.68 dB | 0.230 | 150 | Bucur (2006) Ch. 7 (moisture damping) + squeeze-film splash |
| `step-stone` | 0.035 | 1413.5 | -34.3 | 0.262 | 0.90 dB | 1.07 dB | 0.160 | 817 | Visell, Fontana & Giordano, *Sonic Interaction Design* (2013) Ch. 7 |
| `rope-creak` | 0.737 | 257.8 | -23.4 | 0.284 | 1.99 dB | 2.58 dB | 0.413 | 114 | Akay, *JASA* 111(4) (2002); Fletcher & Rossing (1998) Ch. 2 |
| `block-squeak` | 0.488 | 1418.8 | -26.1 | 0.239 | 1.18 dB | 1.02 dB | 0.683 | 970 | Akay (2002) stick-slip harmonic series `1 : 2 : 3 : 4` |
| `canvas-flap` | 0.346 | 215.6 | -28.7 | 0.221 | 3.79 dB | 1.46 dB | 0.276 | 67 | Argentina & Mahadevan, *PNAS* 102(6) (2005); Fletcher & Rossing Ch. 3 |
| `hull-creak` | 1.083 | 105.2 | -26.2 | 0.165 | 1.69 dB | 1.60 dB | 0.389 | 61 | Bucur (2006) Ch. 5 orthotropic oak timber + Akay (2002) |
| `wave-slap` | 0.611 | 825.7 | -27.6 | 0.232 | 1.58 dB | 0.91 dB | 0.401 | 79 | Leighton, *The Acoustic Bubble* (1994) Ch. 3 + hull plate thump |
| `splash` | 0.992 | 2163.4 | -25.4 | 0.292 | 3.22 dB | 1.39 dB | 0.859 | 71 | Leighton (1994) Ch. 3 Minnaert bubble cloud (350–7200 Hz) |
| `cannon-near` | 1.499 | 264.4 | -14.2 | 0.858 | 3.52 dB | 0.84 dB | 0.565 | 45 | Kinsler et al. (2000) Ch. 9 & 14; ISO 17201-1 muzzle blast |
| `cannon-far` | 2.187 | 87.6 | -31.0 | 0.086 | 2.09 dB | 0.84 dB | 0.571 | 39 | ISO 9613-1 atmospheric HF absorption + low rolling boom |
| `bell` | 3.707 | 760.5 | -18.4 | 0.411 | 1.86 dB | 1.45 dB | 0.766 | 670 | Fletcher & Rossing (1998) Ch. 21 Table 21.1 bronze bell |

### Land Bank — [`banks/land.sounds.ron`](./banks/land.sounds.ron)

| Sound | T60 (s) | Centroid (Hz) | Loud (dBFS) | Peak | Var Spread | Min Spec Diff | Min Wave Diff | Top Tone (Hz) | Published Basis |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---|
| `step-grass` | 0.134 | 2803.7 | -38.6 | 0.106 | 1.94 dB | 1.26 dB | 0.746 | 76 | Visell, Fontana & Giordano, *Sonic Interaction Design* (2013) Ch. 7 |
| `step-gravel` | 0.129 | 4197.2 | -31.4 | 0.246 | 0.40 dB | 2.35 dB | 0.799 | 2638 | Cook, *Real Sound Synthesis* (2002) Ch. 12 PhISEM; Visell et al. (2013) |
| `step-earth` | 0.080 | 200.0 | -31.9 | 0.213 | 1.67 dB | 1.76 dB | 0.100 | 87 | Visell, Fontana & Giordano, *Sonic Interaction Design* (2013) Ch. 7 |
| `step-stone` | 0.035 | 1418.0 | -34.2 | 0.267 | 1.15 dB | 1.39 dB | 0.170 | 800 | Visell, Fontana & Giordano, *Sonic Interaction Design* (2013) Ch. 7 |
| `door` | 0.235 | 183.5 | -24.0 | 0.420 | 0.76 dB | 2.06 dB | 0.138 | 122 | Fletcher & Rossing (1998) Ch. 3 Eq. 3.7; Leissa NASA SP-160 (1969) |
| `latch` | 0.134 | 2936.0 | -29.9 | 0.296 | 2.94 dB | 1.74 dB | 0.359 | 1622 | Fletcher & Rossing (1998) Ch. 2 Eq. 2.63; Kinsler et al. (2000) Ch. 3 |
| `ladder-rung` | 0.153 | 674.1 | -27.5 | 0.307 | 1.35 dB | 2.27 dB | 0.250 | 366 | Fletcher & Rossing (1998) Ch. 2 Eq. 2.67; Kinsler et al. (2000) Ch. 3 |
| `crate-dragged` | 1.384 | 286.0 | -21.3 | 0.329 | 2.45 dB | 0.89 dB | 0.747 | 104 | Akay, *JASA* 111(4) (2002); Bucur (2006) Ch. 5 box panel modes |

## Published Physics Modal Ratio Verification

Every resonant bar, plate, plank, bell, bore, and stick-slip oscillator is verified both on its nominal `.sounds.ron` recipe (`<= 0.5%` relative error) and on its actual FFT peaks recorded through `eng_audio::Player::record` (allowing for `eng-audio`'s ±3% per-mode synthesis jitter, i.e., up to ~6.2% single-variant ratio shift):

| Bank / Sound | Structure & Published Ratios | Anchor `f_ref` | Recipe Max Err | Measured FFT Max Err | Named Source |
|---|---|---:|---:|---:|---|
| `ship / bell` | Cast bronze bell: `0.500 : 1.000 : 1.1892 : 1.4983 : 2.000 : 2.9966 : 4.000` (Hum, Prime, Tierce, Quint, Nominal, Superquint, Double Octave) | 660.0 Hz | 0.00% | 3.94% | Fletcher & Rossing, *The Physics of Musical Instruments*, 2nd ed. (Springer, 1998), Ch. 21, Table 21.1 |
| `ship / step-wood` | Orthotropic oak plank (`E_L/E_T = 12`, `a/b = 3`): `1.000 : 1.771 : 3.299` | 155.0 Hz | 0.01% | 4.46% | Bucur, *Acoustics of Wood*, 2nd ed. (Springer, 2006), Ch. 5 Eq. 5.14; Fletcher & Rossing Ch. 3 Sec. 3.5 |
| `ship / step-wet-wood` | Moisture-damped orthotropic oak plank: `1.000 : 1.771 : 3.299` | 142.0 Hz | 0.01% | 4.61% | Bucur (2006) Ch. 5 & Ch. 7; Fletcher & Rossing (1998) Ch. 3 |
| `ship / hull-creak` | Heavy orthotropic oak hull frame: `1.000 : 1.771 : 3.299` | 58.0 Hz | 0.02% | 1.22% | Bucur (2006) Ch. 5 Eq. 5.14; Fletcher & Rossing (1998) Ch. 3 |
| `ship / block-squeak` | Stick-slip pulley sheave harmonics: `1.000 : 2.000 : 3.000 : 4.000` | 920.0 Hz | 0.00% | 5.71% | Akay, *Acoustics of Friction*, *JASA* 111(4), 1525–1548 (2002); Fletcher & Rossing Ch. 5 |
| `ship / cannon-near` | Closed-open cylindrical gun bore: `1.000 : 3.000` | 46.0 Hz | 0.00% | 1.66% | Kinsler, Frey, Coppens & Sanders, *Fundamentals of Acoustics*, 4th ed. (Wiley, 2000), Ch. 9 |
| `land / door` | Simply-supported 2:1 rectangular plate: `1.000 : 1.600 : 2.600 : 3.400 : 4.000` | 115.0 Hz | 0.00% | 4.09% | Fletcher & Rossing (1998) Ch. 3 Eq. 3.7; Leissa, *Vibration of Plates*, NASA SP-160 (1969), Ch. 4 |
| `land / latch` | Free-free Euler-Bernoulli iron bar (`(beta_n/beta_1)^2`): `1.000 : 2.7565 : 5.4039` | 1580.0 Hz | 0.00% | 1.67% | Fletcher & Rossing (1998) Ch. 2 Eq. 2.63; Kinsler et al. (2000) Ch. 3 Sec. 3.12 |
| `land / ladder-rung` | Clamped-clamped Euler-Bernoulli oak rung: `1.000 : 2.7565 : 5.4039` | 360.0 Hz | 0.00% | 1.16% | Fletcher & Rossing (1998) Ch. 2 Eq. 2.67; Kinsler et al. (2000) Ch. 3 Sec. 3.12 |
| `land / crate-dragged` | Orthotropic oak crate box panel: `1.000 : 1.771 : 3.299` | 110.0 Hz | 0.01% | 3.11% | Bucur (2006) Ch. 5 Eq. 5.14; Akay (2002) |

## Rendered WAV Tours & Timestamped Listening Guides

Both WAVs are rendered deterministically via `eng_audio::Player::record` + `eng_audio::write_wav` (48 kHz, 16-bit stereo PCM):

- [`tours/ship-tour.wav`](./tours/ship-tour.wav): **17.00 s**, **3,264,044 bytes (3.26 MB)**, peak `0.278`, `clipped = false`, `dropped = 0`
- [`tours/land-tour.wav`](./tours/land-tour.wav): **13.00 s**, **2,496,044 bytes (2.50 MB)**, peak `0.333`, `clipped = false`, `dropped = 0`
- **Combined size:** **5,760,088 bytes (5.76 MB / 5.49 MiB)** — strictly under the 6.00 MB limit (at 48 kHz 16-bit stereo, 192,000 B/s puts the hard 6 MB budget at 31.25 s combined).

### `tours/ship-tour.wav` (17.00 s)

| Time (s) | Sound | Notes |
|---:|---|---|
| ` 0.10` | `step-wood` | variant 1/4, dry oak deck (left foot) |
| ` 0.45` | `step-wood` | variant 2/4 (right foot) |
| ` 0.80` | `step-wood` | variant 3/4 (left foot) |
| ` 1.15` | `step-wood` | variant 4/4 (right foot) |
| ` 1.65` | `step-wet-wood` | variant 1/4, wet deck splash (left foot) |
| ` 2.00` | `step-wet-wood` | variant 2/4 (right foot) |
| ` 2.35` | `step-wet-wood` | variant 3/4 (left foot) |
| ` 2.70` | `step-wet-wood` | variant 4/4 (right foot) |
| ` 3.25` | `step-stone` | variant 1/4, stone pier (left foot) |
| ` 3.60` | `step-stone` | variant 2/4 (right foot) |
| ` 3.95` | `step-stone` | variant 3/4 (left foot) |
| ` 4.30` | `step-stone` | variant 4/4 (right foot) |
| ` 4.85` | `rope-creak` | port rigging hawser |
| ` 6.00` | `block-squeak` | starboard wooden pulley block |
| ` 6.95` | `canvas-flap` | heavy flax sail luffing overhead |
| ` 7.90` | `hull-creak` | oak hull timbers working in swell |
| ` 9.45` | `wave-slap` | chop slapping starboard planking |
| `10.65` | `splash` | heavy water entry off port bow |
| `12.05` | `cannon-near` | nearby gun-deck cannon at 10 m |
| `13.75` | `cannon-far` | distant broadside boom |
| `15.10` | `bell` | cast bronze ship's watch bell |

### `tours/land-tour.wav` (13.00 s)

| Time (s) | Sound | Notes |
|---:|---|---|
| ` 0.10` | `step-grass` | variant 1/4, meadow turf (left foot) |
| ` 0.45` | `step-grass` | variant 2/4 (right foot) |
| ` 0.80` | `step-grass` | variant 3/4 (left foot) |
| ` 1.15` | `step-grass` | variant 4/4 (right foot) |
| ` 1.65` | `step-gravel` | variant 1/4, loose shingle (left foot) |
| ` 2.00` | `step-gravel` | variant 2/4 (right foot) |
| ` 2.35` | `step-gravel` | variant 3/4 (left foot) |
| ` 2.70` | `step-gravel` | variant 4/4 (right foot) |
| ` 3.25` | `step-earth` | variant 1/4, packed dirt path (left foot) |
| ` 3.60` | `step-earth` | variant 2/4 (right foot) |
| ` 3.95` | `step-earth` | variant 3/4 (left foot) |
| ` 4.30` | `step-earth` | variant 4/4 (right foot) |
| ` 4.85` | `step-stone` | variant 1/4, cobblestone (left foot) |
| ` 5.20` | `step-stone` | variant 2/4 (right foot) |
| ` 5.55` | `step-stone` | variant 3/4 (left foot) |
| ` 5.90` | `step-stone` | variant 4/4 (right foot) |
| ` 6.50` | `latch` | wrought-iron thumb latch snapping |
| ` 7.40` | `door` | heavy oak door closing into frame |
| ` 8.55` | `ladder-rung` | ladder climb step 1 |
| ` 9.10` | `ladder-rung` | ladder climb step 2 |
| ` 9.65` | `ladder-rung` | ladder climb step 3 |
| `10.60` | `crate-dragged` | heavy wooden crate scraped across floor |

## Honest Limits

Current `eng-audio` recipes consist solely of instantaneous-onset (`t = 0`) exponentially decaying sinusoids (`modes`) and 12 dB/oct bandpassed noise (`noise`), normalized by peak amplitude and played at a fixed world position without reverb or speed-of-sound delay. Consequently, friction stick-slip sounds (`rope-creak`, `block-squeak`, `hull-creak`, `crate-dragged`) cannot pitch-glide or pulse irregularly, granular steps (`step-gravel`) cannot fire staggered micro-impacts, and `cannon-far` must be authored as a separate recipe rather than emerging from distance delay + atmospheric absorption. See [`collab/requests/REQ-sound-bank-recipes.md`](../../collab/requests/REQ-sound-bank-recipes.md) for the concrete engine & recipe upgrade request.
