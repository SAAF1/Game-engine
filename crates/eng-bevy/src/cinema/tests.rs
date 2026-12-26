//! Looks at rendered pixels. Needs a GPU or Lavapipe.

use super::*;
use crate::{bevy_plugins, look::Quality, models::ModelPlugin, scene::ScenePlugin, shaders::*};
use bevy::{
    app::ScheduleRunnerPlugin,
    camera::RenderTarget,
    log::LogPlugin,
    render::{
        RenderPlugin,
        render_resource::{PollType, TextureFormat, TextureUsages},
        renderer::RenderDevice,
        view::window::screenshot::{Screenshot, ScreenshotCaptured},
    },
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

/// Where the light in the picture is centered, from -1 to 1 to the right and up, weighted by how bright it is.
fn brightest(app: &mut App, target: &Handle<Image>, look: Vec3) -> Vec2 {
    let turn = Transform::default().looking_to(look, Vec3::Y).rotation.as_dquat();
    *app.world_mut().resource_mut::<Eye>() = Eye { position: DVec3::Y * 50.0, rotation: turn, fov_deg: 60.0 };
    (0..4).for_each(|_| update(app));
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
    let (mut sum, mut all) = (Vec2::ZERO, 0.0);
    for (x, y, pixel) in picture.enumerate_pixels() {
        let side = |i: u32| (i as f32 + 0.5) / SIZE as f32 * 2.0 - 1.0;
        let light = (pixel.0[0] + pixel.0[1] + pixel.0[2]).powi(4);
        sum += Vec2::new(side(x), -side(y)) * light;
        all += light;
    }
    sum / all
}

#[test]
fn the_sky_and_its_reflection_agree_with_the_sun() {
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
    app.insert_resource(Cinema::load(&file, Light::Sunset).unwrap())
        .insert_resource(Look { light: Light::Sunset, quality: Quality::Low });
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
