//! What a drawn net has to look like, written before it was built. Needs a GPU or Lavapipe.

use super::*;
use crate::{
    bevy_plugins,
    models::{Arrivals, SceneStatus},
    shaders::*,
    surface::{SurfaceMaterial, SurfacePlugin},
};
use bevy::{
    app::ScheduleRunnerPlugin,
    camera::{Hdr, RenderTarget, visibility::NoFrustumCulling},
    core_pipeline::{
        prepass::{MotionVectorPrepass, ViewPrepassTextures},
        tonemapping::Tonemapping,
    },
    gltf::GltfMaterialExtras,
    light::{CascadeShadowConfigBuilder, GlobalAmbientLight},
    log::LogPlugin,
    math::{DMat3, DMat4, DQuat, DVec2},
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
        Self::with(|_| ())
    }

    fn with(add: fn(&mut App)) -> Self {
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
        add(&mut app);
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
        self.net_of(POINTS, places, MeshMaterial3d(self.cloth.clone()))
    }

    fn net_of(&mut self, points: [usize; 2], places: &[DVec3], material: impl Bundle) -> Entity {
        self.app.world_mut().spawn((net_of(points, places), material)).id()
    }

    fn show(&mut self, net: Entity, places: &[DVec3]) {
        self.app.world_mut().get_mut::<DrawnNet>(net).unwrap().show(places);
    }

    fn despawn(&mut self, entity: Entity) {
        self.app.world_mut().despawn(entity);
    }

    /// The same sheet as an ordinary model.
    fn model(&mut self, places: &[DVec3], normals: &[DVec3]) -> Entity {
        self.model_of(POINTS, triangles(POINTS), places, normals)
    }

    fn model_of(
        &mut self,
        points: [usize; 2],
        triangles: impl Iterator<Item = [usize; 3]>,
        places: &[DVec3],
        normals: &[DVec3],
    ) -> Entity {
        let world = self.app.world_mut();
        let origin = world.resource::<Origin>();
        let places = places.iter().map(|&place| to_render(place, origin)).collect();
        let mut mesh = mesh_of(points, triangles, places, normals);
        // Bevy lights the back of a model wrongly if it has tangents but no normal map.
        let cloth = world.resource::<Assets<StandardMaterial>>().get(&self.cloth).unwrap();
        if cloth.normal_map_texture.is_some() {
            mesh.generate_tangents().unwrap();
        }
        let mesh = world.resource_mut::<Assets<Mesh>>().add(mesh);
        world.spawn((Mesh3d(mesh), MeshMaterial3d(self.cloth.clone()))).id()
    }

    fn change_cloth(&mut self, change: impl FnOnce(&mut StandardMaterial)) {
        let mut materials = self.app.world_mut().resource_mut::<Assets<StandardMaterial>>();
        change(&mut materials.get_mut(&self.cloth).unwrap());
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
        use wgpu::*;
        const COPY: &str = "
            @group(0) @binding(0) var picture: texture_2d<f32>;
            @group(0) @binding(1) var<storage, read_write> dots: array<vec4<f32>>;
            @compute @workgroup_size(8, 8) fn read_dots(@builtin(global_invocation_id) id: vec3<u32>) {
                let size = textureDimensions(picture);
                if all(id.xy < size) { dots[id.y * size.x + id.x] = textureLoad(picture, id.xy, 0); }
            }";
        let device = self.app.world().resource::<RenderDevice>().wgpu_device();
        let queue = self.app.world().resource::<RenderQueue>();
        let module = device
            .create_shader_module(ShaderModuleDescriptor { label: None, source: ShaderSource::Wgsl(COPY.into()) });
        let pipeline = device.create_compute_pipeline(&ComputePipelineDescriptor {
            label: None,
            layout: None,
            module: &module,
            entry_point: Some("read_dots"),
            compilation_options: default(),
            cache: None,
        });
        let size = u64::from(SIZE.element_product()) * 16;
        let buffer =
            |usage| device.create_buffer(&BufferDescriptor { label: None, size, usage, mapped_at_creation: false });
        let between = buffer(BufferUsages::STORAGE | BufferUsages::COPY_SRC);
        let out = buffer(BufferUsages::MAP_READ | BufferUsages::COPY_DST);
        let group = device.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                BindGroupEntry { binding: 0, resource: BindingResource::TextureView(texture) },
                BindGroupEntry { binding: 1, resource: between.as_entire_binding() },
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
        out.map_async(MapMode::Read, .., |_| ());
        device.poll(PollType::wait_indefinitely()).unwrap();
        let data = out.get_mapped_range(..).unwrap();
        let number = |bytes: &[u8]| f32::from_ne_bytes(bytes.try_into().unwrap());
        data.chunks_exact(16)
            .map(|dot| Vec4::from_slice(&dot.chunks_exact(4).map(number).collect::<Vec<_>>()))
            .collect()
    }
}

/// How far across and down each point is, from 0 to 1.
fn share([across, down]: [usize; 2]) -> impl Iterator<Item = (f64, f64)> {
    (0..across * down)
        .map(move |i| ((i % across) as f64 / (across - 1) as f64, (i / across) as f64 / (down - 1) as f64))
}

/// The points of each triangle, cut as [`DrawnNet`] says.
fn triangles([across, down]: [usize; 2]) -> impl Iterator<Item = [usize; 3]> {
    let corners = (0..down - 1).flat_map(move |d| (0..across - 1).map(move |a| d * across + a));
    corners.flat_map(move |i| [[i, i + 1, i + across], [i + 1, i + across + 1, i + across]])
}

/// A sheet of 3 x 2.4 m with a belly, bent and tilted, above the ground. Its points and how it faces there, by formula.
fn sheet(points: [usize; 2]) -> (Vec<DVec3>, Vec<DVec3>) {
    let tilt = DMat3::from_rotation_y(0.3) * DMat3::from_rotation_x(0.25) * DMat3::from_rotation_z(0.1);
    let point = |(u, v): (f64, f64)| {
        let x = 3.0 * (u - 0.5);
        let ((su, cu), (sv, cv)) = ((PI * u).sin_cos(), (PI * v).sin_cos());
        let place = DVec3::new(x, 2.4 * (0.5 - v), 0.35 * su * sv + 0.12 * x * x);
        let across = DVec3::new(3.0, 0.0, 0.35 * PI * cu * sv + 0.24 * x * 3.0);
        let down = DVec3::new(0.0, -2.4, 0.35 * PI * su * cv);
        (tilt * place + DVec3::Y * 2.2, (tilt * across.cross(down)).normalize())
    };
    share(points).map(point).unzip()
}

/// The sheet shifted, with a wave running through it up and down and one to the side, `time` pictures on.
fn waving(time: f64) -> Vec<DVec3> {
    let wave = |(place, (u, v)): (DVec3, (f64, f64))| {
        let side = 0.1 * (TAU * (v + 0.15 * time)).sin();
        let deep = 0.12 * (TAU * (1.5 * u - 0.12 * time)).sin();
        place + DVec3::new(side, 0.0, deep) + DVec3::new(0.06, 0.04, 0.03) * time
    };
    sheet(POINTS).0.into_iter().zip(share(POINTS)).map(wave).collect()
}

fn net_of(points: [usize; 2], places: &[DVec3]) -> DrawnNet {
    DrawnNet::new(points, places.to_vec()).expect("these are good numbers")
}

fn mesh_of(
    points: [usize; 2],
    triangles: impl Iterator<Item = [usize; 3]>,
    places: Vec<Vec3>,
    normals: &[DVec3],
) -> Mesh {
    let normals: Vec<Vec3> = normals.iter().map(|normal| normal.as_vec3()).collect();
    let uvs: Vec<[f32; 2]> = share(points).map(|(u, v)| [u as f32, v as f32]).collect();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, places)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(Indices::U32(triangles.flatten().map(|i| i as u32).collect()))
}

fn moved(places: &[DVec3], by: DVec3) -> Vec<DVec3> {
    places.iter().map(|place| place + by).collect()
}

/// For each dot, if a net of so many points covers it: how far ahead it is, and how far what is there came since the
/// picture before.
fn covered(points: [usize; 2], now: (&[DVec3], Look), before: (&[DVec3], Look)) -> Vec<Option<(f64, DVec2)>> {
    let mut dots = vec![None; SIZE.element_product() as usize];
    for corners in triangles(points) {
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

/// A picture proves nothing unless it shows both the sheet and its shadow on the ground, where the sheet doesn't hide
/// it. Checked against where both must be.
#[track_caller]
fn shown(what: &str, places: &[DVec3], (look, sun): (Look, Vec3), empty: &Picture, with: &Picture) {
    let sun = sun.as_dvec3();
    let on_ground: Vec<DVec3> = places.iter().map(|place| place - sun * (place.y / sun.y)).collect();
    let [sheet, shadow] = [places, &on_ground].map(|places| covered(POINTS, (places, look), (places, look)));
    let dark = empty.iter().zip(with).map(|(empty, with)| empty.x - with.x > 0.1);
    let (mut cloth, mut expected, mut found, mut wrong) = (0, 0, 0, 0);
    for ((sheet, shadow), dark) in sheet.iter().zip(&shadow).zip(dark) {
        if sheet.is_some() {
            cloth += 1;
            continue;
        }
        expected += usize::from(shadow.is_some());
        found += usize::from(dark);
        wrong += usize::from(shadow.is_some() != dark);
    }
    println!("{what}: {cloth} dots of cloth, {found} of shadow beside it, should be {expected}, {wrong} misplaced");
    assert!(cloth > 5000 && expected > 300, "{what}: {cloth} dots of cloth, {expected} of shadow are too few");
    assert!(wrong < expected / 5, "{what}: {found} dots of shadow, should be {expected}, {wrong} misplaced");
}

#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn a_still_net_looks_like_an_ordinary_model() {
    let _alone = alone();
    let mut room = Room::new();
    let (places, normals) = sheet(POINTS);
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
        shown(what, &places, (look, sun), &empty, &expected);
        same(what, &found, &expected);

        // And a net 5 cm away is told apart.
        room.show(net, &moved(&places, DVec3::X * 0.05));
        let (dots, _) = different(&room.picture(), &expected);
        assert!(dots > 20 * ROUNDED, "{what}: 5 cm away only {dots} dots differ");
        room.despawn(net);
    }
}

/// Whether what `put` puts there moves in the picture as `places` says, and rests when it rests.
fn moves(
    room: &mut Room,
    what: &str,
    points: [usize; 2],
    places: impl Fn(f64) -> Vec<DVec3>,
    put: impl Fn(&mut Room, f64),
) {
    for (camera, step) in [("still", DVec3::ZERO), ("moving", DVec3::new(0.05, 0.02, -0.04))] {
        // It moves and turns: where it looks moves another way.
        let look = |time: f64| Look { eye: FRONT.eye + step * time, at: FRONT.at - step * 0.5 * time };
        room.look(look(0.0));
        put(room, 0.0);
        room.settle();
        for time in 1..=5 {
            let time = f64::from(time);
            let (now, before) = (places(time), places(time - 1.0));
            room.look(look(time));
            put(room, time);
            room.draw();
            let found = room.motion();
            let expected = covered(points, (&now, look(time)), (&before, look(time - 1.0)));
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
            println!("{what}, {camera} camera, picture {time}: {dots} dots, {least:.1} to {most:.1}, {worst:.3} off");
            assert!(dots > 4000, "only {dots} dots show {what}");
            assert!((most - least).max_element() > 3.0, "every dot moves alike, which proves too little");
            assert!(worst <= 0.5, "{what}, {camera} camera, picture {time}: {worst} dots off");
        }
    }

    // It stops: told so, or simply told nothing more.
    for told in [true, false] {
        room.look(FRONT);
        put(room, 0.0);
        room.settle();
        put(room, 1.0);
        room.draw();
        assert!(fastest(room) > 3.0, "{what} should be moving");
        for picture in 1..=3 {
            if told {
                put(room, 1.0);
            }
            room.draw();
            let fastest = fastest(room);
            assert!(fastest < 0.05, "told {told}: {picture} after it stopped, {what} still moves {fastest} dots");
        }
    }
}

#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn motion_is_right_within_half_a_dot() {
    let _alone = alone();
    let mut room = Room::new();
    let net = room.net(&waving(0.0));
    moves(&mut room, "a net", POINTS, waving, |room, time| room.show(net, &waving(time)));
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
    let places = sheet(POINTS).0;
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
    let places = sheet(POINTS).0;
    let empty = room.picture();
    let count = |room: &Room| room.app.world().entities().count_spawned();
    let before = count(&room);
    for round in 0..3 {
        let net = room.net(&places);
        assert!(different(&room.picture(), &empty).0 > 5000, "the net isn't drawn");
        if round == 1 {
            room.app.world_mut().entity_mut(net).remove::<DrawnNet>();
            let left = room.picture();
            assert_eq!(count(&room), before + 1, "only the entity itself may stay");
            same("without its net", &left, &empty);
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
    let places = sheet(POINTS).0;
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
    let places = sheet(POINTS).0;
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
    let (places, normals) = sheet(POINTS);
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

/// A room with the engine's own surface material, and the cloth made of it.
fn room_with_surface() -> (Room, MeshMaterial3d<SurfaceMaterial>) {
    room_with(
        r#"{"surface": {"variation": 0.3, "wear": 0.4, "wearColor": [0.4, 0.3, 0.2], "grime": 0.3,
        "soak": 0.5, "patina": 0.0, "patinaColor": [0, 0, 0], "translucent": 0, "grain": [0, 0], "untile": false}}"#,
    )
}

/// The words are what a model says about its surface.
fn room_with(look: &str) -> (Room, MeshMaterial3d<SurfaceMaterial>) {
    let mut room = Room::with(|app| {
        app.init_resource::<SceneStatus>().init_resource::<Arrivals>().add_plugins(SurfacePlugin);
    });
    // As models get it: from the words that the cooker leaves in them.
    let part = (MeshMaterial3d(room.cloth.clone()), GltfMaterialExtras { value: look.into() });
    let part = room.app.world_mut().spawn(part).id();
    room.draw();
    let surface = room.app.world().get::<MeshMaterial3d<SurfaceMaterial>>(part).expect("it gets the surface").clone();
    room.despawn(part);
    (room, surface)
}

#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn a_net_with_our_own_surface_moves_right() {
    let _alone = alone();
    let (mut room, surface) = room_with_surface();
    let places = sheet(POINTS).0;
    let net = room.net_of(POINTS, &places, surface);
    room.settle();
    let resting = fastest(&mut room);
    println!("at rest, a net with our surface moves {resting} dots");
    assert!(resting < 0.05, "at rest, a net with our surface moves {resting} dots");
    moves(&mut room, "a net with our surface", POINTS, waving, |room, time| room.show(net, &waving(time)));
}

/// A body of bones one above the other, each point hanging on the two nearest.
struct Person;

impl Person {
    const POINTS: [usize; 2] = [25, 17];
    const BONES: usize = 4;

    /// Where the points are before the bones move them, and how they face: a round body of 2.4 m, 2.2 m wide.
    fn body() -> (Vec<DVec3>, Vec<DVec3>) {
        let point = |(u, v): (f64, f64)| {
            let out = DVec3::new((TAU * u).sin(), 0.0, -(TAU * u).cos());
            (out * 1.1 + DVec3::Y * 2.4 * (1.0 - v), out)
        };
        share(Self::POINTS).map(point).unzip()
    }

    /// Where bone `i` was when the body was hung on it: turned and not at zero.
    fn hung(i: usize) -> DMat4 {
        let turn = DQuat::from_euler(EulerRot::XYZ, 0.4, 0.7 * i as f64, -0.3);
        DMat4::from_rotation_translation(turn, DVec3::new(0.1, 0.8 * i as f64, -0.2))
    }

    fn bone(i: usize, time: f64) -> DMat4 {
        let i = i as f64;
        let turn = DQuat::from_euler(EulerRot::XYZ, 0.1 * (time + i).sin(), 0.12 * time, 0.12 * (0.9 * time - i).sin());
        let to = DVec3::new(0.06 * time + 0.1 * (time + 0.8 * i).sin(), 0.6 + 0.02 * time, 0.05 * time);
        DMat4::from_rotation_translation(turn, to) * Self::hung(i as usize)
    }

    /// Two bones with how much each counts.
    fn hangs_on(place: DVec3) -> [(usize, f64); 2] {
        let along = place.y / 0.8;
        let low = (along as usize).min(Self::BONES - 2);
        let more = along - low as f64;
        [(low, 1.0 - more), (low + 1, more)]
    }

    fn places(time: f64) -> Vec<DVec3> {
        let to: Vec<DMat4> = (0..Self::BONES).map(|i| Self::bone(i, time) * Self::hung(i).inverse()).collect();
        let place = |place: DVec3| -> DVec3 {
            Self::hangs_on(place).into_iter().map(|(bone, part)| to[bone].transform_point3(place) * part).sum()
        };
        Self::body().0.into_iter().map(place).collect()
    }

    /// Returns its bones.
    fn spawn(room: &mut Room, material: impl Bundle) -> Vec<Entity> {
        let (places, normals) = Self::body();
        let on: Vec<[(usize, f64); 2]> = places.iter().map(|&place| Self::hangs_on(place)).collect();
        let bones: Vec<[u16; 4]> = on.iter().map(|[a, b]| [a.0 as u16, b.0 as u16, 0, 0]).collect();
        let parts: Vec<[f32; 4]> = on.iter().map(|[a, b]| [a.1 as f32, b.1 as f32, 0.0, 0.0]).collect();
        let places = places.iter().map(|place| place.as_vec3()).collect();
        let mesh = mesh_of(Self::POINTS, triangles(Self::POINTS), places, &normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_INDEX, VertexAttributeValues::Uint16x4(bones))
            .with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, parts);
        let world = room.app.world_mut();
        let mesh = world.resource_mut::<Assets<Mesh>>().add(mesh);
        let hung: Vec<Mat4> = (0..Self::BONES).map(|i| Self::hung(i).inverse().as_mat4()).collect();
        let inverse_bindposes = world.resource_mut::<Assets<SkinnedMeshInverseBindposes>>().add(hung);
        let joints: Vec<Entity> = (0..Self::BONES).map(|_| world.spawn(Transform::default()).id()).collect();
        world.spawn((
            Mesh3d(mesh),
            material,
            SkinnedMesh { inverse_bindposes, joints: joints.clone() },
            NoFrustumCulling,
        ));
        Self::put(room, &joints, 0.0);
        joints
    }

    fn put(room: &mut Room, bones: &[Entity], time: f64) {
        for (i, &bone) in bones.iter().enumerate() {
            let at = Transform::from_matrix(Self::bone(i, time).as_mat4());
            room.app.world_mut().entity_mut(bone).insert(at);
        }
    }
}

/// People hang on bones as nets do. With Bevy's own material first, which shows that the numbers here are right.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn a_person_with_our_own_surface_moves_right() {
    let _alone = alone();
    let (mut room, surface) = room_with_surface();
    for ours in [false, true] {
        let (what, bones) = if ours {
            ("a person with our surface", Person::spawn(&mut room, surface.clone()))
        } else {
            let plain = MeshMaterial3d(room.cloth.clone());
            ("a person with Bevy's material", Person::spawn(&mut room, plain))
        };
        room.settle();
        let resting = fastest(&mut room);
        println!("at rest, {what} moves {resting} dots");
        assert!(resting < 0.05, "at rest, {what} moves {resting} dots");
        moves(&mut room, what, Person::POINTS, Person::places, |room, time| Person::put(room, &bones, time));
        let world = room.app.world_mut();
        let body = world.query_filtered::<Entity, With<SkinnedMesh>>().single(world).unwrap();
        room.despawn(body);
        bones.into_iter().for_each(|bone| room.despawn(bone));
    }
}

/// Bumps up to 0.4 radians steep, other ones across than down, or none at all.
fn normal_map(room: &mut Room, steep: f64) -> Handle<Image> {
    let dot = |i: u32| {
        let at = DVec2::new(f64::from(i % 64), f64::from(i / 64)) / 64.0 * TAU;
        let tilt = DVec2::new((3.0 * at.x + at.y).sin() + 0.5, (2.0 * at.y + 0.7).cos() - 0.3) * steep / 1.5;
        let normal = (tilt.extend(1.0).normalize() * 127.5 + 127.5).round();
        [normal.x as u8, normal.y as u8, normal.z as u8, 255]
    };
    let size = Extent3d { width: 64, height: 64, depth_or_array_layers: 1 };
    let dots = (0..64 * 64).flat_map(dot).collect();
    let map = Image::new(size, TextureDimension::D2, dots, TextureFormat::Rgba8Unorm, RenderAssetUsages::default());
    room.app.world_mut().resource_mut::<Assets<Image>>().add(map)
}

#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn a_normal_map_looks_as_on_an_ordinary_model() {
    let _alone = alone();
    let mut room = Room::new();
    let (places, normals) = sheet(POINTS);
    let (bumpy, flat) = (normal_map(&mut room, 0.4), normal_map(&mut room, 0.0));
    let (from_front, from_behind) = (Vec3::new(-0.4, -1.0, 0.7), Vec3::new(0.5, -1.0, -0.7));
    for (what, look, sun) in [
        ("lit front", FRONT, from_front),
        ("lit back", BEHIND, from_behind),
        ("dark front", FRONT, from_behind),
        ("dark back", BEHIND, from_front),
    ] {
        room.look(look);
        room.shine(sun);
        // With any normal map, Bevy puts the sunny back of an ordinary model in its own shadow: it looks for the shadow
        // a little way off the front. A net may do the same, but without shadows the back shows its bumps too.
        for shadows in [true, false] {
            let what = format!("{what}, {}", if shadows { "shadows" } else { "no shadows" });
            room.app.world_mut().get_mut::<DirectionalLight>(room.sun).unwrap().shadow_maps_enabled = shadows;
            let net = room.net(&places);
            let plain = room.picture();

            // The net is there already when its material gets the map.
            room.change_cloth(|cloth| cloth.normal_map_texture = Some(bumpy.clone()));
            let added = room.picture();
            room.despawn(net);
            let model = room.model(&places, &normals);
            let expected = room.picture();
            room.despawn(model);
            let (bumps, _) = different(&expected, &plain);
            println!("{what}: the bumps change {bumps} dots");
            // In the dark only the sky's even light falls on it, which shows no bumps.
            assert!(bumps > 1000 || what.starts_with("dark"), "{what}: the bumps change only {bumps} dots");
            same(&format!("{what}, map added"), &added, &expected);

            // A net that comes when the map is there.
            let net = room.net(&places);
            same(&format!("{what}, map from the start"), &room.picture(), &expected);
            room.change_cloth(|cloth| cloth.normal_map_texture = Some(flat.clone()));
            let found = room.picture();
            if !shadows {
                same(&format!("{what}, flat map"), &found, &plain);
            }
            room.change_cloth(|cloth| cloth.normal_map_texture = None);
            same(&format!("{what}, map taken away"), &room.picture(), &plain);
            room.despawn(net);
        }
    }
}

#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn a_normal_map_works_with_our_own_surface() {
    let _alone = alone();
    // Without marks: ours lie as seen from the middle of a net, and from the origin of a model.
    let (mut room, surface) = room_with(
        r#"{"surface": {"variation": 0, "wear": 0, "wearColor": [0, 0, 0], "grime": 0, "soak": 0, "patina": 0,
        "patinaColor": [0, 0, 0], "translucent": 0, "grain": [0, 0], "untile": false}}"#,
    );
    let (places, normals) = sheet(POINTS);
    let bumpy = normal_map(&mut room, 0.4);
    // Only so that the ordinary model gets tangents.
    room.change_cloth(|cloth| cloth.normal_map_texture = Some(bumpy.clone()));
    let map = |room: &mut Room, map: Option<Handle<Image>>| {
        let mut surfaces = room.app.world_mut().resource_mut::<Assets<SurfaceMaterial>>();
        surfaces.get_mut(&surface.0).unwrap().base.normal_map_texture = map;
    };
    for (what, look, sun) in
        [("front", FRONT, Vec3::new(-0.4, -1.0, 0.7)), ("back", BEHIND, Vec3::new(0.5, -1.0, -0.7))]
    {
        room.look(look);
        room.shine(sun);
        for shadows in [true, false] {
            let what = format!("our surface, {what}, {}", if shadows { "shadows" } else { "no shadows" });
            room.app.world_mut().get_mut::<DirectionalLight>(room.sun).unwrap().shadow_maps_enabled = shadows;
            let net = room.net_of(POINTS, &places, surface.clone());
            let plain = room.picture();
            map(&mut room, Some(bumpy.clone()));
            let added = room.picture();
            room.despawn(net);
            let model = room.model(&places, &normals);
            room.app.world_mut().entity_mut(model).remove::<MeshMaterial3d<StandardMaterial>>().insert(surface.clone());
            let expected = room.picture();
            room.despawn(model);
            let (bumps, _) = different(&expected, &plain);
            println!("{what}: the bumps change {bumps} dots");
            assert!(bumps > 1000, "{what}: the bumps change only {bumps} dots");
            same(&what, &added, &expected);
            map(&mut room, None);
        }
    }
}

#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn a_net_can_change_its_grid() {
    let _alone = alone();
    let mut room = Room::new();
    let mut before = POINTS;
    let net = room.net(&sheet(before).0);
    room.settle();
    for (what, points) in [
        ("more points", [25, 21]),
        ("as many in another shape", [21, 25]),
        ("fewer points", [13, 11]),
        ("back", POINTS),
    ] {
        println!("{what}: from {before:?} to {points:?}");
        let (places, normals) = sheet(points);
        room.app.world_mut().entity_mut(net).insert(net_of(points, &places));
        // The sheet is where it was, and only cut more or less finely.
        for picture in 1..=4 {
            room.draw();
            let fastest = fastest(&mut room);
            println!("{what}: {fastest} dots of motion in picture {picture}");
            assert!(fastest <= 0.5, "{what}: a resting net moves {fastest} dots in picture {picture}");
        }
        let found = room.picture();
        room.app.world_mut().entity_mut(net).insert(Visibility::Hidden);
        let model = room.model_of(points, triangles(points), &places, &normals);
        let expected = room.picture();
        room.despawn(model);
        room.app.world_mut().entity_mut(net).insert(Visibility::Inherited);
        same(what, &found, &expected);
        room.settle();
        before = points;
    }
}

#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn cells_are_cut_along_the_right_diagonal() {
    let _alone = alone();
    let mut room = Room::new();
    // How such steep bumps face is a matter of taste, so only the colours and the shadow count here.
    room.change_cloth(|cloth| cloth.unlit = true);
    let points = [4, 3];
    // The two triangles of a cell come as documented: one with its first corner, one with its last.
    let other = |[a, b, c]: [usize; 3]| if b == a + 1 { [a, b, c + 1] } else { [a - 1, b, c] };
    let places: Vec<DVec3> = share(points)
        .enumerate()
        .map(|(i, (u, v))| {
            let up = if (i % points[0] + i / points[0]) % 2 == 0 { 0.3 } else { -0.3 };
            DVec3::new(3.0 * (u - 0.5), 3.3 - 2.2 * v, up)
        })
        .collect();
    let normals = vec![DVec3::NEG_Z; places.len()];
    for (what, look) in [("front", FRONT), ("back", BEHIND)] {
        room.look(look);
        let net = room.net_of(points, &places, MeshMaterial3d(room.cloth.clone()));
        let found = room.picture();
        room.despawn(net);
        let right = room.model_of(points, triangles(points), &places, &normals);
        let expected = room.picture();
        room.despawn(right);
        let wrong = room.model_of(points, triangles(points).map(other), &places, &normals);
        let (dots, _) = different(&room.picture(), &expected);
        room.despawn(wrong);
        println!("{what}: cut the other way, {dots} dots differ");
        assert!(dots > 20 * ROUNDED, "{what}: cut the other way, only {dots} dots differ");
        same(what, &found, &expected);
    }
}

/// Its places are in the world, whatever it is a child of.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn a_parent_moves_no_net() {
    let _alone = alone();
    let mut room = Room::new();
    let (places, normals) = sheet(POINTS);
    let empty = room.picture();
    let model = room.model(&places, &normals);
    let expected = room.picture();
    room.despawn(model);
    shown("the model", &places, (FRONT, Vec3::new(-0.4, -1.0, 0.7)), &empty, &expected);

    let turned = Quat::from_euler(EulerRot::XYZ, 0.5, 2.0, -0.8);
    let (near, behind) = (Vec3::new(1.0, 2.0, 3.0), Vec3::new(20.0, 5.0, -300.0));
    let at = |place| Transform::from_translation(place).with_rotation(turned).with_scale(Vec3::new(1.5, 0.6, 2.0));
    let parent = room.app.world_mut().spawn((at(near), Visibility::default())).id();
    let net = room.net(&places);
    room.app.world_mut().entity_mut(net).insert(ChildOf(parent));
    same("a parent in view", &room.picture(), &expected);
    for (what, to) in [
        ("moved out of view", at(behind)),
        ("moved back", at(near)),
        ("turned", Transform::from_translation(near)),
        ("moved a little", Transform::from_xyz(1.2, 2.0, 3.0)),
    ] {
        room.app.world_mut().entity_mut(parent).insert(to);
        for picture in 1..=3 {
            room.draw();
            let fastest = fastest(&mut room);
            println!("{what}: {fastest} dots of motion in picture {picture}");
            assert!(fastest < 0.05, "{what}: only the parent moved, but the net moves {fastest} dots in {picture}");
        }
        same(what, &room.picture(), &expected);
    }

    room.app.world_mut().entity_mut(parent).insert(Visibility::Hidden);
    same("a hidden parent", &room.picture(), &empty);
    room.app.world_mut().entity_mut(parent).insert(Visibility::Inherited);
    same("shown again", &room.picture(), &expected);

    // One that is a child from the start, and whose parent was never in view.
    room.despawn(parent);
    let parent = room.app.world_mut().spawn((at(behind), Visibility::default())).id();
    let material = MeshMaterial3d(room.cloth.clone());
    room.net_of(POINTS, &places, (material, ChildOf(parent)));
    same("a parent never in view", &room.picture(), &expected);
    room.despawn(parent);
    same("after both", &room.picture(), &empty);
}
