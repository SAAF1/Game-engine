//! Comprehensive `eng-ballistics` demonstration and release-mode RK4 performance benchmark.
//!
//! Run with:
//! `cargo run --release -p eng-ballistics --example demo`

use std::hint::black_box;
use std::time::Instant;

use eng_ballistics::{
    BallisticWorld, PenetrationOutcome, PenetrationTarget, ProjectileSpec, ProjectileState, TrajectoryBranch,
    WaterImpactSurface, WaterSkipOutcome, evaluate_penetration, evaluate_water_skip, launch_direction,
    poncelet_penetration_depth_m, simulate_to_plane, solve_firing_solution, step_rk4_unchecked,
};
use eng_env::{Climate, Environment};
use glam::DVec3;

fn main() {
    println!("================================================================================");
    println!("  eng-ballistics — External & Terminal Ballistics Verification Demo");
    println!("================================================================================\n");

    print_24lb_range_table();
    print_water_skip_sweep();
    print_crosswind_and_fire_control();
    run_500_projectile_benchmark();
}

fn print_24lb_range_table() {
    let shot = ProjectileSpec::round_shot_24lb();
    let world = BallisticWorld::isa_sea_level(DVec3::ZERO);
    let oak_hull = PenetrationTarget::white_oak(0.45);
    let gun_height_m = 2.5;
    let muzzle_speed = 400.0;
    let dt = 1.0 / 60.0;

    println!(
        "1. 24-PDR NAVAL LONG GUN RANGE TABLE (v0 = {muzzle_speed:.0} m/s, gun deck y = {gun_height_m:.1} m, ISA calm)"
    );
    println!("--------------------------------------------------------------------------------");
    println!(
        "{:>5} | {:>8} | {:>6} | {:>7} | {:>6} | {:>8} | {:>16}",
        "Elev", "Range", "Flight", "Impact", "Apex", "Oak Pen.", "vs 0.45m Oak Hull"
    );
    println!(
        "{:>5} | {:>8} | {:>6} | {:>7} | {:>6} | {:>8} | {:>16}",
        "(deg)", "(m)", "(s)", "(m/s)", "(m)", "(m)", "(outcome)"
    );
    println!("--------------------------------------------------------------------------------");

    for deg in 0..=10 {
        let el = f64::from(deg).to_radians();
        let init = ProjectileState::new(DVec3::new(0.0, gun_height_m, 0.0), launch_direction(0.0, el) * muzzle_speed);
        let sim = simulate_to_plane(init, &shot, &world, 0.0, dt, 60.0).unwrap();
        let impact_speed = sim.impact_state.speed_m_s();
        let oak_pen = poncelet_penetration_depth_m(&shot, &oak_hull, impact_speed).unwrap();
        let hull_res = evaluate_penetration(&shot, DVec3::new(0.0, 0.0, -impact_speed), DVec3::Z, &oak_hull).unwrap();
        let verdict = match hull_res {
            PenetrationOutcome::Perforated { residual_velocity, splinter_mass_kg, .. } => {
                format!("PERF v={:.0}m/s ({:.1}kg)", residual_velocity.length(), splinter_mass_kg)
            }
            PenetrationOutcome::Embedded { depth_m, .. } => format!("EMBED ({depth_m:.2}m)"),
            PenetrationOutcome::Ricochet { .. } => "RICOCHET".to_owned(),
        };

        println!(
            "{:>4}° | {:>8.1} | {:>6.2} | {:>7.1} | {:>6.1} | {:>8.3} | {:>16}",
            deg, sim.horizontal_range_m, sim.flight_time_s, impact_speed, sim.apex_height_m, oak_pen, verdict
        );
    }
    println!();
}

fn print_water_skip_sweep() {
    let shot = ProjectileSpec::round_shot_24lb();
    let calm = WaterImpactSurface::calm_sea();
    let speed = 350.0;

    println!("2. BIRKHOFF / ROSELLINI WATER-SKIP SWEEP (24-pdr iron shot @ {speed:.0} m/s, calm seawater)");
    println!("--------------------------------------------------------------------------------");
    println!(
        "{:>7} | {:>9} | {:>10} | {:>10} | {:>10} | {:>14}",
        "Grazing", "Outcome", "Exit Speed", "Retained", "Loss / Decel", "Spray Mass"
    );
    println!("--------------------------------------------------------------------------------");

    for deg in [1.0_f64, 3.0, 5.0, 7.0, 8.0, 9.0, 12.0, 20.0, 25.0] {
        let v_in = launch_direction(0.0, -deg.to_radians()) * speed;
        match evaluate_water_skip(&shot, v_in, &calm).unwrap() {
            WaterSkipOutcome::Ricochet { exit_velocity, energy_loss_j, spray_mass_kg, .. } => {
                let v_out = exit_velocity.length();
                println!(
                    "{:>6.1}° | {:>9} | {:>7.1} m/s | {:>9.1}% | {:>7.1} kJ   | {:>9.2} kg",
                    deg,
                    "RICOCHET",
                    v_out,
                    100.0 * v_out / speed,
                    energy_loss_j / 1000.0,
                    spray_mass_kg
                );
            }
            WaterSkipOutcome::Plunge { underwater_velocity, drag_decel, .. } => {
                let v_out = underwater_velocity.length();
                println!(
                    "{:>6.1}° | {:>9} | {:>7.1} m/s | {:>9.1}% | {:>6.0} m/s^2 | {:>12}",
                    deg,
                    "PLUNGE",
                    v_out,
                    100.0 * v_out / speed,
                    drag_decel,
                    "-"
                );
            }
        }
    }
    println!();
}

fn print_crosswind_and_fire_control() {
    let mut climate = Climate::preset("gale").unwrap();
    for c in &mut climate.timeline {
        c.wind_heading_deg = 90.0; // blowing due East (+X) across North (-Z) line of fire
        c.wind_speed_10m = 16.0;
    }
    climate.changes.amount = 0.0;
    let env = Environment::new(climate, 1805).unwrap();
    let moment = env.at(60.0);
    let world = BallisticWorld::from_env_moment(&moment, 0.0).with_gusts(false);

    println!("3. ARROW vs MUSKET CROSSWIND DRIFT & 800m FIRE-CONTROL (eng-env 16 m/s crosswind)");
    println!("--------------------------------------------------------------------------------");

    let arrow = ProjectileSpec::longbow_arrow();
    let musket = ProjectileSpec::musket_ball_69cal();
    let cannon = ProjectileSpec::round_shot_24lb();

    let arrow_sim = simulate_to_plane(
        ProjectileState::new(DVec3::new(0.0, 1.6, 0.0), launch_direction(0.0, 20.0_f64.to_radians()) * 58.0),
        &arrow,
        &world,
        0.0,
        1.0 / 60.0,
        20.0,
    )
    .unwrap();
    let musket_sim = simulate_to_plane(
        ProjectileState::new(DVec3::new(0.0, 1.6, 0.0), launch_direction(0.0, 2.0_f64.to_radians()) * 360.0),
        &musket,
        &world,
        0.0,
        1.0 / 60.0,
        20.0,
    )
    .unwrap();

    println!(
        "  Warbow Arrow (58 m/s, 20°):  range = {:>6.1} m, flight = {:.2} s, downwind drift = {:>+6.2} m",
        arrow_sim.horizontal_range_m, arrow_sim.flight_time_s, arrow_sim.lateral_drift_m
    );
    println!(
        "  .69 Musket   (360 m/s, 2°):  range = {:>6.1} m, flight = {:.2} s, downwind drift = {:>+6.2} m",
        musket_sim.horizontal_range_m, musket_sim.flight_time_s, musket_sim.lateral_drift_m
    );

    let origin = DVec3::new(0.0, 3.0, 0.0);
    let target = DVec3::new(0.0, 12.0, -800.0);
    let fc =
        solve_firing_solution(&cannon, &world, origin, target, 420.0, TrajectoryBranch::LowAngle, 1.0 / 60.0).unwrap();
    println!(
        "  24-pdr Fire Control -> (0, 12, -800) m in live eng-env wind shear:\n\
         \telev = {:.3}°, upwind azimuth lead = {:+.3}°, flight = {:.3} s, 3D miss = {:.4} m ({} iters)\n",
        fc.elevation_rad.to_degrees(),
        fc.azimuth_rad.to_degrees(),
        fc.flight_time_s,
        fc.miss_distance_3d_m,
        fc.iterations
    );
}

fn run_500_projectile_benchmark() {
    const N_PROJ: usize = 500;
    const N_STEPS: usize = 200;
    const DT: f64 = 1.0 / 60.0;

    let shot = ProjectileSpec::round_shot_24lb();
    let init_states: Vec<ProjectileState> = (0..N_PROJ)
        .map(|i| {
            let f = i as f64;
            let hdg = (f * 0.013) - 0.5;
            let el = (3.0 + (f % 20.0)).to_radians();
            let v0 = 320.0 + (f % 100.0);
            ProjectileState::with_spin(
                DVec3::new(f * 0.5, 5.0 + (f % 10.0), 0.0),
                launch_direction(hdg, el) * v0,
                DVec3::new(10.0, -5.0, 0.0),
            )
        })
        .collect();

    println!("4. RELEASE BENCHMARK: {N_PROJ} SIMULTANEOUS AIRBORNE PROJECTILES (RK4, dt = 1/60 s)");
    println!("--------------------------------------------------------------------------------");

    // A) Uniform ISA atmosphere with wind + Magnus spin.
    let uniform_world = BallisticWorld::isa_sea_level(DVec3::new(12.0, 0.0, -3.0));
    let mut states_u = init_states.clone();
    let t0 = Instant::now();
    for _ in 0..N_STEPS {
        for s in &mut states_u {
            let sample = step_rk4_unchecked(s, &shot, &uniform_world, DT);
            *s = sample.state;
        }
    }
    let elapsed_u = t0.elapsed();
    black_box(&states_u);
    let us_per_frame_u = (elapsed_u.as_secs_f64() * 1e6) / (N_STEPS as f64);
    let ns_per_proj_u = (us_per_frame_u * 1000.0) / (N_PROJ as f64);
    println!(
        "  Uniform ISA + Wind + Magnus: {:>7.2} us / frame (500 shots) | {:>6.1} ns / projectile step",
        us_per_frame_u, ns_per_proj_u
    );

    // B) Live eng-env::Moment with Deaves-Harris boundary-layer wind shear (no gusts).
    let climate = Climate::preset("storm").unwrap();
    let env = Environment::new(climate, 99).unwrap();
    let moment = env.at(42.0);
    let env_mean_world = BallisticWorld::from_env_moment(&moment, 0.0).with_gusts(false);
    let mut states_m = init_states.clone();
    let t_m = Instant::now();
    for _ in 0..N_STEPS {
        for s in &mut states_m {
            let sample = step_rk4_unchecked(s, &shot, &env_mean_world, DT);
            *s = sample.state;
        }
    }
    let elapsed_m = t_m.elapsed();
    black_box(&states_m);
    let us_per_frame_m = (elapsed_m.as_secs_f64() * 1e6) / (N_STEPS as f64);
    let ns_per_proj_m = (us_per_frame_m * 1000.0) / (N_PROJ as f64);
    println!(
        "  eng-env Mean Wind Shear:     {:>7.2} us / frame (500 shots) | {:>6.1} ns / projectile step",
        us_per_frame_m, ns_per_proj_m
    );

    // C) Live eng-env::Moment with full 10-octave 3D storm gusts + wind shear + humid air density.
    let env_world = BallisticWorld::from_env_moment(&moment, 0.0).with_gusts(true);
    let mut states_e = init_states;
    let t1 = Instant::now();
    for _ in 0..N_STEPS {
        for s in &mut states_e {
            let sample = step_rk4_unchecked(s, &shot, &env_world, DT);
            *s = sample.state;
        }
    }
    let elapsed_e = t1.elapsed();
    black_box(&states_e);
    let us_per_frame_e = (elapsed_e.as_secs_f64() * 1e6) / (N_STEPS as f64);
    let ns_per_proj_e = (us_per_frame_e * 1000.0) / (N_PROJ as f64);
    println!(
        "  eng-env Full 3D Storm Gusts: {:>7.2} us / frame (500 shots) | {:>6.1} ns / projectile step",
        us_per_frame_e, ns_per_proj_e
    );
    println!(
        "  (60 Hz frame budget = 16,667 us -> Uniform: {:.2}%, Shear: {:.2}%, Full Gusts: {:.2}%)",
        100.0 * us_per_frame_u / 16_666.67,
        100.0 * us_per_frame_m / 16_666.67,
        100.0 * us_per_frame_e / 16_666.67,
    );
}
