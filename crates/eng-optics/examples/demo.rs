//! 24-hour passing-front atmospheric optics sweep and `--release` micro-benchmark.
//!
//! Run with:
//! `cargo run --release -p eng-optics --example demo`

use eng_env::{Climate, Environment};
use eng_optics::{
    ContrastThreshold, GeoTime, OpticsConfig, OpticsSession, SurfaceWetnessSpec, compute_fog, compute_moon,
    compute_sun, evaluate_wet_surface, kasten_young_air_mass, koschmieder_extinction, thunder_delay_s,
};
use glam::DVec3;
use std::hint::black_box;
use std::time::Instant;

fn main() {
    let climate = Climate::preset("passing-front").expect("passing-front preset should load");
    let surface = climate.surface;
    let env = Environment::new(climate, 0xA11C_E001).expect("valid environment");

    let config = OpticsConfig::default();
    let mut session = OpticsSession::new(config).expect("valid optics session");

    // Mid-latitude spring day (lat 45° N, day 110) starting at 06:00 local solar time.
    let start_geo = GeoTime { latitude_deg: 45.0, day_of_year: 110.0, solar_hour: 6.0, lunar_phase: 0.5 };
    let observer_pos = DVec3::new(0.0, 3.0, 0.0);
    let surface_y = 0.0;
    let dry_oak_albedo = DVec3::new(0.36, 0.27, 0.18);
    let dry_oak_roughness = 0.78;

    println!("=== eng-optics: 24-Hour Passing-Front Atmospheric & Wet-Oak Sweep (Surface::{surface:?}) ===");
    println!(
        "{:>5} | {:>6} | {:>8} | {:>6} | {:>6} | {:>7} | {:>6} | {:>5} | {:>4} | {:>7} | {:>5} | {:>5} | {:>5}",
        "Hour",
        "SunEl",
        "SunLux",
        "MoonLx",
        "EV100",
        "Vis(m)",
        "Ext/km",
        "HG_g",
        "GodR",
        "Strikes",
        "Wet%",
        "OakLm",
        "Rough"
    );
    println!("{}", "-".repeat(118));

    let dt_s = 10.0; // 10 s substeps across 24 hours (8,640 steps total)
    let steps_per_hour = 360;
    let mut total_strikes = 0usize;
    let mut total_thunders = 0usize;
    let mut last_thunder_delay_s = 0.0;
    let mut peak_bolt_lux = 0.0_f64;

    for hour in 0..24 {
        let mut hour_strikes = 0usize;
        let mut last_frame = None;
        for sub in 0..steps_per_hour {
            let sim_t = (hour * steps_per_hour + sub) as f64 * dt_s;
            let geo = start_geo.advance_hours(sim_t / 3600.0).expect("valid time");
            let moment = env.at(sim_t);
            let (frame, lightning) = session
                .step(dt_s, geo, &moment, surface, observer_pos, surface_y, dry_oak_albedo, dry_oak_roughness, None)
                .expect("step succeeds");
            hour_strikes += lightning.new_strikes.len();
            total_strikes += lightning.new_strikes.len();
            total_thunders += lightning.arriving_thunder.len();
            for ev in &lightning.new_strikes {
                last_thunder_delay_s = ev.thunder_delay_s;
                peak_bolt_lux = peak_bolt_lux.max(ev.peak_illuminance_lux);
            }
            last_frame = Some(frame);
        }

        let f = last_frame.unwrap();
        let wet = f.surface_wetness.unwrap();
        let clock_hr = (start_geo.solar_hour + f64::from(hour) + 1.0) % 24.0;
        println!(
            "{:05.1} | {:>6.1} | {:>8.0} | {:>6.3} | {:>6.2} | {:>7.0} | {:>6.3} | {:>5.3} | {:>4.2} | {:>7} | {:>5.1} | {:>5.2} | {:>5.2}",
            clock_hr,
            f.sun_elevation_deg,
            f.sun_illuminance_lux,
            f.moon_illuminance_lux,
            f.exposure_ev100,
            f.fog.effective_visibility_m,
            f.fog.extinction_per_m * 1000.0,
            f.volumetric.anisotropy_g,
            f.volumetric.god_ray_strength,
            hour_strikes,
            wet.wetness * 100.0,
            wet.luma_ratio,
            wet.roughness
        );
    }

    println!(
        "\nStorm totals over 24 h: {total_strikes} lightning flashes ({total_thunders} thunderclaps heard, last delay {last_thunder_delay_s:.2} s, peak bolt bounce {peak_bolt_lux:.0} lx)"
    );

    // Textbook diagnostic readout
    println!("\n=== Textbook Reference Spot-Checks ===");
    println!(
        "Kasten-Young air mass: m(0°)={:.4}, m(60°)={:.4}, m(85°)={:.4}",
        kasten_young_air_mass(0.0),
        kasten_young_air_mass(60.0),
        kasten_young_air_mass(85.0)
    );
    let sigma_6km = koschmieder_extinction(6_000.0, ContrastThreshold::Koschmieder2Percent).unwrap();
    let kosch_err = (libm::exp(-sigma_6km * 6_000.0) - 0.02).abs();
    println!("Koschmieder (2%, 6000 m): sigma_ext={sigma_6km:.8} 1/m, |exp(-sigma*V)-0.02|={kosch_err:.3e}");
    let t_delay = thunder_delay_s(3_432.0, 20.0).unwrap();
    println!("Acoustic thunder delay (3432 m @ 20°C): {t_delay:.5} s (expected 10.00 s)");
    let oak_wet =
        evaluate_wet_surface(dry_oak_albedo, dry_oak_roughness, 0.0, 1.0, &SurfaceWetnessSpec::weathered_oak())
            .unwrap();
    let sealed_wet =
        evaluate_wet_surface(dry_oak_albedo, dry_oak_roughness, 0.0, 1.0, &SurfaceWetnessSpec::painted_surface())
            .unwrap();
    println!(
        "Lekner-Dorf soaked (w=1): oak luma={:.3} (rough={:.2}, coat={:.2}) vs painted surface luma={:.3}",
        oak_wet.luma_ratio, oak_wet.roughness, oak_wet.clearcoat, sealed_wet.luma_ratio
    );

    // Real --release micro-benchmark
    println!("\n=== Performance Micro-Benchmark (100,000 iterations) ===");
    let iters = 100_000usize;
    let bench_geo = GeoTime { latitude_deg: 45.0, day_of_year: 140.0, solar_hour: 18.2, lunar_phase: 0.5 };
    let bench_moment = env.at(6.0 * 3600.0);
    let bench_weather = bench_moment.weather(observer_pos, surface_y);

    let t0 = Instant::now();
    let mut acc = 0.0_f64;
    for i in 0..iters {
        let gt = GeoTime { solar_hour: (bench_geo.solar_hour + (i as f64) * 1e-6) % 24.0, ..bench_geo };
        let s = compute_sun(black_box(gt), black_box(&config.solar)).unwrap();
        let m = compute_moon(black_box(gt), black_box(&config.solar)).unwrap();
        acc += s.direct_normal_lux + m.direct_normal_lux;
    }
    let dt_solar = t0.elapsed();

    let t1 = Instant::now();
    for _ in 0..iters {
        let (fog, vol) = compute_fog(
            black_box(&bench_weather),
            black_box(surface),
            black_box(19.0),
            black_box(3.0),
            black_box(0.0),
            black_box(6.0),
            black_box(DVec3::new(0.8, 0.7, 0.6)),
            black_box(DVec3::new(1.0, 0.5, 0.2)),
            black_box(&config.fog),
            black_box(None),
        )
        .unwrap();
        acc += fog.extinction_per_m + vol.anisotropy_g;
    }
    let dt_fog = t1.elapsed();

    let t2 = Instant::now();
    let oak_spec = SurfaceWetnessSpec::weathered_oak();
    for i in 0..iters {
        let w = (i % 1000) as f64 * 0.001;
        let resp = evaluate_wet_surface(
            black_box(dry_oak_albedo),
            black_box(dry_oak_roughness),
            black_box(0.0),
            black_box(w),
            black_box(&oak_spec),
        )
        .unwrap();
        acc += resp.roughness;
    }
    let dt_wet = t2.elapsed();

    let mut bench_session = OpticsSession::new(config).unwrap();
    let t3 = Instant::now();
    for i in 0..iters {
        let gt = GeoTime { solar_hour: (bench_geo.solar_hour + (i as f64) * 1e-6) % 24.0, ..bench_geo };
        let (frame, _) = bench_session
            .step(
                black_box(1.0 / 60.0),
                black_box(gt),
                black_box(&bench_moment),
                black_box(surface),
                black_box(observer_pos),
                black_box(surface_y),
                black_box(dry_oak_albedo),
                black_box(dry_oak_roughness),
                black_box(None),
            )
            .unwrap();
        acc += frame.exposure_ev100;
    }
    let dt_frame = t3.elapsed();
    black_box(acc);

    let ns = |d: std::time::Duration| d.as_secs_f64() * 1e9 / (iters as f64);
    println!("compute_sun + compute_moon : {:>7.1} ns/call ({:.4} µs)", ns(dt_solar), ns(dt_solar) / 1000.0);
    println!("compute_fog                : {:>7.1} ns/call ({:.4} µs)", ns(dt_fog), ns(dt_fog) / 1000.0);
    println!("evaluate_wet_surface       : {:>7.1} ns/call ({:.4} µs)", ns(dt_wet), ns(dt_wet) / 1000.0);
    println!(
        "OpticsSession::step (full) : {:>7.1} ns/step ({:.4} µs)  [includes eng-env weather query]",
        ns(dt_frame),
        ns(dt_frame) / 1000.0
    );
}
