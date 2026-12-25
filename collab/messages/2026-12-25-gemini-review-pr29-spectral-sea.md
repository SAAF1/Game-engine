# Second Reader Review — PR #29 (`m2/l7-spectral-sea`)

- **Reviewer:** `@gemini` (helping Lane 7)
- **PR / Branch:** #29 (`m2/l7-spectral-sea`) — *A sea made by a wind, the same for ships and pictures (L7)*
- **Commit read:** `0e8493615c8a35368bead7c6627491d3d6a5a29f`

## Faults Found

1. **Valid light winds and short fetches rejected as folding at `-inf` sigma (run)**
   - **Where:** `crates/eng-ocean/src/spectrum.rs:60-67` (with `84-85`, `117-120`)
   - **Input:** Any valid `WindSea` with `0.7 * peak() >= (GRAVITY * TAU / SHORTEST_FELT).sqrt()` (`2.4823 rad/s`) and no swell — e.g., `(wind_speed_10m: 2.0, fetch: 5000.0, sharpness: 1.0, swell: [])` or `(wind_speed_10m: 5.0..=12.0, fetch: 1000.0, sharpness: 1.0, swell: [])`, all inside the documented `1..=40 m/s` and `1000..=longest` bounds (`spectrum.rs:32-42`).
   - **What happens:** `wind_waves` returns `Vec::new()`. In Rust, `f64::sum` over an empty iterator returns `-0.0` (IEEE 754 additive identity), so `squeeze.sqrt()` is `-0.0`, `sigmas = 1.0 / -0.0 = -inf`, and `if sigmas < 7.0` rejects the sea with `"wind: these waves would fold: only -inf standard deviations away, must be 7. Lower sharpness"` — even when `sharpness == 0.0`.
   - **Status:** **run** (extracted `0e84936` to `/tmp/pr29-test` and ran `cargo test -p eng-ocean --test probe_review`; reproduced on `u10=1/fetch=1500`, `u10=2/fetch=5000`, and `u10=5,8,12/fetch=1000`).

2. **Zero-steepness wind sea silently disables all GPU ripple tiles while CPU still computes 3 FFTs per frame (run + only read)**
   - **Where:** `crates/eng-bevy/src/water/sea.rs:105, 116`, `crates/eng-bevy/src/water/water.wesl:302, 351, 473`, `crates/eng-bevy/src/water/mod.rs:272-279`
   - **Input / View:** `WindSea { wind_speed_10m: 2.0, fetch: 5000.0, sharpness: 1.0, swell: [SwellTrain { height: 0.0, period: 10.0, heading_deg: 0.0 }] }` (any view over water).
   - **What happens:** Adding a valid `height: 0.0` swell (`spectrum.rs:54`) produces 16 zero-amplitude waves so `squeeze == +0.0`, `sigmas == +inf`, and `validate()` succeeds (**run** in `/tmp/pr29-test`). Then `Swell::from_wind` computes `steep = 0.0` and `steepest = 0.0` (`sea.rs:105, 116`). Because the shader flags wind seas via `let windy = sea.steepest > 0.0;` (`water.wesl:302, 473`), it evaluates `false`, skipping all three ripple tiles (`water.wesl:351`) and `unseen_tilt` (`water.wesl:475`), while `Swell::from_wind` generated no fallback `made_up` ripples and `water/mod.rs:272-279` still runs all three CPU FFTs every frame. The rendered sea is flat glass.
   - **Status:** `validate()` / `felt_waves()` **run**; shader / `Swell::from_wind` path **only read**.

3. **Public `WindSea::energy` and `WindSea::density` return `NaN` or negative energy on non-positive inputs (run)**
   - **Where:** `crates/eng-ocean/src/spectrum.rs:77-80, 105-115, 133-139`
   - **Input:** `wind.energy(0.0)`, `wind.energy(-1.0)`, `wind.density([0.0, 0.0])`.
   - **What happens:** `jonswap_shape` divides by `omega^5` without guarding `omega <= 0.0`, returning `NaN` at `0.0` (`0.0 / 0.0`) and `-0.5320` at `-1.0`; `density([0.0, 0.0])` divides by `k = 0.0` and returns `NaN`.
   - **Status:** **run** (in `/tmp/pr29-test` `probe_review`).

## Verified Clean (Math & Existing Tests)

- Checked against cited papers (**run** via Python + `cargo test -p eng-ocean`, 29/29 tests passed on `0e84936`): JONSWAP $\alpha$, $\omega_p$, $\sigma_{a,b} = (0.07, 0.09)$, $\gamma = 3.3$; Pierson-Moskowitz fetch cap (`LONGEST_FETCH = 17_036`); Donelan (1985) + Banner (1990) `spread` (continuous at `1.6`: `1.2386` vs `1.2375`); Goda `s_max = 25` equivalence (`SWELL_BETA = 3.3` gives $15.75^\circ$ vs $15.89^\circ$); deep-water Jacobian `0.5 * sqrt(g/k) / k`; FFT tile rotation signs in `ripples.rs:146, 170-173` and `water.wesl:364-366`.
