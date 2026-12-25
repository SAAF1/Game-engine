//! Gates 5 and 9: renders the water and measures the pixels. Needs a GPU or Lavapipe.

use super::{Prepared, WaterChecks, WaterPlugin, hulls, sea::Swell, sea_terms, water_depth};
use crate::{
    bevy_plugins,
    models::{ModelPlugin, SceneStatus},
    scene::*,
};
use bevy::{
    app::ScheduleRunnerPlugin,
    camera::{CameraProjection, Hdr, RenderTarget},
    core_pipeline::{
        prepass::{DepthPrepass, NormalPrepass},
        tonemapping::Tonemapping,
    },
    log::LogPlugin,
    prelude::*,
    render::{
        RenderPlugin,
        render_resource::{TextureFormat, TextureUsages},
        view::window::screenshot::{Screenshot, ScreenshotCaptured},
    },
    window::ExitCondition,
    winit::WinitPlugin,
};
use eng_assets::MaskMesh;
use eng_core::{DQuat, DVec3, Pose};
use eng_ocean::{GerstnerOcean, WaterSurface};
use eng_sim::{Frame, Named, SimApi, fake::FakeSim};
use std::{
    f64::consts::TAU,
    path::Path,
    sync::{Arc, Mutex, MutexGuard},
};

const SCENARIO: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../scenarios/fake.scenario.ron");
const WIDTH: u32 = 640;
const HEIGHT: u32 = 360;

/// One at a time: together they would only slow each other down.
fn alone() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(|broken| broken.into_inner())
}

struct Studio {
    app: App,
    target: Handle<Image>,
}

/// World position of the water in each pixel, or `None` where something else is.
type Water = Vec<Option<DVec3>>;

struct Picture {
    water: Water,
    /// Pixels where nothing at all was drawn.
    empty: Vec<bool>,
}

/// Far brighter in red than anything in the scene.
const NOTHING: LinearRgba = LinearRgba::rgb(77.0, 0.0, 0.0);

impl Studio {
    /// Draws `sim`'s water, and its ships too if `with_ships`.
    fn new(sim: &FakeSim, with_ships: bool, change: impl FnOnce(&mut SceneData)) -> Self {
        let mut data = SceneData::new(sim, Path::new(SCENARIO), true).unwrap();
        change(&mut data);
        let mut app = App::new();
        app.add_plugins((
            bevy_plugins()
                .set(WindowPlugin { primary_window: None, exit_condition: ExitCondition::DontExit, ..default() })
                .set(RenderPlugin { synchronous_pipeline_compilation: true, ..default() })
                .disable::<LogPlugin>()
                .disable::<WinitPlugin>(),
            ScheduleRunnerPlugin::default(),
            crate::shaders::WatchShaders,
            WaterPlugin,
        ));
        app.insert_resource(ClearColor(NOTHING.into()));
        app.insert_resource(data).insert_resource(CurrentFrame(sim.frame().clone())).init_resource::<Origin>();
        if with_ships {
            app.add_plugins((ScenePlugin, ModelPlugin));
        }
        let mut image = Image::new_target_texture(WIDTH, HEIGHT, TextureFormat::Rgba16Float, None);
        image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
        let target = app.world_mut().resource_mut::<Assets<Image>>().add(image);
        app.world_mut().spawn((
            SceneCamera,
            Camera3d::default(),
            Hdr,
            Tonemapping::None,
            Msaa::Off,
            // The game's camera has these for ambient occlusion, and water has to be left out of them too.
            (DepthPrepass, NormalPrepass),
            RenderTarget::Image(target.clone().into()),
        ));
        app.finish();
        app.cleanup();
        app.update();
        while with_ships && *app.world().resource::<SceneStatus>() != SceneStatus::Ready {
            assert!(!matches!(app.world().resource(), SceneStatus::Failed(_)), "the ship can't be drawn");
            app.update();
        }
        Self { app, target }
    }

    fn shoot(&mut self, checks: WaterChecks) -> Picture {
        self.app.insert_resource(checks);
        (0..4).for_each(|_| self.app.update());
        let picture = Arc::new(Mutex::new(None));
        let into = picture.clone();
        self.app.world_mut().spawn(Screenshot::image(self.target.clone())).observe(
            move |captured: On<ScreenshotCaptured>| {
                *into.lock().unwrap() = Some(captured.image.clone().try_into_dynamic().unwrap().to_rgba32f());
            },
        );
        let picture = (0..200)
            .find_map(|_| {
                self.app.update();
                picture.lock().unwrap().take()
            })
            .expect("no picture arrived");
        let problems = self.app.world().resource::<crate::shaders::ShaderProblems>().list();
        assert!(problems.is_empty(), "{problems:?}");

        let world = self.app.world_mut();
        let origin = world.resource::<Origin>().0;
        let (camera, lens) =
            world.query_filtered::<(&Transform, &Projection), With<SceneCamera>>().single(world).unwrap();
        let Projection::Perspective(lens) = lens else { panic!("expected a perspective camera") };
        let half_height = (lens.fov as f64 / 2.0).tan();
        let half_width = half_height * WIDTH as f64 / HEIGHT as f64;
        let (eye, turn) = (camera.translation.as_dvec3() + origin, camera.rotation.as_dquat().normalize());
        let empty = picture.pixels().map(|p| p.0[0] == NOTHING.red && p.0[3] == NOTHING.alpha).collect();
        let water = picture
            .enumerate_pixels()
            .map(|(x, y, pixel)| {
                let right = (x as f64 + 0.5) / WIDTH as f64 * 2.0 - 1.0;
                let up = 1.0 - (y as f64 + 0.5) / HEIGHT as f64 * 2.0;
                water_depth(pixel.0).map(|d| eye + turn * DVec3::new(right * half_width, up * half_height, -1.0) * d)
            })
            .collect();
        Picture { water, empty }
    }
}

fn fake_sim() -> FakeSim {
    FakeSim::load(Path::new(SCENARIO)).unwrap()
}

#[test]
fn ships_in_view_come_first() {
    let hull = hulls::pack(&curvy_mask(), None, &mut Vec::new()).unwrap();
    // Nine close by but behind the camera, then one far ahead. Only eight fit.
    let ships: Vec<_> = (0..10).map(|i| (i, if i == 9 { -900.0 } else { 100.0 + i as f64 })).collect();
    let frame = Frame {
        objects: (ships.iter())
            .map(|(i, z)| Named { name: i.to_string(), value: Pose { position: DVec3::Z * *z, ..Pose::IDENTITY } })
            .collect(),
        ..default()
    };
    let prepared =
        Prepared { swell: Swell::new(&default()), hulls: ships.iter().map(|(i, _)| (i.to_string(), hull)).collect() };
    let view = PerspectiveProjection::default().compute_frustum(&GlobalTransform::IDENTITY);
    let terms = sea_terms(&prepared, &CurrentFrame(frame), &Origin::default(), default(), Vec3::ZERO, Some(&view));
    assert_eq!(terms.hull_count, 8);
    // Where the camera is, seen from each ship.
    let places: Vec<f32> = (terms.hulls.iter()).map(|h| h.ship_from_render.w_axis.z).collect();
    assert_eq!(places, [900.0, -100.0, -101.0, -102.0, -103.0, -104.0, -105.0, -106.0]);
}

/// Gate 5.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn drawn_height_matches_the_simulated_height() {
    let _alone = alone();
    let sim = fake_sim();
    let ocean = GerstnerOcean::new(sim.sea().clone()).unwrap();
    let mut studio = Studio::new(&sim, false, |data| data.scenario.objects.clear());

    let far = DVec3::new(1e5, 0.0, -1e5);
    // Camera, then render origin. The last two see the same water across a shift of the origin.
    let views = [
        (DVec3::Y * 12.0, DVec3::ZERO, 0.0),
        (DVec3::Y * 12.0, DVec3::Y * 12.0, 7.3),
        (far + DVec3::Y * 12.0, far, 3600.0),
        (far + DVec3::new(480.0, 12.0, 90.0), far, 61.7),
        (far + DVec3::new(480.0, 12.0, 90.0), far + DVec3::new(1000.0, 0.0, 0.0), 61.7),
    ];
    let mut pictures = Vec::new();
    for (eye, origin, time) in views {
        let world = studio.app.world_mut();
        world.resource_mut::<Origin>().0 = origin;
        world.resource_mut::<CurrentFrame>().0.time = time;
        let mut camera = world.query_filtered::<&mut Transform, With<SceneCamera>>().single_mut(world).unwrap();
        *camera =
            Transform::from_translation((eye - origin).as_vec3()).looking_to(Vec3::new(0.3, -0.35, -1.0), Vec3::Y);
        let water = studio.shoot(WaterChecks { show_depth: true, ..default() }).water;

        let errors: Vec<f64> = (water.iter().flatten())
            .filter(|p| p.distance(eye) < 150.0)
            .map(|p| (p.y - ocean.sample(p.x, p.z, time).height).abs())
            .collect();
        let worst = errors.iter().copied().fold(0.0, f64::max);
        println!("eye {eye}, origin {origin}: {} pixels, worst {:.1} mm", errors.len(), worst * 1000.0);
        assert!(errors.len() > 50_000, "only {} pixels show nearby water", errors.len());
        assert!(worst <= 0.05, "{worst} m");
        pictures.push(water);
    }
    let moved = (pictures[3].iter().zip(&pictures[4]))
        .filter_map(|(a, b)| Some((*a)?.distance((*b)?)))
        .zip(pictures[3].iter().flatten())
        .filter(|(_, p)| p.distance(views[3].0) < 150.0)
        .map(|(moved, _)| moved)
        .fold(0.0, f64::max);
    println!("moving the origin moved the water by up to {:.1} mm", moved * 1000.0);
    assert!(moved <= 0.05, "{moved} m");
}

/// Share of a full turn the volume takes up around `p`, about 1 inside and 0 outside. Slow and
/// simple on purpose, and nothing like the way the shader does it.
fn winding(mask: &MaskMesh, p: DVec3) -> f64 {
    let solid_angle = |t: &[u32; 3]| {
        let [a, b, c] = t.map(|i| mask.vertices[i as usize].as_dvec3() - p);
        let (la, lb, lc) = (a.length(), b.length(), c.length());
        2.0 * a.dot(b.cross(c)).atan2(la * lb * lc + a.dot(b) * lc + b.dot(c) * la + c.dot(a) * lb)
    };
    (mask.triangles.iter().map(solid_angle).sum::<f64>() / (2.0 * TAU)).abs()
}

fn distance_to_surface(mask: &MaskMesh, p: DVec3) -> f64 {
    let nearest = |t: &[u32; 3]| {
        let [a, b, c] = t.map(|i| mask.vertices[i as usize].as_dvec3());
        let n = (b - a).cross(c - a).normalize_or_zero();
        let flat = p - n * (p - a).dot(n);
        let over = [(a, b), (b, c), (c, a)].iter().all(|(u, v)| (*v - *u).cross(flat - *u).dot(n) >= 0.0);
        let edge = |u: DVec3, v: DVec3| {
            p.distance(u + (v - u) * ((p - u).dot(v - u) / (v - u).length_squared()).clamp(0.0, 1.0))
        };
        if over { p.distance(flat) } else { edge(a, b).min(edge(b, c)).min(edge(c, a)) }
    };
    mask.triangles.iter().map(nearest).fold(f64::INFINITY, f64::min)
}

struct Count {
    /// Water pixels drawn inside the volume.
    wet: usize,
    /// Water pixels outside the volume that disappeared.
    missing: usize,
    hidden: usize,
    drawn: usize,
    /// Pixels where hiding the water left a hole instead of showing what is behind it.
    holes: usize,
}

fn count(mask: &MaskMesh, ship: Pose, with: &Picture, without: &Picture) -> Count {
    let holes = with.empty.iter().zip(&without.empty).filter(|(with, without)| **with && !**without).count();
    let (with, without) = (&with.water, &without.water);
    let (low, high) = (mask.vertices.iter())
        .fold((DVec3::INFINITY, DVec3::NEG_INFINITY), |(low, high), v| (low.min(v.as_dvec3()), high.max(v.as_dvec3())));
    let inside = |p: DVec3| {
        let local = ship.point_to_local(p);
        // Most water is nowhere near, and the exact test is slow.
        if (local - local.clamp(low, high)).length() > 0.02 {
            return Some(false);
        }
        // Right at the surface, rounding may decide either way.
        if distance_to_surface(mask, local) < 0.02 { None } else { Some(winding(mask, local) > 0.5) }
    };
    let mut count = Count { wet: 0, missing: 0, hidden: 0, drawn: with.iter().flatten().count(), holes };
    for (with, without) in with.iter().zip(without) {
        count.wet += with.is_some_and(|p| inside(p) == Some(true)) as usize;
        let Some(before) = without else { continue };
        let gone = with.is_none_or(|p| p.distance(*before) > 0.1);
        count.hidden += gone as usize;
        count.missing += (gone && inside(*before) == Some(false)) as usize;
    }
    count
}

/// Gate 9, with the ship drawn.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn no_water_inside_a_moving_hull() {
    let _alone = alone();
    let mut sim = fake_sim();
    let mask = sim.model("hull").unwrap().interior_mask.clone().unwrap();
    let mut studio = Studio::new(&sim, true, |_| {});
    let mut leaked_without_mask = 0;
    for time in [1.0, 2.5, 4.4, 9.0] {
        while sim.frame().time < time {
            sim.step().unwrap();
        }
        let ship = sim.frame().objects[0].value;
        studio.app.insert_resource(CurrentFrame(sim.frame().clone()));
        for camera in ["outside", "deck", "below"] {
            studio.app.insert_resource(ActiveCamera(camera.into()));
            let without = studio.shoot(WaterChecks { show_depth: true, ignore_hulls: true });
            let with = studio.shoot(WaterChecks { show_depth: true, ignore_hulls: false });
            let Count { wet, missing, hidden, drawn, holes } = count(&mask, ship, &with, &without);
            println!(
                "{camera} at {time} s: {drawn} water pixels, {hidden} hidden, {wet} inside, {missing} missing, {holes} holes"
            );
            assert_eq!((wet, missing, holes), (0, 0, 0), "{camera} at {time} s");
            if camera == "below" {
                assert_eq!(drawn, 0, "the hull has no openings, so no water can be seen from inside");
                leaked_without_mask += hidden;
            }
        }
    }
    assert!(leaked_without_mask > 10_000, "the test can't fail: there was no water to hide");
}

/// A pointed bow, raised ends, sides that lean in, and a well in the deck: nothing box-like.
fn curvy_mask() -> MaskMesh {
    const ALONG: usize = 24;
    const AROUND: usize = 16;
    let mut vertices = Vec::new();
    for i in 0..=ALONG {
        let s = i as f64 / ALONG as f64 * 2.0 - 1.0;
        let width = 6.0 * (1.0 - s * s).max(0.0).sqrt() + 0.01;
        let sheer = 3.0 * s * s;
        for j in 0..AROUND {
            let (sin, cos) = (j as f64 / AROUND as f64 * TAU).sin_cos();
            let lean = if sin > 0.0 { 1.0 - 0.35 * sin } else { 1.0 };
            // The top is pushed down in the middle, so a line straight up can cross the volume twice.
            let top = if sin > 0.0 { sin * (2.5 - 3.5 * (1.0 - s * s) * sin.powi(4)) } else { sin * 5.0 };
            vertices.push(DVec3::new(width * cos * lean, top + sheer, s * 26.0).as_vec3());
        }
    }
    let ring = |i: usize, j: usize| (i * AROUND + j % AROUND) as u32;
    let mut triangles = Vec::new();
    for i in 0..ALONG {
        for j in 0..AROUND {
            let (a, b, c, d) = (ring(i, j), ring(i, j + 1), ring(i + 1, j), ring(i + 1, j + 1));
            triangles.extend([[a, b, d], [a, d, c]]);
        }
    }
    for j in 1..AROUND - 1 {
        triangles.push([ring(0, 0), ring(0, j + 1), ring(0, j)]);
        triangles.push([ring(ALONG, 0), ring(ALONG, j), ring(ALONG, j + 1)]);
    }
    MaskMesh { vertices, triangles }
}

/// Two boxes, one reaching into the other, as a cooker may join separate rooms, and mirrored, so every
/// triangle faces inwards.
fn overlapping_mask() -> MaskMesh {
    let mut mask = MaskMesh { vertices: Vec::new(), triangles: Vec::new() };
    for (low, high) in [([-5.0, -4.0, -20.0], [5.0, 2.0, 4.0]), ([-3.0, -3.0, -6.0], [3.0, 3.0, 22.0])] {
        let first = mask.vertices.len() as u32;
        let (low, high) = (Vec3::from(low), Vec3::from(high));
        mask.vertices.extend(
            (0..8).map(|i| Vec3::new([low.x, high.x][i & 1], [low.y, high.y][i >> 1 & 1], [low.z, high.z][i >> 2])),
        );
        let quads = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
        for q in quads.map(|q| q.map(|i| i + first)) {
            mask.triangles.extend([[q[0], q[1], q[2]], [q[0], q[2], q[3]]]);
        }
    }
    mask.vertices.iter_mut().for_each(|v| v.x = -v.x);
    mask
}

#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn overlapping_parts_stay_dry() {
    cut_out_exactly(overlapping_mask());
}

#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn a_curved_listing_hull_is_cut_out_exactly() {
    cut_out_exactly(curvy_mask());
}

/// Gate 9 for any volume at a heavy list, far from the world's centre and without the ship in the
/// way, so every pixel on the edge of the volume counts.
fn cut_out_exactly(mask: MaskMesh) {
    let _alone = alone();
    let sim = fake_sim();
    let mut studio = Studio::new(&sim, false, |data| {
        data.models.get_mut("hull").unwrap().interior_mask = Some(mask.clone());
    });
    let place = DVec3::new(1e5, 0.0, -1e5);
    for (roll, pitch, yaw) in [(0.0, 0.0, 0.3), (0.6, 0.1, 1.9), (-1.2, -0.25, 4.0)] {
        let rotation = DQuat::from_rotation_y(yaw) * DQuat::from_rotation_x(pitch) * DQuat::from_rotation_z(roll);
        let ship = Pose { position: place + DVec3::Y * 0.5, rotation };
        // From the side, from straight above, and from inside.
        for (eye, look) in [
            (DVec3::new(30.0, 14.0, 22.0), DVec3::new(-30.0, -14.0, -22.0)),
            (DVec3::new(0.0, 45.0, 1.0), DVec3::new(0.0, -1.0, -0.02)),
            (rotation * DVec3::new(0.0, 0.5, 20.0) + DVec3::Y, rotation * DVec3::new(0.0, -0.1, -1.0)),
        ] {
            let world = studio.app.world_mut();
            world.resource_mut::<Origin>().0 = place;
            world.resource_mut::<CurrentFrame>().0.objects[0].value = ship;
            let mut camera = world.query_filtered::<&mut Transform, With<SceneCamera>>().single_mut(world).unwrap();
            *camera = Transform::from_translation(eye.as_vec3()).looking_to(look.as_vec3(), Vec3::Y);
            let without = studio.shoot(WaterChecks { show_depth: true, ignore_hulls: true });
            let with = studio.shoot(WaterChecks { show_depth: true, ignore_hulls: false });
            let Count { wet, missing, hidden, .. } = count(&mask, ship, &with, &without);
            println!("roll {roll}, eye {eye:.1}: {hidden} hidden, {wet} inside, {missing} missing");
            assert_eq!((wet, missing), (0, 0));
            assert!(hidden > 1000, "the hull should hide some water");
        }
    }
}
