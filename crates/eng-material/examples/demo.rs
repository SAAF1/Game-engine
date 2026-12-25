//! Runnable verification and timing demo for `eng-material`.
//!
//! Run with: `cargo run --release -p eng-material --example demo`

use eng_material::{
    BeamOutcome, BeamSupport, ContactShape, CrossSection, EnvironmentState, Impact, MaterialProfile, StructuralBeam,
    SurfaceOutcome, evaluate_surface_impact,
};
use glam::{DVec2, DVec3};
use std::hint::black_box;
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
        "1. White oak railing (70x70 mm, 1.5 m): undamaged break load = {:.0} N",
        railing.undamaged_breaking_force_n(0.75, dry)
    );
    for swing in 1..=4 {
        if let BeamOutcome::Notched { added_depth_m, total_depth_m, remaining_strength_ratio, .. } =
            railing.apply_impact(0.75, &hatchet, dry).unwrap()
        {
            println!(
                "   Hatchet swing {swing}: +{:.1} mm (total {:.1} mm), remaining strength = {:.0}%",
                added_depth_m * 1e3,
                total_depth_m * 1e3,
                remaining_strength_ratio * 100.0
            );
        }
    }
    let push = railing.apply_static_force(0.75, 4_000.0, dry).unwrap();
    if let BeamOutcome::Snapped { break_axial_m, splinters, .. } = push {
        println!(
            "   4 kN lateral push -> SNAPPED at x = {break_axial_m:.2} m with {} grain-aligned splinters",
            splinters.len()
        );
    }

    // 2. Circular Scots pine cantilever mast tip overload -> base snap.
    let mast_section = CrossSection::Circular { diameter_m: 0.24 };
    let mut mast =
        StructuralBeam::new(MaterialProfile::scots_pine(), mast_section, 6.0, BeamSupport::Cantilever, 31).unwrap();
    println!(
        "2. Circular Scots pine mast (d = 0.24 m, L = 6.0 m, cantilever): S = {:.3e} m^3, tip break load = {:.0} N",
        mast_section.effective_section_modulus(0.0),
        mast.undamaged_breaking_force_n(6.0, dry)
    );
    let yardarm_hit = Impact {
        contact_point: DVec3::new(6.0, 0.0, 0.0),
        surface_normal: DVec3::Z,
        strike_direction: -DVec3::Z,
        striker_mass_kg: 120.0,
        relative_speed_m_s: 12.0,
        shape: ContactShape::BluntSphere { radius_m: 0.15 },
    };
    if let BeamOutcome::Snapped { break_axial_m, pieces, splinters, .. } =
        mast.apply_impact(6.0, &yardarm_hit, dry).unwrap()
    {
        println!(
            "   8.64 kJ tip impact -> SNAPPED at base x = {break_axial_m:.2} m (pieces: {:.1} kg + {:.1} kg, {} splinters)",
            pieces[0].mass_kg,
            pieces[1].mass_kg,
            splinters.len()
        );
    }

    // 3. Ductile mild-steel stanchion permanent plastic bend (yield < sigma < ultimate).
    let mut stanchion = StructuralBeam::new(
        MaterialProfile::mild_steel(),
        CrossSection::Circular { diameter_m: 0.05 },
        1.2,
        BeamSupport::Cantilever,
        25,
    )
    .unwrap();
    let maul = Impact {
        contact_point: DVec3::new(1.0, 0.0, 0.0),
        surface_normal: DVec3::Z,
        strike_direction: -DVec3::Z,
        striker_mass_kg: 2.0,
        relative_speed_m_s: 6.5,
        shape: ContactShape::BluntSphere { radius_m: 0.03 },
    };
    if let BeamOutcome::PlasticBend { axial_m, permanent_bend_rad, peak_stress_pa, dent_depth_m } =
        stanchion.apply_impact(1.0, &maul, dry).unwrap()
    {
        println!(
            "3. Mild-steel stanchion (d = 50 mm, 42.3 J maul): PLASTIC BEND at x = {axial_m:.2} m, bend = {:.2} deg, stress = {:.0} MPa, dent = {:.2} mm (intact = {})",
            permanent_bend_rad.to_degrees(),
            peak_stress_pa * 1e-6,
            dent_depth_m * 1e3,
            !stanchion.is_broken()
        );
    }

    // 4. Mild steel vs cast bronze denting under identical 108 J hammer blow.
    let hammer = Impact {
        contact_point: DVec3::ZERO,
        surface_normal: DVec3::Z,
        strike_direction: -DVec3::Z,
        striker_mass_kg: 1.5,
        relative_speed_m_s: 12.0,
        shape: ContactShape::BluntSphere { radius_m: 0.025 },
    };
    println!("4. 108 J hammer blow on 12 mm metal plates:");
    for mat in [MaterialProfile::mild_steel(), MaterialProfile::cast_bronze()] {
        if let SurfaceOutcome::PlasticDent(dent) =
            evaluate_surface_impact(&mat, dry, &hammer, 0.012, DVec2::ONE, DVec2::ZERO).unwrap()
        {
            println!(
                "   {}: dent depth = {:.2} mm, crater radius = {:.1} mm, plastic energy = {:.1} J",
                mat.name,
                dent.depth_m * 1e3,
                dent.radius_m * 1e3,
                dent.plastic_energy_j
            );
        }
    }

    // 5. Brittle spectrum under identical 25 J thrown rock (25 cm slab).
    let rock = Impact {
        contact_point: DVec3::ZERO,
        surface_normal: DVec3::Z,
        strike_direction: -DVec3::Z,
        striker_mass_kg: 0.5,
        relative_speed_m_s: 10.0,
        shape: ContactShape::BluntSphere { radius_m: 0.04 },
    };
    println!("5. Brittle spectrum under 25 J rock throw (1 m x 1 m, 25 cm slab):");
    for mat in [MaterialProfile::soda_lime_glass(), MaterialProfile::limestone(), MaterialProfile::granite()] {
        match evaluate_surface_impact(&mat, dry, &rock, 0.25, DVec2::ONE, DVec2::ZERO).unwrap() {
            SurfaceOutcome::BrittleShatter { fragments, total_fracture_area_m2 } => {
                println!(
                    "   {}: SHATTERED into {} convex shards (fracture area = {:.2} m^2)",
                    mat.name,
                    fragments.len(),
                    total_fracture_area_m2
                );
            }
            SurfaceOutcome::BrittleChip { chip_depth_m, chip_mass_kg } => {
                println!(
                    "   {}: CHIPPED (depth = {:.2} mm, chip mass = {:.3} g)",
                    mat.name,
                    chip_depth_m * 1e3,
                    chip_mass_kg * 1e3
                );
            }
            SurfaceOutcome::ElasticRebound { peak_pressure_pa, .. } => {
                println!("   {}: ELASTIC REBOUND (peak pressure = {:.1} MPa)", mat.name, peak_pressure_pa * 1e-6);
            }
            other => println!("   {}: {other:?}", mat.name),
        }
    }

    // 6. Environment coupling & granular crater depth ordering.
    let oak = MaterialProfile::white_oak();
    println!(
        "6. Environment coupling: white oak friction dry = {:.2}, wet = {:.2}, icy = {:.2}",
        oak.effective(dry).friction,
        oak.effective(wet).friction,
        oak.effective(icy).friction
    );
    let boot = Impact {
        contact_point: DVec3::ZERO,
        surface_normal: DVec3::Y,
        strike_direction: -DVec3::Y,
        striker_mass_kg: 80.0,
        relative_speed_m_s: 2.0,
        shape: ContactShape::FlatFace { area_m2: 0.03 },
    };
    let snow_env = EnvironmentState { wetness: 0.0, temperature_c: -3.0 };
    for (label, mat, env) in [
        ("packed_snow (-3 C)", MaterialProfile::packed_snow(), snow_env),
        ("wet_mud (wet clay)", MaterialProfile::earth_clay(), wet),
        ("dry_clay", MaterialProfile::earth_clay(), dry),
    ] {
        if let SurfaceOutcome::GranularCrater { depth_m, displaced_mass_kg, .. } =
            evaluate_surface_impact(&mat, env, &boot, 0.6, DVec2::new(2.0, 2.0), DVec2::ZERO).unwrap()
        {
            println!(
                "   80 kg bootstep on {label}: depth = {:.1} mm, displaced = {:.2} kg",
                depth_m * 1e3,
                displaced_mass_kg
            );
        }
    }

    // 7. Release-mode microsecond timings across all core solvers.
    let steel = MaterialProfile::mild_steel();
    let granite = MaterialProfile::granite();
    let boulder = Impact {
        striker_mass_kg: 15.0,
        relative_speed_m_s: 25.0,
        shape: ContactShape::BluntSphere { radius_m: 0.08 },
        ..hammer
    };

    const N_FAST: u32 = 100_000;
    const N_SHATTER: u32 = 10_000;

    let t_dent = Instant::now();
    for _ in 0..N_FAST {
        let res = evaluate_surface_impact(
            black_box(&steel),
            black_box(dry),
            black_box(&hammer),
            black_box(0.012),
            black_box(DVec2::ONE),
            black_box(DVec2::ZERO),
        )
        .unwrap();
        black_box(res);
    }
    let us_per_dent = t_dent.elapsed().as_secs_f64() * 1e6 / f64::from(N_FAST);

    let fresh_railing = StructuralBeam::new(
        MaterialProfile::white_oak(),
        CrossSection::Rectangular { width_m: 0.07, depth_m: 0.07 },
        1.5,
        BeamSupport::SimplySupported,
        31,
    )
    .unwrap();
    let t_beam = Instant::now();
    for _ in 0..N_FAST {
        let mut b = black_box(fresh_railing.clone());
        let res = b.apply_impact(black_box(0.75), black_box(&hatchet), black_box(dry)).unwrap();
        black_box(res);
    }
    let us_per_notch = t_beam.elapsed().as_secs_f64() * 1e6 / f64::from(N_FAST);

    let t_shatter = Instant::now();
    let mut shard_count = 0;
    for _ in 0..N_SHATTER {
        let res = evaluate_surface_impact(
            black_box(&granite),
            black_box(dry),
            black_box(&boulder),
            black_box(0.08),
            black_box(DVec2::ONE),
            black_box(DVec2::new(0.1, -0.05)),
        )
        .unwrap();
        if let SurfaceOutcome::BrittleShatter { ref fragments, .. } = res {
            shard_count = fragments.len();
        }
        black_box(res);
    }
    let us_per_shatter = t_shatter.elapsed().as_secs_f64() * 1e6 / f64::from(N_SHATTER);

    println!("7. Release timings:");
    println!("   Metal Hertz/Brinell denting:  {us_per_dent:.3} us / impact");
    println!("   Wood hatchet notch + beam:    {us_per_notch:.3} us / impact (incl. 31-station clone)");
    println!("   Granite {shard_count}-shard convex shatter: {us_per_shatter:.2} us / impact");
}
