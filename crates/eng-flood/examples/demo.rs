//! Runnable demonstration & release benchmark for `eng-flood`.
//!
//! Simulates a 24-lb cannonball breach below the waterline on the port bow of the 8-compartment
//! 38-gun wooden sailing frigate:
//!   - Scenario A: Unpatched hull breach (progressive flooding, FSE stability loss, listing, sinking/foundering)
//!   - Scenario B: Bilge chain pumps manned + carpenters driving a shot-plug (stabilization & survival)
//!   - Benchmark:  100,000 fixed 60 Hz (`DT = 1/60 s`) steps of the 8-compartment frigate solver.

use std::hint::black_box;
use std::time::Instant;

use eng_core::{DT, DVec3};
use eng_flood::{
    Breach, CalmWaterline, DEFAULT_DISCHARGE_COEFF, FloodSim, PatchJob, VesselStatus, multi_deck_hull_compartments,
};

fn rad_to_deg(rad: f64) -> f64 {
    rad * (180.0 / core::f64::consts::PI)
}

fn print_header(title: &str) {
    println!("\n=== {title} ===");
    println!(
        "{:>5} | {:>8} | {:>7} | {:>8} | {:>8} | {:>8} | {:>8} | {:>8} | {:<18}",
        "Min", "Flood(t)", "Draft", "Freebd", "GM_T", "FSE", "List", "Trim", "Status"
    );
    println!("{}", "-".repeat(96));
}

fn print_row(min: usize, sim: &FloodSim) {
    let s = sim.stability();
    println!(
        "{:>5} | {:>8.1} | {:>6.2}m | {:>7.2}m | {:>7.2}m | {:>7.2}m | {:>+7.2}° | {:>+7.2}° | {:?}",
        min,
        s.total_flood_mass_kg / 1000.0,
        s.draft_m,
        s.freeboard_m,
        s.gm_t_eff_m,
        s.delta_gm_t_fs_m,
        rad_to_deg(s.heel_rad),
        rad_to_deg(s.trim_rad),
        s.status,
    );
}

fn run_scenario(pumps_active: bool, apply_patch: bool, max_minutes: usize) -> FloodSim {
    let mut hull = multi_deck_hull_compartments();
    // Port fighting broadside run out (19 guns shifted ~1.5 m to port -> -0.08 m TCG):
    // causes a slight ~3.2 deg combat heel intact that amplifies sharply as FSE erodes GM_T.
    hull.dry_cg_m.x = -0.08;
    for p in &mut hull.pumps {
        p.active = pumps_active;
    }
    let mut sim = FloodSim::new(hull).expect("valid multi-deck hull preset");
    let water = CalmWaterline::new(0.0);

    // 24-lb round shot + splintered oak hull planking tearout below the waterline on the port bow:
    // effective hole radius 0.22 m (~0.152 m^2), 1.95 m below intact waterline (local y = 2.0 m).
    let breach_id = sim
        .add_breach(
            Breach::from_hole_radius(
                1, // forepeak
                DVec3::new(-3.7, 2.0, -18.5),
                0.22,
                DEFAULT_DISCHARGE_COEFF,
            )
            .expect("valid breach"),
        )
        .expect("add breach");

    // Open port broadside gunports (0.8 m x 0.8 m = 0.64 m^2 each) at local y = 5.4-5.5 m
    // (initially 1.46-1.56 m ABOVE the calm waterline). They take zero water while intact; if
    // progressive flooding sinks/trims the ship down to gunport level, sea water pours onto the
    // wide gun decks, triggering severe Free-Surface Effect, port list, and foundering.
    sim.add_breach(Breach {
        compartment: 6, // gun_deck_fwd
        local_pos: DVec3::new(-5.6, 5.4, -17.0),
        area_m2: 0.64,
        discharge_coeff: DEFAULT_DISCHARGE_COEFF,
        plugged_fraction: 0.0,
    })
    .expect("add forward open gunport");
    sim.add_breach(Breach {
        compartment: 7, // gun_deck_aft
        local_pos: DVec3::new(-5.6, 5.5, 2.0),
        area_m2: 0.64,
        discharge_coeff: DEFAULT_DISCHARGE_COEFF,
        plugged_fraction: 0.0,
    })
    .expect("add aft open gunport");

    print_row(0, &sim);

    let mut patch_started = false;
    for minute in 1..=max_minutes {
        if apply_patch && !patch_started && minute == 2 {
            // Carpenters drive a conical wooden shot-plug + oakum over 3 minutes to 92% sealed.
            sim.start_patch_job(PatchJob { breach_id, plug_rate_per_s: 0.92 / 180.0, target_plugged_fraction: 0.92 })
                .expect("start patch job");
            patch_started = true;
        }

        // Advance 60 seconds in 1-second outer steps (internally substepped by RK2).
        for _ in 0..60 {
            sim.step(1.0, &water).expect("step");
        }
        print_row(minute, &sim);

        if sim.stability().status == VesselStatus::Foundered {
            break;
        }
    }

    println!("  Compartment fills at t = {:.0} s:", sim.vessel_state().sim_time_s);
    for c in sim.compartment_statuses() {
        println!(
            "    {:<14}: {:>6.1} t  ({:>5.1}% full, depth {:>4.2} m)",
            c.name,
            c.mass_kg / 1000.0,
            c.fill_fraction * 100.0,
            c.water_depth_m
        );
    }
    sim
}

fn main() {
    let hull = multi_deck_hull_compartments();
    println!(
        "Multi-Deck Hull ({:.0} t, L={:.1}m, B={:.1}m, D={:.1}m, intact T={:.2}m, intact freeboard={:.2}m)",
        hull.dry_mass_kg / 1000.0,
        hull.length_m,
        hull.beam_m,
        hull.depth_m,
        hull.intact_draft_m(),
        hull.intact_freeboard_m()
    );

    print_header("Scenario A: Unpatched Port-Bow 24-lb Breach (Pumps Off)");
    let _sim_sunk = run_scenario(false, false, 40);

    print_header("Scenario B: Chain Pumps Active + Carpenter Shot-Plug at Min 2");
    let _sim_saved = run_scenario(true, true, 25);

    // Real release-mode step timing benchmark at 60 Hz (DT = 1/60 s).
    println!("\n=== Performance Benchmark (8-compartment multi-deck hull, 60 Hz DT) ===");
    let mut bench_sim = FloodSim::new(multi_deck_hull_compartments()).expect("valid multi-deck hull");
    let bid = bench_sim
        .add_breach(
            Breach::from_hole_radius(1, DVec3::new(-3.7, 2.0, -18.5), 0.22, DEFAULT_DISCHARGE_COEFF)
                .expect("valid breach"),
        )
        .expect("add breach");
    bench_sim
        .start_patch_job(PatchJob { breach_id: bid, plug_rate_per_s: 0.90 / 600.0, target_plugged_fraction: 0.90 })
        .expect("patch");
    let water = CalmWaterline::new(0.0);

    let steps = 100_000usize;
    let t0 = Instant::now();
    let mut acc = 0.0;
    for _ in 0..steps {
        let m = bench_sim.step(black_box(DT), &water).expect("bench step");
        acc += m.draft_m;
    }
    let elapsed = t0.elapsed();
    black_box(acc);
    let ns_per_step = elapsed.as_nanos() as f64 / steps as f64;
    let us_per_step = ns_per_step / 1000.0;
    println!(
        "{steps} steps completed in {:.2} ms -> {:.3} µs/step ({:.1} ns/step, {:.0} steps/sec)",
        elapsed.as_secs_f64() * 1000.0,
        us_per_step,
        ns_per_step,
        steps as f64 / elapsed.as_secs_f64()
    );
}
