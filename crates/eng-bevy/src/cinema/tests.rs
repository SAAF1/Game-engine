//! Looks at rendered pixels. Needs a GPU or Lavapipe.

use super::*;
use crate::{bevy_plugins, look::Quality, models::ModelPlugin, scene::ScenePlugin, shaders::*};
use bevy::{
    app::ScheduleRunnerPlugin,
    asset::{AssetPath, embedded_asset, embedded_path},
    camera::RenderTarget,
    log::LogPlugin,
    render::{
        RenderPlugin,
        render_resource::{AsBindGroup, PollType, TextureFormat, TextureUsages},
        renderer::RenderDevice,
        view::window::screenshot::{Screenshot, ScreenshotCaptured},
    },
    shader::ShaderRef,
    window::ExitCondition,
    winit::WinitPlugin,
};
use eng_core::DVec3;
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

const SIZE: u32 = 128;

/// One frame, drawn to the end. Without a window nothing else holds the app back: on a slow driver, such as Windows'
/// software one, frames would pile up until its memory is full, and then no picture ever comes.
fn update(app: &mut App) {
    app.update();
    app.world().resource::<RenderDevice>().poll(PollType::wait_indefinitely()).unwrap();
}

/// Row by row from the top.
type Picture = Vec<[f32; 4]>;

/// What the camera sees 50 m up when it looks that way.
fn view(app: &mut App, target: &Handle<Image>, look: Vec3) -> Picture {
    let turn = Transform::default().looking_to(look, Vec3::Y).rotation.as_dquat();
    *app.world_mut().resource_mut::<Eye>() = Eye { position: DVec3::Y * 50.0, rotation: turn, fov_deg: 60.0 };
    (0..4).for_each(|_| update(app));
    // Beside other tests a shader can take longer to load than that.
    let asked = Instant::now();
    while !app.world().resource::<ShaderProblems>().list().is_empty() && asked.elapsed() < Duration::from_secs(60) {
        update(app);
    }
    let picture = Arc::new(Mutex::new(None));
    let into = picture.clone();
    app.world_mut().spawn(Screenshot::image(target.clone())).observe(move |captured: On<ScreenshotCaptured>| {
        *into.lock().unwrap() = Some(captured.image.clone().try_into_dynamic().unwrap().to_rgba32f());
    });
    let asked = Instant::now();
    let picture = loop {
        update(app);
        if let Some(picture) = picture.lock().unwrap().take() {
            break picture;
        }
        assert!(asked.elapsed() < Duration::from_secs(120), "no picture arrived");
        std::thread::sleep(Duration::from_millis(1));
    };
    let problems = app.world().resource::<ShaderProblems>().list();
    assert!(problems.is_empty(), "{problems:?}");
    picture.pixels().map(|pixel| pixel.0).collect()
}

/// Where the light in the picture is centered, from -1 to 1 to the right and up, weighted by how bright it is.
fn brightest(app: &mut App, target: &Handle<Image>, look: Vec3) -> Vec2 {
    let picture = view(app, target, look);
    let (mut sum, mut all) = (Vec2::ZERO, 0.0);
    for (i, pixel) in (0..).zip(&picture) {
        let (x, y) = (i % SIZE, i / SIZE);
        let side = |i: u32| (i as f32 + 0.5) / SIZE as f32 * 2.0 - 1.0;
        let light = (pixel[0] + pixel[1] + pixel[2]).powi(4);
        sum += Vec2::new(side(x), -side(y)) * light;
        all += light;
    }
    sum / all
}

/// An empty world under one of our skies, and what its camera draws to.
fn under(light: Light, change: impl Fn(&mut SkyChoice), quality: Quality, add: fn(&mut App)) -> (App, Handle<Image>) {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/looks/sea.look.ron");
    let mut app = App::new();
    app.add_plugins((
        bevy_plugins()
            .set(WindowPlugin { primary_window: None, exit_condition: ExitCondition::DontExit, ..default() })
            .set(RenderPlugin { synchronous_pipeline_compilation: true, ..default() })
            .disable::<LogPlugin>()
            .disable::<WinitPlugin>(),
        ScheduleRunnerPlugin::default(),
        WatchShaders,
        (ScenePlugin, ModelPlugin, CinemaPlugin),
    ));
    add(&mut app);
    let mut cinema = Cinema::load(&file, light).unwrap();
    change(&mut cinema.choice);
    app.insert_resource(cinema).insert_resource(Look { light, quality });
    let mut image = Image::new_target_texture(SIZE, SIZE, TextureFormat::Rgba16Float, None);
    image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    let target = app.world_mut().resource_mut::<Assets<Image>>().add(image);
    app.world_mut().spawn((SceneCamera, Camera3d::default(), RenderTarget::Image(target.clone().into())));
    app.finish();
    app.cleanup();
    app.update();
    while *app.world().resource::<SceneStatus>() != SceneStatus::Ready {
        assert!(!matches!(app.world().resource(), SceneStatus::Failed(_)), "the sky can't be loaded");
        app.update();
    }
    // Measure light, not film: tone mapping makes the sun as bright as the sky around it.
    let world = app.world_mut();
    let camera = world.query_filtered::<Entity, With<SceneCamera>>().single(world).unwrap();
    let finished = world.query_filtered::<Entity, With<join::Joined>>().iter(world).next();
    world.entity_mut(finished.unwrap_or(camera)).insert(Tonemapping::None).remove::<(ColorGrading, Bloom)>();
    (app, target)
}

#[test]
fn the_sky_and_its_reflection_agree_with_the_sun() {
    [0.0, 90.0].into_iter().for_each(sky_and_sun_agree);
}

fn sky_and_sun_agree(turn: f32) {
    let (mut app, target) = under(Light::Sunset, |choice| choice.turn = turn, Quality::Low, |_| {});
    let world = app.world_mut();
    let sun = world.query_filtered::<&Transform, With<DirectionalLight>>().single(world).unwrap();
    let to_sun = *sun.back();
    let expected = Quat::from_rotation_y(turn.to_radians()) * -sun_direction(Light::Sunset).normalize();
    assert!(to_sun.distance(expected) < 1e-4, "turned by {turn}, sunlight comes from {to_sun}, not {expected}");
    let found = brightest(&mut app, &target, to_sun);
    assert!(found.length() < 0.1, "turned by {turn}, the sun should be in the middle, but is at {found}");

    // Now a mirror in front of a camera that turns its back on the sun. The light itself would shine in it too.
    let world = app.world_mut();
    let suns: Vec<_> = world.query_filtered::<Entity, With<DirectionalLight>>().iter(world).collect();
    suns.into_iter().for_each(|sun| {
        world.despawn(sun);
    });
    let mesh = world.resource_mut::<Assets<Mesh>>().add(Cuboid::new(40.0, 40.0, 0.1));
    let material = world.resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial {
        base_color: Color::WHITE,
        metallic: 1.0,
        perceptual_roughness: 0.0,
        ..default()
    });
    let at = Transform::from_translation(Vec3::Y * 50.0 - to_sun * 10.0).looking_to(to_sun, Vec3::Y);
    world.spawn((Mesh3d(mesh), MeshMaterial3d(material), at));
    let found = brightest(&mut app, &target, -to_sun);
    assert!(
        found.length() < 0.25,
        "turned by {turn}, the sun's glow should be mirrored in the middle, but is at {found}"
    );
}

#[test]
fn the_sky_turns_to_the_sun() {
    for light in [Light::Noon, Light::Morning, Light::Sunset] {
        let to_sun = -sun_direction(light).normalize();
        let height = to_sun.y;
        let in_sky = Vec3::new(0.0, height, -(1.0 - height * height).sqrt());
        assert!((turn_to_sun(-to_sun) * in_sky).distance(to_sun) < 1e-5, "{light:?}");
    }
}

#[test]
fn a_look_turns_the_sun_but_never_lifts_it() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/looks/golden.look.ron");
    let mut choice = Cinema::load(&file, Light::Sunset).unwrap().choice;
    let ways = [0.0, 90.0].map(|turn| {
        choice.turn = turn;
        light_direction(Light::Sunset, &choice).normalize()
    });
    assert!((ways[0].y - ways[1].y).abs() < 1e-6);
    // To the left: what came from ahead (-z) then comes from the left (-x).
    assert!((ways[1].x - ways[0].z).abs() < 1e-6 && (ways[1].z + ways[0].x).abs() < 1e-6);
}

/// A flat card that faces the camera of [`view`] when it looks along -z.
fn card(app: &mut App, ahead: f32, size: f32, color: Color, alpha_mode: AlphaMode) {
    let world = app.world_mut();
    let mesh = world.resource_mut::<Assets<Mesh>>().add(Rectangle::new(size, size));
    let look = StandardMaterial { base_color: color, unlit: true, alpha_mode, ..default() };
    let material = world.resource_mut::<Assets<StandardMaterial>>().add(look);
    world.spawn((Mesh3d(mesh), MeshMaterial3d(material), Transform::from_xyz(0.0, 50.0, -ahead)));
}

#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn glass_nearby_has_no_haze_whatever_is_behind_it() {
    let red = |wall: bool, glass: bool| {
        let (mut app, target) = under(Light::Noon, |_| {}, Quality::Low, |_| {});
        if wall {
            card(&mut app, 4000.0, 9000.0, Color::BLACK, AlphaMode::Opaque);
        }
        if glass {
            card(&mut app, 5.0, 3.0, Color::linear_rgba(1.0, 0.0, 0.0, 0.9), AlphaMode::Blend);
        }
        view(&mut app, &target, Vec3::NEG_Z)[(SIZE * SIZE / 2 + SIZE / 2) as usize]
    };
    let wall = red(true, false);
    assert!(wall[2] > 0.05, "the wall has no haze: {wall:?}");
    for behind in [true, false] {
        let (bare, seen) = (red(behind, false), red(behind, true));
        for i in 0..3 {
            let expected = 0.1 * bare[i] + if i == 0 { 0.9 } else { 0.0 };
            assert!((seen[i] - expected).abs() < 0.01, "wall {behind}: {seen:?} in front of {bare:?}");
        }
    }
}

#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn drizzle_stands_still_with_the_time() {
    // The share of pixels that change by a tenth of a drop between pictures of the same moment, and the greatest change.
    let changes = |ropes: usize| {
        let (mut app, target) = under(Light::Overcast, |choice| choice.drizzle = 1.0, Quality::Medium, |_| {});
        // Before anything dark, drops show.
        card(&mut app, 60.0, 200.0, Color::BLACK, AlphaMode::Opaque);
        let world = app.world_mut();
        let mesh = world.resource_mut::<Assets<Mesh>>().add(Cuboid::new(0.02, 4.0, 0.02));
        let look = StandardMaterial { base_color: Color::BLACK, unlit: true, ..default() };
        let material = world.resource_mut::<Assets<StandardMaterial>>().add(look);
        for i in 0..ropes {
            let at = Transform::from_xyz(0.09 * (i as f32 - 7.5), 50.0, -1.3).with_rotation(Quat::from_rotation_z(0.1));
            world.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(material.clone()), at));
        }
        let pictures = [(); 5].map(|_| view(&mut app, &target, Vec3::NEG_Z));
        let light: Vec<_> = pictures[0].iter().map(|p| p[1]).collect();
        let (most, least) = (light.iter().copied().fold(0.0, f32::max), light.iter().copied().fold(1.0, f32::min));
        assert!(most > least + 0.01, "no drops to be seen: {least} to {most}");
        let mut worst = (0.0_f32, 0.0_f32);
        for later in &pictures[1..] {
            let change = pictures[0].iter().zip(later).map(|(a, b)| (a[1] - b[1]).abs() / (most - least));
            let share = change.clone().filter(|c| *c > 0.1).count() as f32 / light.len() as f32;
            worst = (worst.0.max(share), worst.1.max(change.fold(0.0, f32::max)));
        }
        worst
    };
    let (share, _) = changes(0);
    assert!(share < 0.005, "{:.1}% of the pixels changed", share * 100.0);
    // Smoothing's shake moves the edges of thin things nearby. Drops may fade a little there, but not come and go.
    let (_, greatest) = changes(16);
    assert!(greatest < 0.5, "beside ropes a pixel changed by {greatest:.2} of a drop");
}

/// See `flicker.wesl`.
#[derive(Asset, AsBindGroup, TypePath, Clone)]
struct Flicker {}

impl Material for Flicker {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(AssetPath::from_path_buf(embedded_path!("flicker.wesl")).with_source("embedded"))
    }
}

#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn smoothing_forgets_restless_water_sooner() {
    let (mut app, target) = under(
        Light::Noon,
        |_| {},
        Quality::Medium,
        |app| {
            app.add_plugins(MaterialPlugin::<Flicker>::default());
            embedded_asset!(app, "flicker.wesl");
        },
    );
    let world = app.world_mut();
    let camera = world.query_filtered::<Entity, With<SceneCamera>>().single(world).unwrap();
    world.entity_mut(camera).remove::<Finish>();
    let mesh = world.resource_mut::<Assets<Mesh>>().add(Rectangle::new(50.0, 50.0));
    let material = world.resource_mut::<Assets<Flicker>>().add(Flicker {});
    world.spawn((Mesh3d(mesh), MeshMaterial3d(material), Transform::from_xyz(0.0, 50.0, -10.0)));
    (0..40).for_each(|_| update(&mut app));
    let picture = view(&mut app, &target, Vec3::NEG_Z);
    let contrast = |from: u32| {
        let part: Vec<_> = (from..from + 40)
            .flat_map(|x| (20..100).map(move |y| (x, y)))
            .map(|(x, y)| picture[(y * SIZE + x) as usize][1])
            .collect();
        let mean = part.iter().sum::<f32>() / part.len() as f32;
        (part.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / part.len() as f32).sqrt()
    };
    let (still, restless) = (contrast(12), contrast(76));
    // The board itself has 0.2. Without the rule for water both are 0.032.
    assert!(still < 0.05, "smoothing doesn't smooth: {still}");
    assert!(restless > 1.5 * still, "{restless} on water, {still} elsewhere");
}

/// See `broken.wesl`.
#[derive(Asset, AsBindGroup, TypePath, Clone)]
struct Broken {}

impl Material for Broken {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(AssetPath::from_path_buf(embedded_path!("broken.wesl")).with_source("embedded"))
    }
}

#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn a_broken_pixel_does_not_spread() {
    for share in [DrawnShare::default(), DrawnShare::BUILT_UP] {
        let (mut app, target) = under(
            Light::Noon,
            |_| {},
            Quality::Medium,
            |app| {
                app.add_plugins(MaterialPlugin::<Broken>::default());
                embedded_asset!(app, "broken.wesl");
            },
        );
        app.insert_resource(share);
        let world = app.world_mut();
        let mesh = world.resource_mut::<Assets<Mesh>>().add(Rectangle::new(50.0, 50.0));
        let material = world.resource_mut::<Assets<Broken>>().add(Broken {});
        world.spawn((Mesh3d(mesh), MeshMaterial3d(material), Transform::from_xyz(0.0, 50.0, -10.0)));
        (0..40).for_each(|_| update(&mut app));
        let picture = view(&mut app, &target, Vec3::NEG_Z);
        let most = picture.iter().map(|p| p[1]).fold(0.0, f32::max);
        let dark = picture.iter().filter(|p| p[1].is_nan() || p[1] < 0.5 * most).count();
        assert!(most > 0.0 && dark <= 9, "{dark} of {} pixels are dark with {share:?}", picture.len());
    }
}

#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn a_picture_built_up_from_smaller_ones_is_the_same() {
    let draw = |share: fn(&mut App)| {
        let (mut app, target) = under(Light::Noon, |_| {}, Quality::Medium, share);
        let world = app.world_mut();
        let mesh = world.resource_mut::<Assets<Mesh>>().add(Cuboid::new(0.25, 20.0, 0.01));
        let look = StandardMaterial { base_color: Color::BLACK, unlit: true, ..default() };
        let material = world.resource_mut::<Assets<StandardMaterial>>().add(look);
        for i in 0..5 {
            // 2.8 pixels wide.
            let at = Transform::from_xyz(2.0 * (i as f32 - 2.0), 50.0, -10.0)
                .with_rotation(Quat::from_rotation_z(0.15 * i as f32));
            world.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(material.clone()), at));
        }
        view(&mut app, &target, Vec3::NEG_Z);
        (0..60).for_each(|_| update(&mut app));
        let light: Vec<f32> = view(&mut app, &target, Vec3::NEG_Z).iter().map(|pixel| pixel[1]).collect();
        light
    };
    let every = draw(|_| {});
    let built = draw(|app| {
        app.insert_resource(DrawnShare::BUILT_UP);
    });
    let most = every.iter().copied().fold(0.0, f32::max);
    let off = |x: i32, y: i32| {
        let size = SIZE as i32;
        let (mut sum, mut count) = (0.0, 0);
        for row in 4..size - 4 {
            for column in 4..size - 4 {
                let other = every[((row + y) * size + column + x) as usize];
                sum += (built[(row * size + column) as usize] - other).abs() / most;
                count += 1;
            }
        }
        sum / count as f32
    };
    let here = off(0, 0);
    println!("{here} here, {:?} beside it", [off(1, 0), off(-1, 0), off(0, 1), off(0, -1)]);
    assert!(here < 0.01, "it is off by {:.1}% of the brightest", here * 100.0);
    for (x, y) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
        assert!(off(x, y) > here, "it is moved by about {x}, {y} pixels");
    }
}

/// The number stands by hand in both shaders.
#[test]
fn water_and_smoothing_mean_the_same_alpha() {
    assert!(include_str!("smooth.wesl").contains("const RESTLESS: f32 = 2.0;"));
    assert!(include_str!("../water/water.wesl").contains("picture.color.a = select(1.0, 2.0, view.mip_bias < 0.0"));
}
