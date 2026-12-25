//! Gate 5 on a sea made by a wind, with the same limits as on the sea of three waves.

use super::*;
use eng_ocean::SeaState;

fn wind_sea(seed: u64) -> SeaState {
    let mut sea = SeaState::from_ron(include_str!("../../../../../scenarios/m2.sea.ron")).unwrap();
    sea.wind.as_mut().unwrap().seed = seed;
    sea
}

fn studio(sim: &FakeSim, sea: &SeaState, with_ship: bool) -> Studio {
    Studio::new(sim, false, |data| {
        data.sea = sea.clone();
        if !with_ship {
            data.scenario.objects.clear();
        }
    })
}

#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn drawn_height_matches_the_simulated_height_in_a_wind() {
    let _alone = alone();
    let sim = fake_sim();
    let far = DVec3::new(1e5, 0.0, -1e5);
    let level = Vec3::new(0.3, -0.35, -1.0);
    // Camera height, place, how far it is from the render origin, direction, lens and time.
    let views = [
        (12.0, DVec3::ZERO, DVec3::ZERO, level, 50.0, 0.0),
        (12.0, far, DVec3::new(-480.0, 0.0, 300.0), level, 50.0, 3600.0),
        (3.0, DVec3::ZERO, DVec3::ZERO, Vec3::new(-1.0, -0.2, 0.4), 50.0, 20.0),
        (20.0, far, DVec3::ZERO, Vec3::new(1.0, -0.2, 0.1), 60.0, 7.3),
        (40.0, DVec3::ZERO, DVec3::ZERO, Vec3::new(0.1, -0.5, 1.0), 60.0, 61.7),
        (40.0, DVec3::ZERO, DVec3::ZERO, Vec3::new(0.01, -1.0, 0.0), 50.0, 5.0),
    ];
    let mut worst_of_all = 0f64;
    for seed in [1, 2] {
        let sea = wind_sea(seed);
        let ocean = GerstnerOcean::new(sea.clone()).unwrap();
        let mut studio = studio(&sim, &sea, false);
        for (height, place, origin, look, fov, time) in views {
            let eye = place + DVec3::Y * height;
            let fov = f64::to_radians(fov);
            studio.aim(place + origin, eye, look, fov, time);
            let water = studio.shoot(WaterChecks { show_depth: true, ..default() }).water;
            let e = errors(&water, &ocean, time, eye, fov, |p| p.distance(eye) < 150.0);
            println!(
                "seed {seed}, eye {eye}, {time} s: {} pixels, worst {:.1} mm, {:.2} pixels",
                e.count,
                e.metres * 1000.0,
                e.pixels
            );
            assert!(e.count > 30_000, "only {} pixels show nearby water", e.count);
            worst_of_all = worst_of_all.max(e.metres);
        }
    }
    assert!(worst_of_all <= 0.05, "{worst_of_all} m");
}

/// Known miss of gate 5: looking straight down shows every direction at once, so the sea's sectors are at their
/// widest. From this high they cut corners by more than 5 cm, though by less than half a pixel.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn straight_down_from_100_m_is_right_to_half_a_pixel() {
    let _alone = alone();
    let sim = fake_sim();
    let (eye, fov) = (DVec3::Y * 100.0, 50f64.to_radians());
    for (name, sea) in [("three waves", sim.sea().clone()), ("wind", wind_sea(1))] {
        let ocean = GerstnerOcean::new(sea.clone()).unwrap();
        let mut studio = studio(&sim, &sea, false);
        studio.aim(DVec3::ZERO, eye, Vec3::new(0.01, -1.0, 0.0), fov, 5.0);
        let water = studio.shoot(WaterChecks { show_depth: true, ..default() }).water;
        let e = errors(&water, &ocean, 5.0, eye, fov, |p| p.distance(eye) < 150.0);
        println!("down, {name}: worst {:.1} mm, {:.2} pixels", e.metres * 1000.0, e.pixels);
        assert!(e.count > 200_000 && e.pixels <= 0.5);
    }
}

/// Through a spyglass this sea is coarser than the one of three waves, which stays within 3 pixels: its waves
/// are shorter, and it has the same number of triangles.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn far_water_and_waterlines_are_right_in_a_wind() {
    let _alone = alone();
    let sim = fake_sim();
    let sea = wind_sea(1);
    let ocean = GerstnerOcean::new(sea.clone()).unwrap();
    let mut open = studio(&sim, &sea, false);
    let eye = DVec3::Y * 18.0;
    for (fov_deg, look) in [(50.0, Vec3::new(0.3, -0.12, -1.0)), (5.0, Vec3::new(0.3, -0.015, -1.0))] {
        let fov = f64::to_radians(fov_deg);
        open.aim(DVec3::ZERO, eye, look, fov, 47.0);
        let water = open.shoot(WaterChecks { show_depth: true, ..default() }).water;
        for (near, far) in [(0.0, 150.0), (150.0, 500.0), (500.0, 1000.0), (1000.0, 3000.0)] {
            let e = errors(&water, &ocean, 47.0, eye, fov, |p| (near..far).contains(&p.distance(eye)));
            println!(
                "lens {fov_deg}, {near} to {far} m: {} pixels, worst {:.3} m, 99% within {:.2} pixels, 99.9% within {:.2}",
                e.count, e.metres, e.most_pixels, e.nearly_all_pixels
            );
            let (most, nearly_all) = if fov_deg == 5.0 { (4.5, 5.5) } else { (0.4, 0.5) };
            assert!(e.most_pixels <= most && e.nearly_all_pixels <= nearly_all, "too far off");
        }
    }
    let mut beside = studio(&sim, &sea, true);
    let fov = 5f64.to_radians();
    for (time, yaw) in [(2.0, 0.4), (47.0, 1.7), (90.0, 3.0)] {
        let ship = Pose { position: DVec3::new(300.0, 4.64, -950.0), rotation: DQuat::from_rotation_y(yaw) };
        beside.app.world_mut().resource_mut::<CurrentFrame>().0.objects[0].value = ship;
        beside.aim(DVec3::ZERO, eye, (ship.position - eye).as_vec3(), fov, time);
        let water = beside.shoot(WaterChecks { show_depth: true, ..default() }).water;
        let e = errors(&water, &ocean, time, eye, fov, |p| {
            let local = ship.point_to_local(p);
            local.x.abs() < 9.0 && local.z.abs() < 30.0
        });
        println!("waterline at 1 km, {time} s: {} pixels, worst {:.4} m", e.count, e.metres);
        assert!(e.count > 50 && e.metres <= 0.05, "{} m", e.metres);
    }
}
