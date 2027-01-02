//! Pieces that are gone from a model that the cooker made of pieces.
//!
//! Its picture is melted together by surface and region, and every corner carries the number of its piece. When a piece
//! goes, each mesh that shows it gets a copy without it. What the piece covered lies ready in meshes called
//! `<..>_hidden_LOD<n>`, which are drawn only where there is a hole.

use crate::models::Model;
use crate::scene::{CurrentFrame, Thing};
use bevy::{
    mesh::{Indices, VertexAttributeValues},
    platform::collections::HashMap,
    prelude::*,
};
use eng_assets::PieceList;
use eng_sim::{Name as Called, PieceName, Worn};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

/// Put this beside a [`Model`] made of pieces. Their numbers are their places in its `<name>.pieces.ron`. It may change at
/// any time, also before the model has loaded, and a piece that comes back is drawn again.
#[derive(Component, Clone, Debug, Default, PartialEq)]
pub struct Missing(pub BTreeSet<u32>);

/// Beside the [`Model`] of an object that can lose pieces, or that came off one. [`lose`] then keeps its [`Missing`].
#[derive(Component, Clone, Debug, Default, PartialEq)]
pub(crate) struct OfPieces {
    /// How many the model is made of. 0 for one that loses none.
    pub count: u32,
    /// Those that are never drawn, see `SceneData::take_out`.
    pub out: BTreeSet<u32>,
}

impl OfPieces {
    /// What isn't drawn of something that holds these pieces, or all if the frame doesn't say. `torn.rs` draws the worn ones.
    fn missing(&self, held: Option<&[PieceName]>, worn: &[Worn]) -> Missing {
        let mut missing: BTreeSet<u32> = if held.is_some() { (0..self.count).collect() } else { BTreeSet::new() };
        held.into_iter().flatten().filter(|held| held.stretch == 0).for_each(|held| {
            missing.remove(&held.piece);
        });
        missing.extend(worn.iter().map(|worn| worn.piece.piece));
        missing.extend(&self.out);
        Missing(missing)
    }
}

/// The lists of the frame that say which pieces a thing holds, and which of them are worn.
type Lists = (Arc<BTreeMap<Called, Arc<Vec<PieceName>>>>, Arc<BTreeMap<Called, Arc<Vec<Worn>>>>);

/// Draws of each model made of pieces only those that it still holds.
pub(crate) fn lose(
    frame: Res<CurrentFrame>,
    mut models: Query<(&mut Missing, Ref<OfPieces>, &ChildOf)>,
    things: Query<&Thing>,
    mut before: Local<Option<Lists>>,
) {
    let (pieces, worn) = (&frame.0.pieces, &frame.0.worn);
    let same = before.as_ref().is_some_and(|(p, w)| Arc::ptr_eq(p, pieces) && Arc::ptr_eq(w, worn));
    if same && !models.iter().any(|(_, of, _)| of.is_added()) {
        return;
    }
    let named: HashMap<&str, Called> =
        pieces.keys().chain(worn.keys()).filter_map(|name| Some((frame.0.text(*name)?, *name))).collect();
    for (mut missing, of, thing) in &mut models {
        let (1.., Ok(Thing::Object(text))) = (of.count, things.get(thing.parent())) else { continue };
        let name = named.get(text.as_str());
        let held = name.and_then(|name| pieces.get(name)).map(|held| held.as_slice());
        let worn = name.and_then(|name| worn.get(name)).map_or(&[][..], |worn| worn);
        missing.set_if_neq(of.missing(held, worn));
    }
    *before = Some((pieces.clone(), worn.clone()));
}

/// How the look of a side that had been covered is written in its corners: a little dirt, and no wear.
pub(crate) const BARE: f32 = 0.34;

/// One mesh of a model, as the file has it.
pub(crate) struct Whole {
    mesh: Handle<Mesh>,
    /// Whether it is drawn only where there is a hole.
    under: bool,
    /// A flag per detail level that shows it, if anything of it is drawn.
    levels: Vec<bool>,
    /// The pieces that change it when they go, in order. Found out when the first one does.
    pieces: Option<Vec<u32>>,
    /// Those of them that are gone from what is drawn now.
    gone: Vec<u32>,
}

impl Whole {
    /// `under`: the level of one that is drawn only where there is a hole.
    pub fn new(mesh: Handle<Mesh>, shown: &[bool], under: Option<usize>) -> Self {
        let levels = shown.iter().enumerate().map(|(level, shown)| *shown || under == Some(level)).collect();
        Self { mesh, under: under.is_some(), levels, pieces: None, gone: Vec::new() }
    }

    pub fn mesh(&self) -> &Handle<Mesh> {
        &self.mesh
    }

    pub fn under(&self) -> bool {
        self.under
    }

    pub fn levels(&self) -> &[bool] {
        &self.levels
    }

    /// What to draw now, if that changed: `Some(None)` is nothing at all.
    fn without(&mut self, missing: &BTreeSet<u32>, meshes: &mut Assets<Mesh>) -> Option<Option<Handle<Mesh>>> {
        if missing.is_empty() && self.gone.is_empty() {
            return None;
        }
        let under = self.under;
        let pieces = self.pieces.get_or_insert_with(|| {
            let corners = meshes.get(&self.mesh).map(numbers).unwrap_or_default();
            // What lies under a cover comes to light when the cover goes.
            let all: BTreeSet<u32> =
                corners.iter().map(|&[own, cover]| PieceList::number_at(if under { cover } else { own })).collect();
            all.into_iter().collect()
        });
        let gone: Vec<u32> = pieces.iter().copied().filter(|piece| missing.contains(piece)).collect();
        // What was bare may have gone too, and its own number isn't among these.
        if gone == self.gone && (!under || gone.is_empty()) {
            return None;
        }
        self.gone = gone;
        if self.gone.is_empty() {
            return Some((!under).then(|| self.mesh.clone()));
        }
        let left = meshes.get(&self.mesh).and_then(|mesh| cut(mesh, missing, under));
        Some(left.map(|mesh| meshes.add(mesh)))
    }
}

/// Of each corner: its own piece, and its look or the piece that covers it. None if the cooker didn't make it of pieces.
pub(crate) fn numbers(mesh: &Mesh) -> &[[f32; 2]] {
    match mesh.attribute(Mesh::ATTRIBUTE_UV_1) {
        Some(VertexAttributeValues::Float32x2(numbers)) => numbers,
        _ => &[],
    }
}

/// A copy with only what is left without the `missing` pieces, or, of an `under` mesh, with only what they leave bare.
/// `None` if that is nothing.
fn cut(mesh: &Mesh, missing: &BTreeSet<u32>, under: bool) -> Option<Mesh> {
    let numbers = numbers(mesh);
    let keep: Vec<bool> = numbers
        .iter()
        .map(|&[own, cover]| {
            let gone = |number| missing.contains(&PieceList::number_at(number));
            !gone(own) && (!under || gone(cover))
        })
        .collect();
    let corners: Vec<usize> = match mesh.indices() {
        Some(indices) => indices.iter().collect(),
        None => (0..mesh.count_vertices()).collect(),
    };
    // All corners of a triangle are of one piece.
    let left = corners.chunks_exact(3).filter(|corners| keep.get(corners[0]) == Some(&true)).flatten();
    let mut place = vec![u32::MAX; mesh.count_vertices()];
    let mut kept = Vec::new();
    let indices: Vec<u32> = left
        .map(|&corner| {
            if place[corner] == u32::MAX {
                place[corner] = kept.len() as u32;
                kept.push(corner);
            }
            place[corner]
        })
        .collect();
    if indices.is_empty() {
        return None;
    }
    let mut copy = Mesh::new(mesh.primitive_topology(), mesh.asset_usage);
    for (attribute, values) in mesh.attributes() {
        let values = match values {
            VertexAttributeValues::Float32x2(all) if under && attribute.id == Mesh::ATTRIBUTE_UV_1.id => {
                VertexAttributeValues::Float32x2(kept.iter().map(|&i| [all[i][0], BARE]).collect())
            }
            VertexAttributeValues::Float32x2(all) => {
                VertexAttributeValues::Float32x2(kept.iter().map(|&i| all[i]).collect())
            }
            VertexAttributeValues::Float32x3(all) => {
                VertexAttributeValues::Float32x3(kept.iter().map(|&i| all[i]).collect())
            }
            VertexAttributeValues::Float32x4(all) => {
                VertexAttributeValues::Float32x4(kept.iter().map(|&i| all[i]).collect())
            }
            // The cooker writes no other kinds.
            _ => continue,
        };
        copy.insert_attribute(*attribute, values);
    }
    copy.insert_indices(Indices::U32(indices));
    Some(copy)
}

/// Runs once a model has loaded, and when its [`Missing`] changes.
pub(crate) fn open(
    mut models: Query<(&mut Model, Ref<Missing>)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut commands: Commands,
) {
    for (mut model, missing) in &mut models {
        if !model.opens(missing.is_changed()) {
            continue;
        }
        model.redraw(|entity, whole| {
            let now = whole.without(&missing.0, &mut meshes)?;
            if let Some(mesh) = &now {
                commands.entity(entity).insert(Mesh3d(mesh.clone()));
            }
            Some(if now.is_some() { whole.levels.clone() } else { vec![false; whole.levels.len()] })
        });
    }
}

/// The level of a mesh that is drawn only where there is a hole, from the name of its node.
pub(crate) fn hidden_level(node: &Name) -> Option<usize> {
    node.rsplit_once("_hidden_LOD")?.1.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::{asset::RenderAssetUsages, mesh::PrimitiveTopology};

    #[test]
    fn a_thing_is_drawn_without_what_it_lost_what_is_worn_and_what_was_taken_out() {
        let made_in = Called::made("wall");
        let piece = |piece, stretch| PieceName { made_in, piece, stretch };
        let of = OfPieces { count: 6, out: [5].into() };
        let missing = |held: Option<&[PieceName]>| of.missing(held, &[]).0.into_iter().collect::<Vec<_>>();
        assert_eq!(missing(None), [5]);
        assert_eq!(missing(Some(&[piece(1, 0), piece(3, 0), piece(5, 0)])), [0, 2, 4, 5]);
        // Stretches of a broken one are drawn by `torn.rs`.
        assert_eq!(missing(Some(&[piece(1, 2), piece(3, 0)])), [0, 1, 2, 4, 5]);
    }

    /// A triangle for each pair: whose it is, and who covers it.
    fn mesh(triangles: &[(u32, u32)]) -> Mesh {
        let corners = || triangles.iter().enumerate().flat_map(|(i, pair)| (0..3).map(move |k| (i, k, *pair)));
        let at = corners().map(|(i, k, _)| [i as f32, k as f32, 0.0]).collect::<Vec<_>>();
        let numbers = corners()
            .map(|(.., (own, cover))| [PieceList::in_corner(own), PieceList::in_corner(cover)])
            .collect::<Vec<_>>();
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_indices(Indices::U32((0..at.len() as u32).collect()))
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, numbers)
    }

    /// Whose triangles are left, by where they are.
    fn left(mesh: &Mesh) -> Vec<usize> {
        let at = mesh.attribute(Mesh::ATTRIBUTE_POSITION).and_then(VertexAttributeValues::as_float3).unwrap();
        mesh.indices().unwrap().iter().step_by(3).map(|corner| at[corner][0] as usize).collect()
    }

    fn missing(pieces: &[u32]) -> BTreeSet<u32> {
        pieces.iter().copied().collect()
    }

    #[test]
    fn a_copy_has_all_but_the_missing() {
        let whole = mesh(&[(7, 0), (8, 0), (7, 0), (65_535, 0)]);
        let copy = cut(&whole, &missing(&[7]), false).unwrap();
        assert_eq!(left(&copy), [1, 3]);
        assert_eq!(copy.count_vertices(), 6);
        assert!(cut(&whole, &missing(&[7, 8, 65_535]), false).is_none());
    }

    #[test]
    fn a_hole_shows_what_was_covered_and_is_still_there() {
        let hidden = mesh(&[(1, 2), (2, 1), (3, 2), (1, 3)]);
        let bare = cut(&hidden, &missing(&[2]), true).unwrap();
        assert_eq!(left(&bare), [0, 2]);
        assert!(numbers(&bare).iter().all(|&[_, look]| look == BARE));
        assert_eq!(left(&cut(&hidden, &missing(&[2, 3]), true).unwrap()), [0, 3]);
        assert!(cut(&hidden, &missing(&[9]), true).is_none());
    }

    #[test]
    fn only_its_own_region_is_copied_and_a_piece_can_come_back() {
        let mut meshes = Assets::<Mesh>::default();
        let (near, far) = (meshes.add(mesh(&[(1, 0), (2, 0)])), meshes.add(mesh(&[(3, 0)])));
        let covered = meshes.add(mesh(&[(1, 2)]));
        let mut near_whole = Whole::new(near.clone(), &[true], None);
        let (mut far, mut under) = (Whole::new(far, &[true], None), Whole::new(covered, &[false], Some(0)));
        let copy = near_whole.without(&missing(&[2]), &mut meshes).unwrap().unwrap();
        assert_ne!(copy, near);
        assert!(far.without(&missing(&[2]), &mut meshes).is_none());
        assert!(under.without(&missing(&[2]), &mut meshes).unwrap().is_some());
        // What was bare goes as well.
        assert_eq!(near_whole.without(&missing(&[1, 2]), &mut meshes), Some(None));
        assert_eq!(under.without(&missing(&[1, 2]), &mut meshes), Some(None));
        assert_eq!(near_whole.without(&missing(&[]), &mut meshes), Some(Some(near)));
        assert_eq!(under.without(&missing(&[]), &mut meshes), Some(None));
    }

    #[test]
    fn the_cooker_names_what_is_hidden() {
        assert_eq!(hidden_level(&"stone_wall_0_hidden_LOD1".into()), Some(1));
        assert_eq!(hidden_level(&"stone_wall_0_LOD1".into()), None);
    }
}
