//! Draws the land scene to PNGs, with the water plugin left out.

use bevy::{
    app::ScheduleRunnerPlugin,
    camera::RenderTarget,
    prelude::*,
    render::{
        RenderPlugin,
        render_resource::{TextureFormat, TextureUsages},
        view::window::screenshot::{Screenshot, ScreenshotCaptured},
    },
    window::ExitCondition,
    winit::WinitPlugin,
};
use clap::Parser;
use eng_bevy::{
    EnginePlugins, bevy_plugins,
    look::{Look, Quality},
    scene::{Eye, SceneCamera},
    shapes,
    water::WaterPlugin,
};
use eng_core::{DQuat, DVec3};
use eng_physics::PhysicsApi;
use eng_sim::Light;
use land::{FLOOR, HOUSE, Land};
use std::path::PathBuf;

#[derive(Parser, Resource, Clone)]
struct Options {
    #[arg(long, default_value = "out/land")]
    out: PathBuf,
    #[arg(long, default_value_t = 1280)]
    width: u32,
    #[arg(long, default_value_t = 720)]
    height: u32,
}

/// Name, eye and the place it looks at.
type View = (&'static str, DVec3, DVec3);

const VIEWS: [View; 3] = [
    ("hills", DVec3::new(-26.0, 9.0, 34.0), DVec3::new(0.0, 1.0, 0.0)),
    ("door", DVec3::new(-3.5, 1.9, 10.5), DVec3::new(0.3, 1.3, HOUSE.z)),
    ("inside", DVec3::new(3.2, FLOOR + 1.7, -2.3), DVec3::new(-1.0, 1.1, 2.0)),
];

/// Frames drawn before each picture, so that the sky has lit the scene.
const WARM_UP: u32 = 8;

#[derive(Resource)]
struct Pictures {
    target: Handle<Image>,
    next: usize,
    wait: u32,
}

fn main() -> AppExit {
    let options = Options::parse();
    if let Err(error) = std::fs::create_dir_all(&options.out) {
        eprintln!("{}: {error}", options.out.display());
        return AppExit::error();
    }
    App::new()
        .add_plugins((
            bevy_plugins()
                .set(WindowPlugin { primary_window: None, exit_condition: ExitCondition::DontExit, ..default() })
                .set(RenderPlugin { synchronous_pipeline_compilation: true, ..default() })
                .disable::<WinitPlugin>(),
            ScheduleRunnerPlugin::run_loop(std::time::Duration::ZERO),
            EnginePlugins.build().disable::<WaterPlugin>(),
        ))
        .insert_resource(Look { light: Light::Morning, quality: Quality::Medium })
        .insert_resource(options)
        .add_systems(Startup, setup)
        .add_systems(Update, take_pictures)
        .run()
}

fn setup(
    mut commands: Commands,
    options: Res<Options>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut image = Image::new_target_texture(options.width, options.height, TextureFormat::Rgba8UnormSrgb, None);
    image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    let target = images.add(image);
    commands.spawn((SceneCamera, Camera3d::default(), RenderTarget::Image(target.clone().into())));
    commands.insert_resource(Pictures { target, next: 0, wait: WARM_UP });

    // Someone on the way to the door, half a minute into the simulation. Shapes only: people have no model here.
    let path = [DVec3::new(0.0, 0.0, HOUSE.z + 1.0)];
    let mut land = Land::new(DVec3::new(-12.0, 0.0, 30.0), &path).expect("the scene is valid");
    for _ in 0..1200 {
        land.step().expect("the simulation runs");
    }
    let mut paint = |r, g, b| {
        materials.add(StandardMaterial { base_color: Color::srgb(r, g, b), perceptual_roughness: 0.95, ..default() })
    };
    let paints = [paint(0.30, 0.38, 0.17), paint(0.72, 0.66, 0.56), paint(0.50, 0.34, 0.19)];
    for (i, (shape, id)) in land.shapes.iter().zip(&land.bodies).enumerate() {
        let pose = land.world.body(*id).expect("just added").pose;
        let place = Transform::from_translation(pose.position.as_vec3()).with_rotation(pose.rotation.as_quat());
        let (parts, problems) = shapes::meshes(shape);
        assert!(problems.is_empty(), "{problems:?}");
        for (mesh, local) in parts {
            commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(paints[i.min(2)].clone()), place * local));
        }
    }
    let feet = land.world.character(land.person).expect("just added").position;
    commands.spawn((
        Mesh3d(meshes.add(Capsule3d::new(0.3, 1.2))),
        MeshMaterial3d(paint(0.55, 0.16, 0.12)),
        Transform::from_translation((feet + DVec3::Y * 0.9).as_vec3()),
    ));
}

fn take_pictures(
    mut commands: Commands,
    options: Res<Options>,
    mut pictures: ResMut<Pictures>,
    mut eye: ResMut<Eye>,
    mut exit: MessageWriter<AppExit>,
) {
    let Some((name, from, to)) = VIEWS.get(pictures.next) else {
        exit.write(AppExit::Success);
        return;
    };
    // Everything is within 100 m of the middle, so Bevy's (0, 0, 0) stays the world's.
    let turn = Transform::default().looking_to((*to - *from).as_vec3(), Vec3::Y).rotation;
    *eye =
        Eye { position: *from, rotation: DQuat::from_array(turn.to_array().map(f64::from)).normalize(), fov_deg: 60.0 };
    match pictures.wait {
        0 => {}
        1 => {
            pictures.wait = 0;
            let file = options.out.join(format!("{name}.png"));
            commands.spawn(Screenshot::image(pictures.target.clone())).observe(
                move |captured: On<ScreenshotCaptured>,
                      mut pictures: ResMut<Pictures>,
                      mut exit: MessageWriter<AppExit>| {
                    let image = captured.image.clone().try_into_dynamic().map_err(|e| e.to_string());
                    match image.and_then(|image| image.to_rgb8().save(&file).map_err(|e| e.to_string())) {
                        Ok(()) => println!("wrote {}", file.display()),
                        Err(error) => {
                            eprintln!("{}: {error}", file.display());
                            exit.write(AppExit::error());
                        }
                    }
                    pictures.next += 1;
                    pictures.wait = WARM_UP;
                },
            );
        }
        _ => pictures.wait -= 1,
    }
}
