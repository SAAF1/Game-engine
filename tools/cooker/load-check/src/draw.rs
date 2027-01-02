//! Draws one cooked model to a PNG, on a machine without a screen or GPU.

use bevy::{
    app::ScheduleRunnerPlugin,
    camera::RenderTarget,
    gltf::Gltf,
    image::{CompressedImageFormatSupport, CompressedImageFormats},
    prelude::*,
    render::{
        RenderPlugin,
        render_resource::{TextureFormat, TextureUsages},
        view::window::screenshot::{Screenshot, save_to_disk},
    },
    window::ExitCondition,
    winit::WinitPlugin,
};
use eng_assets::AssetManifest;
use eng_physics::{HeightGround, Shape};
use std::{collections::HashSet, path::PathBuf, time::Duration};

#[derive(clap::Args, Resource, Clone)]
pub struct Args {
    manifest: PathBuf,
    #[arg(long, default_value = "out/model.png")]
    out: PathBuf,
    /// Detail level: 0 is the finest.
    #[arg(long, default_value_t = 0)]
    lod: usize,
    /// Camera position `x,y,z`. Forward is -Z.
    #[arg(long, value_parser = point, allow_hyphen_values = true)]
    eye: Vec3,
    #[arg(long, value_parser = point, allow_hyphen_values = true)]
    at: Vec3,
    /// Vertical, in degrees.
    #[arg(long, default_value_t = 35.0)]
    fov: f32,
    /// Animation to show, at `--time` seconds.
    #[arg(long)]
    clip: Option<String>,
    #[arg(long, default_value_t = 0.0)]
    time: f32,
    /// Collision shapes: drawn over the model, or alone. Each has its own color.
    #[arg(long, value_enum, default_value_t)]
    colliders: Colliders,
    #[arg(long, default_value_t = 1280)]
    width: u32,
    #[arg(long, default_value_t = 720)]
    height: u32,
}

#[derive(clap::ValueEnum, Clone, Copy, Default, PartialEq)]
enum Colliders {
    #[default]
    None,
    Over,
    Only,
}

fn point(text: &str) -> Result<Vec3, String> {
    let numbers: Vec<f32> = text
        .split(',')
        .map(|n| n.trim().parse().map_err(|_| format!("`{n}` isn't a number")))
        .collect::<Result<_, _>>()?;
    <[f32; 3]>::try_from(numbers).map(Vec3::from).map_err(|_| "write it as x,y,z".into())
}

#[derive(Resource)]
struct Model {
    manifest: AssetManifest,
    gltf: Handle<Gltf>,
}

#[derive(Resource)]
struct Picture(Handle<Image>);

#[derive(Default)]
enum Step {
    #[default]
    Loading,
    /// Frames left until the GPU has everything.
    WarmUp(u32),
    Saving,
}

pub fn run(args: Args) -> AppExit {
    let manifest = match AssetManifest::load(&args.manifest) {
        Ok(manifest) => manifest,
        Err(error) => {
            eprintln!("{error}");
            return AppExit::error();
        }
    };
    if args.lod > 0 && args.lod >= manifest.lods.len() {
        eprintln!("{} has {} detail levels", args.manifest.display(), manifest.lods.len());
        return AppExit::error();
    }
    if let Some(folder) = args.out.parent()
        && let Err(error) = std::fs::create_dir_all(folder)
    {
        eprintln!("{}: {error}", folder.display());
        return AppExit::error();
    }
    let folder = std::path::absolute(&args.manifest).expect("it was just read");
    let folder = folder.parent().expect("a file has a folder").display().to_string();
    App::new()
        .add_plugins((
            DefaultPlugins
                .set(WindowPlugin { primary_window: None, exit_condition: ExitCondition::DontExit, ..default() })
                .set(RenderPlugin { synchronous_pipeline_compilation: true, ..default() })
                .set(AssetPlugin { file_path: folder, ..default() })
                .disable::<WinitPlugin>(),
            ScheduleRunnerPlugin::run_loop(Duration::ZERO),
        ))
        .insert_resource(ClearColor(Color::srgb(0.62, 0.68, 0.74)))
        .insert_resource(GlobalAmbientLight { color: Color::srgb(0.8, 0.88, 1.0), brightness: 700.0, ..default() })
        .insert_resource(args)
        .insert_resource(Waiting(manifest))
        .add_systems(Startup, setup)
        .add_systems(Update, advance)
        .run()
}

#[derive(Resource)]
struct Waiting(AssetManifest);

#[allow(clippy::too_many_arguments)]
fn setup(
    mut commands: Commands,
    args: Res<Args>,
    waiting: Res<Waiting>,
    formats: Res<CompressedImageFormatSupport>,
    server: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut image = Image::new_target_texture(args.width, args.height, TextureFormat::Rgba8UnormSrgb, None);
    image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    let target = images.add(image);
    commands.spawn((
        Camera3d::default(),
        RenderTarget::Image(target.clone().into()),
        Projection::Perspective(PerspectiveProjection { fov: args.fov.to_radians(), near: 0.02, ..default() }),
        Transform::from_translation(args.eye).looking_at(args.at, Vec3::Y),
    ));
    commands.spawn((
        DirectionalLight { illuminance: 9_000.0, shadow_maps_enabled: true, ..default() },
        Transform::default().looking_to(Vec3::new(-0.5, -0.8, 0.6), Vec3::Y),
    ));
    let manifest = waiting.0.clone();
    if args.colliders != Colliders::None {
        let Some(shape) = &manifest.colliders else { panic!("this model has no colliders") };
        let alpha = if args.colliders == Colliders::Over { 0.45 } else { 1.0 };
        let paints: Vec<_> = (0..24)
            .map(|i| {
                materials.add(StandardMaterial {
                    base_color: Color::hsla((i * 137) as f32 % 360.0, 0.75, 0.55, alpha),
                    alpha_mode: if alpha < 1.0 { AlphaMode::Blend } else { AlphaMode::Opaque },
                    perceptual_roughness: 0.9,
                    ..default()
                })
            })
            .collect();
        for (i, (place, mesh)) in outlines(shape, Transform::IDENTITY).into_iter().enumerate() {
            commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(paints[i % paints.len()].clone()), place));
        }
    }
    let path = manifest.gltf_for(formats.0.contains(CompressedImageFormats::BC)).to_owned();
    println!("loading {}", path.display());
    commands.insert_resource(Model { gltf: server.load(path), manifest });
    commands.insert_resource(Picture(target));
}

#[allow(clippy::too_many_arguments)]
fn advance(
    mut commands: Commands,
    mut step: Local<Step>,
    (args, model, picture): (Res<Args>, Res<Model>, Res<Picture>),
    server: Res<AssetServer>,
    gltfs: Res<Assets<Gltf>>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    mut players: Query<(Entity, &mut AnimationPlayer), Without<AnimationGraphHandle>>,
    names: Query<&Name>,
    mut drawn: Query<(&ChildOf, &mut Visibility), With<Mesh3d>>,
    mut exit: MessageWriter<AppExit>,
    saved: Query<(), With<Screenshot>>,
) {
    match &mut *step {
        Step::Loading => {
            if let Some(bevy::asset::RecursiveDependencyLoadState::Failed(error)) =
                server.get_recursive_dependency_load_state(&model.gltf)
            {
                eprintln!("Bevy can't load it: {error}");
                exit.write(AppExit::error());
            }
            if server.is_loaded_with_dependencies(&model.gltf) {
                let gltf = gltfs.get(&model.gltf).expect("loaded");
                if args.colliders != Colliders::Only {
                    commands.spawn(WorldAssetRoot(gltf.default_scene.clone().unwrap_or(gltf.scenes[0].clone())));
                }
                *step = Step::WarmUp(12);
            }
        }
        Step::WarmUp(0) => {
            commands.spawn(Screenshot::image(picture.0.clone())).observe(save_to_disk(args.out.clone()));
            *step = Step::Saving;
        }
        Step::WarmUp(left) => {
            *left -= 1;
            if let Some(level) = model.manifest.lods.get(args.lod) {
                let wanted: HashSet<&str> = level.nodes.iter().map(String::as_str).collect();
                for (parent, mut visibility) in &mut drawn {
                    if !names.get(parent.parent()).is_ok_and(|name| wanted.contains(name.as_str())) {
                        *visibility = Visibility::Hidden;
                    }
                }
            }
            let gltf = gltfs.get(&model.gltf).expect("loaded");
            if let Some(clip) = &args.clip {
                let Some(clip) = gltf.named_animations.get(clip.as_str()) else {
                    eprintln!("no animation `{clip}`. It has {:?}", gltf.named_animations.keys());
                    exit.write(AppExit::error());
                    return;
                };
                for (entity, mut player) in &mut players {
                    let (graph, node) = AnimationGraph::from_clip(clip.clone());
                    player.start(node).pause().seek_to(args.time);
                    commands.entity(entity).insert(AnimationGraphHandle(graphs.add(graph)));
                }
            }
        }
        Step::Saving => {
            if saved.is_empty() {
                exit.write(AppExit::Success);
            }
        }
    }
}

/// Every solid part of a shape as a mesh.
fn outlines(shape: &Shape, at: Transform) -> Vec<(Transform, Mesh)> {
    match shape {
        Shape::Box { half } => vec![(at, Cuboid::from_size(*half * 2.0).into())],
        Shape::Sphere { radius } => vec![(at, Sphere::new(*radius).into())],
        Shape::Capsule { half_height, radius } => vec![(at, Capsule3d::new(*radius, half_height * 2.0).into())],
        Shape::Cylinder { half_height, radius } => vec![(at, Cylinder::new(*radius, half_height * 2.0).into())],
        Shape::Hull { points } => vec![(at, solid(points))],
        Shape::Compound { parts } => {
            let place = |pose: &eng_core::Pose| {
                at * Transform::from_translation(pose.position.as_vec3()).with_rotation(pose.rotation.as_quat())
            };
            parts.iter().flat_map(|(pose, part)| outlines(part, place(pose))).collect()
        }
        Shape::Ground(ground) => vec![(at, surface(ground))],
        Shape::Mesh { vertices, triangles } => {
            let corners: Vec<Vec3> = triangles.iter().flatten().map(|i| vertices[*i as usize]).collect();
            vec![(at, faceted(corners))]
        }
        // `AssetManifest::load` refuses them.
        Shape::Parts(_) | Shape::FromModel => Vec::new(),
    }
}

/// The most cells of ground to draw each way. Larger ground is drawn coarser than it is.
const CELLS: u32 = 512;

/// Ground as triangles, cut the same way as for collisions.
fn surface(ground: &HeightGround) -> Mesh {
    let [half_x, half_z] = ground.half();
    let step = (ground.columns.max(ground.rows) - 1).div_ceil(CELLS);
    // The last row and column too, or the border would be missing.
    let places = |count: u32| (0..count - 1).step_by(step as usize).chain([count - 1]).collect::<Vec<_>>();
    let (columns, rows) = (places(ground.columns), places(ground.rows));
    let at = |column: u32, row: u32| {
        let height = ground.heights[(row * ground.columns + column) as usize];
        let along = |i: u32, half: f64| (f64::from(i) * f64::from(ground.spacing) - half) as f32;
        Vec3::new(along(column, half_x), height, along(row, half_z))
    };
    let mut corners = Vec::new();
    for z in rows.windows(2) {
        for x in columns.windows(2) {
            let (near, far) = (at(x[0], z[0]), at(x[1], z[1]));
            corners.extend([near, at(x[0], z[1]), far, near, far, at(x[1], z[0])]);
        }
    }
    faceted(corners)
}

/// Three corners for each triangle, each lit as flat.
fn faceted(corners: Vec<Vec3>) -> Mesh {
    Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, corners)
        .with_computed_flat_normals()
}

/// The skin around a few points: every triangle that has all other points behind it.
fn solid(points: &[Vec3]) -> Mesh {
    let mut corners = Vec::new();
    let mut normals = Vec::new();
    for (i, a) in points.iter().enumerate() {
        for (j, b) in points.iter().enumerate() {
            for (k, c) in points.iter().enumerate() {
                if j <= i || k <= i || j == k {
                    continue;
                }
                let normal = (*b - *a).cross(*c - *a).normalize_or_zero();
                if normal != Vec3::ZERO && points.iter().all(|p| normal.dot(*p - *a) < 1e-4) {
                    corners.extend([*a, *b, *c]);
                    normals.extend([normal; 3]);
                }
            }
        }
    }
    Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, corners)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ground_is_drawn_where_it_is_up_to_its_border() {
        let hill = |x: f64, z: f64| 3.0 * (x / 9.0).sin() + 0.1 * z;
        // The second is too fine to draw every cell.
        for (columns, rows, spacing) in [(30, 20, 1.0), (1500, 700, 0.1)] {
            let ground = HeightGround::rectangle(columns, rows, spacing, hill);
            let shape = Shape::Compound { parts: vec![(eng_core::Pose::IDENTITY, Shape::Ground(ground.clone()))] };
            let drawn = outlines(&shape, Transform::IDENTITY);
            let mesh = &drawn[0].1;
            let vectors = |of| mesh.attribute(of).unwrap().as_float3().unwrap().to_vec();
            let (corners, normals) = (vectors(Mesh::ATTRIBUTE_POSITION), vectors(Mesh::ATTRIBUTE_NORMAL));
            assert!(corners.len() < 6 * 520 * 520);
            assert!(normals.iter().all(|n| n[1] > 0.5), "seen from below");
            let [half_x, half_z] = ground.half();
            let reach = corners.iter().fold([0.0f32; 2], |r, c| [r[0].max(c[0]), r[1].max(c[2])]);
            assert!((f64::from(reach[0]) - half_x).abs() < 1e-3 && (f64::from(reach[1]) - half_z).abs() < 1e-3);
            for [x, y, z] in corners {
                assert!((f64::from(y) - hill(x.into(), z.into())).abs() < 1e-3, "{y} at {x}, {z}");
            }
        }
    }
}
