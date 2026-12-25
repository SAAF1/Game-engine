//! One man, posed, in one light, from fixed cameras, to PNG. No window, no simulation.
//! Everything is an argument, so before and after pictures differ only in what changed.

mod guard;
mod light;

use bevy::{
    animation::RepeatAnimation,
    app::ScheduleRunnerPlugin,
    asset::{AssetPlugin, UnapprovedPathMode},
    camera::RenderTarget,
    core_pipeline::tonemapping::Tonemapping,
    ecs::system::SystemParam,
    gltf::Gltf,
    mesh::morph::MorphWeights,
    prelude::*,
    render::{
        RenderPlugin,
        render_resource::{TextureFormat, TextureUsages},
        view::window::screenshot::{Screenshot, ScreenshotCaptured},
    },
    window::ExitCondition,
    winit::WinitPlugin,
    world_serialization::WorldInstanceReady,
};
use clap::{Parser, ValueEnum};
use eng_bevy::character::CharacterDetail;
use eng_bevy::shaders::{ShaderProblems, WatchShaders};
use light::Rig;
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

/// Pictures of one man in one light.
#[derive(Parser, Resource, Clone)]
struct Args {
    /// A man made by tools/characters (.glb).
    man: PathBuf,
    #[arg(long, value_enum, default_value = "noon")]
    light: Rig,
    /// Cameras, separated by commas: full, side, rear, bust, face, profile, eyes, hair, collar, cuff, hem.
    #[arg(long, value_delimiter = ',', default_value = "full,bust,face")]
    views: Vec<String>,
    /// A clip in the man's file.
    #[arg(long)]
    clip: Option<String>,
    /// Second of the clip to show.
    #[arg(long, default_value_t = 0.0)]
    at: f32,
    /// Face shapes, such as smile=0.6. May be repeated.
    #[arg(long)]
    shape: Vec<String>,
    /// How his skin, eyes, hair and cloth are drawn: high, low, or Bevy's plain material to compare with.
    #[arg(long, value_enum, default_value = "high")]
    detail: Detail,
    #[arg(long, default_value = "out/portrait")]
    out: PathBuf,
    #[arg(long, default_value_t = 720)]
    width: u32,
    #[arg(long, default_value_t = 960)]
    height: u32,
}

#[derive(Clone, Copy, ValueEnum)]
enum Detail {
    High,
    Low,
    Plain,
}

/// Camera: degrees round him from the front towards his left, what it looks at, distance, opening in degrees.
/// Heights are for a man of 1.75 m.
fn view(name: &str) -> Option<(f32, Vec3, f32, f32)> {
    Some(match name {
        "full" => (18., Vec3::new(0.02, 0.88, 0.), 5.4, 21.),
        "side" => (90., Vec3::new(0.02, 0.88, 0.), 5.4, 21.),
        "rear" => (200., Vec3::new(0.02, 0.88, 0.), 5.4, 21.),
        "bust" => (20., Vec3::new(0.02, 1.46, 0.), 2.1, 21.),
        "face" => (12., Vec3::new(0.05, 1.615, 0.), 1.15, 19.),
        "profile" => (82., Vec3::new(0.05, 1.615, 0.), 1.15, 19.),
        "eyes" => (8., Vec3::new(0.12, 1.635, 0.), 0.55, 15.),
        "hair" => (55., Vec3::new(0.03, 1.68, 0.), 0.9, 18.),
        "collar" => (28., Vec3::new(0.08, 1.45, -0.04), 0.75, 20.),
        "cuff" => (60., Vec3::new(0.05, 1.2, -0.36), 0.75, 20.),
        "hem" => (40., Vec3::new(0.04, 0.10, -0.18), 0.8, 20.),
        _ => return None,
    })
}

/// Frames timed before each picture.
const TIMED: u32 = 4;

#[derive(Resource)]
struct Studio {
    target: Handle<Image>,
    camera: Entity,
    man: Handle<Gltf>,
    spawned: bool,
    ready: bool,
    next: usize,
    /// Frames still to draw before the next picture.
    wait: u32,
    taking: bool,
    since: Option<Instant>,
}

fn main() -> AppExit {
    let args = Args::parse();
    if let Some(bad) = args.views.iter().find(|v| view(v).is_none()) {
        eprintln!("there is no camera called `{bad}`");
        return AppExit::error();
    }
    if let Err(refused) = guard::check(&args.man, &args.out) {
        eprintln!("{refused}");
        return AppExit::error();
    }
    if let Err(error) = std::fs::create_dir_all(&args.out) {
        eprintln!("{}: {error}", args.out.display());
        return AppExit::error();
    }
    let detail = match args.detail {
        Detail::High => CharacterDetail::High,
        Detail::Low => CharacterDetail::Low,
        Detail::Plain => CharacterDetail::Plain,
    };
    App::new()
        .add_plugins((
            DefaultPlugins
                .set(WindowPlugin { primary_window: None, exit_condition: ExitCondition::DontExit, ..default() })
                .set(RenderPlugin { synchronous_pipeline_compilation: true, ..default() })
                // Men may live anywhere: private ones are never inside this repo.
                .set(AssetPlugin { unapproved_path_mode: UnapprovedPathMode::Allow, ..default() })
                .disable::<WinitPlugin>(),
            ScheduleRunnerPlugin::run_loop(Duration::ZERO),
            eng_bevy::character::CharacterPlugin,
            WatchShaders,
        ))
        .insert_resource(detail)
        .insert_resource(args)
        .add_systems(Startup, setup)
        .add_systems(Update, (spawn_man, take_pictures).chain())
        .run()
}

fn setup(
    mut commands: Commands,
    args: Res<Args>,
    server: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut image = Image::new_target_texture(args.width, args.height, TextureFormat::Rgba8UnormSrgb, None);
    image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    let target = images.add(image);
    let camera = commands
        .spawn((
            Camera3d::default(),
            Msaa::Sample4,
            Tonemapping::TonyMcMapface,
            RenderTarget::Image(target.clone().into()),
        ))
        .id();
    light::spawn(args.light, &mut commands, &mut images, camera);
    if args.light != Rig::Flat {
        commands.spawn((
            Mesh3d(meshes.add(Plane3d::default().mesh().size(6., 6.))),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: Color::srgb(0.42, 0.36, 0.29),
                perceptual_roughness: 0.9,
                ..default()
            })),
        ));
    }
    let path = args.man.canonicalize().expect("checked in main");
    commands.insert_resource(Studio {
        target,
        camera,
        man: server.load(path),
        spawned: false,
        ready: false,
        next: 0,
        wait: 0,
        taking: false,
        since: None,
    });
}

fn spawn_man(
    mut commands: Commands,
    mut studio: ResMut<Studio>,
    files: Res<Assets<Gltf>>,
    server: Res<AssetServer>,
    mut exit: MessageWriter<AppExit>,
) {
    if studio.spawned {
        return;
    }
    if let bevy::asset::LoadState::Failed(error) = server.load_state(&studio.man) {
        eprintln!("the man doesn't load: {error}");
        exit.write(AppExit::error());
        return;
    }
    if !server.is_loaded_with_dependencies(&studio.man) {
        return;
    }
    let file = files.get(&studio.man).expect("just loaded");
    commands.spawn(WorldAssetRoot(file.scenes[0].clone())).observe(pose);
    studio.spawned = true;
}

#[derive(SystemParam)]
struct Rigging<'w, 's> {
    children: Query<'w, 's, &'static Children>,
    players: Query<'w, 's, &'static mut AnimationPlayer>,
    weights: Query<'w, 's, &'static mut MorphWeights>,
    files: Res<'w, Assets<Gltf>>,
    meshes: Res<'w, Assets<Mesh>>,
    clips: ResMut<'w, Assets<AnimationGraph>>,
}

fn pose(
    ready: On<WorldInstanceReady>,
    mut commands: Commands,
    args: Res<Args>,
    mut studio: ResMut<Studio>,
    mut rig: Rigging,
    mut exit: MessageWriter<AppExit>,
) {
    let file = rig.files.get(&studio.man).expect("loaded before he was spawned");
    let mut shapes_found = args.shape.is_empty();
    let parts: Vec<_> = rig.children.iter_descendants(ready.entity).collect();
    if let Some(name) = &args.clip {
        let Some(clip) = file.named_animations.get(name.as_str()) else {
            eprintln!("there is no clip called `{name}` in this man");
            exit.write(AppExit::error());
            return;
        };
        let (graph, node) = AnimationGraph::from_clip(clip.clone());
        let graph = rig.clips.add(graph);
        for &part in &parts {
            if let Ok(mut player) = rig.players.get_mut(part) {
                player.play(node).set_repeat(RepeatAnimation::Never).seek_to(args.at).pause();
                commands.entity(part).insert(AnimationGraphHandle(graph.clone()));
            }
        }
    }
    for &part in &parts {
        let Ok(mut weights) = rig.weights.get_mut(part) else { continue };
        let names = weights.first_mesh().and_then(|m| rig.meshes.get(m)).and_then(|m| m.morph_target_names());
        let Some(names) = names.map(<[String]>::to_vec) else { continue };
        for shape in &args.shape {
            let Some((name, value)) = shape.split_once('=') else { continue };
            if let (Some(i), Ok(value)) = (names.iter().position(|n| n == name), value.parse::<f32>()) {
                weights.weights_mut()[i] = value;
                shapes_found = true;
            }
        }
    }
    if !shapes_found {
        eprintln!("none of the face shapes {:?} exist in this man", args.shape);
        exit.write(AppExit::error());
    }
    studio.ready = true;
}

fn take_pictures(
    mut commands: Commands,
    args: Res<Args>,
    mut studio: ResMut<Studio>,
    problems: Res<ShaderProblems>,
    mut cameras: Query<(&mut Transform, &mut Projection), With<Camera3d>>,
    mut exit: MessageWriter<AppExit>,
) {
    if !studio.ready || studio.taking {
        return;
    }
    if studio.wait == 0 {
        let Some(name) = args.views.get(studio.next) else {
            let problems = problems.list();
            if problems.is_empty() {
                exit.write(AppExit::Success);
            } else {
                eprintln!("the pictures can't be trusted:\n{}", problems.join("\n"));
                exit.write(AppExit::error());
            }
            return;
        };
        let (angle, target, distance, opening) = view(name).expect("checked in main");
        let a = angle.to_radians();
        // His left is -Z.
        let eye = target + distance * Vec3::new(a.cos(), 0.02, -a.sin());
        let (mut place, mut lens) = cameras.get_mut(studio.camera).expect("spawned in setup");
        *place = Transform::from_translation(eye).looking_at(target, Vec3::Y);
        *lens = Projection::Perspective(PerspectiveProjection { fov: opening.to_radians(), near: 0.05, ..default() });
        studio.wait = if studio.next == 0 { 12 } else { 6 };
        return;
    }
    studio.wait -= 1;
    if studio.wait == TIMED {
        studio.since = Some(Instant::now());
    }
    if studio.wait > 0 {
        return;
    }
    if let Some(since) = studio.since.take() {
        // Only good for comparing pictures taken on the same machine.
        let each = since.elapsed().as_secs_f32() * 1000. / TIMED as f32;
        println!("{}: {each:.0} ms a frame", args.views[studio.next]);
    }
    let light = format!("{:?}", args.light).to_lowercase();
    let file = args.out.join(format!("{light}_{}.png", args.views[studio.next]));
    studio.taking = true;
    commands.spawn(Screenshot::image(studio.target.clone())).observe(
        move |captured: On<ScreenshotCaptured>, mut studio: ResMut<Studio>, mut exit: MessageWriter<AppExit>| {
            let saved = match captured.image.clone().try_into_dynamic() {
                Ok(image) => image.to_rgb8().save(&file).map_err(|e| e.to_string()),
                Err(error) => Err(error.to_string()),
            };
            match saved {
                Ok(()) => {
                    println!("wrote {}", file.display());
                    studio.taking = false;
                    studio.next += 1;
                }
                Err(error) => {
                    eprintln!("{}: {error}", file.display());
                    exit.write(AppExit::error());
                }
            }
        },
    );
}
