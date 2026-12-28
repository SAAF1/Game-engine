//! What thrown water wets on a ship, and how it dries again.
//!
//! For each of the nearest ships there is a small map in her own space, seen from above: how wet each part of her deck
//! is. It follows from the blows and splashes of the last half minute and from where her loose water was, see `held.rs`, so
//! the same moment always has the same wet places. Any material can ask for "wetness at this place", see `aboard.wesl`.
//!
//! Ships with [`crate::surface`] materials show by themselves that they are wet, for longer. They are told with
//! [`MakeWet`] where water came down or ran, and need no film.

use super::{
    Prepared,
    blows::{Blow, Blows, CARRIED},
    film::order,
    floors::{Found, Shape},
    held::Damp,
    hulls::MAX_HULLS,
    splash::{NoSplashes, thrown_height},
    spouts::{self, Spouts},
};
use crate::{
    cinema::Air,
    look::{Look, Quality},
    play::{FASTEST, Splashed, TRAIL_STEP, TrailPoint, Trails},
    scene::{CurrentFrame, Origin, SceneCamera, SceneData, Thing, to_render},
    surface::noise::LUMPS,
    surface::{MakeWet, SurfaceMaterial},
};
use bevy::{
    asset::{AssetPath, RenderAssetUsages, embedded_asset, embedded_path, io::embedded::EmbeddedAssetRegistry},
    math::{DVec2, Vec3Swizzles},
    mesh::{PrimitiveTopology, VertexAttributeValues},
    platform::collections::HashMap,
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
pub const ACROSS: usize = 16;
pub const ALONG: usize = 64;
pub const SQUARES: usize = ACROSS * ALONG;
/// Seconds until the wettest plank is dry. Blows are remembered as long.
pub const DRY: f64 = 34.0;
/// Seconds in which falling water spreads and soaks in.
const SOAKS: f64 = 0.4;
/// The map of one ship as the shader reads it. All zero if there is none.
type Rows = [[f32; 4]; 6 + SQUARES / 2];

struct WetShip {
    ship_from_render: Mat4,
    low: Vec3,
    high: Vec3,
    /// Of the wettest square.
    wettest: f32,
    /// How wet it is and how high the deck is there: what is under it stays dry.
    squares: Box<[[f32; 2]; SQUARES]>,
}

/// Two parts from 0 to 1 in one number that has room for both exactly. The shader takes them apart.
fn pack(a: f32, b: f32) -> f32 {
    let steps = |part: f32| (part.clamp(0.0, 1.0) * 4095.0).round();
    steps(a) + 4096.0 * steps(b)
}

/// The same for a speed. The shader knows the largest, m/s.
pub fn pack_speed(speed: Vec2) -> f32 {
    pack(speed.x / 8.0 + 0.5, speed.y / 8.0 + 0.5)
}

impl WetShip {
    fn rows(&self) -> Rows {
        let turned = self.ship_from_render.to_cols_array_2d();
        std::array::from_fn(|i| match i {
            0..4 => turned[i],
            // Not zero: this one is in use.
            4 => self.low.extend(1.0).into(),
            5 => self.high.extend(self.wettest).into(),
            _ => {
                let [[a, b], [c, d]] = [0, 1].map(|next| self.squares[2 * (i - 6) + next]);
                [a, b, c, d]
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

/// The map of one ship that lies still between `low` and `high` and is dripping everywhere, or of none.
#[cfg(test)]
pub fn dripping(ship: Option<[Vec3; 2]>) -> ShaderBuffer {
    let squares = || Box::new([[1.0, 0.0]; SQUARES]);
    let turned = Mat4::IDENTITY;
    let ship =
        ship.map(|[low, high]| WetShip { ship_from_render: turned, low, high, wettest: 1.0, squares: squares() });
    buffer(ship.iter().map(WetShip::rows))
}

/// The maps of the nearest ships, for materials.
#[derive(Resource, Clone)]
pub struct Wetted {
    pub buffer: Handle<ShaderBuffer>,
    /// How high the deck is, by the ship's name.
    floors: HashMap<String, Box<Floor>>,
    /// What loose water runs over and where it runs out again: what was found so far, and what comes of it.
    found: HashMap<String, Found>,
    shapes: HashMap<String, Shape>,
    /// The ships on which the film shows something wet.
    wet: Vec<String>,
}

/// In each square the deck is looked for at a few places, or a gun or a gap between planks would count as the deck.
const PROBES: [[f32; 2]; 5] = [[0.5, 0.5], [0.2, 0.25], [0.8, 0.3], [0.25, 0.8], [0.75, 0.75]];
/// Higher than anything, where no deck was found.
pub const NO_FLOOR: f32 = 1.0e9;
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
        let found = self.found.entry(name.to_owned()).or_insert_with(|| Found::new(mask, [low, high], water));
        for t in order(mesh, corners.len()).chunks_exact(3) {
            let at = [0, 1, 2].map(|i| place.transform_point(corners[t[i]].into()));
            found.plank(at);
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
            if front.y.abs() < 0.5 {
                found.wall(at);
            }
            if front.y < 0.7 || flat.y == 0.0 {
                continue;
            }
            found.floor(at);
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
        self.shapes.remove(name);
        if wanted.is_empty() {
            return None;
        }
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

    /// What loose water runs over, once [`Wetted::board`] has seen a mesh of this ship.
    pub fn shape(&self, name: &str) -> Option<&Shape> {
        self.shapes.get(name)
    }

    /// Works out the shapes that aren't known yet, or not any more.
    pub fn shapes(&mut self, name: &str, mask: &MaskMesh, water: f64, sides: [Vec3; 2]) {
        if let (Some(found), false) = (self.found.get(name), self.shapes.contains_key(name)) {
            let holes = spouts::holes(mask, sides[0], sides[1], water, |z, side| self.edge(name, z, side, sides));
            self.shapes.insert(name.to_owned(), found.shape(mask, &holes));
        }
    }

    fn deck(&self, name: &str, square: usize) -> f32 {
        let Some(deck) = self.floors.get(name) else { return NO_FLOOR };
        let found = deck[square].iter().copied().filter(|y| *y > f32::MIN);
        found.reduce(f32::min).unwrap_or(NO_FLOOR)
    }

    /// How high the deck is at a place in her own space, or beside it if that is on or outside the rail.
    pub fn near(&self, name: &str, at: DVec2, [low, high]: [Vec3; 2]) -> Option<f64> {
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
        decks.take(ACROSS / 4).reduce(f32::min).map(f64::from)
    }
}

/// The film of water over one mesh on a ship's deck. Materials that ask `wetness_at` themselves don't need it.
#[derive(Component)]
pub struct OnBoard(pub String);

/// One for each ship.
#[derive(Resource, Default)]
pub struct WetFilms(HashMap<String, Handle<WetFilm>>);

impl WetFilms {
    pub fn get_or_add(&mut self, name: &str, films: &mut Assets<WetFilm>, wetted: &Wetted) -> Handle<WetFilm> {
        let new = || WetFilm {
            terms: WetFilmTerms { ship_from_render: Mat4::IDENTITY, air: Air::default() },
            wet_ships: wetted.buffer.clone(),
            lumps: LUMPS,
        };
        self.0.entry(name.to_owned()).or_insert_with(|| films.add(new())).clone()
    }
}

#[derive(ShaderType, Clone, Debug)]
struct WetFilmTerms {
    ship_from_render: Mat4,
    air: Air,
}

#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub struct WetFilm {
    #[uniform(0)]
    terms: WetFilmTerms,
    #[storage(110, read_only)]
    wet_ships: Handle<ShaderBuffer>,
    /// See `lumps.wesl`.
    #[texture(101, dimension = "3d")]
    #[sampler(102)]
    lumps: Handle<Image>,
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
    super::aboard_surface::build(app);
}

/// Shows the film on ships that have something wet on deck, and only there.
pub fn show(
    wetted: Res<Wetted>,
    (own, frame, origin): (Res<WetFilms>, Res<CurrentFrame>, Res<Origin>),
    mut films: ResMut<Assets<WetFilm>>,
    air: Res<Air>,
    mut parts: Query<(&OnBoard, &mut Visibility)>,
) {
    if wetted.wet.is_empty() && !wetted.is_changed() {
        return;
    }
    for (on, mut visibility) in &mut parts {
        visibility.set_if_neq(if wetted.wet.contains(&on.0) { Visibility::Inherited } else { Visibility::Hidden });
    }
    for name in &wetted.wet {
        let object = frame.0.objects.iter().find(|o| o.name == *name);
        let film = own.0.get(name).and_then(|film| films.get_mut(film));
        if let (Some(object), Some(mut film)) = (object, film) {
            film.terms = WetFilmTerms { ship_from_render: ship_from_render(&object.value, &origin), air: *air };
        }
    }
}

pub fn ship_from_render(pose: &Pose, origin: &Origin) -> Mat4 {
    let inverse = pose.rotation.inverse();
    Mat4::from_rotation_translation(inverse.as_quat(), (inverse * (origin.0 - pose.position)).as_vec3())
}

impl FromWorld for Wetted {
    fn from_world(world: &mut World) -> Self {
        let buffer = world.resource_mut::<Assets<ShaderBuffer>>().add(buffer(std::iter::empty()));
        Self {
            buffer,
            floors: HashMap::default(),
            found: HashMap::default(),
            shapes: HashMap::default(),
            wet: Vec::new(),
        }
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
    // What comes over the rail as a whole wets the planks as it runs. This is what flies further.
    let rises = if blow.over > 0.0 {
        blow.comes(wind).map_or(0.0, |comes| comes.flight + comes.lasts)
    } else {
        (2.0 * blow.height() / GRAVITY).sqrt()
    };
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

/// Seconds after which water that still runs wets what it has reached since.
const AGAIN: f64 = 3.0;
/// Surfaces are told at most this. Any more leaves puddles, even on a rail. Water that stands is drawn here.
const SOAKED: f64 = 0.55;
/// Metres from the eye beyond which nobody sees how wet a deck is.
const SEEN: f32 = 150.0;

/// The round places that cover what came down after `since`, each with its radius and how wet it is.
fn places(patch: &Patch, now: f64, since: f64) -> impl Iterator<Item = (DVec2, f64, f64)> + use<> {
    let landed = now - patch.ago + SOAKS;
    let lands = patch.much > 0.15 && since < landed && landed <= now;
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

/// Places in which a deck is looked after for running water: so many across, and so many along.
const BLOCKS: [usize; 2] = [2, 8];

/// Where water has been, as round places with their radius and how wet they are. Each is due every few seconds, not all
/// of them at once.
fn under(damp: &[f32], [low, high]: [Vec3; 2], now: f64, since: f64) -> Vec<(DVec2, f64, f64)> {
    let [wide, long] = [ACROSS / BLOCKS[0], ALONG / BLOCKS[1]];
    // After a jump also what has run off since.
    let least = if since > now - 2.0 * AGAIN { 0.9 } else { 0.3 };
    let blocks = (0..BLOCKS[1]).flat_map(|z| (0..BLOCKS[0]).map(move |x| [x, z]));
    let due = blocks.enumerate().filter(|(i, _)| {
        let first = *i as f64 / (BLOCKS[0] * BLOCKS[1]) as f64;
        (now / AGAIN - first).floor() * AGAIN + first * AGAIN > since
    });
    let found = due.filter_map(|(_, [x, z])| {
        let all = (0..long).flat_map(|dz| (0..wide).map(move |dx| (z * long + dz) * ACROSS + x * wide + dx));
        let wet: Vec<usize> = all.filter(|i| damp[*i] >= least).collect();
        if wet.len() < 3 {
            return None;
        }
        let count = wet.len() as f64;
        let middle = wet.iter().map(|i| square(*i, low, high)).sum::<DVec2>() / count;
        let part = (high - low).xz().as_dvec2() / DVec2::new(ACROSS as f64, ALONG as f64);
        let much = wet.iter().map(|i| f64::from(damp[*i])).sum::<f64>() / count;
        Some((middle, 1.2 * (count * part.x * part.y / std::f64::consts::PI).sqrt(), much))
    });
    found.collect()
}

/// How wet every square is.
fn map(patches: &[Patch], low: Vec3, high: Vec3) -> [f32; SQUARES] {
    // Two half wet patches make a wetter one, but never more than wet.
    let mut dry = [1.0; SQUARES];
    for (patch, left) in patches.iter().map(|patch| (patch, patch.left())).filter(|(_, left)| *left > 0.0) {
        // Most patches are far smaller than the ship.
        let (first, last) = (square(0, low, high), square(SQUARES - 1, low, high));
        let parts = DVec2::new(ACROSS as f64, ALONG as f64) - 1.0;
        let to = |at: DVec2| ((at - first) / (last - first) * parts).clamp(DVec2::ZERO, parts);
        let (from, to) =
            (to(patch.middle - 1.3 * patch.half).as_uvec2(), to(patch.middle + 1.3 * patch.half).ceil().as_uvec2());
        for z in from.y..=to.y {
            for i in (from.x..=to.x).map(|x| (z * ACROSS as u32 + x) as usize) {
                dry[i] *= 1.0 - left * patch.covers(square(i, low, high));
            }
        }
    }
    dry.map(|dry| (1.0 - dry) as f32)
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn wet(
    prepared: Res<Prepared>,
    data: Res<SceneData>,
    (frame, origin, trails): (Res<CurrentFrame>, Res<Origin>, Res<Trails>),
    (blows, damp, off): (Res<Blows>, Res<Damp>, Res<NoSplashes>),
    (mut spouts, look): (ResMut<Spouts>, Option<Res<Look>>),
    camera: Query<&Transform, With<SceneCamera>>,
    mut wetted: ResMut<Wetted>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
    mut had: Local<bool>,
    things: Query<(Entity, &Thing)>,
    (parts, surfaces): (Query<(&OnBoard, &ChildOf)>, Query<(), With<MeshMaterial3d<SurfaceMaterial>>>),
    (tells, mut last): (Option<ResMut<Messages<MakeWet>>>, Local<Option<f64>>),
) {
    let _time = crate::stats::time(9);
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
        let ran = damp.0.get(name);
        let ship = things.iter().find(|(_, thing)| matches!(thing, Thing::Object(on) if on == name));
        if let (Some((on, _)), true, true) = (ship, far < SEEN, tells.is_some()) {
            let ran = ran.into_iter().flat_map(|ran| under(&ran.wet, [*low, *high], now, since));
            for (at, radius, amount) in patches.iter().flat_map(|patch| places(patch, now, since)).chain(ran) {
                let Some(deck) = wetted.near(name, at, [*low, *high]) else { continue };
                let at = to_render(pose.point_to_world(DVec3::new(at.x, deck, at.y)), &origin);
                news.push(MakeWet { on, at, radius: radius as f32, amount: amount.min(SOAKED) as f32 });
            }
        }
        if let (Some(ran), Some(shape)) = (ran, wetted.shape(name))
            && ran.out.iter().any(|flow| *flow > 0.0)
        {
            let moves = moves(&trail, &pose, now);
            let holes = shape.holes.iter().zip(&ran.out);
            runs_out.extend(
                holes.filter_map(|(hole, flow)| spouts::spout(hole, &pose, moves, *flow, &*prepared.ocean, now)),
            );
        }
        // Surfaces that show by themselves that they are wet cost the same anyway.
        let soaked = || parts.iter().any(|(on, part)| on.0 == *name && surfaces.contains(part.parent()));
        patches.retain(|patch| (0.0..DRY).contains(&patch.ago));
        if low_quality || patches.is_empty() && ran.is_none() || soaked() {
            continue;
        }
        let mut wetness = map(&patches, *low, *high);
        if let Some(ran) = ran {
            wetness.iter_mut().zip(&ran.wet).for_each(|(wet, more)| *wet = 1.0 - (1.0 - *wet) * (1.0 - 0.85 * more));
        }
        let wettest = wetness.iter().copied().fold(0.0, f32::max);
        if wettest <= 0.004 {
            continue;
        }
        let squares = Box::new(std::array::from_fn(|i| [wetness[i], wetted.deck(name, i)]));
        let ship_from_render = ship_from_render(&pose, &origin);
        ships.push((name, WetShip { ship_from_render, low: *low, high: *high, wettest, squares }));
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
    let wet: Vec<String> = ships.iter().map(|(name, _)| (*name).to_owned()).collect();
    if wetted.wet != wet {
        wetted.wet = wet;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
            flares: 0.0,
            rail: 1.5,
            seed: 0.0,
            at: DVec2::new(3.0, -4.0),
            faces: DVec2::X,
            stood: 0.0,
            over: 0.0,
            high: 1.0,
            brings: Default::default(),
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
    fn each_patch_tells_the_surfaces_once() {
        let told = |steps: usize, much: f64| {
            let patch = Patch { middle: DVec2::new(1.0, -4.0), half: DVec2::new(1.0, 2.2), much, ago: 0.0 };
            let passed = 10.0 / steps as f64;
            let all = (1..=steps).flat_map(|i| {
                let ago = i as f64 * passed;
                places(&Patch { ago, ..patch }, 50.0 + ago, 50.0 + ago - passed).collect::<Vec<_>>()
            });
            all.collect::<Vec<_>>()
        };
        let once = told(600, 0.8);
        assert_eq!(once.len(), 2, "two round places cover a long one");
        assert!(once.iter().all(|(at, radius, _)| at.x == 1.0 && at.distance(DVec2::new(1.0, -4.0)) < *radius));
        assert_eq!(told(1, 0.8), once, "a jump in time tells the same");
        assert!(told(600, 0.1).is_empty());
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
            found: HashMap::default(),
            shapes: HashMap::default(),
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
        assert!(shader.contains(&format!("array<vec4<f32>, {}>", SQUARES / 2)));
        assert!(shader.contains(&format!("array<WetShip, {MAX_HULLS}>")));
        let squares = Box::new(std::array::from_fn(|i| [i as f32, -(i as f32)]));
        let ship = WetShip { ship_from_render: Mat4::IDENTITY, low: LOW, high: HIGH, wettest: 0.5, squares };
        let rows = ship.rows();
        assert_eq!(rows[4], [-3.0, -2.0, -12.0, 1.0]);
        assert_eq!(rows[5], [3.0, 2.0, 12.0, 0.5]);
        assert_eq!(rows[6], [0.0, 0.0, 1.0, -1.0]);
        assert_eq!(rows[5 + SQUARES / 2], [1022.0, -1022.0, 1023.0, -1023.0]);
    }

    #[test]
    fn where_water_runs_the_planks_are_told_now_and_then() {
        // Along starboard, aft of the middle.
        let damp: Vec<f32> =
            (0..SQUARES).map(|i| if i % ACROSS >= 12 && i / ACROSS >= ALONG / 2 { 1.0 } else { 0.0 }).collect();
        let told = |now: f64, since: f64| under(&damp, [LOW, HIGH], now, since);
        let steps = (0..(AGAIN * 60.0) as usize).map(|i| 100.0 + i as f64 / 60.0);
        let each: Vec<_> = steps.map(|now| told(now, now - 1.0 / 60.0).len()).collect();
        assert_eq!(each.iter().sum::<usize>(), 4, "each place once in {AGAIN} s");
        assert!(each.iter().all(|count| *count < 2));
        let jumped = told(100.0, 100.0 - DRY);
        assert_eq!(jumped.len(), 4);
        for (at, radius, much) in jumped {
            assert!(at.x > 1.5 && at.y > 0.0 && (0.5..2.0).contains(&radius) && much == 1.0, "{at} {radius} {much}");
        }
    }
}
