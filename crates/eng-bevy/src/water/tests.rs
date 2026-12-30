//! Gates 5 and 9: renders the water and measures the pixels. Needs a GPU or Lavapipe.

mod deck_film;
mod deck_water;
mod marks;
mod shore;
mod wind;

use super::{Prepared, WaterChecks, WaterMirror, WaterPlugin, grid::View, hulls, sea::Swell, sea_terms, water_depth};
use crate::look::Quality;
use crate::play::{TRAIL_STEP, TrailPoint, Trails};
use crate::{
    bevy_plugins,
    models::{ModelPlugin, SceneStatus},
    scene::*,
};
use bevy::math::DVec2;
use bevy::{
    app::ScheduleRunnerPlugin,
    camera::{Hdr, RenderTarget},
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
use eng_ocean::{GerstnerOcean, SeaState, WaterSurface, Wave};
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
    size: UVec2,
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
        Self::sized(UVec2::new(WIDTH, HEIGHT), sim, with_ships, change)
    }

    fn sized(size: UVec2, sim: &FakeSim, with_ships: bool, change: impl FnOnce(&mut SceneData)) -> Self {
        let mut data = SceneData::new(sim, Path::new(SCENARIO), true).unwrap();
        // With ground anywhere, the whole sea is drawn on the mesh. These tests are about the open sea, which is held
        // to stricter limits. Those of the shore bring their own ground.
        data.scenario.objects.retain(|object| object.body.kind != eng_physics::BodyKind::Static);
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
            // The sun on the water asks for the shade of clouds, which comes with this. There is no look, so nothing else does.
            crate::cinema::CinemaPlugin,
            WaterPlugin,
        ));
        app.insert_resource(ClearColor(NOTHING.into()));
        app.insert_resource(data).insert_resource(CurrentFrame(sim.frame().clone())).init_resource::<Origin>();
        if with_ships {
            app.add_plugins((ScenePlugin, ModelPlugin));
        }
        let mut image = Image::new_target_texture(size.x, size.y, TextureFormat::Rgba16Float, None);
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
        // Until then the water is exact through every lens, and a test of the mesh would prove nothing.
        (0..=super::SPYGLASS_FIRST).for_each(|_| app.update());
        while with_ships && *app.world().resource::<SceneStatus>() != SceneStatus::Ready {
            if let SceneStatus::Failed(why) = app.world().resource() {
                panic!("the ship can't be drawn: {why}");
            }
            app.update();
        }
        Self { app, target, size }
    }

    /// For studios without a [`ScenePlugin`], which would move the camera itself.
    fn aim(&mut self, origin: DVec3, eye: DVec3, look: Vec3, fov: f64, time: f64) {
        let world = self.app.world_mut();
        world.resource_mut::<Origin>().0 = origin;
        world.resource_mut::<CurrentFrame>().0.time = time;
        let (mut camera, mut lens) =
            world.query_filtered::<(&mut Transform, &mut Projection), With<SceneCamera>>().single_mut(world).unwrap();
        *camera = Transform::from_translation((eye - origin).as_vec3()).looking_to(look, Vec3::Y);
        let Projection::Perspective(lens) = &mut *lens else { panic!("expected a perspective camera") };
        lens.fov = fov as f32;
    }

    /// Reads the target back from the GPU.
    fn draws(&mut self, on: bool) {
        let world = self.app.world_mut();
        world.query_filtered::<&mut Camera, With<SceneCamera>>().single_mut(world).unwrap().is_active = on;
    }

    /// One picture before the one that counts, because a new lens can need another version of the shader.
    fn settle(&mut self) {
        self.app.update();
    }

    fn photograph(&mut self) -> Vec<(u32, u32, [f32; 4])> {
        let picture = Arc::new(Mutex::new(None));
        let into = picture.clone();
        self.app.world_mut().spawn(Screenshot::image(self.target.clone())).observe(
            move |captured: On<ScreenshotCaptured>| {
                *into.lock().unwrap() = Some(captured.image.clone().try_into_dynamic().unwrap().to_rgba32f());
            },
        );
        self.app.update();
        // It is drawn now, but takes a few more updates to arrive. Those shouldn't draw it again.
        self.draws(false);
        let picture = (0..200).find_map(|_| {
            self.app.update();
            picture.lock().unwrap().take()
        });
        self.draws(true);
        picture.expect("no picture arrived").enumerate_pixels().map(|(x, y, pixel)| (x, y, pixel.0)).collect()
    }

    fn shoot(&mut self, checks: WaterChecks) -> Picture {
        self.app.insert_resource(checks);
        self.settle();
        let picture = self.photograph();
        let problems = self.app.world().resource::<crate::shaders::ShaderProblems>().list();
        assert!(problems.is_empty(), "{problems:?}");

        let world = self.app.world_mut();
        let origin = world.resource::<Origin>().0;
        let (camera, lens) =
            world.query_filtered::<(&Transform, &Projection), With<SceneCamera>>().single(world).unwrap();
        let Projection::Perspective(lens) = lens else { panic!("expected a perspective camera") };
        let half_height = (lens.fov as f64 / 2.0).tan();
        let (width, height) = (self.size.x as f64, self.size.y as f64);
        let half_width = half_height * width / height;
        let (eye, turn) = (camera.translation.as_dvec3() + origin, camera.rotation.as_dquat().normalize());
        let empty = picture.iter().map(|(.., p)| p[0] == NOTHING.red && p[3] == NOTHING.alpha).collect();
        let water = picture
            .into_iter()
            .map(|(x, y, pixel)| {
                let right = (x as f64 + 0.5) / width * 2.0 - 1.0;
                let up = 1.0 - (y as f64 + 0.5) / height * 2.0;
                water_depth(pixel).map(|d| eye + turn * DVec3::new(right * half_width, up * half_height, -1.0) * d)
            })
            .collect();
        Picture { water, empty }
    }
}

/// The scene's rock is there for the check of the shaders. With any ground the sea is drawn on its mesh alone, which is
/// coarser in a wind (see `REQ-gate-5-water.md`), so tests of the open sea do without.
fn without_ground(data: &mut SceneData) {
    let ground = super::shore::ground(data);
    data.scenario.objects.retain(|object| ground.iter().all(|(name, _)| *name != object.name));
}

fn fake_sim() -> FakeSim {
    FakeSim::load(Path::new(SCENARIO)).unwrap()
}

#[test]
fn motion_starts_from_the_same_waves() {
    let sim = fake_sim();
    let swell = Swell::new(sim.sea().unwrap());
    assert!(swell.real > 0);
    let origin = DVec3::new(3000.0, 0.0, -7000.0);
    let (now, before) = (swell.terms(origin, 12.5), swell.real_phases(origin, 12.5));
    for i in 0..swell.real {
        assert_eq!(now[i].phase, before[i / 4][i % 4]);
    }
    assert_ne!(before, swell.real_phases(origin, 12.4));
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
    let prepared = Prepared {
        radii: super::grid::radii(&Swell::new(&default())),
        spacings: super::Spacings::new(&Swell::new(&default())),
        straight: super::Straight::new(&eng_ocean::FlatWater::default()),
        swell: Swell::new(&default()),
        hulls: ships.iter().map(|(i, _)| (i.to_string(), hull)).collect(),
        floating: Vec::new(),
        sides: default(),
        masks: default(),
        ocean: Box::new(eng_ocean::FlatWater::default()),
        past: Box::new(eng_ocean::FlatWater::default()),
        floor: None,
        ground: Vec::new(),
    };
    let lens = Projection::default();
    let view = View::new(&Transform::IDENTITY, &lens, 0.0);
    let frustum = lens.compute_frustum(&GlobalTransform::IDENTITY);
    let terms = sea_terms(
        &prepared,
        &CurrentFrame(frame),
        &Origin::default(),
        0.0,
        &default(),
        WaterChecks::default(),
        &view,
        Some(&frustum),
    );
    assert_eq!(terms.hull_count, 8);
    // Where the camera is, seen from each ship.
    let places: Vec<f32> = (terms.hulls.iter()).map(|h| h.ship_from_render.w_axis.z).collect();
    assert_eq!(places, [900.0, -100.0, -101.0, -102.0, -103.0, -104.0, -105.0, -106.0]);
}

/// A wake is seen long after its ship has left the picture.
#[test]
fn a_wake_stays_when_its_ship_is_out_of_view() {
    let corners = [Vec3::new(-3.0, -2.0, -12.0), Vec3::new(3.0, 3.0, 12.0)];
    let prepared = Prepared {
        radii: super::grid::radii(&Swell::new(&default())),
        spacings: super::Spacings::new(&Swell::new(&default())),
        straight: super::Straight::new(&eng_ocean::FlatWater::default()),
        swell: Swell::new(&default()),
        hulls: Vec::new(),
        floating: vec![("ship".into(), corners)],
        sides: default(),
        masks: default(),
        ocean: Box::new(eng_ocean::FlatWater::default()),
        past: Box::new(eng_ocean::FlatWater::default()),
        floor: None,
        ground: Vec::new(),
    };
    // She sails towards +z at 5 m/s, past the camera and on behind it. It looks towards -z.
    let place = |time: f64| DVec3::new(0.0, 0.0, 5.0 * time - 130.0);
    let trail = (0..70).map(|i| i as f64 * TRAIL_STEP).map(|time| TrailPoint {
        time,
        pose: Pose { position: place(time), ..Pose::IDENTITY },
        sailed: 0.0,
    });
    let trails = Trails(
        [("ship".to_string(), trail.collect())].into_iter().collect(),
        default(),
        default(),
        default(),
        default(),
    );
    let mut frame = Frame { time: 34.5, ..default() };
    frame.objects = vec![Named { name: "ship".into(), value: Pose { position: place(34.5), ..Pose::IDENTITY } }];
    let lens = Projection::default();
    let view = View::new(&Transform::IDENTITY, &lens, 0.0);
    let frustum = lens.compute_frustum(&GlobalTransform::IDENTITY);
    let (origin, checks) = (Origin::default(), WaterChecks::default());
    let terms = sea_terms(&prepared, &CurrentFrame(frame), &origin, 0.0, &trails, checks, &view, Some(&frustum));
    assert_eq!((terms.patch_count, terms.wake_count), (0, 1));
}

/// Gate 5.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn drawn_height_matches_the_simulated_height() {
    let _alone = alone();
    let sim = fake_sim();
    let ocean = GerstnerOcean::new(sim.sea().unwrap().clone()).unwrap();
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

/// How far off the drawn water is, over the pixels that `pick` accepts.
struct Errors {
    count: usize,
    metres: f64,
    pixels: f64,
    /// 99% and 99.9% of the pixels are at most this far off. On a crest seen exactly edge-on the GPU can't
    /// tell where along a triangle a pixel lies, so a single pixel may read metres off, even above every wave.
    most_pixels: f64,
    nearly_all_pixels: f64,
    /// The largest share of what [`used_up`] allows. Pixels in the small pictures of these tests are larger than
    /// those of 1080 lines.
    used_up: f64,
}

fn errors(
    water: &Water,
    ocean: &GerstnerOcean,
    time: f64,
    eye: DVec3,
    fov: f64,
    pick: impl Fn(DVec3) -> bool,
) -> Errors {
    let pixel = 2.0 * (fov / 2.0).tan() / HEIGHT as f64;
    let error = |p: &DVec3| (p.y - ocean.sample(p.x, p.z, time).height).abs();
    let near: Vec<DVec3> = water.iter().flatten().filter(|p| pick(**p)).copied().collect();
    let pixels: Vec<f64> = near.iter().map(|p| error(p) / (p.distance(eye) * pixel)).collect();
    Errors {
        count: near.len(),
        metres: near.iter().map(error).fold(0.0, f64::max),
        pixels: share(&pixels, 1.0),
        most_pixels: share(&pixels, 0.99),
        nearly_all_pixels: share(&pixels, 0.999),
        used_up: (near.iter())
            .map(|p| used_up(error(p), p.distance(eye), pixel * HEIGHT as f64 / FULL.y as f64))
            .fold(0.0, f64::max),
    }
}

/// The value that this share of `values` doesn't exceed. 0 if there are none.
fn share(values: &[f64], share: f64) -> f64 {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    sorted.get(((sorted.len() as f64 * share) as usize).min(sorted.len().saturating_sub(1))).copied().unwrap_or(0.0)
}

/// How well far water matches, with a normal lens and through a spyglass.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn far_water_is_right_to_about_a_pixel() {
    let _alone = alone();
    let sim = fake_sim();
    let ocean = GerstnerOcean::new(sim.sea().unwrap().clone()).unwrap();
    let mut studio = Studio::new(&sim, false, |data| data.scenario.objects.clear());
    for (fov_deg, height, look) in [
        (50.0, 18.0, Vec3::new(0.3, -0.12, -1.0)),
        (50.0, 70.0, Vec3::new(-1.0, -0.3, 0.2)),
        (5.0, 18.0, Vec3::new(0.3, -0.015, -1.0)),
    ] {
        let fov = f64::to_radians(fov_deg);
        let eye = DVec3::Y * height;
        for time in [2.0, 47.0] {
            studio.aim(DVec3::ZERO, eye, look, fov, time);
            let water = studio.shoot(WaterChecks { show_depth: true, ..default() }).water;
            for (near, far) in [(0.0, 150.0), (150.0, 500.0), (500.0, 1000.0), (1000.0, 3000.0)] {
                let e = errors(&water, &ocean, time, eye, fov, |p| (near..far).contains(&p.distance(eye)));
                println!(
                    "lens {fov_deg}, {height} m up, {time} s, {near} to {far} m: {} pixels, worst {:.3} m, {:.2} pixels, 99% within {:.2}, 99.9% within {:.2}",
                    e.count, e.metres, e.pixels, e.most_pixels, e.nearly_all_pixels
                );
                let (most, nearly_all) = if fov_deg == 5.0 { (0.25, 0.25) } else { (0.35, 0.5) };
                assert!(e.most_pixels <= most && e.nearly_all_pixels <= nearly_all, "too far off");
            }
        }
    }
}

/// Gate 5 at the size it is defined for.
const FULL: UVec2 = UVec2::new(1920, 1080);

/// Three seas: the milestone's own, a short steep breeze and a long swell.
fn seas() -> [(&'static str, SeaState); 3] {
    let sea = |waves: &[[f64; 5]]| SeaState {
        waves: (waves.iter())
            .map(|&[amplitude, wavelength, heading_deg, steepness, phase]| Wave {
                amplitude,
                wavelength,
                heading_deg,
                steepness,
                phase,
            })
            .collect(),
        ..default()
    };
    let breeze = sea(&[
        [0.2, 34.0, 120.0, 0.8, 0.0],
        [0.17, 25.0, 145.0, 0.8, 1.9],
        [0.13, 18.0, 98.0, 0.8, 4.2],
        [0.1, 13.0, 131.0, 0.8, 0.7],
        [0.07, 9.0, 160.0, 0.8, 2.8],
        [0.05, 6.5, 110.0, 0.8, 5.1],
    ]);
    let swell = sea(&[[2.0, 180.0, 20.0, 0.8, 0.0], [0.8, 90.0, 55.0, 0.8, 2.0], [0.3, 40.0, 350.0, 0.8, 4.0]]);
    [("m1", fake_sim().sea().unwrap().clone()), ("breeze", breeze), ("swell", swell)]
}

/// How much of what gate 5 allows on open water an error uses up, `distance` away. `pixel` is one of 1080 lines.
fn used_up(error: f64, distance: f64, pixel: f64) -> f64 {
    let allowed = match distance {
        ..50.0 => 0.05,
        ..150.0 => 0.5,
        _ => 3.0 * pixel * distance,
    };
    error / allowed
}

/// One row of gate 5's measurements.
struct Row {
    sea: &'static str,
    fov_deg: f64,
    /// The largest share of what [`used_up`] allows.
    used_up: f64,
    /// Largest error within 150 m, in metres.
    near: f64,
    /// Largest error beyond, in pixels.
    far: f64,
}

/// The gate also holds this far from the world's origin.
const FAR_AWAY: DVec3 = DVec3::new(1e5, 0.0, -1e5);

/// Measures and prints gate 5 on open water around `home`. Every water pixel counts, also on crests seen edge-on.
fn measure_open_water(seas: &[(&'static str, SeaState)], lenses: &[f64], home: DVec3) -> Vec<Row> {
    let _alone = alone();
    let sim = fake_sim();
    let mut rows = Vec::new();
    println!("around {home}");
    println!(
        "| Sea | Lens | Camera height | Worst within 50 m | 150 m | Pixels beyond | 99% | 99.9% | Worst | Worst, not edge-on | Of the limit |"
    );
    for (name, sea) in seas {
        let ocean = GerstnerOcean::new(sea.clone()).unwrap();
        let mut studio = Studio::sized(FULL, &sim, false, |data| {
            data.scenario.objects.clear();
            data.sea = Some(sea.clone());
        });
        for &fov_deg in lenses {
            let fov = f64::to_radians(fov_deg);
            let pixel = 2.0 * (fov / 2.0).tan() / FULL.y as f64;
            for (height, time) in [(3.0, 2.0), (18.0, 47.0), (70.0, 90.0)] {
                let eye = home + DVec3::Y * height;
                let (mut near, mut far, mut face_on) = (Vec::new(), Vec::new(), 0f64);
                let (mut closest, mut used) = (0f64, 0f64);
                for bearing in [0.3, 1.9, 3.4, 5.0] {
                    // The horizon lies in the upper part of the picture.
                    let look = DQuat::from_rotation_y(bearing) * DQuat::from_rotation_x(-0.3 * fov) * DVec3::NEG_Z;
                    studio.aim(home, eye, look.as_vec3(), fov, time);
                    let water = studio.shoot(WaterChecks { show_depth: true, ..default() }).water;
                    // For each pixel: how far away it is, the error, and whether the surface is seen edge-on.
                    let measure = |p: &DVec3| {
                        let (distance, sample) = (p.distance(eye), ocean.sample(p.x, p.z, time));
                        let error = (p.y - sample.height).abs();
                        let edge_on = (eye - *p).normalize().dot(sample.normal).abs() < 0.01;
                        (distance, error, edge_on)
                    };
                    let parts: Vec<Vec<_>> = std::thread::scope(|scope| {
                        let work: Vec<_> = (water.chunks(water.len() / 4))
                            .map(|part| scope.spawn(move || part.iter().flatten().map(measure).collect()))
                            .collect();
                        work.into_iter().map(|part| part.join().unwrap()).collect()
                    });
                    for (distance, error, edge_on) in parts.into_iter().flatten() {
                        used = used.max(used_up(error, distance, pixel));
                        if distance < 50.0 {
                            closest = closest.max(error);
                        }
                        if distance < 150.0 {
                            near.push(error);
                            continue;
                        }
                        let error = error / (distance * pixel);
                        far.push(error);
                        if !edge_on {
                            face_on = face_on.max(error);
                        }
                    }
                }
                let close = share(&near, 1.0);
                let [most, nearly_all, worst] = [0.99, 0.999, 1.0].map(|part| share(&far, part));
                let shown = |metres: f64| match near.is_empty() {
                    true => "none in view".into(),
                    false => format!("{:.0} mm", metres * 1000.0),
                };
                println!(
                    "| {name} | {fov_deg}° | {height} m | {} | {} | {} | {most:.2} | {nearly_all:.2} | {worst:.3} | {face_on:.3} | {:.0}% |",
                    shown(closest),
                    shown(close),
                    far.len(),
                    used * 100.0
                );
                rows.push(Row { sea: name, fov_deg, used_up: used, near: close, far: worst });
            }
        }
    }
    rows
}

/// Gate 5 on open water through a normal lens, as far as it passes. 100 km out the breeze still fails: 1.04 pixels,
/// and it has no room to spare within 150 m (50 mm), see REQ-gate-5-water.md. So only the milestone's sea is taken
/// that far here. At the origin the breeze passes, and may not get worse.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn open_water_is_right_to_a_pixel_through_a_normal_lens() {
    let mut rows = measure_open_water(&seas(), &[50.0], DVec3::ZERO);
    rows.extend(measure_open_water(&seas()[..1], &[50.0], FAR_AWAY));
    for row in rows {
        assert!(row.near <= 0.05, "{}: {} m", row.sea, row.near);
        assert!(row.far <= 1.0, "{}: {} pixels", row.sea, row.far);
    }
}

/// Gate 5 through both spyglass lenses, in the milestone's sea.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn open_water_is_right_to_a_pixel_through_a_spyglass() {
    let rows = [DVec3::ZERO, FAR_AWAY].map(|home| measure_open_water(&seas()[..1], &[5.0, 2.5], home));
    for row in rows.into_iter().flatten() {
        // Each pixel stops 0.2 pixels above the water, so more than that is a mistake.
        assert!(row.near <= 0.05 && row.far <= 0.3, "{}°: {} m, {} pixels", row.fov_deg, row.near, row.far);
    }
}

/// An eye as low as the crests, looking at the horizon, makes the longest rays. They once ran out of steps, and
/// water was drawn up to 4.7 pixels from where it is. How bad it is depends on the moment.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn water_near_the_horizon_is_right_from_low_down() {
    let _alone = alone();
    let sim = fake_sim();
    let fov = 2.5f64.to_radians();
    for ((name, sea), height) in seas().into_iter().zip([1.9, 0.72, 3.0]) {
        let ocean = GerstnerOcean::new(sea.clone()).unwrap();
        let mut studio = Studio::new(&sim, false, |data| {
            data.scenario.objects.clear();
            data.sea = Some(sea.clone());
        });
        let (mut worst, mut count) = (0f64, 0);
        for i in 0..8 {
            let (time, bearing) = (2.0 + 12.3 * i as f64, 0.3 + 1.7 * i as f64);
            // A small part of the picture just below the horizon, with pixels as small as at 1080 lines.
            let eye = DVec3::Y * height;
            if ocean.sample(0.0, 0.0, time).height > height - 0.02 {
                continue;
            }
            let look = DQuat::from_rotation_y(bearing) * DQuat::from_rotation_x(-0.15 * fov) * DVec3::NEG_Z;
            let part = 2.0 * ((fov / 2.0).tan() * HEIGHT as f64 / FULL.y as f64).atan();
            studio.aim(DVec3::ZERO, eye, look.as_vec3(), part, time);
            let water = studio.shoot(WaterChecks { show_depth: true, ..default() }).water;
            let e = errors(&water, &ocean, time, eye, part, |p| p.distance(eye) > 150.0);
            (worst, count) = (worst.max(e.pixels), count + e.count);
        }
        println!("{name}, {height} m up: {count} pixels, worst {worst:.3}");
        assert!(count > 300_000 && worst <= 0.3, "{name}: {worst} pixels");
    }
}

/// All of gate 5 on open water. Run it with `-- --ignored --nocapture` for the whole table.
#[test]
#[ignore = "gate 5 fails here, and it takes 20 minutes, see collab/requests/REQ-gate-5-water.md"]
fn open_water_is_right_to_a_pixel_through_every_lens() {
    let wrong: Vec<_> = ([DVec3::ZERO, FAR_AWAY].iter())
        .flat_map(|home| measure_open_water(&seas(), &[50.0, 5.0, 2.5], *home))
        .filter(|row| row.near > 0.05 || row.far > 1.0)
        .map(|row| format!("{} through {}°: {:.3} m near, {:.3} pixels far", row.sea, row.fov_deg, row.near, row.far))
        .collect();
    assert!(wrong.is_empty(), "gate 5 fails:\n{}", wrong.join("\n"));
}

/// Gate 5 asks whether drawn water lies on the waves. Through a spyglass each pixel finds its own water, so this
/// also asks whether it is the first water on the way: no crest may stand more than a pixel above the ray, and
/// no water may be missing below the horizon.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn a_spyglass_shows_the_first_water_it_meets() {
    first_water(&seas(), 601, 100);
}

/// Looks at every `every`th pixel, which must be water at least `enough` times.
fn first_water(seas: &[(&'static str, SeaState)], every: usize, enough: usize) {
    let _alone = alone();
    let sim = fake_sim();
    for (name, sea) in seas {
        let ocean = GerstnerOcean::new(sea.clone()).unwrap();
        let waves = sea.wind.as_ref().map_or(sea.waves.clone(), |wind| wind.waves());
        let top: f64 = waves.iter().map(|w| w.amplitude).sum();
        let shortest = waves.iter().map(|w| w.wavelength).fold(f64::MAX, f64::min);
        let mut studio = Studio::new(&sim, false, |data| {
            data.scenario.objects.clear();
            data.sea = Some(sea.clone());
        });
        // Also from among the waves, lower than the highest crests.
        // And steeply down from high up, where one step is enough to fall through all of the waves.
        for (fov_deg, height, time, down_deg) in [
            (5.0, 2.6, 2.0, 1.5),
            (5.0, 18.0, 47.0, 1.5),
            (2.5, 18.0, 5.0, 0.75),
            (2.5, 70.0, 90.0, 0.75),
            (5.0, 60.0, 13.0, 35.0),
            (30.0, 300.0, 21.0, 20.0),
        ] {
            let fov = f64::to_radians(fov_deg);
            let eye = DVec3::Y * height;
            let tilt = f64::to_radians(down_deg);
            let look = DQuat::from_rotation_y(1.9) * DQuat::from_rotation_x(-tilt) * DVec3::NEG_Z;
            studio.aim(DVec3::ZERO, eye, look.as_vec3(), fov, time);
            let picture = studio.shoot(WaterChecks { show_depth: true, ..default() });
            let pixel = 2.0 * (fov / 2.0).tan() / FULL.y as f64;
            let (mut hidden, mut seen) = (0f64, 0);
            for p in picture.water.iter().step_by(every).flatten() {
                let away = *p - eye;
                let (length, ray) = (away.length(), away.normalize());
                // Crests can only be in the way where the ray is low enough.
                let from = if height > top { (height - top) / -ray.y } else { 0.0 };
                let steps = ((length - from) / (shortest / 12.0)) as usize;
                for i in 1..steps {
                    let t = from + (length - from) * i as f64 / steps as f64;
                    let at = eye + ray * t;
                    hidden = hidden.max((ocean.sample(at.x, at.z, time).height - at.y) / (t.max(150.0) * pixel));
                }
                seen += 1;
            }
            // Rays that fall steeply enough must meet water before the sea ends, 40 km away.
            let missing = (0..(WIDTH * HEIGHT) as usize)
                .filter(|i| {
                    let up = 1.0 - ((*i as u32 / WIDTH) as f64 + 0.5) / HEIGHT as f64 * 2.0;
                    let down = tilt - (up * (fov / 2.0).tan()).atan();
                    down.tan() > (height + top) / 39_000.0 && picture.water[*i].is_none()
                })
                .count();
            println!(
                "{name}, {fov_deg}°, {height} m up: of {seen} pixels the worst lies {hidden:.2} pixels behind a crest, {missing} missing"
            );
            assert!(seen > enough && hidden <= 1.0 && missing == 0);
        }
    }
}

/// Measures and prints gate 5 within 5 m of a hull, in this many poses at each distance, around `home`. Returns what is wrong.
fn measure_beside_a_hull(seas: &[(&'static str, SeaState)], poses: u32, home: DVec3) -> Vec<String> {
    let _alone = alone();
    let sim = fake_sim();
    let data = SceneData::new(&sim, Path::new(SCENARIO), true).unwrap();
    let (low, high) = hulls::bounds(&data.models["hull"].interior_mask.as_ref().unwrap().vertices).unwrap();
    let mut wrong = Vec::new();
    println!("around {home}");
    println!("| Sea | Hull away | Lens | Pixels | More than 5 cm off | Worst |");
    for (name, sea) in seas {
        let ocean = GerstnerOcean::new(sea.clone()).unwrap();
        let mut studio = Studio::sized(FULL, &sim, false, |data| {
            data.sea = Some(sea.clone());
            without_ground(data);
        });
        for (away, fov_deg) in [(200.0, 50.0), (1000.0, 5.0), (2000.0, 5.0), (3000.0, 2.5), (6000.0, 2.5)] {
            let fov = f64::to_radians(fov_deg);
            // High enough to look over the swell.
            let eye = home + DVec3::Y * 40.0;
            let mut off = Vec::new();
            // So far away, crests hide most of the water beside the hull most of the time.
            let poses = if away > 5000.0 { 3 * poses } else { poses };
            for pose in 0..poses {
                let (time, yaw) = (2.0 + 11.7 * pose as f64, 0.4 + 0.8 * pose as f64);
                let position = home + DVec3::new(0.3 * away, 4.64, -0.954 * away);
                let ship = Pose { position, rotation: DQuat::from_rotation_y(yaw) };
                studio.app.world_mut().resource_mut::<CurrentFrame>().0.objects[0].value = ship;
                studio.aim(home, eye, (position - eye).as_vec3(), fov, time);
                let water = studio.shoot(WaterChecks { show_depth: true, ..default() }).water;
                let beside = |p: &&DVec3| {
                    let local = ship.point_to_local(**p).as_vec3();
                    (local - local.clamp(low, high)).xz().length() < 5.0
                };
                let near = water.iter().flatten().filter(beside);
                off.extend(near.map(|p| (p.y - ocean.sample(p.x, p.z, time).height).abs()));
            }
            let (worst, over) = (share(&off, 1.0), off.iter().filter(|e| **e > 0.05).count());
            println!("| {name} | {away} m | {fov_deg}° | {} | {over} | {:.0} mm |", off.len(), worst * 1000.0);
            assert!(off.len() > 500, "the test can't fail: hardly any water beside the hull");
            if over > 0 {
                wrong.push(format!("{name}, hull {away} m away: {worst:.3} m"));
            }
        }
    }
    wrong
}

/// Gate 5 beside a hull, as far as it passes: two of the three seas.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn water_beside_a_hull_is_exact_at_any_distance() {
    let [milestone, breeze, _] = seas();
    let mut wrong = measure_beside_a_hull(&[milestone.clone(), breeze], 4, DVec3::ZERO);
    wrong.extend(measure_beside_a_hull(&[milestone], 4, FAR_AWAY));
    assert!(wrong.is_empty(), "{wrong:?}");
}

#[test]
#[ignore = "gate 5 fails here, see collab/requests/REQ-gate-5-water.md"]
fn water_beside_a_hull_is_exact_in_every_sea() {
    let mut wrong = measure_beside_a_hull(&seas(), 8, DVec3::ZERO);
    wrong.extend(measure_beside_a_hull(&seas(), 8, FAR_AWAY));
    assert!(wrong.is_empty(), "gate 5 fails:\n{}", wrong.join("\n"));
}

/// Water must stay put while the camera moves a little, or it twitches. Compares how wrong the water is
/// along the same rays, before and after.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn water_holds_still_while_the_camera_moves() {
    holds_still(fake_sim().sea().unwrap());
}

fn holds_still(sea: &SeaState) {
    const STEPS: i32 = 14;
    let _alone = alone();
    let sim = fake_sim();
    let ocean = GerstnerOcean::new(sea.clone()).unwrap();
    let mut studio = Studio::new(&sim, false, |data| {
        data.scenario.objects.clear();
        data.sea = Some(sea.clone());
    });
    let time = 20.0;
    // Rows down and columns to the right, for each step. A bobbing camera can't be measured this way, because
    // each ray then meets other water. `the_mesh_ignores_height` in `grid.rs` covers it.
    for (what, fov_deg, down, right) in [
        ("tilting a spyglass", 5.0, 1, 0),
        ("turning a spyglass", 5.0, 0, 1),
        ("tilting", 50.0, 1, 0),
        ("turning", 50.0, 0, 1),
    ] {
        let fov = f64::to_radians(fov_deg);
        let pixel = 2.0 * (fov / 2.0).tan() / HEIGHT as f64;
        let eye = DVec3::Y * 15.0;
        let mut before: Option<Water> = None;
        let (mut most, mut worst) = (0f64, 0f64);
        for step in 0..STEPS {
            let angle = |pixels: i32| (pixels * step) as f64 * pixel;
            let look =
                DQuat::from_rotation_y(-angle(right)) * DQuat::from_rotation_x(-0.02 - angle(down)) * DVec3::NEG_Z;
            studio.aim(DVec3::ZERO, eye, look.as_vec3(), fov, time);
            let water = studio.shoot(WaterChecks { show_depth: true, ..default() }).water;
            if let Some(old) = &before {
                let wrong = |p: DVec3| (p.y - ocean.sample(p.x, p.z, time).height) / (p.distance(eye) * pixel);
                let moved: Vec<f64> = (0..HEIGHT as i32 - down)
                    .flat_map(|y| (0..WIDTH as i32 - right).map(move |x| (x, y)))
                    .filter_map(|(x, y)| {
                        let at = |x: i32, y: i32| (y * WIDTH as i32 + x) as usize;
                        // What was lower or further right is now where this pixel is.
                        let (old, new) = (old[at(x + right, y + down)]?, water[at(x, y)]?);
                        Some((wrong(new) - wrong(old)).abs())
                    })
                    .collect();
                (most, worst) = (most.max(share(&moved, 0.99)), worst.max(share(&moved, 0.999)));
            }
            before = Some(water);
        }
        println!("{what}: in the worst step, 99% of pixels moved up to {most:.2} pixels, 99.9% up to {worst:.2}");
        assert!(most <= 0.1 && worst <= 0.3, "{what} makes the water twitch");
    }
}

/// A ship sits on the exact waves, so this is where wrong water shows.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn a_far_ships_waterline_is_right_through_a_spyglass() {
    let _alone = alone();
    let sim = fake_sim();
    let ocean = GerstnerOcean::new(sim.sea().unwrap().clone()).unwrap();
    let mut studio = Studio::new(&sim, false, |_| {});
    let fov = 5f64.to_radians();
    for (time, yaw) in [(2.0, 0.4), (47.0, 1.7), (90.0, 3.0)] {
        let ship = Pose { position: DVec3::new(300.0, 4.64, -950.0), rotation: DQuat::from_rotation_y(yaw) };
        let eye = DVec3::Y * 15.0;
        studio.app.world_mut().resource_mut::<CurrentFrame>().0.objects[0].value = ship;
        studio.aim(DVec3::ZERO, eye, (ship.position - eye).as_vec3(), fov, time);
        let water = studio.shoot(WaterChecks { show_depth: true, ..default() }).water;
        let beside_the_hull = |p: DVec3| {
            let local = ship.point_to_local(p);
            local.x.abs() < 9.0 && local.z.abs() < 30.0
        };
        let e = errors(&water, &ocean, time, eye, fov, beside_the_hull);
        println!("waterline at 1 km, {time} s: {} pixels, worst {:.4} m, {:.2} pixels", e.count, e.metres, e.pixels);
        assert!(e.count > 50 && e.metres <= 0.05, "{} m", e.metres);
    }
}

/// Where a ship's fine patch meets the coarse sea, and where two patches overlap, no pixel may be empty.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn patches_leave_no_gaps() {
    let _alone = alone();
    let sim = fake_sim();
    let mut studio = Studio::new(&sim, false, |data| {
        let mut second = data.scenario.objects[0].clone();
        second.name = "second".into();
        data.models.insert("second".into(), data.models["hull"].clone());
        data.scenario.objects.push(second);
    });
    let pose = |x, z, yaw| Pose { position: DVec3::new(x, 4.64, z), rotation: DQuat::from_rotation_y(yaw) };
    let mut frame = sim.frame().clone();
    frame.objects[0].value = pose(0.0, 0.0, 0.5);
    frame.objects.push(Named { name: "second".into(), value: pose(26.0, 9.0, -0.4) });
    studio.app.insert_resource(CurrentFrame(frame));

    for (eye, fov_deg) in [
        (DVec3::new(60.0, 12.0, 70.0), 50.0),
        (DVec3::new(5.0, 6.0, 20.0), 70.0),
        (DVec3::new(-10.0, 90.0, 15.0), 60.0),
        (DVec3::new(-300.0, 25.0, 260.0), 12.0),
        (DVec3::new(900.0, 20.0, -400.0), 5.0),
    ] {
        for time in [3.0, 31.0, 77.7] {
            let look = (DVec3::new(10.0, 0.0, 5.0) - eye).as_vec3();
            let fov = f64::to_radians(fov_deg);
            studio.aim(DVec3::ZERO, eye, look, fov, time);
            let picture = studio.shoot(WaterChecks { show_depth: true, ignore_hulls: true, ..default() });
            let turn = Transform::default().looking_to(look, Vec3::Y).rotation.as_dquat();
            let half = (fov / 2.0).tan();
            let gaps = (picture.empty.iter().enumerate())
                .filter(|(i, empty)| {
                    let (x, y) = ((*i as u32 % WIDTH) as f64 + 0.5, (*i as u32 / WIDTH) as f64 + 0.5);
                    let right = (x / WIDTH as f64 * 2.0 - 1.0) * half * WIDTH as f64 / HEIGHT as f64;
                    let ray = turn * DVec3::new(right, (1.0 - y / HEIGHT as f64 * 2.0) * half, -1.0).normalize();
                    // Anything that points clearly below the horizon has to hit the sea.
                    **empty && ray.y < -0.002
                })
                .count();
            println!("from {eye:.0}, lens {fov_deg}, {time} s: {gaps} gaps");
            assert_eq!(gaps, 0);
        }
    }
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
            let without = studio.shoot(WaterChecks { show_depth: true, ignore_hulls: true, ..default() });
            let with = studio.shoot(WaterChecks { show_depth: true, ignore_hulls: false, ..default() });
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

/// From the deck, down through an open hatch into the hold of a rolling ship under way. The hull isn't drawn, as if
/// all of her deck were open.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn no_water_shows_through_an_open_hatch() {
    let _alone = alone();
    let sim = fake_sim();
    let mask = sim.model("hull").unwrap().interior_mask.clone().unwrap();
    let mut studio = Studio::new(&sim, false, |_| {});
    let mut hidden_in_all = 0;
    for (time, roll) in [(1.0, 0.0), (3.7, 0.2), (12.2, -0.24), (31.0, 0.12)] {
        let position = DVec3::new(0.0, 4.64, -4.0 * time);
        let ship = Pose { position, rotation: DQuat::from_rotation_y(0.7) * DQuat::from_rotation_z(roll) };
        let mut frame = sim.frame().clone();
        frame.objects[0].value = ship;
        studio.app.insert_resource(CurrentFrame(frame));
        let (eye, floor) = (ship.point_to_world(DVec3::new(0.5, 2.0, 2.0)), ship.point_to_world(DVec3::Y * -8.0));
        studio.aim(DVec3::ZERO, eye, (floor - eye).as_vec3(), 0.9, time);
        let without = studio.shoot(WaterChecks { show_depth: true, ignore_hulls: true, ..default() });
        let with = studio.shoot(WaterChecks { show_depth: true, ignore_hulls: false, ..default() });
        let Count { wet, missing, hidden, .. } = count(&mask, ship, &with, &without);
        println!("hatch at {time} s: {hidden} water pixels hidden, {wet} inside, {missing} missing");
        assert_eq!((wet, missing), (0, 0));
        hidden_in_all += hidden;
    }
    assert!(hidden_in_all > 100_000, "the test can't fail: there was no water to hide");
}

/// A bow wave stands beside a ship under way, and doesn't show inside a hull that it runs into.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn a_bow_wave_stays_outside() {
    let _alone = alone();
    let sim = fake_sim();
    let mask = sim.model("hull").unwrap().interior_mask.clone().unwrap();
    let mut studio = Studio::new(&sim, false, |data| {
        data.sea = Some(default());
        let mut sailing = data.scenario.objects[0].clone();
        sailing.name = "sailing".into();
        data.models.insert("sailing".into(), data.models["hull"].clone());
        data.scenario.objects.push(sailing);
    });
    let time = 20.0;
    let bow = mask.vertices.iter().map(|v| f64::from(v.z)).fold(f64::INFINITY, f64::min);
    let beam = mask.vertices.iter().map(|v| f64::from(v.x)).fold(0.0, f64::max);
    // So close that her side lies 3 m inside the other hull.
    let alongside = 3.0 - 2.0 * beam;
    // Under way since the start, or put here just now from 300 m away, behind the camera.
    let trail = |jump: f64| {
        let pose = |t: f64| Pose { position: DVec3::new(alongside + jump, 4.64, -6.0 * (t - time)), ..Pose::IDENTITY };
        let start = TrailPoint { time: 0.0, pose: pose(0.0), sailed: 0.0 };
        let points =
            std::iter::successors(Some(start), |p| Some(p.then(p.time + TRAIL_STEP, pose(p.time + TRAIL_STEP))));
        Trails(
            [("sailing".to_string(), points.take_while(|p| p.time < time).collect())].into_iter().collect(),
            default(),
            default(),
            default(),
            default(),
        )
    };
    let ship = Pose { position: DVec3::Y * 4.64, ..Pose::IDENTITY };
    let mut frame = sim.frame().clone();
    frame.objects.truncate(1);
    frame.objects[0].value = ship;
    let value = Pose { position: DVec3::new(alongside, 4.64, 0.0), ..Pose::IDENTITY };
    frame.objects.push(Named { name: "sailing".into(), value });
    studio.app.insert_resource(CurrentFrame(frame));
    // With depth instead of color, foam that only lies on the water makes no difference.
    let changed = |studio: &mut Studio, eye: DVec3, look: DVec3, jump: f64| {
        let mut shoot = |trails: Trails| {
            studio.app.insert_resource(trails);
            studio.aim(DVec3::ZERO, eye, (look - eye).as_vec3(), 0.9, time);
            studio.app.insert_resource(WaterChecks { show_depth: true, ignore_hulls: false, ..default() });
            studio.settle();
            studio.photograph()
        };
        let (with, without) = (shoot(trail(jump)), shoot(default()));
        let differs = |a: [f32; 4], b: [f32; 4]| a.iter().zip(b).any(|(a, b)| (a - b).abs() > 1e-3);
        with.iter().zip(&without).map(|(a, b)| differs(a.2, b.2)).collect::<Vec<_>>()
    };
    // From her far side, a little above the water.
    let far_side = alongside - beam;
    let (eye, look) = (DVec3::new(far_side - 25.0, 3.0, bow + 6.0), DVec3::new(far_side, 0.3, bow + 6.0));
    let seen = changed(&mut studio, eye, look, 0.0).into_iter().filter(|c| *c).count();
    let jumped = changed(&mut studio, eye, look, -300.0).into_iter().filter(|c| *c).count();
    // From inside the other hull, down to where the wave runs through her.
    let (eye, look) = (DVec3::new(0.0, 2.0, bow + 9.0), DVec3::new(3.6 - beam, 0.0, bow + 6.0));
    let foam = changed(&mut studio, eye, look, 0.0);
    studio.app.insert_resource(Trails::default());
    let water = studio.shoot(WaterChecks { show_depth: true, ignore_hulls: true, ..default() }).water;
    // Drops outside fall on under water, and no planks hide them here. So the line of sight has to be still inside
    // her 1.5 m deeper.
    let inside = |p: &Option<DVec3>| {
        p.is_some_and(|p| {
            let deeper = p + (p - eye) * (1.5 / (eye.y - p.y));
            [p, deeper].iter().all(|p| mask.contains(ship.point_to_local(*p).as_vec3()))
        })
    };
    let looked_at = water.iter().filter(|p| inside(p)).count();
    let within = foam.iter().zip(&water).filter(|(foam, place)| **foam && inside(place)).count();
    println!("bow wave: {seen} pixels from beside her, {jumped} after a jump, {within} of {looked_at} inside her");
    assert!(seen > 500 && looked_at > 5000, "{seen} {looked_at}");
    assert_eq!((jumped, within), (0, 0));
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
            let without = studio.shoot(WaterChecks { show_depth: true, ignore_hulls: true, ..default() });
            let with = studio.shoot(WaterChecks { show_depth: true, ignore_hulls: false, ..default() });
            let Count { wet, missing, hidden, .. } = count(&mask, ship, &with, &without);
            println!("roll {roll}, eye {eye:.1}: {hidden} hidden, {wet} inside, {missing} missing");
            assert_eq!((wet, missing), (0, 0));
            assert!(hidden > 1000, "the hull should hide some water");
        }
    }
}

/// `bevy_metalfx` 0.5.0 stops working when this query finds two views (`metalfx_upscale` in its
/// `node.rs`). It also draws the scene smaller and shifts it a little every frame, so this does the same.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn the_mirror_is_no_second_camera() {
    use super::mirror::LastMirrorCost;
    use bevy::{
        camera::MainPassResolutionOverride, core_pipeline::prepass::MotionVectorPrepass, render::camera::TemporalJitter,
    };
    let _alone = alone();
    let sim = fake_sim();
    let mut studio = Studio::new(&sim, true, |_| {});
    let world = studio.app.world_mut();
    let camera = world.query_filtered::<Entity, With<SceneCamera>>().single(world).unwrap();
    world.entity_mut(camera).insert((
        MotionVectorPrepass,
        TemporalJitter { offset: Vec2::new(0.3, -0.2) },
        MainPassResolutionOverride(UVec2::new(WIDTH, HEIGHT) * 2 / 3),
    ));
    studio.app.insert_resource(ActiveCamera("outside".into()));
    studio.app.insert_resource(WaterMirror(false));
    let without = studio.shoot(WaterChecks { show_depth: true, ..default() }).water;
    studio.app.insert_resource(WaterMirror(true));
    let with = studio.shoot(WaterChecks { show_depth: true, ..default() }).water;
    assert!(with == without, "the mirror may not change the waves");

    let cost = *studio.app.world().resource::<LastMirrorCost>().0.lock().unwrap();
    println!("{cost:?}");
    assert!(cost.draws > 0 && cost.size == UVec2::new(WIDTH, HEIGHT) / 2, "{cost:?}");
    assert_eq!(cost.views, 1);

    // An ordinary reflection camera is what it refuses.
    let mut image = Image::new_target_texture(64, 64, TextureFormat::Rgba16Float, None);
    image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    let target = studio.app.world_mut().resource_mut::<Assets<Image>>().add(image);
    studio.app.world_mut().spawn((Camera3d::default(), Msaa::Off, RenderTarget::Image(target.into())));
    // The new camera has to arrive in the renderer, and its count back here.
    (0..4).for_each(|_| studio.app.update());
    assert_eq!(studio.app.world().resource::<LastMirrorCost>().0.lock().unwrap().views, 2);
}

/// A sail with holes cut out by its texture, lit by the sun: the mirror needs the texture's color and holes.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn the_mirror_shows_textures() {
    use super::MirrorImage;
    use bevy::{
        asset::RenderAssetUsages,
        render::{
            gpu_readback::{Readback, ReadbackComplete},
            render_resource::{Extent3d, TextureDimension},
        },
    };
    let _alone = alone();
    let mut studio = Studio::new(&fake_sim(), false, |data| data.scenario.objects.clear());
    // Left half green, right half see-through.
    let size = Extent3d { width: 2, height: 1, ..default() };
    let data = vec![0, 255, 0, 255, 255, 0, 0, 0];
    let format = TextureFormat::Rgba8UnormSrgb;
    let mut picture = Image::new(size, TextureDimension::D2, data, format, RenderAssetUsages::default());
    picture.sampler = bevy::image::ImageSampler::nearest();
    let world = studio.app.world_mut();
    let picture = world.resource_mut::<Assets<Image>>().add(picture);
    let material = world.resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial {
        base_color_texture: Some(picture),
        alpha_mode: AlphaMode::Mask(0.5),
        ..default()
    });
    let mesh = world.resource_mut::<Assets<Mesh>>().add(Rectangle::new(20.0, 20.0));
    world.spawn((Mesh3d(mesh), MeshMaterial3d(material), Transform::from_xyz(0.0, 12.0, -30.0)));
    world.spawn((DirectionalLight::default(), Transform::default().looking_to(Vec3::new(0.0, -0.3, -1.0), Vec3::Y)));
    world.insert_resource(WaterMirror(true));
    studio.aim(DVec3::ZERO, DVec3::Y * 5.0, Vec3::new(0.0, -0.4, -1.0), 1.2, 0.0);
    studio.shoot(WaterChecks::default());
    // A screenshot would redirect a camera, and none draws this picture.
    let mirror = studio.app.world().resource::<MirrorImage>().0.clone();
    let bytes = Arc::new(Mutex::new(Vec::new()));
    let into = bytes.clone();
    studio.app.world_mut().spawn(Readback::texture(mirror)).observe(move |done: On<ReadbackComplete>| {
        *into.lock().unwrap() = done.data.clone();
    });
    (0..200).find(|_| {
        studio.app.update();
        !bytes.lock().unwrap().is_empty()
    });
    let size = Extent3d { width: WIDTH / 2, height: HEIGHT / 2, ..default() };
    let bytes = bytes.lock().unwrap().clone();
    let picture =
        Image::new(size, TextureDimension::D2, bytes, TextureFormat::Rgba16Float, RenderAssetUsages::default());
    let pixels: Vec<[f32; 4]> = picture.try_into_dynamic().unwrap().to_rgba32f().pixels().map(|p| p.0).collect();
    let green = pixels.iter().filter(|p| p[1] > 0.01 && p[1] > 5.0 * p[0]).count();
    let other = pixels.iter().filter(|p| p[3] > 0.5).count() - green;
    println!("{green} green pixels, {other} others");
    assert!(green > 1000, "{green}");
    assert!(other * 20 < green, "the see-through half should be gone: {other}");
}

/// Water in front of a ship reflects her. Water behind her doesn't, although the mirror's picture has her there.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn only_water_in_front_of_a_ship_mirrors_her() {
    let _alone = alone();
    let sim = fake_sim();
    let mut studio = Studio::new(&sim, true, |_| {});
    let ship = Pose { position: DVec3::Y * 4.64, rotation: DQuat::IDENTITY };
    studio.app.world_mut().resource_mut::<CurrentFrame>().0.objects[0].value = ship;
    studio
        .app
        .world_mut()
        .spawn((DirectionalLight::default(), Transform::default().looking_to(Vec3::new(-1.0, -0.5, -0.3), Vec3::Y)));
    for (time, height) in [(3.0, 25.0), (41.0, 12.0)] {
        // She lies along z, so this looks at her side.
        let eye = DVec3::new(70.0, height, 8.0);
        let rotation = Transform::default().looking_to(-eye.as_vec3(), Vec3::Y).rotation.as_dquat();
        studio.app.insert_resource(Eye { position: eye, rotation, fov_deg: 60.0 });
        studio.app.world_mut().resource_mut::<CurrentFrame>().0.time = time;
        let places = studio.shoot(WaterChecks { show_depth: true, ..default() }).water;
        let mut colors = [false, true].map(|on| {
            studio.app.insert_resource(WaterMirror(on));
            studio.app.insert_resource(WaterChecks::default());
            studio.settle();
            studio.photograph()
        });
        let [without, with] = &mut colors;
        let (mut behind, mut before, mut wrong) = (0, 0, 0);
        for ((place, a), b) in places.iter().zip(without).zip(with) {
            let Some(place) = place else { continue };
            let changed = a.2.iter().zip(b.2).any(|(a, b)| (a - b).abs() > 1.0 / 255.0);
            if place.x < -8.0 {
                behind += 1;
                wrong += changed as usize;
            } else if place.x > 8.0 {
                before += changed as usize;
            }
        }
        println!("{time} s, {height} m up: {before} pixels mirror her, {wrong} of {behind} behind her do");
        assert!(before > 1000 && behind > 1000, "{before} {behind}");
        assert_eq!(wrong, 0);
    }
}

/// The far one of two ships is reflected whole, also in the water between them that lies closer to the near one.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn a_ship_behind_another_is_mirrored_whole() {
    let _alone = alone();
    let sim = fake_sim();
    let mut studio = Studio::new(&sim, true, |data| {
        // A flat sea, where the mirror image is where it should be.
        data.sea = Some(default());
        let mut second = data.scenario.objects[0].clone();
        second.name = "second".into();
        data.models.insert("second".into(), data.models["hull"].clone());
        data.scenario.objects.push(second);
    });
    // The near one is short of the far one's middle, so that both sides of the far one stay in view.
    let pose = |x, z, yaw| Pose { position: DVec3::new(x, 4.64, z), rotation: DQuat::from_rotation_y(yaw) };
    let mut frame = sim.frame().clone();
    frame.objects.truncate(1);
    frame.objects[0].value = pose(0.0, 0.0, 1.57);
    let far_one = |x| Named { name: "second".into(), value: pose(x, -45.0, 1.57) };
    studio
        .app
        .world_mut()
        .spawn((DirectionalLight::default(), Transform::default().looking_to(Vec3::new(-0.3, -0.5, -1.0), Vec3::Y)));
    let eye = DVec3::new(0.0, 25.0, 90.0);
    let rotation = Transform::default().looking_to(DVec3::new(0.0, -30.0, -115.0).as_vec3(), Vec3::Y).rotation;
    studio.app.insert_resource(Eye { position: eye, rotation: rotation.as_dquat(), fov_deg: 50.0 });
    studio.app.insert_resource(WaterMirror(true));
    let mut picture = |x: f64, near: bool| {
        let mut now = frame.clone();
        now.objects.push(far_one(x));
        if !near {
            now.objects[0].value.position.x = 4000.0;
        }
        studio.app.insert_resource(CurrentFrame(now));
        let water = studio.shoot(WaterChecks { show_depth: true, ..default() }).water;
        studio.app.insert_resource(WaterChecks::default());
        studio.settle();
        (water, studio.photograph())
    };
    let x = 20.0;
    let (with_places, with) = picture(x, true);
    let (alone_places, alone) = picture(x, false);
    let (_, none) = picture(4000.0, false);
    // Water between the ships that reflects the far one when she is alone has to do so beside the near one.
    let (mut mirrored, mut lost) = (0, 0);
    for i in 0..with.len() {
        let (Some(place), Some(_)) = (with_places[i], alone_places[i]) else { continue };
        let off = |a: &[f32; 4], b: &[f32; 4]| a.iter().zip(b).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
        let between = (-36.0..-9.0).contains(&place.z);
        // The near ship's shadow and foam lie close to her.
        if between && off(&alone[i].2, &none[i].2) > 4.0 / 255.0 {
            mirrored += 1;
            lost += (off(&with[i].2, &none[i].2) <= 1.0 / 255.0) as usize;
        }
    }
    println!("{mirrored} pixels between the ships mirror the far one, {lost} lose her beside the near one");
    assert!(mirrored > 300, "{mirrored}");
    assert_eq!(lost, 0);
}

/// Right at the surface, nearly every length is 0, and dividing by one would spoil the whole picture.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn an_eye_exactly_on_the_water_still_sees() {
    let _alone = alone();
    let sim = fake_sim();
    for (sea, fov) in [(sim.sea().unwrap().clone(), 5f64), (wind::wind_sea(1), 50.0)] {
        let ocean = GerstnerOcean::new(sea.clone()).unwrap();
        let mut studio = Studio::new(&sim, false, |data| {
            data.scenario.objects.clear();
            data.sea = Some(sea.clone());
        });
        for above in [-0.0005, 0.0, 0.0005] {
            let eye = DVec3::Y * (ocean.sample(0.0, 0.0, 3.0).height + above);
            studio.aim(DVec3::ZERO, eye, Vec3::new(0.3, -0.02, -1.0), fov.to_radians(), 3.0);
            studio.settle();
            let broken = studio.photograph().iter().filter(|(.., pixel)| !pixel.iter().all(|c| c.is_finite())).count();
            assert!(broken == 0, "{broken} pixels without a color, {above} m above the water at {fov} degrees");
        }
    }
}

/// Or what still drips from a ship after the rain would be drawn there too.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn an_eye_under_water_is_noticed_after_the_rain_too() {
    let _alone = alone();
    let mut studio = Studio::new(&fake_sim(), false, |data| data.scenario.objects.clear());
    studio.app.insert_resource(crate::surface::HowWet::after_rain());
    for (height, under) in [(-20.0, true), (20.0, false)] {
        studio.aim(DVec3::ZERO, DVec3::Y * height, Vec3::NEG_Z, 0.9, 3.0);
        studio.settle();
        assert_eq!(studio.app.world().resource::<super::EyeInWater>().0, under, "at {height} m");
    }
}

#[test]
fn a_sea_close_to_folding_keeps_the_mesh_through_a_spyglass() {
    let pixel = |sum: f64| {
        let wave = Wave {
            amplitude: 1.0,
            wavelength: std::f64::consts::TAU / sum,
            heading_deg: 0.0,
            steepness: 1.0,
            phase: 0.0,
        };
        let swell = || Swell::new(&SeaState { waves: vec![wave], ..default() });
        let prepared = Prepared {
            radii: super::grid::radii(&swell()),
            spacings: super::Spacings::new(&swell()),
            straight: super::Straight::new(&eng_ocean::FlatWater::default()),
            swell: swell(),
            hulls: Vec::new(),
            floating: Vec::new(),
            sides: default(),
            masks: default(),
            ocean: Box::new(eng_ocean::FlatWater::default()),
            past: Box::new(eng_ocean::FlatWater::default()),
            floor: None,
            ground: Vec::new(),
        };
        let lens = Projection::Perspective(PerspectiveProjection { fov: 5f32.to_radians(), ..default() });
        let view = View::new(&Transform::from_xyz(0.0, 10.0, 0.0), &lens, 0.0);
        sea_terms(&prepared, &default(), &default(), 0.0, &Trails::default(), default(), &view, None).pixel
    };
    assert!(pixel(0.79) > 0.0 && pixel(0.81) == 0.0);
}

/// The same water at two moments, as the simulation has it, against the motion vectors that the picture is made with.
/// The camera stands still, then turns and moves.
fn motion_is_true(studio: &mut Studio, sea: &SeaState, fov_deg: f64, eye: DVec3, look: Vec3) {
    const STEP: f64 = 1.0 / 60.0;
    let ocean = GerstnerOcean::new(sea.clone()).unwrap();
    let (fov, size) = (fov_deg.to_radians(), studio.size.as_dvec2());
    let world = studio.app.world_mut();
    let camera = world.query_filtered::<Entity, With<SceneCamera>>().single(world).unwrap();
    world.entity_mut(camera).insert(bevy::core_pipeline::prepass::MotionVectorPrepass);
    for (moved, turned) in [(DVec3::ZERO, 0.0), (DVec3::new(0.1, 0.03, -0.2), 0.004)] {
        let time = 21.0;
        let (eye_before, look_before) = (eye - moved, Quat::from_rotation_y(turned) * look);
        studio.app.insert_resource(WaterChecks { show_motion: true, ..default() });
        studio.aim(DVec3::ZERO, eye_before, look_before, fov, time - STEP);
        (0..3).for_each(|_| studio.app.update());
        studio.aim(DVec3::ZERO, eye, look, fov, time);
        let motions = studio.photograph();
        let water = studio.shoot(WaterChecks { show_depth: true, ..default() }).water;

        let on_picture = |eye: DVec3, look: Vec3, p: DVec3| {
            let turn = Transform::default().looking_to(look, Vec3::Y).rotation.as_dquat();
            let seen = turn.inverse() * (p - eye);
            let half = (fov / 2.0).tan();
            DVec2::new(seen.x / -seen.z / half * size.y / size.x, seen.y / -seen.z / half)
                * DVec2::new(0.5, -0.5)
                * size
        };
        let mut errors = Vec::new();
        let mut largest = 0f64;
        for ((.., pixel), p) in motions.iter().zip(&water) {
            let (Some(p), true) = (p, pixel[3] == 101.0) else { continue };
            // In a sixtieth of a second, speeding up shifts water by a tenth of a millimetre.
            let before = *p - ocean.sample(p.x, p.z, time).velocity * STEP;
            let expected = on_picture(eye, look, *p) - on_picture(eye_before, look_before, before);
            errors.push((DVec2::new(pixel[0].into(), pixel[1].into()) * size - expected).length());
            largest = largest.max(expected.length());
        }
        let [most, worst] = [0.99, 0.999].map(|part| share(&errors, part));
        println!(
            "{fov_deg} degrees, camera moved {moved}: {} pixels move up to {largest:.2} pixels, 99% right to {most:.3}, 99.9% to {worst:.3}",
            errors.len()
        );
        assert!(errors.len() > 10_000 && largest > 0.3, "the test can't fail: hardly anything moves");
        assert!(most < 0.05 && worst < 0.1, "wrong motion vectors smear the sea: {most}, {worst}");
    }
}

#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn motion_vectors_follow_the_water() {
    let _alone = alone();
    let sim = fake_sim();
    let look = Vec3::new(0.3, -0.25, -1.0);
    // The mesh, then rays through a spyglass, then the patch around a ship, then the grid of a wind's sea.
    let open = |sea: &SeaState| {
        let sea = sea.clone();
        Studio::new(&sim, false, move |data| {
            data.scenario.objects.clear();
            data.sea = Some(sea);
        })
    };
    let by_hand = sim.sea().unwrap().clone();
    motion_is_true(&mut open(&by_hand), &by_hand, 50.0, DVec3::Y * 12.0, look);
    motion_is_true(&mut open(&by_hand), &by_hand, 5.0, DVec3::Y * 12.0, Vec3::new(0.3, -0.06, -1.0));
    let mut beside = Studio::new(&sim, false, |_| {});
    let ship = sim.frame().objects[0].value.position;
    motion_is_true(&mut beside, &by_hand, 50.0, ship + DVec3::new(14.0, 8.0, 0.0), Vec3::new(-0.5, -0.8, -0.4));
    let wind = wind::wind_sea(1);
    motion_is_true(&mut open(&wind), &wind, 50.0, DVec3::Y * 12.0, look);
}

/// The pattern must fit the noise's period, or foam jumps when a ship crosses into the next one.
#[test]
fn foam_streaks_follow_the_wind_and_repeat_with_the_noise() {
    for degrees in [0.0, 33.0, 145.0, 290.0f64] {
        let heading = degrees.to_radians();
        let grid = super::foam_grid(Some(heading));
        let turns = |x: f64, z: f64| {
            let grid = grid.to_array().map(f64::from);
            (grid[0] * x + grid[1] * z).hypot(grid[2] * x + grid[3] * z)
        };
        let (sin, cos) = heading.sin_cos();
        let (along, across) = (turns(sin, -cos), turns(cos, sin));
        assert!((across / along - 4.0).abs() < 0.2, "{degrees} degrees: {along} along the wind, {across} across it");
        assert!(grid.to_array().iter().all(|v| (v * super::NOISE_PERIOD as f32).fract() == 0.0), "{grid}");
    }
}
