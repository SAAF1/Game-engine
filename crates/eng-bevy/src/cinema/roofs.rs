//! What keeps rain off: the highest solid surface over each spot of an object, looked up once, when its model is there and it
//! first rains. Costs a small picture for each object, and nothing in a scene without rain.

use crate::{models::Model, scene::Thing, surface::SurfaceMaterial};
use bevy::{
    asset::RenderAssetUsages,
    mesh::VertexAttributeValues,
    prelude::*,
    render::render_resource::{
        Extent3d, TextureDimension, TextureFormat, TextureUsages, TextureViewDescriptor, TextureViewDimension,
    },
};

/// How many objects can keep rain off at a time. The same as in `rain.wesl`.
pub const MOST_NEAR: usize = 4;
/// Spots along each side of a picture.
const SPOTS: usize = 256;
/// Metres. Land is larger, and nothing sees the rain below it.
const LARGEST: f32 = 150.0;
/// Metres that something has to be wide to keep rain off. Yards, rails and ropes aren't.
const NARROWEST: f32 = 0.8;
const NOTHING: f32 = -1000.0;
/// Roofs there can be in a scene. Each takes a quarter of a megabyte on the graphics card.
const MOST: usize = 64;

#[derive(Resource)]
pub struct Roofs {
    all: Vec<Roof>,
    picture: Handle<Image>,
}

struct Roof {
    of: Entity,
    corner: Vec3,
    size: Vec3,
    /// Metres above the object's own zero, row by row along z.
    heights: Vec<f32>,
    from_render: Mat4,
    middle: Vec3,
}

/// On objects that were looked at already.
#[derive(Component)]
pub(super) struct Measured;

impl FromWorld for Roofs {
    fn from_world(world: &mut World) -> Self {
        let picture = world.get_resource_mut::<Assets<Image>>().map(|mut images| images.add(picture(&[])));
        Self { all: Vec::new(), picture: picture.unwrap_or_default() }
    }
}

impl Roofs {
    pub fn picture(&self) -> Handle<Image> {
        self.picture.clone()
    }

    /// From the world as Bevy has it into the boxes of the nearest roofs, where x and z go from 0 to 1. The last number
    /// is the place of its heights in the picture, counted from 1.
    pub fn near(&self, eye: Vec3) -> impl Iterator<Item = Mat4> {
        let mut near: Vec<_> = self
            .all
            .iter()
            .enumerate()
            .map(|(i, roof)| (roof.middle.distance(eye) - 0.5 * roof.size.length(), i))
            .filter(|(away, _)| *away < 70.0)
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        near.into_iter().take(MOST_NEAR).map(|(_, i)| {
            let mut matrix = self.all[i].from_render;
            matrix.w_axis.w = i as f32 + 1.0;
            matrix
        })
    }
}

type Part<'a> = (
    &'a Mesh3d,
    &'a GlobalTransform,
    Option<&'a MeshMaterial3d<StandardMaterial>>,
    Option<&'a MeshMaterial3d<SurfaceMaterial>>,
);

/// Each object once, as soon as its model is there.
#[allow(clippy::too_many_arguments)]
pub(super) fn measure(
    mut commands: Commands,
    things: Query<(Entity, &Thing, &GlobalTransform), Without<Measured>>,
    every: Query<(), With<Thing>>,
    models: Query<(&Model, &ChildOf)>,
    parts: Query<Part>,
    meshes: Res<Assets<Mesh>>,
    plain: Res<Assets<StandardMaterial>>,
    surfaces: Option<Res<Assets<SurfaceMaterial>>>,
    mut images: ResMut<Assets<Image>>,
    mut roofs: ResMut<Roofs>,
) {
    let old = roofs.all.len();
    roofs.all.retain(|roof| every.contains(roof.of));
    let mut changed = roofs.all.len() != old;
    for (model, above) in &models {
        let Ok((thing, Thing::Object(_), at)) = things.get(above.parent()) else { continue };
        let Some(finest) = model.finest() else { continue };
        let into = at.affine().inverse();
        let mut triangles = Vec::new();
        for (mesh, at, material, surface) in finest.filter_map(|part| parts.get(part).ok()) {
            let material = match (material, surface, &surfaces) {
                (Some(material), ..) => plain.get(&material.0),
                (None, Some(surface), Some(surfaces)) => surfaces.get(&surface.0).map(|surface| &surface.base),
                _ => None,
            };
            // Sails swing and glass is small. Neither is a roof.
            let solid = material.is_none_or(|m| m.alpha_mode == AlphaMode::Opaque && m.diffuse_transmission == 0.0);
            if let Some(mesh) = meshes.get(&mesh.0).filter(|_| solid) {
                add_triangles(mesh, into * at.affine(), &mut triangles);
            }
        }
        commands.entity(thing).insert(Measured);
        if roofs.all.len() == MOST {
            warn_once!("more than {MOST} things could keep rain off, so it falls through the others");
        } else if let Some(roof) = roof(thing, &triangles) {
            roofs.all.push(roof);
            changed = true;
        }
    }
    if changed {
        roofs.picture = images.add(picture(&roofs.all));
    }
}

/// Objects move, and their roofs with them.
pub(super) fn follow(mut roofs: ResMut<Roofs>, things: Query<&GlobalTransform>) {
    for roof in &mut roofs.all {
        let Ok(at) = things.get(roof.of) else { continue };
        let box_from_own = Mat4::from_scale(Vec3::new(1.0 / roof.size.x, 1.0, 1.0 / roof.size.z))
            * Mat4::from_translation(-Vec3::new(roof.corner.x, 0.0, roof.corner.z));
        roof.from_render = box_from_own * Mat4::from(at.affine().inverse());
        roof.middle = at.transform_point(roof.corner + 0.5 * roof.size);
    }
}

/// Those that lie flat enough to hold rain off.
fn add_triangles(mesh: &Mesh, at: bevy::math::Affine3A, into: &mut Vec<[Vec3; 3]>) {
    let Some(VertexAttributeValues::Float32x3(points)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { return };
    let points: Vec<Vec3> = points.iter().map(|p| at.transform_point3((*p).into())).collect();
    let mut add = |corners: [usize; 3]| {
        let Some(corners) = corners.map(|i| points.get(i).copied()).into_iter().collect::<Option<Vec<_>>>() else {
            return;
        };
        let (a, b, c) = (corners[0], corners[1], corners[2]);
        if (b - a).cross(c - a).normalize_or_zero().y.abs() > 0.5 {
            into.push([a, b, c]);
        }
    };
    match mesh.indices() {
        Some(indices) => {
            let list: Vec<usize> = indices.iter().collect();
            list.chunks_exact(3).for_each(|t| add([t[0], t[1], t[2]]));
        }
        None => (0..points.len() / 3).for_each(|i| add([3 * i, 3 * i + 1, 3 * i + 2])),
    }
}

fn roof(of: Entity, triangles: &[[Vec3; 3]]) -> Option<Roof> {
    let points = || triangles.iter().flatten();
    let low = points().copied().reduce(Vec3::min)?;
    let high = points().copied().reduce(Vec3::max)?;
    let size = high - low;
    if size.x.max(size.z) > LARGEST || size.x.min(size.z) < NARROWEST {
        return None;
    }
    // The outermost spots stay free, so that the edge of the picture is no edge of a roof.
    let border = size * 2.0 / SPOTS as f32;
    let (corner, size) = (low - border, size + 2.0 * border);
    let heights = heights(triangles, corner, size);
    let (from_render, middle) = (Mat4::ZERO, Vec3::ZERO);
    Some(Roof { of, corner, size, heights, from_render, middle })
}

fn heights(triangles: &[[Vec3; 3]], corner: Vec3, size: Vec3) -> Vec<f32> {
    let step = size / SPOTS as f32;
    let mut heights = vec![NOTHING; SPOTS * SPOTS];
    for [a, b, c] in triangles {
        let spot = |p: &Vec3| Vec2::new((p.x - corner.x) / step.x - 0.5, (p.z - corner.z) / step.z - 0.5);
        let (p, q, r) = (spot(a), spot(b), spot(c));
        let area = (q - p).perp_dot(r - p);
        if area.abs() < 1e-9 {
            continue;
        }
        let first = p.min(q).min(r).ceil().max(Vec2::ZERO).as_uvec2();
        let last = p.max(q).max(r).floor().min(Vec2::splat(SPOTS as f32 - 1.0));
        if last.min_element() < 0.0 {
            continue;
        }
        let last = last.as_uvec2();
        for z in first.y..=last.y {
            for x in first.x..=last.x {
                let at = UVec2::new(x, z).as_vec2();
                let (u, v) = ((at - p).perp_dot(r - p) / area, (q - p).perp_dot(at - p) / area);
                if u >= -1e-4 && v >= -1e-4 && u + v <= 1.0001 {
                    let height = a.y + u * (b.y - a.y) + v * (c.y - a.y);
                    let slot = &mut heights[z as usize * SPOTS + x as usize];
                    *slot = slot.max(height);
                }
            }
        }
    }
    // Gaps between planks let no rain through. Then whatever is narrow goes: least of the neighbors, then the most.
    let wide = |step: f32| ((0.5 * NARROWEST / step).round() as usize).max(1);
    let (x, z) = (wide(step.x), wide(step.z));
    let closed = spread(&spread(&heights, 1, 1, f32::max), 1, 1, f32::min);
    spread(&spread(&closed, x, z, f32::min), x, z, f32::max)
}

/// The most, or the least, of all spots up to that many steps away.
fn spread(heights: &[f32], x: usize, z: usize, pick: fn(f32, f32) -> f32) -> Vec<f32> {
    let along = |mut heights: Vec<f32>, reach: usize, stride: usize| -> Vec<f32> {
        for line in 0..SPOTS {
            let first = line * SPOTS / stride;
            let spots: Vec<f32> = (0..SPOTS).map(|n| heights[first + n * stride]).collect();
            for (n, height) in spread_line(&spots, reach, pick).into_iter().enumerate() {
                heights[first + n * stride] = height;
            }
        }
        heights
    };
    along(along(heights.to_vec(), x, 1), z, SPOTS)
}

/// It takes equally long however far it reaches. The line is cut into pieces as long as the reach to both sides. Any stretch
/// of that length is the end of one piece and the beginning of the next, and those are known.
fn spread_line(line: &[f32], reach: usize, pick: fn(f32, f32) -> f32) -> Vec<f32> {
    let piece = 2 * reach + 1;
    // The ends go on with the last spot, which counts there anyway.
    let ends = |i: usize| line[i.saturating_sub(reach).min(line.len() - 1)];
    let longer: Vec<f32> = (0..(line.len() + 2 * reach).next_multiple_of(piece)).map(ends).collect();
    let (mut beginning, mut end) = (longer.clone(), longer);
    for i in 1..beginning.len() {
        if i % piece != 0 {
            beginning[i] = pick(beginning[i], beginning[i - 1]);
        }
        let back = end.len() - 1 - i;
        if (back + 1) % piece != 0 {
            end[back] = pick(end[back], end[back + 1]);
        }
    }
    (0..line.len()).map(|i| pick(end[i], beginning[i + 2 * reach])).collect()
}

/// All heights above each other. One empty spot if there are none.
fn picture(roofs: &[Roof]) -> Image {
    let side = if roofs.is_empty() { 1 } else { SPOTS as u32 };
    let size = Extent3d { width: side, height: side, depth_or_array_layers: roofs.len().max(1) as u32 };
    let none = [NOTHING];
    let heights = if roofs.is_empty() { none.iter() } else { [].iter() };
    let data = heights.chain(roofs.iter().flat_map(|roof| &roof.heights)).flat_map(|h| h.to_le_bytes()).collect();
    let (format, keep) = (TextureFormat::R32Float, RenderAssetUsages::RENDER_WORLD);
    let mut image = Image::new(size, TextureDimension::D2, data, format, keep);
    image.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST;
    let dimension = Some(TextureViewDimension::D2Array);
    image.texture_view_descriptor = Some(TextureViewDescriptor { dimension, ..default() });
    image
}

/// A flat roof without a model, `y` metres up and `half` wide to each side.
#[cfg(test)]
pub(super) fn put_up(world: &mut World, y: f32, half: f32) {
    let of = world.spawn((Thing::Object("roof".into()), Transform::default())).id();
    let [a, b, c, d] =
        [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]].map(|[x, z]| Vec3::new(x * half, y, z * half));
    let roof = roof(of, &[[a, b, c], [a, c, d]]).unwrap();
    let picture = picture(std::slice::from_ref(&roof));
    let picture = world.resource_mut::<Assets<Image>>().add(picture);
    *world.resource_mut::<Roofs>() = Roofs { all: vec![roof], picture };
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A flat board from `low` to `high`, both as x and z.
    fn board(low: Vec2, high: Vec2, y: f32) -> [[Vec3; 3]; 2] {
        let [a, b, c, d] =
            [low, Vec2::new(high.x, low.y), high, Vec2::new(low.x, high.y)].map(|p| Vec3::new(p.x, y, p.y));
        [[a, b, c], [a, c, d]]
    }

    fn above(roof: &Roof, x: f32, z: f32) -> f32 {
        let spot = |at: f32, corner: f32, size: f32| ((at - corner) / size * SPOTS as f32) as usize;
        roof.heights[spot(z, roof.corner.z, roof.size.z) * SPOTS + spot(x, roof.corner.x, roof.size.x)]
    }

    #[test]
    fn decks_keep_rain_off_but_yards_do_not() {
        let mut ship = Vec::new();
        // Planks with gaps, a cabin on them, and a yard across.
        for i in 0..50 {
            ship.extend(board(Vec2::new(0.2 * i as f32, 0.0), Vec2::new(0.2 * i as f32 + 0.19, 40.0), 2.0));
        }
        ship.extend(board(Vec2::new(2.0, 30.0), Vec2::new(8.0, 36.0), 4.5));
        ship.extend(board(Vec2::new(0.0, 15.0), Vec2::new(10.0, 15.3), 12.0));
        let roof = roof(Entity::PLACEHOLDER, &ship).unwrap();
        assert_eq!([above(&roof, 5.0, 5.0), above(&roof, 5.0, 33.0), above(&roof, 5.0, 15.15)], [2.0, 4.5, 2.0]);
        assert_eq!(above(&roof, -0.05, 20.0), NOTHING);
    }

    #[test]
    fn spreading_reaches_as_far_as_it_says() {
        let line: Vec<f32> = (0..SPOTS).map(|i| ((i * 7919) % 1000) as f32).collect();
        for reach in [1, 3, 40, 300] {
            for pick in [f32::min, f32::max] {
                let slow = (0..SPOTS).map(|i| {
                    let near = &line[i.saturating_sub(reach)..(i + reach + 1).min(SPOTS)];
                    near.iter().copied().reduce(pick).unwrap()
                });
                assert!(slow.eq(spread_line(&line, reach, pick)), "{reach}");
            }
        }
    }

    #[test]
    fn land_and_poles_are_no_roofs() {
        assert!(roof(Entity::PLACEHOLDER, &board(Vec2::ZERO, Vec2::splat(400.0), 3.0)).is_none());
        assert!(roof(Entity::PLACEHOLDER, &board(Vec2::ZERO, Vec2::new(0.2, 9.0), 3.0)).is_none());
        assert!(roof(Entity::PLACEHOLDER, &[]).is_none());
    }
}
