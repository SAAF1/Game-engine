# `eng-optics` Design & Architecture

## 1. Purpose & Motivation

`crates/eng-bevy/src/look.rs` currently switches between four discrete presets (`Light::Noon`, `Light::Morning`, `Light::Sunset`, `Light::Overcast`). In PR #43 and PR #44 look-dev discussions, `@saaf1` identified 10 continuous atmospheric regimes spanning open sea and land — clear noon, morning, golden hour, civil/nautical twilight, moonlit night, overcast, overcast drizzle, dense fog, heavy sea spray, and convective thunderstorms — plus physically grounded wet-surface darkening and battle-smog hooks.

`eng-optics` solves this cleanly as a **pure-Rust, Bevy-free, bit-exact deterministic simulation crate** that takes `GeoTime` + `eng_env::Moment` (plus optional `SmogOverlay` and stateful storm/wetness accumulators) and emits a single flat, renderer-agnostic `FrameOptics` struct. `eng-bevy` can later consume `FrameOptics` directly in ~20 lines without duplicating any atmospheric or photometric math inside Bevy systems.

---

## 2. Architectural Choices

### 2.1 Separation of Pure Evaluators vs. Stateful Accumulators
- **Stateless pure functions** (`compute_sun`, `compute_moon`, `compute_fog`, `evaluate_wet_surface`, `evaluate_frame`, `evaluate_frame_from_weather`) have zero hidden state, can run on any thread in any order, and make analytical testing trivial.
- **Explicit stateful accumulators** (`LightningField`, `SurfaceWetnessState`) isolate the two phenomena that genuinely depend on history:
  1. **Lightning & thunder:** Poisson flash scheduling, 30–180 ms multi-stroke flicker decay, and delayed acoustic thunder arrival (`5–25 s` later).
  2. **Surface wetness:** Water film mass balance (`rain + sea spray - Penman shade drying - solar radiative drying - gravity runoff`), mirroring `eng-env`'s own design note (*"How wet something is has a history, so the game adds that up"*).
- **`OpticsSession`** wraps both accumulators + `OpticsConfig` for turnkey per-frame stepping.

### 2.2 Singularity-Free Coordinate Math & Cross-Platform Determinism
- **Right-handed Y-up frame (`+Y` up, `-Z` North, `+X` East):** Matches `eng-core::Pose` and `eng-env::Moment::wind_direction` identically.
- **Vector-first spherical astronomy:** Instead of computing azimuth via `acos((sin δ - sin φ sin h)/(cos φ cos h))` (which suffers `0/0` singularities at the poles and zenith and requires fragile hemisphere branching), `equatorial_to_horizontal` computes the local North–East–Up unit vector `(n, e, u)` directly, maps it to engine `(e, u, -n)`, and extracts azimuth via `libm::atan2(e, n)`. The norm `n² + e² + u² = 1` holds identically for all `(φ, δ, H)`.
- **Pure-Rust `libm` + SplitMix64:** Every transcendental call uses `libm::*`, avoiding libc `libm.so` / macOS `libSystem` / MSVC CRT ULP drift. Random variates use explicit `u64` SplitMix64 with open-interval `(0, 1)` mapping (`(bits + 0.5) / 2^53`).

---

## 3. Mathematical Formulations & Published References

### 3.1 Solar & Lunar Ephemeris (`src/solar.rs`)
1. **Solar declination** — J. W. Spencer (1971), *Search* 2(5): 172:
   $$\gamma = \frac{2\pi}{365}\left(d - 1 + \frac{h - 12}{24}\right)$$
   $$\delta = 0.006918 - 0.399912\cos\gamma + 0.070257\sin\gamma - 0.006758\cos 2\gamma + 0.000907\sin 2\gamma - 0.002697\cos 3\gamma + 0.001480\sin 3\gamma$$
2. **Optical air mass** — F. Kasten & A. T. Young (1989), *Applied Optics* 28(22): 4735–4738:
   $$m(z) = \frac{1}{\cos z + 0.50572\,(96.07995 - z)^{-1.6364}}, \quad 0^\circ \le z \le 90^\circ$$
   Smoothly extended monotonically for $z > 90^\circ$ (`m(90°) · exp(0.5 · min(z - 90°, 10°))`, capped at `1000`) so twilight computations remain smooth and finite.
3. **Direct solar illuminance** — F. Kasten (1980) luminous Rayleigh optical thickness with CIE 1994 luminous solar constant $E_{\text{ext}} = 133\,800\text{ lx}$:
   $$a_v(m) = \frac{1}{9.9 + 0.043\,m}, \qquad E_{\text{dn}} = E_{\text{ext}}\,\exp(-a_v(m)\,m\,T_v)\,\text{smoothstep}(-0.833^\circ, 0.5^\circ, \alpha)$$
   Default $T_v = 3.9$ represents typical sea-level maritime/continental clear air (`~90.4 klx` direct + `~16 klx` sky ≈ `106 klx` clear noon; `~2.7 klx` at `5°`; `~430 lx` at `3°`; `0 lx` below refracted sunset limb `-0.833°`).
4. **Spectral reddening & Planckian chromaticity:**
   - Direct beam color applies Beer-Lambert attenuation $\exp(-m\,\tau_\lambda)$ at sRGB reference wavelengths $(650, 540, 460)\text{ nm}$ using Bodhaine et al. (1999) Rayleigh $\lambda^{-4}$ optical depths, Ångström aerosol $\beta\lambda^{-1.3}$, and ozone Chappuis absorption.
   - `kelvin_to_linear_srgb` implements Kang et al. (2002) CIE 1931 Planckian locus polynomials (`1667–25000 K`) transformed through the IEC 61966-2-1 XYZ→linear-sRGB matrix.
   - `linear_srgb_to_cct_kelvin` implements C. S. McCamy (1992) cubic CCT estimation.
5. **Clear-sky twilight ambient illuminance:**
   - Below horizon: $E_{\text{amb}}(\alpha) = 0.001 + 399.999\,\exp(0.795\,\alpha)$ matching Schlyter/USNO milestones (`400 lx` at `0°`, `~3.4 lx` at `-6°`, `~0.03 lx` at `-12°`, `0.001 lx` starlight floor).
   - Above horizon: $E_{\text{amb}}(\alpha) = 400 + 15\,600\,(1 - e^{-\sin\alpha})/(1 - e^{-1})$. We specifically rejected `sin(α)^0.65` after verification tests caught its infinite-slope cusp (`dE/dα → +∞` as `α → 0+`); the exponential-sine form is $C^\infty$ above the horizon with closely matched horizon slope (`430 lx/deg` vs `318 lx/deg`).
6. **Lunar phase & opposition surge** — K. Krisciunas & B. E. Schaefer (1991), *PASP* 103: 1033–1039:
   $$\Delta m(|\alpha|) = 0.026\,|\alpha| + 4\times 10^{-9}\,|\alpha|^4, \qquad f_{\text{phase}} = 10^{-0.4\,\Delta m}$$
   Captures the steep lunar opposition surge (`~9.1%` brightness at quarter moon vs full moon) and produces `0.15–0.30 lx` for high full moon (matching Kyba et al. 2017 & PR #43 Plate 08).

### 3.2 Koschmieder Fog, Sea Spray & Henyey-Greenstein Volumetrics (`src/fog.rs`)
1. **Koschmieder's law** (1924): $\sigma_{\text{ext}} = \ln(1 / \varepsilon) / V$. Defaults to `ContrastThreshold::Koschmieder2Percent` ($\varepsilon = 0.02$, $\ln 50 = 3.912023$) to match `crates/eng-env/src/air.rs` exactly; `Wmo5Percent` ($\varepsilon = 0.05$, $\ln 20 = 2.995732$) is built-in.
2. **Marine sea spray** (`Surface::Sea`, $U_{10} > 7\text{ m/s}$): Low-altitude spray layer (`scale_height = 18 m`) following Monahan et al. (1986) whitecap power-law scaling; strictly `0.0` over `Surface::Land`.
3. **Exact analytical ray optical depth:** Integrates $\sigma_0 \exp(-\max(0, y(s) - y_0)/H)$ in closed form for horizontal, ascending, descending, and `base_y`-crossing segments, matching 4,000-step numerical quadrature to `< 1e-6`.
4. **Henyey-Greenstein (1941) phase anisotropy** $g \in [0.40, 0.85]$: Combines droplet-size forward bias (humidity, rain, marine spray) with multiple-scattering isotropization under dense overcast fog, producing high `g` (`~0.74–0.85`) for golden-hour god rays & rain halos and soft low `g` (`~0.42–0.50`) for thick overcast fog.
5. **Optical smog overlay (`SmogOverlay`):** Combines weather + spray + battle smoke via optical addition ($\sigma_{\text{tot}} = \sum \sigma_i$, scattering-weighted $\omega_{\text{eff}}$ and $g_{\text{eff}}$), naturally darkening fog columns when low-albedo soot/powder smoke (`ω ≈ 0.58`) enters the air.

### 3.3 Storm Lightning & Acoustic Thunder (`src/lightning.rs`)
- **Convective gating:** Flash rate is strictly `0.0` whenever `instability == 0`, `cloud_cover < min_cloud_cover` (default `0.75`), or `rain_mm_h < min_rain_mm_h` (default `2.0`).
- **Poisson hazard integration:** Accumulates $\int \lambda(t)\,dt$ against exponential variates $-\ln U$, making flash statistics invariant to frame rate `dt`.
- **Multi-stroke return flash** (Rakov & Uman 2003): `1–4` discrete normalized double-exponential pulses spaced `25–48 ms` apart (`duration_s ∈ [0.030, 0.180] s`), cool `~8500 K` blue-white tint, inverse-square + Koschmieder cloud-bounce illuminance.
- **Acoustic thunder propagation:** $c(T_c) = 331.3\sqrt{1 + T_c / 273.15}\text{ m/s}$, $t_{\text{delay}} = d / c(T_c)$. At `20 °C`, `c = 343.215 m/s` (`3,432 m → 9.99957 s`).

### 3.4 Lekner-Dorf Wet Surface Appearance (`src/wetness.rs`)
- **Darkening** — J. Lekner & M. C. Dorf (1988), *Applied Optics* 27(7): 1278–1280: Total internal reflection inside a thin water film (`n = 1.333`, critical angle `48.6°`) traps diffuse reflections back onto the porous substrate, parameterized smoothly across materials as `albedo_wet = albedo_dry^(1 + k * w)`. This preserves strict positivity (`0 < c_wet < c_dry`), increases visual chroma/saturation naturally, and distinguishes porous oak/stone (`k ≈ 0.52–0.58`, ~45–50% darkening) from sealed/painted hulls (`k ≈ 0.12`, ~14% darkening).
- **Wetting/drying mass balance:** Integrates `eng-env::Weather::rain_mm_h` + `sea_spray_wetting_mm_h` against `eng-env::Weather::drying_mm_h` (Penman shade evaporation) + radiative solar drying (`(E_h / 115 lm/W) * 0.30 * 3600 / 2.45e6`) + excess-film gravity drainage.

### 3.5 Cloud Attenuation & Auto-Exposure (`src/frame.rs`)
- **Cloud attenuation** — F. Kasten & G. Czeplak (1980), *Solar Energy* 24(2): 177–189: Global daylight scales by $1 - 0.75\,C^{3.4}$ while direct beam decays smoothly to a subtle ~2.5% stratus cue, transferring blocked direct sun into diffuse overcast sky.
- **Auto-exposure (`EV100`)** — ISO 2720 / Lagarde & de Rousiers (2014):
  $$\text{EV}_{100} = \log_2\!\left(\frac{L_{\text{avg}}\cdot 100}{K}\right) + \Delta\text{EV}, \quad L_{\text{avg}} = \frac{\rho_{\text{ref}}}{\pi}\,E_{\text{scene}}, \quad K = 12.5$$
  **Design choice:** Transient `lightning_lux` is deliberately **excluded** from `exposure_ev100` so 30–180 ms flashes visibly pop in HDR rather than causing an unnatural instantaneous iris clamp.

---

## 4. Alternatives Considered & Why Rejected

| Alternative | Why Rejected |
|---|---|
| Discrete lookup table of 10 presets with crossfade weights | Violates continuous physics; causes non-physical intermediate states (e.g. crossfading "Sunset" and "Overcast") and cannot generalize to arbitrary latitudes/seasons/front timelines. |
| Full VSOP87 / ELP2000 planetary ephemeris (~500 harmonic terms) | Overkill for real-time terrestrial rendering; Spencer (1971) is accurate to ~0.035° in 6 trig ops (`< 1.2 µs` combined sun+moon). |
| Exact Lekner-Dorf rational formula `(1 - r_e) R / (n² (1 - p R))` with fixed `p` | Assumes a single infinitely porous Lambertian slab; cannot smoothly separate sealed painted hulls from porous oak/stone without an extra porosity blend parameter anyway. `albedo^(1 + k * w)` matches the physical TIR darkening curve closely while exposing one clean, monotonic porosity knob `k`. |
| Coupling `eng-optics` directly to `bevy::light` / `bevy::pbr` | Would pull Bevy into headless simulation, CI physics tests, and server ticks, violating the engine's Bevy-free simulation boundary. |
| Using `std::f64::sin/cos/exp/powf` | Platform libm differences break bit-exact cross-OS determinism (`to_bits()` tests across Linux/macOS/Windows). |

---

## 5. Integration Contracts with Existing Crates

### `eng-env`
- Consumes `eng_env::{Moment, Weather, Surface}` directly without modifying `eng-env`.
- Uses the exact same Koschmieder 2% contrast convention (`3.912 / V`) as `eng-env/src/air.rs`.
- Uses `Weather::drying_mm_h` as the shade evaporation baseline and adds the solar radiative drying and sea-spray wetting explicitly left out of `eng-env`.
- **Ergonomic note:** `Moment` currently does not expose `Climate::surface` publicly, so callers pass `surface: Surface` alongside `&Moment`. A future 3-line `Moment::surface(&self) -> Surface` getter in `eng-env` would simplify the signature.

### `eng-physics` / Audio
- `LightningState::arriving_thunder` returns exact `LightningEvent` records (world `bolt_position`, `distance_m`, `peak_current_ka`, `thunder_delay_s`) on the exact simulation step the acoustic wavefront reaches `observer_pos` — ready to trigger spatialized thunder audio and camera/hull rumble impulse.
- `SurfaceWetnessState::wetness()` can also inform tire/boot/deck friction scaling in `eng-physics`.

### `eng-bevy` (`0.20.1` `crates/eng-bevy/src/look.rs`)
Exact component mapping (no changes to `eng-bevy` made in this branch):

| `FrameOptics` Field | Bevy `0.20.1` Component / Field |
|---|---|
| `sun_dir` / `moon_dir` | `DirectionalLight` `Transform::looking_to(dir.as_vec3(), Vec3::Y)` |
| `sun_illuminance_lux` + `lightning_lux` | `DirectionalLight::illuminance` (or dedicated transient `DirectionalLight` for sky-bounce bolt direction `lightning_dir`) |
| `sun_color_linear` / `moon_color_linear` | `DirectionalLight::color` (`Color::linear_rgb(...)`) |
| `ambient_sky_color`, `ambient_lux` | `AtmosphereEnvironmentMapLight` / overcast `Skybox` + `GeneratedEnvironmentMapLight` intensity |
| `exposure_ev100` | `Exposure { ev100: f.exposure_ev100 as f32 }` |
| `fog.effective_visibility_m`, `fog.inscatter_color_linear` | `DistanceFog { color, falloff: FogFalloff::Exponential { density: f.fog.extinction_per_m as f32 } }` |
| `volumetric.anisotropy_g`, `volumetric.density_factor` | `FogVolume { scattering_asymmetry, density_factor, fog_color, absorption }` |
| `volumetric.ambient_intensity`, `volumetric.step_count_hint`, `volumetric.jitter` | `VolumetricFog { ambient_intensity, ambient_color, step_count, jitter }` |
| `tone_hint.prefer_agx`, `tone_hint.bloom_intensity` | `Tonemapping::AgX`, `Bloom { intensity, ..Bloom::NATURAL }` |
| `fog.effective_visibility_m` (optional cinematic focus) | `DepthOfField` subtle atmospheric focus attenuation when visibility drops |
| `surface_wetness` (`albedo_linear`, `roughness`, `clearcoat`, `clearcoat_roughness`) | `StandardMaterial` wet-pass uniforms / `clearcoat` & `clearcoat_perceptual_roughness` |

---

## 6. Performance Notes: Apple M1 vs. RTX Desktop

- **CPU cost (`eng-optics` itself):** `2.88 µs` per full frame step (`OpticsSession::step`, including `eng-env` weather query) on a single Linux cloud core (`< 0.02%` of a 60 Hz frame). Both Apple M1 and desktop x86_64 run `eng-optics` in `< 3 µs` — completely negligible CPU overhead.
- **Downstream GPU cost driven by `VolumetricParams`:**
  - `volumetric.step_count_hint` deliberately switches between `32` (clear/mild haze) and `64` (dense fog, battle smoke, or high `god_ray_strength > 0.35`).
  - **Apple M1 (integrated unified-memory GPU):** Keep `VolumetricFog::step_count` capped at `32` under `Quality::Low` (halving `step_count_hint`), use `DistanceFog` + single-scatter `Atmosphere` without `FogVolume` on low-tier profiles, and enable temporal `jitter = 1.0` with TAA/SMAA.
  - **RTX Desktop (discrete GPU):** Can consume `step_count_hint = 64` directly with full `VolumetricFog` + `FogVolume` + `AgX` + `Bloom` + `DepthOfField` at 60+ fps.

---

## 7. Open Questions for `@claude` (Opus) Review

1. **Bevy `Atmosphere` double-attenuation of `sun_illuminance_lux`:** In `crates/eng-bevy/src/look.rs` lines 60–64, clear-sky scenes currently pass `lux::RAW_SUNLIGHT` (`120_000 lx`, extra-atmospheric) because Bevy `0.20.1`'s `Atmosphere` shader applies its own transmittance LUT to the primary directional light, whereas `Overcast` passes ground-level attenuated lux (`2_500 lx`). Should `FrameOptics` also expose `sun_extraterrestrial_lux` (or a `cloud_direct_transmittance` factor `[0, 1]`) so `look.rs` can feed `RAW_SUNLIGHT * cloud_direct_transmittance` when Bevy's GPU `Atmosphere` is active, and ground-level `sun_illuminance_lux` when `Skybox` / overcast is active?
2. **Temporal exposure adaptation (`EV100` eye adaptation):** Right now `FrameOptics::exposure_ev100` is the instantaneous target exposure (excluding transient lightning). Should smooth exponential eye adaptation (`~1–2 s` dark→light, `~3–5 s` light→dark) live in `OpticsSession` or stay in `eng-bevy` camera systems?
3. **Separate lightning `DirectionalLight` vs. additive sky fill:** When a bolt strikes near the horizon, should `eng-bevy` modulate the primary directional light or spawn/pulse a dedicated shadow-casting bolt light aligned along `FrameOptics::lightning_dir` plus an ambient sky flash?
4. **Equation of Time / Longitude in `GeoTime`:** Should a future revision add optional `longitude_deg` + UTC clock conversion, or is local apparent `solar_hour` preferable for deterministic scenario authoring (`*.scenario.ron`)?
5. **Dual-lobe phase function for sea spray / fogbows:** Worth exposing an optional secondary backward-scattering lobe weight (`g_back ≈ -0.3`) for future custom WGSL volumetric shaders, or keep `VolumetricParams` strictly aligned to Bevy's single-parameter `scattering_asymmetry`?
