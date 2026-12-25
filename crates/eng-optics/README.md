# eng-optics

Standalone, Bevy-free, bit-exact deterministic atmosphere, solar & lunar ephemeris, Koschmieder fog/volumetric scattering, storm lightning, and wet-surface PBR look-parameter crate.

Replaces discrete fixed lighting presets (`Noon`, `Morning`, `Sunset`, `Overcast`) with continuous, physically grounded lighting and material parameters driven smoothly by `eng-env` over both `Surface::Sea` and `Surface::Land`.

## Units & Axes

- **Units:** SI throughout — metres (`m`), seconds (`s`), Kelvin (`K`), illuminance (`lx`), optical extinction (`1/m`), precipitation/evaporation (`mm/h`), degrees (`deg`) where suffixed `_deg`.
- **Coordinate frame:** Right-handed Y-up matching `eng-core` and `eng-env`: `+Y` zenith, `-Z` North (`azimuth_deg = 0°`), `+X` East (`90°`), `+Z` South (`180°`), `-X` West (`270°`).
- **Determinism:** `f64` math using pure-Rust `libm` throughout (`sin`, `cos`, `sincos`, `sqrt`, `exp`, `log`, `log2`, `pow`, `atan2`, `asin`) and explicit SplitMix64 PRNG state — bit-identical across Linux, macOS, and Windows.

## Public API

| Need | Entry Point |
|---|---|
| Solar ephemeris, Kasten-Young air mass, spectral color & lux | `compute_sun(GeoTime, &SolarConfig)` |
| Lunar ephemeris, Krisciunas-Schaefer phase & night lux | `compute_moon(GeoTime, &SolarConfig)` |
| Planckian blackbody color & CCT round-trip | `kelvin_to_linear_srgb`, `linear_srgb_to_cct_kelvin` |
| Koschmieder visibility extinction & Henyey-Greenstein phase | `koschmieder_extinction`, `henyey_greenstein_phase`, `compute_fog` |
| Battle-smog additive extinction & absorption overlay | `SmogOverlay::battle_smoke` passed to `compute_fog` / `evaluate_frame` |
| Multi-stroke storm lightning & acoustic thunder delay | `LightningField::step`, `speed_of_sound_m_s`, `thunder_delay_s` |
| Lekner-Dorf wet darkening, roughness, clearcoat & wetting/drying | `evaluate_wet_surface`, `SurfaceWetnessState`, `sea_spray_wetting_mm_h` |
| Unified per-frame look struct from live `eng-env::Moment` | `evaluate_frame`, `OpticsSession::step`, `OpticsConfig::from_ron` |

## Demo & Benchmark

```bash
cargo run --release -p eng-optics --example demo
```

Sweeps a full 24-hour `eng-env` `passing-front` weather timeline over `Surface::Sea` (fair morning → storm front with gale spray & lightning → clearing golden hour → twilight → full-moon night → dawn) and runs a 100,000-iteration `--release` micro-benchmark.

## Textbook Verification

All 16 unit tests in `src/lib.rs` verify published analytical laws, conservation/normalization properties, RON validation, and bit-exact determinism (`to_bits()`):

| Physical Law / Quantity | Published Reference | Target | Measured |
|---|---|---|---|
| Equinox equator solar noon / rise / set | Spencer (1971) / NOAA | `90°` noon, `90° E` / `270° W` ± `0.5°` | `89.93°` noon (`0.07°`), rise/set within `0.1°` |
| Optical air mass `m(0°), m(60°), m(85°)` | Kasten & Young (1989) Table 1 | `1.000`, `1.995`, `10.39` (< 1%) | `0.9997` (`0.03%`), `1.9943` (`0.04%`), `10.3058` (`0.81%`) |
| Golden-hour reddening & direct lux (`60° → 5°`) | Bodhaine (1999) + Kasten (1980) | Monotonic warmer, `~100 klx → < 3 klx` | Strictly monotonic, `90.4 klx` zenith → `2,728 lx` at `5°`, `0 lx` below horizon |
| Full moon & quarter-moon opposition surge | Krisciunas & Schaefer (1991) / Kyba (2017) | `0.15–0.30 lx` full; `~9%` at quarter | `0.24 lx` zenith full; `9.1%` at first quarter; `0.0 lx` new |
| Koschmieder visibility law (2% & 5% MOR) | Koschmieder (1924) / WMO-No. 8 | `|exp(-σ V) - ε| < 1e-12` | `3.47e-18` (64-bit IEEE machine precision) |
| Henyey-Greenstein sphere normalization | Henyey & Greenstein (1941) | `2π ∫ P_HG(μ, g) dμ = 1.0` | `< 2e-4` across `g ∈ [0.0, 0.85]` |
| Stratified fog analytical optical depth | Exact integral of `σ₀ exp(-h/H)` | Match 4,000-step quadrature `< 1e-6` | `< 1e-6` across horizontal, ascending, descending, crossing rays |
| Acoustic thunder speed & delay (`3,432 m @ 20°C`) | Ideal gas `331.3 √(1 + T_c / 273.15)` | `343.2 m/s`, `10.00 s` (< 0.1%) | `343.215 m/s`, `9.99957 s` (`0.0043%`) |
| Lekner-Dorf wet darkening (`w = 1`) | Lekner & Dorf (1988) | Porous oak/stone `35–55%` darker; sealed less | Oak `47.6%` darker (`rough = 0.09`, `coat = 0.82`); hull `13.9%` darker |
| Cross-run reproducibility | Bit-exact `f64::to_bits()` | Identical bitstreams | Exact match across 240-step passing-front storm trajectory |

## Cost (`--release`, single core)

Measured via `cargo run --release -p eng-optics --example demo` (100,000 iterations):

| Operation | Measured Time | Share of 60 Hz Frame (`16.67 ms`) |
|---|---|---|
| `compute_sun` + `compute_moon` | `1.22 µs` | `0.007%` |
| `compute_fog` | `0.28 µs` | `0.002%` |
| `evaluate_wet_surface` | `0.33 µs` | `0.002%` |
| `OpticsSession::step` (full frame + `eng-env` query) | `2.88 µs` | `0.017%` |

## Drop-In Integration with `eng-bevy` (`0.20.1`)

`FrameOptics` maps directly onto Bevy `0.20.1` components in ~20 lines inside `crates/eng-bevy/src/look.rs` (see [`DESIGN.md`](./DESIGN.md) for full details):

```rust
let f: eng_optics::FrameOptics = optics_frame;
// Directional sun (or moon when sun is below horizon):
let (light_dir, lux, tint) = if f.sun_illuminance_lux > f.moon_illuminance_lux {
    (f.sun_dir.as_vec3(), f.sun_illuminance_lux as f32, f.sun_color_linear.as_vec3())
} else {
    (f.moon_dir.as_vec3(), f.moon_illuminance_lux as f32, f.moon_color_linear.as_vec3())
};
dir_light.illuminance = lux + f.lightning_lux as f32;
dir_light.color = Color::linear_rgb(tint.x, tint.y, tint.z);
dir_transform.look_to(light_dir, Vec3::Y);
exposure.ev100 = f.exposure_ev100 as f32;
tonemapping = if f.tone_hint.prefer_agx { Tonemapping::AgX } else { Tonemapping::TonyMcMapface };
bloom.intensity = f.tone_hint.bloom_intensity as f32;
volumetric_fog.ambient_intensity = f.volumetric.ambient_intensity as f32;
volumetric_fog.step_count = f.volumetric.step_count_hint;
fog_volume.density_factor = f.volumetric.density_factor as f32;
fog_volume.scattering_asymmetry = f.volumetric.anisotropy_g as f32;
```

## Honest Limits

- **Local apparent solar time:** `GeoTime` uses local apparent solar time (no equation-of-time / timezone / longitude offset yet); callers wanting civil clock time should convert via longitude + Spencer's equation of time.
- **Simplified lunar orbit:** Lunar declination follows the ecliptic (`23.44°` obliquity) without the `5.145°` lunar orbital inclination or 18.6-year nodal precession (accurate to ~5° for sky placement, exact for phase-driven night illuminance).
- **Single-column atmosphere:** Extinction and fog scale height vary vertically (`y`) and horizontally through `eng-env::Moment::weather(pos, y)`, but `FogOptics::optical_depth_between` assumes horizontally uniform `sigma_ext` along a single query ray rather than raymarching inhomogeneous 3D cloud patches.
- **Single-lobe Henyey-Greenstein:** Volumetric anisotropy outputs one scalar `g ∈ [0.40, 0.85]` matching Bevy's `FogVolume::scattering_asymmetry`; back-scattering glory/fogbow peaks require a dual-lobe phase function in the shader.
- **Thunder acoustics:** Models direct dry-air propagation delay `d / c(T_c)` without humidity correction (~`+0.3%` at 100% RH), wind-shear refraction, or multi-path rumble synthesis (left to the audio engine).
- **Power-law Lekner-Dorf approximation:** Uses `albedo_dry^(1 + k * w)` to parameterize porosity smoothly across arbitrary materials rather than integrating Fresnel total internal reflection per-material with measured subsurface scattering BRDFs.
