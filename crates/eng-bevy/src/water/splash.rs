//! What throws water up: things that fall into the sea, and waves that slap a hull (`blows.rs`). The drops are cards, placed by `drops.wesl`, and the foam and
//! the rings they leave on the water are drawn with it, by `splash.wesl`.
//!
//! As with [`super::spray`], nothing is remembered between pictures. The simulation says what hit the water where, when
//! and how hard, and everything else follows from that and the time.

use super::{
    Interiors, Prepared,
    blows::{self, Blow, Blows, Brings},
    film,
    hulls::{HullTerm, MAX_HULLS},
    sea::Swell,
    spouts::{Spout, Spouts},
};
use crate::{
    cinema::Air,
    look::{Look, Quality},
    play::{Splashed, Trails},
    scene::{CurrentFrame, Origin, SceneCamera, SceneData, SceneSet, to_render},
    surface::noise::LUMPS,
};
use bevy::{
    asset::{AssetPath, RenderAssetUsages, embedded_asset, embedded_path, uuid_handle},
    camera::{primitives::Aabb, visibility::NoAutoAabb},
    image::{ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    light::NotShadowCaster,
    math::DVec2,
    mesh::{Indices, MeshTag, MeshVertexBufferLayoutRef, PrimitiveTopology},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    platform::collections::HashMap,
    prelude::*,
    render::render_resource::{
        AsBindGroup, Extent3d, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError, TextureDimension,
        TextureFormat,
    },
    render::storage::ShaderBuffer,
    shader::ShaderRef,
};
use eng_core::*;

/// How many can throw drops at the same time, and how many leave foam. The same numbers are in the shaders.
const STRIKES: usize = 32;
pub const MARKS: usize = 24;
/// Clusters of drops in the largest splash.
const CARDS: u32 = 1600;
/// Squares of the sheet that breaks into them, along the hull or around the pit, and up.
const SHEET: UVec2 = UVec2::new(72, 28);
/// Seconds for which a wave that hit a hull goes on throwing water up. The same number is in the shader.
const SLAP: f64 = 0.6;
/// What is smaller is lost among the ripples, metres.
const SMALLEST: f64 = 0.08;

/// Leaves splashes out, to measure what they cost.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NoSplashes(pub bool);

/// Draws the cards of splashes whole, also where nothing is on them, to measure what that costs.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WholeCards(pub bool);

/// Water that something throws up along a line: where a wave comes down on a beach or a rock, or a paddle beats.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Toss {
    /// When the first of it leaves the water, in seconds of the simulation.
    pub time: f64,
    /// The middle of the line, at the water.
    pub place: DVec3,
    /// Half the line's length, metres.
    pub half: f64,
    /// Which way it is thrown, level, as (x, z). The line lies across it.
    pub outward: DVec2,
    /// How fast the fastest of it goes up, m/s.
    pub fast: f64,
    /// How the water it comes from moves, m/s.
    pub velocity: DVec3,
    /// How much there is, from 0 to 1.
    pub much: f64,
    /// Makes it uneven in its own way.
    pub seed: f64,
}

/// Where any source throws water into the air: by the name of the source, all it threw. A source replaces its own list.
/// For the same moment to look the same however one got there, the list has to hold everything of the last
/// [`Tossed::LASTS`] seconds, also after a jump. The wind is the scene's.
#[derive(Resource, Clone, Debug, Default)]
pub struct Tossed(pub HashMap<String, Vec<Toss>>);

impl Tossed {
    /// Seconds after which nothing thrown up is still in the air.
    pub const LASTS: f64 = blows::FLIGHT;
}

/// Something that struck the water, for the drops.
#[derive(ShaderType, Clone, Copy, Default, Debug, PartialEq)]
struct Strike {
    /// In Bevy's space, when it struck.
    place: Vec3,
    size: f32,
    /// How the water there moves.
    water: Vec3,
    ago: f32,
    /// How fast it throws the water ahead of it, as (x, z).
    push: Vec2,
    radius: f32,
    seed: f32,
    slender: f32,
    height: f32,
    /// How many of the cards it gets.
    share: f32,
    /// 0 for something that fell in, and half the length of the part of a hull that was struck.
    half: f32,
    /// Away from that hull, as (x, z).
    outward: Vec2,
    /// How far its rail is above the water.
    rail: f32,
    /// Above 0 if the sea came over that rail: how deep it then falls, to where people stand. Below 0 if water runs out
    /// of a hole in the side instead: how deep it falls into the sea, times -1. The shader says what the other numbers then
    /// are.
    pours: f32,
    /// From 0 to 1. Those there is hardly room for are faint, so that none vanishes when a stronger one comes.
    much: f32,
    /// Far away there are fewer cards, larger by this.
    grows: f32,
}

/// What it leaves on the water. See `splash.wesl`.
#[derive(ShaderType, Clone, Copy, Default, Debug, PartialEq)]
pub struct Mark {
    place: Vec2,
    size: f32,
    radius: f32,
    ago: f32,
    life: f32,
    reach: f32,
    seed: f32,
    /// Away from the hull that a wave hit, as (x, z).
    outward: Vec2,
    /// Half the length of what was hit, and 0 for something that fell in.
    half: f32,
    /// How much foam there is, from 0 to 1.
    much: f32,
}

#[derive(ShaderType, Clone, Copy, Default, Debug)]
struct Thrown {
    hulls: [HullTerm; MAX_HULLS],
    strikes: [Strike; STRIKES],
    wind: Vec2,
    cards: f32,
    whole: u32,
    air: Air,
    hull_count: u32,
}

#[derive(Asset, AsBindGroup, TypePath, Clone)]
struct DropsMaterial {
    #[uniform(0)]
    thrown: Thrown,
    #[texture(1)]
    #[sampler(2)]
    clusters: Handle<Image>,
    #[storage(3, read_only)]
    interiors: Handle<ShaderBuffer>,
    /// See `lumps.wesl`.
    #[texture(101, dimension = "3d")]
    #[sampler(102)]
    lumps: Handle<Image>,
}

impl Material for DropsMaterial {
    fn vertex_shader() -> ShaderRef {
        ShaderRef::Path(AssetPath::from_path_buf(embedded_path!("drops.wesl")).with_source("embedded"))
    }
    fn fragment_shader() -> ShaderRef {
        Self::vertex_shader()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }
    fn depth_bias(&self) -> f32 {
        // After the spray, whose mesh holds the curls at every bow: a splash against the hull is in front of them.
        2.0 * super::spray::AFTER_WATER
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
    fn specialize(
        _: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

/// The drops of one [`Strike`].
#[derive(Component)]
struct Drops(usize);

/// The marks in the water now, the plainest first.
#[derive(Resource, Clone, Default)]
pub struct Marks(pub [Mark; MARKS], pub u32);

/// Keeps the files that `water.wesl` imports from alive.
#[derive(Resource)]
struct Shared(#[allow(dead_code)] [Handle<Shader>; 2]);

pub struct SplashPlugin;

impl Plugin for SplashPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "inside.wesl");
        embedded_asset!(app, "splash.wesl");
        embedded_asset!(app, "drops.wesl");
        let shared = [embedded_path!("inside.wesl"), embedded_path!("splash.wesl")]
            .map(|path| AssetPath::from_path_buf(path).with_source("embedded"))
            .map(|path| app.world().resource::<AssetServer>().load(path));
        app.insert_resource(Shared(shared))
            .add_plugins(MaterialPlugin::<DropsMaterial>::default())
            .init_resource::<Marks>()
            .init_resource::<NoSplashes>()
            .init_resource::<WholeCards>()
            .init_resource::<Tossed>()
            .add_systems(Startup, spawn.after(super::spawn).run_if(resource_exists::<Interiors>))
            .add_systems(
                Update,
                throw.after(film::Soak).in_set(Throw).in_set(SceneSet::Draw).run_if(resource_exists::<Prepared>),
            );
    }
}

/// When [`Marks`] are ready.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Throw;

fn wind_over(data: &SceneData) -> Vec2 {
    data.sea.as_ref().and_then(|sea| sea.wind.as_ref()).map_or(Vec2::ZERO, |wind| {
        let (sin, cos) = wind.heading_deg.to_radians().sin_cos();
        (DVec2::new(sin, -cos) * wind.wind_speed_10m).as_vec2()
    })
}

fn spawn(
    mut commands: Commands,
    (data, interiors): (Res<SceneData>, Res<Interiors>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<DropsMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let thrown = Thrown { wind: wind_over(&data), cards: CARDS as f32, ..default() };
    images.insert(&CLUSTERS, clusters()).expect("no other picture has this number");
    let material =
        materials.add(DropsMaterial { thrown, clusters: CLUSTERS, interiors: interiors.0.clone(), lumps: LUMPS });
    let corners = (0..CARDS).flat_map(|card| {
        [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]].map(|[x, y]| Vec3::new(x, y, card as f32))
    });
    let cards = (0..CARDS).flat_map(|card| [0, 1, 2, 0, 2, 3].map(|i| card * 4 + i));
    let row = SHEET.x + 1;
    let points =
        (0..row * (SHEET.y + 1)).map(|i| (UVec2::new(i % row, i / row).as_vec2() / SHEET.as_vec2()).extend(-1.0));
    let squares = (0..SHEET.element_product()).flat_map(|i| {
        let first = CARDS * 4 + i / SHEET.x * row + i % SHEET.x;
        [0, 1, row + 1, 0, row + 1, row].map(|i| first + i)
    });
    // The sheet first: its drops are in front of it more often than behind.
    let indices = squares.chain(cards);
    let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, corners.chain(points).collect::<Vec<_>>())
        .with_inserted_indices(Indices::U32(indices.collect()));
    let mesh = meshes.add(mesh);
    for slot in 0..STRIKES {
        commands.spawn((
            Drops(slot),
            MeshTag::new(slot as u32),
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            // Costs nothing until something falls in.
            Visibility::Hidden,
            Aabb::default(),
            NoAutoAabb,
            NotShadowCaster,
        ));
    }
}

/// How large the splash of so much energy is, metres. Water lifted by its own size against its weight costs as much.
fn size_of(energy: f64) -> f64 {
    (energy / (WATER_DENSITY * GRAVITY)).max(0.0).powf(0.25)
}

/// Seconds for which it shows on the water.
fn life_of(size: f64) -> f64 {
    4.0 + 7.0 * size
}

/// Where the water at `place` lies when the sea is at rest, both seen from the origin.
fn at_rest(swell: &Swell, origin: DVec3, time: f64, place: Vec2) -> Vec2 {
    let waves = swell.terms(origin, time);
    let mut rest = place;
    for _ in 0..6 {
        let moved: Vec2 = (waves[..swell.real].iter())
            .map(|w| w.sideways * (w.k * w.direction.dot(rest) + w.phase).cos() * w.direction)
            .sum();
        rest = place - moved;
    }
    rest
}

/// Different for every splash, and the same whenever it is drawn.
fn seed_of(at: &Splashed) -> f32 {
    let DVec3 { x, z, .. } = at.splash.point;
    let mixed = (at.time * 60.0).round() * 97.0 + (x * 100.0).round() * 31.0 + (z * 100.0).round() * 57.0;
    mixed.rem_euclid(4093.0) as f32
}

/// What is fast and small digs a deep, narrow pit: 1. Something wide makes a round one: 0.
fn slenderness(splash: &eng_sim::Splash) -> f64 {
    (((size_of(splash.energy) / splash.radius.max(1e-3)) - 1.0) / 9.0).clamp(0.0, 1.0).sqrt()
}

/// How high its water flies, metres.
pub fn thrown_height(splash: &eng_sim::Splash) -> f64 {
    size_of(splash.energy) * (2.1 + 1.5 * slenderness(splash))
}

/// How strongly to draw each of `sizes`, largest first, when there is room for `room`. The nearer one is to being left
/// out, the fainter it is.
fn room_for(sizes: &[f32], room: usize) -> Vec<f32> {
    let left_out = sizes.get(room).copied().unwrap_or(0.0);
    (sizes.iter().take(room))
        .map(|size| if left_out > 0.0 { ((size / left_out - 1.0) / 0.4).clamp(0.0, 1.0) } else { 1.0 })
        .collect()
}

/// What just hit doesn't push others out at once.
fn arrives(ago: f32) -> f32 {
    (ago / 0.15).clamp(0.0, 1.0)
}

/// How far drops can be from where they were thrown up: to the sides, and above.
fn reach(strike: &Strike, wind: Vec2) -> (f32, f32) {
    let carried = 0.6 * wind.length() + strike.push.length() + Vec2::new(strike.water.x, strike.water.z).length();
    let wide = strike.radius.max(0.0) + 1.4 * strike.half + 1.6 * strike.height + 3.0 * strike.size;
    (wide + carried * strike.ago.min(4.0) + 0.5, 1.4 * strike.height + strike.water.y.max(0.0) * strike.ago + 2.0)
}

fn strike(at: &Splashed, now: f64, origin: &Origin) -> Option<Strike> {
    let splash = &at.splash;
    let size = size_of(splash.energy);
    let ago = now - at.time;
    let slender = slenderness(splash);
    let height = thrown_height(splash);
    let fastest = (2.0 * GRAVITY * height).sqrt();
    if size < SMALLEST || ago < 0.0 || ago > 4.0 * (size / GRAVITY).sqrt() + 1.7 * 2.0 * fastest / GRAVITY {
        return None;
    }
    let along = DVec2::new(splash.velocity.x, splash.velocity.z);
    Some(Strike {
        place: to_render(splash.point, origin),
        size: size as f32,
        water: splash.water.as_vec3(),
        ago: ago as f32,
        push: (along * 0.25).clamp_length_max(0.3 * fastest).as_vec2(),
        radius: splash.radius as f32,
        seed: seed_of(at),
        slender: slender as f32,
        height: height as f32,
        share: (0.25 + 0.45 * size).min(1.0) as f32,
        much: 1.0,
        grows: 1.0,
        ..default()
    })
}

/// A wave that hit a hull is thrown up along it.
fn slap(blow: &Blow, ship: &Pose, now: f64, origin: &Origin) -> Option<Strike> {
    let ago = now - blow.time;
    let (fastest, height) = (blow.fastest(), blow.height());
    if blow.over > 0.0
        || blow.force <= 0.0
        || ago < 0.0
        || ago > (SLAP + 1.7 * 2.0 * fastest / GRAVITY).min(blows::FLIGHT)
    {
        return None;
    }
    // She has moved since, and nothing flies through her side.
    let drifted = blow.place + blow.velocity.with_y(0.0) * ago;
    let side = |at: DVec2, up: f64| {
        let off = ship.point_to_world(DVec3::new(at.x, blow.stood + up, at.y)) - drifted;
        DVec2::new(off.x * blow.outward.x + off.z * blow.outward.y, off.y)
    };
    let (struck, rail) = (side(blow.at, 0.0), side(blow.edge(), blow.rail));
    Some(Strike {
        place: to_render(blow.place, origin),
        size: (0.35 + 0.22 * height) as f32,
        water: blow.velocity.with_y(0.0).as_vec3(),
        ago: ago as f32,
        seed: blow.seed.rem_euclid(4093.0) as f32,
        height: height as f32,
        share: (0.01 + 0.15 * height * blow.half).min(1.0) as f32,
        slender: blow.slams as f32,
        // The bow throws more of the sea aside than she touches.
        half: (blow.half * (1.0 + 0.6 * blow.slams)) as f32,
        outward: blow.outward.as_vec2(),
        rail: rail.y as f32,
        radius: rail.x as f32,
        push: struck.as_vec2(),
        much: 1.0,
        grows: 1.0,
        ..default()
    })
}

fn toss(toss: &Toss, now: f64, origin: &Origin) -> Option<Strike> {
    let ago = now - toss.time;
    let height = toss.fast.powi(2) / (2.0 * GRAVITY);
    let size = 0.35 + 0.22 * height;
    let lasts = (SLAP + 1.7 * 2.0 * toss.fast / GRAVITY).min(Tossed::LASTS);
    if toss.much <= 0.0 || height < SMALLEST || !(0.0..=lasts).contains(&ago) {
        return None;
    }
    Some(Strike {
        place: to_render(toss.place, origin),
        size: size as f32,
        water: toss.velocity.with_y(0.0).as_vec3(),
        ago: ago as f32,
        seed: toss.seed.rem_euclid(4093.0) as f32,
        height: height as f32,
        share: (toss.much * (0.1 + 0.15 * height * toss.half)).min(1.0) as f32,
        slender: 1.0,
        half: toss.half.max(0.05) as f32,
        outward: toss.outward.normalize_or(DVec2::X).as_vec2(),
        much: 1.0,
        grows: 1.0,
        ..default()
    })
}

/// Seconds for which the sea is seen to heap up outside a rail before it comes over. The same as in `drops.wesl`.
const HEAPS: f64 = 0.3;

/// How much comes over each metre of a rail in half a second where it looks like the body of a wave, m².
const WAVE: f64 = 0.25;

/// The body of a wave comes over the rail. It stays with the ship from there on, wherever she is by then.
fn pour(blow: &Blow, wind: DVec2, ship: &Pose, now: f64, origin: &Origin) -> Option<Strike> {
    let comes = blow.comes(wind)?;
    let after = comes.after.max(HEAPS);
    let ago = now - blow.time - after;
    if !(-after..comes.lasts + 1.6 * comes.flight).contains(&ago) {
        return None;
    }
    let (edge, much) = (blow.edge(), comes.much);
    // A few litres are no wave.
    let fills = if let Brings::Known(_) = blow.brings { (much / WAVE).sqrt().min(1.0) } else { 1.0 };
    let outward = ship.rotation * DVec3::new(blow.faces.x, 0.0, blow.faces.y);
    Some(Strike {
        place: to_render(ship.point_to_world(DVec3::new(edge.x, blow.stood + blow.rail.max(0.0), edge.y)), origin),
        size: (fills * (0.8 + 0.7 * much)) as f32,
        ago: ago as f32,
        radius: comes.inward as f32,
        seed: blow.seed.rem_euclid(4093.0) as f32,
        slender: comes.lasts as f32,
        height: (comes.upward.powi(2) / (2.0 * GRAVITY)) as f32,
        share: (fills * (0.35 + 0.8 * much)).min(0.9) as f32,
        half: comes.half as f32,
        outward: DVec2::new(outward.x, outward.z).normalize_or(blow.outward).as_vec2(),
        // The water itself is drawn where the simulation has it, and only its drops are missing.
        push: Vec2::new(comes.after as f32, if let Brings::Known(_) = blow.brings { 1.0 } else { 0.0 }),
        rail: comes.flight as f32,
        pours: comes.falls as f32,
        much: 1.0,
        grows: 1.0,
        ..default()
    })
}

/// Water runs out of a ship's side for as long as there is some on her deck. `ago` only turns its pattern.
fn drain(spout: &Spout, now: f64, origin: &Origin) -> Strike {
    Strike {
        place: to_render(spout.place, origin),
        size: 0.35,
        water: spout.velocity.as_vec3(),
        ago: now.rem_euclid(3600.0) as f32,
        radius: spout.bulges as f32,
        seed: spout.seed.rem_euclid(4093.0) as f32,
        slender: spout.much as f32,
        height: 0.3,
        share: 0.4,
        half: 0.15,
        outward: spout.outward.as_vec2(),
        pours: -spout.falls as f32,
        much: 1.0,
        grows: 1.0,
        ..default()
    }
}

/// Its place is where the water was when it was struck, until `at_rest` says where that lies in a calm sea.
fn mark(at: &Splashed, now: f64, origin: &Origin) -> Option<Mark> {
    let size = size_of(at.splash.energy);
    let (ago, life) = (now - at.time, life_of(size));
    if size < SMALLEST || ago < 0.0 || ago > life {
        return None;
    }
    let place = to_render(at.splash.point, origin);
    Some(Mark {
        place: Vec2::new(place.x, place.z),
        size: size as f32,
        radius: at.splash.radius as f32,
        ago: ago as f32,
        life: life as f32,
        reach: (at.splash.radius + size * (4.0 + 2.0 * ago)).min(at.splash.radius + 22.0 * size) as f32,
        seed: seed_of(at) % 251.0,
        much: 1.0,
        ..default()
    })
}

/// The water that a hull threw up comes down beside it and stays white for a while.
fn slap_mark(blow: &Blow, now: f64, origin: &Origin) -> Option<Mark> {
    let height = blow.height();
    let size = 0.4 + 0.35 * height.min(3.0);
    let (ago, life) = (now - blow.time, 3.0 + 4.0 * size);
    // The gentlest only wet the planks: foam that thin can't be seen, and there is room for few marks.
    let much = ((height - 0.15) / 0.8).clamp(0.0, 1.0);
    if blow.over > 0.0 || much < 0.05 || !(0.0..life).contains(&ago) {
        return None;
    }
    let place = to_render(blow.place, origin);
    Some(Mark {
        place: Vec2::new(place.x, place.z),
        size: size as f32,
        radius: 0.0,
        ago: ago as f32,
        life: life as f32,
        reach: (blow.half + 4.0 * size + 0.5) as f32,
        seed: blow.seed.rem_euclid(251.0) as f32,
        outward: blow.outward.as_vec2(),
        half: blow.half as f32,
        much: much as f32,
    })
}

#[allow(clippy::too_many_arguments)]
fn throw(
    prepared: Res<Prepared>,
    (data, frame, origin, trails): (Res<SceneData>, Res<CurrentFrame>, Res<Origin>, Res<Trails>),
    (look, haze): (Option<Res<Look>>, Res<Air>),
    (off, whole): (Res<NoSplashes>, Res<WholeCards>),
    (blows, spouts, tossed): (Res<Blows>, Res<Spouts>, Res<Tossed>),
    camera: Query<&Transform, (With<SceneCamera>, Without<Drops>)>,
    mut drops: Query<(&Drops, &mut Transform, &mut Aabb, &mut Visibility)>,
    mut materials: ResMut<Assets<DropsMaterial>>,
    mut marks: ResMut<Marks>,
) {
    let _time = crate::stats::time(4);
    let Ok(eye) = camera.single() else { return };
    let (now, wind) = (frame.0.time, wind_over(&data));
    let recent = || trails.1.iter().filter(|at| !off.0 && at.time <= now);
    let mut thrown: Vec<Strike> = recent()
        .filter_map(|at| strike(at, now, &origin))
        .chain(blows.0.iter().filter(|_| !off.0).flat_map(|(ship, blows)| {
            let ship = frame.0.objects.iter().find(|object| object.name == *ship).map(|object| object.value);
            let both = |blow, ship: &Pose| {
                [slap(blow, ship, now, &origin), pour(blow, wind.as_dvec2(), ship, now, &origin)].into_iter().flatten()
            };
            blows.iter().filter_map(|blow| Some(both(blow, ship.as_ref()?))).flatten().collect::<Vec<_>>()
        }))
        .chain(tossed.0.values().flatten().filter(|_| !off.0).filter_map(|at| toss(at, now, &origin)))
        .chain(spouts.0.iter().filter(|_| !off.0).map(|spout| drain(spout, now, &origin)))
        .collect();
    let looks = |size: f32, place: Vec3| size / place.distance(eye.translation).max(1.0);
    // A stream from a hole has no beginning.
    // What comes over a rail is under way before it is there.
    let begun = |s: &Strike| s.ago + if s.pours > 0.0 { s.push.x } else { 0.0 };
    let shows = |s: &Strike| looks(s.size, s.place) * if s.pours < 0.0 { 1.0 } else { arrives(begun(s)) };
    thrown.sort_by(|a, b| shows(b).total_cmp(&shows(a)));
    let room = room_for(&thrown.iter().map(shows).collect::<Vec<_>>(), STRIKES);
    thrown.truncate(STRIKES);
    for (strike, much) in thrown.iter_mut().zip(room) {
        strike.much = much;
        // A splash that fills a small part of the picture needs few cards.
        let fills = 5.0 * looks(strike.height + strike.half + strike.size, strike.place);
        // A stream has few already.
        let fewer = if strike.pours < 0.0 { 1.0 } else { fills.clamp(0.12, 1.0) };
        strike.share *= fewer;
        strike.grows = fewer.sqrt().recip();
    }
    let low = look.is_some_and(|look| look.quality == Quality::Low);
    if low {
        thrown.iter_mut().for_each(|strike| strike.share *= 0.4);
    }
    for (slot, mut place, mut bounds, mut visibility) in &mut drops {
        let strike = thrown.get(slot.0);
        visibility.set_if_neq(if strike.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        if let Some(strike) = strike {
            place.translation = strike.place;
            let (wide, high) = reach(strike, wind);
            *bounds = Aabb::from_min_max(
                Vec3::new(-wide, (strike.pours - 1.0).min(-4.0), -wide),
                Vec3::new(wide, high, wide),
            );
        }
    }
    if !thrown.is_empty() {
        for (_, material) in materials.iter_mut() {
            material.thrown.air = *haze;
            let mut hulls = prepared.hulls_now(&frame.0, &origin);
            hulls.sort_by(|a, b| {
                let away = |hull: &HullTerm| hull.place().distance(eye.translation);
                away(a).total_cmp(&away(b))
            });
            hulls.truncate(MAX_HULLS);
            material.thrown.hull_count = hulls.len() as u32;
            material.thrown.hulls = std::array::from_fn(|i| hulls.get(i).copied().unwrap_or_default());
            material.thrown.whole = whole.0.into();
            material.thrown.strikes = std::array::from_fn(|i| thrown.get(i).copied().unwrap_or_default());
        }
    }
    let struck = blows.0.iter().flat_map(|(_, blows)| blows).filter(|_| !off.0);
    let mut left: Vec<(Mark, f64)> = recent()
        .filter_map(|at| Some((mark(at, now, &origin)?, at.time)))
        .chain(struck.filter_map(|blow| Some((slap_mark(blow, now, &origin)?, blow.time))))
        .collect();
    let plain = |m: &Mark| {
        let place = Vec3::new(m.place.x, to_render(DVec3::ZERO, &origin).y, m.place.y);
        looks(m.size * m.much * (1.0 - m.ago / m.life), place) * arrives(m.ago)
    };
    left.sort_by(|a, b| plain(&b.0).total_cmp(&plain(&a.0)));
    // Every pixel of the sea looks at each of them.
    let most = if low { MARKS / 3 } else { MARKS };
    let room = room_for(&left.iter().map(|(mark, _)| plain(mark)).collect::<Vec<_>>(), most);
    left.truncate(most);
    for ((mark, time), much) in left.iter_mut().zip(room) {
        mark.much *= much;
        mark.place = at_rest(&prepared.swell, origin.0, *time, mark.place);
    }
    *marks =
        Marks(std::array::from_fn(|i| left.get(i).map_or_else(Mark::default, |(mark, _)| *mark)), left.len() as u32);
}

/// The picture of clusters, also for the spray in `spray.rs`.
pub const CLUSTERS: Handle<Image> = uuid_handle!("5b0b6f0e-3d1c-4a57-9c39-0a7f4d1be2c6");
/// Points along a side of the picture of clusters, which has 4 by 4 of them.
const PICTURE: usize = 1024;

/// Clusters of drops and threads of water. Each point holds the slopes of the water's skin, how thick it is and that
/// squared. The shader shows what is thicker than some limit. Six tiles are torn sheets and threads. The six after them
/// are the drops these break into: two as they hang in the air, and four, side by side, as fast ones look in a picture,
/// which is long. The last row is mist.
fn clusters() -> Image {
    const TILE: usize = PICTURE / 4;
    let mut thick = vec![0.0f32; PICTURE * PICTURE];
    let mut state = 0x9E37_79B9u32;
    let mut random = move || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        (state >> 8) as f32 / 16_777_216.0
    };
    for tile in 0..16 {
        let corner = UVec2::new(tile % 4, tile / 4).as_vec2() * TILE as f32;
        let (drops, fast, mist) = ((6..12).contains(&tile), matches!(tile, 6 | 7 | 10 | 11), tile >= 12);
        let count = if mist {
            26
        } else if drops {
            340
        } else {
            46
        };
        // Threads run up the picture, a little askew.
        let threads: Vec<Vec3> =
            (0..5).map(|_| Vec3::new(random() * 1.3 - 0.65, random() * 0.7 - 0.35, random())).collect();
        // Drops keep together where the water they come from was thick.
        let clumps: Vec<Vec3> = (0..6)
            .map(|_| (Vec2::from_angle(random() * std::f32::consts::TAU) * random().sqrt() * 0.6).extend(random()))
            .collect();
        for n in 0..count {
            let (at, long, wide, peak) = if mist {
                let (turn, out) = (random() * std::f32::consts::TAU, random().sqrt() * 0.5);
                (Vec2::from_angle(turn) * out, 0.42, 0.42, 0.11)
            } else if !drops && n % 3 != 0 {
                let thread = threads[n % threads.len()];
                let up = random() * 1.5 - 0.75;
                let at = Vec2::new(thread.x + thread.y * up + (random() - 0.5) * 0.08, up);
                let wide = 0.03 + 0.075 * random().powi(2);
                (at, wide * (1.4 + 2.6 * random()), wide, 0.35 + 0.75 * random())
            } else {
                // Many small ones and few large ones.
                let (turn, out) = (random() * std::f32::consts::TAU, random().powf(1.4));
                let clump = clumps[n * n % clumps.len()];
                let at = if n % 5 == 0 { Vec2::ZERO } else { clump.truncate() };
                let far = if n % 5 == 0 { 0.9 } else { 0.15 + 0.35 * clump.z };
                let wide = 0.011 + 0.034 * random().powi(7);
                let (long, peak) = (1.0 + 0.5 * random(), 0.9 + 1.3 * random());
                // The small ones slow down sooner, but are also drawn out more for their size.
                let (long, wide) =
                    if fast { (long * (1.3 + 3.5 * random().powi(2)), 0.65 * wide) } else { (long, wide) };
                // What tore off one thread falls as a string of drops.
                let at = if fast && n % 2 == 0 {
                    let thread = threads[n / 2 % threads.len()];
                    let up = random() * 1.6 - 0.8;
                    Vec2::new(1.2 * thread.x + thread.y * up + (random() - 0.5) * 0.14, up)
                } else {
                    at + Vec2::from_angle(turn) * out * far
                };
                (at, wide * long, wide, peak)
            };
            let lean = if drops { 0.0 } else { threads[n % threads.len()].y };
            // Fewer and thinner toward the edge, so that no card shows its outline.
            let edge = 1.0 - (at.length() / 0.95).powi(4);
            if edge <= 0.0 || at.abs().max_element() + long > 0.97 {
                continue;
            }
            let middle = corner + (at * 0.5 + 0.5) * TILE as f32;
            let reach = (long.max(wide) * TILE as f32 / 2.0).ceil() + 1.0;
            for y in (middle.y - reach) as usize..=(middle.y + reach) as usize {
                for x in (middle.x - reach) as usize..=(middle.x + reach) as usize {
                    let off = (Vec2::new(x as f32, y as f32) + 0.5 - middle) * 2.0 / TILE as f32;
                    let d = Vec2::new((off.x - lean * off.y) / wide, off.y / long).length_squared();
                    if d < 1.0 && x < PICTURE && y < PICTURE {
                        thick[y * PICTURE + x] += peak * edge * (1.0 - d) * (1.0 - d);
                    }
                }
            }
        }
    }
    thick.iter_mut().for_each(|h| *h = 1.0 - (-1.3 * *h).exp());
    let at = |x: usize, y: usize| thick[y.min(PICTURE - 1) * PICTURE + x.min(PICTURE - 1)];
    let mut level: Vec<Vec4> = (0..PICTURE * PICTURE)
        .map(|i| {
            let (x, y) = (i % PICTURE, i / PICTURE);
            // Round drops: the skin is steepest at their edge.
            let round = |h: f32| h.sqrt();
            let slope = Vec2::new(
                round(at(x.saturating_sub(1), y)) - round(at(x + 1, y)),
                round(at(x, y.saturating_sub(1))) - round(at(x, y + 1)),
            );
            let slope = (slope * 3.0).clamp_length_max(1.0) * 0.5 + 0.5;
            Vec4::new(slope.x, slope.y, at(x, y), at(x, y).powi(2))
        })
        .collect();
    let mut data = Vec::new();
    let mut side = PICTURE;
    // Not so small that the clusters run into each other.
    let levels = TILE.ilog2() - 1;
    for _ in 0..levels {
        data.extend(level.iter().flat_map(|p| p.to_array().map(|x| (x * 255.0).round() as u8)));
        side /= 2;
        level = (0..side * side)
            .map(|i| {
                let (x, y) = (i % side * 2, i / side * 2);
                let row = side * 2;
                (level[y * row + x] + level[y * row + x + 1] + level[(y + 1) * row + x] + level[(y + 1) * row + x + 1])
                    / 4.0
            })
            .collect();
    }
    let size = Extent3d { width: PICTURE as u32, height: PICTURE as u32, depth_or_array_layers: 1 };
    let mut image =
        Image::new_uninit(size, TextureDimension::D2, TextureFormat::Rgba8Unorm, RenderAssetUsages::RENDER_WORLD);
    image.texture_descriptor.mip_level_count = levels;
    image.data = Some(data);
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        ..default()
    });
    image
}

#[cfg(test)]
mod tests {
    use super::*;
    use eng_sim::{Lost, Splash};

    fn hit(energy: f64, radius: f64) -> Splashed {
        let (what, velocity) = (Lost::Projectile(0), DVec3::NEG_Y * 10.0);
        let splash = Splash { what, point: DVec3::X, velocity, water: DVec3::ZERO, radius, energy };
        Splashed { time: 5.0, splash }
    }

    #[test]
    fn a_harder_blow_throws_more_water_higher() {
        let origin = Origin::default();
        let [crate_, ball] = [hit(6e3, 0.45), hit(4e5, 0.08)].map(|at| strike(&at, 5.5, &origin).unwrap());
        assert!(ball.height > 3.0 * crate_.height && ball.share > crate_.share && ball.slender > crate_.slender);
        assert!((5.0..15.0).contains(&ball.height), "{ball:?}");
        assert!((0.6..3.0).contains(&crate_.height), "{crate_:?}");
        assert!(strike(&hit(0.1, 0.02), 5.5, &origin).is_none(), "a pebble's splash is too small to see");
        assert!(strike(&hit(4e5, 0.08), 30.0, &origin).is_none(), "all drops have fallen");
    }

    #[test]
    fn a_sea_over_the_rail_pours_by_how_deep_it_stood() {
        let ship = Pose { position: DVec3::new(0.0, 0.0, 20.0), rotation: DQuat::IDENTITY };
        let blow = |over: f64, velocity: DVec3| Blow {
            time: 10.0,
            place: DVec3::new(3.0, 2.0, -4.0),
            outward: DVec2::X,
            half: 1.0,
            force: 2.0,
            slams: 0.0,
            velocity,
            rail: if over > 0.0 { 0.0 } else { 1.5 },
            flares: 0.5,
            seed: 7.0,
            at: DVec2::new(3.0, -4.0),
            faces: DVec2::X,
            stood: 2.0,
            over,
            high: 1.0,
            brings: Default::default(),
        };
        let origin = Origin(DVec3::ZERO);
        let slow = DVec3::new(0.0, 1.0, 4.0);
        let pours = |over: f64, now: f64| pour(&blow(over, slow), DVec2::ZERO, &ship, now, &origin);
        assert_eq!(pours(0.0, 10.5), None, "it was thrown up outside");
        let (little, much) = (pours(0.1, 10.5).unwrap(), pours(0.8, 10.5).unwrap());
        assert!(much.pours > little.pours && much.size > little.size && much.share > little.share);
        assert_eq!(much.place, Vec3::new(3.5, 2.0, 16.0), "it stays with the ship, at the rail");
        assert_eq!((pours(0.8, 9.9), pours(0.8, 16.0)), (None, None));
        // What a hard hit throws up climbs to the rail first.
        let hard = Blow { force: 4.0, ..blow(0.0, DVec3::new(4.0, 12.0, 4.0)) };
        let hard = pour(&hard, DVec2::ZERO, &ship, 10.05, &origin).unwrap();
        assert!(hard.ago < 0.0 && hard.push.x > 0.0 && hard.place.y == 3.5, "{hard:?}");
    }

    #[test]
    fn any_source_can_throw_water_up() {
        let much = |fast: f64, much: f64| Toss {
            time: 10.0,
            place: DVec3::new(3.0, 0.2, -4.0),
            half: 2.0,
            outward: DVec2::new(0.0, 3.0),
            fast,
            velocity: DVec3::new(0.0, 1.0, 4.0),
            much,
            seed: 5000.0,
        };
        let origin = Origin(DVec3::X);
        let at = |t: Toss, now: f64| toss(&t, now, &origin);
        let (weak, hard) = (at(much(3.0, 1.0), 10.2).unwrap(), at(much(7.0, 1.0), 10.2).unwrap());
        assert!(hard.height > 4.0 * weak.height && hard.share > weak.share, "{weak:?} {hard:?}");
        assert!(at(much(7.0, 0.3), 10.2).unwrap().share < hard.share);
        assert_eq!((hard.place, hard.outward), (Vec3::new(2.0, 0.2, -4.0), Vec2::Y));
        assert_eq!((at(much(7.0, 1.0), 9.9), at(much(7.0, 0.0), 10.2)), (None, None));
        assert_eq!(at(much(30.0, 1.0), 10.1 + Tossed::LASTS), None);
    }

    #[test]
    fn hull_hits_leave_foam_by_how_hard_they_were() {
        let sea = include_str!("water.wesl");
        assert!(sea.contains(&format!("marks: array<Mark, {MARKS}>")));
        let left = |force: f64, now: f64| {
            let blow = Blow {
                time: 10.0,
                place: DVec3::new(3.0, 0.2, -4.0),
                outward: DVec2::X,
                half: 1.0,
                force,
                slams: 0.0,
                velocity: DVec3::ZERO,
                flares: 0.0,
                rail: 1.5,
                seed: 0.0,
                at: DVec2::new(3.0, -4.0),
                faces: DVec2::X,
                stood: 0.0,
                over: 0.0,
                high: 1.0,
                brings: Default::default(),
            };
            slap_mark(&blow, now, &Origin(DVec3::ZERO))
        };
        assert_eq!(left(0.6, 11.0), None, "it only laps");
        let (weak, hard) = (left(1.0, 11.0).unwrap(), left(2.0, 11.0).unwrap());
        assert!(hard.much > weak.much && hard.size > weak.size && hard.life > weak.life, "{weak:?} {hard:?}");
        assert_eq!(hard.place, Vec2::new(3.0, -4.0));
        assert_eq!((left(2.0, 9.9), left(2.0, 40.0)), (None, None));
    }

    #[test]
    fn what_there_is_no_room_for_has_faded_before() {
        assert_eq!(room_for(&[3.0, 1.0, 0.1], 3), [1.0; 3]);
        assert_eq!(room_for(&[], 3), [0.0; 0]);
        let faint = room_for(&[3.0, 1.2, 1.0, 1.0], 3);
        assert_eq!((faint[0], faint[2]), (1.0, 0.0));
        assert!((0.4..0.6).contains(&faint[1]), "{faint:?}");
    }

    #[test]
    fn drops_stay_within_their_bounds() {
        let wind = Vec2::new(15.0, 0.0);
        for (energy, radius) in [(6e3, 0.45), (4e5, 0.08), (2e6, 1.0)] {
            for ago in [0.3, 1.0, 2.0] {
                let Some(s) = strike(&hit(energy, radius), 5.0 + ago, &Origin::default()) else { continue };
                let (wide, high) = reach(&s, wind);
                // Faster than any, and as light as mist: straight up and then slanted most.
                let fastest = 1.15 * (2.0 * 9.81 * s.height).sqrt();
                let (age, slows) = (ago as f32, 0.32f32);
                for tilt in [0.0f32, 0.7] {
                    let come = slows * (1.0 - (-age / slows).exp());
                    let out = s.radius + 0.2 * s.size + s.push.length() * age + 0.6 * wind.x * (age - come);
                    let out = out + fastest * tilt.sin() * come;
                    assert!(out < wide, "{out} m of {wide} at {ago} s, {s:?}");
                    assert!(fastest * tilt.cos() * come < high);
                }
                assert!(s.height * 1.33 < high);
            }
        }
    }

    #[test]
    fn the_picture_of_clusters_has_drops_and_empty_edges() {
        let image = clusters();
        let data = image.data.unwrap();
        let thick = |x: usize, y: usize| data[(y * PICTURE + x) * 4 + 2];
        let tile = PICTURE / 4;
        for i in 0..PICTURE {
            for line in (0..4).map(|n| n * tile) {
                assert_eq!((thick(line, i), thick(i, line)), (0, 0), "clusters touch at {i}");
            }
        }
        let full = (0..PICTURE * PICTURE * 3 / 4).filter(|i| thick(i % PICTURE, i / PICTURE) > 60).count();
        let share = full as f32 / (PICTURE * PICTURE * 3 / 4) as f32;
        assert!((0.03..0.5).contains(&share), "{share} of the picture is water");
        // Mist too thin to see isn't drawn, and the shader has to know how thick it gets.
        let mist = (0..PICTURE * tile).map(|i| thick(i % PICTURE, i / PICTURE + 3 * tile)).max().unwrap();
        let mist = f32::from(mist) / 255.0;
        let known = include_str!("drops.wesl").split("const THICKEST: f32 = ").nth(1).unwrap();
        let known: f32 = known.split(';').next().unwrap().parse().unwrap();
        assert!((mist..mist + 0.05).contains(&known), "{mist}");
        // It cuts every card down to what is on it, and has to know how far that reaches.
        let numbers = |from: &str, to: &str| -> Vec<f32> {
            let text = include_str!("drops.wesl").split(from).nth(1).unwrap().split(to).next().unwrap();
            let number = |c: char| c.is_ascii_digit() || c == '.';
            text.split(|c| !number(c)).filter(|word| word.contains('.')).map(|word| word.parse().unwrap()).collect()
        };
        // How far from the middle of a tile it is thicker than `least`, as a part of half a card, which shows 0.98 of it.
        let reach = |n: usize, least: f32| {
            let there = (0..tile * tile)
                .map(|i| (i % tile, i / tile))
                .filter(|(x, y)| f32::from(thick(n % 4 * tile + x, n / 4 * tile + y)) / 255.0 >= least);
            let off = |i: usize| ((i as f32 + 0.5) * 2.0 / tile as f32 - 1.0).abs() / 0.98;
            there.fold(Vec2::ZERO, |most, (x, y)| most.max(Vec2::new(off(x), off(y))))
        };
        let table = numbers("const REACHES = array<vec2<f32>, 12>(", ");");
        assert_eq!(table.len(), 24);
        for (n, known) in table.chunks(2).enumerate() {
            let there = reach(n, 0.02);
            assert!(there.x <= known[0] && there.y <= known[1], "picture {n} reaches {there}");
        }
        let line = numbers("fn mist_reaches(least: f32) -> f32 {", "}");
        for (n, least) in (12..16).flat_map(|n| (1..16).map(move |i| (n, i as f32 * 0.05))) {
            assert!(reach(n, least).max_element() <= line[0] - line[1] * least.sqrt(), "mist {n} at {least}");
        }
    }
}
