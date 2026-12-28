//! Waves at a beach, measured in the picture.

use super::*;
use crate::water::NoSplashes;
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
    sloping_studio(sea, SLOPE)
}

fn sloping_studio(sea: &SeaState, slope: f64) -> Studio {
    Studio::new(&fake_sim(), false, |data| {
        data.sea = Some(sea.clone());
        let mut beach = data.scenario.objects[0].clone();
        beach.name = "beach".into();
        (beach.model, beach.float) = (None, None);
        (beach.body.kind, beach.body.layer) = (BodyKind::Static, Layer::World);
        beach.body.shape = Shape::Box { half: Vec3::new(80.0, 1.0, 80.0) };
        let turn = DQuat::from_rotation_z(slope.atan());
        beach.body.pose = Pose { position: turn * -DVec3::Y, rotation: turn };
        data.scenario.objects = vec![beach];
    })
}

/// The beach is drawn too, all white.
fn white_beach(sea: &SeaState) -> Studio {
    painted_beach(sea, Color::WHITE)
}

fn painted_beach(sea: &SeaState, color: Color) -> Studio {
    let mut studio = studio(sea);
    let world = studio.app.world_mut();
    let pose = world.resource::<SceneData>().scenario.objects[0].body.pose;
    let mesh = world.resource_mut::<Assets<Mesh>>().add(Cuboid::new(160.0, 2.0, 160.0));
    let paint = StandardMaterial { base_color: color, unlit: true, ..default() };
    let paint = world.resource_mut::<Assets<StandardMaterial>>().add(paint);
    let place = Transform::from_translation(pose.position.as_vec3()).with_rotation(pose.rotation.as_quat());
    world.spawn((crate::scene::Thing::Object("beach".into()), Mesh3d(mesh), MeshMaterial3d(paint), place));
    studio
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

/// Two parts draw the water: one where the ground can show through, and one for all of the rest. No pixel may be empty
/// where they meet, and the rest has to be the simulation's water, as far from land.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn deep_water_at_a_shore_is_the_simulated_water() {
    let _alone = alone();
    let mut problems = Vec::new();
    for speed in [5.0, 20.0] {
        let sea = windy(speed);
        let ocean = GerstnerOcean::new(sea.clone()).unwrap();
        let deep = super::super::shore::parts(Swell::new(&sea).significant).x as f64 + 0.5;
        let mut studio = studio(&sea);
        for (eye, fov_deg) in [
            (DVec3::new(-20.0, 9.0, 4.0), 50.0),
            (DVec3::new(6.0, 3.0, 0.0), 50.0),
            (DVec3::new(-70.0, 14.0, 60.0), 60.0),
            (DVec3::new(12.0, 6.0, 20.0), 5.0),
        ] {
            let fov = f64::to_radians(fov_deg);
            for time in [30.0, 47.3] {
                // At the place where the two meet.
                let look = (DVec3::new(-deep / SLOPE, 0.0, 0.0) - eye).as_vec3();
                studio.aim(DVec3::ZERO, eye, look, fov, time);
                let picture = studio.shoot(WaterChecks { show_depth: true, ..default() });
                let turn = Transform::default().looking_to(look, Vec3::Y).rotation.as_dquat();
                let half = (fov / 2.0).tan();
                let gaps = (picture.empty.iter().enumerate())
                    .filter(|(i, empty)| {
                        let (x, y) = ((*i as u32 % WIDTH) as f64 + 0.5, (*i as u32 / WIDTH) as f64 + 0.5);
                        let right = (x / WIDTH as f64 * 2.0 - 1.0) * half * WIDTH as f64 / HEIGHT as f64;
                        let ray = turn * DVec3::new(right, (1.0 - y / HEIGHT as f64 * 2.0) * half, -1.0).normalize();
                        // Dry land is no gap: only what lies below the sea's middle level, or all where no beach is.
                        let to_beach = (beach(eye) - eye.y) / (ray.y - SLOPE * ray.x);
                        let covered = to_beach < 0.0 || beach(eye + ray * to_beach) < -0.05;
                        **empty && ray.y < -0.002 && covered
                    })
                    .count();
                let e = errors(&picture.water, &ocean, time, eye, fov, |p| beach(p) < -deep);
                println!(
                    "{speed} m/s from {eye:.0}, lens {fov_deg}, {time} s: {gaps} gaps, {} pixels of deep water off by \
                     at most {:.3} m, {:.0}% of what gate 5 allows",
                    e.count,
                    e.metres,
                    100.0 * e.used_up
                );
                assert!(e.count > 5_000, "too little deep water");
                if gaps > 0 || e.used_up > 1.0 {
                    problems.push((speed, eye, fov_deg, time, gaps, e.used_up));
                }
            }
        }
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

/// The film over the ground knows by itself how far the waves came. It must agree with the water: white ground is dark
/// where water has just been, and nowhere near as dark all over the beach.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn the_beach_is_wet_as_far_as_the_waves_came() {
    let _alone = alone();
    let sea = windy(20.0);
    let mut studio = white_beach(&sea);

    let mut shoot = |quality, time| {
        studio.app.insert_resource(crate::look::Look { quality, ..default() });
        studio.aim(DVec3::ZERO, DVec3::new(4.0, 14.0, 10.0), Vec3::new(0.0, -1.0, -0.7), 0.9, time);
        let water = studio.shoot(WaterChecks { show_depth: true, ..default() }).water;
        let light: Vec<f32> = studio.photograph().into_iter().map(|(.., pixel)| pixel[1]).collect();
        (water, light)
    };
    // From when a wave has come up until the water has run back.
    let mut been = vec![false; (WIDTH * HEIGHT) as usize];
    for time in [32.0, 32.7, 33.4, 34.1, 34.8, 35.5, 36.2] {
        let (water, _) = shoot(Quality::Medium, time);
        been.iter_mut().zip(water).for_each(|(been, now)| *been |= now.is_some());
    }
    let mut dark = |quality| {
        let (water, light) = shoot(quality, 36.9);
        let dry = || water.iter().zip(&light).zip(&been).filter(|((water, _), _)| water.is_none());
        let share = |been: bool| {
            let all = dry().filter(|(_, b)| **b == been).count();
            let dark = dry().filter(|((_, light), b)| **b == been && **light < 0.55).count();
            (all, dark as f32 / all.max(1) as f32)
        };
        (share(true), share(false))
    };
    let ((left, wet), (above, higher)) = dark(Quality::Medium);
    println!("{left} pixels where water has just been, {wet} of them dark. Of {above} others {higher}");
    assert!(left > 5_000 && above > 5_000, "the picture shows too little of the beach");
    assert!(wet > 0.97, "stones are dry where water has just been");
    assert!(higher < 0.6, "the whole beach is wet");
    assert!(dark(Quality::Low).0.1 < 0.01, "low quality still follows each wave");
}

/// Seen in light alone, the last film of water must be as dark as the wet stones beside it. The water once hid the
/// wet ground under it and drew a bright, jagged line along its edge.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn no_line_is_drawn_along_the_waters_edge() {
    let _alone = alone();
    let mut studio = white_beach(&windy(20.0));
    let wide = studio.size.x as usize;
    // While the water runs back, so the ground beside it is wet.
    let mut steps = Vec::new();
    for time in [35.5, 36.2, 36.9] {
        studio.aim(DVec3::ZERO, DVec3::new(4.0, 14.0, 10.0), Vec3::new(0.0, -1.0, -0.7), 0.9, time);
        let water = studio.shoot(WaterChecks { show_depth: true, ..default() }).water;
        studio.shoot(WaterChecks::default());
        let light: Vec<f32> = studio.photograph().into_iter().map(|(.., pixel)| pixel[1]).collect();
        for y in 0..water.len() / wide {
            // Three pixels to each side, because smoothing spreads a line.
            for x in 3..wide - 4 {
                let at = y * wide + x;
                if water[at].is_some() != water[at + 1].is_some() {
                    steps.push((light[at - 2] - light[at + 3]).abs());
                }
            }
        }
    }
    steps.sort_by(f32::total_cmp);
    let [middle, most] = [0.5, 0.9].map(|part| steps[(part * steps.len() as f32) as usize]);
    println!(
        "{} places at the edge, light differs by {middle} at half of them, and by {most} at one in ten",
        steps.len()
    );
    assert!(steps.len() > 300, "the picture shows too little of the water's edge");
    assert!(middle < 0.12 && most < 0.3, "a line runs along the water's edge");
}

/// On black ground, seen from low down, all light is mirrored sky. Where the water has just left, a film still fills
/// the gaps in some patches and mirrors it, and pebbles in between stay dark. It once was one dull gray.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn ground_that_the_water_just_left_mirrors_the_sky_in_patches() {
    let _alone = alone();
    let mut studio = painted_beach(&windy(20.0), Color::BLACK);
    let wide = studio.size.x as usize;
    let mut left = Vec::new();
    for time in [33.4, 34.1, 34.8, 35.5] {
        studio.aim(DVec3::ZERO, DVec3::new(6.0, 3.5, 10.0), Vec3::new(0.0, -0.3, -1.0), 0.4, time);
        let water = studio.shoot(WaterChecks { show_depth: true, ..default() }).water;
        studio.shoot(WaterChecks::default());
        let light: Vec<f32> = studio.photograph().into_iter().map(|(.., pixel)| pixel[1]).collect();
        // Three pixels beside the edge, because smoothing spreads it. The beach rises to the right.
        for at in (0..water.len()).filter(|at| at % wide + 4 < wide) {
            if water[at].is_some_and(|p| p.z > -15.0) && water[at + 1..at + 4].iter().all(Option::is_none) {
                left.push(light[at + 3]);
            }
        }
    }
    assert!(left.len() > 300, "the picture shows too little of the water's edge");
    left.sort_by(f32::total_cmp);
    let quarter = left.len() / 4;
    let mean = |of: &[f32]| of.iter().sum::<f32>() / of.len() as f32;
    let (dark, bright) = (mean(&left[..quarter]), mean(&left[left.len() - quarter..]));
    println!("{} places beside the water: light {dark} at the darkest quarter, {bright} at the brightest", left.len());
    assert!(bright > 0.013, "no wet ground mirrors the sky");
    assert!(dark < 0.2 * bright, "all of the wet ground is one mirror");
}

/// Near its top a wave is thin, so light comes through it from behind, and it is green there. It once was one dark
/// wall from its foot to its crest.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn a_rising_wave_is_light_and_green_at_its_top() {
    let _alone = alone();
    let mut studio = studio(&windy(20.0));
    let (mut top, mut foot) = (Vec::new(), Vec::new());
    for time in [37.6, 38.0, 38.4] {
        studio.aim(DVec3::ZERO, DVec3::new(1.0, 2.2, 0.0), Vec3::new(-1.0, -0.12, -0.3), 0.9, time);
        let water = studio.shoot(WaterChecks { show_depth: true, ..default() }).water;
        studio.shoot(WaterChecks::default());
        let light = studio.photograph();
        let near = water.iter().flatten().filter(|p| p.x > -30.0);
        let highest = near.map(|p| p.y).fold(0.0, f64::max);
        for (place, (.., [red, green, blue, _])) in water.iter().zip(light) {
            // Foam is grey.
            let Some(place) = place.filter(|p| p.x > -30.0 && green > 1.15 * red) else { continue };
            if place.y > 0.6 * highest {
                top.push((green, green / blue));
            } else if place.y < 0.3 * highest && beach(place) < -0.8 {
                foot.push((green, green / blue));
            }
        }
    }
    let middle = |of: &mut Vec<(f32, f32)>| {
        assert!(of.len() > 300, "the picture shows too little of a wave");
        of.sort_by(|a, b| a.0.total_cmp(&b.0));
        let light = of[of.len() / 2].0;
        of.sort_by(|a, b| a.1.total_cmp(&b.1));
        (light, of[of.len() / 2].1)
    };
    let (top, foot) = (middle(&mut top), middle(&mut foot));
    println!("green light and its share of blue: {top:?} at the top, {foot:?} at the foot");
    assert!(top.0 > 2.0 * foot.0, "a wave is as dark at its top as at its foot");
    assert!(top.1 > 1.03 * foot.1, "a wave is no greener at its top than at its foot");
}

/// Water runs up a dark beach with a thick white edge, and behind that foam lies in patches with clear water between
/// them. It once was the same thin foam everywhere, which looked like haze.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn foam_on_the_beach_has_a_white_edge_and_clear_gaps() {
    let _alone = alone();
    let mut studio = painted_beach(&windy(20.0), Color::BLACK);
    let wide = studio.size.x as usize;
    // Light in each square metre behind the edge, and in the first pixels of water.
    let (mut squares, mut edge) = (Vec::new(), Vec::new());
    // While it climbs, and then while it runs back.
    for time in [30.2, 30.4, 32.0, 32.7, 33.4] {
        let climbing = time < 31.0;
        studio.aim(DVec3::ZERO, DVec3::new(4.0, 14.0, 10.0), Vec3::new(0.0, -1.0, -0.7), 0.9, time);
        let water = studio.shoot(WaterChecks { show_depth: true, ..default() }).water;
        studio.shoot(WaterChecks::default());
        let light: Vec<f32> = studio.photograph().into_iter().map(|(.., pixel)| pixel[1]).collect();
        let mut sums = std::collections::BTreeMap::<_, (f32, u32)>::new();
        for (at, place) in water.iter().enumerate() {
            let Some(place) = place.filter(|p| beach(*p) > -0.3) else { continue };
            // The beach rises to the right.
            let first = at % wide + 10 < wide && water[at + 10].is_none();
            if first && climbing {
                edge.push(light[at]);
            } else if !first && !climbing {
                let sum = sums.entry((place.x.floor() as i32, place.z.floor() as i32)).or_default();
                *sum = (sum.0 + light[at], sum.1 + 1);
            }
        }
        squares.extend(sums.into_values().filter(|(_, n)| *n > 100).map(|(sum, n)| sum / n as f32));
    }
    assert!(squares.len() > 100 && edge.len() > 1000, "the picture shows too little water on the beach");
    let part = |of: &mut Vec<f32>, part: f32| {
        of.sort_by(f32::total_cmp);
        of[(part * of.len() as f32) as usize]
    };
    let (clear, usual, white) = (part(&mut squares, 0.1), part(&mut squares, 0.5), part(&mut squares, 0.9));
    let edge = part(&mut edge, 0.5);
    println!("light in a square metre: {clear}, {usual}, {white}. At the edge: {edge}");
    assert!(white > 5.0 * clear, "foam lies evenly over the beach");
    assert!(edge > 2.0 * usual, "the water's edge is not white while it climbs");
}

/// Where a wave falls over near the camera, mist and drops fly up, and the higher the wave the more. The air over it
/// once was empty.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn mist_flies_off_waves_that_fall_over() {
    let _alone = alone();
    let thrown = |speed, quality| {
        let mut studio = studio(&windy(speed));
        studio.app.insert_resource(crate::look::Look { quality, ..default() });
        let (mut covered, mut all) = (0, 0);
        // A whole wave, because a fall takes less than a third of it.
        for time in (0..12).map(|i| 30.0 + 0.6 * i as f64) {
            studio.aim(DVec3::ZERO, DVec3::new(-3.0, 3.0, 0.0), Vec3::new(-1.0, -0.12, -0.5), 0.9, time);
            let [with, without] = [false, true].map(|off| {
                studio.app.insert_resource(NoSplashes(off));
                studio.settle();
                studio.photograph()
            });
            // It lightens dark water and dims the red light where nothing is drawn.
            let changed = |a: f32, b: f32| (a - b).abs() > 0.25 * b.max(0.002);
            covered += with.iter().zip(&without).filter(|(a, b)| (0..3).any(|i| changed(a.2[i], b.2[i]))).count();
            all += with.len();
        }
        covered as f32 / all as f32
    };
    let (high, low, plain) = (thrown(20.0, Quality::Medium), thrown(5.0, Quality::Medium), thrown(20.0, Quality::Low));
    println!("it covers {high} of the picture at 20 m/s and {low} at 5 m/s, and {plain} at low quality");
    assert!(high > 0.007, "nothing flies off a wave that falls over");
    assert!(low < 0.4 * high, "small waves throw as much as high ones");
    // What is left there flies off crests in open water.
    assert!(plain < 0.25 * high, "low quality pays for it too");
}

/// The ground decides how a wave breaks. On a gentle beach it crumbles: it never hangs over. The same wave runs up a
/// steep beach much higher.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn the_beach_decides_how_waves_break() {
    let _alone = alone();
    let (wide, high) = (WIDTH as usize, HEIGHT as usize);
    // Pixels where a curl hides what is behind it, and the highest ground with water on it.
    let mut look = |slope: f64| {
        let mut studio = sloping_studio(&windy(20.0), slope);
        studio.app.insert_resource(crate::look::Look { quality: Quality::Medium, ..default() });
        // Where the water is about as deep as the waves are high.
        let surf = DVec3::new(1.0 - 1.0 / slope, 0.0, 0.0);
        let (mut under, mut top) = (0, 0.0f64);
        for time in [30.0, 31.1, 32.2, 33.3, 34.4, 35.5] {
            studio.aim(DVec3::ZERO, surf + DVec3::Y * 2.2, Vec3::new(-1.0, -0.12, -0.3), 0.9, time);
            let water = studio.shoot(WaterChecks { show_depth: true, ..default() }).water;
            let away = |p: DVec3| p.xz().distance(surf.xz());
            for x in 0..wide {
                let column: Vec<_> = (0..high).map(|y| water[y * wide + x]).collect();
                under += (column.windows(2))
                    .filter(|two| matches!(two, [Some(a), Some(b)] if away(*b) > away(*a) + 0.15 && away(*b) < 25.0))
                    .count();
            }
            studio.aim(DVec3::ZERO, DVec3::new(1.0 / slope, 30.0, 0.0), Vec3::new(0.0, -1.0, -0.01), 0.9, time);
            let water = studio.shoot(WaterChecks { show_depth: true, ..default() }).water;
            top = water.into_iter().flatten().map(|p| p.x * slope).fold(top, f64::max);
        }
        println!("rising {slope} per metre: {under} pixels at the edge of a curl, water up to {top:.2} m");
        (under, top)
    };
    let (gentle, usual, steep) = (look(0.03), look(SLOPE), look(0.5));
    assert!(gentle.0 * 10 < usual.0, "waves curl over on a gentle beach");
    assert!(gentle.1 < usual.1 && usual.1 * 1.5 < steep.1, "waves don't run up a steep beach further");
}
