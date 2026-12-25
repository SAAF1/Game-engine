//! Comprehensive biomechanics demonstration and `--release` microbenchmark for `eng-biomech`.
//!
//! Run with:
//! `cargo run --release -p eng-biomech --example demo`

use eng_biomech::{
    ActiveRagdollController, BalanceController, BalanceState, BoneId, ExternalForce, FootSupport, GripMode, HandSide,
    HeldObject, MuscleRig, Pose, SkeletonSpec, StanceMode, SurfaceFriction, SurfaceSupport, analyze_static_load,
    compute_fk, simulate_lift, simulate_swing, whole_body_com,
};
use eng_core::GRAVITY;
use glam::DVec3;
use std::hint::black_box;
use std::time::Instant;

fn main() {
    println!("==========================================================================");
    println!("  eng-biomech :: Deterministic Humanoid Biomechanics & Active-Ragdoll Demo");
    println!("==========================================================================\n");

    // 1. Winter (2009) 17-segment anthropometric humanoid stats.
    let spec = SkeletonSpec::adult_default();
    let rig = MuscleRig::adult_default();
    let standing = Pose::standing(&spec);
    let tf = compute_fk(&spec, &standing);
    let com = whole_body_com(&spec, &tf);

    println!("1. WINTER (2009) 17-SEGMENT ANTHROPOMETRIC RIG");
    println!(
        "   Stature: {:.2} m | Total Mass: {:.2} kg | Segment Sum: {:.6} kg",
        spec.height_m,
        spec.total_mass_kg,
        spec.segment_mass_sum()
    );
    println!(
        "   Standing CoM: ({:.4}, {:.4}, {:.4}) m ({:.2}% of stature)",
        com.position.x,
        com.position.y,
        com.position.z,
        100.0 * com.position.y / spec.height_m
    );
    println!(
        "   Foot Sole Y: L={:.4} m, R={:.4} m | Head Crown Y: {:.4} m",
        tf.get(BoneId::LeftFoot).end_pos.y,
        tf.get(BoneId::RightFoot).end_pos.y,
        tf.get(BoneId::Head).end_pos.y
    );
    println!("   Peak Isometric Torques (N*m):");
    println!(
        "     Lumbar={:.0}  Hip={:.0}  Knee={:.0}  Ankle={:.0}  Shoulder={:.0}  Elbow={:.0}  Wrist={:.0}\n",
        rig.get(BoneId::Lumbar).max_torque_nm,
        rig.get(BoneId::RightThigh).max_torque_nm,
        rig.get(BoneId::RightShin).max_torque_nm,
        rig.get(BoneId::RightFoot).max_torque_nm,
        rig.get(BoneId::RightUpperArm).max_torque_nm,
        rig.get(BoneId::RightForearm).max_torque_nm,
        rig.get(BoneId::RightHand).max_torque_nm,
    );

    // 2. 1-Hand vs 2-Hand Lift Comparison (hatchet / felling axe / 15 kg iron bar / 40 kg crate).
    println!("2. HELD-OBJECT LIFT & SPINAL SAG COMPARISON (1-HAND vs. 2-HAND)");
    println!(
        "   {:<16} {:>6}  {:>9}  {:>9}  {:>8}  {:>10}  {:>9}",
        "Object", "Grip", "MaxY (m)", "Elev(deg)", "Overhead", "MeanExert", "Spine(deg)"
    );
    let lift_objects =
        [HeldObject::hatchet(), HeldObject::felling_axe(), HeldObject::iron_bar_15kg(), HeldObject::heavy_crate_40kg()];
    for obj in &lift_objects {
        for (label, grip) in [("1-Hand", GripMode::OneHand { side: HandSide::Right }), ("2-Hand", GripMode::TwoHand)] {
            let static_h = analyze_static_load(&spec, &rig, obj, grip, 0.0, 0.45, GRAVITY);
            let res = simulate_lift(&spec, &rig, obj, grip, 1.8, GRAVITY);
            println!(
                "   {:<16} {:>6}  {:>9.3}  {:>9.1}  {:>8}  {:>9.1}%  {:>9.1}  (static shld={:.0}%)",
                obj.name,
                label,
                res.max_hand_height_m,
                res.max_elevation_rad.to_degrees(),
                if res.reached_overhead { "YES" } else { "NO" },
                100.0 * res.mean_shoulder_exertion,
                res.final_spine_lean_rad.to_degrees(),
                100.0 * static_h.shoulder_load_ratio
            );
        }
    }
    println!();

    // 3. Dynamic Swing Velocity & Delivered Kinetic Energy (ready for eng-material::Impact).
    println!("3. DYNAMIC TOOL SWING VELOCITY & IMPACT ENERGY (E_k = 0.5 * m_eff * v^2)");
    println!(
        "   {:<16} {:>6}  {:>10}  {:>10}  {:>9}  {:>9}  {:>8}",
        "Tool", "Grip", "Omega(r/s)", "Head(m/s)", "m_eff(kg)", "E_k (J)", "Time(ms)"
    );
    let swing_tools = [
        (HeldObject::hatchet(), GripMode::OneHand { side: HandSide::Right }, "1-Hand"),
        (HeldObject::felling_axe(), GripMode::OneHand { side: HandSide::Right }, "1-Hand"),
        (HeldObject::felling_axe(), GripMode::TwoHand, "2-Hand"),
        (HeldObject::sledgehammer(), GripMode::OneHand { side: HandSide::Right }, "1-Hand"),
        (HeldObject::sledgehammer(), GripMode::TwoHand, "2-Hand"),
    ];
    for (tool, grip, label) in &swing_tools {
        let s = simulate_swing(&spec, &rig, tool, *grip, GRAVITY);
        println!(
            "   {:<16} {:>6}  {:>10.2}  {:>10.2}  {:>9.2}  {:>9.1}  {:>8.1}",
            tool.name,
            label,
            s.peak_angular_velocity_rad_s,
            s.peak_toolhead_speed_m_s,
            s.effective_mass_kg,
            s.delivered_kinetic_energy_j,
            s.swing_duration_s * 1000.0
        );
    }
    println!();

    // 4. Moving, Tilting, and Wet/Dry/Icy Deck Balance & Slip Threshold Sweep.
    println!("4. DECK BALANCE, CAPTURE POINT & SLIP THRESHOLD SWEEP");
    let bal_ctrl = BalanceController::default();

    println!("   A) Standing vertically upright on 15 deg slope across deck friction presets:");
    let slope_15 = 15.0_f64.to_radians();
    let t_right_15 = DVec3::new(libm::cos(slope_15), -libm::sin(slope_15), 0.0);
    let hip_half_w = 0.0955 * spec.height_m;
    let upright_15 = BalanceState {
        com_world: DVec3::new(0.0, 0.565 * spec.height_m, 0.0),
        com_velocity_world: DVec3::ZERO,
        com_accel_rel: DVec3::ZERO,
        feet: FootSupport {
            left_foot_world: -t_right_15 * hip_half_w,
            right_foot_world: t_right_15 * hip_half_w,
            left_grounded: true,
            right_grounded: true,
            foot_half_length_m: 0.133,
            foot_half_width_m: 0.050,
            facing_world: -DVec3::Z,
        },
    };
    for (name, mu) in [
        ("Dry Oak", SurfaceFriction::DRY_OAK),
        ("Wet Oak", SurfaceFriction::WET_OAK),
        ("Icy Deck", SurfaceFriction::ICY_DECK),
    ] {
        let cmd = bal_ctrl.evaluate(&upright_15, &SurfaceSupport::sloped(0.0, slope_15, mu), GRAVITY);
        println!(
            "      {:<10} (mu={:.2}): traction={:.3} | margin={:+.3} m | knee={:.1} deg | mode={:?}",
            name,
            mu,
            cmd.traction_ratio,
            cmd.support_margin_m,
            cmd.recommended_knee_bend_rad.to_degrees(),
            cmd.mode
        );
    }

    println!("\n   B) Rolling ship deck sweep (dry oak mu=0.62, character carried with deck normal):");
    for deg in [0.0_f64, 8.0, 14.0, 18.0, 28.0, 42.0] {
        let roll = deg.to_radians();
        let surf = SurfaceSupport::sloped(0.0, roll, SurfaceFriction::DRY_OAK);
        let t_right = DVec3::new(libm::cos(roll), -libm::sin(roll), 0.0);
        let st = BalanceState {
            com_world: surf.normal * (0.565 * spec.height_m),
            com_velocity_world: DVec3::ZERO,
            com_accel_rel: DVec3::ZERO,
            feet: FootSupport {
                left_foot_world: -t_right * hip_half_w,
                right_foot_world: t_right * hip_half_w,
                left_grounded: true,
                right_grounded: true,
                foot_half_length_m: 0.133,
                foot_half_width_m: 0.050,
                facing_world: -DVec3::Z,
            },
        };
        let cmd = bal_ctrl.evaluate(&st, &surf, GRAVITY);
        let label = match cmd.mode {
            StanceMode::Stable => "Stable".to_string(),
            StanceMode::Bracing { traction_utilization } => {
                format!("Bracing (util={:.0}%)", 100.0 * traction_utilization)
            }
            StanceMode::RecoveryStep { foot, target_world_pos, .. } => {
                format!("RecoveryStep({foot:?} -> x={:+.2} m)", target_world_pos.x)
            }
            StanceMode::Slipping { slip_accel, .. } => format!("Slipping (a={:.2} m/s^2)", slip_accel.length()),
            StanceMode::FallingRagdoll { motor_gain_scale, reason } => {
                format!("FallingRagdoll({reason:?}, gain={motor_gain_scale:.2})")
            }
        };
        println!(
            "      Roll {:>4.0} deg: margin={:+.3} m | CP.x={:+.3} m | lean={:+.1} deg | {}",
            deg,
            cmd.support_margin_m,
            cmd.capture_point_world.x,
            cmd.recommended_torso_counter_lean.z.to_degrees(),
            label
        );
    }
    println!();

    // 5. Real --release Performance Benchmark (1 hero + 50 crew budget).
    println!("5. REAL PERFORMANCE BENCHMARK (FULL ACTIVE-RAGDOLL STEP: FK + CoM + ZMP/CP + 17-JOINT HILL PD)");
    let mut controller = ActiveRagdollController::adult_default();
    let mut cur_pose = Pose::standing(&controller.skeleton);
    cur_pose.set_joint_euler(BoneId::RightUpperArm, DVec3::new(0.9, 0.1, 0.15));
    cur_pose.joint_angular_velocities[BoneId::RightUpperArm.index()] = DVec3::new(1.8, 0.0, 0.2);

    let mut tgt_pose = Pose::standing(&controller.skeleton);
    tgt_pose.set_joint_euler(BoneId::RightUpperArm, DVec3::new(1.4, 0.0, 0.2));

    let deck = SurfaceSupport::moving_deck(
        DVec3::ZERO,
        DVec3::new(0.18, 0.98, -0.05),
        DVec3::new(0.3, 0.0, -0.1),
        DVec3::new(-1.4, 0.5, 0.2),
        SurfaceFriction::WET_OAK,
    );
    let ext = [ExternalForce {
        bone: BoneId::RightHand,
        force_world_n: DVec3::new(0.0, -3.0 * GRAVITY, 0.0),
        application_point_world: DVec3::new(0.28, 1.25, -0.52),
    }];

    // Warm-up
    for _ in 0..2_000 {
        black_box(controller.step(
            black_box(&cur_pose),
            black_box(&tgt_pose),
            black_box(&deck),
            true,
            true,
            black_box(&ext),
            GRAVITY,
            1.0 / 60.0,
        ));
    }

    let iterations = 100_000usize;
    let start = Instant::now();
    let mut acc = 0.0_f64;
    for _ in 0..iterations {
        let out = controller.step(
            black_box(&cur_pose),
            black_box(&tgt_pose),
            black_box(&deck),
            true,
            true,
            black_box(&ext),
            GRAVITY,
            1.0 / 60.0,
        );
        acc += out.drives[BoneId::RightUpperArm.index()].torque_nm.x;
    }
    let elapsed = start.elapsed();
    black_box(acc);

    let ns_per_char = elapsed.as_nanos() as f64 / iterations as f64;
    let us_per_char = ns_per_char / 1_000.0;
    let crew_51_ms = (us_per_char * 51.0) / 1_000.0;

    println!("   Iterations       : {iterations}");
    println!("   Elapsed          : {:.2} ms", elapsed.as_secs_f64() * 1000.0);
    println!("   Per-character    : {:.3} us ({:.0} ns)", us_per_char, ns_per_char);
    println!(
        "   1 Hero + 50 Crew : {:.4} ms / 60 Hz frame ({:.2}% of 16.67 ms budget, single-threaded)",
        crew_51_ms,
        100.0 * crew_51_ms / 16.667
    );
}
