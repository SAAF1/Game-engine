//! Hostile integration tests designed to expose physical, numerical, tunneling, and edge-case
//! failures in `eng-cloth`.

use eng_cloth::{ClothBody, ClothError, ClothMaterial, Collider, DEFAULT_GRAVITY, RopeBody, RopeMaterial, UniformWind};
use glam::{DQuat, DVec3};

// ------------------------------------------------------------------------------------------------
// 1. Hurricane 40 m/s gusts + sudden 90/180 deg wind reversals + 10,000-step long soak.
// ------------------------------------------------------------------------------------------------
#[test]
fn hostile_hurricane_40ms_gust_90deg_reversal_and_10k_soak() {
    // A. Lightweight silk banner (0.08 kg/m^2, LOD1 substeps=4) hit by 40 m/s hurricane gusts
    //    with sudden 90 deg and 180 deg wind reversals (tests explicit quadratic drag CFL stability!).
    let mut silk_mat = ClothMaterial::silk_banner();
    silk_mat.breaking_strength_n_m = None;
    let mut silk = ClothBody::grid(2.0, 1.5, 6, 4, DVec3::new(-1.0, 4.0, 0.0), DVec3::X, -DVec3::Y, silk_mat).unwrap();
    silk.set_substeps(4).unwrap();
    for c in 0..=6 {
        let p = silk.positions()[c];
        silk.set_pin(c, p);
    }

    let winds = [
        UniformWind::new(DVec3::new(0.0, 0.0, 40.0)),
        UniformWind::new(DVec3::new(40.0, 0.0, 0.0)),  // sudden 90 deg shift
        UniformWind::new(DVec3::new(-40.0, 0.0, 0.0)), // sudden 180 deg reversal
        UniformWind::new(DVec3::new(0.0, 0.0, -40.0)), // another 90 deg shift
    ];
    for step in 0..240 {
        let wind = &winds[(step / 60) % winds.len()];
        silk.step(1.0 / 60.0, wind, &[]).unwrap();
        for (i, (&p, &v)) in silk.positions().iter().zip(silk.velocities()).enumerate() {
            assert!(
                p.is_finite() && v.is_finite(),
                "silk banner exploded to non-finite at step {step}, vert {i}: pos={p:?}, vel={v:?}"
            );
            assert!(
                p.distance(DVec3::new(0.0, 4.0, 0.0)) < 10.0 && v.length() < 250.0,
                "silk banner blew up at step {step}, vert {i}: pos={p:?}, |v|={:.2}",
                v.length()
            );
        }
    }

    // B. 10,000-step long soak of a canvas sail in 40 m/s shifting hurricane gusts.
    let mut sail_mat = ClothMaterial::sail_canvas();
    sail_mat.breaking_strength_n_m = None;
    let mut sail = ClothBody::grid(3.0, 2.0, 4, 3, DVec3::new(-1.5, 6.0, 0.0), DVec3::X, -DVec3::Y, sail_mat).unwrap();
    sail.set_substeps(4).unwrap();
    for c in 0..=4 {
        let p = sail.positions()[c];
        sail.set_pin(c, p);
    }
    let mast = [Collider::Capsule {
        a: DVec3::new(0.0, 0.0, 0.3),
        b: DVec3::new(0.0, 10.0, 0.3),
        radius: 0.15,
        friction: 0.3,
    }];

    for step in 0..10_000 {
        let phase = (step / 500) % 4;
        let wind = &winds[phase];
        sail.step(1.0 / 60.0, wind, &mast).unwrap();
        if step % 250 == 0 || step == 9_999 {
            for (i, (&p, &v)) in sail.positions().iter().zip(sail.velocities()).enumerate() {
                assert!(p.is_finite() && v.is_finite(), "10k soak non-finite at step {step}, vert {i}");
                assert!(
                    p.distance(DVec3::new(0.0, 6.0, 0.0)) < 10.0,
                    "10k soak drifted out of bounds at step {step}, vert {i}: {p:?}"
                );
            }
            assert!(sail.min_collider_clearance(&mast) >= -1e-9);
        }
    }
}

// ------------------------------------------------------------------------------------------------
// 2. Halving dt (dt/2 vs dt) convergence check on catenary sag, sail force, and flapping.
// ------------------------------------------------------------------------------------------------
#[test]
fn hostile_dt_halving_convergence_catenary_sail_and_flapping() {
    // A. Catenary sag and tension convergence (dt = 1/60 vs dt = 1/120 over 10 s).
    let run_catenary = |dt: f64, steps: usize| {
        let mut mat = RopeMaterial::hemp_rope();
        mat.axial_rigidity_n = 5.0e7;
        mat.bend_compliance = 0.0;
        mat.damping = 2.5;
        mat.breaking_load_n = None;
        let segs = 30;
        let mut rope = RopeBody::line(DVec3::new(0.0, 5.0, 0.0), DVec3::new(12.0, 5.0, 0.0), segs, mat).unwrap();
        rope.set_substeps(12).unwrap();
        rope.set_pin(0, DVec3::new(-5.0, 5.0, 0.0));
        rope.set_pin(segs, DVec3::new(5.0, 5.0, 0.0));
        for _ in 0..steps {
            rope.step(dt, &UniformWind::CALM, &[], None).unwrap();
        }
        (5.0 - rope.positions()[segs / 2].y, rope.segment_tension_n(0))
    };

    let (sag_dt, t_dt) = run_catenary(1.0 / 60.0, 600);
    let (sag_half, t_half) = run_catenary(1.0 / 120.0, 1200);
    let sag_err = libm::fabs(sag_dt - sag_half) / sag_half;
    let t_err = libm::fabs(t_dt - t_half) / t_half;
    assert!(
        sag_err < 0.015 && t_err < 0.03,
        "catenary failed dt/2 convergence: dt=({sag_dt:.4}, {t_dt:.2}), dt/2=({sag_half:.4}, {t_half:.2})"
    );

    // B. Steady sail aero force & billow convergence (dt = 1/60 vs dt = 1/120 over 4 s).
    let run_sail = |dt: f64, steps: usize| {
        let mut sail = ClothBody::grid(
            4.0,
            3.0,
            6,
            4,
            DVec3::new(-2.0, 4.0, 0.0),
            DVec3::X,
            -DVec3::Y,
            ClothMaterial::sail_canvas(),
        )
        .unwrap();
        for idx in [0, 6, 28, 34] {
            let p = sail.positions()[idx];
            sail.set_pin(idx, p);
        }
        let wind = UniformWind::new(DVec3::new(0.0, 0.0, 12.0));
        for _ in 0..steps {
            sail.step(dt, &wind, &[]).unwrap();
        }
        (sail.last_aero_force_n(), sail.positions()[2 * 7 + 3].z)
    };

    let (f_dt, billow_dt) = run_sail(1.0 / 60.0, 240);
    let (f_half, billow_half) = run_sail(1.0 / 120.0, 480);
    let f_err = (f_dt - f_half).length() / f_half.length().max(1.0);
    let b_err = libm::fabs(billow_dt - billow_half) / libm::fabs(billow_half).max(1e-3);
    assert!(
        f_err < 0.02 && b_err < 0.02,
        "sail force/billow failed dt/2 convergence: f_err={f_err:.4}, b_err={b_err:.4}"
    );

    // C. Free-hanging banner equilibrium downwind extension (dt = 1/60 vs dt = 1/120 over 3 s).
    let run_flap = |dt: f64, steps: usize| {
        let mut banner = ClothBody::grid(
            2.0,
            1.2,
            6,
            4,
            DVec3::new(-1.0, 4.0, 0.0),
            DVec3::X,
            -DVec3::Y,
            ClothMaterial::wool_cape(),
        )
        .unwrap();
        for c in 0..=6 {
            let p = banner.positions()[c];
            banner.set_pin(c, p);
        }
        let wind = UniformWind::new(DVec3::new(0.0, 0.0, 10.0));
        let mut mean_z = 0.0;
        let sample_start = steps / 2;
        for step in 0..steps {
            banner.step(dt, &wind, &[]).unwrap();
            if step >= sample_start {
                mean_z += banner.positions().iter().map(|p| p.z).sum::<f64>() / (banner.vertex_count() as f64);
            }
        }
        mean_z / ((steps - sample_start) as f64)
    };

    let z_dt = run_flap(1.0 / 60.0, 180);
    let z_half = run_flap(1.0 / 120.0, 360);
    let z_err = libm::fabs(z_dt - z_half) / libm::fabs(z_half).max(1e-3);
    assert!(z_err < 0.05, "flapping banner failed dt/2 convergence: z_dt={z_dt:.4}, z_half={z_half:.4}");
}

// ------------------------------------------------------------------------------------------------
// 3. Odd 3D rotation invariance (137.3 deg around an arbitrary 3D axis).
// ------------------------------------------------------------------------------------------------
#[test]
fn hostile_rotation_invariance_137_3_deg_3d() {
    let axis = DVec3::new(0.41, 0.77, -0.49).normalize();
    let q = DQuat::from_axis_angle(axis, 137.3_f64.to_radians());

    let run_sail = |rot: DQuat| {
        let mut sail = ClothBody::grid(
            4.0,
            3.0,
            6,
            4,
            rot * DVec3::new(-2.0, 6.0, -0.35),
            rot * DVec3::X,
            rot * (-DVec3::Y),
            ClothMaterial::sail_canvas(),
        )
        .unwrap();
        sail.set_gravity(rot * DEFAULT_GRAVITY);
        for c in 0..=6 {
            let p = sail.positions()[c];
            sail.set_pin(c, p);
        }
        let mast = [Collider::Cylinder {
            a: rot * DVec3::new(0.0, 0.0, 0.2),
            b: rot * DVec3::new(0.0, 10.0, 0.2),
            radius: 0.2,
            friction: 0.35,
        }];
        let wind = UniformWind::new(rot * DVec3::new(2.5, 0.0, 15.0));
        let mut worst_c = f64::INFINITY;
        for _ in 0..180 {
            sail.step(1.0 / 60.0, &wind, &mast).unwrap();
            worst_c = worst_c.min(sail.min_collider_clearance(&mast));
        }
        (sail.positions().to_vec(), sail.last_aero_force_n(), worst_c)
    };

    let (pos0, force0, clear0) = run_sail(DQuat::IDENTITY);
    let (pos1, force1, clear1) = run_sail(q);

    assert!(clear0 >= -1e-9 && clear1 >= -1e-9, "mast penetration under rotation: {clear0:.6}, {clear1:.6}");
    for (i, (&p0, &p1)) in pos0.iter().zip(&pos1).enumerate() {
        let err = (p1 - q * p0).length();
        assert!(err < 1e-4, "sail vertex {i} broke 137.3 deg 3D rotation invariance: err={err:.6} m");
    }
    let f_err = (force1 - q * force0).length();
    assert!(f_err < 1e-2, "sail aero force broke 137.3 deg rotation invariance: err={f_err:.4} N");

    // Rope catenary + spar rotation invariance.
    let run_rope = |rot: DQuat| {
        let mut mat = RopeMaterial::hemp_rope();
        mat.breaking_load_n = None;
        let segs = 20;
        let mut rope =
            RopeBody::line(rot * DVec3::new(-4.0, 5.0, 0.0), rot * DVec3::new(4.0, 5.0, 0.0), segs, mat).unwrap();
        rope.set_gravity(rot * DEFAULT_GRAVITY);
        rope.set_pin(0, rot * DVec3::new(-3.2, 5.0, 0.0));
        rope.set_pin(segs, rot * DVec3::new(3.2, 5.0, 0.0));
        let spar = [Collider::Capsule {
            a: rot * DVec3::new(0.0, 3.6, -2.0),
            b: rot * DVec3::new(0.0, 3.6, 2.0),
            radius: 0.15,
            friction: 0.25,
        }];
        let wind = UniformWind::new(rot * DVec3::new(0.0, 0.0, 8.0));
        let mut worst_c = f64::INFINITY;
        for _ in 0..180 {
            rope.step(1.0 / 60.0, &wind, &spar, None).unwrap();
            worst_c = worst_c.min(rope.min_collider_clearance(&spar));
        }
        (rope.positions().to_vec(), rope.segment_tension_n(0), worst_c)
    };

    let (rpos0, rt0, rc0) = run_rope(DQuat::IDENTITY);
    let (rpos1, rt1, rc1) = run_rope(q);
    assert!(rc0 >= -1e-9 && rc1 >= -1e-9, "rope penetrated spar under rotation: {rc0:.6}, {rc1:.6}");
    for (i, (&p0, &p1)) in rpos0.iter().zip(&rpos1).enumerate() {
        assert!((p1 - q * p0).length() < 1e-4, "rope node {i} broke 137.3 deg rotation invariance");
    }
    assert!(libm::fabs(rt1 - rt0) < 1e-2, "rope tension broke rotation invariance: {rt0:.3} vs {rt1:.3}");
}

// ------------------------------------------------------------------------------------------------
// 4. Translation invariance at 100 km away (100_000.0 m).
// ------------------------------------------------------------------------------------------------
#[test]
fn hostile_translation_invariance_100km_away() {
    let offset = DVec3::new(100_000.0, -35_000.0, 100_000.0);

    let run = |shift: DVec3| {
        let mut sail = ClothBody::grid(
            4.0,
            3.0,
            6,
            4,
            DVec3::new(-2.0, 6.0, -0.35) + shift,
            DVec3::X,
            -DVec3::Y,
            ClothMaterial::sail_canvas(),
        )
        .unwrap();
        for c in 0..=6 {
            let p = sail.positions()[c];
            sail.set_pin(c, p);
        }
        let mast = [Collider::Cylinder {
            a: DVec3::new(0.0, 0.0, 0.2) + shift,
            b: DVec3::new(0.0, 10.0, 0.2) + shift,
            radius: 0.2,
            friction: 0.35,
        }];
        let wind = UniformWind::new(DVec3::new(2.0, 0.0, 14.0));
        let mut worst_c = f64::INFINITY;
        for _ in 0..180 {
            sail.step(1.0 / 60.0, &wind, &mast).unwrap();
            worst_c = worst_c.min(sail.min_collider_clearance(&mast));
        }

        let mut rope = RopeBody::line(
            DVec3::new(-3.0, 5.0, 0.0) + shift,
            DVec3::new(3.0, 5.0, 0.0) + shift,
            16,
            RopeMaterial::hemp_rope(),
        )
        .unwrap();
        rope.set_pin(0, DVec3::new(-2.5, 5.0, 0.0) + shift);
        rope.set_pin(16, DVec3::new(2.5, 5.0, 0.0) + shift);
        for _ in 0..180 {
            rope.step(1.0 / 60.0, &wind, &mast, None).unwrap();
        }
        (
            sail.positions().to_vec(),
            sail.last_aero_force_n(),
            worst_c,
            rope.positions().to_vec(),
            rope.segment_tension_n(0),
        )
    };

    let (sp0, sf0, sc0, rp0, rt0) = run(DVec3::ZERO);
    let (sp1, sf1, sc1, rp1, rt1) = run(offset);

    assert!(sc0 >= -1e-9 && sc1 >= -1e-9, "collider leak at 100 km: {sc0:.6} vs {sc1:.6}");
    for (i, (&p0, &p1)) in sp0.iter().zip(&sp1).enumerate() {
        let err = ((p1 - offset) - p0).length();
        assert!(err < 1e-4, "100 km cloth drift at vert {i}: err={err:.6} m");
    }
    assert!((sf1 - sf0).length() < 1e-2, "100 km aero force drift: {sf0:?} vs {sf1:?}");
    for (i, (&p0, &p1)) in rp0.iter().zip(&rp1).enumerate() {
        let err = ((p1 - offset) - p0).length();
        assert!(err < 1e-4, "100 km rope drift at node {i}: err={err:.6} m");
    }
    assert!(libm::fabs(rt1 - rt0) < 1e-2, "100 km rope tension drift: {rt0:.3} vs {rt1:.3}");
}

// ------------------------------------------------------------------------------------------------
// 5. Thin 2 cm mast cylinder tunneling & fast-moving pin sweep across a 2 cm spar.
// ------------------------------------------------------------------------------------------------
#[test]
fn hostile_thin_2cm_mast_tunneling_and_fast_yard_sweep() {
    // A. Cloth center vertex aligned at x = 0, z = -0.04 m driven at 40 m/s (+Z) into a thin
    //    2 cm radius (4 cm diameter) vertical mast cylinder at x = 0, z = 0 (substeps = 4).
    //    Without swept CCD, the particle jumps > 6 cm in one substep and tunnels cleanly behind
    //    the mast to z > +0.02 m!
    let mut mat = ClothMaterial::sail_canvas();
    mat.breaking_strength_n_m = None;
    let mut sail = ClothBody::grid(2.0, 2.0, 4, 4, DVec3::new(-1.0, 3.0, -0.04), DVec3::X, -DVec3::Y, mat).unwrap();
    sail.set_substeps(4).unwrap();
    // Pin top-left and top-right corners only so center column (x = 0) accelerates straight into mast.
    for c in [0, 4] {
        let p = sail.positions()[c];
        sail.set_pin(c, p);
    }

    let thin_mast = [Collider::Cylinder {
        a: DVec3::new(0.0, 0.0, 0.0),
        b: DVec3::new(0.0, 6.0, 0.0),
        radius: 0.02, // 2 cm thin mast!
        friction: 0.2,
    }];
    let gale = UniformWind::new(DVec3::new(0.0, 0.0, 40.0));
    let center_idx = 2 * 5 + 2; // x = 0.0, y = 2.0, initial z = -0.04

    for step in 0..120 {
        sail.step(1.0 / 60.0, &gale, &thin_mast).unwrap();
        let c_pos = sail.positions()[center_idx];
        assert!(sail.min_collider_clearance(&thin_mast) >= -1e-9, "cloth penetrated 2 cm mast at step {step}");
        // If x is still aligned with the mast centerline (|x| < 0.015), vertex must NOT have
        // tunneled through the mast onto the downwind +Z side!
        if libm::fabs(c_pos.x) < 0.015 {
            assert!(c_pos.z <= 0.0, "center vertex tunneled through 2 cm mast cylinder at step {step}: pos={c_pos:?}");
        }
    }

    // B. Fast-moving rope swept at 18 m/s directly across a thin 2 cm radius horizontal spar capsule.
    let mut rmat = RopeMaterial::hemp_rope();
    rmat.breaking_load_n = None;
    let mut rope = RopeBody::line(DVec3::new(-1.0, 2.0, -0.05), DVec3::new(1.0, 2.0, -0.05), 8, rmat).unwrap();
    rope.set_substeps(4).unwrap();
    rope.set_gravity(DVec3::ZERO);
    let thin_spar = [Collider::Capsule {
        a: DVec3::new(-2.0, 2.0, 0.0),
        b: DVec3::new(2.0, 2.0, 0.0),
        radius: 0.02, // 2 cm radius spar!
        friction: 0.2,
    }];
    // Sweep both end pins along +Z at 18 m/s (0.30 m/frame = 7.5 cm/substep > 4 cm diameter!).
    for step in 1..=20 {
        let z = -0.05 + (step as f64) * 0.06;
        rope.set_pin(0, DVec3::new(-1.0, 2.0, z));
        rope.set_pin(8, DVec3::new(1.0, 2.0, z));
        rope.step(1.0 / 60.0, &UniformWind::CALM, &thin_spar, None).unwrap();
        assert!(
            rope.min_collider_clearance(&thin_spar) >= -1e-9,
            "fast-swept rope penetrated 2 cm spar at step {step}"
        );
        // Midpoint node must be caught on the upwind (-Z) side of the spar, not tunneled past +Z!
        let mid = rope.positions()[4];
        assert!(mid.z <= 0.0, "fast-swept rope midpoint tunneled through 2 cm spar at step {step}: mid={mid:?}");
    }
}

// ------------------------------------------------------------------------------------------------
// 6. Extreme inputs: NaN poisoning, sudden 100% wet-to-dry, pinned-only, tiny triangles,
//    tearing cascade + ghost dihedral hinge, and bit-exact determinism.
// ------------------------------------------------------------------------------------------------
#[test]
fn hostile_extreme_inputs_wet_dry_tearing_cascade_and_determinism() {
    // A. NaN / Inf poisoning guards on wetness, pins, gravity, and rope external_forces.
    let mut cloth =
        ClothBody::grid(1.0, 1.0, 2, 2, DVec3::ZERO, DVec3::X, -DVec3::Y, ClothMaterial::wool_cape()).unwrap();
    cloth.set_wetness(0.5);
    cloth.set_wetness(f64::NAN);
    assert!(cloth.wetness().is_finite(), "set_wetness(NAN) poisoned cloth wetness");
    cloth.update_wetness(f64::INFINITY, f64::INFINITY, 0.0, 1.0);
    assert!(cloth.wetness().is_finite(), "update_wetness(INF, INF) poisoned cloth wetness");
    cloth.set_pin(0, DVec3::NAN);
    cloth.set_gravity(DVec3::NAN);
    cloth.step(1.0 / 60.0, &UniformWind::CALM, &[]).unwrap();
    for &p in cloth.positions() {
        assert!(p.is_finite(), "non-finite pin/gravity poisoned cloth positions: {p:?}");
    }

    let mut rope = RopeBody::line(DVec3::ZERO, DVec3::new(2.0, 0.0, 0.0), 4, RopeMaterial::hemp_rope()).unwrap();
    rope.set_wetness(0.5);
    rope.set_wetness(f64::NAN);
    assert!(rope.wetness().is_finite(), "set_wetness(NAN) poisoned rope wetness");
    rope.update_wetness(f64::INFINITY, f64::INFINITY, 0.0, 1.0);
    assert!(rope.wetness().is_finite(), "update_wetness(INF, INF) poisoned rope wetness");
    let nan_ext = vec![DVec3::NAN; 5];
    assert!(
        matches!(rope.step(1.0 / 60.0, &UniformWind::CALM, &[], Some(&nan_ext)), Err(ClothError::InvalidStep(_))),
        "RopeBody::step accepted NaN external_forces without returning InvalidStep"
    );

    // B. Sudden 100% wet-to-dry shock transitions mid-flight.
    let mut cape =
        ClothBody::grid(2.0, 1.5, 5, 4, DVec3::new(-1.0, 4.0, 0.0), DVec3::X, -DVec3::Y, ClothMaterial::wool_cape())
            .unwrap();
    for c in 0..=5 {
        let p = cape.positions()[c];
        cape.set_pin(c, p);
    }
    let wind = UniformWind::new(DVec3::new(0.0, 0.0, 15.0));
    for step in 0..120 {
        cape.set_wetness(if (step / 15) % 2 == 0 { 1.0 } else { 0.0 });
        cape.step(1.0 / 60.0, &wind, &[]).unwrap();
        for (&p, &v) in cape.positions().iter().zip(cape.velocities()) {
            assert!(p.is_finite() && v.is_finite(), "wet-to-dry shock produced non-finite state");
        }
    }

    // C. Pinned-only mesh (zero free mass) & tiny near-zero area valid triangle (area ~ 5e-7 m^2).
    let mut tiny = ClothBody::from_mesh(
        vec![DVec3::ZERO, DVec3::new(1e-3, 0.0, 0.0), DVec3::new(0.0, 1e-3, 0.0)],
        vec![[0, 1, 2]],
        ClothMaterial::silk_banner(),
    )
    .unwrap();
    for i in 0..3 {
        let p = tiny.positions()[i];
        tiny.set_pin(i, p);
    }
    tiny.step(1.0 / 60.0, &wind, &[]).unwrap();
    assert!(tiny.last_aero_force_n().is_finite() && tiny.min_collider_clearance(&[]) == f64::INFINITY);

    // D. Ghost dihedral hinge check on torn triangle:
    //    2 triangles (0,1,2) and (0,3,1) sharing hinge edge (0,1). Tear edge (1,2) so triangle 0
    //    is torn off while hinge edge (0,1) stays intact. Moving vertex 3 out of plane must NOT
    //    apply a ghost dihedral torque to detached triangle 0's vertex 2!
    let mut hinge_mat = ClothMaterial::sail_canvas();
    hinge_mat.bend_compliance = 1e-4; // very stiff bending so any ghost torque is obvious
    hinge_mat.breaking_strength_n_m = Some(10.0); // low breaking strength
    let mut diamond = ClothBody::from_mesh(
        vec![
            DVec3::new(0.0, 0.0, 0.0),
            DVec3::new(0.0, 1.0, 0.0),
            DVec3::new(-1.0, 0.5, 0.0),
            DVec3::new(1.0, 0.5, 0.0),
        ],
        vec![[0, 1, 2], [0, 3, 1]],
        hinge_mat,
    )
    .unwrap();
    diamond.set_gravity(DVec3::ZERO);
    diamond.set_pin(0, DVec3::new(0.0, 0.0, 0.0));
    diamond.set_pin(1, DVec3::new(0.0, 1.0, 0.0));
    // Pull vertex 2 strongly along -X to tear edges (0,2) and (1,2), detaching triangle 0 while hinge (0,1) stays intact.
    diamond.set_pin(2, DVec3::new(-1.5, 0.5, 0.0));
    diamond.set_pin(3, DVec3::new(1.0, 0.5, 0.0));
    diamond.step(1.0 / 60.0, &UniformWind::CALM, &[]).unwrap();
    assert!(diamond.active_triangles().len() == 1, "expected triangle 0 torn off, leaving 1 intact triangle");

    // Release vertex 2 at rest and fold vertex 3 to 90 deg (+Z); with triangle 0 torn, vertex 2 must stay completely still!
    diamond.unpin(2);
    let p2_before = diamond.positions()[2];
    diamond.set_pin(3, DVec3::new(0.0, 0.5, 1.0));
    diamond.step(1.0 / 60.0, &UniformWind::CALM, &[]).unwrap();
    let p2_drift = (diamond.positions()[2] - p2_before).length();
    assert!(
        p2_drift < 1e-9,
        "torn triangle vertex received ghost dihedral bending force from intact hinge: drift={p2_drift:.6} m"
    );

    // E. Bit-exact determinism across tearing cascade + hurricane wind.
    let run_tear = || {
        let mut mat = ClothMaterial::silk_banner();
        mat.breaking_strength_n_m = Some(80.0);
        let mut c = ClothBody::grid(2.0, 2.0, 5, 5, DVec3::new(-1.0, 3.0, 0.0), DVec3::X, -DVec3::Y, mat).unwrap();
        for idx in [0, 5, 30, 35] {
            let p = c.positions()[idx];
            c.set_pin(idx, p);
        }
        let gust = UniformWind::new(DVec3::new(5.0, 0.0, 35.0));
        for _ in 0..90 {
            c.step(1.0 / 60.0, &gust, &[]).unwrap();
        }
        for &p in c.positions() {
            assert!(p.is_finite());
        }
        c.positions().to_vec()
    };
    let a = run_tear();
    let b = run_tear();
    for (pa, pb) in a.iter().zip(&b) {
        assert_eq!(pa.x.to_bits(), pb.x.to_bits());
        assert_eq!(pa.y.to_bits(), pb.y.to_bits());
        assert_eq!(pa.z.to_bits(), pb.z.to_bits());
    }
}
