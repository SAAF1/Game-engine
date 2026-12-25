use eng_env::{Surface, Weather};
use eng_optics::{
    ContrastThreshold, FogConfig, GeoTime, LightningField, LightningState, OpticsConfig, SmogOverlay, SolarConfig,
    StormSpec, StrokePulse, SurfaceWetnessSpec, SurfaceWetnessState, WetMaterialResponse, clear_sky_ambient_color,
    clear_sky_ambient_lux, compute_fog, compute_sun, evaluate_frame_from_weather, kasten_young_air_mass,
    kelvin_to_linear_srgb, linear_srgb_to_cct_kelvin, sea_spray_wetting_mm_h,
};
use glam::DVec3;
use std::fs;
use std::path::Path;

fn storm_weather(vis_m: f64) -> Weather {
    Weather {
        cloud_cover: 1.0,
        rain_mm_h: 20.0,
        drying_mm_h: 0.0,
        visibility_m: vis_m,
        temperature_c: 15.0,
        humidity: 0.98,
    }
}

#[test]
fn deep_red_sunset_cct_must_decrease_monotonically_without_mccamy_reversal() {
    // At high turbidity (valid T_v = 12.0), solar beam reddens continuously toward the horizon.
    // McCamy's cubic polynomial reverses slope below n = -1.279, making pure red hotter than orange!
    let orange = DVec3::new(1.0, 0.14, 0.005);
    let deep_red = DVec3::new(1.0, 0.02, 0.0005);
    let pure_red = DVec3::new(1.0, 0.0, 0.0);

    let t_orange = linear_srgb_to_cct_kelvin(orange);
    let t_deep = linear_srgb_to_cct_kelvin(deep_red);
    let t_pure = linear_srgb_to_cct_kelvin(pure_red);
    assert!(
        t_pure <= t_deep && t_deep <= t_orange,
        "redder chromaticities must have lower/equal CCT: orange={t_orange:.1}K, deep_red={t_deep:.1}K, pure_red={t_pure:.1}K"
    );

    // Also verify monotonic CCT drop along sunset at max valid Linke turbidity (12.0).
    let hazy = SolarConfig { linke_turbidity: 12.0, ..SolarConfig::default() };
    let mut prev_cct = f64::INFINITY;
    for step in 0..=20 {
        let elev_deg = 20.0 - f64::from(step);
        let gt = GeoTime { latitude_deg: 0.0, day_of_year: 80.0, solar_hour: 6.0 + elev_deg / 15.0, lunar_phase: 0.5 };
        let sun = compute_sun(gt, &hazy).unwrap();
        assert!(
            sun.color_temp_k <= prev_cct + 1e-6,
            "hazy sunset CCT reversed upward at elev={elev_deg}°: prev={prev_cct:.1}K, now={:.1}K",
            sun.color_temp_k
        );
        prev_cct = sun.color_temp_k;
    }
}

#[test]
fn geo_time_advance_hours_must_always_yield_valid_time_or_error() {
    let start = GeoTime::default();
    // Large finite delta_hours causes ULP wrap error in `total - floor(total/24)*24`, producing invalid GeoTime.
    for delta in [1e308, -1e308, 1.37e20, -1.37e20, -1e-17] {
        if let Ok(next) = start.advance_hours(delta) {
            assert!(
                next.validate().is_ok(),
                "advance_hours({delta:e}) returned invalid GeoTime {next:?}: {:?}",
                next.validate()
            );
        }
    }
}

#[test]
fn solar_utility_functions_must_never_emit_nan_or_fold_above_zenith() {
    let rgb_nan = kelvin_to_linear_srgb(f64::NAN);
    assert!(rgb_nan.is_finite(), "kelvin_to_linear_srgb(NaN) produced {rgb_nan:?}");

    let cct_inf = linear_srgb_to_cct_kelvin(DVec3::new(f64::INFINITY, 1.0, 1.0));
    assert!(cct_inf.is_finite(), "linear_srgb_to_cct_kelvin(INF) produced {cct_inf}");

    let lux_nan = clear_sky_ambient_lux(f64::NAN);
    assert!(lux_nan.is_finite() && lux_nan >= 0.0, "clear_sky_ambient_lux(NaN) produced {lux_nan}");

    // Elevations above 90° must clamp to zenith, never wrap sin(alt) downward.
    assert!(
        (clear_sky_ambient_lux(120.0) - clear_sky_ambient_lux(90.0)).abs() < 1e-9,
        "clear_sky_ambient_lux(120°) folded downward: {} vs zenith {}",
        clear_sky_ambient_lux(120.0),
        clear_sky_ambient_lux(90.0)
    );

    let col_nan = clear_sky_ambient_color(f64::NAN);
    assert!(col_nan.is_finite(), "clear_sky_ambient_color(NaN) produced {col_nan:?}");

    let m_nan = kasten_young_air_mass(f64::NAN);
    assert!(m_nan.is_finite() && m_nan >= 1.0, "kasten_young_air_mass(NaN) produced {m_nan}");
}

#[test]
fn fog_optical_depth_and_transmittance_extreme_altitude_and_cancellation() {
    let cfg = FogConfig { scale_height_m: 20_000.0, ..FogConfig::default() };
    let w = Weather {
        cloud_cover: 0.2,
        rain_mm_h: 0.0,
        drying_mm_h: 0.1,
        visibility_m: 10_000.0,
        temperature_c: 15.0,
        humidity: 0.5,
    };
    let (fog, _) = compute_fog(&w, Surface::Sea, 5.0, 2.0, 0.0, 30.0, DVec3::ONE, DVec3::ONE, &cfg, None).unwrap();

    // 1. High-altitude huge horizontal segment: dist=INF * exp(-h/H)=0 must NOT produce NaN transmittance!
    let (fog_low_h, _) =
        compute_fog(&w, Surface::Sea, 5.0, 2.0, 0.0, 30.0, DVec3::ONE, DVec3::ONE, &FogConfig::default(), None)
            .unwrap();
    let t_extreme = fog_low_h.transmittance_between(DVec3::new(0.0, 100_000.0, 0.0), DVec3::new(1e200, 100_000.0, 0.0));
    assert!(
        t_extreme.is_finite() && (0.0..=1.0).contains(&t_extreme),
        "high-altitude extreme ray produced invalid Beer-Lambert transmittance: {t_extreme}"
    );

    // 2. Near-horizontal ray with huge scale_height_m (20 km) and dy = 2e-7 m must avoid exp-exp cancellation.
    let p0 = DVec3::new(0.0, 50.0, 0.0);
    let p1 = DVec3::new(1_000.0, 50.0 + 2e-7, 0.0);
    let tau = fog.optical_depth_between(p0, p1);
    let expected = fog.extinction_at_y(50.0) * 1_000.0;
    let rel_err = (tau - expected).abs() / expected;
    assert!(
        rel_err < 1e-8,
        "near-horizontal fog integral suffered catastrophic cancellation: tau={tau:.12}, expected={expected:.12}, rel_err={rel_err:.3e}"
    );

    // 3. NaN altitude query must never emit NaN.
    assert!(fog_low_h.extinction_at_y(f64::NAN).is_finite());
}

#[test]
fn fog_respects_configured_small_scale_height_smog_anisotropy_and_validates_colors() {
    let w = Weather {
        cloud_cover: 0.1,
        rain_mm_h: 0.0,
        drying_mm_h: 0.2,
        visibility_m: 30_000.0,
        temperature_c: 18.0,
        humidity: 0.5,
    };

    // 1. Valid 5 m ground-hugging radiation mist must NOT be inflated to 15 m!
    let shallow_cfg = FogConfig { scale_height_m: 5.0, ..FogConfig::default() };
    let (fog_shallow, _) = compute_fog(
        &w,
        Surface::Land { roughness_m: 0.03 },
        1.0,
        2.0,
        0.0,
        20.0,
        DVec3::ONE,
        DVec3::ONE,
        &shallow_cfg,
        None,
    )
    .unwrap();
    assert!(
        fog_shallow.scale_height_m <= 5.0 + 1e-12,
        "configured 5.0 m scale height was inflated to {} m",
        fog_shallow.scale_height_m
    );

    // 2. Valid back-scattering/isotropic ash smog (g = -0.15) dominating clean air must NOT be clamped up to 0.40!
    let ash = SmogOverlay {
        extinction_per_m: 1.5,
        single_scattering_albedo: 0.7,
        anisotropy_g: -0.15,
        base_y_m: 0.0,
        scale_height_m: 40.0,
        tint_linear: DVec3::new(0.4, 0.4, 0.4),
    };
    let (_, vol_ash) = compute_fog(
        &w,
        Surface::Land { roughness_m: 0.03 },
        1.0,
        2.0,
        0.0,
        20.0,
        DVec3::ONE,
        DVec3::ONE,
        &FogConfig::default(),
        Some(&ash),
    )
    .unwrap();
    assert!(
        vol_ash.anisotropy_g < 0.0,
        "dominant back-scattering smog (g=-0.15) was clamped to {}",
        vol_ash.anisotropy_g
    );

    // 3. Invalid NaN / negative sky or sun color must be rejected cleanly by compute_fog.
    assert!(
        compute_fog(&w, Surface::Sea, 5.0, 2.0, 0.0, 20.0, DVec3::NAN, DVec3::ONE, &FogConfig::default(), None)
            .is_err(),
        "compute_fog accepted NaN ambient_sky_color"
    );
    assert!(
        compute_fog(&w, Surface::Sea, 5.0, 2.0, 0.0, 20.0, DVec3::ONE, DVec3::NEG_ONE, &FogConfig::default(), None)
            .is_err(),
        "compute_fog accepted negative sun_color_linear"
    );
}

#[test]
fn fog_base_extinction_matches_stratified_extinction_at_base_y_with_offset_smog() {
    let w = Weather {
        cloud_cover: 0.3,
        rain_mm_h: 0.0,
        drying_mm_h: 0.1,
        visibility_m: 20_000.0,
        temperature_c: 15.0,
        humidity: 0.6,
    };
    // Valley smoke centered at y = 0 m (scale height 35 m), while observer's hilltop base_y = 200 m.
    let valley_smog = SmogOverlay {
        extinction_per_m: 0.10,
        single_scattering_albedo: 0.6,
        anisotropy_g: 0.5,
        base_y_m: 0.0,
        scale_height_m: 35.0,
        tint_linear: DVec3::splat(0.5),
    };
    let (fog, _) = compute_fog(
        &w,
        Surface::Land { roughness_m: 0.03 },
        3.0,
        202.0,
        200.0,
        30.0,
        DVec3::ONE,
        DVec3::ONE,
        &FogConfig::default(),
        Some(&valley_smog),
    )
    .unwrap();

    let at_base = fog.extinction_at_y(fog.base_y_m);
    assert!(
        (fog.extinction_per_m - at_base).abs() <= 1e-12 * at_base.max(1.0),
        "fog.extinction_per_m ({:.6}) disagrees with extinction_at_y(base_y_m) ({at_base:.6})",
        fog.extinction_per_m
    );
}

#[test]
fn lightning_large_step_must_not_cause_runaway_backlog_storm() {
    let spec = StormSpec {
        seed: 7,
        instability: 1.0,
        min_cloud_cover: 0.5,
        min_rain_mm_h: 0.0,
        max_flashes_per_min: 60.0,
        ..StormSpec::default()
    };
    let mut field = LightningField::new(spec).unwrap();
    let storm = storm_weather(2_000.0);

    // One valid max-length step (3600 s at 1 Hz = 3600 expected events, capped at 32 spawns).
    let _ = field.step(3600.0, &storm, DVec3::ZERO, 0.0).unwrap();

    // Immediately follow with a tiny 10 ms step: physically at 1 Hz, expected strikes in 10 ms is 0.01 (never 32!).
    let next = field.step(0.01, &storm, DVec3::ZERO, 0.0).unwrap();
    assert!(
        next.new_strikes.len() <= 2,
        "stale hazard backlog caused runaway lightning explosion ({} bolts in 10 ms!)",
        next.new_strikes.len()
    );
}

#[test]
fn distant_lightning_in_dense_fog_must_attenuate_toward_zero_not_fabricate_5_lux() {
    let spec = StormSpec {
        seed: 99,
        instability: 1.0,
        min_cloud_cover: 0.5,
        min_rain_mm_h: 0.0,
        max_flashes_per_min: 60.0,
        min_distance_m: 25_000.0,
        max_distance_m: 30_000.0,
        ..StormSpec::default()
    };
    let mut field = LightningField::new(spec).unwrap();
    // Dense 50 m fog: optical depth over 25 km is ~1,956 -> transmittance exp(-685) == 0!
    let dense_fog_storm = storm_weather(50.0);

    let mut seen = false;
    for _ in 0..30 {
        let state = field.step(1.0, &dense_fog_storm, DVec3::ZERO, 0.0).unwrap();
        for ev in &state.new_strikes {
            seen = true;
            assert!(
                ev.peak_illuminance_lux < 1e-3,
                "25 km lightning through 50 m fog fabricated {:.2} lux out of zero photons",
                ev.peak_illuminance_lux
            );
        }
    }
    assert!(seen, "expected at least one spawned bolt");
}

#[test]
fn stroke_pulse_and_flash_rate_must_be_safe_on_nan_and_non_positive_params() {
    let good = StrokePulse { offset_s: 0.0, amplitude: 1.0, rise_s: 0.003, decay_s: 0.02 };
    let val_nan = good.evaluate(f64::NAN);
    assert!(val_nan.is_finite() && val_nan == 0.0, "StrokePulse::evaluate(NaN) returned {val_nan}");

    let bad_rise = StrokePulse { offset_s: 0.0, amplitude: 1.0, rise_s: -0.003, decay_s: 0.02 };
    let v1 = bad_rise.evaluate(0.005);
    assert!(v1.is_finite() && (0.0..=1.0).contains(&v1), "negative rise_s returned {v1}");

    let neg_amp = StrokePulse { offset_s: 0.0, amplitude: -1.0, rise_s: 0.003, decay_s: 0.02 };
    let v2 = neg_amp.evaluate(0.005);
    assert!(v2.is_finite() && v2 >= 0.0, "negative amplitude returned {v2}");

    let field = LightningField::new(StormSpec::default()).unwrap();
    let nan_weather = Weather { cloud_cover: f64::NAN, ..storm_weather(1_000.0) };
    let rate = field.flash_rate_per_min(&nan_weather);
    assert!(rate.is_finite() && rate == 0.0, "flash_rate_per_min returned {rate} for NaN cloud_cover");
}

#[test]
fn wetness_pure_gravity_drainage_must_not_overshoot_pore_saturation_on_large_dt() {
    let spec = SurfaceWetnessSpec::weathered_oak();
    // Zero rain, zero evaporation, zero sun, zero spray -> ONLY gravity drainage above w = 0.65!
    let zero_evap = Weather {
        cloud_cover: 1.0,
        rain_mm_h: 0.0,
        drying_mm_h: 0.0,
        visibility_m: 10_000.0,
        temperature_c: 10.0,
        humidity: 1.0,
    };

    let mut fine = SurfaceWetnessState::with_initial_wetness(spec, 1.0).unwrap();
    for _ in 0..720 {
        fine.step(10.0, &zero_evap, 0.0, 0.0, 1.0).unwrap();
    }
    let mut coarse = SurfaceWetnessState::with_initial_wetness(spec, 1.0).unwrap();
    coarse.step(7_200.0, &zero_evap, 0.0, 0.0, 1.0).unwrap();

    assert!(
        coarse.wetness() >= 0.65 - 1e-9,
        "pure gravity drainage with zero evaporation overshot 0.65 pore floor to {:.4}",
        coarse.wetness()
    );
    assert!(
        (coarse.wetness() - fine.wetness()).abs() < 1e-3,
        "coarse 7200 s step ({:.4}) diverged from fine 10 s steps ({:.4})",
        coarse.wetness(),
        fine.wetness()
    );
}

#[test]
fn sea_spray_wetting_must_be_finite_on_non_finite_inputs() {
    let inf_inf = sea_spray_wetting_mm_h(Surface::Sea, f64::INFINITY, f64::INFINITY);
    assert!(inf_inf.is_finite() && inf_inf >= 0.0, "sea_spray_wetting_mm_h(INF, INF) returned {inf_inf}");
    let inf_low = sea_spray_wetting_mm_h(Surface::Sea, f64::INFINITY, 2.0);
    assert!(inf_low.is_finite() && inf_low >= 0.0, "sea_spray_wetting_mm_h(INF, 2.0) returned {inf_low}");
}

#[test]
fn evaluate_frame_must_reject_invalid_lightning_and_wetness_inputs() {
    let cfg = OpticsConfig::default();
    let gt = GeoTime::default();
    let w = Weather {
        cloud_cover: 0.2,
        rain_mm_h: 0.0,
        drying_mm_h: 0.2,
        visibility_m: 20_000.0,
        temperature_c: 20.0,
        humidity: 0.5,
    };

    let bad_lightning =
        LightningState { illuminance_lux: f64::NAN, active_flash_intensity: f64::NAN, ..LightningState::default() };
    assert!(
        evaluate_frame_from_weather(&cfg, gt, &w, Surface::Sea, 5.0, 2.0, 0.0, Some(&bad_lightning), None, None)
            .is_err(),
        "evaluate_frame_from_weather accepted NaN LightningState"
    );

    let bad_wet = WetMaterialResponse {
        wetness: f64::NAN,
        albedo_linear: DVec3::splat(0.5),
        roughness: 0.5,
        clearcoat: 0.0,
        clearcoat_roughness: 0.05,
        water_f0: 0.02,
        luma_ratio: 1.0,
    };
    assert!(
        evaluate_frame_from_weather(&cfg, gt, &w, Surface::Sea, 5.0, 2.0, 0.0, None, Some(bad_wet), None).is_err(),
        "evaluate_frame_from_weather accepted NaN WetMaterialResponse"
    );
}

#[test]
fn public_api_contains_no_game_specific_identifiers() {
    let forbidden = ["battle", "cannon", "pirate", "ship", "hull", "sail", "sword", "musket", "quest", "player"];
    let src_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    for entry in fs::read_dir(&src_dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        let text = fs::read_to_string(&path).unwrap();
        let non_test = text.split("#[cfg(test)]").next().unwrap_or(&text);
        for (line_no, line) in non_test.lines().enumerate() {
            let trimmed = line.trim();
            if trimmed.starts_with("pub fn ")
                || trimmed.starts_with("pub struct ")
                || trimmed.starts_with("pub enum ")
                || trimmed.starts_with("pub const ")
                || trimmed.starts_with("pub type ")
            {
                let lower = trimmed.to_ascii_lowercase();
                for word in forbidden {
                    assert!(
                        !lower.contains(word),
                        "game-specific word `{word}` found in public API at {}:{}: {trimmed}",
                        path.display(),
                        line_no + 1
                    );
                }
            }
        }
    }
    // Keep ContrastThreshold imported and checked for valid custom epsilon boundary.
    assert!(ContrastThreshold::Custom(0.0).validate().is_err());
}
