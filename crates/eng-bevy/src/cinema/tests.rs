//! Looks at rendered pixels. Needs a GPU or Lavapipe.

use super::*;
use crate::{bevy_plugins, look::Quality, models::ModelPlugin, scene::ScenePlugin, shaders::*};
use bevy::{
    app::ScheduleRunnerPlugin,
    camera::RenderTarget,
    render::{
        Render, RenderApp, RenderPlugin, RenderSystems,
        render_resource::{CachedPipelineState, PipelineCache, PipelineDescriptor, PollType, TextureFormat, TextureUsages},
        renderer::{RenderAdapterInfo, RenderDevice},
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

/// Straight to stderr, past the test runner's capture.
fn say(what: &str) {
    use std::io::Write;
    static START: std::sync::LazyLock<Instant> = std::sync::LazyLock::new(Instant::now);
    let _ = writeln!(std::io::stderr(), "[{:7.1}] {what}", START.elapsed().as_secs_f32());
}

fn report(
    pipelines: Res<PipelineCache>,
    adapter: Res<RenderAdapterInfo>,
    mut last: Local<(Option<Instant>, String)>,
) {
    let (mut counts, mut open, mut broken) = ([0; 4], vec![], vec![]);
    for pipeline in pipelines.pipelines() {
        let name = match &pipeline.descriptor {
            PipelineDescriptor::RenderPipelineDescriptor(d) => &d.label,
            PipelineDescriptor::ComputePipelineDescriptor(d) => &d.label,
            PipelineDescriptor::MeshPipelineDescriptor(d) => &d.label,
        };
        let name = name.as_deref().unwrap_or("?");
        let kind = match &pipeline.state {
            CachedPipelineState::Queued => 0,
            CachedPipelineState::Creating(_) => 1,
            CachedPipelineState::Ok(_) => 2,
            CachedPipelineState::Err(error) => {
                broken.push(format!("{name}: {error}"));
                3
            }
        };
        counts[kind] += 1;
        if kind < 2 {
            open.push(name.to_owned());
        }
    }
    let now = format!("queued/compiling/ok/failed {counts:?} open {open:?} broken {broken:?}");
    if last.0.is_none() {
        say(&format!("adapter {:?}", **adapter));
    }
    if last.0.is_none_or(|at| at.elapsed() > Duration::from_secs(5)) || last.1 != now {
        say(&now);
        *last = (Some(Instant::now()), now);
    }
}

/// One frame, drawn to the end. Without a window nothing else holds the app back: on a slow driver, such as Windows'
/// software one, frames would pile up until its memory is full, and then no picture ever comes.
fn update(app: &mut App) {
    app.update();
    app.world().resource::<RenderDevice>().poll(PollType::wait_indefinitely()).unwrap();
}

/// Where the light in the picture is centered, from -1 to 1 to the right and up, weighted by how bright it is.
fn brightest(app: &mut App, target: &Handle<Image>, look: Vec3) -> Vec2 {
    say("first four updates");
    let turn = Transform::default().looking_to(look, Vec3::Y).rotation.as_dquat();
    *app.world_mut().resource_mut::<Eye>() = Eye { position: DVec3::Y * 50.0, rotation: turn, fov_deg: 60.0 };
    (0..4).for_each(|_| update(app));
    let picture = Arc::new(Mutex::new(None));
    let into = picture.clone();
    app.world_mut().spawn(Screenshot::image(target.clone())).observe(move |captured: On<ScreenshotCaptured>| {
        *into.lock().unwrap() = Some(captured.image.clone().try_into_dynamic().unwrap().to_rgba32f());
    });
    // By the clock: on a slow graphics card this small scene goes through hundreds of updates before one is drawn.
    let asked = Instant::now();
    let mut updates = 0;
    let picture = loop {
        let before = Instant::now();
        update(app);
        updates += 1;
        if before.elapsed().as_secs_f32() > 0.5 {
            say(&format!("update {updates} took {:.1} s", before.elapsed().as_secs_f32()));
        }
        if let Some(picture) = picture.lock().unwrap().take() {
            say(&format!("picture after {updates} updates, {:.1} s", asked.elapsed().as_secs_f32()));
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
            .set(RenderPlugin { synchronous_pipeline_compilation: std::env::var("ASYNC").is_err(), ..default() })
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
    app.sub_app_mut(RenderApp).add_systems(Render, report.after(RenderSystems::Render));
    say("finish");
    app.finish();
    app.cleanup();
    say("first update");
    app.update();
    say("loading");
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
