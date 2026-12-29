//! Large flat things that wet floors mirror even where the picture doesn't show them, such as the upper part of a sail when
//! looking down on deck. Each is a plane with four edges, so asking a ray whether it meets one takes no look at any picture.
//!
//! The sails of a model are found by themselves, once, when something first gets wet or when light is worked out for the
//! rooms of something, which they shine on. Anything else can have [`Flats`] too.

use super::{gleam::Gleam, roofs::all_triangles};
use crate::{models::Model, scene::Thing, surface::SurfaceMaterial};
use bevy::{
    platform::collections::HashMap, prelude::*, render::RenderApp, render::render_resource::ShaderType,
    shader::load_shader_library,
};

/// How many can be mirrored at a time, the nearest ones. The same as in `flats.wesl`.
pub const MOST: usize = 12;
/// Metres. Farther things are too small in a mirror that is never quite smooth.
const FAR: f32 = 60.0;
/// Square metres. Smaller cloth isn't worth a place in the list.
const SMALLEST: f32 = 6.0;
/// How much of its cloth has to face the way the piece does. A sail that bellies has about 0.9, a cover over a boat 0.5.
const FLATTEST: f32 = 0.75;
/// What sailcloth reflects once it is as stained as `surface.wesl` paints it.
const CLOTH: Vec3 = Vec3::new(0.30, 0.25, 0.18);

/// Four corners in order around it, in the space of the entity that has it. Two may be at the same place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flat {
    pub corners: [Vec3; 4],
    /// How much light it gives back.
    pub color: Vec3,
    /// The share of that which goes on through it and shines on the other side.
    pub through: f32,
}

/// Put this on anything that should be mirrored in wet floors. It moves with the entity.
#[derive(Component, Clone, Debug, Default)]
pub struct Flats(pub Vec<Flat>);

/// As the shader reads it, in the space Bevy draws in.
#[derive(ShaderType, Clone, Copy, Debug, Default, PartialEq)]
pub struct FlatTerms {
    /// Metres that a place is in front of it.
    plane: Vec4,
    /// Metres that a place is inside each of the four edges.
    edges: Mat4,
    /// What the sun makes of its front and its back, cd/m² before exposure.
    front: Vec3,
    back: Vec3,
    /// What it gives back of the light from the sky.
    color: Vec3,
}

/// What is near the camera now, for shaders. Empty while nothing is wet.
#[derive(Resource, ShaderType, Clone, Copy, Debug, Default, PartialEq)]
pub struct FlatsNear {
    flats: [FlatTerms; MOST],
    count: u32,
}

/// When [`FlatsNear`] is ready, in `PostUpdate`.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Listed;

/// An empty list until something is wet, and the shader for whatever reads it.
pub(crate) fn add_flats(app: &mut App) {
    if app.world().contains_resource::<FlatsNear>() {
        return;
    }
    app.init_resource::<FlatsNear>();
    // There is none without graphics, as in tests.
    if app.get_sub_app(RenderApp).is_some() {
        load_shader_library!(app, "flats.wesl");
    }
}

pub(super) fn list(
    cameras: Query<(&Gleam, &GlobalTransform)>,
    all: Query<(&Flats, &GlobalTransform)>,
    mut list: ResMut<FlatsNear>,
) {
    let near = cameras.iter().next().map(|(gleam, at)| near(all.iter(), at.translation(), (gleam.sunlight, gleam.sun)));
    let near = near.unwrap_or_default();
    let mut new = FlatsNear { count: near.len() as u32, ..default() };
    new.flats[..near.len()].copy_from_slice(&near);
    list.set_if_neq(new);
}

/// `sunlight` is where it goes and `sun` how strong it is, lux.
fn terms(flat: &Flat, at: &GlobalTransform, sunlight: Vec3, sun: Vec3) -> Option<FlatTerms> {
    let corners = flat.corners.map(|corner| at.transform_point(corner));
    let [a, b, c, d] = corners;
    let normal = (c - a).cross(d - b).try_normalize()?;
    let middle = 0.25 * (a + b + c + d);
    let mut edges = Mat4::ZERO;
    for i in 0..4 {
        let (from, to) = (corners[i], corners[(i + 1) % 4]);
        // Where two corners are one, there is no edge and every place is inside it.
        let edge = normal.cross(to - from).try_normalize();
        let edge = edge.map_or(Vec4::new(0.0, 0.0, 0.0, 1e3), |inward| inward.extend(-inward.dot(from)));
        *edges.col_mut(i) = edge;
    }
    let towards = -normal.dot(sunlight);
    let lit = |towards: f32| {
        let (straight, through) = (towards.max(0.0), (-towards).max(0.0));
        flat.color * sun * ((1.0 - flat.through) * straight + flat.through * through) / std::f32::consts::PI
    };
    let (front, back) = (lit(towards), lit(-towards));
    Some(FlatTerms {
        plane: normal.extend(-normal.dot(middle)),
        // The shader multiplies all four at once.
        edges: edges.transpose(),
        front,
        back,
        color: flat.color,
    })
}

/// Those near the eye, the nearest first.
fn near<'a>(
    all: impl Iterator<Item = (&'a Flats, &'a GlobalTransform)>,
    eye: Vec3,
    (sunlight, sun): (Vec3, Vec3),
) -> Vec<FlatTerms> {
    let mut near: Vec<(f32, FlatTerms)> = all
        .flat_map(|(flats, at)| flats.0.iter().map(move |flat| (flat, at)))
        .filter_map(|(flat, at)| {
            let corners = flat.corners.map(|corner| at.transform_point(corner));
            let away = corners.iter().map(|corner| corner.distance(eye)).fold(f32::MAX, f32::min);
            Some((away, terms(flat, at, sunlight, sun).filter(|_| away < FAR)?))
        })
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    near.truncate(MOST);
    near.into_iter().map(|(_, terms)| terms).collect()
}

/// On objects whose sails were looked for already.
#[derive(Component)]
pub(crate) struct Searched;

pub(crate) type Part<'a> = (&'a Mesh3d, &'a GlobalTransform, &'a MeshMaterial3d<SurfaceMaterial>);

/// Each object once, as soon as its model is there. One that has [`Flats`] already keeps them.
pub(crate) fn find(
    mut commands: Commands,
    things: Query<(&Thing, &GlobalTransform, Has<Flats>), Without<Searched>>,
    models: Query<(&Model, &ChildOf)>,
    parts: Query<Part>,
    meshes: Res<Assets<Mesh>>,
    surfaces: Option<Res<Assets<SurfaceMaterial>>>,
) {
    let Some(surfaces) = surfaces else { return };
    for (model, above) in &models {
        let Ok((Thing::Object(_), at, told)) = things.get(above.parent()) else { continue };
        let Some(finest) = model.finest() else { continue };
        let into = at.affine().inverse();
        let (mut cloth, mut through) = (Vec::new(), 0.0);
        for (mesh, at, material) in finest.filter_map(|part| parts.get(part).ok()) {
            let Some(material) = surfaces.get(&material.0).filter(|m| m.base.diffuse_transmission > 0.0) else {
                continue;
            };
            let Some(mesh) = meshes.get(&mesh.0) else { continue };
            through = material.base.diffuse_transmission;
            cloth.extend(all_triangles(mesh, into * at.affine()));
        }
        let mut thing = commands.entity(above.parent());
        thing.insert(Searched);
        let sails: Vec<Flat> = pieces(cloth)
            .iter()
            .filter_map(|piece| flat(piece))
            .map(|corners| Flat { corners, color: CLOTH, through })
            .collect();
        if !told && !sails.is_empty() {
            thing.insert(Flats(sails));
        }
    }
}

/// Triangles that share corners belong together, whatever meshes they come from.
fn pieces(triangles: Vec<[Vec3; 3]>) -> Vec<Vec<[Vec3; 3]>> {
    let mut places = HashMap::new();
    let mut of: Vec<usize> = Vec::new();
    let corners: Vec<[usize; 3]> = (triangles.iter())
        .map(|corners| {
            corners.map(|corner| {
                *places.entry((corner * 1000.0).round().as_ivec3()).or_insert_with(|| {
                    of.push(of.len());
                    of.len() - 1
                })
            })
        })
        .collect();
    for [a, b, c] in &corners {
        let whole = root(&mut of, *a);
        for other in [b, c] {
            let other = root(&mut of, *other);
            of[other] = whole;
        }
    }
    let mut pieces: HashMap<usize, Vec<[Vec3; 3]>> = HashMap::new();
    let mut order = Vec::new();
    for (triangle, corners) in triangles.into_iter().zip(corners) {
        let whole = root(&mut of, corners[0]);
        let piece = pieces.entry(whole).or_insert_with(|| {
            order.push(whole);
            Vec::new()
        });
        piece.push(triangle);
    }
    order.iter().filter_map(|whole| pieces.remove(whole)).collect()
}

fn root(of: &mut [usize], mut place: usize) -> usize {
    while of[place] != place {
        of[place] = of[of[place]];
        place = of[place];
    }
    place
}

/// The four corners that cover a piece of cloth best, seen from in front of it. Nothing if it is small or not flat.
fn flat(piece: &[[Vec3; 3]]) -> Option<[Vec3; 4]> {
    // Cloth has two sides, and what one side faces cancels the other. So this adds up directions without their signs.
    let (mut facing, mut middle, mut whole) = (Mat3::ZERO, Vec3::ZERO, 0.0);
    for [a, b, c] in piece {
        let area = 0.5 * (b - a).cross(c - a);
        let size = area.length();
        if size > 1e-9 {
            facing += Mat3::from_cols(area * area.x, area * area.y, area * area.z) * (1.0 / size);
            middle += size * (a + b + c) / 3.0;
            whole += size;
        }
    }
    if whole < SMALLEST {
        return None;
    }
    let middle = middle / whole;
    let mut normal = [Vec3::X, Vec3::Y, Vec3::Z].into_iter().max_by(|a, b| {
        let along = |axis: &Vec3| axis.dot(facing * *axis);
        along(a).total_cmp(&along(b))
    })?;
    for _ in 0..32 {
        normal = (facing * normal).try_normalize()?;
    }
    if normal.dot(facing * normal) < FLATTEST * whole {
        return None;
    }
    let (right, up) = normal.any_orthonormal_pair();
    let mut around =
        hull(piece.iter().flatten().map(|p| Vec2::new((p - middle).dot(right), (p - middle).dot(up))).collect());
    // The corner that takes least with it goes first.
    while around.len() > 4 {
        let count = around.len();
        let lost = |i: usize| {
            let (before, at, after) = (around[(i + count - 1) % count], around[i], around[(i + 1) % count]);
            (at - before).perp_dot(after - at)
        };
        let least = (0..count).min_by(|a, b| lost(*a).total_cmp(&lost(*b)))?;
        around.remove(least);
    }
    let [a, b, c] = around.first_chunk::<3>().copied()?;
    let d = around.get(3).copied().unwrap_or(c);
    if 0.5 * (c - a).perp_dot(d - b) < SMALLEST {
        return None;
    }
    Some([a, b, c, d].map(|p| middle + p.x * right + p.y * up))
}

/// The outline around points, against the clock.
fn hull(mut points: Vec<Vec2>) -> Vec<Vec2> {
    points.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    points.dedup();
    let half = |points: &mut dyn Iterator<Item = Vec2>| {
        let mut line: Vec<Vec2> = Vec::new();
        for point in points {
            while let [.., a, b] = line[..]
                && (b - a).perp_dot(point - b) <= 0.0
            {
                line.pop();
            }
            line.push(point);
        }
        line.pop();
        line
    };
    let mut around = half(&mut points.iter().copied());
    around.extend(half(&mut points.iter().rev().copied()));
    around
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sail with a belly, 8 m wide and 6 m high, cut into two sheets, and both sides of the cloth.
    fn sail(at: Vec3) -> Vec<[Vec3; 3]> {
        let point = |x: usize, y: usize| {
            let (x, y) = (x as f32 - 4.0, y as f32);
            at + Vec3::new(x, y, 0.06 * (16.0 - x * x) * (y / 6.0) * (1.0 - y / 6.0))
        };
        (0..8)
            .flat_map(|x| (0..6).map(move |y| (x, y)))
            .flat_map(|(x, y)| {
                let [a, b, c, d] = [point(x, y), point(x + 1, y), point(x + 1, y + 1), point(x, y + 1)];
                [[a, b, c], [a, c, d], [c, b, a], [d, c, a]]
            })
            .collect()
    }

    #[test]
    fn each_sail_becomes_one_flat_with_its_own_corners() {
        let mut cloth = sail(Vec3::ZERO);
        cloth.extend(sail(Vec3::new(0.0, 10.0, 0.0)));
        // A pennant is too small.
        cloth.push([Vec3::new(0.0, 30.0, 0.0), Vec3::new(1.0, 30.0, 0.0), Vec3::new(0.0, 31.0, 0.0)]);
        let flats: Vec<_> = pieces(cloth).iter().filter_map(|piece| flat(piece)).collect();
        assert_eq!(flats.len(), 2);
        for (corners, foot) in flats.iter().zip([0.0, 10.0]) {
            for wanted in [[-4.0, 0.0], [4.0, 0.0], [4.0, 6.0], [-4.0, 6.0]] {
                let wanted = Vec2::new(wanted[0], foot + wanted[1]);
                let near = corners.iter().map(|corner| corner.truncate().distance(wanted)).fold(f32::MAX, f32::min);
                assert!(near < 0.1, "{wanted} is {near} m from the nearest of {corners:?}");
            }
        }
    }

    #[test]
    fn a_cover_over_a_boat_is_not_flat() {
        let ends = |angle: f32| Vec3::new(1.5 * angle.cos(), 1.5 * angle.sin(), 0.0);
        let cover: Vec<_> = (0..12)
            .flat_map(|i| {
                let [a, b] = [i, i + 1].map(|i| ends(i as f32 / 12.0 * std::f32::consts::PI));
                let along = 8.0 * Vec3::Z;
                [[a, b, b + along], [a, b + along, a + along]]
            })
            .collect();
        assert_eq!(flat(&cover), None);
    }

    /// Metres to the plane, and inside the nearest edge.
    fn meet(terms: &FlatTerms, from: Vec3, ray: Vec3) -> (f32, f32) {
        let far = -terms.plane.dot(from.extend(1.0)) / terms.plane.dot(ray.extend(0.0));
        (far, (terms.edges * (from + far * ray).extend(1.0)).min_element())
    }

    #[test]
    fn rays_meet_a_flat_where_it_is_and_it_shines_on_its_sunny_side() {
        let corners = [[-1.0, 2.0], [3.0, 2.0], [3.0, 5.0], [3.0, 5.0]].map(|[x, y]| Vec3::new(x, y, 0.0));
        let triangle = Flats(vec![Flat { corners, color: Vec3::ONE, through: 0.25 }]);
        let at = GlobalTransform::from(Transform::from_xyz(0.0, 0.0, -10.0));
        let sun = (Vec3::NEG_Z, Vec3::splat(100.0));
        let near = near([(&triangle, &at)].into_iter(), Vec3::ZERO, sun);
        let [terms] = near[..] else { panic!("{near:?}") };
        let towards = |x: f32, y: f32| meet(&terms, Vec3::ZERO, Vec3::new(x, y, -10.0) / 10.0);
        assert!((towards(2.0, 3.0).0 - 10.0).abs() < 1e-3 && towards(2.0, 3.0).1 > 0.1);
        for (x, y) in [(2.0, 1.9), (3.1, 3.0), (0.0, 3.0), (2.9, 5.1)] {
            assert!(towards(x, y).1 < 0.0, "{x} {y}");
        }
        // The sun is behind the eye, so it shines on the side that the eye sees.
        let (seen, other) = if terms.plane.w > 0.0 { (terms.front, terms.back) } else { (terms.back, terms.front) };
        assert!(seen.x > 2.9 * other.x && other.x > 0.0, "{seen} {other}");
        assert!(super::near([(&triangle, &at)].into_iter(), Vec3::splat(100.0), sun).is_empty(), "too far away");
    }
}
