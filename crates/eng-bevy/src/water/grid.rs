//! The water's mesh: rings around the camera, finer nearby. It has no seams or levels, so nothing
//! can pop. The mesh gets coarser with distance, so its waves are less exact there: within 5 cm up to
//! 150 m away, then more. Seen through a normal lens that is up to 2 pixels between 500 and 1000 m, and
//! ten times that in a spyglass that magnifies ten times.

use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};
use std::f32::consts::TAU;

const SECTORS: u32 = 256;
/// Distance between vertices close to the camera, in metres.
pub const FINEST: f32 = 0.75;
/// Distance between vertices further out, for each metre from the camera.
pub const COARSENING: f32 = TAU / SECTORS as f32;
/// Waves have faded into the shading by here, so beyond it a few rings are enough.
const FLAT_FROM: f32 = 2_500.0;
/// Beyond the horizon for any camera up to 100 m high.
const EDGE: f32 = 40_000.0;

pub fn mesh() -> Mesh {
    let mut radii = Vec::new();
    let mut radius = FINEST;
    while radius < EDGE {
        radii.push(radius);
        radius += if radius < FLAT_FROM { (radius * COARSENING).max(FINEST) } else { radius * 0.4 };
    }
    let mut positions = vec![[0.0; 3]];
    for radius in &radii {
        positions.extend((0..SECTORS).map(|s| {
            let (sin, cos) = (s as f32 * COARSENING).sin_cos();
            [radius * cos, 0.0, radius * sin]
        }));
    }
    let vertex = |ring: u32, sector: u32| 1 + ring * SECTORS + sector % SECTORS;
    let mut indices = Vec::new();
    for s in 0..SECTORS {
        indices.extend([0, vertex(0, s + 1), vertex(0, s)]);
        for ring in 0..radii.len() as u32 - 1 {
            let (a, b) = (vertex(ring, s), vertex(ring, s + 1));
            let (c, d) = (vertex(ring + 1, s), vertex(ring + 1, s + 1));
            indices.extend([a, b, d, a, d, c]);
        }
    }
    let normals = vec![[0.0, 1.0, 0.0]; positions.len()];
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_indices(Indices::U32(indices))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faces_up_and_leaves_room_in_the_low_budget() {
        let mesh = mesh();
        let positions = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
        let Some(Indices::U32(indices)) = mesh.indices() else { panic!("expected u32 indices") };
        let triangles = indices.len() / 3;
        println!("{triangles} triangles");
        assert!(triangles < 130_000, "{triangles}");
        for t in indices.chunks(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(positions[i as usize]));
            assert!((b - a).cross(c - a).y > 0.0, "{a} {b} {c}");
        }
    }
}
