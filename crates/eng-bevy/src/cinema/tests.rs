//! Looks at rendered pixels. Needs a GPU or Lavapipe.

use super::*;
use crate::{
    bevy_plugins,
    look::{Quality, Without},
    models::ModelPlugin,
    scene::{ScenePlugin, Thing},
    shaders::*,
    surface::{MakeWet, SurfacePlugin},
};
use bevy::{
    app::ScheduleRunnerPlugin,
    asset::{AssetPath, embedded_asset, embedded_path},
    camera::RenderTarget,
    gltf::GltfMaterialExtras,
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
    f32::consts::PI,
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
    view_from(app, target, DVec3::Y * 50.0, look)
}

fn view_from(app: &mut App, target: &Handle<Image>, position: DVec3, look: Vec3) -> Picture {
    let turn = Transform::default().looking_to(look, Vec3::Y).rotation.as_dquat();
    *app.world_mut().resource_mut::<Eye>() = Eye { position, rotation: turn, fov_deg: 60.0 };
    // Beside other tests a shader can take some frames to load, and what it draws is missing from them. Smoothing would
    // carry that into the picture: start afresh until four frames in a row were whole.
    let asked = Instant::now();
    let mut whole = 0;
    while whole < 4 {
        update(app);
        if app.world().resource::<ShaderProblems>().list().is_empty() || asked.elapsed() > Duration::from_secs(60) {
            whole += 1;
        } else {
            whole = 0;
            app.world_mut().resource_mut::<Origin>().set_changed();
        }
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
    for light in [Light::Noon, Light::Morning, Light::Sunset, Light::Night] {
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

/// See `veil.wesl`. Like shallow water it isn't in the depth that is drawn first.
#[derive(Asset, AsBindGroup, TypePath, Clone)]
struct Veil {
    #[uniform(0)]
    air: Air,
    alpha_mode: AlphaMode,
}

impl Material for Veil {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(AssetPath::from_path_buf(embedded_path!("veil.wesl")).with_source("embedded"))
    }

    fn alpha_mode(&self) -> AlphaMode {
        self.alpha_mode
    }

    fn enable_prepass() -> bool {
        false
    }
}

/// What the camera sees of something black, `ahead` metres away, in front of a black wall that is all haze.
fn black_in_haze(ahead: f32, own_haze: bool) -> [f32; 4] {
    let change = |choice: &mut SkyChoice| {
        (choice.visibility_km, choice.clear_m, choice.haze_glow) = (1.0, 0.0, 0.3);
        choice.haze_tint = Vec3::new(1.2, 1.0, 0.6);
    };
    let (mut app, target) = under(Light::Sunset, change, Quality::Low, |app| {
        app.add_plugins(MaterialPlugin::<Veil>::default());
        embedded_asset!(app, "veil.wesl");
    });
    card(&mut app, 8000.0, 9000.0, Color::BLACK, AlphaMode::Opaque);
    let world = app.world_mut();
    let haze = world.query::<&Haze>().single(world).unwrap();
    let (air, alpha_mode) = match own_haze {
        true => (haze.into(), AlphaMode::Premultiplied),
        false => (Air::default(), AlphaMode::Opaque),
    };
    let mesh = world.resource_mut::<Assets<Mesh>>().add(Rectangle::new(ahead, ahead));
    let material = world.resource_mut::<Assets<Veil>>().add(Veil { air, alpha_mode });
    world.spawn((Mesh3d(mesh), MeshMaterial3d(material), Transform::from_xyz(0.0, 50.0, -ahead)));
    view(&mut app, &target, Vec3::NEG_Z)[(SIZE * SIZE / 2 + SIZE / 2) as usize]
}

#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn haze_spares_what_is_near_and_is_measured_to_what_is_seen() {
    let light = |ahead: f32| black_in_haze(ahead, false).iter().take(3).sum::<f32>();
    let far = light(5000.0);
    assert!(far > 0.1, "there is no haze: {far}");
    let (near, half) = (light(100.0) / far, light(500.0) / far);
    assert!(near < 0.01, "at a tenth of the visibility {near} of the haze covers it");
    assert!((0.2..0.5).contains(&half), "at half the visibility {half} of the haze covers it");
}

#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn what_is_drawn_after_the_haze_gets_the_same_haze() {
    for ahead in [200.0, 700.0] {
        let (pass, own) = (black_in_haze(ahead, false), black_in_haze(ahead, true));
        let apart = (0..3).map(|i| (pass[i] - own[i]).abs() / pass[i]).fold(0.0, f32::max);
        assert!(apart < 0.03, "{ahead} m away: {own:?}, but the pass gives {pass:?}");
    }
}

#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn haze_covers_the_low_sky_as_far_up_as_the_look_says() {
    // Haze without any blue, so blue is what is left of the sky.
    let blue = |tint: Vec3, band: f32, up: f32| {
        let change = |choice: &mut SkyChoice| (choice.haze_tint, choice.haze_band) = (tint, band);
        let (mut app, target) = under(Light::Noon, change, Quality::Low, |_| {});
        let way = Vec3::new(0.0, up.to_radians().sin(), -up.to_radians().cos());
        view(&mut app, &target, way)[(SIZE * SIZE / 2 + SIZE / 2) as usize][2]
    };
    let hazy = Vec3::new(1.0, 1.0, 0.2);
    for (band, up, covered) in [(1.146, 6.0, false), (10.0, 6.0, true), (10.0, 30.0, false)] {
        let left = blue(hazy, band, up) / blue(Vec3::ONE, band, up);
        assert_eq!(covered, left < 0.75, "{up} degrees up under a band of {band}, {left} of the blue is left");
        assert!(covered || left > 0.98, "{up} degrees up under a band of {band}, only {left} of the blue is left");
    }
}

#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn mist_hangs_in_patches_over_far_land_only() {
    // A black wall in clear air, `ahead` metres away. How much light the rows from `first` to `last` send, dimmest and brightest.
    let light = |quality: Quality, mist: f32, ahead: f32, first: u32, last: u32| {
        let change = |choice: &mut SkyChoice| (choice.visibility_km, choice.mist) = (50.0, mist);
        let (mut app, target) = under(Light::Noon, change, quality, |_| {});
        card(&mut app, ahead, 4.0 * ahead, Color::BLACK, AlphaMode::Opaque);
        let picture = view(&mut app, &target, Vec3::NEG_Z);
        let rows = &picture[(first * SIZE) as usize..(last * SIZE) as usize];
        let light = rows.iter().map(|p| p[0] + p[1] + p[2]);
        (light.clone().fold(f32::MAX, f32::min), light.fold(0.0, f32::max))
    };
    // The wall from the height of the eye down to 60 m below it.
    let (least, most) = light(Quality::Medium, 1.0, 500.0, SIZE / 2, SIZE * 5 / 8);
    assert!(most > 0.1 && least < 0.5 * most, "no patches: {least} to {most}");
    let clear = |what: &str, (_, most): (f32, f32)| assert!(most < 0.01, "{what}: {most}");
    clear("the look has none", light(Quality::Medium, 0.0, 500.0, 0, SIZE));
    clear("the lowest quality has none", light(Quality::Low, 1.0, 500.0, 0, SIZE));
    clear("nearby there is none", light(Quality::Medium, 1.0, 60.0, 0, SIZE));
    clear("low over the sea there is none", light(Quality::Medium, 1.0, 500.0, SIZE - 8, SIZE));
}

#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn low_clouds_hang_over_the_horizon_only() {
    // The share of the picture they change by a twentieth or more, looking so many degrees up. Without smoothing, which
    // shifts every edge by part of a pixel from one run to the next.
    let changed = |quality: Quality, much: f32, up: f32| {
        let [without, with] = [0.0, much].map(|low_clouds| {
            let change = |choice: &mut SkyChoice| (choice.visibility_km, choice.low_clouds) = (50.0, low_clouds);
            let (mut app, target) = under(Light::Noon, change, quality, |app| {
                app.insert_resource(Without { smoothing: true, ..default() });
            });
            view(&mut app, &target, Quat::from_rotation_x(up.to_radians()) * Vec3::NEG_Z)
        });
        let changed = without.iter().zip(&with).filter(|(a, b)| (a[1] - b[1]).abs() > 0.05 * a[1]).count();
        changed as f32 / without.len() as f32
    };
    let (many, few) = (changed(Quality::Medium, 1.0, 5.0), changed(Quality::Medium, 0.5, 5.0));
    assert!(many > 0.01 && many < 0.5 && few < 0.7 * many, "{many} with all, {few} with half");
    assert_eq!(changed(Quality::Medium, 1.0, 70.0), 0.0, "high up there are none");
    assert_eq!(changed(Quality::Low, 1.0, 5.0), 0.0, "the lowest quality has none");
}

#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn low_clouds_are_only_warm_when_the_sun_is_out() {
    // Red over blue where there are clouds, compared with the same sky without them.
    let warmth = |light: Light, glow: f32| {
        let [without, with] = [0.0, 1.0].map(|low_clouds| {
            let change = |choice: &mut SkyChoice| {
                (choice.visibility_km, choice.low_clouds, choice.haze_glow) = (50.0, low_clouds, glow);
                choice.rain = 0.0;
            };
            let (mut app, target) = under(light, change, Quality::Medium, |app| {
                app.insert_resource(Without { smoothing: true, ..default() });
            });
            view(&mut app, &target, Quat::from_rotation_x(5f32.to_radians()) * Vec3::NEG_Z)
        });
        let clouds = without.iter().zip(&with).filter(|(a, b)| (a[1] - b[1]).abs() > 0.05 * a[1]);
        let sums = clouds.fold([0.0; 4], |s, (a, b)| [s[0] + a[0], s[1] + a[2], s[2] + b[0], s[3] + b[2]]);
        (sums[2] / sums[3]) / (sums[0] / sums[1])
    };
    let (sunny, sunless) = (warmth(Light::Noon, 0.5), warmth(Light::Overcast, 0.0));
    println!("{sunny} times as warm as the sky with a sun, {sunless} without");
    assert!(sunny > 1.2 && (0.9..1.1).contains(&sunless), "{sunny} with a sun, {sunless} without");
}

#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn mist_stays_in_place_when_the_origin_moves() {
    // The same wall seen from the same place in the world. The eye is close enough to each origin to leave it there.
    let [here, moved] = [DVec3::ZERO, DVec3::new(500.0, 0.0, -300.0)].map(|origin| {
        let change = |choice: &mut SkyChoice| (choice.visibility_km, choice.mist) = (50.0, 1.0);
        let (mut app, target) = under(Light::Noon, change, Quality::Medium, |_| {});
        card(&mut app, 500.0, 2000.0, Color::BLACK, AlphaMode::Opaque);
        let world = app.world_mut();
        world.resource_mut::<Origin>().0 = origin;
        for mut wall in world.query_filtered::<&mut Transform, With<Mesh3d>>().iter_mut(world) {
            wall.translation -= origin.as_vec3();
        }
        let picture = view(&mut app, &target, Vec3::NEG_Z);
        assert_eq!(app.world().resource::<Origin>().0, origin);
        picture
    });
    // Smoothing starts afresh when the origin moves, so single pixels at an edge may differ a little.
    let all: f32 = here.iter().map(|p| p[1]).sum();
    let change = here.iter().zip(&moved).map(|(a, b)| (a[1] - b[1]).abs()).sum::<f32>() / all;
    assert!(all > 500.0 && change < 0.02, "changed by {change} of {all}");
}

#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn rain_stands_still_with_the_time() {
    // The share of pixels that change by a tenth of a drop between pictures of the same moment, and the greatest change.
    let changes = |ropes: usize| {
        let (mut app, target) = under(Light::Overcast, |choice| choice.rain = 0.7, Quality::Medium, |_| {});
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

/// Our own surface with nothing special about it.
const PLAIN: &str = r#"{"surface":{"variation":0,"wear":0,"wearColor":[0,0,0],"grime":0,"soak":1,"patina":0,"patinaColor":[0,0,0],"translucent":0,"grain":[0,1],"untile":false}}"#;

/// A level wooden floor 1.5 m below the eye of [`view`].
fn floor(app: &mut App, light: f32) -> Entity {
    let world = app.world_mut();
    let floor = Plane3d::default().mesh().size(12.0, 12.0).build().with_generated_tangents().unwrap();
    let mesh = world.resource_mut::<Assets<Mesh>>().add(floor);
    let look = StandardMaterial { base_color: Color::linear_rgb(light, light, light), ..default() };
    let material = world.resource_mut::<Assets<StandardMaterial>>().add(look);
    let flat = Transform::from_xyz(0.0, 48.5, 0.0);
    world.spawn((Mesh3d(mesh), MeshMaterial3d(material), flat, GltfMaterialExtras { value: PLAIN.into() })).id()
}

#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn far_rain_is_as_bright_as_the_sky_and_hides_more_with_distance() {
    // Light in squares of 16 pixels, so that single clouds and drops don't count.
    let squares = |rain: f32, way: Vec3, wall: Option<f32>| {
        let (mut app, target) = under(Light::Overcast, |choice| choice.rain = rain, Quality::Medium, |_| {});
        if let Some(ahead) = wall {
            card(&mut app, ahead, 4.0 * ahead, Color::BLACK, AlphaMode::Opaque);
        }
        let picture = view(&mut app, &target, way);
        let mut squares = [0.0; (SIZE / 16 * SIZE / 16) as usize];
        for (i, pixel) in picture.iter().enumerate() {
            let (x, y) = (i as u32 % SIZE / 16, i as u32 / SIZE / 16);
            squares[(y * SIZE / 16 + x) as usize] += pixel[1] / 256.0;
        }
        squares
    };
    for way in [Vec3::NEG_Z, Vec3::X, Vec3::new(-1.0, 0.0, 1.0)] {
        // Only the sky, above the middle of the picture. Hard rain blurs its clouds.
        let (dry, wet) = (squares(0.0, way, None), squares(1.0, way, None));
        let sky = ..(SIZE / 16 * SIZE / 32) as usize;
        let changed = wet[sky].iter().sum::<f32>() / dry[sky].iter().sum::<f32>();
        assert!((0.8..1.25).contains(&changed), "{way}: {changed:.2} of the sky's light");
        for row in wet[sky].chunks((SIZE / 16) as usize) {
            for pair in row.windows(2) {
                let step = pair[0].max(pair[1]) / pair[0].min(pair[1]);
                assert!(step < 1.25, "{way}: a dark band in the rain, {step:.2} times as bright beside it: {row:.2?}");
            }
        }
    }
    let middle = |ahead: f32| squares(1.0, Vec3::NEG_Z, Some(ahead))[(SIZE / 16 * SIZE / 32 + SIZE / 32) as usize];
    let light = [40.0, 150.0, 600.0].map(middle);
    assert!(light.windows(2).all(|pair| pair[1] > 1.5 * pair[0]), "{light:?}");
}

#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn no_rain_falls_under_a_roof() {
    // The brightest drop before something dark that stands nearer than the veils.
    let brightest = |roof: Option<f32>| {
        let (mut app, target) = under(Light::Overcast, |choice| choice.rain = 0.7, Quality::Medium, |_| {});
        card(&mut app, 9.0, 40.0, Color::BLACK, AlphaMode::Opaque);
        if let Some(y) = roof {
            roofs::put_up(app.world_mut(), y, 20.0);
        }
        view(&mut app, &target, Vec3::NEG_Z).iter().map(|pixel| pixel[1]).fold(0.0, f32::max)
    };
    let (open, above, below) = (brightest(None), brightest(Some(60.0)), brightest(Some(40.0)));
    assert!(open > 0.01 && below > 0.01, "no drops to be seen: {open} in the open, {below} over a roof");
    assert!(above < 0.002, "it rains through the roof: {above}, and {open} without one");
}

#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn plain_shapes_keep_rain_off_too() {
    let (mut app, target) = under(Light::Overcast, |choice| choice.rain = 0.7, Quality::Medium, |_| {});
    card(&mut app, 9.0, 40.0, Color::BLACK, AlphaMode::Opaque);
    let board = app.world_mut().resource_mut::<Assets<Mesh>>().add(Cuboid::new(40.0, 0.2, 40.0));
    app.world_mut()
        .spawn((Thing::Object("roof".into()), Transform::from_xyz(0.0, 50.0, 0.0), Visibility::default()))
        .with_child((Mesh3d(board), Transform::from_xyz(0.0, 10.0, 0.0)));
    let brightest = view(&mut app, &target, Vec3::NEG_Z).iter().map(|pixel| pixel[1]).fold(0.0, f32::max);
    assert!(brightest < 0.002, "it rains through a roof made of a plain shape: {brightest}");
}

#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn roofs_keep_light_off_without_rain_too() {
    // The eye is 50 m up. Under a deck, shadow maps take over from roofs.
    let maps = |roof: f32| {
        let (mut app, target) = under(
            Light::Overcast,
            |choice| (choice.wetness, choice.rain) = (0.0, 0.0),
            Quality::Medium,
            |app| {
                app.insert_resource(Without { rain: true, ..default() });
            },
        );
        roofs::put_up(app.world_mut(), roof, 20.0);
        view(&mut app, &target, Vec3::NEG_Z);
        let above = app.world().resource::<LitFromAbove>();
        assert!(above.roofed);
        above.maps
    };
    assert!(maps(52.0) && !maps(40.0));
}

#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn a_place_made_wet_is_dark_and_the_rest_stays_dry() {
    let (mut app, target) = under(
        Light::Overcast,
        |choice| (choice.wetness, choice.rain) = (0.0, 0.0),
        Quality::Medium,
        |app| {
            app.add_plugins(SurfacePlugin);
        },
    );
    let on = floor(&mut app, 0.4);
    // Where the eye looks, and some metres beyond. Straight down, the overcast light overhead would shine back.
    let look = |app: &mut App| {
        let picture = view(app, &target, Vec3::new(0.0, -1.0, -1.0));
        let light = |x: u32, y: u32| {
            let part = (0..64).map(|i| picture[((y + i / 8) * SIZE + x + i % 8) as usize][1]);
            part.sum::<f32>() / 64.0
        };
        (light(60, 60), light(2, 2))
    };
    look(&mut app);
    let dry = look(&mut app);
    app.world_mut().write_message(MakeWet { on, at: Vec3::new(0.0, 48.5, -1.5), radius: 0.8, amount: 1.0 });
    let wet = look(&mut app);
    assert!(wet.0 < 0.75 * dry.0, "the wet place isn't darker: {} and {} before", wet.0, dry.0);
    assert!((wet.1 / dry.1 - 1.0).abs() < 0.05, "it is wet far beside the place: {} and {} before", wet.1, dry.1);
}

#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn a_wet_floor_mirrors_what_stands_on_it() {
    // How much more red than blue there is on the floor, in front of a red wall.
    let red = |wet: f32, quality: Quality| {
        let (mut app, target) = under(
            Light::Overcast,
            |choice| (choice.wetness, choice.rain) = (wet, 0.0),
            quality,
            |app| {
                app.add_plugins(SurfacePlugin);
            },
        );
        card(&mut app, 6.0, 6.0, Color::linear_rgb(1.0, 0.0, 0.0), AlphaMode::Opaque);
        floor(&mut app, 0.05);
        let picture = view(&mut app, &target, Vec3::NEG_Z);
        // The wall ends in the floor 14° below the middle. This row is a little nearer.
        let row = &picture[(SIZE * 13 / 16 * SIZE) as usize..][..SIZE as usize];
        row.iter().map(|pixel| pixel[0] - pixel[2]).sum::<f32>() / SIZE as f32
    };
    let (dry, wet, plain) = (red(0.0, Quality::Medium), red(1.0, Quality::Medium), red(1.0, Quality::Low));
    assert!(dry.abs() < 0.02 && plain.abs() < 0.02, "red without a mirror: dry {dry}, low quality {plain}");
    assert!(wet > 0.02, "the floor doesn't mirror the wall: {wet}");
}

#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn reflections_in_a_film_end_softly() {
    let (mut app, target) = under(
        Light::Overcast,
        |choice| (choice.wetness, choice.rain) = (0.6, 0.0),
        Quality::Medium,
        |app| {
            app.add_plugins(SurfacePlugin);
        },
    );
    floor(&mut app, 0.05);
    // A red wall one metre high. The film shows its top 23° below the middle of the picture, its foot at 14°.
    let world = app.world_mut();
    let mesh = world.resource_mut::<Assets<Mesh>>().add(Rectangle::new(12.0, 1.0));
    let look = StandardMaterial { base_color: Color::linear_rgb(1.0, 0.0, 0.0), unlit: true, ..default() };
    let material = world.resource_mut::<Assets<StandardMaterial>>().add(look);
    world.spawn((Mesh3d(mesh), MeshMaterial3d(material), Transform::from_xyz(0.0, 49.0, -6.0)));
    let picture = view(&mut app, &target, Vec3::NEG_Z);
    let red = |y: u32| {
        let row = &picture[(y * SIZE) as usize..][..SIZE as usize];
        row.iter().map(|pixel| pixel[0] - pixel[2]).sum::<f32>() / SIZE as f32
    };
    let rows: Vec<_> = (SIZE * 3 / 4..SIZE).map(red).collect();
    let most = rows.iter().copied().fold(0.0, f32::max);
    let step = rows.windows(2).map(|two| (two[0] - two[1]).abs()).fold(0.0, f32::max) / most;
    assert!(most > 0.02 && step < 0.2, "{step:.2} of the reflection ends from one row to the next, at most {most}");
}

#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn drops_ring_and_burst_on_a_wet_floor() {
    let floor_in = |rain: f32, quality: Quality, roof: f32| {
        let (mut app, target) = under(
            Light::Overcast,
            |choice| (choice.wetness, choice.rain) = (1.0, rain),
            quality,
            |app| {
                app.add_plugins(SurfacePlugin);
                // It shakes the camera, so pictures would differ by how many frames went before them.
                app.world_mut().resource_mut::<Without>().smoothing = true;
            },
        );
        floor(&mut app, 0.05);
        roofs::put_up(app.world_mut(), roof, 20.0);
        view(&mut app, &target, Vec3::new(0.0, -1.0, -1.0)).iter().map(|pixel| pixel[1]).collect::<Vec<_>>()
    };
    // How much neighboring pixels differ. Under a roof high above there are neither streaks nor splashes, but rings don't know
    // of it.
    let restless = |quality: Quality| {
        let picture = floor_in(0.7, quality, 60.0);
        picture.windows(2).map(|two| (two[0] - two[1]).abs()).sum::<f32>() / picture.iter().sum::<f32>()
    };
    let (rings, none) = (restless(Quality::Medium), restless(Quality::Low));
    assert!(rings > 1.1 * none, "no rings to be seen: {rings}, and {none} without them");
    // The same streaks fall at the same moment, whether what they land on is known or lies far below the floor.
    let splashes = |rain: f32| {
        let (with, without) = (floor_in(rain, Quality::Medium, 48.5), floor_in(rain, Quality::Medium, 20.0));
        let light = without.iter().sum::<f32>() / without.len() as f32;
        with.iter().zip(&without).filter(|(a, b)| **a > **b + 0.05 * light).count()
    };
    let (some, none) = (splashes(0.7), splashes(0.0));
    assert!(some > 50 && 3 * none < some, "{some} pixels show splashes, and {none} without rain");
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
    // Turning the camera starts smoothing afresh, so it settles after that.
    view(&mut app, &target, Vec3::NEG_Z);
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
    // The board itself has 0.2. Without the rule for water both are 0.0004, with it water has 0.038.
    assert!(still < 0.005, "smoothing doesn't smooth: {still}");
    assert!(restless > 0.02, "{restless} on water, {still} elsewhere");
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

/// Five dark bars before the sky, 2.8 pixels wide. How green each pixel is once the picture has settled.
fn bars(light: Light, rain: f32, change: fn(&mut App)) -> Vec<f32> {
    let (mut app, target) = under(light, |choice| choice.rain = rain, Quality::Medium, change);
    let world = app.world_mut();
    let mesh = world.resource_mut::<Assets<Mesh>>().add(Cuboid::new(0.25, 20.0, 0.01));
    let look = StandardMaterial { base_color: Color::BLACK, unlit: true, ..default() };
    let material = world.resource_mut::<Assets<StandardMaterial>>().add(look);
    for i in 0..5 {
        let at = Transform::from_xyz(2.0 * (i as f32 - 2.0), 50.0, -10.0)
            .with_rotation(Quat::from_rotation_z(0.15 * i as f32));
        world.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(material.clone()), at));
    }
    view(&mut app, &target, Vec3::NEG_Z);
    (0..60).for_each(|_| update(&mut app));
    view(&mut app, &target, Vec3::NEG_Z).iter().map(|pixel| pixel[1]).collect()
}

/// How far two pictures are apart, as a share of the brightest pixel, if one is moved by this many pixels.
fn apart(one: &[f32], other: &[f32], x: i32, y: i32) -> f32 {
    let size = SIZE as i32;
    let most = other.iter().copied().fold(0.0, f32::max);
    let (mut sum, mut count) = (0.0, 0);
    for row in 4..size - 4 {
        for column in 4..size - 4 {
            let beside = other[((row + y) * size + column + x) as usize];
            sum += (one[(row * size + column) as usize] - beside).abs() / most;
            count += 1;
        }
    }
    sum / count as f32
}

#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn a_picture_built_up_from_smaller_ones_is_the_same() {
    let every = bars(Light::Noon, 0.0, |_| {});
    let built = bars(Light::Noon, 0.0, |app| {
        app.insert_resource(DrawnShare::BUILT_UP);
    });
    let off = |x, y| apart(&built, &every, x, y);
    let here = off(0, 0);
    println!("{here} here, {:?} beside it", [off(1, 0), off(-1, 0), off(0, 1), off(0, -1)]);
    assert!(here < 0.01, "it is off by {:.1}% of the brightest", here * 100.0);
    for (x, y) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
        assert!(off(x, y) > here, "it is moved by about {x}, {y} pixels");
    }
}

/// The grey of far rain is behind them. Laid over the finished picture it cut them along the edges of the small pixels and
/// let 41% of the sky shine through.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn far_rain_does_not_cut_ropes() {
    // How bright each pixel is compared with the middle one of its row, which is sky or sea.
    let compared = |rain, change| -> Vec<f32> {
        bars(Light::Overcast, rain, change)
            .chunks(SIZE as usize)
            .flat_map(|row| {
                let mut sorted = row.to_vec();
                sorted.sort_by(f32::total_cmp);
                row.iter().map(move |pixel| pixel / sorted[SIZE as usize / 2])
            })
            .collect()
    };
    let dry = compared(0.0, |_| {});
    let rainy = compared(1.0, |app| {
        app.insert_resource(Without { rain_drops: true, ..default() }).insert_resource(DrawnShare(0.5));
    });
    let (mut on, mut beside) = (Vec::new(), Vec::new());
    let size = SIZE as usize;
    for at in (4..size - 4).flat_map(|row| (4..size - 4).map(move |column| row * size + column)) {
        let nearest = (0..4).find(|&off| dry[at - off] < 0.2 || dry[at + off] < 0.2);
        match nearest {
            Some(0) => on.push(rainy[at]),
            Some(2 | 3) => beside.push(rainy[at]),
            _ => {}
        }
    }
    let mean = |all: &[f32]| all.iter().sum::<f32>() / all.len() as f32;
    let (through, beside) = (mean(&on), mean(&beside));
    println!("{through} on them, {beside} beside them");
    assert!(through < 0.08, "{:.0}% of the sky shines through them", through * 100.0);
    assert!(beside > 0.95, "they leave a shadow beside them: {beside}");
}

/// Ropes half a pixel wide slide along before the sky. Drawn with a quarter of the pixels they had holes in 8% of the rows,
/// because one with three sides looks narrower than its radius says.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn thin_moving_ropes_stay_whole_in_a_quarter_of_the_pixels() {
    let (mut app, target) = under(
        Light::Noon,
        |_| {},
        Quality::Medium,
        |app| {
            app.add_plugins(SurfacePlugin).insert_resource(DrawnShare(0.5));
        },
    );
    let world = app.world_mut();
    let (radius, ahead) = (0.022, 10.0);
    let mut rope = Cylinder::new(radius, 24.0).mesh().resolution(3).without_caps().build();
    // What marks a rope, see `thin.wesl`.
    rope.insert_attribute(Mesh::ATTRIBUTE_UV_1, vec![[0.0, 1.0 + radius]; rope.count_vertices()]);
    rope.generate_tangents().unwrap();
    let mesh = world.resource_mut::<Assets<Mesh>>().add(rope);
    let look = StandardMaterial { base_color: Color::BLACK, perceptual_roughness: 1.0, reflectance: 0.0, ..default() };
    let material = world.resource_mut::<Assets<StandardMaterial>>().add(look);
    let tilt = |i: usize| 0.03 + 0.04 * i as f32;
    let ropes = [0, 1, 2, 3, 4].map(|i| {
        let at = Transform::from_xyz(1.5 * i as f32 - 3.0, 50.0, -ahead).with_rotation(Quat::from_rotation_z(tilt(i)));
        let extras = GltfMaterialExtras { value: PLAIN.into() };
        world.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(material.clone()), at, extras)).id()
    });
    view(&mut app, &target, Vec3::NEG_Z);
    let slide = |app: &mut App| {
        for rope in ropes {
            app.world_mut().get_mut::<Transform>(rope).unwrap().translation.x += 0.01;
        }
        update(app);
    };
    (0..12).for_each(|_| slide(&mut app));
    let pixel = 2.0 * ahead * 30_f32.to_radians().tan() / SIZE as f32;
    let half = SIZE as f32 / 2.0;
    let (mut rows, mut holes) = (0, 0);
    for _ in 0..8 {
        let picture = Arc::new(Mutex::new(None));
        let into = picture.clone();
        app.world_mut().spawn(Screenshot::image(target.clone())).observe(move |captured: On<ScreenshotCaptured>| {
            *into.lock().unwrap() = Some(captured.image.clone().try_into_dynamic().unwrap().to_rgba32f());
        });
        let picture = (0..100)
            .find_map(|_| {
                slide(&mut app);
                picture.lock().unwrap().take()
            })
            .expect("a picture arrives");
        for (i, rope) in ropes.into_iter().enumerate() {
            let middle = app.world().get::<Transform>(rope).unwrap().translation.x;
            // How much of the sky's light each row of the rope takes away. The picture is a few steps old.
            let taken: Vec<_> = (8..SIZE - 8)
                .filter_map(|y| {
                    let up = (half - y as f32 - 0.5) * pixel;
                    let x = ((middle - up * tilt(i).tan()) / pixel + half) as u32;
                    let light = |x: u32| picture.get_pixel(x, y).0[1];
                    let around = x.checked_sub(3)?..x + 3;
                    (around.end < SIZE).then(|| 1.0 - around.map(light).fold(f32::MAX, f32::min) / light(4))
                })
                .collect();
            let mut sorted = taken.clone();
            sorted.sort_by(f32::total_cmp);
            let usual = sorted[sorted.len() / 2];
            assert!(usual > 0.3, "rope {i} hides only {:.0}% of the sky", usual * 100.0);
            rows += taken.len();
            holes += taken.iter().filter(|taken| **taken < 0.5 * usual).count();
        }
    }
    let share = holes as f32 / rows as f32;
    println!("holes in {:.1}% of {rows} rows", share * 100.0);
    assert!(share < 0.02, "the ropes have holes in {:.1}% of their rows", share * 100.0);
}

#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn fewer_last_steps_change_nothing() {
    let draw = |steps, tones| {
        let (mut app, target) = under(
            Light::Sunset,
            |_| {},
            Quality::Medium,
            |app| {
                app.insert_resource(DrawnShare::BUILT_UP);
            },
        );
        app.insert_resource(steps);
        let world = app.world_mut();
        // The camera was made with the usual steps.
        let mut finished = world.query::<&mut join::Joined>().single_mut(world).unwrap();
        finished.steps = steps;
        let finished = world.query_filtered::<Entity, With<join::Joined>>().single(world).unwrap();
        let grade = Grade { contrast: 1.2, warmth: 0.02, saturation: 1.1, dim_saturation: 1.0, glare: 0.3 };
        world.entity_mut(finished).insert((
            tones,
            color(&grade),
            Bloom { intensity: grade.glare, ..Bloom::NATURAL },
            Finish { grain: 0.0, corners: 0.2, sharpness: 0.5 },
        ));
        view(&mut app, &target, Vec3::new(0.0, 0.1, -1.0));
        (0..40).for_each(|_| update(&mut app));
        view(&mut app, &target, Vec3::new(0.0, 0.1, -1.0))
    };
    for tones in [Tonemapping::TonyMcMapface, Tonemapping::AgX] {
        let usual = draw(LastSteps::Apart, tones);
        for steps in [LastSteps::InJoin, LastSteps::ToScreen] {
            let fewer = draw(steps, tones);
            let most =
                usual.iter().zip(&fewer).flat_map(|(a, b)| (0..3).map(|i| (a[i] - b[i]).abs())).fold(0.0, f32::max);
            println!("{tones:?}, {steps:?}: {most}");
            assert!(most < 0.02, "{tones:?} differ by {most} with {steps:?}");
        }
    }
}

/// The number stands by hand in both shaders.
#[test]
fn water_and_smoothing_mean_the_same_alpha() {
    assert!(include_str!("smooth.wesl").contains("const RESTLESS: f32 = 2.0;"));
    let water = include_str!("../water/water.wesl");
    assert!(water.contains("return select(1.0, 2.0, view.mip_bias < 0.0"));
    assert!(water.contains("picture.color.a = solid("));
}

#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn sky_without_corner_shading_changes_nothing() {
    // Without smoothing over frames, which never takes two pictures alike.
    let rail = |add: fn(&mut App)| {
        let (mut app, target) = under(Light::Overcast, |choice| choice.rain = 0.0, Quality::Medium, add);
        let floor = floor(&mut app, 0.4);
        let world = app.world_mut();
        world.entity_mut(floor).get_mut::<Transform>().unwrap().rotate_x(0.1);
        let mesh = world.resource_mut::<Assets<Mesh>>().add(Cuboid::new(0.07, 1.6, 0.07));
        let material = world.resource_mut::<Assets<StandardMaterial>>().add(Color::linear_rgb(0.4, 0.4, 0.4));
        for i in 0..12 {
            let at = Transform::from_xyz(0.2 * i as f32 - 1.1, 49.3, -2.0).with_rotation(Quat::from_rotation_z(0.2));
            world.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(material.clone()), at));
        }
        view(&mut app, &target, Vec3::new(0.0, -0.3, -1.0))
    };
    let [without, everywhere, saving] = [
        rail(|app| {
            app.insert_resource(Without { smoothing: true, occlusion: true, ..default() });
        }),
        rail(|app| {
            app.insert_resource(Without { smoothing: true, dry_corners: true, ..default() });
        }),
        rail(|app| {
            app.insert_resource(Without { smoothing: true, ..default() });
        }),
    ];
    let changed = |a: &Picture, b: &Picture, by: f32| {
        a.iter().zip(b).filter(|(a, b)| (0..3).any(|i| (a[i] - b[i]).abs() > by * a[i].max(b[i]))).count()
    };
    let shaded = changed(&without, &everywhere, 0.02);
    assert!(shaded > 1000, "hardly anything has corner shading here: {shaded} pixels");
    assert_eq!(changed(&everywhere, &saving, 0.0), 0, "pixels changed");
}

#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn haze_left_out_where_nobody_sees_it_changes_nothing() {
    // Ground from 450 m below the eye out to 18 km, where the haze is thick, and the sky above it.
    let ground = |add: fn(&mut App)| {
        let (mut app, target) = under(Light::Overcast, |choice| choice.rain = 0.0, Quality::Medium, add);
        let floor = floor(&mut app, 0.4);
        let flat = Transform::from_xyz(0.0, -400.0, 0.0).with_scale(Vec3::splat(3000.0));
        app.world_mut().entity_mut(floor).insert(flat);
        view(&mut app, &target, Vec3::new(0.0, -0.3, -1.0))
    };
    let [without, everywhere, saving] = [
        ground(|app| {
            app.insert_resource(Without { smoothing: true, haze: true, ..default() });
        }),
        ground(|app| {
            app.insert_resource(Without { smoothing: true, sparing_haze: true, ..default() });
        }),
        ground(|app| {
            app.insert_resource(Without { smoothing: true, ..default() });
        }),
    ];
    let changed = |a: &Picture, b: &Picture, by: f32| {
        a.iter().zip(b).filter(|(a, b)| (0..3).any(|i| (a[i] - b[i]).abs() > by * a[i].max(b[i]))).count()
    };
    let hazy = changed(&without, &everywhere, 0.02);
    let (spared, seen) = (changed(&everywhere, &saving, 0.0), changed(&everywhere, &saving, 0.002));
    assert!(hazy > 1000, "hardly any haze here: {hazy} pixels");
    // So thin a haze that only some pixels change at all.
    assert!(spared > 100, "nothing was spared: {spared} pixels");
    assert_eq!(seen, 0, "pixels changed that one can see");
}

/// What a white floor sends up from its middle, seen from 50 m above some places in the world.
fn floor_under(clouds: f32, places: &[DVec3]) -> Vec<f32> {
    let change = |choice: &mut SkyChoice| (choice.clouds, choice.visibility_km) = (clouds, 500.0);
    let (mut app, target) = under(Light::Morning, change, Quality::Low, |_| {});
    let world = app.world_mut();
    let mesh = world.resource_mut::<Assets<Mesh>>().add(Rectangle::new(4000.0, 4000.0));
    let look = StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 1.0, reflectance: 0.0, ..default() };
    let material = world.resource_mut::<Assets<StandardMaterial>>().add(look);
    world.spawn((Mesh3d(mesh), MeshMaterial3d(material), Transform::from_rotation(Quat::from_rotation_x(-PI / 2.0))));
    let seen = |place: &DVec3| {
        // The floor stays below Bevy's (0, 0, 0), which goes along.
        app.world_mut().resource_mut::<Origin>().0 = DVec3::new(place.x, 0.0, place.z);
        let eye = *place + DVec3::Y * 50.0;
        let pixel =
            view_from(&mut app, &target, eye, Vec3::new(0.0, -1.0, -0.01))[(SIZE * SIZE / 2 + SIZE / 2) as usize];
        pixel[0] + pixel[1] + pixel[2]
    };
    places.iter().map(seen).collect()
}

#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn clouds_shade_the_ground_where_eng_env_says() {
    let places: Vec<_> = (0..20).map(|i| DVec3::new(f64::from(i) * 173.0, 0.0, f64::from(i * i) * -31.0)).collect();
    let towards = -sun_direction(Light::Morning).normalize().as_dvec3();
    let light = |cover: f64, place: &DVec3| {
        eng_env::Clouds { cover, height: 900.0, drift: default() }.light(*place, towards) as f32
    };
    let (clear, closed, half) = (floor_under(0.0, &places), floor_under(1.0, &places), floor_under(0.5, &places));
    let mut seen = Vec::new();
    for (i, place) in places.iter().enumerate() {
        // The sky's light stays the same. Without it, this much of the sun's is left.
        let sun = (clear[i] - closed[i]) / (1.0 - light(1.0, place));
        assert!(sun > 0.2 * clear[i], "the sun hardly matters: {sun} of {}", clear[i]);
        let left = 1.0 - (clear[i] - half[i]) / sun;
        assert!((left - light(0.5, place)).abs() < 0.03, "{place}: {left} instead of {}", light(0.5, place));
        seen.push(left);
    }
    assert!(seen.iter().any(|left| *left < 0.4) && seen.iter().any(|left| *left > 0.9), "{seen:?}");
}
