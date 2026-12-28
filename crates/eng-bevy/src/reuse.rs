//! The order of a model's triangles.
//!
//! A graphics card remembers the last few points that it worked out. A triangle that shares them with the one before is
//! cheaper, so triangles that touch should follow each other. Many files have them in any order: the points of our
//! sailor's face were worked out four times in every pass. Only the order changes here, never a triangle, so what is
//! solid looks the same.

use bevy::{
    asset::{AssetEvent, AssetEventSystems},
    gltf::{Gltf, GltfMaterial, GltfMesh},
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};
use std::collections::VecDeque;

/// How many points are counted on to be remembered. No card we know of remembers fewer.
const REMEMBERED: usize = 16;
/// A new order has to save at least this share of the points, or the file keeps its own. The places where a ship drips
/// (`cinema/drips.rs`) are found triangle by triangle, so another order picks other drops.
const WORTH_IT: f32 = 0.33;

/// How the triangles of models are ordered. Can be switched at any time, to measure it.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TriangleOrder {
    #[default]
    Reusing,
    AsInFile,
}

pub struct ReusePlugin;

impl Plugin for ReusePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<TriangleOrder>()
            // A model that arrived in this picture hasn't gone to the graphics card yet.
            .add_systems(PostUpdate, order.after(AssetEventSystems));
    }
}

/// `other` holds the order that isn't used now.
fn order(
    wanted: Res<TriangleOrder>,
    mut arrived: MessageReader<AssetEvent<Gltf>>,
    files: Res<Assets<Gltf>>,
    (parts, materials): (Res<Assets<GltfMesh>>, Res<Assets<GltfMaterial>>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut other: Local<Vec<(AssetId<Mesh>, Indices)>>,
    mut used: Local<TriangleOrder>,
) {
    if *used != *wanted {
        *used = *wanted;
        other.retain_mut(|(mesh, indices)| {
            let Some(mut mesh) = meshes.get_mut(*mesh) else { return false };
            if let Some(now) = mesh.indices_mut() {
                std::mem::swap(now, indices);
            }
            true
        });
    }
    let new = arrived.read().filter_map(|event| match event {
        AssetEvent::Added { id } | AssetEvent::Modified { id } => files.get(*id),
        _ => None,
    });
    for part in new.flat_map(|file| &file.meshes).filter_map(|mesh| parts.get(mesh)).flat_map(|mesh| &mesh.primitives) {
        // Where one see-through triangle covers another, the order shows.
        let material = part.material.as_ref().and_then(|material| materials.get(material));
        if material.is_some_and(|m| !matches!(m.alpha_mode, AlphaMode::Opaque | AlphaMode::Mask(_))) {
            continue;
        }
        let id = part.mesh.id();
        let Some(mesh) = meshes.get(id).filter(|mesh| mesh.primitive_topology() == PrimitiveTopology::TriangleList)
        else {
            continue;
        };
        let Some(better) = mesh.indices().and_then(|indices| reordered(indices, mesh.count_vertices())) else {
            continue;
        };
        other.retain(|(known, _)| *known != id);
        if *wanted == TriangleOrder::AsInFile {
            other.push((id, better));
        } else if let Some(now) = meshes.get_mut_untracked(id).and_then(|mesh| mesh.indices_mut()) {
            other.push((id, std::mem::replace(now, better)));
        }
    }
}

/// The same triangles, or `None` if their order is good already.
fn reordered(indices: &Indices, points: usize) -> Option<Indices> {
    let before: Vec<u32> = indices.iter().map(|i| i as u32).collect();
    if before.is_empty() || !before.len().is_multiple_of(3) || before.iter().any(|i| *i as usize >= points) {
        return None;
    }
    let after = touching(&before, points);
    let [old, new] = [&before, &after].map(|order| worked_out(order));
    debug!("{points} points were worked out {old} times, now {new}");
    (new as f32 <= (1.0 - WORTH_IT) * old as f32).then(|| match indices {
        Indices::U16(_) => Indices::U16(after.iter().map(|i| *i as u16).collect()),
        Indices::U32(_) => Indices::U32(after),
    })
}

/// How many times a point is worked out if the card forgets the oldest one first.
fn worked_out(indices: &[u32]) -> usize {
    let mut known = VecDeque::with_capacity(REMEMBERED + 1);
    let new = indices.iter().filter(|point| {
        let new = !known.contains(*point);
        if new {
            known.push_back(**point);
            if known.len() > REMEMBERED {
                known.pop_front();
            }
        }
        new
    });
    new.count()
}

/// Goes from point to point and takes all triangles around each, as in "Fast Triangle Reordering for Vertex Locality and
/// Reduced Overdraw" (Sander, Nehab and Barczak, 2007). Each triangle keeps its three points in their order.
fn touching(indices: &[u32], points: usize) -> Vec<u32> {
    // Which triangles each point belongs to.
    let mut left = vec![0u32; points];
    indices.iter().for_each(|i| left[*i as usize] += 1);
    let mut starts = Vec::with_capacity(points + 1);
    starts.push(0);
    starts.extend(left.iter().scan(0, |sum, count| {
        *sum += *count as usize;
        Some(*sum)
    }));
    let (mut around, mut next) = (vec![0u32; indices.len()], starts.clone());
    for (at, point) in indices.iter().enumerate() {
        around[next[*point as usize]] = at as u32 / 3;
        next[*point as usize] += 1;
    }
    let mut done = vec![false; indices.len() / 3];
    // When each point was last worked out, in points worked out since the start.
    let mut seen = vec![0usize; points];
    let mut now = REMEMBERED + 1;
    let (mut behind, mut from) = (Vec::new(), 0);
    let mut ordered = Vec::with_capacity(indices.len());
    let mut here = (points > 0).then_some(0);
    while let Some(point) = here {
        let mut beside: Vec<u32> = Vec::new();
        for triangle in &around[starts[point]..starts[point + 1]] {
            if std::mem::replace(&mut done[*triangle as usize], true) {
                continue;
            }
            for corner in &indices[*triangle as usize * 3..][..3] {
                let i = *corner as usize;
                ordered.push(*corner);
                behind.push(*corner);
                beside.push(*corner);
                left[i] -= 1;
                if now - seen[i] > REMEMBERED {
                    seen[i] = now;
                    now += 1;
                }
            }
        }
        // The oldest point that is still known when all of its triangles are drawn.
        let age = |i: usize| now - seen[i];
        let lasting = |i: &usize| age(*i) + 2 * left[*i] as usize <= REMEMBERED;
        let useful = beside.iter().map(|i| *i as usize).filter(|i| left[*i] > 0);
        here = useful.max_by_key(|i| if lasting(i) { age(*i) } else { 0 });
        // Or else the last one with triangles left, or any.
        while here.is_none() {
            let Some(last) = behind.pop() else { break };
            here = Some(last as usize).filter(|i| left[*i] > 0);
        }
        if here.is_none() {
            from += left[from..].iter().position(|left| *left > 0).unwrap_or(points - from);
            here = Some(from).filter(|i| *i < points);
        }
    }
    ordered
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A square of `side` by `side` points, with its triangles thrown about.
    fn shuffled(side: u32) -> Vec<u32> {
        let cells = (0..side - 1).flat_map(|z| (0..side - 1).map(move |x| z * side + x));
        let mut triangles: Vec<_> =
            cells.flat_map(|a| [[a, a + 1, a + side + 1], [a, a + side + 1, a + side]]).collect();
        let mut random = 7u32;
        for i in (1..triangles.len()).rev() {
            random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            triangles.swap(i, (random >> 8) as usize % (i + 1));
        }
        triangles.concat()
    }

    fn sorted(indices: &[u32]) -> Vec<[u32; 3]> {
        let mut triangles: Vec<_> = indices.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect();
        triangles.sort();
        triangles
    }

    #[test]
    fn the_same_triangles_with_fewer_points() {
        let before = shuffled(40);
        let Some(Indices::U32(after)) = reordered(&Indices::U32(before.clone()), 1600) else { panic!("no better") };
        // Also the first point of each triangle stays the first. A shader may take a value from it alone.
        assert_eq!(sorted(&before), sorted(&after));
        let (old, new) = (worked_out(&before), worked_out(&after));
        assert!(old > 5 * 1600 && new < 2400, "{old} to {new} for 1600 points");
        assert_eq!(reordered(&Indices::U32(after), 1600), None, "nothing left to gain");
    }

    #[test]
    fn odd_meshes_stay_as_they_are() {
        for odd in [vec![], vec![0, 1], vec![0, 1, 9], vec![0, 0, 0]] {
            assert_eq!(reordered(&Indices::U16(odd), 3), None);
        }
    }
}
