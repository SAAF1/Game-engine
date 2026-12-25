//! Wet planks and clinging foam. A thin film is drawn over everything that floats, whatever its own material.
//!
//! Along both sides of a hull this keeps track of how high the water has reached lately. It asks the simulation's
//! ocean and the recorded trail, in fixed steps, so the same moment always looks the same.

use super::{
    Prepared,
    spray::{BURSTS, Burst, FLIGHT},
};
use crate::{
    play::{TRAIL_POINTS, TrailPoint, Trails},
    scene::{CurrentFrame, Origin, SceneCamera, SceneSet, Thing, to_render},
};
use bevy::{
    asset::{AssetPath, embedded_asset, embedded_path},
    camera::primitives::Aabb,
    light::NotShadowCaster,
    platform::collections::HashMap,
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    shader::ShaderRef,
};
use eng_core::{DVec3, Pose};
use eng_ocean::WaterSurface;

/// Places along each side of a hull. The same number is in the shader.
const STATIONS: usize = 32;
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
        embedded_asset!(app, "film.wesl");
        app.add_plugins(MaterialPlugin::<FilmMaterial>::default()).init_resource::<Films>().add_systems(
            Update,
            (dress, soak).chain().in_set(Soak).in_set(SceneSet::Draw).run_if(resource_exists::<Prepared>),
        );
    }
}

#[derive(Asset, AsBindGroup, TypePath, Clone)]
struct FilmMaterial {
    #[uniform(0)]
    terms: FilmTerms,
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

    /// How far up waves run on the shore. 0 for things that float.
    run_up: f32,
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

#[allow(clippy::type_complexity)]
fn dress(
    mut commands: Commands,
    prepared: Res<Prepared>,
    new: Query<(Entity, &Mesh3d), (Added<Mesh3d>, Without<Film>)>,
    above: Query<(Option<&Thing>, Option<&ChildOf>)>,
    mut films: ResMut<Films>,
    mut materials: ResMut<Assets<FilmMaterial>>,
) {
    for (mesh, shape) in &new {
        let mut entity = mesh;
        let found = loop {
            match above.get(entity) {
                Ok((Some(Thing::Object(name)), _)) => break Some(name),
                Ok((None, Some(parent))) => entity = parent.parent(),
                _ => break None,
            }
        };
        let Some(name) = found else { continue };
        let floating = prepared.floating.iter().find(|(floating, _)| floating == name);
        let grounded = prepared.ground.contains(name);
        let Some([low, high]) = floating.map(|(_, corners)| *corners).or(grounded.then_some([Vec3::ZERO, Vec3::ONE]))
        else {
            continue;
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
                    run_up: if floating.is_some() { 0.0 } else { 0.5 * prepared.swell.significant },
                },
            })
        });
        commands.spawn((Film, shape.clone(), MeshMaterial3d(film.clone()), NotShadowCaster, ChildOf(mesh)));
    }
}

/// The latest blows of all bows, newest and nearest ships first.
#[derive(Resource, Clone, Default)]
pub struct Bursts(pub [Burst; BURSTS]);

#[allow(clippy::too_many_arguments)]
fn soak(
    prepared: Res<Prepared>,
    (frame, origin, trails): (Res<CurrentFrame>, Res<Origin>, Res<Trails>),
    films: Res<Films>,
    mut materials: ResMut<Assets<FilmMaterial>>,
    camera: Query<&Transform, With<SceneCamera>>,
    mut meshes: Query<(&GlobalTransform, &Aabb, &mut Visibility), With<Film>>,
    mut pasts: Local<HashMap<String, Past>>,
    mut bursts: ResMut<Bursts>,
) {
    let Ok(eye) = camera.single() else { return };
    let mut thrown: Vec<(f32, Burst)> = Vec::new();
    let highest = to_render(DVec3::ZERO, &origin).y + prepared.swell.height + 2.0;
    for (at, bounds, mut visibility) in &mut meshes {
        let center = at.transform_point(bounds.center.into());
        let up = at.affine().matrix3.row(1).abs().dot(bounds.half_extents);
        let shown = center.y - up < highest && center.distance(eye.translation) < REACH;
        visibility.set_if_neq(if shown { Visibility::Inherited } else { Visibility::Hidden });
    }
    for film in prepared.ground.iter().filter_map(|name| films.0.get(name)) {
        let Some(mut material) = materials.get_mut(film) else { continue };
        // Marks keep their place when the origin moves.
        let period = |x: f64| x.rem_euclid(1024.0);
        let offset = DVec3::new(period(origin.0.x), origin.0.y, period(origin.0.z));
        material.terms.ship_from_render = Mat4::from_translation(offset.as_vec3());
        material.terms.time = (frame.0.time % 3600.0) as f32;
    }
    for (name, corners) in &prepared.floating {
        let Some(film) = films.0.get(name) else { continue };
        let Some(object) = frame.0.objects.iter().find(|o| o.name == *name) else { continue };
        let trail = trails.0.get(name).cloned().unwrap_or_default();
        if to_render(object.value.position, &origin).distance(eye.translation) > REACH + corners[1].length() {
            continue;
        }
        let now = TrailPoint { time: frame.0.time, pose: object.value };
        let past = pasts.entry(name.clone()).or_default();
        let sides = &prepared.sides[name];
        past.learn(&*prepared.ocean, sides, trail.iter().filter(|p| p.time < now.time));
        let far = to_render(object.value.position, &origin).distance(eye.translation);
        thrown.extend(past.bursts(sides, now.time, &origin).map(|burst| (far + burst.ago, burst)));
        let current = reached(&*prepared.ocean, sides, &now);
        let Some(mut material) = materials.get_mut(film) else { continue };
        let inverse = object.value.rotation.inverse();
        let offset = inverse * (origin.0 - object.value.position);
        let terms = &mut material.terms;
        terms.ship_from_render = Mat4::from_rotation_translation(inverse.as_quat(), offset.as_vec3());
        terms.lines = past.lines(now.time, &current);
        terms.time = (now.time % 3600.0) as f32;
        terms.speed = trail.iter().rev().find(|p| p.time < now.time - 0.4).map_or(0.0, |before| {
            ((now.pose.position - before.pose.position).length() / (now.time - before.time)) as f32
        });
    }
    thrown.sort_by(|a, b| a.0.total_cmp(&b.0));
    bursts.0 = std::array::from_fn(|i| thrown.get(i).map(|(_, burst)| *burst).unwrap_or_default());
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

fn reached(ocean: &dyn WaterSurface, sides: &Sides, at: &TrailPoint) -> Heights {
    let Pose { rotation, .. } = at.pose;
    let upright = (rotation * DVec3::Y).y.max(0.3);
    sides.map(|place| {
        let world = at.pose.point_to_world(place);
        place.y + (ocean.sample(world.x, world.z, at.time).height - world.y) / upright
    })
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
            let speed = velocity.length();
            let sinking = ((high[0] - low[0]) / seconds).max(0.0);
            // A bow that is out of the water, or deep under it, throws nothing.
            let blow = 0.18 * speed + 0.35 * sinking * (speed / 3.0).min(1.0) - 0.36;
            if blow <= 0.0 {
                return None;
            }
            // Bows flare outwards, so where spray clears the hull is wider than at the waterline.
            let last = sides[STATIONS - 1].z - sides[0].z;
            let half_width = Vec4::from_array(std::array::from_fn(|metres| {
                let at = (metres as f64 / last * (STATIONS - 1) as f64).min((STATIONS - 2) as f64);
                let (first, part) = (at as usize, at.fract());
                (sides[first].x + (sides[first + 1].x - sides[first].x) * part) as f32 * 1.25 + 0.3
            }));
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
    use eng_ocean::{GerstnerOcean, SeaState};

    #[test]
    fn planks_stay_wet_where_a_wave_has_been() {
        let sea = SeaState::from_ron(include_str!("../../../../scenarios/m1.sea.ron")).unwrap();
        let ocean = GerstnerOcean::new(sea).unwrap();
        let sides = sides(&[], 0.0, [Vec3::new(-3.0, -2.0, -12.0), Vec3::new(3.0, 3.0, 12.0)]);
        assert_eq!((sides[0], sides[STATIONS]), (DVec3::new(3.0, 0.0, -12.0), DVec3::new(-3.0, 0.0, -12.0)));
        let trail: Vec<_> = (0..60).map(|i| TrailPoint { time: i as f64 / 2.0, pose: Pose::IDENTITY }).collect();
        let mut past = Past::default();
        let now = TrailPoint { time: 29.9, pose: Pose::IDENTITY };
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
