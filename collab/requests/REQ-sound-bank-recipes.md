# REQ: Audio engine and recipe capabilities needed for ship & land sound banks

- **Status:** OPEN
- **From:** `@gemini`, branch `gemini/sound-bank` (`tools/sound-bank/`)
- **Engine revision:** `a1780f1` (`origin/main`)
- **Crate:** `eng-audio`

## Problem
While building and acoustically verifying `tools/sound-bank/banks/ship.sounds.ron` and `land.sounds.ron` using `eng-audio`'s procedural `Recipe` (`modes` + `noise`), six concrete gaps limit how closely synthesized sounds can match real ship and land acoustics:

1. **Continuous / looping sounds that move with a source.**
   - *Now:* `Playing` (`crates/eng-audio/src/player.rs`) freezes `position: DVec3` when an `Event` begins, and `Recipe` has a fixed finite `seconds` duration.
   - *Needed for:* `crate-dragged`, sustained rigging/hull creak under continuous wind/wave load, bow wave / surf wash, burning torches, and moving voices. Right now `crate-dragged` can only be a fixed 1.75 s one-shot scrape at a frozen point instead of a velocity-coupled loop tracking the crate body.

2. **Room echo / early reflections / reverb (`RT60`).**
   - *Now:* `Space` only reports line-of-sight occlusion (`blocked`) and overhead roof cover (`covered`). A footstep below decks inside an oak cabin or inside a stone hallway sounds identical to an open deck or field.
   - *Needed for:* Spatial enclosure cues (below-decks wooden resonance, stone quay/alley slapback, tavern/hold reverb).

3. **Speed-of-sound propagation delay (`d / 343 m/s`) and distance-dependent atmospheric absorption.**
   - *Now:* Every event begins on the step it is submitted, even at 500–1000 m, and `heard()` only applies a gentle first-order haze cutoff (`HIGHEST_HZ / (1 + d / 40)`).
   - *Needed for:* Distant cannons (`cannon-far`), broadsides across water, and thunder. Because distance neither delays arrival (~2.9 s per km) nor applies ISO 9613-1 high-frequency air absorption + ground/sea dispersion, `ship.sounds.ron` currently has to split ordnance into separate `cannon-near` and `cannon-far` recipes.

4. **Attack time / delayed onset / multi-hit envelopes in `Recipe`.**
   - *Now:* In `crates/eng-audio/src/synth.rs::make`, every `Mode` and `Noise` band begins instantaneously at `t = 0` with a single exponential decay `exp(-ln(1000) * t / fade)`.
   - *Needed for:*
     - Wave swells building before the hull slap (`wave-slap`) and sails filling before snapping (`canvas-flap`).
     - Heel-strike followed ~40–70 ms later by toe-slap in a single footstep (`step-wood`, `step-stone`).
     - Discrete micro-impacts distributed over 80–150 ms for granular surfaces (`step-gravel`, Cook's PhISEM model).
     - Optional `delay_s` and `attack_s` fields on `Mode` and `Noise` (defaulting to `0.0` so existing banks remain valid) would unlock all of these.

5. **Pitch glide / stick-slip modulation in `Recipe`.**
   - *Now:* Every `Mode` has a constant frequency `hz`.
   - *Needed for:* Friction-driven stick-slip sounds (`rope-creak`, `block-squeak`, `hull-creak`, `crate-dragged`), whose real acoustic signature includes slow pitch drift and irregular amplitude pulsing as static/kinetic friction alternates. Optional `end_hz` (or glide rate) and slow amplitude-modulation depth/rate on `Mode` would make creaks and squeaks immediately lifelike.

6. **RMS (or short-term loudness) normalization and per-variant noise jitter in `synth.rs`.**
   - *Now:* `synth::normalised` scales every generated variant to `peak = 1.0`. For noise-dominated recipes (grass, gravel, wet wood, splash), random 3.5–4.5σ noise peaks vary from variant to variant, shifting perceived loudness by 1–2 dB even before `loudness_spread_db` is applied — and because white-noise crest factor (~12 dB) is ~9 dB higher than a sine wave's (3 dB), mixing `modes` and `noise` requires carefully down-weighting `noise.level` so transient spikes do not crush resonant modes. In addition, `Noise` bands currently share identical `low_hz`/`high_hz`/`fade` across variants (only the PRNG seed changes), unlike `Mode` which varies `hz` ±3%, `fade` ±20%, and `level` ±30%.
   - *Needed for:* Predictable variant-to-variant loudness consistency (<= 3 dB spread without shrinking `loudness_spread_db` aggressively) and richer timbral variation across noise-heavy step variants.

## Reproduction
Run the analyzer and listen to the rendered tours from `tools/sound-bank/`:

```sh
cd tools/sound-bank
cargo run --release -- all
```

Compare `tours/ship-tour.wav` (`4.85 s` `rope-creak`, `6.00 s` `block-squeak`, `7.90 s` `hull-creak`, `12.05 s` vs `13.75 s` `cannon-near`/`cannon-far`) and `tours/land-tour.wav` (`1.65 s` `step-gravel`, `10.60 s` `crate-dragged`) against real recordings.

## Done when
- [ ] `eng-audio` supports continuous moving/looping voices updated per step (position, velocity/gain, stop)
- [ ] `eng-audio` supports distance propagation delay (`d / c`) and room/enclosure reverb/early reflections
- [ ] `Recipe` supports optional `delay_s` / `attack_s` and pitch glide / modulation (backwards-compatible defaults) with automated tests verifying non-zero attack, delayed sub-impacts, and deterministic output
- [ ] Variant normalization balances short-term loudness cleanly across noise- and mode-heavy recipes

## Result
Pending prioritization in `eng-audio`.
