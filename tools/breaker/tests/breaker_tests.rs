use breaker::checks::{
    FaultKind, catch_fault, check_character_state, check_determinism_bits, check_error_clarity, check_step_spike_pair,
    detect_step_spike, evaluate,
};
use breaker::repro::{
    run_off_centre_plank_experiment, run_rotation_cliff_sweep, run_sideways_ball_experiment, run_synthetic_calm_ship,
};
use breaker::rng::Rng;
use breaker::runner::{CampaignConfig, run_campaign};
use breaker::scenes::{
    ApiEdgeCase, ApiOp, PhysicsScene, RonCase, RonTarget, SceneKind, SceneSpec, SimBody, SimCharacter, WaterSpec,
    generate,
};
use breaker::shrink::shrink;
use eng_core::{DQuat, DVec3, Motion, Pose, Vec3};
use eng_ocean::HullFloat;
use eng_physics::{BodyDesc, BodyKind, CharacterDesc, CharacterInput, CharacterState, HeightGround, Layer, Shape};

fn static_floor(hx: f32, hz: f32) -> SimBody {
    SimBody {
        label: "floor".into(),
        desc: BodyDesc {
            kind: BodyKind::Static,
            layer: Layer::World,
            shape: Shape::Box { half: Vec3::new(hx, 1.0, hz) },
            pose: Pose { position: DVec3::new(0.0, -1.0, 0.0), rotation: DQuat::IDENTITY },
            motion: Motion::default(),
            mass: 0.0,
            center_of_mass: None,
            friction: 0.5,
            restitution: 0.0,
            continuous: false,
        },
        float: None,
        kinematic: None,
        remove_at_step: None,
        expected_above_y: None,
        supported_by: None,
        deck_top_local_y: None,
        deck_half_xz: None,
    }
}

fn dynamic_box(label: &str, half: f32, pos: DVec3, mass: f64) -> SimBody {
    SimBody {
        label: label.into(),
        desc: BodyDesc {
            kind: BodyKind::Dynamic,
            layer: Layer::Prop,
            shape: Shape::Box { half: Vec3::splat(half) },
            pose: Pose { position: pos, rotation: DQuat::IDENTITY },
            motion: Motion::default(),
            mass,
            center_of_mass: None,
            friction: 0.5,
            restitution: 0.0,
            continuous: false,
        },
        float: None,
        kinematic: None,
        remove_at_step: None,
        expected_above_y: None,
        supported_by: None,
        deck_top_local_y: None,
        deck_half_xz: None,
    }
}

#[test]
fn rng_is_bit_exact_and_quats_are_unit() {
    let mut a = Rng::from_seed(12345);
    let mut b = Rng::from_seed(12345);
    for _ in 0..100 {
        assert_eq!(a.next_u64(), b.next_u64());
        let qa = a.unit_quat();
        let qb = b.unit_quat();
        assert_eq!(qa.x.to_bits(), qb.x.to_bits());
        assert_eq!(qa.y.to_bits(), qb.y.to_bits());
        assert_eq!(qa.z.to_bits(), qb.z.to_bits());
        assert_eq!(qa.w.to_bits(), qb.w.to_bits());
        assert!((qa.length() - 1.0).abs() < 1e-12);
    }
}

#[test]
fn generator_is_deterministic_across_all_scene_kinds() {
    for kind in SceneKind::ALL {
        let s1 = ron::to_string(&generate(kind, 77)).unwrap();
        let s2 = ron::to_string(&generate(kind, 77)).unwrap();
        assert_eq!(s1, s2, "non-deterministic generation for {}", kind.name());
    }
}

#[test]
fn calm_ship_fix_holds_below_024_mrad_on_main() {
    // PR #83 (m3/P6-calm-creep-and-blows) fixed REQ-creep-on-a-calm-ship on main:
    // hulls below 0.24 mrad/s no longer freeze rotation, and synthetic calm-ship creep stays < 1 mm/min.
    let points = run_rotation_cliff_sweep();
    let below = points.iter().find(|p| (p.omega_mrad_s - 0.239).abs() < 1e-6).unwrap();
    let above = points.iter().find(|p| (p.omega_mrad_s - 0.241).abs() < 1e-6).unwrap();

    assert_eq!(below.frozen_steps, 0, "expected 0 frozen steps at 0.239 mrad/s after PR #83");
    assert!(
        (below.actual_turn_mrad - below.expected_turn_mrad).abs() < 0.05,
        "actual {} vs expected {}",
        below.actual_turn_mrad,
        below.expected_turn_mrad
    );
    assert!(below.upper_drift_x_mm.abs() < 1.0, "upper drift {} mm", below.upper_drift_x_mm);
    assert!(below.lower_drift_x_mm.abs() < 1.0, "lower drift {} mm", below.lower_drift_x_mm);

    assert_eq!(above.frozen_steps, 0, "expected 0 frozen steps at 0.241 mrad/s");
    assert!(
        (above.actual_turn_mrad - above.expected_turn_mrad).abs() < 0.05,
        "actual {} vs expected {}",
        above.actual_turn_mrad,
        above.expected_turn_mrad
    );

    let report = run_synthetic_calm_ship(0.02, 60.0);
    assert!(
        report.upper_drift_mm.abs() < 1.0 && report.lower_drift_mm.abs() < 1.0,
        "PR #83 fix should keep calm-ship creep < 1 mm/min, got {report:?}"
    );
}

#[test]
fn sideways_hit_fix_holds_on_main() {
    // PR #84 (m3/P7-blows) fixed REQ-impulse-of-sideways-hits on main (previously 13-21% off).
    let bounces_4 = run_sideways_ball_experiment(4.0, 0.0, 0.80, 2.0);
    assert!(bounces_4.len() >= 3);
    let max_cur_err_4 = bounces_4.iter().map(|b| b.reported_err_pct.abs()).fold(0.0, f64::max);
    let max_toi_err_4 = bounces_4.iter().map(|b| b.toi_center_err_pct.abs()).fold(0.0, f64::max);
    assert!(max_cur_err_4 < 8.0, "PR #84 should keep vx=4 m/s impulse error < 8%, got {max_cur_err_4:.2}%");
    assert!(max_toi_err_4 < 2.0, "TOI reference error should be < 2%, got {max_toi_err_4:.2}%");

    let bounces_8 = run_sideways_ball_experiment(8.0, 0.0, 0.90, 5.0);
    assert!(bounces_8.len() >= 4);
    let max_cur_err_8 = bounces_8.iter().map(|b| b.reported_err_pct.abs()).fold(0.0, f64::max);
    let max_toi_err_8 = bounces_8.iter().map(|b| b.toi_center_err_pct.abs()).fold(0.0, f64::max);
    assert!(max_cur_err_8 < 5.0, "PR #84 should keep vx=8 m/s impulse error < 5%, got {max_cur_err_8:.2}%");
    assert!(max_toi_err_8 < 1.0, "TOI reference error should be < 1%, got {max_toi_err_8:.2}%");

    let (j_ana, _j_true, _j_cur, j_toi) = run_off_centre_plank_experiment(4.0);
    assert!(j_ana > 0.0);
    let plank_err = 100.0 * (j_toi - j_ana).abs() / j_ana;
    assert!(plank_err < 1.0, "TOI reference on sideways off-centre plank should be < 1%, got {plank_err:.2}%");
}

#[test]
fn shrinker_reduces_bloated_failing_scene() {
    let mut bad_box = BodyDesc {
        kind: BodyKind::Dynamic,
        layer: Layer::Prop,
        shape: Shape::Box { half: Vec3::splat(0.5) },
        pose: Pose::IDENTITY,
        motion: Motion::default(),
        mass: 10.0,
        center_of_mass: None,
        friction: 0.5,
        restitution: 0.0,
        continuous: false,
    };
    bad_box.restitution = -1.0;
    let clean_reject = SceneSpec::ApiEdge(ApiEdgeCase {
        description: "negative restitution rejected cleanly".into(),
        ops: vec![ApiOp::AddBody(bad_box), ApiOp::Step(3)],
        expect_err_on_bad_input: false,
    });
    assert!(evaluate(&clean_reject).is_none(), "clean rejection must not be reported as a fault");

    let floor = static_floor(10.0, 10.0);
    let mut bad_prop = dynamic_box("fallen", 0.3, DVec3::new(0.0, -3.0, 0.0), 10.0);
    bad_prop.expected_above_y = Some(-0.5);
    bad_prop.deck_half_xz = Some((8.0, 8.0));

    let extra = dynamic_box("innocent", 0.3, DVec3::new(2.0, 2.0, 0.0), 10.0);

    let phys = SceneSpec::Physics(PhysicsScene {
        steps: 60,
        water: WaterSpec::None,
        bodies: vec![floor, bad_prop, extra.clone(), extra],
        characters: Vec::new(),
        ladders: Vec::new(),
        check_calm_energy: false,
        check_determinism: false,
        rays: vec![(0, DVec3::Y * 5.0, DVec3::NEG_Y * 5.0)],
    });
    let f2 = evaluate(&phys).expect("expected tunneling fault");
    assert_eq!(f2.kind, FaultKind::Tunneling);
    let s2 = shrink(&phys, &f2);
    if let SceneSpec::Physics(min_p) = s2.minimal {
        assert_eq!(min_p.steps, 1, "expected steps shrunk to 1, got {}", min_p.steps);
        assert_eq!(min_p.bodies.len(), 1, "expected bodies shrunk to 1, got {}", min_p.bodies.len());
        assert!(min_p.rays.is_empty(), "expected rays cleared");
    } else {
        panic!("wrong variant");
    }
}

#[test]
fn ron_shrinker_reduces_queries() {
    let case = RonCase {
        target: RonTarget::Sea,
        text: "(waves: [(amplitude: 1e200, wavelength: 10.0, heading_deg: 30.0, steepness: 0.0, phase: 0.5)])".into(),
        expect_reject: false,
        mutation_desc: "huge amp".into(),
        queries: vec![(0.0, 0.0, 0.0, 0.0, 0.0), (10.0, 5.0, 0.0, 5.0, 0.0)],
        sea_text: None,
        sim_steps: 0,
    };
    let spec = SceneSpec::Ron(case);
    let fault = evaluate(&spec).expect("expected NaN normal from 1e200 wave");
    let shrunk = shrink(&spec, &fault);
    if let SceneSpec::Ron(min_r) = shrunk.minimal {
        assert_eq!(min_r.queries.len(), 1);
    } else {
        panic!("wrong variant");
    }
}

#[test]
fn mini_campaign_covers_all_scene_kinds_evenly() {
    let summary = run_campaign(&CampaignConfig {
        seed: 1,
        minutes: None,
        scenes: Some(100),
        only_kind: None,
        shrink_faults: false,
    });
    assert_eq!(summary.total_scenes, 100);
    for kind in SceneKind::ALL {
        assert_eq!(summary.counts_by_kind.get(kind.name()), Some(&10));
    }
}

#[test]
fn real_fault_reproducers_stay_reproducible() {
    // 1. SeaState::from_ron silently ignores unknown fields (missing deny_unknown_fields).
    let sea_unknown = SceneSpec::Ron(RonCase {
        target: RonTarget::Sea,
        text: "(waves: [(amplitude: 1.0, wavelength: 20.0, heading_deg: 0.0, steepness: 0.5, phase: 0.0, bogus: 1)])"
            .into(),
        expect_reject: true,
        mutation_desc: "unknown field".into(),
        queries: vec![(0.0, 0.0, 0.0, 0.0, 0.0)],
        sea_text: None,
        sim_steps: 0,
    });
    assert_eq!(evaluate(&sea_unknown).map(|f| f.kind), Some(FaultKind::BadRon));

    // 2. Scenario::load & Sim::load accept drag_vertical: inf and fail on step 0.
    let inf_drag = SceneSpec::Ron(RonCase {
        target: RonTarget::Scenario,
        text: "(seed: 1, duration: 2.0, sea: \"sea.ron\", objects: [(name: \"b\", body: (kind: Dynamic, layer: Prop, shape: Box(half: (0.5, 0.5, 0.5)), pose: (position: (0.0, 0.0, 0.0), rotation: (0.0, 0.0, 0.0, 1.0)), motion: (linear: (0.0, 0.0, 0.0), angular: (0.0, 0.0, 0.0)), mass: 100.0, center_of_mass: None, friction: 0.5, restitution: 0.0, continuous: false), float: Some((columns: [(bottom: (0.0, -0.5, 0.0), height: 1.0, area: 1.0)], drag_vertical: inf, drag_horizontal: 0.5)), model: None)], characters: [], events: [], cameras: [], shots: [])".into(),
        expect_reject: true,
        mutation_desc: "inf drag_vertical".into(),
        queries: Vec::new(),
        sea_text: Some("(waves: [])\n".into()),
        sim_steps: 5,
    });
    assert_eq!(evaluate(&inf_drag).map(|f| f.kind), Some(FaultKind::BadRon));

    // 3. Validated FireAt scenario crashes Sim::step() with NaN when muzzle == target point.
    let fire_at_zero = SceneSpec::Ron(RonCase {
        target: RonTarget::Scenario,
        text: "(seed: 1, duration: 2.0, sea: \"sea.ron\", objects: [(name: \"a\", body: (kind: Static, layer: World, shape: Box(half: (0.5, 0.5, 0.5)), pose: (position: (0.0, 0.0, 0.0), rotation: (0.0, 0.0, 0.0, 1.0)), motion: (linear: (0.0, 0.0, 0.0), angular: (0.0, 0.0, 0.0)), mass: 0.0, center_of_mass: None, friction: 0.5, restitution: 0.0, continuous: false), float: None, model: None), (name: \"b\", body: (kind: Static, layer: World, shape: Box(half: (0.5, 0.5, 0.5)), pose: (position: (0.0, 0.0, 0.0), rotation: (0.0, 0.0, 0.0, 1.0)), motion: (linear: (0.0, 0.0, 0.0), angular: (0.0, 0.0, 0.0)), mass: 0.0, center_of_mass: None, friction: 0.5, restitution: 0.0, continuous: false), float: None, model: None)], characters: [], events: [FireAt(at: 0.1, from: \"a\", offset: (0.0, 5.0, 0.0), target: \"b\", point: (0.0, 5.0, 0.0), speed: 100.0, radius: 0.1, mass: 1.0)], cameras: [], shots: [])".into(),
        expect_reject: false,
        mutation_desc: "FireAt zero distance".into(),
        queries: Vec::new(),
        sea_text: Some("(waves: [])\n".into()),
        sim_steps: 10,
    });
    assert_eq!(evaluate(&fire_at_zero).map(|f| f.kind), Some(FaultKind::NonFinite));
}

#[test]
fn raft_scenario_is_deterministic() {
    let reports = breaker::checks::check_repo_scenarios(std::path::Path::new("../.."), 180);
    let raft = reports.iter().find(|r| r.name.ends_with("raft.scenario.ron")).expect("raft.scenario.ron exists");
    assert!(raft.deterministic, "raft.scenario.ron must be bit-exact deterministic");
    assert!(raft.fault.is_none(), "raft.scenario.ron fault: {:?}", raft.fault);
}

// ============================================================================
// NEGATIVE TESTS: one damaged result or simulation that makes EACH check fail!
// ============================================================================

#[test]
fn negative_check_panic_catches_unwind_and_rejected_physics_body() {
    // 1. Direct panic inside oracle execution is caught as FaultKind::Panic.
    let panic_fault = catch_fault(|| -> Option<breaker::checks::Fault> {
        panic!("simulated engine crash at step 42");
    })
    .expect("catch_fault must catch panic");
    assert_eq!(panic_fault.kind, FaultKind::Panic);
    assert!(panic_fault.signature.starts_with("panic:"));
    assert!(panic_fault.detail.contains("step 42"));

    // 2. Damaged PhysicsScene with impossible negative mass triggers FaultKind::Panic on add_body.
    let mut bad = dynamic_box("broken", 0.5, DVec3::Y, -10.0);
    bad.desc.mass = -10.0;
    let scene = SceneSpec::Physics(PhysicsScene {
        steps: 5,
        water: WaterSpec::None,
        bodies: vec![bad],
        characters: Vec::new(),
        ladders: Vec::new(),
        check_calm_energy: false,
        check_determinism: false,
        rays: Vec::new(),
    });
    let f = evaluate(&scene).expect("negative mass body must fail");
    assert_eq!(f.kind, FaultKind::Panic);
}

#[test]
fn negative_check_non_finite_catches_nan_sea_and_sim_nan() {
    // 1. Damaged Gerstner wave whose slope overflows to NaN normal -> FaultKind::NonFinite.
    let nan_sea = SceneSpec::Ron(RonCase {
        target: RonTarget::Sea,
        text: "(waves: [(amplitude: 1e200, wavelength: 10.0, heading_deg: 30.0, steepness: 0.0, phase: 0.5)])".into(),
        expect_reject: false,
        mutation_desc: "damaged huge amplitude".into(),
        queries: vec![(0.0, 0.0, 0.0, 0.0, 0.0)],
        sea_text: None,
        sim_steps: 0,
    });
    let f_sea = evaluate(&nan_sea).expect("overflowing wave must fail NonFinite check");
    assert_eq!(f_sea.kind, FaultKind::NonFinite);

    // 2. Damaged FireAt scenario where muzzle == target produces NaN velocity -> FaultKind::NonFinite.
    let nan_sim = SceneSpec::Ron(RonCase {
        target: RonTarget::Scenario,
        text: "(seed: 1, duration: 2.0, sea: \"sea.ron\", objects: [(name: \"a\", body: (kind: Static, layer: World, shape: Box(half: (0.5, 0.5, 0.5)), pose: (position: (0.0, 0.0, 0.0), rotation: (0.0, 0.0, 0.0, 1.0)), motion: (linear: (0.0, 0.0, 0.0), angular: (0.0, 0.0, 0.0)), mass: 0.0, center_of_mass: None, friction: 0.5, restitution: 0.0, continuous: false), float: None, model: None), (name: \"b\", body: (kind: Static, layer: World, shape: Box(half: (0.5, 0.5, 0.5)), pose: (position: (0.0, 0.0, 0.0), rotation: (0.0, 0.0, 0.0, 1.0)), motion: (linear: (0.0, 0.0, 0.0), angular: (0.0, 0.0, 0.0)), mass: 0.0, center_of_mass: None, friction: 0.5, restitution: 0.0, continuous: false), float: None, model: None)], characters: [], events: [FireAt(at: 0.1, from: \"a\", offset: (0.0, 5.0, 0.0), target: \"b\", point: (0.0, 5.0, 0.0), speed: 100.0, radius: 0.1, mass: 1.0)], cameras: [], shots: [])".into(),
        expect_reject: false,
        mutation_desc: "damaged zero-distance FireAt".into(),
        queries: Vec::new(),
        sea_text: Some("(waves: [])\n".into()),
        sim_steps: 10,
    });
    let f_sim = evaluate(&nan_sim).expect("zero-distance FireAt must fail NonFinite check");
    assert_eq!(f_sim.kind, FaultKind::NonFinite);
}

#[test]
fn negative_check_step_time_spike_catches_confirmed_20x_spike() {
    // Healthy timings: 30 steps at ~100 us -> no spike.
    let healthy = vec![100.0; 30];
    assert!(detect_step_spike(&healthy).is_none());

    // Damaged timings: 29 steps at 100 us + 1 step at 6,000 us (60x median AND > 5 ms).
    let mut damaged = vec![100.0; 30];
    damaged[17] = 6_000.0;
    let spike_a = detect_step_spike(&damaged);
    let spike_b = detect_step_spike(&damaged);
    assert!(spike_a.is_some(), "60x / 6ms step must trigger detect_step_spike");

    // Single-run OS jitter (only run 1 spiked) must NOT false-positive.
    assert!(check_step_spike_pair(spike_a, None).is_none());

    // Confirmed across both runs -> triggers FaultKind::StepTimeSpike.
    let fault = check_step_spike_pair(spike_a, spike_b).expect("confirmed 20x spike must fail");
    assert_eq!(fault.kind, FaultKind::StepTimeSpike);
    assert_eq!(fault.signature, "step:time_spike_20x");
}

#[test]
fn negative_check_non_determinism_catches_single_bit_flip() {
    let bits_a = vec![1.0_f64.to_bits(), (-2.5_f64).to_bits(), 0.0_f64.to_bits(), 42u64];
    assert!(check_determinism_bits(&bits_a, &bits_a).is_none());

    // Flip 1 ULP in word 1.
    let mut bits_b = bits_a.clone();
    bits_b[1] ^= 1;
    let fault = check_determinism_bits(&bits_a, &bits_b).expect("1-bit flip must trigger NonDeterminism");
    assert_eq!(fault.kind, FaultKind::NonDeterminism);
    assert!(fault.detail.contains("word 1"), "unexpected detail: {}", fault.detail);
}

#[test]
fn negative_check_energy_growth_catches_rising_floor_in_calm_scene() {
    // Damaged calm scene: a rising kinematic floor injects mechanical energy into a heavy crate
    // after step 45 while check_calm_energy is true -> triggers FaultKind::EnergyGrowth.
    let origin = Pose { position: DVec3::new(0.0, -1.0, 0.0), rotation: DQuat::IDENTITY };
    let mut floor = static_floor(20.0, 20.0);
    floor.desc.kind = BodyKind::Kinematic;
    floor.desc.mass = 100_000.0;
    floor.kinematic = Some(breaker::scenes::KinematicDrive::Translate { origin, velocity: DVec3::new(0.0, 2.0, 0.0) });

    let crate_body = dynamic_box("lifted_crate", 0.5, DVec3::new(0.0, 0.52, 0.0), 100.0);

    let scene = SceneSpec::Physics(PhysicsScene {
        steps: 90,
        water: WaterSpec::None,
        bodies: vec![floor, crate_body],
        characters: Vec::new(),
        ladders: Vec::new(),
        check_calm_energy: true,
        check_determinism: false,
        rays: Vec::new(),
    });
    let fault = evaluate(&scene).expect("energy-injecting calm scene must fail EnergyGrowth check");
    assert_eq!(fault.kind, FaultKind::EnergyGrowth);
    assert_eq!(fault.signature, "calm:energy_growth");
}

#[test]
fn negative_check_tunneling_catches_floor_deck_ground_projectile_and_character() {
    // 1. Prop below static floor -> prop:fell_through_floor
    let mut prop_floor = dynamic_box("below_floor", 0.3, DVec3::new(0.0, -2.0, 0.0), 10.0);
    prop_floor.expected_above_y = Some(-0.5);
    prop_floor.deck_half_xz = Some((8.0, 8.0));
    let f1 = evaluate(&SceneSpec::Physics(PhysicsScene {
        steps: 3,
        water: WaterSpec::None,
        bodies: vec![static_floor(10.0, 10.0), prop_floor],
        characters: Vec::new(),
        ladders: Vec::new(),
        check_calm_energy: false,
        check_determinism: false,
        rays: Vec::new(),
    }))
    .expect("prop below floor must trigger Tunneling");
    assert_eq!(f1.kind, FaultKind::Tunneling);
    assert_eq!(f1.signature, "prop:fell_through_floor");

    // 2. Prop inside/below upright deck -> prop:fell_through_deck
    let deck = SimBody {
        label: "deck".into(),
        desc: BodyDesc {
            kind: BodyKind::Static,
            layer: Layer::Hull,
            shape: Shape::Box { half: Vec3::new(5.0, 1.0, 5.0) },
            pose: Pose::IDENTITY,
            motion: Motion::default(),
            mass: 0.0,
            center_of_mass: None,
            friction: 0.5,
            restitution: 0.0,
            continuous: false,
        },
        float: None,
        kinematic: None,
        remove_at_step: None,
        expected_above_y: None,
        supported_by: None,
        deck_top_local_y: None,
        deck_half_xz: None,
    };
    let mut prop_deck = dynamic_box("below_deck", 0.3, DVec3::new(0.0, -2.0, 0.0), 10.0);
    prop_deck.supported_by = Some(0);
    prop_deck.deck_top_local_y = Some(1.0);
    prop_deck.deck_half_xz = Some((4.0, 4.0));
    let f2 = evaluate(&SceneSpec::Physics(PhysicsScene {
        steps: 3,
        water: WaterSpec::None,
        bodies: vec![deck, prop_deck],
        characters: Vec::new(),
        ladders: Vec::new(),
        check_calm_energy: false,
        check_determinism: false,
        rays: Vec::new(),
    }))
    .expect("prop below deck must trigger Tunneling");
    assert_eq!(f2.kind, FaultKind::Tunneling);
    assert_eq!(f2.signature, "prop:fell_through_deck");

    // 3. Prop below HeightGround -> prop:fell_through_ground
    let ground = HeightGround::from_fn(8, 2.0, |_, _| 0.0);
    let terrain = SimBody {
        label: "terrain".into(),
        desc: BodyDesc {
            kind: BodyKind::Static,
            layer: Layer::World,
            shape: Shape::Ground(ground),
            pose: Pose::IDENTITY,
            motion: Motion::default(),
            mass: 0.0,
            center_of_mass: None,
            friction: 0.5,
            restitution: 0.0,
            continuous: false,
        },
        float: None,
        kinematic: None,
        remove_at_step: None,
        expected_above_y: None,
        supported_by: None,
        deck_top_local_y: None,
        deck_half_xz: None,
    };
    let prop_ground = dynamic_box("under_ground", 0.3, DVec3::new(0.0, -4.0, 0.0), 10.0);
    let f3 = evaluate(&SceneSpec::Physics(PhysicsScene {
        steps: 3,
        water: WaterSpec::None,
        bodies: vec![terrain, prop_ground],
        characters: Vec::new(),
        ladders: Vec::new(),
        check_calm_energy: false,
        check_determinism: false,
        rays: Vec::new(),
    }))
    .expect("prop below HeightGround must trigger Tunneling");
    assert_eq!(f3.kind, FaultKind::Tunneling);
    assert_eq!(f3.signature, "prop:fell_through_ground");

    // 4. Damaged projectile with continuous = false fired at 400 m/s through a 0.02 m wall placed
    //    between substeps (substep 2 at x=3.33 m, substep 3 at x=5.00 m -> wall at x=4.2 m is skipped!)
    //    -> triggers projectile:tunneled_wall!
    let wall = SimBody {
        label: "wall".into(),
        desc: BodyDesc {
            kind: BodyKind::Static,
            layer: Layer::World,
            shape: Shape::Box { half: Vec3::new(0.01, 5.0, 5.0) },
            pose: Pose { position: DVec3::new(4.2, 0.0, 0.0), rotation: DQuat::IDENTITY },
            motion: Motion::default(),
            mass: 0.0,
            center_of_mass: None,
            friction: 0.5,
            restitution: 0.0,
            continuous: false,
        },
        float: None,
        kinematic: None,
        remove_at_step: None,
        expected_above_y: None,
        supported_by: None,
        deck_top_local_y: None,
        deck_half_xz: None,
    };
    let shot = SimBody {
        label: "shot".into(),
        desc: BodyDesc {
            kind: BodyKind::Dynamic,
            layer: Layer::Projectile,
            shape: Shape::Sphere { radius: 0.05 },
            pose: Pose { position: DVec3::new(0.0, 0.0, 0.0), rotation: DQuat::IDENTITY },
            motion: Motion { linear: DVec3::new(400.0, 0.0, 0.0), angular: DVec3::ZERO },
            mass: 2.0,
            center_of_mass: None,
            friction: 0.5,
            restitution: 0.0,
            continuous: false, // deliberately damaged: discrete instead of swept!
        },
        float: None,
        kinematic: None,
        remove_at_step: None,
        expected_above_y: None,
        supported_by: None,
        deck_top_local_y: None,
        deck_half_xz: None,
    };
    let f4 = evaluate(&SceneSpec::Physics(PhysicsScene {
        steps: 10,
        water: WaterSpec::None,
        bodies: vec![wall, shot],
        characters: Vec::new(),
        ladders: Vec::new(),
        check_calm_energy: false,
        check_determinism: false,
        rays: Vec::new(),
    }))
    .expect("non-swept fast projectile through thin wall must trigger Tunneling");
    assert_eq!(f4.kind, FaultKind::Tunneling);
    assert_eq!(f4.signature, "projectile:tunneled_wall");

    // 5. Character below floor_y -> char:fell_through_floor
    let f5 = evaluate(&SceneSpec::Physics(PhysicsScene {
        steps: 3,
        water: WaterSpec::None,
        bodies: vec![static_floor(10.0, 10.0)],
        characters: vec![SimCharacter {
            label: "fallen_char".into(),
            desc: CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position: DVec3::new(0.0, -3.0, 0.0) },
            inputs: Vec::new(),
            expect_free_walk: false,
            floor_y: Some(-0.2),
            ceiling_y: None,
            floor_half_xz: Some((8.0, 8.0)),
        }],
        ladders: Vec::new(),
        check_calm_energy: false,
        check_determinism: false,
        rays: Vec::new(),
    }))
    .expect("character below floor must trigger Tunneling");
    assert_eq!(f5.kind, FaultKind::Tunneling);
    assert_eq!(f5.signature, "char:fell_through_floor");

    // 6. Character above ceiling_y -> char:pushed_through_ceiling
    let f6 = evaluate(&SceneSpec::Physics(PhysicsScene {
        steps: 3,
        water: WaterSpec::None,
        bodies: vec![static_floor(10.0, 10.0)],
        characters: vec![SimCharacter {
            label: "ceiling_char".into(),
            desc: CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position: DVec3::new(0.0, 5.0, 0.0) },
            inputs: Vec::new(),
            expect_free_walk: false,
            floor_y: Some(-0.2),
            ceiling_y: Some(3.0),
            floor_half_xz: Some((8.0, 8.0)),
        }],
        ladders: Vec::new(),
        check_calm_energy: false,
        check_determinism: false,
        rays: Vec::new(),
    }))
    .expect("character above ceiling must trigger Tunneling");
    assert_eq!(f6.kind, FaultKind::Tunneling);
    assert_eq!(f6.signature, "char:pushed_through_ceiling");
}

#[test]
fn negative_check_ship_failure_catches_flying_spinning_and_sinking() {
    let make_hull = |pos: DVec3, lin: DVec3, ang: DVec3| {
        let float = HullFloat {
            columns: HullFloat::box_columns(DVec3::new(-2.0, -1.0, -4.0), DVec3::new(2.0, 1.0, 4.0), 2, 2),
            drag_vertical: 1.0,
            drag_horizontal: 0.5,
        };
        SimBody {
            label: "hull".into(),
            desc: BodyDesc {
                kind: BodyKind::Dynamic,
                layer: Layer::Hull,
                shape: Shape::Box { half: Vec3::new(2.0, 1.0, 4.0) },
                pose: Pose { position: pos, rotation: DQuat::IDENTITY },
                motion: Motion { linear: lin, angular: ang },
                mass: 20_000.0, // max displacement is 64 m^3 * 1025 = 65,600 kg (> 1.25 * mass)
                center_of_mass: None,
                friction: 0.5,
                restitution: 0.0,
                continuous: false,
            },
            float: Some(float),
            kinematic: None,
            remove_at_step: None,
            expected_above_y: None,
            supported_by: None,
            deck_top_local_y: None,
            deck_half_xz: None,
        }
    };

    // 1. Flying ship -> ship:flying
    let f_fly = evaluate(&SceneSpec::Physics(PhysicsScene {
        steps: 10,
        water: WaterSpec::Flat { height: 0.0 },
        bodies: vec![make_hull(DVec3::new(0.0, 30.0, 0.0), DVec3::new(0.0, 20.0, 0.0), DVec3::ZERO)],
        characters: Vec::new(),
        ladders: Vec::new(),
        check_calm_energy: false,
        check_determinism: false,
        rays: Vec::new(),
    }))
    .expect("flying ship must fail ShipFailure");
    assert_eq!(f_fly.kind, FaultKind::ShipFailure);
    assert_eq!(f_fly.signature, "ship:flying");

    // 2. Spinning ship -> ship:spinning
    let f_spin = evaluate(&SceneSpec::Physics(PhysicsScene {
        steps: 5,
        water: WaterSpec::Flat { height: 0.0 },
        bodies: vec![make_hull(DVec3::ZERO, DVec3::ZERO, DVec3::new(0.0, 25.0, 0.0))],
        characters: Vec::new(),
        ladders: Vec::new(),
        check_calm_energy: false,
        check_determinism: false,
        rays: Vec::new(),
    }))
    .expect("violently spinning ship must fail ShipFailure");
    assert_eq!(f_spin.kind, FaultKind::ShipFailure);
    assert_eq!(f_spin.signature, "ship:spinning");

    // 3. Sinking buoyant ship -> ship:sinking
    let f_sink = evaluate(&SceneSpec::Physics(PhysicsScene {
        steps: 5,
        water: WaterSpec::Flat { height: 0.0 },
        bodies: vec![make_hull(DVec3::new(0.0, -30.0, 0.0), DVec3::new(0.0, -10.0, 0.0), DVec3::ZERO)],
        characters: Vec::new(),
        ladders: Vec::new(),
        check_calm_energy: false,
        check_determinism: false,
        rays: Vec::new(),
    }))
    .expect("sunk buoyant ship must fail ShipFailure");
    assert_eq!(f_sink.kind, FaultKind::ShipFailure);
    assert_eq!(f_sink.signature, "ship:sinking");
}

#[test]
fn negative_check_character_failure_catches_stuck_and_launched() {
    // 1. Character walled in on flat floor with expect_free_walk: true -> char:stuck_on_flat_floor
    let wall_at = |label: &str, x: f64, z: f64, hx: f32, hz: f32| SimBody {
        label: label.into(),
        desc: BodyDesc {
            kind: BodyKind::Static,
            layer: Layer::World,
            shape: Shape::Box { half: Vec3::new(hx, 2.0, hz) },
            pose: Pose { position: DVec3::new(x, 2.0, z), rotation: DQuat::IDENTITY },
            motion: Motion::default(),
            mass: 0.0,
            center_of_mass: None,
            friction: 0.8,
            restitution: 0.0,
            continuous: false,
        },
        float: None,
        kinematic: None,
        remove_at_step: None,
        expected_above_y: None,
        supported_by: None,
        deck_top_local_y: None,
        deck_half_xz: None,
    };
    let stuck_scene = SceneSpec::Physics(PhysicsScene {
        steps: 60,
        water: WaterSpec::None,
        bodies: vec![
            static_floor(10.0, 10.0),
            wall_at("w1", 0.5, 0.0, 0.1, 1.0),
            wall_at("w2", -0.5, 0.0, 0.1, 1.0),
            wall_at("w3", 0.0, 0.5, 1.0, 0.1),
            wall_at("w4", 0.0, -0.5, 1.0, 0.1),
        ],
        characters: vec![SimCharacter {
            label: "trapped".into(),
            desc: CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position: DVec3::new(0.0, 0.05, 0.0) },
            inputs: vec![(0, CharacterInput { walk: DVec3::new(3.0, 0.0, 0.0), ..Default::default() })],
            expect_free_walk: true,
            floor_y: Some(-0.2),
            ceiling_y: None,
            floor_half_xz: Some((8.0, 8.0)),
        }],
        ladders: Vec::new(),
        check_calm_energy: false,
        check_determinism: false,
        rays: Vec::new(),
    });
    let f_stuck = evaluate(&stuck_scene).expect("walled-in walker must trigger char:stuck_on_flat_floor");
    assert_eq!(f_stuck.kind, FaultKind::CharacterFailure);
    assert_eq!(f_stuck.signature, "char:stuck_on_flat_floor");

    // 2. Damaged CharacterState exceeding 75 m/s -> char:launched, and non-positive height -> char:non_finite
    let launched_state = CharacterState {
        position: DVec3::new(0.0, 12.0, 0.0),
        velocity: DVec3::new(0.0, 95.0, 0.0),
        ground: None,
        grounded: false,
        ladder: None,
        height: 1.8,
    };
    let f_launch = check_character_state(10, "launched_sailor", &launched_state)
        .expect("speed > 75 m/s must trigger char:launched");
    assert_eq!(f_launch.kind, FaultKind::CharacterFailure);
    assert_eq!(f_launch.signature, "char:launched");

    let bad_height = CharacterState { height: 0.0, velocity: DVec3::ZERO, ..launched_state };
    let f_height =
        check_character_state(10, "squashed_sailor", &bad_height).expect("zero height must trigger char:non_finite");
    assert_eq!(f_height.kind, FaultKind::NonFinite);
}

#[test]
fn negative_check_bad_ron_catches_accepted_invalid_and_terse_errors() {
    // 1. Accepted sea RON marked expect_reject -> FaultKind::BadRon
    let bad_sea = SceneSpec::Ron(RonCase {
        target: RonTarget::Sea,
        text: "(waves: [])".into(),
        expect_reject: true,
        mutation_desc: "simulated accepted bad sea".into(),
        queries: Vec::new(),
        sea_text: None,
        sim_steps: 0,
    });
    assert_eq!(evaluate(&bad_sea).map(|f| f.kind), Some(FaultKind::BadRon));

    // 2. Accepted weather RON marked expect_reject -> FaultKind::BadRon
    let bad_weather = SceneSpec::Ron(RonCase {
        target: RonTarget::Weather,
        text: "(surface: Sea, timeline: [(hour: 0.0, wind_speed_10m: 5.0, wind_heading_deg: 0.0, gustiness: 1.0, cloud_cover: 0.5, rain_mm_h: 0.0, clear_visibility_m: 20000.0, temperature_c: 15.0, humidity: 0.6)])".into(),
        expect_reject: true,
        mutation_desc: "simulated accepted bad weather".into(),
        queries: Vec::new(),
        sea_text: None,
        sim_steps: 0,
    });
    assert_eq!(evaluate(&bad_weather).map(|f| f.kind), Some(FaultKind::BadRon));

    // 3. Accepted scenario RON marked expect_reject -> FaultKind::BadRon
    let bad_scen = SceneSpec::Ron(RonCase {
        target: RonTarget::Scenario,
        text: "(seed: 1, duration: 2.0, sea: None, objects: [], characters: [], events: [], cameras: [], shots: [])"
            .into(),
        expect_reject: true,
        mutation_desc: "simulated accepted bad scenario".into(),
        queries: Vec::new(),
        sea_text: None,
        sim_steps: 2,
    });
    assert_eq!(evaluate(&bad_scen).map(|f| f.kind), Some(FaultKind::BadRon));

    // 4. Terse or context-free error message -> FaultKind::BadRon via check_error_clarity
    assert!(check_error_clarity("test:unclear", "bad", None).is_some());
    assert!(check_error_clarity("test:unclear", "missing filename context", Some("test.scenario.ron")).is_some());
    assert!(check_error_clarity("test:ok", "test.scenario.ron: line 1: bad mass", Some("test.scenario.ron")).is_none());
}
