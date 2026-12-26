//! Runnable CLI demo & release performance benchmark for `eng-weather-sched`.
//!
//! Run with:
//!   cargo run --offline --release --example demo

use eng_weather_sched::{SurfaceZone, WeatherScheduler};
use std::hint::black_box;
use std::time::Instant;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("=== eng-weather-sched Demo: North Atlantic Cold-Front Passage ===");
    let mut sched = WeatherScheduler::from_preset("north_atlantic_front")?;

    let dt_s = 1.0 / 60.0;
    let total_sim_s = 8_400.0;
    let steps = (total_sim_s / dt_s) as u64;
    let print_every = (600.0 / dt_s) as u64; // every 10 simulated minutes

    println!(
        "{:>7} {:<16} {:>6} {:>6} {:>7} {:>7} {:>6} {:>7} {:>7} {:>7}",
        "Time", "Regime", "U10", "Hs(m)", "Rain", "Vis(m)", "SunEl", "DeckW", "DeckP", "QuayP"
    );

    let mut total_strikes = 0u64;
    let mut total_thunders = 0u64;
    let mut sample_strike = None;

    for tick in 0..=steps {
        if tick > 0 {
            let light = sched.step(dt_s)?;
            if let Some(st) = light.new_strike {
                total_strikes += 1;
                if sample_strike.is_none() {
                    sample_strike = Some(st);
                }
            }
            if light.arriving_thunder.is_some() {
                total_thunders += 1;
            }
        }
        if tick % print_every == 0 {
            let s = sched.snapshot();
            let deck = s.wetness.get(SurfaceZone::ExposedDeck);
            let quay = s.wetness.get(SurfaceZone::StoneQuay);
            println!(
                "{:>6.0}m {:<16} {:>5.1}  {:>5.2}  {:>6.1}  {:>7.0} {:>6.1} {:>6.2}  {:>6.2}  {:>6.2}",
                s.time_s / 60.0,
                format!("{:?}", s.regime),
                s.atmosphere.wind_speed_10m,
                s.sea.wave_height_m,
                s.atmosphere.rain_mm_h,
                s.atmosphere.visibility_m,
                s.astro.sun_elevation_deg,
                deck.wetness,
                deck.puddle_depth_mm,
                quay.puddle_depth_mm,
            );
        }
    }

    println!("\nStorm events: {total_strikes} lightning strikes, {total_thunders} acoustic thunder arrivals.");
    if let Some(st) = sample_strike {
        println!(
            "First strike #{}: pos=({:.0}, {:.0}, {:.0}) m, dist={:.1} m, thunder delay={:.2} s (at 343 m/s)",
            st.strike_id, st.position_m[0], st.position_m[1], st.position_m[2], st.distance_m, st.thunder_delay_s
        );
    }

    // Verify RON save/restore bit-exact continuation on procedural preset
    let mut unbroken = WeatherScheduler::from_preset("trade_winds_passage")?;
    let mut saved_path = WeatherScheduler::from_preset("trade_winds_passage")?;
    for _ in 0..500 {
        unbroken.step(dt_s)?;
        saved_path.step(dt_s)?;
    }
    let ron_state = saved_path.save_ron()?;
    let mut restored = WeatherScheduler::restore_ron(&ron_state)?;
    for _ in 0..500 {
        unbroken.step(dt_s)?;
        restored.step(dt_s)?;
    }
    let snap_a = unbroken.snapshot();
    let snap_b = restored.snapshot();
    assert_eq!(snap_a, snap_b, "save/restore continuation diverged!");
    println!(
        "\nRON save/restore invariance: PASS (100% bit-exact after 500 + 500 ticks; state size {} bytes)",
        ron_state.len()
    );

    // Real single-core timing benchmark: 100 batches of 1,000 ticks
    let mut bench = WeatherScheduler::from_preset("north_atlantic_front")?;
    // Advance into active thunderstorm + wetness + transition region for realistic worst-case load
    for _ in 0..200_000 {
        black_box(bench.step(dt_s)?);
    }
    let batches = 200u64;
    let t0 = Instant::now();
    for _ in 0..batches {
        for _ in 0..1_000 {
            black_box(bench.step(black_box(dt_s))?);
        }
    }
    let elapsed = t0.elapsed();
    let us_per_1k = elapsed.as_secs_f64() * 1e6 / (batches as f64);
    let ms_per_1k = us_per_1k / 1000.0;
    let ns_per_tick = us_per_1k;
    println!(
        "\nBenchmark (active storm/wetness, {batches} x 1,000 ticks): {ms_per_1k:.4} ms / 1,000 ticks ({us_per_1k:.2} us / 1k, {ns_per_tick:.1} ns / tick)"
    );
    Ok(())
}
