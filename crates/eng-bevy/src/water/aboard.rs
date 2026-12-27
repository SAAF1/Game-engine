//! What thrown water wets on a ship, and how it dries again.
//!
//! For each of the nearest ships there is a small map in her own space, seen from above: how wet every square metre or
//! so of deck is. It follows from the blows and splashes of the last half minute, so the same moment always has the
//! same wet places. Any material can ask for "wetness at this place", see `aboard.wesl`.
//!
//! Ships with [`crate::surface`] materials show by themselves that they are wet, for longer. They are told with
//! [`MakeWet`] where water came down, and the film here only draws the water that runs over them.

use super::{
    Prepared,
    blows::{Blow, Blows},
    film::order,
    hulls::MAX_HULLS,
    splash::{NoSplashes, thrown_height},
    spouts::{self, Hole, Spouts},
};
use crate::{
    cinema::Air,
    look::{Look, Quality},
    play::{FASTEST, Splashed, TRAIL_STEP, TrailPoint, Trails},
    scene::{CurrentFrame, Origin, SceneCamera, SceneData, Thing, to_render},
    surface::{MakeWet, SurfaceMaterial},
};
use bevy::{
    asset::{AssetPath, RenderAssetUsages, embedded_asset, embedded_path, io::embedded::EmbeddedAssetRegistry},
    math::{DVec2, Vec3Swizzles},
    mesh::{PrimitiveTopology, VertexAttributeValues},
    platform::collections::{HashMap, HashSet},
    prelude::*,
    render::{
        render_resource::{AsBindGroup, ShaderType},
        storage::ShaderBuffer,
    },
    shader::ShaderRef,
};
use eng_assets::MaskMesh;
use eng_core::{DVec3, GRAVITY, Pose};

/// Squares of a map across a ship and along her. The same numbers are in the shader.
pub const ACROSS: usize = 8;
pub const ALONG: usize = 32;
const SQUARES: usize = ACROSS * ALONG;
/// Seconds until the wettest plank is dry. Blows are remembered as long.
pub const DRY: f64 = 34.0;
/// Seconds in which falling water spreads and soaks in.
const SOAKS: f64 = 0.4;
/// How much of the wind's speed drops take on while they fly.
const CARRIED: f64 = 0.5;
/// Seconds after which a sea that came aboard has run out through the scuppers.
const DRAINS: f64 = 14.0;
/// How soon planks and what stands on them slow running water down, for each second.
const DRAG: f64 = 1.3;

/// The map of one ship as the shader reads it. All zero if there is none.
type Rows = [[f32; 4]; 7 + SQUARES];

struct WetShip {
    ship_from_render: Mat4,
    low: Vec3,
    high: Vec3,
    /// Of the wettest square.
    wettest: f32,
    /// How fast water runs down her deck as she lies now, across and along, m/s.
    runs: Vec2,
    /// Of the simulation, seconds.
    time: f32,
    /// How wet from 0 to 1, how high the deck is there (what is under it stays dry), and how much water runs over it.
    squares: [[f32; 3]; SQUARES],
}

impl WetShip {
    fn rows(&self) -> Rows {
        let turned = self.ship_from_render.to_cols_array_2d();
        std::array::from_fn(|i| match i {
            0..4 => turned[i],
            // Not zero: this one is in use.
            4 => self.low.extend(1.0).into(),
            5 => self.high.extend(self.wettest).into(),
            6 => [self.runs.x, self.runs.y, self.time, 0.0],
            _ => {
                let [wet, deck, runs] = self.squares[i - 7];
                [wet, deck, runs, 0.0]
            }
        })
    }
}

fn buffer(ships: impl Iterator<Item = Rows>) -> ShaderBuffer {
    let mut all: Vec<[f32; 4]> = ships.flatten().collect();
    // Always the same size, so materials can go on using it.
    all.resize(MAX_HULLS * size_of::<Rows>() / size_of::<[f32; 4]>(), [0.0; 4]);
    ShaderBuffer::new(all, RenderAssetUsages::all())
}

/// The maps of the nearest ships, for materials.
#[derive(Resource, Clone)]
pub struct Wetted {
    pub buffer: Handle<ShaderBuffer>,
    /// How high the deck is, by the ship's name.
    floors: HashMap<String, Box<Floor>>,
    /// Where water runs out of them again, by the same names.
    holes: HashMap<String, Vec<Hole>>,
    /// The ships with something wet on them, and whether water still runs there.
    wet: Vec<(String, bool)>,
}

/// In each square the deck is looked for at a few places, or a gun or a gap between planks would count as the deck.
const PROBES: [[f32; 2]; 5] = [[0.5, 0.5], [0.2, 0.25], [0.8, 0.3], [0.25, 0.8], [0.75, 0.75]];
/// Higher than anything, where no deck was found.
const NO_FLOOR: f32 = 1.0e9;
type Floor = [[f32; PROBES.len()]; SQUARES];

impl Wetted {
    /// The part of `mesh` that is inside the ship `name`, above `water`: her deck and what stands on it, and rooms, which
    /// the shader leaves out. Also learns how high the deck is. `place` leads to the ship's own space.
    pub fn board(
        &mut self,
        name: &str,
        mesh: &Mesh,
        place: &Transform,
        mask: &MaskMesh,
        water: f32,
        [low, high]: [Vec3; 2],
    ) -> Option<Mesh> {
        let points = |kind| mesh.try_attribute(kind).ok().and_then(|a| a.as_float3());
        let (corners, normals) = (points(Mesh::ATTRIBUTE_POSITION)?, points(Mesh::ATTRIBUTE_NORMAL)?);
        if mesh.primitive_topology() != PrimitiveTopology::TriangleList {
            return None;
        }
        let deck = self.floors.entry(name.to_owned()).or_insert_with(|| Box::new([[f32::MIN; PROBES.len()]; SQUARES]));
        let square = Vec2::new((high.x - low.x) / ACROSS as f32, (high.z - low.z) / ALONG as f32);
        let mut wanted = Vec::new();
        for t in order(mesh, corners.len()).chunks_exact(3) {
            let at = [0, 1, 2].map(|i| place.transform_point(corners[t[i]].into()));
            let (least, most) = (at[0].min(at[1]).min(at[2]), at[0].max(at[1]).max(at[2]));
            let front = (place.rotation * Vec3::from(normals[t[0]])).normalize_or_zero();
            let ahead = (at[0] + at[1] + at[2]) / 3.0 + front * 0.12;
            // A rail, or a deck without one, lies on top of the inside.
            let on_board = || mask.contains(ahead) || front.y > 0.7 && mask.contains(ahead - Vec3::Y);
            if most.y < water || least.y > high.y + 1.0 || !on_board() {
                continue;
            }
            wanted.extend_from_slice(t);
            let flat = (at[1] - at[0]).cross(at[2] - at[0]);
            if front.y < 0.7 || flat.y == 0.0 {
                continue;
            }
            let first = ((least.xz() - low.xz()) / square).floor().max(Vec2::ZERO).as_uvec2();
            let last = ((most.xz() - low.xz()) / square).max(Vec2::ZERO).as_uvec2();
            for z in first.y..=last.y.min(ALONG as u32 - 1) {
                for x in first.x..=last.x.min(ACROSS as u32 - 1) {
                    for (probe, part) in PROBES.iter().enumerate() {
                        let p = low.xz() + (Vec2::new(x as f32, z as f32) + Vec2::from(*part)) * square;
                        let side = |a: Vec3, b: Vec3| (b - a).xz().perp_dot(p - a.xz());
                        let sides = [side(at[0], at[1]), side(at[1], at[2]), side(at[2], at[0])];
                        if sides.iter().all(|s| *s >= 0.0) || sides.iter().all(|s| *s <= 0.0) {
                            let y = at[0].y - ((p.x - at[0].x) * flat.x + (p.y - at[0].z) * flat.z) / flat.y;
                            let known = &mut deck[z as usize * ACROSS + x as usize][probe];
                            *known = known.max(y);
                        }
                    }
                }
            }
        }
        if wanted.is_empty() {
            return None;
        }
        // This may have been more of the deck.
        self.holes.remove(name);
        let pick = |all: &[[f32; 3]]| wanted.iter().map(|i| all[*i]).collect::<Vec<_>>();
        let mut part = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pick(corners))
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, pick(normals));
        // It says how thin a rope is. The film has to become as stout as the rope.
        if let Ok(VertexAttributeValues::Float32x2(thin)) = mesh.try_attribute(Mesh::ATTRIBUTE_UV_1) {
            part.insert_attribute(Mesh::ATTRIBUTE_UV_1, wanted.iter().map(|i| thin[*i]).collect::<Vec<_>>());
        }
        Some(part)
    }

    fn deck(&self, name: &str, square: usize) -> f32 {
        let Some(deck) = self.floors.get(name) else { return NO_FLOOR };
        let found = deck[square].iter().copied().filter(|y| *y > f32::MIN);
        found.reduce(f32::min).unwrap_or(NO_FLOOR)
    }

    /// How high the deck is at a place in her own space, or beside it if that is on or outside the rail.
    fn near(&self, name: &str, at: DVec2, [low, high]: [Vec3; 2]) -> Option<f64> {
        let (low, high) = (low.xz().as_dvec2(), high.xz().as_dvec2());
        let parts = DVec2::new(ACROSS as f64, ALONG as f64);
        let [x, z] = ((at - low) / (high - low) * parts).clamp(DVec2::ZERO, parts - 1.0).as_uvec2().to_array();
        let row =
            (0..ACROSS as u32).map(|other| (other.abs_diff(x), self.deck(name, (z * ACROSS as u32 + other) as usize)));
        row.filter(|(_, y)| *y < NO_FLOOR).min_by_key(|(off, _)| *off).map(|(_, y)| f64::from(y))
    }

    /// How high the deck is at one edge, in the same space as `width`. A rail may stand on the outermost square.
    fn edge(&self, name: &str, z: f64, side: f64, [low, high]: [Vec3; 2]) -> Option<f64> {
        let row = (z - f64::from(low.z)) / f64::from(high.z - low.z) * ALONG as f64;
        let row = row.clamp(0.0, ALONG as f64 - 1.0) as usize;
        let from_edge = (0..ACROSS).map(|x| if side > 0.0 { ACROSS - 1 - x } else { x });
        let decks = from_edge.map(|x| self.deck(name, row * ACROSS + x)).filter(|y| *y < NO_FLOOR);
        decks.take(2).reduce(f32::min).map(f64::from)
    }

    /// From where to where there is a deck, across the ship at `z`, both in her own space.
    fn width(&self, name: &str, z: f64, [low, high]: [Vec3; 2]) -> [f64; 2] {
        let (low, high) = (low.as_dvec3(), high.as_dvec3());
        let row = ((z - low.z) / (high.z - low.z) * ALONG as f64).clamp(0.0, ALONG as f64 - 1.0) as usize;
        let mut there = (0..ACROSS).filter(|x| self.deck(name, row * ACROSS + x) < NO_FLOOR);
        let edge = |x: usize| low.x + x as f64 / ACROSS as f64 * (high.x - low.x);
        match (there.next(), there.next_back()) {
            (Some(first), last) => [edge(first), edge(last.unwrap_or(first) + 1)],
            // Unknown: it may run as far as she is wide.
            _ => [low.x, high.x],
        }
    }
}

/// The film of water over one mesh on a ship's deck. Materials that ask `wetness_at` themselves don't need it.
#[derive(Component)]
pub struct OnBoard(pub String);

/// The pattern of foam that the sea has too, see `ripples::lace`.
#[derive(Resource)]
pub struct FoamPattern(pub Handle<Image>);

/// One for each ship.
#[derive(Resource, Default)]
pub struct WetFilms(HashMap<String, Handle<WetFilm>>);

impl WetFilms {
    pub fn get_or_add(
        &mut self,
        name: &str,
        films: &mut Assets<WetFilm>,
        wetted: &Wetted,
        foam: &FoamPattern,
    ) -> Handle<WetFilm> {
        let new = || WetFilm {
            terms: WetFilmTerms { ship_from_render: Mat4::IDENTITY, air: Air::default(), soaks: 1.0 },
            wet_ships: wetted.buffer.clone(),
            foam: foam.0.clone(),
        };
        self.0.entry(name.to_owned()).or_insert_with(|| films.add(new())).clone()
    }
}

#[derive(ShaderType, Clone, Debug)]
struct WetFilmTerms {
    ship_from_render: Mat4,
    air: Air,
    /// 0 where the surfaces themselves show that they are wet.
    soaks: f32,
}

#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub struct WetFilm {
    #[uniform(0)]
    terms: WetFilmTerms,
    #[texture(1)]
    #[sampler(2)]
    foam: Handle<Image>,
    #[storage(110, read_only)]
    wet_ships: Handle<ShaderBuffer>,
}

impl Material for WetFilm {
    fn vertex_shader() -> ShaderRef {
        // The same places as the surfaces it lies on.
        "embedded://eng_bevy/surface/vertex.wesl".into()
    }
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(AssetPath::from_path_buf(embedded_path!("aboard_film.wesl")).with_source("embedded"))
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }
    fn depth_bias(&self) -> f32 {
        // It lies exactly on the planks.
        1.0
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
}

/// Keeps the file that materials import from alive.
#[derive(Resource)]
struct Shared(#[allow(dead_code)] [Handle<Shader>; 2]);

/// The film lies on the ships' own surfaces, so it shares how `surface` places them. Water can be used without
/// `SurfacePlugin`, so it brings those files too: the same ones, under the same names.
const FROM_SURFACES: [(&str, &[u8]); 2] = [
    ("eng_bevy/surface/vertex.wesl", include_bytes!("../surface/vertex.wesl")),
    ("eng_bevy/surface/thin.wesl", include_bytes!("../surface/thin.wesl")),
];

pub fn build(app: &mut App) {
    embedded_asset!(app, "aboard.wesl");
    embedded_asset!(app, "aboard_film.wesl");
    let registry = app.world_mut().resource_mut::<EmbeddedAssetRegistry>();
    for (name, bytes) in FROM_SURFACES {
        registry.insert_asset(name.into(), name.as_ref(), bytes);
    }
    let wet = AssetPath::from_path_buf(embedded_path!("aboard.wesl")).with_source("embedded");
    let thin = AssetPath::from(FROM_SURFACES[1].0).with_source("embedded");
    let assets = app.world().resource::<AssetServer>();
    let shared = [assets.load(wet), assets.load(thin)];
    app.insert_resource(Shared(shared));
    app.add_plugins(MaterialPlugin::<WetFilm>::default()).init_resource::<Wetted>().init_resource::<WetFilms>();
}

/// Shows the film on ships that have something wet on deck, and only there.
pub fn show(
    wetted: Res<Wetted>,
    (own, frame, origin): (Res<WetFilms>, Res<CurrentFrame>, Res<Origin>),
    mut films: ResMut<Assets<WetFilm>>,
    air: Res<Air>,
    mut parts: Query<(&OnBoard, &ChildOf, &mut Visibility)>,
    surfaces: Query<(), With<MeshMaterial3d<SurfaceMaterial>>>,
) {
    if wetted.wet.is_empty() && !wetted.is_changed() {
        return;
    }
    let soaked: HashSet<String> =
        parts.iter().filter(|(_, on, _)| surfaces.contains(on.parent())).map(|(on, ..)| on.0.clone()).collect();
    for (on, _, mut visibility) in &mut parts {
        let wet = wetted.wet.iter().any(|(name, runs)| *name == on.0 && (*runs || !soaked.contains(name)));
        visibility.set_if_neq(if wet { Visibility::Inherited } else { Visibility::Hidden });
    }
    for (name, _) in &wetted.wet {
        let object = frame.0.objects.iter().find(|o| o.name == *name);
        let film = own.0.get(name).and_then(|film| films.get_mut(film));
        if let (Some(object), Some(mut film)) = (object, film) {
            film.terms = WetFilmTerms {
                ship_from_render: ship_from_render(&object.value, &origin),
                air: *air,
                soaks: if soaked.contains(name) { 0.0 } else { 1.0 },
            };
        }
    }
}

fn ship_from_render(pose: &Pose, origin: &Origin) -> Mat4 {
    let inverse = pose.rotation.inverse();
    Mat4::from_rotation_translation(inverse.as_quat(), (inverse * (origin.0 - pose.position)).as_vec3())
}

impl FromWorld for Wetted {
    fn from_world(world: &mut World) -> Self {
        let buffer = world.resource_mut::<Assets<ShaderBuffer>>().add(buffer(std::iter::empty()));
        Self { buffer, floors: HashMap::default(), holes: HashMap::default(), wet: Vec::new() }
    }
}

/// Water that came down on a ship, in her own space, seen from above.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Patch {
    middle: DVec2,
    half: DVec2,
    /// How wet its middle got, from 0 to 1.
    much: f64,
    ago: f64,
}

impl Patch {
    /// How wet its middle is now.
    fn left(&self) -> f64 {
        // Dry wood stays pale for a while after the last drop has gone, so it doesn't end at once.
        let left = (1.0 - self.ago / DRY).max(0.0).powf(1.3);
        self.much * left * (self.ago / SOAKS).clamp(0.0, 1.0)
    }

    /// The part of that which there is at `place`.
    fn covers(&self, place: DVec2) -> f64 {
        let off = ((place - self.middle) / self.half).length_squared();
        if off >= 1.3 * 1.3 {
            return 0.0;
        }
        let here = 1.0 - ((off.sqrt() - 0.6) / 0.7).clamp(0.0, 1.0);
        here * here * (3.0 - 2.0 * here)
    }
}

/// Seconds that water thrown `height` up stays above `rail`, and how much of it gets there.
fn above(height: f64, rail: f64) -> Option<(f64, f64)> {
    let higher = height - rail;
    (higher > 0.0).then(|| (2.0 * (2.0 * higher / GRAVITY).sqrt(), (higher / 1.5).min(0.9)))
}

/// Of a wave that hit her.
fn from_blow(blow: &Blow, wind: DVec2, now: f64) -> Option<Patch> {
    let (high, much) = if blow.over > 0.0 {
        // The sea itself comes over the rail.
        (1.0 + 2.0 * blow.over, 1.0)
    } else {
        above(blow.height(), blow.rail)?
    };
    let rises = (2.0 * blow.height() / GRAVITY).sqrt();
    let drifts = wind * CARRIED - DVec2::new(blow.velocity.x, blow.velocity.z);
    // Turned into the ship's space by comparing the two outward directions, which are the same one.
    let (there, here) = (blow.outward, blow.faces);
    let across = DVec2::new(-there.y, there.x);
    // Few drops get to the top. Most fall sooner, and nearer to the rail they came over.
    let flies = 0.6 * high;
    let (outwards, sideways) = (drifts.dot(there) * flies, drifts.dot(across) * flies);
    // Against the wind it only wets the rail.
    let inwards = (-outwards).max(0.0) + 0.5 + if blow.over > 0.0 { 2.0 } else { 0.0 };
    let along = DVec2::new(-here.y, here.x);
    let size = |v: DVec2| here.abs() * v.x + along.abs() * v.y;
    Some(Patch {
        middle: blow.at - here * inwards / 2.0 + along * sideways / 2.0,
        half: size(DVec2::new(inwards / 2.0 + 0.4, blow.half * 1.2 + sideways.abs() / 2.0)).max(DVec2::splat(0.7)),
        much,
        ago: now - blow.time - rises,
    })
}

/// Of something that fell into the sea beside her. `rail` is the least height that gets over.
fn from_splash(at: &Splashed, trail: &[TrailPoint], wind: DVec2, rail: f64, now: f64) -> Option<Patch> {
    let height = thrown_height(&at.splash);
    let (high, much) = above(height, rail)?;
    let ship = trail.iter().min_by(|a, b| (a.time - at.time).abs().total_cmp(&(b.time - at.time).abs()))?;
    if (ship.time - at.time).abs() > 2.0 * TRAIL_STEP {
        return None;
    }
    let drift = wind * CARRIED * high;
    let falls = at.splash.point + DVec3::new(drift.x, 0.0, drift.y);
    let place = ship.pose.rotation.inverse() * (falls - ship.pose.position);
    let rises = (2.0 * height / GRAVITY).sqrt();
    Some(Patch {
        middle: DVec2::new(place.x, place.z),
        // Most of the crown leans out by about as much as it is high.
        half: DVec2::splat(0.8 * height + drift.length() / 2.0),
        much: 0.9 * much,
        ago: now - at.time - 1.4 * rises,
    })
}

/// Water of a sea that came aboard, running over the deck of a ship. In her own space, seen from above.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Wash {
    middle: DVec2,
    half: DVec2,
    /// How much is there, from 0 to 1.
    much: f64,
    /// The planks it has run over, from corner to corner.
    been: [DVec2; 2],
    ago: f64,
}

/// Where water runs to on a deck that lies like this, and how fast in the end, m/s.
fn downhill(pose: &Pose) -> DVec2 {
    let up = pose.rotation.inverse() * DVec3::Y;
    -DVec2::new(up.x, up.z) * GRAVITY / DRAG
}

/// How a ship moves: her speed, and how she turns.
fn moves(trail: &[TrailPoint], pose: &Pose, now: f64) -> [DVec3; 2] {
    let Some(before) = trail.iter().rev().find(|point| point.time < now - 0.1) else { return [DVec3::ZERO; 2] };
    let seconds = now - before.time;
    let speed = (pose.position - before.pose.position) / seconds;
    if speed.length() > FASTEST {
        return [DVec3::ZERO; 2];
    }
    let turned = pose.rotation * before.pose.rotation.inverse();
    let turned = if turned.w < 0.0 { -turned } else { turned };
    [speed, turned.to_scaled_axis() / seconds]
}

impl Wash {
    /// `trail` says how she rolled since. `width` says from where to where the deck goes at some place along her.
    fn from_blow(
        blow: &Blow,
        wind: DVec2,
        trail: &[TrailPoint],
        width: impl Fn(f64) -> [f64; 2],
        now: f64,
    ) -> Option<Self> {
        // It has to fall on board first.
        let (start, landed, thrown_in, deep) = if blow.over > 0.0 {
            (blow.time + SOAKS, blow.at - blow.faces * 1.2, 2.5, (0.6 + blow.over).min(1.4))
        } else {
            // Spray that only just gets over wets the planks. It takes more of it to run.
            let patch = from_blow(blow, wind, now)?;
            let inwards = 2.0 * (blow.at - patch.middle).dot(blow.faces);
            let deep =
                ((blow.height() - blow.rail - 1.0) / 4.0).clamp(0.0, 1.0) * ((inwards - 0.5) / 2.0).clamp(0.0, 1.0);
            let falls = (2.0 * blow.height() / GRAVITY).sqrt();
            (blow.time + 2.0 * falls, patch.middle, 1.0, deep)
        };
        let ago = now - start;
        if deep < 0.1 || !(0.0..DRAINS).contains(&ago) {
            return None;
        }
        let spreads = 1.0 - (-ago / 2.0).exp();
        let first = DVec2::new(1.2, 1.2) + blow.faces.yx().abs() * blow.half * 0.6;
        let half = first + DVec2::new(0.8, 2.2) * spreads;
        let mut middle = landed;
        let mut speed = -blow.faces * thrown_in;
        let mut been = [middle, middle];
        // Each step uses the pose at its beginning, so what has happened never changes when a new point is there.
        let first_used = trail.iter().rposition(|point| point.time <= start).unwrap_or(0);
        let points: Vec<&TrailPoint> = trail[first_used..].iter().filter(|point| point.time <= now).collect();
        for (i, point) in points.iter().enumerate() {
            let (from, to) = (point.time.max(start), points.get(i + 1).map_or(now, |next| next.time));
            let (seconds, target) = (to - from, downhill(&point.pose));
            let left = (-DRAG * seconds).exp();
            let wanted = middle + target * seconds + (speed - target) * (1.0 - left) / DRAG;
            speed = target + (speed - target) * left;
            let [low, high] = width(wanted.y);
            // Against the rail it stands higher, and stays within it.
            let inside = 0.4f64.min((high - low) / 2.0);
            middle = DVec2::new(wanted.x.clamp(low + inside, high - inside), wanted.y);
            if middle.x != wanted.x {
                speed.x = 0.0;
            }
            been = [been[0].min(middle), been[1].max(middle)];
        }
        let left = 1.0 - ago / DRAINS;
        let thin = first.x * first.y / (half.x * half.y);
        Some(Self {
            middle,
            half,
            much: deep * thin.sqrt() * left * left * (ago / 0.3).min(1.0),
            been: [been[0] - half * 0.7, been[1] + half * 0.7],
            ago,
        })
    }

    fn at(&self, place: DVec2) -> f64 {
        let here = 1.0 - ((place - self.middle) / self.half).length().min(1.0);
        self.much * here * (2.0 - here)
    }

    /// The planks it leaves wet.
    fn leaves(&self) -> Patch {
        let [low, high] = self.been;
        Patch { middle: (low + high) / 2.0, half: (high - low) / 2.0, much: 0.8, ago: self.ago }
    }
}

/// Seconds after which water that still runs wets what it has reached since.
const AGAIN: f64 = 3.0;
/// Metres from the eye beyond which nobody sees how wet a deck is.
const SEEN: f32 = 150.0;

/// The round places that cover what came down after `since`, each with its radius and how wet it is. `every` is how often
/// a patch that goes on growing counts again.
fn places(patch: &Patch, now: f64, since: f64, every: f64) -> impl Iterator<Item = (DVec2, f64, f64)> + use<> {
    let landed = now - patch.ago + SOAKS;
    let count = |time: f64| if time < landed { -1.0 } else { ((time - landed) / every).floor() };
    let lands = patch.much > 0.15 && count(now) > count(since);
    let (long, wide) = (patch.half.max_element(), patch.half.min_element().max(0.5));
    let many = if lands { (long / wide).round().clamp(1.0, 3.0) as usize } else { 0 };
    let along = if patch.half.x > patch.half.y { DVec2::X } else { DVec2::Y };
    let (middle, much) = (patch.middle, patch.much.min(1.0));
    (0..many).map(move |i| {
        let off = (i as f64 + 0.5) / many as f64 * 2.0 - 1.0;
        (middle + along * off * long, 1.3 * wide.max(long / many as f64), much)
    })
}

/// The middle of square `i`.
fn square(i: usize, low: Vec3, high: Vec3) -> DVec2 {
    let part =
        DVec2::new((i % ACROSS) as f64 + 0.5, (i / ACROSS) as f64 + 0.5) / DVec2::new(ACROSS as f64, ALONG as f64);
    let (low, high) = (low.as_dvec3(), high.as_dvec3());
    DVec2::new(low.x, low.z) + part * DVec2::new(high.x - low.x, high.z - low.z)
}

/// How wet every square is.
fn map(patches: &[Patch], low: Vec3, high: Vec3) -> [f32; SQUARES] {
    // Two half wet patches make a wetter one, but never more than wet.
    let mut dry = [1.0; SQUARES];
    for (patch, left) in patches.iter().map(|patch| (patch, patch.left())).filter(|(_, left)| *left > 0.0) {
        for (i, dry) in dry.iter_mut().enumerate() {
            *dry *= 1.0 - left * patch.covers(square(i, low, high));
        }
    }
    dry.map(|dry| (1.0 - dry) as f32)
}

#[allow(clippy::too_many_arguments)]
pub fn wet(
    prepared: Res<Prepared>,
    data: Res<SceneData>,
    (frame, origin, trails): (Res<CurrentFrame>, Res<Origin>, Res<Trails>),
    (blows, off, mut spouts, look): (Res<Blows>, Res<NoSplashes>, ResMut<Spouts>, Option<Res<Look>>),
    camera: Query<&Transform, With<SceneCamera>>,
    mut wetted: ResMut<Wetted>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
    mut had: Local<bool>,
    things: Query<(Entity, &Thing)>,
    (tells, mut last): (Option<ResMut<Messages<MakeWet>>>, Local<Option<f64>>),
) {
    let Ok(eye) = camera.single() else { return };
    let now = frame.0.time;
    // After a jump, all that came down in the last half minute.
    let since = last.replace(now).filter(|last| *last <= now).unwrap_or(f64::MIN).max(now - DRY);
    let mut news = Vec::new();
    let wind = data.sea.as_ref().and_then(|sea| sea.wind.as_ref()).map_or(DVec2::ZERO, |wind| {
        let (sin, cos) = wind.heading_deg.to_radians().sin_cos();
        DVec2::new(sin, -cos) * wind.wind_speed_10m
    });
    let mut ships: Vec<(&str, WetShip)> = Vec::new();
    let mut runs_out = Vec::new();
    let pose = |name: &String| Some(frame.0.objects.iter().find(|o| o.name == *name)?.value);
    let mut nearest: Vec<_> = (prepared.floating.iter())
        .filter(|(name, _)| !off.0 && prepared.masks.contains_key(name))
        .filter_map(|(name, corners)| Some((name, corners, pose(name)?)))
        .map(|(name, corners, pose)| (to_render(pose.position, &origin).distance(eye.translation), name, corners, pose))
        .collect();
    nearest.sort_by(|a, b| a.0.total_cmp(&b.0));
    nearest.truncate(MAX_HULLS);
    // Nothing is drawn on deck then. Surfaces that show by themselves that they are wet cost the same anyway.
    let low_quality = look.is_some_and(|look| look.quality == Quality::Low);
    for (far, name, [low, high], pose) in nearest {
        let trail: Vec<TrailPoint> = trails.0.get(name).map(|t| t.iter().copied().collect()).unwrap_or_default();
        let struck = blows.0.iter().filter(|(ship, _)| ship == name).flat_map(|(_, blows)| blows);
        let reach = f64::from((*high - *low).length());
        let beside =
            (trails.1.iter()).filter(|at| at.time <= now && at.splash.point.distance(pose.position) < 2.0 * reach);
        // From the water to the lowest part of the rail.
        let rail = prepared.sides.get(name).map_or(1.0, |sides| f64::from(high.y) - sides[0].y) * 0.8;
        let mut patches: Vec<Patch> = struck.filter_map(|blow| from_blow(blow, wind, now)).collect();
        patches.extend(beside.filter_map(|at| from_splash(at, &trail, wind, rail, now)));
        let width = |z: f64| wetted.width(name, z, [*low, *high]);
        let struck = blows.0.iter().filter(|(ship, _)| ship == name).flat_map(|(_, blows)| blows);
        let washes: Vec<Wash> = struck.filter_map(|blow| Wash::from_blow(blow, wind, &trail, width, now)).collect();
        let landed = patches.len();
        patches.extend(washes.iter().map(Wash::leaves));
        let near = far < SEEN;
        let ship = things.iter().find(|(_, thing)| matches!(thing, Thing::Object(on) if on == name));
        if let (Some((on, _)), true, true) = (ship, near, tells.is_some()) {
            for (i, patch) in patches.iter().enumerate() {
                let every = if i < landed { f64::INFINITY } else { AGAIN };
                for (at, radius, amount) in places(patch, now, since, every) {
                    let Some(deck) = wetted.near(name, at, [*low, *high]) else { continue };
                    let at = to_render(pose.point_to_world(DVec3::new(at.x, deck, at.y)), &origin);
                    news.push(MakeWet { on, at, radius: radius as f32, amount: amount as f32 });
                }
            }
        }
        patches.retain(|patch| (0.0..DRY).contains(&patch.ago));
        if patches.is_empty() {
            continue;
        }
        if !washes.is_empty() {
            let corners = [*low, *high];
            if !wetted.holes.contains_key(name) {
                let water = prepared.sides.get(name).map_or(0.0, |sides| sides[0].y);
                let floor = |z, side| wetted.edge(name, z, side, corners);
                let holes = spouts::holes(&prepared.masks[name], *low, *high, water, floor);
                wetted.holes.insert(name.clone(), holes);
            }
            let moves = moves(&trail, &pose, now);
            runs_out.extend(wetted.holes[name].iter().filter_map(|hole| {
                let beside = DVec2::new(hole.at.x - 0.6 * hole.side, hole.at.z);
                let stands = (1.8 * washes.iter().map(|wash| wash.at(beside)).sum::<f64>()).min(1.0);
                spouts::spout(hole, &pose, moves, stands, downhill(&pose), &*prepared.ocean, now)
            }));
        }
        if low_quality {
            continue;
        }
        let wetness = map(&patches, *low, *high);
        let wettest = wetness.iter().copied().fold(0.0, f32::max);
        if wettest <= 0.004 {
            continue;
        }
        ships.push((
            name,
            WetShip {
                ship_from_render: ship_from_render(&pose, &origin),
                low: *low,
                high: *high,
                wettest,
                runs: downhill(&pose).as_vec2(),
                time: now.rem_euclid(3600.0) as f32,
                squares: std::array::from_fn(|i| {
                    let place = square(i, *low, *high);
                    // Two seas that meet stand higher, but there is an end to it.
                    let runs = washes.iter().map(|wash| wash.at(place)).sum::<f64>().min(1.0);
                    [wetness[i], wetted.deck(name, i), runs as f32]
                }),
            },
        ));
    }
    if let Some(mut tells) = tells {
        tells.write_batch(news);
    }
    if !(runs_out.is_empty() && spouts.0.is_empty()) {
        spouts.0 = runs_out;
    }
    let any = !ships.is_empty();
    // Dry ships cost nothing, not even the way to the graphics card.
    if (any || *had)
        && let Some(mut maps) = buffers.get_mut(&wetted.buffer)
    {
        *maps = buffer(ships.iter().map(|(_, ship)| ship.rows()));
    }
    *had = any;
    let runs = |ship: &WetShip| ship.squares.iter().any(|[.., runs]| *runs > 0.004);
    let wet: Vec<_> = ships.iter().map(|(name, ship)| ((*name).to_owned(), runs(ship))).collect();
    if wetted.wet != wet {
        wetted.wet = wet;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eng_core::DQuat;
    use eng_sim::{Lost, Splash};

    const LOW: Vec3 = Vec3::new(-3.0, -2.0, -12.0);
    const HIGH: Vec3 = Vec3::new(3.0, 2.0, 12.0);

    /// A wave against starboard of a ship that is turned by a quarter, so starboard looks along z in the world.
    fn blow(force: f64) -> Blow {
        Blow {
            time: 10.0,
            place: DVec3::ZERO,
            outward: DVec2::Y,
            half: 1.0,
            force,
            slams: 0.0,
            velocity: DVec3::ZERO,
            rail: 1.5,
            seed: 0.0,
            at: DVec2::new(3.0, -4.0),
            faces: DVec2::X,
            stood: 0.0,
            over: 0.0,
        }
    }

    fn sum(map: &[f32; SQUARES], wanted: impl Fn(usize, usize) -> bool) -> f32 {
        (0..SQUARES).filter(|i| wanted(i % ACROSS, i / ACROSS)).map(|i| map[i]).sum()
    }

    #[test]
    fn a_hard_wave_wets_the_deck_behind_the_rail_and_a_gentle_one_does_not() {
        let onto_her = DVec2::new(0.0, -10.0);
        assert_eq!(from_blow(&blow(0.7), onto_her, 12.0), None);
        let patch = from_blow(&blow(2.0), onto_her, 13.0).unwrap();
        let wet = map(&[patch], LOW, HIGH);
        let (starboard, port) = (sum(&wet, |x, _| x >= ACROSS / 2), sum(&wet, |x, _| x < ACROSS / 2));
        assert!(starboard > 1.0 && starboard > port, "{starboard} {port}");
        // It struck ahead of the middle, 4 of 24 metres.
        assert!(sum(&wet, |_, z| z < ALONG / 2) > sum(&wet, |_, z| z >= ALONG / 2));
        // The wind takes the drops away from her on the other side.
        let away = map(&[from_blow(&blow(2.0), -onto_her, 13.0).unwrap()], LOW, HIGH);
        assert!(sum(&away, |_, _| true) < 0.5 * sum(&wet, |_, _| true));
    }

    #[test]
    fn a_wet_deck_dries_slowly_and_at_last_completely() {
        let wetness = |now: f64| {
            let patch = from_blow(&blow(2.0), DVec2::new(0.0, -10.0), now).unwrap();
            sum(&map(&[patch], LOW, HIGH), |_, _| true)
        };
        assert_eq!(wetness(10.5), 0.0, "still in the air");
        let seconds: Vec<f32> = (12..52).map(|now| wetness(f64::from(now))).collect();
        assert!(seconds[0] > 1.0);
        assert!(seconds.windows(2).all(|two| two[1] <= two[0]), "{seconds:?}");
        assert!(seconds[8] > 0.5 * seconds[0]);
        assert_eq!(*seconds.last().unwrap(), 0.0);
    }

    #[test]
    fn a_sea_that_came_aboard_runs_to_the_low_side_and_drains() {
        // She leans to starboard, or to port. Water comes over the starboard rail.
        let wash = |lean: f64, now: f64| {
            let pose = Pose { rotation: DQuat::from_rotation_z(-lean), ..Pose::IDENTITY };
            let trail: Vec<_> =
                (0..80).map(|i| TrailPoint { time: 8.0 + 0.5 * f64::from(i), pose, sailed: 0.0 }).collect();
            Wash::from_blow(&Blow { over: 0.5, ..blow(2.0) }, DVec2::ZERO, &trail, |_| [-3.0, 3.0], now)
        };
        assert_eq!((wash(0.2, 10.1), wash(0.2, 30.0)), (None, None), "still falling, and gone");
        let (starboard, port) = (wash(0.2, 14.0).unwrap(), wash(-0.2, 14.0).unwrap());
        assert!(starboard.middle.x > 2.0 && port.middle.x < -2.0, "{starboard:?} {port:?}");
        assert!([starboard, port].iter().all(|wash| wash.middle.x.abs() < 3.0), "the rail holds it");
        assert_eq!(starboard.middle.y, -4.0);
        assert!(port.leaves().left() * port.leaves().covers(DVec2::new(0.0, -4.0)) > 0.3, "it ran over the middle");
        // It never jumps, at new trail points either.
        let all: Vec<Wash> = (0..1200).filter_map(|i| wash(-0.2, 10.41 + 0.01 * f64::from(i))).collect();
        assert!(all.windows(2).all(|two| two[0].middle.distance(two[1].middle) < 0.04));
        assert!(all.last().unwrap().much < 0.1);
    }

    #[test]
    fn much_spray_runs_over_the_deck_and_a_little_only_wets_it() {
        let trail = [TrailPoint { time: 9.9, pose: Pose::IDENTITY, sailed: 0.0 }];
        let onto_her = DVec2::new(0.0, -15.0);
        let wash = |force: f64, wind: DVec2| Wash::from_blow(&blow(force), wind, &trail, |_| [-3.0, 3.0], 13.0);
        // Thrown 5 m high, of which the rail takes 1.5 m.
        let hard = 2.4;
        assert!((4.5..5.5).contains(&blow(hard).height()));
        assert!(wash(hard, onto_her).unwrap().much > 0.1);
        assert_eq!(wash(1.0, onto_her), None);
        assert_eq!(wash(hard, -onto_her), None, "the wind took it away");
    }

    #[test]
    fn each_patch_tells_the_surfaces_once_and_running_water_again() {
        let told = |every: f64, steps: usize| {
            let patch = Patch { middle: DVec2::new(1.0, -4.0), half: DVec2::new(1.0, 2.2), much: 0.8, ago: 0.0 };
            let passed = 10.0 / steps as f64;
            let all = (1..=steps).flat_map(|i| {
                let ago = i as f64 * passed;
                places(&Patch { ago, ..patch }, 50.0 + ago, 50.0 + ago - passed, every).collect::<Vec<_>>()
            });
            all.collect::<Vec<_>>()
        };
        let once = told(f64::INFINITY, 600);
        assert_eq!(once.len(), 2, "two round places cover a long one");
        assert!(once.iter().all(|(at, radius, _)| at.x == 1.0 && at.distance(DVec2::new(1.0, -4.0)) < *radius));
        assert_eq!(told(f64::INFINITY, 1), once, "a jump in time tells the same");
        assert_eq!(told(AGAIN, 600).len(), 2 * 4);
        let little = Patch { middle: DVec2::ZERO, half: DVec2::ONE, much: 0.1, ago: 1.0 };
        assert_eq!(places(&little, 50.0, 40.0, AGAIN).count(), 0);
    }

    #[test]
    fn a_cannonball_beside_her_wets_her_and_one_far_off_does_not() {
        let trail = [TrailPoint { time: 9.9, pose: Pose::IDENTITY, sailed: 0.0 }];
        let at = |x: f64| {
            let point = DVec3::new(x, 0.0, 0.0);
            let splash = Splash {
                what: Lost::Projectile(1),
                point,
                velocity: DVec3::new(0.0, -60.0, 0.0),
                water: DVec3::ZERO,
                energy: 26_000.0,
                radius: 0.08,
            };
            let patch = from_splash(&Splashed { time: 10.0, splash }, &trail, DVec2::ZERO, 1.5, 13.0);
            sum(&map(&[patch.unwrap()], LOW, HIGH), |_, _| true)
        };
        assert!(at(4.0) > 1.0);
        assert_eq!(at(40.0), 0.0);
    }

    #[test]
    fn the_deck_is_found_above_the_rooms_below_it() {
        let floor = |y: f32| {
            let [a, b, c, d] = [[-3.0, -12.0], [3.0, -12.0], [3.0, 12.0], [-3.0, 12.0]].map(|[x, z]| [x, y, z]);
            [a, c, b, a, d, c]
        };
        let corners: Vec<_> = [floor(-1.0), floor(1.0)].concat();
        let up = vec![[0.0, 1.0, 0.0]; corners.len()];
        let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, corners)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, up);
        let mask = box_mask(LOW * 1.1, HIGH * 1.1);
        let mut wetted = Wetted {
            buffer: Handle::default(),
            floors: HashMap::default(),
            holes: HashMap::default(),
            wet: Vec::new(),
        };
        assert!(wetted.board("ship", &mesh, &Transform::IDENTITY, &mask, -1.5, [LOW, HIGH]).is_some());
        assert!((0..SQUARES).all(|square| (wetted.deck("ship", square) - 1.0).abs() < 1e-4));
        assert_eq!(wetted.deck("other", 0), NO_FLOOR);
    }

    fn box_mask(low: Vec3, high: Vec3) -> MaskMesh {
        let vertices = (0..8).map(|i| Vec3::select(BVec3::new(i & 1 > 0, i & 2 > 0, i & 4 > 0), high, low)).collect();
        let faces = [[0, 1, 3, 2], [4, 6, 7, 5], [0, 4, 5, 1], [2, 3, 7, 6], [0, 2, 6, 4], [1, 5, 7, 3]];
        let triangles = faces.iter().flat_map(|[a, b, c, d]| [[*a, *b, *c], [*a, *c, *d]]).collect();
        MaskMesh { vertices, triangles }
    }

    #[test]
    fn the_shader_reads_the_same_layout() {
        let shader = include_str!("aboard.wesl");
        assert!(
            shader.contains(&format!("ACROSS: u32 = {ACROSS}u")) && shader.contains(&format!("ALONG: u32 = {ALONG}u"))
        );
        assert!(shader.contains(&format!("array<vec4<f32>, {SQUARES}>")));
        assert!(shader.contains(&format!("array<WetShip, {MAX_HULLS}>")));
        let squares = std::array::from_fn(|i| [i as f32, -(i as f32), 0.5]);
        let (runs, time) = (Vec2::new(1.0, 2.0), 3.0);
        let ship =
            WetShip { ship_from_render: Mat4::IDENTITY, low: LOW, high: HIGH, wettest: 0.5, runs, time, squares };
        let rows = ship.rows();
        assert_eq!(rows[4], [-3.0, -2.0, -12.0, 1.0]);
        assert_eq!(rows[5], [3.0, 2.0, 12.0, 0.5]);
        assert_eq!((rows[6], rows[7]), ([1.0, 2.0, 3.0, 0.0], [0.0, 0.0, 0.5, 0.0]));
        assert_eq!(rows[262], [255.0, -255.0, 0.5, 0.0]);
    }
}
