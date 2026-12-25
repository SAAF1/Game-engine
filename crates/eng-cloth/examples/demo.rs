//! Runnable verification and timing demo for `eng-cloth`.
//!
//! Run with: `cargo run --release -p eng-cloth --example demo`

use eng_cloth::{ClothBody, ClothMaterial, Collider, EnvWind, RopeBody, RopeMaterial, UniformWind};
use eng_env::{Climate, Conditions, Environment, Surface};
use glam::DVec3;
use std::time::Instant;

fn main() {
    // 1. Hanging hemp rope catenary check.
    let mut rope_mat = RopeMaterial::hemp_rope();
    rope_mat.axial_rigidity_n = 5.0e7;
    rope_mat.bend_compliance = 0.0;
    rope_mat.damping = 2.5;
    let mut rope = RopeBody::line(DVec3::new(-6.0, 5.0, 0.0), DVec3::new(6.0, 5.0, 0.0), 40, rope_mat).unwrap();
    rope.set_substeps(16).unwrap();
    rope.set_pin(0, DVec3::new(-5.0, 5.0, 0.0));
    rope.set_pin(40, DVec3::new(5.0, 5.0, 0.0));
    let t0 = Instant::now();
    for _ in 0..600 {
        rope.step(1.0 / 60.0, &UniformWind::CALM, &[], None).unwrap();
    }
    let rope_us = t0.elapsed().as_secs_f64() * 1e6 / 600.0;
    let sag = 5.0 - rope.positions()[20].y;
    println!(
        "Rope catenary (40 segments, 16 substeps): sag = {sag:.4} m, end tension = {:.2} N, step = {rope_us:.1} us",
        rope.segment_tension_n(0)
    );

    // 2. 20x16 canvas sail (357 verts, 640 tris) in eng-env gale wind against a mast capsule.
    let env = Environment::new(
        Climate {
            surface: Surface::Sea,
            changes: eng_env::Changes::default(),
            timeline: vec![Conditions {
                hour: 0.0,
                wind_speed_10m: 20.0,
                wind_heading_deg: 180.0,
                gustiness: 1.0,
                cloud_cover: 0.6,
                rain_mm_h: 2.0,
                clear_visibility_m: 15_000.0,
                temperature_c: 14.0,
                humidity: 0.8,
            }],
        },
        7,
    )
    .unwrap();
    let mut sail = ClothBody::grid(
        8.0,
        6.0,
        20,
        16,
        DVec3::new(-4.0, 14.0, -0.4),
        DVec3::X,
        -DVec3::Y,
        ClothMaterial::sail_canvas(),
    )
    .unwrap();
    for c in 0..=20 {
        let p = sail.positions()[c];
        sail.set_pin(c, p);
    }
    let mast = [Collider::Capsule {
        a: DVec3::new(0.0, 0.0, 0.25),
        b: DVec3::new(0.0, 22.0, 0.25),
        radius: 0.25,
        friction: 0.35,
    }];

    let t1 = Instant::now();
    let mut worst_clearance = f64::INFINITY;
    for step in 0..180 {
        let moment = env.at(step as f64 / 60.0);
        let wind = EnvWind::new(&moment, 0.0);
        sail.step(1.0 / 60.0, &wind, &mast).unwrap();
        worst_clearance = worst_clearance.min(sail.min_collider_clearance(&mast));
    }
    let sail_us = t1.elapsed().as_secs_f64() * 1e6 / 180.0;
    println!(
        "Sail in 20 m/s gale ({} verts, 8 substeps): aero force = {:.1} N, min mast clearance = {worst_clearance:.5} m, step = {sail_us:.1} us",
        sail.vertex_count(),
        sail.last_aero_force_n().length()
    );
}
