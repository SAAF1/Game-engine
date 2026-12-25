//! Runnable demonstration and microsecond benchmark for `eng-aero`.
//!
//! Run with:
//! `cargo run --release -p eng-aero --example demo`

use std::hint::black_box;
use std::time::Instant;

use eng_aero::{
    AIR_DENSITY_ISA, AirframeAero, ControlInputs, EnvWind, HullHydroSpec, SailRig, UniformWind, compute_sailing_polar,
};
use eng_core::{DQuat, DVec3, Motion, Pose};
use eng_env::{Climate, Environment};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("=== eng-aero: Sailing Polar, Glider L/D Sweep & Release Benchmarks ===\n");

    // 1. Sailing polar table at 10 m/s (~19.4 kt) true wind for Square-Rigged Vessel and Sloop.
    let vessel_rig = SailRig::square_rigged_vessel();
    let vessel_hull = HullHydroSpec::displacement_hull();
    let sloop_rig = SailRig::fore_and_aft_sloop();
    let sloop_hull = HullHydroSpec::sloop_hull();

    let tws = 10.0;
    let twas = [45.0, 60.0, 75.0, 90.0, 105.0, 120.0, 135.0, 150.0, 165.0, 180.0];

    println!(
        "1) Square-Rigged Vessel Polar (TWS = {tws:.1} m/s, L_wl = {:.1} m, v_hull = {:.2} m/s / {:.1} kt)",
        vessel_hull.waterline_length_m,
        vessel_hull.hull_speed_mps(),
        vessel_hull.hull_speed_mps() * 1.943_84
    );
    println!(
        "{:>6} | {:>8} | {:>7} | {:>7} | {:>7} | {:>6} | {:>6} | {:>9}",
        "TWA", "V_boat", "Knots", "VMG", "Heel", "Leeway", "Fn", "Drive (N)"
    );
    println!("{}", "-".repeat(76));
    let vessel_polar = compute_sailing_polar(&vessel_rig, &vessel_hull, tws, &twas)?;
    for p in &vessel_polar {
        println!(
            "{:>5.0}° | {:>5.2} m/s | {:>5.2} kt | {:>5.2} m/s | {:>5.1}° | {:>5.2}° | {:>6.3} | {:>9.0}",
            p.true_wind_angle_rad.to_degrees(),
            p.boat_speed_mps,
            p.boat_speed_mps * 1.943_84,
            p.vmg_mps,
            p.heel_rad.to_degrees(),
            p.leeway_rad.to_degrees(),
            p.froude_number,
            p.driving_force_n,
        );
    }

    println!(
        "\n2) 12m Fore-and-Aft Sloop Polar (TWS = {tws:.1} m/s, L_wl = {:.1} m, v_hull = {:.2} m/s / {:.1} kt)",
        sloop_hull.waterline_length_m,
        sloop_hull.hull_speed_mps(),
        sloop_hull.hull_speed_mps() * 1.943_84
    );
    println!(
        "{:>6} | {:>8} | {:>7} | {:>7} | {:>7} | {:>6} | {:>6} | {:>9}",
        "TWA", "V_boat", "Knots", "VMG", "Heel", "Leeway", "Fn", "Drive (N)"
    );
    println!("{}", "-".repeat(76));
    let sloop_polar = compute_sailing_polar(&sloop_rig, &sloop_hull, tws, &twas)?;
    for p in &sloop_polar {
        println!(
            "{:>5.0}° | {:>5.2} m/s | {:>5.2} kt | {:>5.2} m/s | {:>5.1}° | {:>5.2}° | {:>6.3} | {:>9.0}",
            p.true_wind_angle_rad.to_degrees(),
            p.boat_speed_mps,
            p.boat_speed_mps * 1.943_84,
            p.vmg_mps,
            p.heel_rad.to_degrees(),
            p.leeway_rad.to_degrees(),
            p.froude_number,
            p.driving_force_n,
        );
    }

    // 2. Winged glider L/D sweep.
    let glider = AirframeAero::standard_glider();
    let glider_mass = 320.0;
    println!("\n3) Standard 15m Sailplane Steady Glide Sweep (mass = {glider_mass:.0} kg, ISA sea level)");
    println!(
        "{:>7} | {:>9} | {:>7} | {:>9} | {:>9} | {:>8}",
        "Alpha", "Airspeed", "L/D", "Sink Rate", "Lift (N)", "Drag (N)"
    );
    println!("{}", "-".repeat(66));
    for deg in [-2.0_f64, 0.0, 2.0, 4.0, 6.0, 8.0, 10.0, 12.0] {
        let sol = glider.steady_glide(glider_mass, deg.to_radians(), AIR_DENSITY_ISA, ControlInputs::default())?;
        println!(
            "{:>6.1}° | {:>6.2} m/s | {:>7.2} | {:>6.2} m/s | {:>9.1} | {:>8.1}",
            deg, sol.airspeed_mps, sol.glide_ratio, sol.sink_rate_mps, sol.lift_n, sol.drag_n
        );
    }
    let best = glider.best_glide_isa(glider_mass)?;
    println!(
        "Best glide: L/D = {:.2} at alpha = {:.2} deg, V = {:.2} m/s, sink = {:.2} m/s\n",
        best.glide_ratio,
        best.alpha_rad.to_degrees(),
        best.airspeed_mps,
        best.sink_rate_mps
    );

    // 3. Measured microsecond step benchmarks (uniform wind and live eng-env::Moment wind).
    let uniform_wind = UniformWind::new(DVec3::new(8.0, 0.0, -5.0));
    let env = Environment::new(Climate::preset("breeze")?, 7)?;
    let moment = env.at(300.0);
    let env_wind = EnvWind::new(&moment, 0.0);

    let vessel_pose = Pose { position: DVec3::new(50.0, 0.0, -100.0), rotation: DQuat::from_rotation_z(-0.12) };
    let vessel_motion = Motion { linear: DVec3::new(0.2, 0.0, -5.2), angular: DVec3::new(0.01, -0.02, 0.03) };
    let sail_ctrl = vessel_rig.auto_trim(DVec3::new(8.0, 0.0, 0.2), 1.0);

    let air_pose = Pose { position: DVec3::new(0.0, 400.0, 0.0), rotation: DQuat::from_rotation_x(0.04) };
    let air_motion = Motion { linear: DVec3::new(0.0, -0.9, -24.0), angular: DVec3::new(0.05, 0.02, -0.08) };
    let air_ctrl = ControlInputs { aileron_rad: 0.05, elevator_rad: -0.02, rudder_rad: 0.01, flap_rad: 0.0 };

    const ITERS: usize = 50_000;

    let t0 = Instant::now();
    let mut acc = 0.0;
    for _ in 0..ITERS {
        let f = vessel_rig.evaluate(
            black_box(vessel_pose),
            black_box(vessel_motion),
            &uniform_wind,
            black_box(&sail_ctrl),
        )?;
        acc += f.driving_force_n;
    }
    let rig_uniform_us = t0.elapsed().as_secs_f64() * 1e6 / ITERS as f64;
    black_box(acc);

    let t1 = Instant::now();
    let mut acc = 0.0;
    for _ in 0..ITERS {
        let f =
            vessel_rig.evaluate(black_box(vessel_pose), black_box(vessel_motion), &env_wind, black_box(&sail_ctrl))?;
        acc += f.driving_force_n;
    }
    let rig_env_us = t1.elapsed().as_secs_f64() * 1e6 / ITERS as f64;
    black_box(acc);

    let t2 = Instant::now();
    let mut acc = 0.0;
    for _ in 0..ITERS {
        let f = glider.evaluate(black_box(air_pose), black_box(air_motion), &uniform_wind, black_box(air_ctrl))?;
        acc += f.force_world_n.y;
    }
    let glider_uniform_us = t2.elapsed().as_secs_f64() * 1e6 / ITERS as f64;
    black_box(acc);

    let t3 = Instant::now();
    let mut acc = 0.0;
    for _ in 0..ITERS {
        let f = glider.evaluate(black_box(air_pose), black_box(air_motion), &env_wind, black_box(air_ctrl))?;
        acc += f.force_world_n.y;
    }
    let glider_env_us = t3.elapsed().as_secs_f64() * 1e6 / ITERS as f64;
    black_box(acc);

    println!("4) Measured Timings ({ITERS} iterations each):");
    println!("   SailRig::evaluate (6 sails + blanketing, UniformWind):  {rig_uniform_us:6.2} us/step");
    println!("   SailRig::evaluate (6 sails + blanketing, eng-env):      {rig_env_us:6.2} us/step");
    println!("   AirframeAero::evaluate (4 panels / 12 strips, Uniform): {glider_uniform_us:6.2} us/step");
    println!("   AirframeAero::evaluate (4 panels / 12 strips, eng-env): {glider_env_us:6.2} us/step");

    Ok(())
}
