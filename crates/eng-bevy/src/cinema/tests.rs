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
fn under(light: Light, quality: Quality, add: fn(&mut App)) -> (App, Handle<Image>) {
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
    app.insert_resource(Cinema::load(&file, light).unwrap()).insert_resource(Look { light, quality });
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
    world.entity_mut(camera).insert(Tonemapping::None).remove::<(ColorGrading, Bloom)>();
    (app, target)
}

#[test]
fn the_sky_and_its_reflection_agree_with_the_sun() {
    let (mut app, target) = under(Light::Sunset, Quality::Low, |_| {});
    let to_sun = -sun_direction(Light::Sunset).normalize();
    let found = brightest(&mut app, &target, to_sun);
    assert!(found.length() < 0.1, "the sun should be in the middle, but is at {found}");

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
    assert!(found.length() < 0.25, "the sun's glow should be mirrored in the middle, but is at {found}");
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
        let (mut app, target) = under(Light::Noon, Quality::Low, |_| {});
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
    let (mut app, target) = under(Light::Overcast, Quality::Medium, |_| {});
    // Before anything dark, drops show.
    card(&mut app, 60.0, 200.0, Color::BLACK, AlphaMode::Opaque);
    let pictures = [(); 3].map(|_| view(&mut app, &target, Vec3::NEG_Z));
    let light: Vec<_> = pictures[0].iter().map(|p| p[1]).collect();
    let (most, least) = (light.iter().copied().fold(0.0, f32::max), light.iter().copied().fold(1.0, f32::min));
    assert!(most > least + 0.02, "no drops to be seen: {least} to {most}");
    for later in &pictures[1..] {
        let moved = pictures[0].iter().zip(later).filter(|(a, b)| (a[1] - b[1]).abs() > 0.1 * (most - least));
        let moved = moved.count() as f32 / light.len() as f32;
        assert!(moved < 0.005, "{:.1}% of the pixels changed", moved * 100.0);
    }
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
    let (mut app, target) = under(Light::Noon, Quality::Medium, |app| {
        app.add_plugins(MaterialPlugin::<Flicker>::default());
        embedded_asset!(app, "flicker.wesl");
    });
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

/// The number stands by hand in both shaders.
#[test]
fn water_and_smoothing_mean_the_same_alpha() {
    assert!(include_str!("smooth.wesl").contains("const RESTLESS: f32 = 2.0;"));
    assert!(include_str!("../water/water.wesl").contains("picture.color.a = select(1.0, 2.0, view.mip_bias < 0.0"));
}
