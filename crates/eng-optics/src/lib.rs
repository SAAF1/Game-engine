//! Standalone, Bevy-free, bit-exact deterministic atmosphere, solar/lunar ephemeris,
//! Koschmieder fog/volumetric scattering, storm lightning, and wet-surface PBR crate.
//!
//! # Units & Coordinate System
//! - SI units throughout: metres (`m`), seconds (`s`), Kelvin (`K`), lux (`lx`), `1/m`, `mm/h`.
//! - Right-handed Y-up (`+Y` zenith, `-Z` North, `+X` East, `+Z` South, `-X` West),
//!   matching `eng-core` and `eng-env`.
//! - All transcendental math uses pure-Rust `libm` so every platform produces bit-identical results.
//!
//! # Modules
//! - [`error`]: [`OpticsError`] and finite/range validators.
//! - [`solar`]: Spencer/NOAA solar & lunar ephemeris, Kasten-Young (1989) air mass, Planckian/CIE color, illuminance.
//! - [`fog`]: Koschmieder visibility extinction, altitude-stratified fog, sea spray, Henyey-Greenstein anisotropy, smoke overlays.
//! - [`lightning`]: Deterministic multi-stroke storm lightning and temperature-dependent acoustic thunder delay.
//! - [`wetness`]: Lekner & Dorf (1988) wet surface darkening, micro-roughness/clearcoat, and wetting/drying integrator.
//! - [`frame`]: Unified [`FrameOptics`], RON-serializable [`OpticsConfig`], ISO 2720 `EV100`, and [`OpticsSession`].

pub mod error;
pub mod fog;
pub mod frame;
pub mod lightning;
pub mod solar;
pub mod wetness;

pub use error::OpticsError;
pub use fog::{
    ContrastThreshold, FogConfig, FogOptics, SmogOverlay, VolumetricParams, compute_fog, henyey_greenstein_phase,
    koschmieder_extinction,
};
pub use frame::{
    ExposureConfig, FrameOptics, OpticsConfig, OpticsSession, ToneHint, evaluate_frame, evaluate_frame_from_weather,
};
pub use lightning::{
    LightningEvent, LightningField, LightningState, StormSpec, StrokePulse, speed_of_sound_m_s, thunder_delay_s,
};
pub use solar::{
    CelestialDir, GeoTime, MoonOptics, SolarConfig, SunOptics, TwilightPhase, clear_sky_ambient_color,
    clear_sky_ambient_lux, compute_moon, compute_sun, kasten_young_air_mass, kelvin_to_linear_srgb,
    linear_srgb_to_cct_kelvin, spencer_declination_rad,
};
pub use wetness::{
    SurfaceWetnessSpec, SurfaceWetnessState, WATER_F0, WetMaterialResponse, evaluate_wet_surface,
    sea_spray_wetting_mm_h,
};

#[cfg(test)]
mod tests {
    use super::*;
    use eng_env::{Changes, Climate, Conditions, Environment, Surface, Weather};
    use glam::DVec3;
    use std::f64::consts::PI;

    fn calm_clear_weather() -> Weather {
        Weather {
            cloud_cover: 0.15,
            rain_mm_h: 0.0,
            drying_mm_h: 0.25,
            visibility_m: 35_000.0,
            temperature_c: 20.0,
            humidity: 0.55,
        }
    }

    fn storm_weather() -> Weather {
        Weather {
            cloud_cover: 1.0,
            rain_mm_h: 15.0,
            drying_mm_h: 0.05,
            visibility_m: 1_800.0,
            temperature_c: 14.0,
            humidity: 0.96,
        }
    }

    #[test]
    fn equinox_equator_solar_ephemeris() {
        let cfg = SolarConfig::default();

        // March equinox (~day 80) at equator (lat 0°):
        // 12:00 solar noon -> sun overhead (90° within 0.5°).
        let noon =
            compute_sun(GeoTime { latitude_deg: 0.0, day_of_year: 80.0, solar_hour: 12.0, lunar_phase: 0.5 }, &cfg)
                .unwrap();
        assert!(
            (90.0 - noon.dir.elevation_deg).abs() < 0.5,
            "equinox equator noon elevation was {} deg",
            noon.dir.elevation_deg
        );
        assert!(noon.dir.direction_to_body.y > 0.9999);
        assert!((noon.dir.direction_to_body.length() - 1.0).abs() < 1e-12);

        // 06:00 -> rises on horizon due East (90° within 0.5°, +X).
        let dawn =
            compute_sun(GeoTime { latitude_deg: 0.0, day_of_year: 80.0, solar_hour: 6.0, lunar_phase: 0.5 }, &cfg)
                .unwrap();
        assert!(dawn.dir.elevation_deg.abs() < 0.5, "dawn elevation = {}", dawn.dir.elevation_deg);
        assert!((dawn.dir.azimuth_deg - 90.0).abs() < 0.5, "dawn azimuth = {}", dawn.dir.azimuth_deg);
        assert!(dawn.dir.direction_to_body.x > 0.999);

        // 18:00 -> sets on horizon due West (270° within 0.5°, -X).
        let dusk =
            compute_sun(GeoTime { latitude_deg: 0.0, day_of_year: 80.0, solar_hour: 18.0, lunar_phase: 0.5 }, &cfg)
                .unwrap();
        assert!(dusk.dir.elevation_deg.abs() < 0.5, "dusk elevation = {}", dusk.dir.elevation_deg);
        assert!((dusk.dir.azimuth_deg - 270.0).abs() < 0.5, "dusk azimuth = {}", dusk.dir.azimuth_deg);
        assert!(dusk.dir.direction_to_body.x < -0.999);

        // 00:00 -> midnight nadir (-90° within 0.5°).
        let midnight =
            compute_sun(GeoTime { latitude_deg: 0.0, day_of_year: 80.0, solar_hour: 0.0, lunar_phase: 0.5 }, &cfg)
                .unwrap();
        assert!((midnight.dir.elevation_deg + 90.0).abs() < 0.5);
        assert_eq!(midnight.direct_normal_lux, 0.0);
        assert_eq!(midnight.twilight_phase, TwilightPhase::Night);
    }

    #[test]
    fn kasten_young_air_mass_table1() {
        // Kasten & Young (1989) Applied Optics 28(22), Table 1 reference values.
        let reference = [(0.0, 1.000), (30.0, 1.154), (60.0, 1.995), (80.0, 5.60), (85.0, 10.39), (90.0, 38.1)];
        for (zenith_deg, expected) in reference {
            let computed = kasten_young_air_mass(zenith_deg);
            let rel_err = (computed - expected).abs() / expected;
            assert!(
                rel_err < 0.01,
                "z={zenith_deg}°: computed={computed:.4}, expected={expected:.4}, rel_err={:.4}%",
                rel_err * 100.0
            );
        }

        // Smooth finite monotonic behavior below the horizon (no NaN or negative blow-up).
        let m90 = kasten_young_air_mass(90.0);
        let m95 = kasten_young_air_mass(95.0);
        let m110 = kasten_young_air_mass(110.0);
        assert!(m95.is_finite() && m95 > m90);
        assert!(m110.is_finite() && m110 >= m95);
    }

    #[test]
    fn golden_hour_reddening_and_smooth_illuminance() {
        let cfg = SolarConfig::default();

        // Sweep solar hour on equator equinox from 10:00 (elev ~60°) to 06:20 (elev ~5°) and past horizon.
        // At equator equinox, 1 hour = 15° of solar elevation cleanly!
        let mut prev_rb_ratio = 0.0;
        let mut prev_temp_k = f64::INFINITY;
        let mut prev_lux = f64::INFINITY;

        // 60° -> 5° in 1° steps (solar_hour from 8.0 down to 6.0 + 5/15 = 6.3333).
        for step in 0..=55 {
            let elev_target = 60.0 - f64::from(step);
            let hour = 6.0 + elev_target / 15.0;
            let sun =
                compute_sun(GeoTime { latitude_deg: 0.0, day_of_year: 80.0, solar_hour: hour, lunar_phase: 0.5 }, &cfg)
                    .unwrap();

            let rb_ratio = sun.color_linear.x / sun.color_linear.z.max(1e-9);
            assert!(
                rb_ratio > prev_rb_ratio,
                "R/B should increase monotonically as sun sets: step={step}, elev={:.2}°, prev={prev_rb_ratio:.4}, now={rb_ratio:.4}",
                sun.dir.elevation_deg
            );
            assert!(
                sun.color_temp_k < prev_temp_k,
                "CCT should decrease monotonically: step={step}, prev={prev_temp_k:.1}, now={:.1}",
                sun.color_temp_k
            );
            assert!(
                sun.direct_normal_lux < prev_lux,
                "Direct illuminance should decrease monotonically: step={step}, prev={prev_lux:.1}, now={:.1}",
                sun.direct_normal_lux
            );

            prev_rb_ratio = rb_ratio;
            prev_temp_k = sun.color_temp_k;
            prev_lux = sun.direct_normal_lux;
        }

        // Verify exact endpoints: high noon ~90-105 klux total / ~90 klux direct, 5° < 3,000 lux, below horizon == 0.
        let noon =
            compute_sun(GeoTime { latitude_deg: 0.0, day_of_year: 80.0, solar_hour: 12.0, lunar_phase: 0.5 }, &cfg)
                .unwrap();
        let elev_5 = compute_sun(
            GeoTime { latitude_deg: 0.0, day_of_year: 80.0, solar_hour: 6.0 + 5.0 / 15.0, lunar_phase: 0.5 },
            &cfg,
        )
        .unwrap();
        let below =
            compute_sun(GeoTime { latitude_deg: 0.0, day_of_year: 80.0, solar_hour: 5.8, lunar_phase: 0.5 }, &cfg)
                .unwrap();

        assert!(noon.direct_normal_lux > 85_000.0 && noon.direct_normal_lux < 115_000.0);
        assert!(elev_5.direct_normal_lux < 3_000.0 && elev_5.direct_normal_lux > 500.0);
        assert_eq!(below.direct_normal_lux, 0.0);

        // Verify zero step discontinuities across horizon crossing (+3° -> -3° in 0.1° increments).
        let mut last_total = None;
        for i in 0..=60 {
            let elev = 3.0 - 0.1 * f64::from(i);
            let hour = 6.0 + elev / 15.0;
            let sun =
                compute_sun(GeoTime { latitude_deg: 0.0, day_of_year: 80.0, solar_hour: hour, lunar_phase: 0.5 }, &cfg)
                    .unwrap();
            let total = sun.direct_normal_lux + clear_sky_ambient_lux(sun.dir.elevation_deg);
            if let Some(prev) = last_total {
                // Smooth monotonic decline with no jump > 120 lux per 0.1° step.
                assert!(total <= prev + 1e-6);
                assert!((prev - total) < 120.0, "step jump at elev={elev:.1}°: prev={prev:.2}, total={total:.2}");
            }
            last_total = Some(total);
        }
    }

    #[test]
    fn lunar_ephemeris_full_moon_and_phase_curve() {
        let cfg = SolarConfig::default();

        // Full moon at midnight (equator, equinox): high elevation, 0.15..=0.30 lux (PR #43 Plate 08).
        let full =
            compute_moon(GeoTime { latitude_deg: 0.0, day_of_year: 80.0, solar_hour: 0.0, lunar_phase: 0.5 }, &cfg)
                .unwrap();
        assert!(full.dir.elevation_deg > 85.0, "full moon midnight elevation = {}", full.dir.elevation_deg);
        assert!(
            full.direct_normal_lux >= 0.15 && full.direct_normal_lux <= 0.30,
            "full moon illuminance = {} lux (expected 0.15..=0.30)",
            full.direct_normal_lux
        );
        assert!((full.illuminated_fraction - 1.0).abs() < 1e-12);

        // First quarter moon on March equinox sits at ecliptic lon ~90° (dec ~+23.4° -> elev ~66.6° at equator),
        // while on June solstice (day 172) it sits near the autumn equinox (dec ~0° -> overhead at equator).
        let quarter_equinox =
            compute_moon(GeoTime { latitude_deg: 0.0, day_of_year: 80.0, solar_hour: 18.0, lunar_phase: 0.25 }, &cfg)
                .unwrap();
        assert!(
            (quarter_equinox.dir.elevation_deg - (90.0 - 23.44)).abs() < 1.5,
            "equinox first-quarter elevation = {}",
            quarter_equinox.dir.elevation_deg
        );

        let quarter_zenith =
            compute_moon(GeoTime { latitude_deg: 0.0, day_of_year: 172.0, solar_hour: 18.0, lunar_phase: 0.25 }, &cfg)
                .unwrap();
        assert!(
            quarter_zenith.dir.elevation_deg > 85.0,
            "solstice first-quarter elev = {}",
            quarter_zenith.dir.elevation_deg
        );
        let ratio = quarter_zenith.direct_normal_lux / full.direct_normal_lux;
        assert!(
            ratio > 0.06 && ratio < 0.14,
            "quarter/full ratio = {ratio:.4} (expected ~0.09 per Krisciunas & Schaefer)"
        );

        // New moon -> strictly 0 lux.
        let new_moon =
            compute_moon(GeoTime { latitude_deg: 0.0, day_of_year: 80.0, solar_hour: 12.0, lunar_phase: 0.0 }, &cfg)
                .unwrap();
        assert_eq!(new_moon.direct_normal_lux, 0.0);
    }

    #[test]
    fn planckian_kelvin_chromaticity_and_roundtrip() {
        // Pure Planckian blackbody at 6504 K has balanced R≈B with slight negative Duv vs CIE D65 daylight
        // (linear sRGB ≈ (1.000, 0.944, 0.994)).
        let bb6504 = kelvin_to_linear_srgb(6504.0);
        assert!((bb6504.x - 1.0).abs() < 0.01 && (bb6504.z - 0.994).abs() < 0.02);
        assert!((bb6504.y - 0.944).abs() < 0.02);

        let sunset = kelvin_to_linear_srgb(2500.0);
        assert!(sunset.x > sunset.y && sunset.y > sunset.z);

        let lightning = kelvin_to_linear_srgb(8500.0);
        assert!(lightning.z >= lightning.y && lightning.y > lightning.x);

        for temp_k in [2400.0, 3200.0, 4500.0, 6500.0, 8500.0] {
            let rgb = kelvin_to_linear_srgb(temp_k);
            let recovered = linear_srgb_to_cct_kelvin(rgb);
            let rel_err = (recovered - temp_k).abs() / temp_k;
            assert!(rel_err < 0.035, "T={temp_k}K -> rgb={rgb:?} -> recovered={recovered:.1}K");
        }
    }

    #[test]
    fn koschmieder_visibility_law_exact() {
        for threshold in [ContrastThreshold::Koschmieder2Percent, ContrastThreshold::Wmo5Percent] {
            let eps = threshold.epsilon();
            for vis_m in [50.0, 250.0, 1_500.0, 6_000.0, 45_000.0] {
                let sigma = koschmieder_extinction(vis_m, threshold).unwrap();
                let transmittance = libm::exp(-sigma * vis_m);
                assert!(
                    (transmittance - eps).abs() < 1e-12,
                    "Koschmieder law error at V={vis_m}, eps={eps}: exp(-sigma*V)={transmittance}"
                );
            }
        }
    }

    #[test]
    fn henyey_greenstein_sphere_normalization_and_anisotropy() {
        // Verify 2π ∫_{-1}^{1} P_HG(mu, g) dmu == 1.0 via midpoint quadrature.
        let n = 4_000;
        let dmu = 2.0 / f64::from(n);
        for g in [0.0, 0.40, 0.72, 0.85] {
            let mut integral = 0.0;
            for i in 0..n {
                let mu = -1.0 + (f64::from(i) + 0.5) * dmu;
                integral += henyey_greenstein_phase(mu, g).unwrap() * dmu;
            }
            let total = 2.0 * PI * integral;
            assert!((total - 1.0).abs() < 2e-4, "HG sphere integral for g={g} was {total}");
            if g > 0.0 {
                assert!(henyey_greenstein_phase(1.0, g).unwrap() > henyey_greenstein_phase(-1.0, g).unwrap());
            }
        }

        // Golden-hour clear haze has higher anisotropy g and stronger god rays than dense overcast fog.
        let fog_cfg = FogConfig::default();
        let golden_weather = Weather {
            cloud_cover: 0.20,
            rain_mm_h: 0.0,
            drying_mm_h: 0.2,
            visibility_m: 12_000.0,
            temperature_c: 16.0,
            humidity: 0.70,
        };
        let dense_overcast = Weather {
            cloud_cover: 1.0,
            rain_mm_h: 0.0,
            drying_mm_h: 0.01,
            visibility_m: 150.0,
            temperature_c: 9.0,
            humidity: 0.99,
        };
        let (_, vol_golden) = compute_fog(
            &golden_weather,
            Surface::Sea,
            6.0,
            2.0,
            0.0,
            7.0,
            DVec3::new(0.9, 0.7, 0.5),
            DVec3::new(1.0, 0.55, 0.2),
            &fog_cfg,
            None,
        )
        .unwrap();
        let (_, vol_fog) = compute_fog(
            &dense_overcast,
            Surface::Land { roughness_m: 0.03 },
            2.0,
            2.0,
            0.0,
            30.0,
            DVec3::new(0.8, 0.85, 0.9),
            DVec3::ONE,
            &fog_cfg,
            None,
        )
        .unwrap();

        assert!(vol_golden.anisotropy_g >= 0.70 && vol_golden.anisotropy_g <= 0.85);
        assert!(vol_fog.anisotropy_g >= 0.40 && vol_fog.anisotropy_g <= 0.55);
        assert!(vol_golden.anisotropy_g > vol_fog.anisotropy_g + 0.20);
        assert!(vol_golden.god_ray_strength > vol_fog.god_ray_strength + 0.30);
    }

    #[test]
    fn altitude_stratified_fog_and_smog_optical_depth() {
        let fog_cfg = FogConfig::default();
        let w = calm_clear_weather();
        let smog = SmogOverlay::dense_smoke(0.008, 10.0);

        let (fog_clean, _) = compute_fog(
            &w,
            Surface::Land { roughness_m: 0.03 },
            5.0,
            12.0,
            10.0,
            40.0,
            DVec3::ONE,
            DVec3::ONE,
            &fog_cfg,
            None,
        )
        .unwrap();
        let (fog_smog, _) = compute_fog(
            &w,
            Surface::Land { roughness_m: 0.03 },
            5.0,
            12.0,
            10.0,
            40.0,
            DVec3::ONE,
            DVec3::ONE,
            &fog_cfg,
            Some(&smog),
        )
        .unwrap();

        assert!(fog_smog.extinction_per_m > fog_clean.extinction_per_m);
        assert!(fog_smog.single_scattering_albedo < fog_clean.single_scattering_albedo);
        assert!(fog_smog.effective_visibility_m < fog_clean.effective_visibility_m);

        // Verify altitude stratification matches exact exponential law.
        let y_test = 70.0;
        let expected_clean =
            fog_clean.weather_extinction_per_m * libm::exp(-(y_test - fog_clean.base_y_m) / fog_clean.scale_height_m);
        assert!((fog_clean.extinction_at_y(y_test) - expected_clean).abs() < 1e-12);

        // Verify analytical optical_depth_between against fine numerical quadrature for 4 ray geometries.
        let rays = [
            (DVec3::new(0.0, 20.0, 0.0), DVec3::new(500.0, 20.0, 0.0)), // horizontal above base
            (DVec3::new(0.0, 15.0, 0.0), DVec3::new(300.0, 140.0, 100.0)), // ascending
            (DVec3::new(0.0, 120.0, 0.0), DVec3::new(200.0, 12.0, -50.0)), // descending
            (DVec3::new(0.0, -5.0, 0.0), DVec3::new(150.0, 80.0, 40.0)), // crossing base_y = 10
        ];
        for (p0, p1) in rays {
            let analytical = fog_smog.optical_depth_between(p0, p1);
            let steps = 4_000;
            let len = (p1 - p0).length();
            let ds = len / f64::from(steps);
            let mut numerical = 0.0;
            for i in 0..steps {
                let t = (f64::from(i) + 0.5) / f64::from(steps);
                let y = p0.y + (p1.y - p0.y) * t;
                numerical += fog_smog.extinction_at_y(y) * ds;
            }
            assert!(
                (analytical - numerical).abs() < 1e-6,
                "ray {p0:?}->{p1:?}: analytical={analytical:.8}, numerical={numerical:.8}"
            );
        }
    }

    #[test]
    fn acoustic_thunder_speed_and_delay_textbook() {
        // At 20 °C: c = 331.3 * sqrt(1 + 20/273.15) = 343.2146 m/s; 3,432 m -> 10.00 s (< 0.1%).
        let c20 = speed_of_sound_m_s(20.0).unwrap();
        assert!((c20 - 343.2146).abs() < 0.01);
        let delay = thunder_delay_s(3_432.0, 20.0).unwrap();
        let rel_err = (delay - 10.0).abs() / 10.0;
        assert!(rel_err < 1e-3, "thunder delay at 20°C over 3432 m was {delay:.5} s");

        // At 0 °C: exact 331.3 m/s.
        assert!((speed_of_sound_m_s(0.0).unwrap() - 331.3).abs() < 1e-12);
        // Warmer air conducts sound strictly faster -> shorter delay.
        assert!(thunder_delay_s(3_432.0, 30.0).unwrap() < thunder_delay_s(3_432.0, 0.0).unwrap());
    }

    #[test]
    fn storm_lightning_multi_stroke_and_calm_silence() {
        let spec = StormSpec::default();

        // 1. Calm clear skies -> strictly zero strikes across 10 simulated minutes.
        let mut calm_field = LightningField::new(spec).unwrap();
        let calm = calm_clear_weather();
        for _ in 0..600 {
            let state = calm_field.step(1.0, &calm, DVec3::new(0.0, 2.0, 0.0), 0.0).unwrap();
            assert_eq!(state.flash_rate_per_min, 0.0);
            assert!(state.new_strikes.is_empty());
            assert!(state.arriving_thunder.is_empty());
            assert_eq!(state.illuminance_lux, 0.0);
        }

        // 2. Active thunderstorm -> realistic multi-stroke flashes and delayed acoustic thunder.
        let mut storm_field = LightningField::new(spec).unwrap();
        let storm = storm_weather();
        let mut total_strikes = 0usize;
        let mut multi_stroke_seen = false;
        let mut total_thunders = 0usize;
        let mut peak_flash_lux = 0.0_f64;

        // Step at 10 ms resolution over 180 s (3 minutes) so we resolve 30-180 ms flicker envelopes.
        let dt = 0.01;
        for _ in 0..18_000 {
            let state = storm_field.step(dt, &storm, DVec3::new(0.0, 2.0, 0.0), 0.0).unwrap();
            peak_flash_lux = peak_flash_lux.max(state.illuminance_lux);
            for ev in &state.new_strikes {
                total_strikes += 1;
                assert!((1..=4).contains(&ev.stroke_count));
                assert!(ev.duration_s >= 0.030 && ev.duration_s <= 0.180);
                assert!(ev.color_linear.z > ev.color_linear.x, "lightning should be cool blue-white");
                if ev.stroke_count >= 2 {
                    multi_stroke_seen = true;
                }
                let expected_delay = thunder_delay_s(ev.distance_m, storm.temperature_c).unwrap();
                assert!((ev.thunder_delay_s - expected_delay).abs() < 1e-12);
            }
            total_thunders += state.arriving_thunder.len();
        }

        assert!(total_strikes >= 5, "expected storm strikes over 3 min, got {total_strikes}");
        assert!(multi_stroke_seen, "expected at least one multi-stroke return flash");
        assert!(total_thunders >= 3, "expected arriving thunderclaps, got {total_thunders}");
        assert!(peak_flash_lux > 5.0, "expected visible transient flash lux spike, got {peak_flash_lux}");
    }

    #[test]
    fn lekner_dorf_wet_darkening_and_material_contrast() {
        let oak = SurfaceWetnessSpec::weathered_oak();
        let stone = SurfaceWetnessSpec::porous_stone();
        let hull = SurfaceWetnessSpec::painted_surface();

        let dry_albedo = DVec3::new(0.36, 0.27, 0.18);
        let dry_rough = 0.78;

        // Monotonic darkening and roughness drop from w = 0.0 to w = 1.0.
        let mut prev_luma = f64::INFINITY;
        let mut prev_rough = f64::INFINITY;
        let mut prev_coat = -1.0;

        for i in 0..=10 {
            let w = 0.1 * f64::from(i);
            let resp = evaluate_wet_surface(dry_albedo, dry_rough, 0.0, w, &oak).unwrap();
            assert!(
                resp.albedo_linear.x.is_finite()
                    && resp.albedo_linear.y.is_finite()
                    && resp.albedo_linear.z.is_finite()
            );
            assert!(resp.albedo_linear.x >= 0.0 && resp.albedo_linear.y >= 0.0 && resp.albedo_linear.z >= 0.0);
            if w > 0.0 {
                assert!(resp.albedo_linear.x < dry_albedo.x);
                assert!(resp.albedo_linear.y < dry_albedo.y);
                assert!(resp.albedo_linear.z < dry_albedo.z);
            } else {
                assert_eq!(resp.albedo_linear, dry_albedo);
            }
            assert!(resp.luma_ratio <= prev_luma);
            assert!(resp.roughness <= prev_rough);
            assert!(resp.clearcoat >= prev_coat);
            prev_luma = resp.luma_ratio;
            prev_rough = resp.roughness;
            prev_coat = resp.clearcoat;
        }

        // Soaked oak & stone darken realistically by ~35-55%, while painted hull darkens much less.
        let soaked_oak = evaluate_wet_surface(dry_albedo, dry_rough, 0.0, 1.0, &oak).unwrap();
        let soaked_stone = evaluate_wet_surface(dry_albedo, dry_rough, 0.0, 1.0, &stone).unwrap();
        let soaked_hull = evaluate_wet_surface(dry_albedo, dry_rough, 0.0, 1.0, &hull).unwrap();

        assert!(
            soaked_oak.luma_ratio >= 0.42 && soaked_oak.luma_ratio <= 0.65,
            "oak luma_ratio={}",
            soaked_oak.luma_ratio
        );
        assert!(
            soaked_stone.luma_ratio >= 0.38 && soaked_stone.luma_ratio <= 0.62,
            "stone luma_ratio={}",
            soaked_stone.luma_ratio
        );
        assert!(soaked_hull.luma_ratio > soaked_oak.luma_ratio + 0.25);
        assert!(soaked_oak.roughness >= 0.05 && soaked_oak.roughness <= 0.12);
        assert!(soaked_stone.clearcoat >= 0.80);

        // Zero and one boundary albedos never produce NaN or negative values.
        let black = evaluate_wet_surface(DVec3::ZERO, 0.5, 0.0, 1.0, &oak).unwrap();
        assert_eq!(black.albedo_linear, DVec3::ZERO);
        let white = evaluate_wet_surface(DVec3::ONE, 0.5, 0.0, 1.0, &oak).unwrap();
        assert_eq!(white.albedo_linear, DVec3::ONE);
    }

    #[test]
    fn wet_to_dry_recovery_under_eng_env() {
        let mut state = SurfaceWetnessState::new(SurfaceWetnessSpec::weathered_oak()).unwrap();
        assert_eq!(state.wetness(), 0.0);

        // 1. Soak in heavy rain using eng-env storm preset.
        let storm_env = Environment::new(Climate::preset("storm").unwrap(), 42).unwrap();
        let storm_moment = storm_env.at(0.0);
        let storm_w = storm_moment.weather(DVec3::new(0.0, 2.0, 0.0), 0.0);
        for _ in 0..60 {
            state.step(60.0, &storm_w, 1_000.0, 0.0, 1.0).unwrap();
        }
        assert!(state.wetness() > 0.95, "expected soaked oak after 1 h storm, got {}", state.wetness());

        // 2. Dry out under eng-env breeze preset + sunny daylight.
        let dry_env = Environment::new(Climate::preset("breeze").unwrap(), 42).unwrap();
        let dry_moment = dry_env.at(0.0);
        let dry_w = dry_moment.weather(DVec3::new(0.0, 2.0, 0.0), 0.0);
        assert_eq!(dry_w.rain_mm_h, 0.0);
        assert!(dry_w.drying_mm_h > 0.0);

        for _ in 0..360 {
            state.step(60.0, &dry_w, 75_000.0, 0.0, 1.0).unwrap();
        }
        assert_eq!(state.wetness(), 0.0, "expected full dry recovery to 0.0");
        let resp = state.evaluate(DVec3::new(0.35, 0.25, 0.15), 0.80, 0.0).unwrap();
        assert_eq!(resp.albedo_linear, DVec3::new(0.35, 0.25, 0.15));
        assert_eq!(resp.roughness, 0.80);
    }

    #[test]
    fn sea_vs_land_spray_contrast() {
        let cfg = FogConfig::default();
        let gale_weather = Weather {
            cloud_cover: 0.85,
            rain_mm_h: 2.0,
            drying_mm_h: 0.2,
            visibility_m: 12_000.0,
            temperature_c: 12.0,
            humidity: 0.88,
        };
        let (sea_fog, _) =
            compute_fog(&gale_weather, Surface::Sea, 24.0, 3.0, 0.0, 25.0, DVec3::ONE, DVec3::ONE, &cfg, None).unwrap();
        let (land_fog, _) = compute_fog(
            &gale_weather,
            Surface::Land { roughness_m: 0.03 },
            24.0,
            3.0,
            0.0,
            25.0,
            DVec3::ONE,
            DVec3::ONE,
            &cfg,
            None,
        )
        .unwrap();

        assert!(sea_fog.sea_spray_extinction_per_m > 0.0);
        assert_eq!(land_fog.sea_spray_extinction_per_m, 0.0);
        assert!(sea_fog.extinction_per_m > land_fog.extinction_per_m);

        assert!(sea_spray_wetting_mm_h(Surface::Sea, 24.0, 2.0) > 1.0);
        assert_eq!(sea_spray_wetting_mm_h(Surface::Land { roughness_m: 0.03 }, 24.0, 2.0), 0.0);
    }

    #[test]
    fn continuous_sweep_all_ten_regimes_land_and_sea() {
        let cfg = OpticsConfig::default();
        let pos = DVec3::new(0.0, 4.0, 0.0);

        let make_env = |surface: Surface, cond: Conditions| {
            Environment::new(Climate { surface, changes: Changes::default(), timeline: vec![cond] }, 7).unwrap()
        };

        let clear_cond = Conditions {
            hour: 0.0,
            wind_speed_10m: 5.0,
            wind_heading_deg: 45.0,
            gustiness: 1.0,
            cloud_cover: 0.10,
            rain_mm_h: 0.0,
            clear_visibility_m: 40_000.0,
            temperature_c: 20.0,
            humidity: 0.55,
        };
        let overcast_cond = Conditions { cloud_cover: 0.98, clear_visibility_m: 12_000.0, ..clear_cond };
        let drizzle_cond = Conditions { cloud_cover: 0.96, rain_mm_h: 1.8, clear_visibility_m: 8_000.0, ..clear_cond };
        let dense_fog_cond = Conditions {
            cloud_cover: 1.0,
            rain_mm_h: 0.0,
            clear_visibility_m: 120.0,
            humidity: 0.99,
            wind_speed_10m: 2.0,
            ..clear_cond
        };
        let sea_spray_cond = Conditions {
            wind_speed_10m: 24.0,
            cloud_cover: 0.85,
            rain_mm_h: 4.0,
            clear_visibility_m: 9_000.0,
            humidity: 0.92,
            ..clear_cond
        };
        let thunder_cond = Conditions {
            wind_speed_10m: 26.0,
            cloud_cover: 1.0,
            rain_mm_h: 18.0,
            clear_visibility_m: 4_000.0,
            humidity: 0.96,
            ..clear_cond
        };

        let sea_clear = make_env(Surface::Sea, clear_cond);
        let land_overcast = make_env(Surface::Land { roughness_m: 0.03 }, overcast_cond);
        let land_drizzle = make_env(Surface::Land { roughness_m: 0.1 }, drizzle_cond);
        let land_fog = make_env(Surface::Land { roughness_m: 0.03 }, dense_fog_cond);
        let sea_spray = make_env(Surface::Sea, sea_spray_cond);
        let sea_thunder = make_env(Surface::Sea, thunder_cond);

        let eval = |env: &Environment, surface: Surface, hour: f64| {
            let gt = GeoTime { latitude_deg: 36.0, day_of_year: 140.0, solar_hour: hour, lunar_phase: 0.5 };
            evaluate_frame(&cfg, gt, &env.at(0.0), surface, pos, 0.0, None, None, None).unwrap()
        };

        // All 10 PR #43 look-dev regimes evaluated continuously from eng-env:
        let noon = eval(&sea_clear, Surface::Sea, 12.0);
        let morning = eval(&sea_clear, Surface::Sea, 8.0);
        let golden = eval(&sea_clear, Surface::Sea, 18.4);
        let twilight = eval(&sea_clear, Surface::Sea, 19.35);
        let moonlit = eval(&sea_clear, Surface::Sea, 0.0);
        let overcast = eval(&land_overcast, Surface::Land { roughness_m: 0.03 }, 12.0);
        let drizzle = eval(&land_drizzle, Surface::Land { roughness_m: 0.1 }, 13.0);
        let dense_fog = eval(&land_fog, Surface::Land { roughness_m: 0.03 }, 10.0);
        let spray = eval(&sea_spray, Surface::Sea, 14.0);
        let thunder = eval(&sea_thunder, Surface::Sea, 15.0);

        for frame in [noon, morning, golden, twilight, moonlit, overcast, drizzle, dense_fog, spray, thunder] {
            assert!((frame.sun_dir.length() - 1.0).abs() < 1e-12);
            assert!((frame.moon_dir.length() - 1.0).abs() < 1e-12);
            assert!(frame.exposure_ev100.is_finite());
            assert!(frame.fog.extinction_per_m.is_finite() && frame.fog.extinction_per_m > 0.0);
            assert!(frame.volumetric.anisotropy_g >= 0.40 && frame.volumetric.anisotropy_g <= 0.85);
        }

        // Physical ordering across regimes.
        assert!(noon.exposure_ev100 > morning.exposure_ev100);
        assert!(morning.exposure_ev100 > golden.exposure_ev100);
        assert!(golden.exposure_ev100 > twilight.exposure_ev100);
        assert!(twilight.exposure_ev100 > moonlit.exposure_ev100);

        assert!(noon.sun_illuminance_lux > overcast.sun_illuminance_lux * 10.0);
        assert!(overcast.ambient_lux > 2_000.0);
        assert!(drizzle.rain_mm_h > 1.0);
        assert!(dense_fog.fog.extinction_per_m > noon.fog.extinction_per_m * 100.0);
        assert!(spray.fog.sea_spray_extinction_per_m > 0.0);
        assert!(moonlit.moon_illuminance_lux > 0.10 && moonlit.sun_illuminance_lux == 0.0);
        assert!(thunder.ambient_lux < overcast.ambient_lux);
    }

    #[test]
    fn ron_roundtrip_and_invalid_input_rejection() {
        let cfg = OpticsConfig::default();
        let text = cfg.to_ron().unwrap();
        let parsed = OpticsConfig::from_ron(&text).unwrap();
        assert_eq!(cfg, parsed);

        let gt = GeoTime { latitude_deg: 51.5, day_of_year: 172.0, solar_hour: 19.25, lunar_phase: 0.42 };
        assert_eq!(GeoTime::from_ron(&gt.to_ron().unwrap()).unwrap(), gt);

        // Invalid NaN / Inf / out-of-range inputs are cleanly rejected.
        assert!(matches!(GeoTime { latitude_deg: f64::NAN, ..gt }.validate(), Err(OpticsError::NonFinite { .. })));
        assert!(matches!(GeoTime { latitude_deg: 95.0, ..gt }.validate(), Err(OpticsError::OutOfRange { .. })));
        assert!(matches!(
            koschmieder_extinction(-10.0, ContrastThreshold::Koschmieder2Percent),
            Err(OpticsError::NotPositive { .. })
        ));
        assert!(matches!(
            koschmieder_extinction(f64::INFINITY, ContrastThreshold::Wmo5Percent),
            Err(OpticsError::NonFinite { .. })
        ));
        assert!(matches!(
            StormSpec { min_distance_m: 5000.0, max_distance_m: 1000.0, ..StormSpec::default() }.validate(),
            Err(OpticsError::InvalidConfig(_))
        ));
        assert!(matches!(
            evaluate_wet_surface(DVec3::new(1.2, 0.5, 0.5), 0.5, 0.0, 0.5, &SurfaceWetnessSpec::default()),
            Err(OpticsError::OutOfRange { .. })
        ));
        // Unknown RON field rejected by deny_unknown_fields.
        assert!(matches!(OpticsConfig::from_ron("(bogus_field: 123)"), Err(OpticsError::ParseRon(_))));
    }

    #[test]
    fn bit_exact_determinism() {
        let run_trajectory = || {
            let climate = Climate::preset("passing-front").unwrap();
            let surface = climate.surface;
            let env = Environment::new(climate, 0x1234_5678).unwrap();
            let cfg = OpticsConfig::default();
            let mut session = OpticsSession::new(cfg).unwrap();
            let start = GeoTime { latitude_deg: 48.0, day_of_year: 110.0, solar_hour: 14.0, lunar_phase: 0.5 };
            let pos = DVec3::new(120.0, 3.5, -45.0);
            let mut bits = Vec::new();

            for step in 0..240 {
                let dt = 30.0; // 2 hours total across front passage
                let sim_t = f64::from(step) * dt;
                let gt = start.advance_hours(sim_t / 3600.0).unwrap();
                let moment = env.at(sim_t);
                let (frame, lightning) =
                    session.step(dt, gt, &moment, surface, pos, 0.0, DVec3::new(0.32, 0.23, 0.14), 0.75, None).unwrap();

                bits.push(frame.sun_dir.x.to_bits());
                bits.push(frame.sun_dir.y.to_bits());
                bits.push(frame.sun_dir.z.to_bits());
                bits.push(frame.sun_illuminance_lux.to_bits());
                bits.push(frame.sun_color_linear.x.to_bits());
                bits.push(frame.sun_color_linear.z.to_bits());
                bits.push(frame.moon_illuminance_lux.to_bits());
                bits.push(frame.ambient_lux.to_bits());
                bits.push(frame.fog.extinction_per_m.to_bits());
                bits.push(frame.volumetric.anisotropy_g.to_bits());
                bits.push(frame.exposure_ev100.to_bits());
                bits.push(frame.lightning_lux.to_bits());
                let wet = frame.surface_wetness.unwrap();
                bits.push(wet.wetness.to_bits());
                bits.push(wet.albedo_linear.x.to_bits());
                bits.push(wet.roughness.to_bits());
                bits.push(lightning.flash_rate_per_min.to_bits());
            }
            bits
        };

        let a = run_trajectory();
        let b = run_trajectory();
        assert_eq!(a, b, "trajectory must be bit-exact deterministic");
    }
}
