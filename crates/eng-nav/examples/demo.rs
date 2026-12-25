//! Runnable demo and release benchmark for `eng-nav`.
//!
//! Run with:
//! ```bash
//! cargo run --release -p eng-nav --example demo
//! ```

use eng_core::{DT, DVec3};
use eng_nav::{
    AgentCapabilities, AgentSpec, CrowdSim, CrowdStepConfig, FrameId, FramePose, NavWorld, SurfaceCondition,
    build_harbor_street, build_l_corridor_mesh, build_multi_deck_vessel, connect_gangplank, find_path,
    quat_from_yaw_pitch_roll, vec3_len,
};
use std::time::Instant;

struct BenchResult {
    agents: usize,
    steps: usize,
    arrived: usize,
    in_links: usize,
    waiting_links: usize,
    max_boundary_err_m: f64,
    max_overlap_pct: f64,
    mean_us_per_step: f64,
    p99_us_per_step: f64,
    total_ms: f64,
}

fn run_ship_harbor_scenario(agent_count: usize, sim_seconds: f64) -> BenchResult {
    let ship_id = FrameId(1);
    let (ship_mesh, ship_anchors) = build_multi_deck_vessel(ship_id).expect("build 3-deck vessel");
    let (harbor_mesh, harbor_anchors) = build_harbor_street(FrameId::WORLD).expect("build harbor street");
    let bridge =
        connect_gangplank(1, ship_id, &ship_mesh, &ship_anchors, FrameId::WORLD, &harbor_mesh, &harbor_anchors, 5.0)
            .expect("connect gangplank");

    let mut world = NavWorld::new();
    world.add_frame(harbor_mesh, FramePose::IDENTITY).unwrap();
    world.add_frame(ship_mesh, FramePose::IDENTITY).unwrap();
    world.add_dynamic_bridge(bridge).unwrap();
    // Simulate a damp weather deck on the rolling ship and dry cobbles ashore.
    world.set_frame_surface_condition(ship_id, SurfaceCondition::DAMP).unwrap();

    let mut crowd = CrowdSim::new(CrowdStepConfig::default()).unwrap();
    let ship_agents = agent_count / 2;
    let harbor_agents = agent_count - ship_agents;

    for i in 0..ship_agents {
        let (spawn, goal_frame, goal_pos) = match i % 3 {
            0 => {
                // Lower gun deck -> Main deck or Quarterdeck
                let slot = i / 3;
                let p = DVec3::new(-3.2 + (slot % 4) as f64 * 2.1, 0.0, -12.0 + ((slot / 4) % 5) as f64 * 2.1);
                if slot % 2 == 0 {
                    (p, ship_id, DVec3::new(-3.4 + (slot % 4) as f64 * 2.2, 2.6, -13.0 + ((slot / 4) % 3) as f64 * 2.2))
                } else {
                    (p, ship_id, DVec3::new(-3.4 + (slot % 4) as f64 * 2.2, 4.6, 11.0 + ((slot / 4) % 3) as f64 * 2.0))
                }
            }
            1 => {
                // Main weather deck -> Harbor quay via gangplank or Lower deck
                let slot = i / 3;
                let p = DVec3::new(-3.6 + (slot % 4) as f64 * 2.4, 2.6, -13.5 + ((slot / 4) % 5) as f64 * 2.0);
                if slot % 2 == 0 {
                    (
                        p,
                        FrameId::WORLD,
                        DVec3::new(-10.5 - (slot % 2) as f64 * 2.2, 2.4, -8.0 + ((slot / 2) % 6) as f64 * 3.0),
                    )
                } else {
                    (p, ship_id, DVec3::new(-3.2 + (slot % 4) as f64 * 2.1, 0.0, 6.0 + ((slot / 4) % 3) as f64 * 2.4))
                }
            }
            _ => {
                // Quarterdeck -> Main deck waist/fore
                let slot = i / 3;
                let p = DVec3::new(-3.4 + (slot % 5) as f64 * 1.7, 4.6, 8.0 + ((slot / 5) % 4) as f64 * 2.0);
                (p, ship_id, DVec3::new(-3.4 + (slot % 4) as f64 * 2.2, 2.6, -10.0 + ((slot / 4) % 4) as f64 * 2.5))
            }
        };
        crowd.add_agent(&world, AgentSpec::human(i as u64), ship_id, spawn).unwrap();
        let _ = crowd.set_agent_goal(&world, i as u64, goal_frame, goal_pos).unwrap();
    }

    for i in 0..harbor_agents {
        let id = (ship_agents + i) as u64;
        let (spawn, goal_frame, goal_pos) = if i < harbor_agents * 2 / 5 {
            let col = (i % 2) as f64;
            let row = (i / 2) as f64;
            let p = DVec3::new(-12.5 + col * 3.5, 2.4, -15.5 + (row % 10.0) * 3.4);
            if i % 2 == 0 {
                (p, ship_id, DVec3::new(2.8, 2.6, -12.0 + ((i / 2) % 6) as f64 * 3.5))
            } else {
                (p, FrameId::WORLD, DVec3::new(-21.0 + (i % 3) as f64 * 2.2, 2.4, -4.0 + ((i / 3) % 5) as f64 * 2.2))
            }
        } else if i < harbor_agents * 7 / 10 {
            let k = i - harbor_agents * 2 / 5;
            let col = (k % 3) as f64;
            let row = (k / 3) as f64;
            let p = DVec3::new(-20.5 + col * 2.5, 2.4, -15.0 + (row % 5.0) * 4.5);
            (p, FrameId::WORLD, DVec3::new(-28.5 + (k % 3) as f64 * 2.4, 4.4, -16.5 + ((k / 3) % 4) as f64 * 2.2))
        } else {
            let k = i - harbor_agents * 7 / 10;
            let col = (k % 3) as f64;
            let row = (k / 3) as f64;
            let p = DVec3::new(-28.5 + col * 2.5, 2.4, -4.0 + (row % 5.0) * 4.5);
            (p, FrameId::WORLD, DVec3::new(-18.0 + (k % 3) as f64 * 2.2, 2.4, -12.0 + ((k / 3) % 5) as f64 * 3.0))
        };
        crowd.add_agent(&world, AgentSpec::human(id), FrameId::WORLD, spawn).unwrap();
        let _ = crowd.set_agent_goal(&world, id, goal_frame, goal_pos).unwrap();
    }

    let steps = (sim_seconds / DT) as usize;
    let roll_amp = 10.0_f64.to_radians();
    let pitch_amp = 5.0_f64.to_radians();
    let mut step_times_us = Vec::with_capacity(steps);
    let mut worst_boundary_err_m = 0.0_f64;
    let mut worst_overlap_ratio = 0.0_f64;

    let wall_start = Instant::now();
    for step in 0..steps {
        let t = (step as f64) * DT;
        let pose = FramePose {
            position: DVec3::new(0.15 * libm::sin(0.6 * t), 0.14 * libm::sin(1.1 * t), 0.10 * libm::cos(0.5 * t)),
            rotation: quat_from_yaw_pitch_roll(0.0, pitch_amp * libm::sin(0.8 * t), roll_amp * libm::cos(0.9 * t)),
            linear_velocity: DVec3::new(
                0.09 * libm::cos(0.6 * t),
                0.154 * libm::cos(1.1 * t),
                -0.05 * libm::sin(0.5 * t),
            ),
            angular_velocity: DVec3::new(
                pitch_amp * 0.8 * libm::cos(0.8 * t),
                0.0,
                -roll_amp * 0.9 * libm::sin(0.9 * t),
            ),
        };
        world.set_frame_pose(ship_id, pose).unwrap();

        let t0 = Instant::now();
        crowd.step(&world, DT).unwrap();
        let elapsed_us = t0.elapsed().as_secs_f64() * 1e6;
        step_times_us.push(elapsed_us);

        if step % 15 == 0 || step + 1 == steps {
            let diag = crowd.diagnostics(&world);
            assert!(!diag.has_non_finite, "non-finite agent state at step {step}");
            worst_boundary_err_m = worst_boundary_err_m.max(diag.max_boundary_error_m);
            worst_overlap_ratio = worst_overlap_ratio.max(diag.max_overlap_ratio);
        }
    }
    let total_ms = wall_start.elapsed().as_secs_f64() * 1e3;

    let final_diag = crowd.diagnostics(&world);
    step_times_us.sort_by(|a, b| a.total_cmp(b));
    let mean_us_per_step = step_times_us.iter().sum::<f64>() / (steps as f64);
    let p99_us_per_step = step_times_us[(steps * 99) / 100];

    BenchResult {
        agents: agent_count,
        steps,
        arrived: final_diag.arrived_count,
        in_links: final_diag.traversing_link_count,
        waiting_links: final_diag.waiting_link_count,
        max_boundary_err_m: worst_boundary_err_m,
        max_overlap_pct: worst_overlap_ratio * 100.0,
        mean_us_per_step,
        p99_us_per_step,
        total_ms,
    }
}

fn main() {
    println!("=== eng-nav Demo & Release Benchmark ===");

    // 1. Funnel optimality demonstration.
    let l_mesh = build_l_corridor_mesh(FrameId::WORLD).unwrap();
    let mut l_world = NavWorld::new();
    l_world.add_frame(l_mesh, FramePose::IDENTITY).unwrap();
    let s = l_world.locate_local(FrameId::WORLD, DVec3::new(1.0, 0.0, 2.0), 0.5).unwrap();
    let g = l_world.locate_local(FrameId::WORLD, DVec3::new(12.0, 0.0, 13.0), 0.5).unwrap();
    let path = find_path(&l_world, s, g, &AgentCapabilities::default()).unwrap().unwrap();
    let corner = DVec3::new(10.0, 0.0, 4.0);
    let exact = vec3_len(corner - s.local_pos) + vec3_len(g.local_pos - corner);
    let err = libm::fabs(path.local_length() - exact);
    println!(
        "[SSFA Funnel] L-corridor: {} waypoints, length = {:.9} m (analytical = {:.9} m, err = {:.2e} m)",
        path.waypoints.len(),
        path.local_length(),
        exact,
        err
    );

    // 2. 50-agent and 100-agent 10-second rolling 3-deck ship + harbor street crowd benchmarks.
    for &count in &[50usize, 100usize] {
        let r = run_ship_harbor_scenario(count, 10.0);
        let pct_frame = (r.mean_us_per_step / 16_666.7) * 100.0;
        println!(
            "[{:3} agents | {:3} steps (10.0 s @ 60 Hz)] mean = {:6.1} us/step ({:.2}% of 16.67 ms), p99 = {:6.1} us/step | total = {:.1} ms",
            r.agents, r.steps, r.mean_us_per_step, pct_frame, r.p99_us_per_step, r.total_ms
        );
        println!(
            "    arrived = {}/{} ({:.0}%), traversing links = {}, queued = {}, max boundary err = {:.2e} m, max overlap = {:.1}% radius",
            r.arrived,
            r.agents,
            100.0 * (r.arrived as f64) / (r.agents as f64),
            r.in_links,
            r.waiting_links,
            r.max_boundary_err_m,
            r.max_overlap_pct
        );
    }
}
