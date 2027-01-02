//! The outside of a worn piece of a model keeps the look that the model gives that piece.
//!
//! `torn.rs` draws the piece from its solids, which know nothing of surfaces. Here each of its triangles finds the side of
//! the piece in the model that it lies on, and goes on with what is written in that side's corners: where it is on the
//! surface's picture, which piece it is, its dirt and wear.

use crate::{
    holes::{BARE, Whole, numbers},
    models::Model,
    surface::SurfaceMaterial,
    torn::Tear,
};
use bevy::{
    mesh::{MeshVertexAttribute, VertexAttributeValues},
    prelude::*,
};
use eng_assets::PieceList;

/// On what `torn.rs` drew of the outside of a model's piece, until it has its look.
#[derive(Component)]
pub(crate) struct Bare;

/// A side that is turned away from a triangle counts as this much farther from it, m.
const TURNED: f32 = 0.5;

/// A triangle of the model, and the numbers in its corners.
struct Side {
    at: [Vec3; 3],
    normal: Vec3,
    /// Of each corner, one behind the other for all of `Sides::kinds`.
    values: [Vec<f32>; 3],
}

/// All sides of one piece that have the same surface.
struct Sides {
    /// What else than places and normals is in the corners, and how many numbers each has.
    kinds: Vec<(MeshVertexAttribute, usize)>,
    all: Vec<Side>,
}

fn floats(values: &VertexAttributeValues) -> Option<(usize, Vec<f32>)> {
    Some(match values {
        VertexAttributeValues::Float32x2(all) => (2, all.as_flattened().to_vec()),
        VertexAttributeValues::Float32x3(all) => (3, all.as_flattened().to_vec()),
        VertexAttributeValues::Float32x4(all) => (4, all.as_flattened().to_vec()),
        _ => return None,
    })
}

impl Sides {
    fn of(mesh: &Mesh, piece: u32, under: bool) -> Option<Self> {
        let at = mesh.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()?;
        let numbers = numbers(mesh);
        let (mut kinds, mut lists) = (Vec::new(), Vec::new());
        for (attribute, values) in mesh.attributes() {
            let own = [Mesh::ATTRIBUTE_POSITION.id, Mesh::ATTRIBUTE_NORMAL.id].contains(&attribute.id);
            let Some((many, mut list)) = floats(values).filter(|_| !own) else { continue };
            if under && attribute.id == Mesh::ATTRIBUTE_UV_1.id {
                list.chunks_exact_mut(2).for_each(|number| number[1] = BARE);
            }
            kinds.push((*attribute, many));
            lists.push((many, list));
        }
        let corners: Vec<usize> = mesh.indices()?.iter().collect();
        let mine =
            |corners: &&[usize]| numbers.get(corners[0]).is_some_and(|&[own, _]| PieceList::number_at(own) == piece);
        let side = |corners: &[usize]| {
            let corners = [corners[0], corners[1], corners[2]];
            let at = corners.map(|corner| Vec3::from(at[corner]));
            let normal = (at[1] - at[0]).cross(at[2] - at[0]).try_normalize()?;
            let values = corners
                .map(|corner| lists.iter().flat_map(|(many, list)| &list[corner * many..][..*many]).copied().collect());
            Some(Side { at, normal, values })
        };
        let all: Vec<Side> = corners.chunks_exact(3).filter(mine).filter_map(side).collect();
        (!all.is_empty()).then_some(Self { kinds, all })
    }

    /// With those of another mesh, if the same is written in its corners.
    fn and(mut self, other: Self) -> Self {
        if self.kinds.iter().map(|(kind, _)| kind.id).eq(other.kinds.iter().map(|(kind, _)| kind.id)) {
            self.all.extend(other.all);
        }
        self
    }

    fn area(&self) -> f32 {
        self.all.iter().map(|Side { at: [a, b, c], .. }| (b - a).cross(c - a).length() / 2.0).sum()
    }

    /// Writes into the corners of a mesh without indices what the nearest side has there.
    fn dress(&self, mesh: &mut Mesh) {
        let Some(at) = mesh.attribute(Mesh::ATTRIBUTE_POSITION).and_then(VertexAttributeValues::as_float3) else {
            return;
        };
        let mut values = Vec::new();
        for corners in at.chunks_exact(3) {
            let corners = [corners[0], corners[1], corners[2]].map(Vec3::from);
            let middle = corners.iter().sum::<Vec3>() / 3.0;
            let normal = (corners[1] - corners[0]).cross(corners[2] - corners[0]).normalize_or_zero();
            let far = |side: &Side| side.nearest(middle).distance(middle) + TURNED * (1.0 - side.normal.dot(normal));
            let Some(side) = self.all.iter().min_by(|a, b| far(a).total_cmp(&far(b))) else { return };
            values.extend(corners.map(|corner| side.at(corner, &self.kinds)));
        }
        let mut from = 0;
        mesh.remove_attribute(Mesh::ATTRIBUTE_COLOR);
        for &(attribute, many) in &self.kinds {
            let part = values.iter().map(|corner| &corner[from..from + many]);
            let values = match many {
                2 => VertexAttributeValues::Float32x2(part.map(|all| [all[0], all[1]]).collect()),
                3 => VertexAttributeValues::Float32x3(part.map(|all| [all[0], all[1], all[2]]).collect()),
                _ => VertexAttributeValues::Float32x4(part.map(|all| [all[0], all[1], all[2], all[3]]).collect()),
            };
            mesh.insert_attribute(attribute, values);
            from += many;
        }
    }
}

impl Side {
    /// How much of each corner there is at the place under `point`. Below 0 or above 1 beside the triangle.
    fn shares(&self, point: Vec3) -> [f32; 3] {
        let [a, b, c] = self.at;
        let twice = (b - a).cross(c - a).length();
        let share = |from: Vec3, to: Vec3| (to - from).cross(point - from).dot(self.normal) / twice;
        let (first, second) = (share(b, c), share(c, a));
        [first, second, 1.0 - first - second]
    }

    fn nearest(&self, point: Vec3) -> Vec3 {
        let [a, b, c] = self.at;
        let shares = self.shares(point);
        if shares.iter().all(|share| *share >= 0.0) {
            return a * shares[0] + b * shares[1] + c * shares[2];
        }
        let edge = |from: Vec3, to: Vec3| {
            let along = to - from;
            from + along * ((point - from).dot(along) / along.length_squared()).clamp(0.0, 1.0)
        };
        let near = |a: &Vec3, b: &Vec3| a.distance_squared(point).total_cmp(&b.distance_squared(point));
        [edge(a, b), edge(b, c), edge(c, a)].into_iter().min_by(near).unwrap_or(a)
    }

    /// The picture goes on past the side's edge. All else stays as it is at the edge.
    fn at(&self, point: Vec3, kinds: &[(MeshVertexAttribute, usize)]) -> Vec<f32> {
        let mixed = |shares: [f32; 3], i: usize| (0..3).map(|k| shares[k] * self.values[k][i]).sum::<f32>();
        let (on, past) = (self.shares(self.nearest(point)), self.shares(point));
        let mut out = Vec::new();
        for (attribute, many) in kinds {
            let shares = if attribute.id == Mesh::ATTRIBUTE_UV_0.id { past } else { on };
            (0..*many).for_each(|_| out.push(mixed(shares, out.len())));
        }
        out
    }
}

/// Runs after `torn.rs`. What belongs to a model that is still loading waits for it. The model's own space is the thing's.
#[allow(clippy::type_complexity)]
pub(crate) fn dress(
    mut commands: Commands,
    bare: Query<(Entity, &Tear, &Mesh3d, &ChildOf), With<Bare>>,
    (things, models): (Query<&Children>, Query<&Model>),
    looks: Query<(Option<&MeshMaterial3d<SurfaceMaterial>>, Option<&MeshMaterial3d<StandardMaterial>>)>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    for (entity, tear, drawn, above) in &bare {
        let beside = things.get(above.parent()).into_iter().flatten();
        let Some(all) = beside.filter_map(|child| models.get(*child).ok()).find_map(Model::wholes) else { continue };
        let sides = |(part, whole): (Entity, &Whole)| {
            Some((looks.get(part).ok()?, Sides::of(meshes.get(whole.mesh())?, tear.piece.piece, whole.under())?))
        };
        // What it covered of its neighbours and they of it lies in another mesh with the same surface.
        let all: Vec<_> = all.filter(|(_, whole)| whole.levels()[0]).filter_map(sides).collect();
        let id = |(surface, plain): (Option<&MeshMaterial3d<SurfaceMaterial>>, Option<&MeshMaterial3d<_>>)| {
            (surface.map(|look| look.id()), plain.map(|look: &MeshMaterial3d<StandardMaterial>| look.id()))
        };
        commands.entity(entity).remove::<Bare>();
        // Trim has other surfaces, and less of them.
        let Some(look) = all.iter().max_by(|a, b| a.1.area().total_cmp(&b.1.area())).map(|(look, _)| *look) else {
            continue;
        };
        let same = all.into_iter().filter(|(other, _)| id(*other) == id(look)).map(|(_, sides)| sides);
        let Some(sides) = same.reduce(Sides::and) else { continue };
        let Some(mut mesh) = meshes.get_mut(&drawn.0) else { continue };
        sides.dress(&mut mesh);
        let mut entity = commands.entity(entity);
        match look {
            (Some(surface), _) => entity.remove::<MeshMaterial3d<StandardMaterial>>().insert(surface.clone()),
            (None, Some(plain)) => entity.insert(plain.clone()),
            (None, None) => continue,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::{
        asset::RenderAssetUsages,
        mesh::{Indices, PrimitiveTopology},
    };

    fn mesh(at: Vec<[f32; 3]>) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
    }

    /// A square of 1 m that looks up, of piece 3, whose picture is laid along x and z, beside one of piece 4.
    fn model() -> Mesh {
        let own = [[0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 1.0], [1.0, 0.0, 0.0]];
        let other = own.map(|[x, y, z]| [x + 1.0, y, z]);
        let number = |piece| [[PieceList::in_corner(piece), 0.5]; 4];
        let pictures = own.map(|[x, _, z]| [x, z]).into_iter().chain([[9.0; 2]; 4]).collect::<Vec<_>>();
        mesh([own, other].concat())
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, pictures)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, [number(3), number(4)].concat())
            .with_inserted_indices(Indices::U32(vec![0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7]))
    }

    fn pairs(mesh: &Mesh, attribute: MeshVertexAttribute) -> Vec<[f32; 2]> {
        match mesh.attribute(attribute) {
            Some(VertexAttributeValues::Float32x2(all)) => all.clone(),
            _ => panic!("no pairs"),
        }
    }

    #[test]
    fn a_worn_side_goes_on_with_the_picture_and_the_number_of_its_own_piece() {
        // Pressed in by 2 cm at one corner, and 10 cm past the edge at another.
        let mut worn = mesh(vec![[0.2, -0.02, 0.2], [0.3, 0.0, 0.9], [1.1, 0.0, 0.4]]);
        worn.insert_attribute(Mesh::ATTRIBUTE_COLOR, vec![[1.0f32; 4]; 3]);
        Sides::of(&model(), 3, false).unwrap().dress(&mut worn);
        for (got, want) in pairs(&worn, Mesh::ATTRIBUTE_UV_0).iter().zip([[0.2, 0.2], [0.3, 0.9], [1.1, 0.4]]) {
            assert!((got[0] - want[0]).abs() < 1e-5 && (got[1] - want[1]).abs() < 1e-5, "{got:?} {want:?}");
        }
        let numbers = pairs(&worn, Mesh::ATTRIBUTE_UV_1);
        assert!(numbers.iter().all(|&[own, look]| PieceList::number_at(own) == 3 && (look - 0.5).abs() < 1e-6));
        // A sail has colours, see `surface/sails.rs`. This isn't one.
        assert!(!worn.contains_attribute(Mesh::ATTRIBUTE_COLOR));
    }

    #[test]
    fn what_lay_under_a_neighbour_is_bare_and_a_piece_that_is_not_there_has_no_sides() {
        let sides = Sides::of(&model(), 4, true).unwrap();
        assert_eq!((sides.all.len(), sides.area()), (2, 1.0));
        assert!(sides.all.iter().flat_map(|side| &side.values).all(|corner| corner[3] == BARE));
        assert!(Sides::of(&model(), 5, false).is_none());
    }

    #[test]
    fn the_nearest_place_of_a_side_is_on_it() {
        let side = &Sides::of(&model(), 3, false).unwrap().all[0];
        for (point, want) in [
            ([0.2, 0.3, 0.8], [0.2, 0.0, 0.8]),
            ([-0.5, 0.0, 0.5], [0.0, 0.0, 0.5]),
            ([0.5, 0.0, 3.0], [0.5, 0.0, 1.0]),
        ] {
            assert!(side.nearest(Vec3::from(point)).distance(Vec3::from(want)) < 1e-5, "{point:?}");
        }
    }
}
