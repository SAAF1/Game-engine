//! What a drawn net has to look like, written before it was built. Needs a GPU or Lavapipe.

use super::*;
use crate::{bevy_plugins, shaders::*};
use bevy::{
    app::ScheduleRunnerPlugin,
    camera::{Hdr, RenderTarget},
    core_pipeline::{
        prepass::{MotionVectorPrepass, ViewPrepassTextures},
        tonemapping::Tonemapping,
    },
    light::{CascadeShadowConfigBuilder, GlobalAmbientLight},
    log::LogPlugin,
    math::{DMat3, DQuat, DVec2},
    render::{
        RenderApp, RenderPlugin,
        pipelined_rendering::PipelinedRenderingPlugin,
        render_asset::RenderAssets,
        render_resource::{Extent3d, TextureDimension, TextureFormat, TextureView},
        renderer::{RenderDevice, RenderQueue},
        texture::GpuImage,
    },
    window::ExitCondition,
    winit::WinitPlugin,
};
use std::{
    f64::consts::{PI, TAU},
    sync::{Mutex, MutexGuard},
};

const SIZE: UVec2 = UVec2::new(256, 192);
const LENS: f64 = PI / 4.0;
const POINTS: [usize; 2] = [19, 15];

/// A change of light that counts as another picture. Paper in full sun gives about 0.6 here. A net can only work out
/// how it faces from its points, which for this sheet is up to about 0.02 radians off: a third of this.
const SEEN: f32 = 0.02;
/// So many of the 49,152 dots may be different all the same: two ways to the same place can round to either side of an
/// edge. A sheet 5 cm away changes hundreds.
const ROUNDED: usize = 10;

/// One at a time: together they would only slow each other down.
fn alone() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(|broken| broken.into_inner())
}

/// Row by row from the top.
type Picture = Vec<Vec4>;

/// Where a camera stands and looks.
#[derive(Clone, Copy)]
struct Look {
    eye: DVec3,
    at: DVec3,
}

/// The front of the sheets below faces -z.
const FRONT: Look = Look { eye: DVec3::new(1.5, 3.0, -7.0), at: DVec3::new(0.0, 1.5, 0.0) };
const BEHIND: Look = Look { eye: DVec3::new(-2.0, 3.4, 7.0), at: DVec3::new(0.0, 1.5, 0.0) };

impl Look {
    fn moved(self, by: DVec3) -> Self {
        Self { eye: self.eye + by, at: self.at + by }
    }

    fn turn(self) -> DQuat {
        Transform::default().looking_to((self.at - self.eye).as_vec3(), Vec3::Y).rotation.as_dquat()
    }

    /// Where a place is in the picture, in dots from the top left, and how far ahead.
    fn dot(self, place: DVec3) -> (DVec2, f64) {
        let seen = self.turn().inverse() * (place - self.eye);
        let (ahead, size) = (-seen.z, SIZE.as_dvec2());
        let on = seen.truncate() / ahead / (LENS / 2.0).tan() * DVec2::new(size.y / size.x, 1.0);
        ((on * DVec2::new(0.5, -0.5) + 0.5) * size, ahead)
    }
}

/// One sun with shadows, wide ground and one camera. Nothing is smoothed over pictures.
struct Room {
    app: App,
    target: Handle<Image>,
    cloth: Handle<StandardMaterial>,
    camera: Entity,
    sun: Entity,
    ground: Entity,
}

impl Room {
    fn new() -> Self {
        let mut app = App::new();
        app.add_plugins((
            bevy_plugins()
                .set(WindowPlugin { primary_window: None, exit_condition: ExitCondition::DontExit, ..default() })
                .set(RenderPlugin { synchronous_pipeline_compilation: true, ..default() })
                .disable::<PipelinedRenderingPlugin>()
                .disable::<LogPlugin>()
                .disable::<WinitPlugin>(),
            ScheduleRunnerPlugin::default(),
            WatchShaders,
            NetPlugin,
        ));
        app.init_resource::<Origin>().insert_resource(GlobalAmbientLight { brightness: 200.0, ..default() });
        // Redder across and greener down, so that a cloth hung the wrong way round shows.
        let colors = (0..64 * 64).flat_map(|i| [60 + i % 64 * 3, 60 + i / 64 * 3, 90, 255]).map(|c| c as u8).collect();
        let size = Extent3d { width: 64, height: 64, depth_or_array_layers: 1 };
        let format = TextureFormat::Rgba8UnormSrgb;
        let colors = Image::new(size, TextureDimension::D2, colors, format, RenderAssetUsages::default());
        let target = Image::new_target_texture(SIZE.x, SIZE.y, TextureFormat::Rgba16Float, None);
        let world = app.world_mut();
        let mut images = world.resource_mut::<Assets<Image>>();
        let (colors, target) = (images.add(colors), images.add(target));
        let matt = StandardMaterial { perceptual_roughness: 1.0, reflectance: 0.0, ..default() };
        let mut materials = world.resource_mut::<Assets<StandardMaterial>>();
        let ground = MeshMaterial3d(materials.add(matt.clone()));
        let cloth = materials.add(StandardMaterial {
            base_color_texture: Some(colors),
            double_sided: true,
            cull_mode: None,
            ..matt
        });
        let wide = world.resource_mut::<Assets<Mesh>>().add(Plane3d::default().mesh().size(400.0, 400.0));
        let ground = world.spawn((Mesh3d(wide), ground)).id();
        let light = DirectionalLight { illuminance: 2000.0, shadow_maps_enabled: true, ..default() };
        let cascades = CascadeShadowConfigBuilder { num_cascades: 1, maximum_distance: 20.0, ..default() };
        let sun = world.spawn((light, cascades.build())).id();
        let lens = Projection::Perspective(PerspectiveProjection { fov: LENS as f32, ..default() });
        let drawing = (Camera3d::default(), lens, RenderTarget::Image(target.clone().into()));
        let camera = world.spawn((drawing, Hdr, Msaa::Off, Tonemapping::None, MotionVectorPrepass)).id();
        app.finish();
        app.cleanup();
        let mut room = Self { app, target, cloth, camera, sun, ground };
        room.look(FRONT);
        room.shine(Vec3::new(-0.4, -1.0, 0.7));
        room
    }

    /// `look` is in the world. The camera stands where that is from the render origin.
    fn look(&mut self, look: Look) {
        let eye = to_render(look.eye, self.app.world().resource::<Origin>());
        let at = Transform::from_translation(eye).with_rotation(look.turn().as_quat());
        self.app.world_mut().entity_mut(self.camera).insert(at);
    }

    fn shine(&mut self, along: Vec3) {
        self.app.world_mut().entity_mut(self.sun).insert(Transform::default().looking_to(along, Vec3::Y));
    }

    fn net(&mut self, places: &[DVec3]) -> Entity {
        let net = DrawnNet::new(POINTS, places.to_vec()).expect("these are good numbers");
        self.app.world_mut().spawn((net, MeshMaterial3d(self.cloth.clone()))).id()
    }

    fn show(&mut self, net: Entity, places: &[DVec3]) {
        self.app.world_mut().get_mut::<DrawnNet>(net).unwrap().show(places);
    }

    fn despawn(&mut self, entity: Entity) {
        self.app.world_mut().despawn(entity);
    }

    /// The same sheet as an ordinary model.
    fn model(&mut self, places: &[DVec3], normals: &[DVec3]) -> Entity {
        let world = self.app.world_mut();
        let origin = world.resource::<Origin>();
        let places: Vec<Vec3> = places.iter().map(|&place| to_render(place, origin)).collect();
        let normals: Vec<Vec3> = normals.iter().map(|normal| normal.as_vec3()).collect();
        let uvs: Vec<[f32; 2]> = share().map(|(u, v)| [u as f32, v as f32]).collect();
        let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, places)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
            .with_inserted_indices(Indices::U32(triangles().flatten().map(|i| i as u32).collect()));
        let mesh = world.resource_mut::<Assets<Mesh>>().add(mesh);
        world.spawn((Mesh3d(mesh), MeshMaterial3d(self.cloth.clone()))).id()
    }

    /// One picture, drawn to the end.
    fn draw(&mut self) {
        self.app.update();
        self.app.world().resource::<RenderDevice>().poll(wgpu::PollType::wait_indefinitely()).unwrap();
    }

    /// Draws until every shader was there for a few pictures in a row.
    fn settle(&mut self) {
        let (mut whole, mut tries) = (0, 0);
        while whole < 4 {
            self.draw();
            let problems = self.app.world().resource::<ShaderProblems>().list();
            whole = if problems.is_empty() { whole + 1 } else { 0 };
            tries += 1;
            assert!(tries < 2000, "{problems:?}");
        }
    }

    fn picture(&mut self) -> Picture {
        self.settle();
        let images = self.app.sub_app(RenderApp).world().resource::<RenderAssets<GpuImage>>();
        let view = images.get(&self.target).unwrap().texture_view.clone();
        self.read(&view)
    }

    /// How far each dot of the last picture says it came, in dots to the right and down.
    fn motion(&mut self) -> Vec<DVec2> {
        let world = self.app.sub_app_mut(RenderApp).world_mut();
        let textures = world.query::<&ViewPrepassTextures>().single(world).unwrap();
        let view = textures.motion_vectors_view().unwrap().clone();
        self.read(&view).iter().map(|dot| dot.truncate().truncate().as_dvec2() * SIZE.as_dvec2()).collect()
    }

    fn read(&self, texture: &TextureView) -> Picture {
        const COPY: &str = "
            @group(0) @binding(0) var from: texture_2d<f32>;
            @group(0) @binding(1) var<storage, read_write> into: array<vec4<f32>>;
            @compute @workgroup_size(8, 8) fn copy(@builtin(global_invocation_id) id: vec3<u32>) {
                let size = textureDimensions(from);
                if all(id.xy < size) { into[id.y * size.x + id.x] = textureLoad(from, id.xy, 0); }
            }";
        let device = self.app.world().resource::<RenderDevice>().wgpu_device();
        let queue = self.app.world().resource::<RenderQueue>();
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: None,
            source: wgpu::ShaderSource::Wgsl(COPY.into()),
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: None,
            layout: None,
            module: &module,
            entry_point: Some("copy"),
            compilation_options: default(),
            cache: None,
        });
        let size = u64::from(SIZE.element_product()) * 16;
        let buffer = |usage| {
            device.create_buffer(&wgpu::BufferDescriptor { label: None, size, usage, mapped_at_creation: false })
        };
        let between = buffer(wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC);
        let out = buffer(wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST);
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(texture) },
                wgpu::BindGroupEntry { binding: 1, resource: between.as_entire_binding() },
            ],
        });
        let mut work = device.create_command_encoder(&default());
        {
            let mut pass = work.begin_compute_pass(&default());
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.dispatch_workgroups(SIZE.x.div_ceil(8), SIZE.y.div_ceil(8), 1);
        }
        work.copy_buffer_to_buffer(&between, 0, &out, 0, size);
        queue.submit([work.finish()]);
        out.map_async(wgpu::MapMode::Read, .., |_| ());
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        let data = out.get_mapped_range(..).unwrap();
        let number = |bytes: &[u8]| f32::from_ne_bytes(bytes.try_into().unwrap());
        data.chunks_exact(16)
            .map(|dot| Vec4::from_slice(&dot.chunks_exact(4).map(number).collect::<Vec<_>>()))
            .collect()
    }
}

/// How far across and down each point is, from 0 to 1.
fn share() -> impl Iterator<Item = (f64, f64)> {
    let [across, down] = POINTS;
    (0..across * down)
        .map(move |i| ((i % across) as f64 / (across - 1) as f64, (i / across) as f64 / (down - 1) as f64))
}

/// The points of each triangle, cut as [`DrawnNet`] says.
fn triangles() -> impl Iterator<Item = [usize; 3]> {
    let [across, down] = POINTS;
    let corners = (0..down - 1).flat_map(move |d| (0..across - 1).map(move |a| d * across + a));
    corners.flat_map(move |i| [[i, i + 1, i + across], [i + 1, i + across + 1, i + across]])
}

/// A sheet of 3 x 2.4 m with a belly, bent and tilted, above the ground. Its points, and how it faces there, by formula.
fn sheet() -> (Vec<DVec3>, Vec<DVec3>) {
    let tilt = DMat3::from_rotation_y(0.3) * DMat3::from_rotation_x(0.25) * DMat3::from_rotation_z(0.1);
    let point = |(u, v): (f64, f64)| {
        let x = 3.0 * (u - 0.5);
        let ((su, cu), (sv, cv)) = ((PI * u).sin_cos(), (PI * v).sin_cos());
        let place = DVec3::new(x, 2.4 * (0.5 - v), 0.35 * su * sv + 0.12 * x * x);
        let across = DVec3::new(3.0, 0.0, 0.35 * PI * cu * sv + 0.24 * x * 3.0);
        let down = DVec3::new(0.0, -2.4, 0.35 * PI * su * cv);
        (tilt * place + DVec3::Y * 2.2, (tilt * across.cross(down)).normalize())
    };
    share().map(point).unzip()
}

/// The sheet shifted, with a wave running through it up and down and one to the side, `time` pictures on.
fn waving(time: f64) -> Vec<DVec3> {
    let wave = |(place, (u, v)): (DVec3, (f64, f64))| {
        let side = 0.1 * (TAU * (v + 0.15 * time)).sin();
        let deep = 0.12 * (TAU * (1.5 * u - 0.12 * time)).sin();
        place + DVec3::new(side, 0.0, deep) + DVec3::new(0.06, 0.04, 0.03) * time
    };
    sheet().0.into_iter().zip(share()).map(wave).collect()
}

fn moved(places: &[DVec3], by: DVec3) -> Vec<DVec3> {
    places.iter().map(|place| place + by).collect()
}

/// For each dot, if the net covers it: how far ahead it is, and how far what is there came since the picture before.
fn covered(now: (&[DVec3], Look), before: (&[DVec3], Look)) -> Vec<Option<(f64, DVec2)>> {
    let mut dots = vec![None; SIZE.element_product() as usize];
    for corners in triangles() {
        let [a, b, c] = corners.map(|i| now.1.dot(now.0[i]));
        let whole = (b.0 - a.0).perp_dot(c.0 - a.0);
        let low = a.0.min(b.0).min(c.0).max(DVec2::ZERO).as_uvec2();
        let high = a.0.max(b.0).max(c.0).clamp(DVec2::ZERO, SIZE.as_dvec2()).ceil().as_uvec2().min(SIZE);
        for (x, y) in (low.y..high.y).flat_map(|y| (low.x..high.x).map(move |x| (x, y))) {
            let dot = DVec2::new(x as f64, y as f64) + 0.5;
            let part = |p: DVec2, q: DVec2| (p - dot).perp_dot(q - dot) / whole;
            let parts = [part(b.0, c.0) / a.1, part(c.0, a.0) / b.1, part(a.0, b.0) / c.1];
            if parts.iter().any(|&part| part < 0.0) {
                continue;
            }
            // Even steps on the picture aren't even steps on the cloth: that is what dividing by the distance is for.
            let ahead = 1.0 / parts.iter().sum::<f64>();
            let place: DVec3 = corners.iter().zip(parts).map(|(&i, part)| before.0[i] * part * ahead).sum();
            let nearest = &mut dots[(y * SIZE.x + x) as usize];
            if nearest.is_none_or(|(other, _)| ahead < other) {
                *nearest = Some((ahead, dot - before.1.dot(place).0));
            }
        }
    }
    dots
}

/// How many dots look different, and how different all of them are on average.
fn different(a: &Picture, b: &Picture) -> (usize, f32) {
    let apart: Vec<f32> = a.iter().zip(b).map(|(a, b)| (a - b).truncate().abs().max_element()).collect();
    assert!(apart.iter().all(|apart| apart.is_finite()), "a picture has dots that are no number");
    (apart.iter().filter(|&&apart| apart > SEEN).count(), apart.iter().sum::<f32>() / apart.len() as f32)
}

#[track_caller]
fn same(what: &str, a: &Picture, b: &Picture) {
    let (dots, mean) = different(a, b);
    println!("{what}: {dots} dots differ, {mean} on average");
    assert!(dots <= ROUNDED && mean < 0.001, "{what}: {dots} dots differ, {mean} on average");
}

#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn a_still_net_looks_like_an_ordinary_model() {
    let _alone = alone();
    let mut room = Room::new();
    let (places, normals) = sheet();
    let (from_front, from_behind) = (Vec3::new(-0.4, -1.0, 0.7), Vec3::new(0.5, -1.0, -0.7));
    for (what, look, sun) in [
        ("lit front", FRONT, from_front),
        ("lit back", BEHIND, from_behind),
        ("dark front", FRONT, from_behind),
        ("dark back", BEHIND, from_front),
    ] {
        room.look(look);
        room.shine(sun);
        let empty = room.picture();
        let model = room.model(&places, &normals);
        let expected = room.picture();
        room.despawn(model);
        let net = room.net(&places);
        let found = room.picture();
        // The picture has to show both the sheet and its shadow on the ground, or it proves nothing.
        let sheet = covered((&places, look), (&places, look));
        let beside = empty.iter().zip(&expected).zip(&sheet).filter(|(_, sheet)| sheet.is_none());
        let shadow = beside.filter(|((empty, with), _)| empty.x - with.x > 0.1).count();
        let sheet = sheet.iter().flatten().count();
        println!("{what}: {sheet} dots of cloth, {shadow} of shadow on the ground");
        assert!(sheet > 5000 && shadow > 1000, "{what}: {sheet} dots of cloth, {shadow} of shadow");
        same(what, &found, &expected);

        // And a net 5 cm away is told apart.
        room.show(net, &moved(&places, DVec3::X * 0.05));
        let (dots, _) = different(&room.picture(), &expected);
        assert!(dots > 20 * ROUNDED, "{what}: 5 cm away only {dots} dots differ");
        room.despawn(net);
    }
}

#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn motion_is_right_within_half_a_dot() {
    let _alone = alone();
    let mut room = Room::new();
    let net = room.net(&waving(0.0));
    for (camera, step) in [("still", DVec3::ZERO), ("moving", DVec3::new(0.05, 0.02, -0.04))] {
        // It moves and turns: where it looks moves another way.
        let look = |time: f64| Look { eye: FRONT.eye + step * time, at: FRONT.at - step * 0.5 * time };
        room.look(look(0.0));
        room.show(net, &waving(0.0));
        room.settle();
        for time in 1..=5 {
            let time = f64::from(time);
            let (now, before) = (waving(time), waving(time - 1.0));
            room.look(look(time));
            room.show(net, &now);
            room.draw();
            let found = room.motion();
            let expected = covered((&now, look(time)), (&before, look(time - 1.0)));
            let (mut dots, mut worst, mut least, mut most) = (0, 0f64, DVec2::INFINITY, DVec2::NEG_INFINITY);
            for (x, y) in (1..SIZE.y - 1).flat_map(|y| (1..SIZE.x - 1).map(move |x| (x, y))) {
                let at = |x: u32, y: u32| expected[(y * SIZE.x + x) as usize];
                let Some((ahead, motion)) = at(x, y) else { continue };
                // At an edge, rounding decides whether the net or what is behind it is seen.
                let inside = (y - 1..=y + 1).flat_map(|y| (x - 1..=x + 1).map(move |x| (x, y)));
                if !inside.into_iter().all(|(x, y)| at(x, y).is_some_and(|near| (near.0 - ahead).abs() < 0.15)) {
                    continue;
                }
                let wrong = (found[(y * SIZE.x + x) as usize] - motion).length();
                worst = if wrong.is_nan() { f64::INFINITY } else { worst.max(wrong) };
                (dots, least, most) = (dots + 1, least.min(motion), most.max(motion));
            }
            println!("{camera} camera, picture {time}: {dots} dots, from {least:.1} to {most:.1}, {worst:.3} off");
            assert!(dots > 4000, "only {dots} dots show the net");
            assert!((most - least).max_element() > 3.0, "every dot moves alike, which proves too little");
            assert!(worst <= 0.5, "{camera} camera, picture {time}: {worst} dots off");
        }
    }

    // It stops: told so, or simply told nothing more.
    for told in [true, false] {
        room.look(FRONT);
        room.show(net, &waving(0.0));
        room.settle();
        room.show(net, &waving(1.0));
        room.draw();
        assert!(fastest(&mut room) > 3.0, "the net should be moving");
        for picture in 1..=3 {
            if told {
                room.show(net, &waving(1.0));
            }
            room.draw();
            let fastest = fastest(&mut room);
            assert!(fastest < 0.05, "told {told}: {picture} after it stopped, the net still moves {fastest} dots");
        }
    }
}

/// The fastest dot of the last picture.
fn fastest(room: &mut Room) -> f64 {
    let fast = |dot: &DVec2| if dot.is_nan() { f64::INFINITY } else { dot.length() };
    room.motion().iter().map(fast).fold(0.0, f64::max)
}

/// Nobody knows where a new net was before, so it counts as standing still, also where another was drawn just before.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn a_new_net_starts_without_motion() {
    let _alone = alone();
    let mut room = Room::new();
    let places = sheet().0;
    let empty = room.picture();
    let mut old: Vec<Entity> = Vec::new();
    for (what, side, take_old) in [
        ("the first", 0.0, false),
        ("a second", -1.5, false),
        ("one in place of both", 1.5, true),
        ("one after the last went", -1.0, true),
    ] {
        if take_old {
            old.drain(..).for_each(|net| room.despawn(net));
        }
        old.push(room.net(&moved(&places, DVec3::X * side)));
        for picture in 1..=4 {
            room.draw();
            let fastest = fastest(&mut room);
            assert!(fastest <= 0.5, "{what}: a resting new net moves {fastest} dots in picture {picture}");
        }
        assert!(different(&room.picture(), &empty).0 > 5000, "{what} isn't drawn");
    }
}

#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn a_net_leaves_nothing_behind() {
    let _alone = alone();
    let mut room = Room::new();
    let places = sheet().0;
    let empty = room.picture();
    let count = |room: &Room| room.app.world().entities().count_spawned();
    let before = count(&room);
    for round in 0..3 {
        let net = room.net(&places);
        assert!(different(&room.picture(), &empty).0 > 5000, "the net isn't drawn");
        if round == 1 {
            room.app.world_mut().entity_mut(net).remove::<DrawnNet>();
            same("without its net", &room.picture(), &empty);
            assert_eq!(count(&room), before + 1, "only the entity itself may stay");
        }
        room.despawn(net);
        same("after the net", &room.picture(), &empty);
        assert_eq!(count(&room), before, "round {round}: entities stay behind");
    }
}

#[test]
fn bad_numbers_are_refused() {
    for (points, places) in [([0, 0], 0), ([1, 5], 5), ([5, 1], 5), ([3, 3], 8), ([3, 3], 10), ([300, 300], 90_000)] {
        assert!(DrawnNet::new(points, vec![DVec3::ZERO; places]).is_none(), "{points:?} with {places} places");
    }
    assert!(DrawnNet::new([usize::MAX, 2], Vec::new()).is_none());
    let places = sheet().0;
    let mut net = DrawnNet::new(POINTS, places.clone()).unwrap();
    assert_eq!(net.places(), places);
    net.show(&places[1..]);
    net.show(&[]);
    assert_eq!(net.places(), places, "too few places are left out");
    let on = moved(&places, DVec3::X);
    net.show(&on);
    assert_eq!(net.places(), on);
    assert!(DrawnNet::new([2, 2], vec![DVec3::ZERO; 4]).is_some());
}

#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn a_net_far_away_looks_the_same() {
    let _alone = alone();
    let mut room = Room::new();
    let places = sheet().0;
    let net = room.net(&places);
    let near = room.picture();
    let far = DVec3::new(87_000.0, 0.0, -123_000.0);
    // First one that was there all along, then a new one.
    room.app.world_mut().resource_mut::<Origin>().0 = far;
    room.look(FRONT.moved(far));
    room.show(net, &moved(&places, far));
    same("went far", &room.picture(), &near);
    room.despawn(net);
    let net = room.net(&moved(&places, far));
    same("new and far", &room.picture(), &near);

    // Only the origin moves on. Nobody tells the net, and it must stay where it is in the world.
    let step = DVec3::new(1000.0, 0.0, -1000.0);
    room.app.world_mut().resource_mut::<Origin>().0 = far + step;
    room.look(FRONT.moved(far));
    room.app.world_mut().entity_mut(room.ground).insert(Transform::from_translation(-step.as_vec3()));
    let found = room.picture();
    room.despawn(net);
    let empty = room.picture();
    // 1.4 km from the origin numbers are coarser, and the shadow falls on other dots of its map: its edge may differ.
    let (dots, net) = (different(&found, &near).0, different(&empty, &near).0);
    println!("the origin moved: {dots} dots differ, without the net {net}");
    assert!(net > 5000 && dots < net / 20, "the origin moved: {dots} dots differ, without the net {net}");
}

#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn a_net_that_went_far_is_still_drawn() {
    let _alone = alone();
    let mut room = Room::new();
    let (places, normals) = sheet();
    let empty = room.picture();
    let net = room.net(&places);
    room.picture();
    for by in [DVec3::new(70.0, 0.0, 40.0), DVec3::new(-50.0, 3.0, -90.0)] {
        // Nobody looks there yet when it arrives.
        room.look(FRONT);
        room.show(net, &moved(&places, by));
        same("where it was", &room.picture(), &empty);
        room.look(FRONT.moved(by));
        let found = room.picture();
        room.app.world_mut().entity_mut(net).insert(Visibility::Hidden);
        let model = room.model(&moved(&places, by), &normals);
        let expected = room.picture();
        assert!(different(&expected, &empty).0 > 5000, "the model should be in view");
        same("where it went", &found, &expected);
        room.despawn(model);
        room.app.world_mut().entity_mut(net).insert(Visibility::Inherited);
    }
}
