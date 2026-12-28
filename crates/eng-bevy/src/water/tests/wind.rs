//! Gate 5 on a sea made by a wind, with the limits of 2026-12-27 in SPEC-M1, see [`used_up`].

use super::super::{SeaPiece, SeaWork};
use super::*;
use eng_ocean::SeaState;

pub fn wind_sea(seed: u64) -> SeaState {
    let mut sea = SeaState::from_ron(include_str!("../../../../../scenarios/m2.sea.ron")).unwrap();
    sea.wind.as_mut().unwrap().seed = seed;
    sea
}

fn studio(sim: &FakeSim, sea: &SeaState, with_ship: bool) -> Studio {
    sized_studio(UVec2::new(WIDTH, HEIGHT), sim, sea, with_ship)
}

fn sized_studio(size: UVec2, sim: &FakeSim, sea: &SeaState, with_ship: bool) -> Studio {
    let mut studio = Studio::sized(size, sim, false, |data| {
        data.sea = Some(sea.clone());
        without_ground(data);
        if !with_ship {
            data.scenario.objects.clear();
        }
    });
    // Whatever is tested here is also drawn with motion vectors, as smoothing over several frames needs them.
    let world = studio.app.world_mut();
    let camera = world.query_filtered::<Entity, With<SceneCamera>>().single(world).unwrap();
    world.entity_mut(camera).insert(bevy::core_pipeline::prepass::MotionVectorPrepass);
    studio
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
        (44.0, DVec3::ZERO, DVec3::ZERO, Vec3::new(0.01, -1.0, 0.0), 60.0, 5.0),
        (46.0, DVec3::ZERO, DVec3::ZERO, Vec3::new(0.01, -1.0, 0.0), 60.0, 5.0),
        (70.0, DVec3::ZERO, DVec3::ZERO, Vec3::new(0.3, -1.0, 0.2), 50.0, 33.0),
        (100.0, DVec3::ZERO, DVec3::ZERO, Vec3::new(0.01, -1.0, 0.0), 50.0, 5.0),
        (100.0, far, DVec3::ZERO, Vec3::new(0.01, -1.0, 0.0), 60.0, 90.0),
        (130.0, DVec3::ZERO, DVec3::ZERO, Vec3::new(0.4, -1.0, 0.0), 50.0, 12.0),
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
                "seed {seed}, eye {eye}, {time} s: {} pixels, worst {:.1} mm, {:.0}% of the limit",
                e.count,
                e.metres * 1000.0,
                e.used_up * 100.0
            );
            assert!(e.count > 30_000, "only {} pixels show nearby water", e.count);
            worst_of_all = worst_of_all.max(e.used_up);
        }
    }
    assert!(worst_of_all <= 1.0, "{worst_of_all} of the limit");
}

/// Far away, and right beside a ship 1 km away: through a spyglass, and as a mesh through a normal lens.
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
                "lens {fov_deg}, {near} to {far} m: {} pixels, worst {:.3} m, 99% within {:.2} pixels, 99.9% within {:.2}, {:.0}% of the limit",
                e.count,
                e.metres,
                e.most_pixels,
                e.nearly_all_pixels,
                e.used_up * 100.0
            );
            assert!(e.used_up <= 1.0, "too far off");
        }
    }
    // Without a spyglass the ship is small, so that needs a large picture.
    let mut small = studio(&sim, &sea, true);
    let mut large = sized_studio(UVec2::new(WIDTH, HEIGHT) * 4, &sim, &sea, true);
    for (time, yaw, fov) in [(2.0, 0.4, 5f64), (47.0, 1.7, 5.0), (90.0, 3.0, 5.0), (2.0, 0.4, 22.0), (47.0, 1.7, 22.0)]
    {
        let beside = if fov > 20.0 { &mut large } else { &mut small };
        let fov = fov.to_radians();
        let ship = Pose { position: DVec3::new(300.0, 4.64, -950.0), rotation: DQuat::from_rotation_y(yaw) };
        beside.app.world_mut().resource_mut::<CurrentFrame>().0.objects[0].value = ship;
        beside.aim(DVec3::ZERO, eye, (ship.position - eye).as_vec3(), fov, time);
        let water = beside.shoot(WaterChecks { show_depth: true, ..default() }).water;
        let e = errors(&water, &ocean, time, eye, fov, |p| {
            let local = ship.point_to_local(p);
            local.x.abs() < 9.0 && local.z.abs() < 30.0
        });
        println!(
            "waterline at 1 km, {time} s, lens {:.0}: {} pixels, worst {:.4} m",
            fov.to_degrees(),
            e.count,
            e.metres
        );
        assert!(e.count > 50 && e.metres <= 0.05, "{} m", e.metres);
    }
}

/// A light wind raises no wave long enough to move a ship. Its water must still not be a sheet of glass.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn a_light_wind_ruffles_the_water() {
    let _alone = alone();
    let sim = fake_sim();
    // How much neighbouring pixels differ, on average, compared with how bright they are.
    let grain = |sea: &SeaState| {
        let mut studio = studio(&sim, sea, false);
        let world = studio.app.world_mut();
        world.spawn((
            DirectionalLight { illuminance: 1e5, ..default() },
            Transform::from_xyz(1.0, 1.0, -1.0).looking_at(Vec3::ZERO, Vec3::Y),
        ));
        studio.aim(DVec3::ZERO, DVec3::Y * 4.0, Vec3::new(0.3, -0.5, -1.0), 50f64.to_radians(), 12.0);
        studio.settle();
        let picture = studio.photograph();
        let (mut change, mut whole) = (0.0, 0.0);
        for pair in picture.windows(2).filter(|pair| pair[0].1 == pair[1].1) {
            let [before, here] = [&pair[0], &pair[1]].map(|(.., pixel)| f64::from(pixel[1]));
            change += (here - before).abs();
            whole += here;
        }
        change / whole
    };
    let mut light_wind = wind_sea(1);
    let wind = light_wind.wind.as_mut().unwrap();
    (wind.wind_speed_10m, wind.fetch) = (4.0, 1000.0);
    wind.swell.clear();
    assert!(wind.waves().is_empty());
    let (light, strong) = (grain(&light_wind), grain(&wind_sea(1)));
    println!("neighbouring pixels differ by {light:.4} in a light wind, {strong:.4} in a strong one");
    assert!(light > 0.2 * strong, "{light} and {strong}");
}

/// Foam of three ages is as white in all as the measured share, which foam of one age has. A strong wind adds grey
/// streaks to that, and a calm has neither.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn foam_of_three_ages_is_as_white_as_measured() {
    let _alone = alone();
    let sim = fake_sim();
    let mut found = Vec::new();
    for speed in [2.0, 18.0] {
        let mut sea = wind_sea(1);
        sea.wind.as_mut().unwrap().wind_speed_10m = speed;
        let mut studio = studio(&sim, &sea, false);
        studio.app.world_mut().spawn((
            DirectionalLight { illuminance: 1e5, ..default() },
            Transform::from_xyz(0.3, 1.0, -0.2).looking_at(Vec3::ZERO, Vec3::Y),
        ));
        // How much of the water is white, and how much is grey. Without the sun's single points, which are as bright as
        // foam.
        found.push([SeaPiece::Foam.bit(), SeaPiece::Ages.bit(), 0].map(|without| {
            studio.app.insert_resource(SeaWork { without: without | SeaPiece::Glints.bit(), ..default() });
            let mut pixels = Vec::new();
            for time in [12.0, 47.0, 95.0] {
                studio.aim(DVec3::ZERO, DVec3::Y * 60.0, Vec3::new(0.01, -1.0, 0.0), 60f64.to_radians(), time);
                studio.shoot(WaterChecks::default());
                pixels.extend(studio.photograph().iter().map(|(.., pixel)| pixel[1]));
            }
            pixels
        }));
    }
    let share = |bright: &[f32], from: f32, to: f32| {
        bright.iter().filter(|b| (from..to).contains(*b)).count() as f64 / bright.len() as f64
    };
    let [bare, one_age, three] = &found[1];
    let part = |bright: &[f32], part: f64| {
        let mut sorted = bright.to_vec();
        sorted.sort_by(f32::total_cmp);
        sorted[(part * sorted.len() as f64) as usize]
    };
    // Not the very brightest pixels: those are glints of the sun. Hardly any bare water is as bright as `grey`.
    let (grey, white) = (part(bare, 0.995), 0.5 * (part(bare, 0.5) + part(one_age, 0.995)));
    let whites = [one_age, three].map(|p| share(p, white, f32::MAX));
    let greys = [one_age, three].map(|p| share(p, grey, white));
    println!("white: {whites:.4?}, grey: {greys:.4?} with one age and with three");
    assert!((whites[1] / whites[0] - 1.0).abs() < 0.25, "{whites:?}");
    assert!(greys[1] > 1.2 * greys[0], "{greys:?}");
    let (bare, three) = (&found[0][0], &found[0][2]);
    assert!(bare == three, "a calm has foam: {}", differing(bare, three));
}

/// Where and how much pixels of the three pictures of [`foam_of_three_ages_is_as_white_as_measured`] differ.
fn differing(before: &[f32], after: &[f32]) -> String {
    let one = before.len() / 3;
    // Not `before - after > 0`: something that isn't a number differs too.
    let other: Vec<_> = (0..before.len()).filter(|&at| before[at] != after[at]).collect();
    let by = |at: &usize| (before[*at] - after[*at]).abs();
    let worst = other.iter().max_by(|a, b| by(a).total_cmp(&by(b)));
    let each = [0, 1, 2].map(|picture| other.iter().filter(|&at| at / one == picture).count());
    let worst = worst.map(|&at| (at / one, at % one, before[at], after[at]));
    let mean = other.iter().map(by).sum::<f32>() / other.len() as f32;
    format!(
        "{} and {} values, {each:?} of {one} differ in each picture, by {mean} on average, \
         most (picture, pixel, without and with foam): {worst:?}",
        before.len(),
        after.len()
    )
}

/// The mesh has to know which side of the water the eye is on, as a ray for each pixel does. From below, the light of
/// the wrong side would give another picture.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn the_sea_seen_from_below_is_the_same_on_the_mesh() {
    let _alone = alone();
    let sim = fake_sim();
    let mut studio = studio(&sim, &wind_sea(1), false);
    studio.app.world_mut().spawn((
        DirectionalLight { illuminance: 1e5, ..default() },
        Transform::from_xyz(1.0, 1.0, -1.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    studio.aim(DVec3::ZERO, DVec3::Y * -6.0, Vec3::new(0.3, 0.6, -1.0), 50f64.to_radians(), 12.0);
    let [mesh, rays] = [false, true].map(|rays| {
        studio.app.insert_resource(SeaWork { rays, ..default() });
        let water = studio.shoot(WaterChecks { show_depth: true, ..default() }).water;
        assert!(water.iter().flatten().count() > 100_000, "the water fills the picture");
        studio.app.insert_resource(WaterChecks::default());
        studio.settle();
        studio.photograph()
    });
    let (mut change, mut whole) = (0.0, 0.0);
    for (here, there) in mesh.iter().zip(&rays) {
        let [here, there] = [here, there].map(|(.., pixel)| f64::from(pixel[1]));
        change += (here - there).abs();
        whole += there;
    }
    println!("the mesh differs from the rays by {:.4} of the light", change / whole);
    assert!(whole > 0.0 && change < 0.05 * whole, "{change} of {whole}");
}

/// Rays need other things from the points than the mesh. Waves that stand still right after rays had no mesh to stand
/// on, and a Mac ran out of memory making one.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn waves_can_stand_still_after_any_other_way_to_draw_them() {
    let _alone = alone();
    let sim = fake_sim();
    let sea = wind_sea(1);
    let ocean = GerstnerOcean::new(sea.clone()).unwrap();
    let mut studio = studio(&sim, &sea, false);
    let (eye, fov) = (DVec3::Y * 12.0, 50f64.to_radians());
    studio.aim(DVec3::ZERO, eye, Vec3::new(0.3, -0.35, -1.0), fov, 12.0);
    let still = SeaWork { frozen: true, ..default() };
    let rays = SeaWork { rays: true, ..default() };
    let ways = [
        ("the mesh", SeaWork::default()),
        ("rays", rays),
        ("a second look less", SeaWork { without_second_look: true, ..rays }),
        ("each pixel", SeaWork { added_up_per_pixel: true, ..default() }),
        ("no kept waves", SeaWork { added_up: true, ..default() }),
    ];
    for (name, work) in ways {
        for (step, work) in
            [("before", work), ("standing still", still), ("still with rays", SeaWork { rays: true, ..still })]
        {
            studio.app.insert_resource(work);
            let water = studio.shoot(WaterChecks { show_depth: true, ..default() }).water;
            let e = errors(&water, &ocean, 12.0, eye, fov, |p| p.distance(eye) < 150.0);
            println!("{name}, {step}: {} pixels, {:.0}% of the limit", e.count, e.used_up * 100.0);
            // Adding up the waves for each pixel uses a rougher mesh of its own.
            let rough = step == "before" && work.added_up_per_pixel;
            assert!(e.count > 30_000 && (rough || e.used_up <= 1.0), "{name}, {step}: {} of the limit", e.used_up);
        }
    }
}

/// Gate 5's own measurement, at 1080 lines. Run it with `-- --nocapture` for the table.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn open_water_in_a_wind_is_right_through_every_lens() {
    let rows = measure_open_water(&[("wind", wind_sea(1))], &[2.5, 5.0, 20.0, 35.0, 50.0], DVec3::ZERO);
    let wrong = rows.iter().filter(|row| row.used_up > 1.0).count();
    assert!(wrong == 0, "{wrong} of {} views fail", rows.len());
}

/// Gate 5 again, from a light breeze to a gale, and with young, steep waves near a coast.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn drawn_height_matches_in_other_winds() {
    let _alone = alone();
    let sim = fake_sim();
    let mut worst = 0f64;
    for (speed, fetch, swell) in [(4.0, 20e3, true), (8.0, 100e3, true), (18.0, 20e3, false), (20.0, 500e3, false)] {
        let mut sea = wind_sea(3);
        let wind = sea.wind.as_mut().unwrap();
        (wind.wind_speed_10m, wind.fetch) = (speed, fetch);
        if !swell {
            wind.swell.clear();
        }
        let ocean = GerstnerOcean::new(sea.clone()).unwrap();
        let mut studio = studio(&sim, &sea, false);
        for (height, look) in [(15.0, Vec3::new(0.3, -0.35, -1.0)), (60.0, Vec3::new(0.2, -1.0, 0.0))] {
            let (eye, fov) = (DVec3::Y * height, 55f64.to_radians());
            studio.aim(DVec3::ZERO, eye, look, fov, 40.0);
            let water = studio.shoot(WaterChecks { show_depth: true, ..default() }).water;
            let e = errors(&water, &ocean, 40.0, eye, fov, |p| p.distance(eye) < 150.0);
            println!(
                "{speed} m/s over {fetch} m, from {height} m up: worst {:.1} mm, {:.0}% of the limit",
                e.metres * 1000.0,
                e.used_up * 100.0
            );
            assert!(e.count > 30_000);
            worst = worst.max(e.used_up);
        }
    }
    assert!(worst <= 1.0, "{worst} of the limit");
}

#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn no_crest_is_skipped_in_a_wind() {
    first_water(&[("wind", wind_sea(1))], 3001, 20);
}

#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn water_holds_still_in_a_wind() {
    holds_still(&wind_sea(1));
}

#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn water_beside_a_hull_is_exact_in_a_wind() {
    for home in [DVec3::ZERO, FAR_AWAY] {
        let wrong = measure_beside_a_hull(&[("wind", wind_sea(1))], 4, home);
        assert!(wrong.is_empty(), "{wrong:?}");
    }
}

#[test]
#[ignore = "5 minutes, for REQ-gate-5-water.md"]
fn open_water_in_a_wind_is_right_100_km_out() {
    let rows = measure_open_water(&[("wind", wind_sea(1))], &[2.5, 5.0, 50.0], FAR_AWAY);
    assert!(rows.iter().all(|row| row.used_up <= 1.0));
}

#[test]
#[ignore = "9 minutes, for REQ-gate-5-water.md"]
fn open_water_in_other_winds() {
    let seas = [
        ("30 m/s, 1500 km", 30.0, 1500e3),
        ("15 m/s, 10 km", 15.0, 10e3),
        ("20 m/s, 20 km", 20.0, 20e3),
        ("20 m/s, 500 km", 20.0, 500e3),
    ];
    let seas = seas.map(|(name, speed, fetch)| {
        let mut sea = wind_sea(1);
        let wind = sea.wind.as_mut().unwrap();
        (wind.wind_speed_10m, wind.fetch) = (speed, fetch);
        (name, sea)
    });
    let rows = measure_open_water(&seas, &[2.5, 5.0, 50.0], DVec3::ZERO);
    let wrong = rows.iter().filter(|row| row.used_up > 1.0).count();
    assert!(wrong == 0, "{wrong} of {} views fail", rows.len());
}

/// The sea of the physics gates, which has the test sea's waves twice as high.
#[test]
#[ignore = "a measurement, for REQ-gate-5-water.md"]
fn open_water_in_the_rough_test_sea() {
    let sea = include_str!("../../../../../sandboxes/naval/scenarios/m1_rough.sea.ron");
    let rows = measure_open_water(&[("rough", SeaState::from_ron(sea).unwrap())], &[2.5, 5.0, 50.0], DVec3::ZERO);
    assert!(rows.iter().all(|row| row.used_up <= 1.0));
}

/// Straight down lies just below the picture's lower edge, between its middle and a corner. The rings that are missing
/// there would leave water metres off.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn a_rolled_camera_that_looks_steeply_down_sees_true_water() {
    let _alone = alone();
    let sim = fake_sim();
    let sea = wind_sea(1);
    let ocean = GerstnerOcean::new(sea.clone()).unwrap();
    let mut studio = studio(&sim, &sea, false);
    let fov = 50f64.to_radians();
    let (y, x) = ((fov / 2.0).tan(), (fov / 2.0).tan() * f64::from(WIDTH) / f64::from(HEIGHT));
    // The camera's own direction that has to point straight down, and a turn that does it.
    let down = DVec3::new(0.5 * x, -1.02 * y, -1.0).normalize();
    let turn = DQuat::from_rotation_y(0.7) * DQuat::from_rotation_arc(down, DVec3::NEG_Y);
    for height in [12.0, 20.0, 70.0] {
        let eye = DVec3::Y * height;
        studio.aim(DVec3::ZERO, eye, Vec3::NEG_Z, fov, 9.0);
        let world = studio.app.world_mut();
        let mut camera = world.query_filtered::<&mut Transform, With<SceneCamera>>().single_mut(world).unwrap();
        camera.rotation = turn.as_quat();
        let water = studio.shoot(WaterChecks { show_depth: true, ..default() }).water;
        let e = errors(&water, &ocean, 9.0, eye, fov, |p| p.distance(eye) < 150.0);
        println!("rolled, {height} m up: {} pixels, worst {:.1} mm", e.count, e.metres * 1000.0);
        assert!(e.count > 100_000 && e.used_up <= 1.0, "{} of the limit", e.used_up);
    }
}

#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn open_water_in_a_storm_is_right() {
    let storm = SeaState::from_ron(include_str!("../../../../../scenarios/storm.sea.ron")).unwrap();
    let rows = measure_open_water(&[("storm", storm)], &[2.5, 5.0, 20.0, 35.0], DVec3::ZERO);
    assert!(rows.iter().all(|row| row.used_up <= 1.0));
}

/// Waves of about 8 m, the highest of any scene, as measured in a wind and gathered into long rows.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn open_water_in_a_high_storm_is_right() {
    let storm = SeaState::from_ron(include_str!("../../../../../scenarios/seas_storm.sea.ron")).unwrap();
    let mut gathered = storm.clone();
    gathered.wind.as_mut().unwrap().rows = 1.0;
    let seas = [("seas_storm", storm), ("seas_storm in rows", gathered)];
    let rows = measure_open_water(&seas, &[2.5, 20.0], DVec3::ZERO);
    assert!(rows.iter().all(|row| row.used_up <= 1.0));
}
