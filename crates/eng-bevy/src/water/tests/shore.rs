//! Waves at a beach, measured in the picture.

use super::*;
use eng_physics::{BodyKind, Layer, Shape};

/// Metres it rises per metre, about as steep as the beach of the live scene.
const SLOPE: f64 = 0.15;

/// How high the beach is at a place. It rises towards +x from the water's edge at x = 0.
fn beach(p: DVec3) -> f64 {
    p.x * SLOPE
}

fn windy(speed: f64) -> SeaState {
    let mut sea = wind::wind_sea(1);
    let wind = sea.wind.as_mut().unwrap();
    (wind.wind_speed_10m, wind.fetch, wind.heading_deg) = (speed, 40_000.0, 90.0);
    wind.swell.clear();
    sea
}

/// Only the beach, which is a wide and tilted box.
fn studio(sea: &SeaState) -> Studio {
    Studio::new(&fake_sim(), false, |data| {
        data.sea = Some(sea.clone());
        let mut beach = data.scenario.objects[0].clone();
        beach.name = "beach".into();
        (beach.model, beach.float) = (None, None);
        (beach.body.kind, beach.body.layer) = (BodyKind::Static, Layer::World);
        beach.body.shape = Shape::Box { half: Vec3::new(80.0, 1.0, 80.0) };
        let turn = DQuat::from_rotation_z(SLOPE.atan());
        beach.body.pose = Pose { position: turn * -DVec3::Y, rotation: turn };
        data.scenario.objects = vec![beach];
    })
}

/// A wave can't stand much higher than the water under it is deep, however hard it blows: it falls over. What is
/// left runs up the beach as a thin sheet. It once stood on the dry beach as a wall.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn no_wall_of_water_stands_on_the_beach() {
    let _alone = alone();
    let mut problems = Vec::new();
    for speed in [5.0, 10.0, 20.0] {
        let sea = windy(speed);
        let waves = Swell::new(&sea).significant as f64;
        let mut studio = studio(&sea);
        // Highest over the ground where it is dry without waves, over the still water by the depth there, and over
        // the sea's middle level where water still covers the beach.
        let (mut on_land, mut over_limit, mut run_up, mut crest) = (0f64, f64::MIN, 0f64, 0f64);
        for time in [30.0, 31.3, 32.9, 34.2] {
            studio.aim(DVec3::ZERO, DVec3::new(-6.0, 9.0, 22.0), Vec3::new(0.05, -0.45, -1.0), 0.9, time);
            let water = studio.shoot(WaterChecks { show_depth: true, ..default() }).water;
            let near: Vec<DVec3> =
                water.into_iter().flatten().filter(|p| p.x.abs() < 25.0 && p.z.abs() < 40.0).collect();
            assert!(near.len() > 50_000, "only {} pixels show water at the beach", near.len());
            for p in near {
                let ground = beach(p);
                if ground > 0.0 {
                    on_land = on_land.max(p.y - ground);
                    if p.y > ground + 0.01 {
                        run_up = run_up.max(ground);
                    }
                } else {
                    over_limit = over_limit.max(p.y + 0.8 * ground);
                    crest = crest.max(p.y);
                }
            }
        }
        println!(
            "{speed} m/s, waves of {waves:.2} m: {on_land:.2} m thick on land, runs up {run_up:.2} m, crests {crest:.2} m, \
             at most {over_limit:.2} m higher than 0.8 of the depth"
        );
        let faults = [
            (on_land > 0.2 * waves, "a wall of water stands on dry ground"),
            (over_limit > 0.25 * waves, "a wave is too high for its water"),
            (run_up > waves, "water runs too far up"),
            (crest < 0.4 * waves || run_up < 0.2 * waves, "the shore lies still"),
        ];
        problems.extend(faults.iter().filter(|(wrong, _)| *wrong).map(|(_, fault)| format!("at {speed} m/s {fault}")));
    }
    assert!(problems.is_empty(), "{problems:?}");
}

/// Seen from the beach, a sheet of heights is ever nearer the lower one looks. Under a wave that curls over it is
/// further away again.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn waves_curl_over_near_the_camera_without_holes() {
    let _alone = alone();
    let mut studio = studio(&windy(20.0));
    let (wide, high) = (studio.size.x as usize, studio.size.y as usize);
    let mut under = [0; 2];
    for time in [30.0, 31.1, 32.2, 33.3, 34.4, 35.5] {
        studio.aim(DVec3::ZERO, DVec3::new(1.0, 2.2, 0.0), Vec3::new(-1.0, -0.12, -0.3), 0.9, time);
        for (quality, under) in [Quality::Low, Quality::Medium].into_iter().zip(&mut under) {
            studio.app.insert_resource(crate::look::Look { quality, ..default() });
            let picture = studio.shoot(WaterChecks { show_depth: true, ..default() });
            // The beach isn't drawn here, so a hole shows nothing at all. The very edge of the water is ragged.
            let away = |p: DVec3| p.xz().distance(DVec2::new(1.0, 0.0));
            let deep = |p: &DVec3| beach(*p) < -0.3;
            let place = |x: usize, y: usize| picture.water[y * wide + x].filter(deep);
            let mut holes = Vec::new();
            for x in 0..wide {
                let column: Vec<_> = (0..high).map(|y| place(x, y)).collect();
                *under += (column.windows(2))
                    .filter(|two| matches!(two, [Some(a), Some(b)] if away(*b) > away(*a) + 0.15 && away(*b) < 25.0))
                    .count();
                let empty = |y: &usize| picture.empty[y * wide + x];
                holes.extend((1..high - 1).filter(empty).filter_map(|y| column[y - 1].and(column[y + 1])));
            }
            assert!(holes.is_empty(), "{quality:?} at {time} s has holes in the water at {holes:?}");
        }
    }
    println!("pixels at the edge of a curl: {} at low quality, {} at medium", under[0], under[1]);
    assert!(under[0] < 20, "water curls over at low quality");
    assert!(under[1] > 200, "no wave curls over");
}
