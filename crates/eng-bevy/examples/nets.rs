//! Films nets of `eng-cloth`: a strip that swings into the curve worked out by hand, drawn as a dark line behind it, and
//! a flag in gusts. Left the net, in the middle an ordinary model of the same shape, right their difference, 8 times as
//! strong. The last line says how big that difference was.
//!
//! `cargo run -p eng-bevy --example nets -- <folder> [seconds]` writes `net_00000.png` and so on, 30 a second.

use bevy::{
    app::ScheduleRunnerPlugin,
    asset::RenderAssetUsages,
    camera::RenderTarget,
    light::CascadeShadowConfigBuilder,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    render::{
        RenderPlugin,
        render_resource::{Extent3d, PollType, TextureDimension, TextureFormat, TextureUsages},
        renderer::RenderDevice,
        view::window::screenshot::{Screenshot, ScreenshotCaptured},
    },
    window::ExitCondition,
    winit::WinitPlugin,
};
use eng_bevy::{
    bevy_plugins,
    nets::{DrawnNet, NetPlugin},
    scene::Origin,
};
use eng_cloth::{Around, Net, Sheet};
use eng_core::{DT, DVec3};
use std::{
    path::Path,
    sync::{Arc, Mutex},
};

const WIDE: u32 = 640;
const HIGH: u32 = 720;
const FLAG: [usize; 2] = [19, 15];
const STRIP: [usize; 2] = [19, 3];
/// The strip is 4 m long and hangs between ties 3.2 m apart.
const LONG: f64 = 4.0;
const APART: f64 = 3.2;

#[derive(Resource, Default, Clone)]
struct Taken(Arc<Mutex<Option<Image>>>);

/// An ordinary model in the shape of a net, made anew for each picture.
#[derive(Component)]
struct Model([usize; 2]);

fn main() {
    let mut args = std::env::args().skip(1);
    let out = args.next().unwrap_or_else(|| "out/nets".into());
    let seconds: f64 = args.next().map_or(8.0, |text| text.parse().expect("how many seconds"));
    std::fs::create_dir_all(&out).expect("a folder for the pictures");

    let mut strip = net([LONG, 0.4], STRIP, |x, y| DVec3::new(x / LONG * APART - 1.6, 3.6, y - 0.2));
    for i in (0..3).flat_map(|d| [d * 19, d * 19 + 18]) {
        strip.hold(i, strip.places()[i]);
    }
    let mut flag = net([2.0, 1.2], FLAG, |x, y| DVec3::new(-1.0 + x * 0.97, 1.9 - y, x * 0.25));
    for i in (0..15).map(|d| d * 19) {
        flag.hold(i, flag.places()[i]);
    }

    let (mut app, target) = studio();
    let [strips, flags] = [(STRIP, &strip), (FLAG, &flag)].map(|(points, net)| hang(&mut app, points, net));
    // Until its shaders are ready, a picture is empty.
    for nets in [true, false].repeat(5) {
        take(&mut app, &target, nets);
    }
    let (mut most, mut sum) = (0.0_f32, 0.0_f64);
    let count = (seconds * 30.0) as usize;
    for n in 0..count {
        for step in 0..2 {
            let t = (2 * n + step) as f64 * DT;
            strip.step(&Around { air: Some(&|_| DVec3::ZERO), ..Default::default() });
            // A gust about every 4 s, a little from both sides.
            let wind = DVec3::new(6.0 + 3.0 * (1.6 * t).sin(), 0.0, 1.5 * (2.3 * t).sin());
            flag.step(&Around { air: Some(&|_| wind), ..Default::default() });
        }
        for (entities, net) in [(strips, &strip), (flags, &flag)] {
            show(&mut app, entities, net);
        }
        let net = take(&mut app, &target, true);
        let model = take(&mut app, &target, false);
        let (far, mean) = save(&Path::new(&out).join(format!("net_{n:05}.png")), &net, &model);
        most = most.max(far);
        sum += f64::from(mean);
    }
    let deepest = strip.places().iter().map(|p| p.y).fold(f64::MAX, f64::min);
    let wanted = chain().into_iter().map(|p| p.y).fold(f64::MAX, f64::min);
    println!("the strip ends {:.1} mm from the curve at its lowest place", 1000.0 * (deepest - wanted).abs());
    println!("net against model, of 255: {:.3} on average, {most:.0} at most", sum / count as f64);
}

fn net(size: [f64; 2], points: [usize; 2], place: impl Fn(f64, f64) -> DVec3) -> Net {
    let at = |i: usize, axis: usize| size[axis] * i as f64 / (points[axis] - 1) as f64;
    Net::new(&Sheet::canvas(points, size), |a, d| place(at(a, 0), at(d, 1))).expect("a good cloth")
}

/// The curve a chain of this length hangs in: `size * cosh(x / size)`.
fn chain() -> Vec<DVec3> {
    let (mut low, mut high) = (0.1, 100.0);
    for _ in 0..200 {
        let size: f64 = 0.5 * (low + high);
        if 2.0 * size * (APART / (2.0 * size)).sinh() > LONG { low = size } else { high = size }
    }
    let height = |x: f64| 3.6 + low * ((x / low).cosh() - (APART / (2.0 * low)).cosh());
    (0..=64).map(|i| APART * (i as f64 / 64.0 - 0.5)).map(|x| DVec3::new(x, height(x), -0.25)).collect()
}

fn studio() -> (App, Handle<Image>) {
    let mut app = App::new();
    app.add_plugins((
        bevy_plugins()
            .set(WindowPlugin { primary_window: None, exit_condition: ExitCondition::DontExit, ..default() })
            .set(RenderPlugin { synchronous_pipeline_compilation: true, ..default() })
            .disable::<WinitPlugin>(),
        ScheduleRunnerPlugin::default(),
        NetPlugin,
    ));
    app.init_resource::<Origin>().insert_resource(ClearColor(Color::srgb(0.55, 0.65, 0.75)));
    app.insert_resource(GlobalAmbientLight { brightness: 400.0, ..default() });
    let mut image = Image::new_target_texture(WIDE, HIGH, TextureFormat::Rgba8UnormSrgb, None);
    image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    let world = app.world_mut();
    let target = world.resource_mut::<Assets<Image>>().add(image);
    world.spawn((
        Camera3d::default(),
        RenderTarget::Image(target.clone().into()),
        Projection::Perspective(PerspectiveProjection { fov: 0.75, ..default() }),
        Transform::from_xyz(1.2, 2.6, 6.2).looking_at(Vec3::new(0.0, 1.75, 0.0), Vec3::Y),
    ));
    world.spawn((
        DirectionalLight { shadow_maps_enabled: true, ..default() },
        CascadeShadowConfigBuilder { num_cascades: 1, maximum_distance: 15.0, ..default() }.build(),
        Transform::from_xyz(2.0, 5.0, 3.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    let line = world.resource_mut::<Assets<Mesh>>().add(Cuboid::new(1.0, 0.015, 0.015));
    let post = world.resource_mut::<Assets<Mesh>>().add(Cylinder::new(0.03, 2.1));
    let floor = world.resource_mut::<Assets<Mesh>>().add(Plane3d::default().mesh().size(30.0, 30.0));
    let mut looks = world.resource_mut::<Assets<StandardMaterial>>();
    let [dark, ground] = [Color::srgb(0.1, 0.02, 0.02), Color::srgb(0.45, 0.45, 0.4)]
        .map(|color| looks.add(StandardMaterial { base_color: color, perceptual_roughness: 1.0, ..default() }));
    for two in chain().windows(2) {
        let (from, to) = (two[0].as_vec3(), two[1].as_vec3());
        let turn = Quat::from_rotation_arc(Vec3::X, (to - from).normalize());
        let at =
            Transform { translation: (from + to) / 2.0, rotation: turn, scale: Vec3::new(from.distance(to), 1.0, 1.0) };
        world.spawn((Mesh3d(line.clone()), MeshMaterial3d(dark.clone()), at));
    }
    world.spawn((Mesh3d(post), MeshMaterial3d(dark), Transform::from_xyz(-1.03, 1.05, 0.0)));
    world.spawn((Mesh3d(floor), MeshMaterial3d(ground)));
    app.finish();
    app.cleanup();
    (app, target)
}

/// A net, and an empty model for the same shape.
fn hang(app: &mut App, points: [usize; 2], net: &Net) -> [Entity; 2] {
    let world = app.world_mut();
    let look = MeshMaterial3d(world.resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial {
        base_color: Color::srgb(0.75, 0.3, 0.2),
        perceptual_roughness: 0.9,
        double_sided: true,
        cull_mode: None,
        ..default()
    }));
    let drawn = DrawnNet::new(points, net.places().to_vec()).expect("a good net");
    [world.spawn((drawn, look.clone())).id(), world.spawn((Model(points), look, Visibility::Hidden)).id()]
}

fn show(app: &mut App, [net, model]: [Entity; 2], moved: &Net) {
    let world = app.world_mut();
    world.get_mut::<DrawnNet>(net).expect("a net").show(moved.places());
    let points = world.get::<Model>(model).expect("a model").0;
    let mesh = world.resource_mut::<Assets<Mesh>>().add(ordinary(points, moved.places()));
    world.entity_mut(model).insert(Mesh3d(mesh));
}

/// The same shape as an ordinary mesh. Its normals are the mean of the slopes to both sides.
fn ordinary([across, down]: [usize; 2], places: &[DVec3]) -> Mesh {
    let at = |a: usize, d: usize| places[d * across + a];
    let normal = |i: usize| {
        let (a, d) = (i % across, i / across);
        let over = at((a + 1).min(across - 1), d) - at(a.max(1) - 1, d);
        let below = at(a, (d + 1).min(down - 1)) - at(a, d.max(1) - 1);
        over.cross(below).normalize().as_vec3()
    };
    let cells = (0..places.len()).filter(|i| i % across + 1 < across && i / across + 1 < down);
    let corners = cells.flat_map(|i| [i, i + 1, i + across, i + 1, i + across + 1, i + across]);
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, places.iter().map(|p| p.as_vec3()).collect::<Vec<_>>())
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, (0..places.len()).map(normal).collect::<Vec<_>>())
        .with_inserted_indices(Indices::U32(corners.map(|i| i as u32).collect()))
}

/// A picture with the nets, or with the ordinary models in their place.
fn take(app: &mut App, target: &Handle<Image>, nets: bool) -> Vec<u8> {
    let world = app.world_mut();
    let mut all = world.query::<(&mut Visibility, Has<DrawnNet>, Has<Model>)>();
    for (mut shown, net, model) in all.iter_mut(world) {
        if net || model {
            *shown = if net == nets { Visibility::Inherited } else { Visibility::Hidden };
        }
    }
    update(app);
    let taken = Taken::default();
    let into = taken.clone();
    app.world_mut().spawn(Screenshot::image(target.clone())).observe(move |captured: On<ScreenshotCaptured>| {
        *into.0.lock().expect("a picture") = Some(captured.image.clone());
    });
    loop {
        update(app);
        if let Some(image) = taken.0.lock().expect("a picture").take() {
            return image.data.expect("dots");
        }
    }
}

fn update(app: &mut App) {
    app.update();
    app.world().resource::<RenderDevice>().poll(PollType::wait_indefinitely()).expect("a picture");
}

/// Three pictures side by side. Returns the biggest difference and the mean.
fn save(file: &Path, net: &[u8], model: &[u8]) -> (f32, f32) {
    let away = |(a, b): (&u8, &u8)| a.abs_diff(*b);
    let mut rows = Vec::with_capacity(3 * net.len());
    let wide = 4 * WIDE as usize;
    for (ours, theirs) in net.chunks(wide).zip(model.chunks(wide)) {
        rows.extend_from_slice(ours);
        rows.extend_from_slice(theirs);
        let strong = ours.iter().zip(theirs).enumerate();
        rows.extend(strong.map(|(i, two)| if i % 4 == 3 { 255 } else { away(two).saturating_mul(8) }));
    }
    let size = Extent3d { width: 3 * WIDE, height: HIGH, depth_or_array_layers: 1 };
    let usage = RenderAssetUsages::default();
    let image = Image::new(size, TextureDimension::D2, rows, TextureFormat::Rgba8UnormSrgb, usage);
    image.try_into_dynamic().expect("a picture").to_rgb8().save(file).expect("a saved picture");
    let apart = net.iter().zip(model).map(away);
    (f32::from(apart.clone().max().unwrap_or(0)), apart.map(f32::from).sum::<f32>() / net.len() as f32)
}
