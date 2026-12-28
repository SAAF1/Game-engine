//! Wet planks and clinging foam. A thin film is drawn over everything that floats, whatever its own material.
//!
//! Along both sides of a hull this keeps track of how high the water has reached lately. It asks the simulation's
//! ocean and the recorded trail, in fixed steps, so the same moment always looks the same.

use super::{
    Prepared,
    aboard::{self, WetFilm, Wetted},
    blows::{self, Blow, Blows},
    held,
    hulls::MAX_HULLS,
    splash::NoSplashes,
    spouts::Spouts,
    spray::{BURSTS, Bow, Burst, FLIGHT},
};
use crate::{
    cinema::{Air, add_air, add_flats},
    play::{FASTEST, TRAIL_POINTS, TRAIL_STEP, TrailPoint, Trails},
    scene::{CurrentFrame, Origin, SceneCamera, SceneSet, Thing, to_render},
    surface::noise::LUMPS,
};
use bevy::math::Vec3Swizzles;
use bevy::{
    asset::{AssetPath, RenderAssetUsages, embedded_asset, embedded_path},
    camera::primitives::Aabb,
    light::NotShadowCaster,
    mesh::PrimitiveTopology,
    platform::collections::HashMap,
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    shader::ShaderRef,
};
use eng_assets::MaskMesh;
use eng_core::{DVec3, Pose};
use eng_ocean::WaterSurface;
use std::ops::Range;

/// Places along each side of a hull. The same number is in the shader.
pub const STATIONS: usize = 32;
/// Further away than this nobody can see it.
const REACH: f32 = 300.0;
/// Metres per second by which the wet edge sinks as planks dry.
const DRYING: f64 = 0.012;
/// Seconds after which a wave is forgotten. The trail is a little longer.
const MEMORY: f64 = 35.0;

pub struct FilmPlugin;

/// Finds out what is wet and what the bows throw up.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Soak;

impl Plugin for FilmPlugin {
    fn build(&self, app: &mut App) {
        add_air(app);
        add_flats(app);
        embedded_asset!(app, "film.wesl");
        aboard::build(app);
        super::close_up::build(app);
        super::beads::build(app);
        app.add_plugins(MaterialPlugin::<FilmMaterial>::default())
            .init_resource::<Films>()
            .init_resource::<Blows>()
            .init_resource::<blows::Struck>()
            .init_resource::<held::Loose>()
            .init_resource::<held::Below>()
            .init_resource::<held::Damp>()
            .init_resource::<super::Poured>()
            .init_resource::<blows::Moments>()
            .init_resource::<Spouts>()
            .add_systems(
                Update,
                (dress, blows::feel, soak, held::carry.run_if(not(super::beads::instead)), aboard::wet, aboard::show)
                    .chain()
                    .in_set(Soak)
                    .in_set(SceneSet::Draw)
                    .run_if(resource_exists::<Prepared>),
            );
    }
}

#[derive(Asset, AsBindGroup, TypePath, Clone)]
struct FilmMaterial {
    #[uniform(0)]
    terms: FilmTerms,
    /// See `lumps.wesl`.
    #[texture(101, dimension = "3d")]
    #[sampler(102)]
    lumps: Handle<Image>,
}

#[derive(ShaderType, Clone, Debug)]
struct FilmTerms {
    ship_from_render: Mat4,
    /// Starboard from bow to stern, then port. Heights in the ship's own space: the edge of what is wet at all, the
    /// edge of what still drips, and the water now.
    lines: [Vec4; 2 * STATIONS],
    low: Vec3,
    time: f32,
    high: Vec3,
    /// Metres per second.
    speed: f32,
    air: Air,
}

impl Material for FilmMaterial {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(AssetPath::from_path_buf(embedded_path!("film.wesl")).with_source("embedded"))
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

/// The film over one mesh.
#[derive(Component)]
struct Film;

#[derive(Resource, Default)]
struct Films(HashMap<String, Handle<FilmMaterial>>);

pub enum Near {
    Nothing,
    Part(Box<Mesh>),
    /// Its triangles can't be read.
    Unknown,
}

/// The corners of its triangles, three by three.
pub fn order(mesh: &Mesh, corners: usize) -> Vec<usize> {
    match mesh.try_indices() {
        Ok(indices) => indices.iter().collect(),
        Err(_) => (0..corners).collect(),
    }
}

/// The triangles of a mesh that reach into a range of heights. `place` leads to the space of those heights.
///
/// Planks that face the inside of a ship stay dry. Her `mask` tells which.
pub fn near_water(
    meshes: &Assets<Mesh>,
    shape: &Mesh3d,
    place: &Transform,
    heights: Range<f32>,
    mask: Option<&MaskMesh>,
) -> Near {
    let Some(mesh) = meshes.get(&shape.0) else { return Near::Unknown };
    let points = |kind| mesh.try_attribute(kind).ok().and_then(|a| a.as_float3());
    let (Some(corners), Some(normals)) = (points(Mesh::ATTRIBUTE_POSITION), points(Mesh::ATTRIBUTE_NORMAL)) else {
        return Near::Unknown;
    };
    if mesh.primitive_topology() != PrimitiveTopology::TriangleList {
        return Near::Unknown;
    }
    let order = order(mesh, corners.len());
    let wanted: Vec<usize> = (order.chunks_exact(3))
        .filter(|t| {
            let at: Vec<Vec3> = t.iter().map(|i| place.transform_point(corners[*i].into())).collect();
            if !(at.iter().any(|p| p.y > heights.start) && at.iter().any(|p| p.y < heights.end)) {
                return false;
            }
            // The mask lies a little inside the outer planks, so this looks a hand's breadth in front of the face.
            let front = (place.rotation * Vec3::from(normals[t[0]])).normalize_or_zero() * 0.12;
            let middle = (at[0] + at[1] + at[2]) / 3.0 + front;
            !mask.is_some_and(|mask| mask.contains(middle))
        })
        .flatten()
        .copied()
        .collect();
    if wanted.is_empty() {
        return Near::Nothing;
    }
    let pick = |all: &[[f32; 3]]| wanted.iter().map(|i| all[*i]).collect::<Vec<_>>();
    let part = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pick(corners))
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, pick(normals));
    Near::Part(Box::new(part))
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn dress(
    mut commands: Commands,
    prepared: Res<Prepared>,
    new: Query<(Entity, &Mesh3d), (Added<Mesh3d>, Without<Film>, Without<aboard::OnBoard>)>,
    above: Query<(Option<&Thing>, Option<&ChildOf>, Option<&Transform>)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut films: ResMut<Films>,
    mut materials: ResMut<Assets<FilmMaterial>>,
    (mut wetted, mut wet_films, mut wet_materials): (ResMut<Wetted>, ResMut<aboard::WetFilms>, ResMut<Assets<WetFilm>>),
) {
    for (mesh, shape) in &new {
        let mut entity = mesh;
        // From the mesh's space to that of the whole thing.
        let mut place = Transform::IDENTITY;
        let found = loop {
            match above.get(entity) {
                Ok((Some(Thing::Object(name)), ..)) => break Some(name),
                Ok((None, Some(parent), at)) => {
                    place = at.copied().unwrap_or_default() * place;
                    entity = parent.parent();
                }
                _ => break None,
            }
        };
        let Some(name) = found else { continue };
        let floating = prepared.floating.iter().find(|(floating, _)| floating == name);
        let Some([low, high]) = floating.map(|(_, corners)| *corners) else { continue };
        if let (Some(mask), Some(sides)) = (prepared.masks.get(name), prepared.sides.get(name)) {
            let deck = meshes
                .get(&shape.0)
                .and_then(|mesh| wetted.board(name, mesh, &place, mask, sides[0].y as f32, [low, high]));
            if let Some(part) = deck {
                let material = wet_films.get_or_add(name, &mut wet_materials, &wetted);
                commands.spawn((
                    aboard::OnBoard(name.clone()),
                    super::Overlay::Aboard,
                    Mesh3d(meshes.add(part)),
                    MeshMaterial3d(material),
                    Visibility::Hidden,
                    NotShadowCaster,
                    ChildOf(mesh),
                ));
            }
        }
        // Only what the water can reach is drawn a second time.
        let (from, to) = match prepared.sides.get(name) {
            Some(sides) => (sides[0].y as f32 - 4.0, sides[0].y as f32 + 3.5),
            None => (f32::MIN, f32::MAX),
        };
        let shape = match near_water(&meshes, shape, &place, from..to, prepared.masks.get(name)) {
            Near::Nothing => continue,
            Near::Part(part) => Mesh3d(meshes.add(*part)),
            Near::Unknown => shape.clone(),
        };
        let film = films.0.entry(name.clone()).or_insert_with(|| {
            materials.add(FilmMaterial {
                terms: FilmTerms {
                    ship_from_render: Mat4::IDENTITY,
                    lines: [Vec4::MIN; 2 * STATIONS],
                    low,
                    time: 0.0,
                    high,
                    speed: 0.0,
                    air: Air::default(),
                },
                lumps: LUMPS,
            })
        });
        commands.spawn((
            Film,
            super::Overlay::Film,
            shape,
            MeshMaterial3d(film.clone()),
            NotShadowCaster,
            ChildOf(mesh),
        ));
    }
}

/// The latest blows of all bows, newest and nearest ships first.
#[derive(Resource, Clone, Default)]
pub struct Bursts {
    pub bursts: [Burst; BURSTS],
    /// The nearest ships.
    pub bows: [Bow; MAX_HULLS],
}

#[allow(clippy::too_many_arguments)]
fn soak(
    prepared: Res<Prepared>,
    (frame, origin, trails): (Res<CurrentFrame>, Res<Origin>, Res<Trails>),
    (films, air): (Res<Films>, Res<Air>),
    mut materials: ResMut<Assets<FilmMaterial>>,
    camera: Query<&Transform, With<SceneCamera>>,
    mut meshes: Query<(&GlobalTransform, &Aabb, &mut Visibility), With<Film>>,
    mut pasts: Local<HashMap<String, Past>>,
    (mut bursts, blows, off): (ResMut<Bursts>, Res<Blows>, Res<NoSplashes>),
) {
    let _time = crate::stats::time(6);
    let Ok(eye) = camera.single() else { return };
    let mut thrown: Vec<(f32, Burst)> = Vec::new();
    let mut bows: Vec<(f32, Bow)> = Vec::new();
    let highest = to_render(DVec3::ZERO, &origin).y + prepared.swell.height + 2.0;
    for (at, bounds, mut visibility) in &mut meshes {
        let center = at.transform_point(bounds.center.into());
        let up = at.affine().matrix3.row(1).abs().dot(bounds.half_extents);
        let shown = center.y - up < highest && center.distance(eye.translation) < REACH;
        visibility.set_if_neq(if shown { Visibility::Inherited } else { Visibility::Hidden });
    }
    for (name, corners) in &prepared.floating {
        let Some(object) = frame.0.objects.iter().find(|o| o.name == *name) else { continue };
        let trail = trails.0.get(name).cloned().unwrap_or_default();
        if to_render(object.value.position, &origin).distance(eye.translation) > REACH + corners[1].length() {
            continue;
        }
        let (time, pose) = (frame.0.time, object.value);
        // Not one that she jumped away from.
        let last = trail.iter().rev().find(|p| p.time < time);
        let last = last.filter(|p| p.pose.position.distance(pose.position) <= FASTEST * TRAIL_STEP);
        let now = last.map_or(TrailPoint { time, pose, sailed: 0.0 }, |last| last.then(time, pose));
        let past = pasts.entry(name.clone()).or_default();
        let sides = &prepared.sides[name];
        past.learn(&*prepared.past, sides, trail.iter().filter(|p| p.time < now.time));
        let far = to_render(object.value.position, &origin).distance(eye.translation);
        // Crates and rafts float too, but only a hull has a bow.
        let hull = prepared.masks.contains_key(name);
        thrown.extend(past.bursts(sides, now.time, &origin).filter(|_| hull).map(|burst| (far + burst.ago, burst)));
        let current = reached(&*prepared.ocean, sides, &now);
        let speed = speed_ahead(trail.iter(), &now) as f32;
        if let Some(mut material) = films.0.get(name).and_then(|film| materials.get_mut(film)) {
            let inverse = object.value.rotation.inverse();
            let offset = inverse * (origin.0 - object.value.position);
            let terms = &mut material.terms;
            terms.ship_from_render = Mat4::from_rotation_translation(inverse.as_quat(), offset.as_vec3());
            let blows = blows.0.iter().filter(|(ship, _)| ship == name && !off.0).flat_map(|(_, blows)| blows);
            terms.lines = past.lines(now.time, &current);
            splashed(&mut terms.lines, sides, blows, now.time);
            terms.time = (now.time % 3600.0) as f32;
            terms.speed = speed;
            terms.air = *air;
        }
        if !hull {
            continue;
        }
        let stem = now.pose.point_to_world(DVec3::new(0.0, current[0], sides[0].z));
        let ahead = (now.pose.rotation * DVec3::NEG_Z).as_vec3().xz().normalize_or(Vec2::NEG_Y);
        let length = (0.48 * (sides[STATIONS - 1].z - sides[0].z)).min(13.0);
        let bow = Bow {
            place: to_render(stem, &origin),
            speed,
            half_width: Vec4::from_array([0.0, 1.0, 2.0, 3.0].map(|part| half_width(sides, part / 3.0 * length))),
            ahead,
            // The pattern repeats after as many metres.
            sailed: now.sailed.rem_euclid(1024.0) as f32,
            length: length as f32,
        };
        bows.push((far, bow));
    }
    bows.sort_by(|a, b| a.0.total_cmp(&b.0));
    thrown.sort_by(|a, b| a.0.total_cmp(&b.0));
    bursts.bursts = std::array::from_fn(|i| thrown.get(i).map(|(_, burst)| *burst).unwrap_or_default());
    bursts.bows = std::array::from_fn(|i| bows.get(i).map(|(_, bow)| *bow).unwrap_or_default());
}

/// Metres per second that she sails ahead, over about the time of one wave. So waves that carry a moored ship to and
/// fro count for nothing, nor does going astern, up and down, or a jump.
fn speed_ahead<'a>(trail: impl DoubleEndedIterator<Item = &'a TrailPoint>, now: &TrailPoint) -> f64 {
    const ONE_WAVE: f64 = 5.5;
    let Some(before) =
        trail.rev().filter(|p| p.time < now.time - 0.4).take_while(|p| p.time > now.time - ONE_WAVE).last()
    else {
        return 0.0;
    };
    let seconds = now.time - before.time;
    if now.pose.position.distance(before.pose.position) > FASTEST * seconds {
        return 0.0;
    }
    ((now.sailed - before.sailed) / seconds).max(0.0)
}

/// Height of the water at each place, in the ship's own space.
type Heights = [f64; 2 * STATIONS];

/// Where the hull's sides are: (x, y, z) at calm water, starboard from bow to stern, then port.
pub type Sides = [DVec3; 2 * STATIONS];

/// `outline` is where calm water touches the hull, as line pieces seen from above. Without one the box
/// `low` to `high` will do.
pub fn sides(outline: &[[Vec2; 2]], waterline: f32, [low, high]: [Vec3; 2]) -> Sides {
    std::array::from_fn(|i| {
        let (station, side) = (i % STATIONS, if i < STATIONS { 1.0 } else { -1.0 });
        let z = low.z + (high.z - low.z) * station as f32 / (STATIONS - 1) as f32;
        let across = outline
            .iter()
            .filter(|[a, b]| (a.y > z) != (b.y > z))
            .map(|[a, b]| side * (a.x + (z - a.y) / (b.y - a.y) * (b.x - a.x)))
            .fold(f32::NEG_INFINITY, f32::max);
        let box_side = if outline.is_empty() { high.x.max(-low.x) } else { 0.0 };
        let x = side * if across.is_finite() { across } else { box_side };
        Vec3::new(x, waterline, z).as_dvec3()
    })
}

/// Half the hull's width at the waterline, this far behind the stem.
fn half_width(sides: &Sides, metres: f64) -> f32 {
    let last = sides[STATIONS - 1].z - sides[0].z;
    let at = (metres / last * (STATIONS - 1) as f64).clamp(0.0, (STATIONS - 2) as f64);
    let (first, part) = (at as usize, at.fract());
    (sides[first].x + (sides[first + 1].x - sides[first].x) * part) as f32
}

fn reached(ocean: &dyn WaterSurface, sides: &Sides, at: &TrailPoint) -> Heights {
    let Pose { rotation, .. } = at.pose;
    let upright = (rotation * DVec3::Y).y.max(0.3);
    sides.map(|place| {
        let world = at.pose.point_to_world(place);
        place.y + (ocean.sample(world.x, world.z, at.time).height - world.y) / upright
    })
}

/// Raises the edges of what is wet to where thrown water has been.
fn splashed<'a>(lines: &mut [Vec4; 2 * STATIONS], sides: &Sides, blows: impl Iterator<Item = &'a Blow>, now: f64) {
    for blow in blows.filter(|blow| blow.over == 0.0 && blow.time <= now) {
        let ago = now - blow.time;
        // Only its highest tongues get to the top.
        let reached = blow.stood + 0.8 * blow.climbed(ago);
        let fading = ((ago - MEMORY + 8.0) / 8.0).max(0.0);
        let soaked = (reached - 2.0 * DRYING * ago - 3.0 * fading * fading) as f32;
        let dripping = (reached - 0.2 * ago) as f32;
        for (line, side) in lines.iter_mut().zip(sides) {
            let off = side.xz() - blow.at;
            if off.length() < 1.2 * blow.half && blow.faces.x * side.x >= 0.0 {
                line.x = line.x.max(soaked);
                line.y = line.y.max(dripping);
            }
        }
    }
}

/// How high the water stood at every recorded moment. Only new moments are worked out.
#[derive(Default)]
struct Past(Vec<(TrailPoint, Heights)>);

impl Past {
    fn learn<'a>(&mut self, ocean: &dyn WaterSurface, sides: &Sides, trail: impl Iterator<Item = &'a TrailPoint>) {
        let mut old = std::mem::take(&mut self.0).into_iter().peekable();
        for point in trail {
            while old.next_if(|(p, _)| p.time < point.time).is_some() {}
            let known = old.next_if(|(p, _)| p == point);
            self.0.push(known.unwrap_or_else(|| (*point, reached(ocean, sides, point))));
        }
        debug_assert!(self.0.len() <= TRAIL_POINTS);
    }

    /// How hard the bow struck the water, at every recorded moment whose spray is still in the air.
    fn bursts(&self, sides: &Sides, now: f64, origin: &Origin) -> impl Iterator<Item = Burst> {
        self.0.windows(2).filter(move |pair| now - pair[1].0.time < FLIGHT + 0.5).filter_map(move |pair| {
            let [(before, low), (point, high)] = pair else { return None };
            let seconds = point.time - before.time;
            let velocity = (point.pose.position - before.pose.position) / seconds;
            let speed = ((point.sailed - before.sailed) / seconds).max(0.0);
            let sinking = ((high[0] - low[0]) / seconds).max(0.0);
            // A bow that is out of the water, or deep under it, throws nothing.
            let blow = 0.2 * speed + 0.4 * sinking * (speed / 3.0).min(1.0) - 0.3;
            if blow <= 0.0 {
                return None;
            }
            // Bows flare outwards, so where spray clears the hull is wider than at the waterline.
            let half_width =
                Vec4::from_array([0.0, 1.0, 2.0, 3.0].map(|metres| half_width(sides, metres) * 1.25 + 0.3));
            let stem = DVec3::new(0.0, high[0], sides[0].z);
            Some(Burst {
                place: to_render(point.pose.point_to_world(stem), origin),
                strength: (blow as f32).min(1.0),
                velocity: Vec2::new(velocity.x as f32, velocity.z as f32),
                ago: (now - point.time) as f32,
                // Repeats after eight minutes.
                seed: (point.time * 2.0).round().rem_euclid(1000.0) as f32,
                half_width,
            })
        })
    }

    fn lines(&self, now: f64, current: &Heights) -> [Vec4; 2 * STATIONS] {
        std::array::from_fn(|i| {
            let (mut soaked, mut dripping) = (current[i], current[i]);
            for (point, heights) in &self.0 {
                let ago = now - point.time;
                if ago > MEMORY {
                    continue;
                }
                // Each wave sinks out of the picture before it is forgotten, so nothing jumps.
                let fading = ((ago - MEMORY + 8.0) / 8.0).max(0.0);
                soaked = soaked.max(heights[i] - DRYING * ago - 3.0 * fading * fading);
                dripping = dripping.max(heights[i] - 0.09 * ago);
            }
            Vec4::new(soaked as f32, dripping as f32, current[i] as f32, 0.0)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eng_core::DQuat;
    use eng_ocean::{GerstnerOcean, SeaState};

    /// The bow wave starts at 1.2 m/s, see `curl` in the shader.
    #[test]
    fn a_ship_that_goes_nowhere_makes_no_bow_wave() {
        let sea = SeaState::from_ron(include_str!("../../../../scenarios/m1.sea.ron")).unwrap();
        let ocean = GerstnerOcean::new(sea).unwrap();
        for turn in 0..8 {
            let rotation = DQuat::from_rotation_y(f64::from(turn) * std::f64::consts::FRAC_PI_4);
            // One is held fast, the other is carried by the waves like a cork.
            for (carried, limit) in [(0.0, 0.0), (1.0, 1.2)] {
                let mut pose = Pose { rotation, ..Pose::IDENTITY };
                let mut trail = vec![TrailPoint { time: 0.0, pose, sailed: 0.0 }];
                let mut fastest: f64 = 0.0;
                for step in 1..=600 {
                    let time = f64::from(step) * 0.1;
                    let water = ocean.sample(pose.position.x, pose.position.z, time).velocity;
                    pose.position += carried * water * 0.1;
                    let now = trail.last().unwrap().then(time, pose);
                    if step > 50 {
                        fastest = fastest.max(speed_ahead(trail.iter(), &now));
                    }
                    if step % 5 == 0 {
                        trail.push(now);
                    }
                }
                assert!(fastest <= limit, "{fastest:.2} m/s, carried {carried}, turned {turn}");
            }
        }
    }

    #[test]
    fn only_sailing_ahead_makes_a_bow_wave() {
        let speed = |velocity: DVec3, jump: DVec3| {
            let pose = |t: f64| Pose { position: velocity * t, ..Pose::IDENTITY };
            let start = TrailPoint { time: 0.0, pose: pose(0.0), sailed: 0.0 };
            let trail: Vec<_> = std::iter::successors(Some(start), |p| Some(p.then(p.time + 0.5, pose(p.time + 0.5))))
                .take(9)
                .collect();
            let mut now = trail[8].then(4.25, pose(4.25));
            now.pose.position += jump;
            (speed_ahead(trail.iter(), &now), trail[8].sailed)
        };
        let (ahead, sailed) = speed(DVec3::new(0.0, 0.0, -4.0), DVec3::ZERO);
        assert!((ahead - 4.0).abs() < 1e-9 && (sailed - 16.0).abs() < 1e-9, "{ahead} {sailed}");
        assert_eq!(speed(DVec3::new(0.0, 0.0, 4.0), DVec3::ZERO).0, 0.0, "astern");
        assert_eq!(speed(DVec3::new(0.0, -4.0, 0.0), DVec3::ZERO).0, 0.0, "falling");
        assert_eq!(speed(DVec3::new(0.0, 0.0, -4.0), DVec3::new(0.0, 0.0, -300.0)).0, 0.0, "a jump");
    }

    #[test]
    fn planks_stay_wet_where_a_wave_has_been() {
        let sea = SeaState::from_ron(include_str!("../../../../scenarios/m1.sea.ron")).unwrap();
        let ocean = GerstnerOcean::new(sea).unwrap();
        let sides = sides(&[], 0.0, [Vec3::new(-3.0, -2.0, -12.0), Vec3::new(3.0, 3.0, 12.0)]);
        assert_eq!((sides[0], sides[STATIONS]), (DVec3::new(3.0, 0.0, -12.0), DVec3::new(-3.0, 0.0, -12.0)));
        let trail: Vec<_> =
            (0..60).map(|i| TrailPoint { time: i as f64 / 2.0, pose: Pose::IDENTITY, sailed: 0.0 }).collect();
        let mut past = Past::default();
        let now = TrailPoint { time: 29.9, pose: Pose::IDENTITY, sailed: 0.0 };
        past.learn(&ocean, &sides, trail.iter());
        let current = reached(&ocean, &sides, &now);
        let lines = past.lines(now.time, &current);
        let mean = |of: fn(&Vec4) -> f32| lines.iter().map(of).sum::<f32>() / lines.len() as f32;
        let (soaked, dripping, water) = (mean(|l| l.x), mean(|l| l.y), mean(|l| l.z));
        assert!(lines.iter().all(|l| l.x >= l.y.min(l.z) && l.y >= l.z), "{lines:?}");
        assert!(soaked > dripping + 0.1 && dripping > water + 0.1, "{soaked} {dripping} {water}");

        // Learning in two goes, or from the start, comes to the same.
        let mut late = Past::default();
        late.learn(&ocean, &sides, trail[..20].iter());
        late.learn(&ocean, &sides, trail[5..].iter());
        let mut whole = Past::default();
        whole.learn(&ocean, &sides, trail[5..].iter());
        assert_eq!(late.lines(29.9, &current), whole.lines(29.9, &current));
    }
}
