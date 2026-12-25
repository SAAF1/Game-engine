//! Runnable verification and timing demo for `eng-material`.
//!
//! Run with: `cargo run --release -p eng-material --example demo`

use eng_material::{
    BeamOutcome, BeamSupport, ContactShape, CrossSection, EnvironmentState, Impact, MaterialProfile, StructuralBeam,
    SurfaceOutcome, evaluate_surface_impact,
};
use glam::{DVec2, DVec3};
use std::time::Instant;

fn main() {
    let dry = EnvironmentState::default();
    let wet = EnvironmentState { wetness: 1.0, temperature_c: 12.0 };
    let icy = EnvironmentState { wetness: 1.0, temperature_c: -5.0 };

    // 1. White oak railing chopped by a hatchet, then pushed.
    let mut railing = StructuralBeam::new(
        MaterialProfile::white_oak(),
        CrossSection::Rectangular { width_m: 0.07, depth_m: 0.07 },
        1.5,
        BeamSupport::SimplySupported,
        31,
    )
    .unwrap();
    let hatchet = Impact {
        contact_point: DVec3::new(0.75, 0.035, 0.0),
        surface_normal: DVec3::Y,
        strike_direction: -DVec3::Y,
        striker_mass_kg: 0.85,
        relative_speed_m_s: 14.0,
        shape: ContactShape::SharpEdge {
            blade_length_m: 0.08,
            wedge_half_angle_rad: 12.0_f64.to_radians(),
            edge_radius_m: 0.0004,
        },
    };
    println!(
        "White oak railing (70x70 mm, 1.5 m): undamaged break load = {:.0} N",
        railing.undamaged_breaking_force_n(0.75, dry)
    );
    for swing in 1..=4 {
        if let BeamOutcome::Notched { added_depth_m, total_depth_m, remaining_strength_ratio, .. } =
            railing.apply_impact(0.75, &hatchet, dry).unwrap()
        {
            println!(
                "  Hatchet swing {swing}: +{:.1} mm (total {:.1} mm), remaining strength = {:.0}%",
                added_depth_m * 1e3,
                total_depth_m * 1e3,
                remaining_strength_ratio * 100.0
            );
        }
    }
    let push = railing.apply_static_force(0.75, 4_000.0, dry).unwrap();
    if let BeamOutcome::Snapped { break_axial_m, splinters, .. } = push {
        println!(
            "  4 kN lateral push -> SNAPPED at x = {break_axial_m:.2} m with {} grain-aligned splinters",
            splinters.len()
        );
    }

    // 2. Mild steel vs cast bronze denting under identical 108 J hammer blow.
    let hammer = Impact {
        contact_point: DVec3::ZERO,
        surface_normal: DVec3::Z,
        strike_direction: -DVec3::Z,
        striker_mass_kg: 1.5,
        relative_speed_m_s: 12.0,
        shape: ContactShape::BluntSphere { radius_m: 0.025 },
    };
    for mat in [MaterialProfile::mild_steel(), MaterialProfile::cast_bronze()] {
        if let SurfaceOutcome::PlasticDent(dent) =
            evaluate_surface_impact(&mat, dry, &hammer, 0.012, DVec2::ONE, DVec2::ZERO).unwrap()
        {
            println!(
                "108 J hammer on 12 mm {}: dent depth = {:.2} mm, crater radius = {:.1} mm, plastic energy = {:.1} J",
                mat.name,
                dent.depth_m * 1e3,
                dent.radius_m * 1e3,
                dent.plastic_energy_j
            );
        }
    }

    // 3. Granite slab shatter & timing benchmark.
    let granite = MaterialProfile::granite();
    let boulder = Impact {
        striker_mass_kg: 15.0,
        relative_speed_m_s: 25.0,
        shape: ContactShape::BluntSphere { radius_m: 0.08 },
        ..hammer
    };
    let t0 = Instant::now();
    let mut shard_count = 0;
    for _ in 0..10_000 {
        if let SurfaceOutcome::BrittleShatter { fragments, .. } =
            evaluate_surface_impact(&granite, dry, &boulder, 0.08, DVec2::ONE, DVec2::new(0.1, -0.05)).unwrap()
        {
            shard_count = fragments.len();
        }
    }
    let us_per_shatter = t0.elapsed().as_secs_f64() * 1e6 / 10_000.0;
    println!(
        "Granite 8 cm slab shatter: {shard_count} mass-conserving convex shards in {us_per_shatter:.2} us / impact"
    );

    // 4. Environment coupling (dry -> wet -> icy oak friction).
    let oak = MaterialProfile::white_oak();
    println!(
        "White oak friction: dry = {:.2}, wet = {:.2}, icy = {:.2}",
        oak.effective(dry).friction,
        oak.effective(wet).friction,
        oak.effective(icy).friction
    );
}
