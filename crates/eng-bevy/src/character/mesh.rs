//! Hair needs to know which way its strands run.

use bevy::{mesh::VertexAttributeValues, prelude::*};

/// Stores tangents so that the bitangent, `cross(normal, tangent) * w`, points from root to tip.
/// On hair cards the texture's v runs that way.
pub fn add_strand_directions(mesh: &mut Mesh) {
    if mesh.contains_attribute(Mesh::ATTRIBUTE_TANGENT) {
        return;
    }
    let (
        Some(VertexAttributeValues::Float32x3(at)),
        Some(VertexAttributeValues::Float32x3(normals)),
        Some(VertexAttributeValues::Float32x2(uv)),
        Some(indices),
    ) = (
        mesh.attribute(Mesh::ATTRIBUTE_POSITION),
        mesh.attribute(Mesh::ATTRIBUTE_NORMAL),
        mesh.attribute(Mesh::ATTRIBUTE_UV_0),
        mesh.indices(),
    )
    else {
        warn!("a hair mesh has no positions, normals, texture coordinates or indices; its shine will be wrong");
        return;
    };
    let mut along = vec![Vec3::ZERO; at.len()];
    let corners: Vec<usize> = indices.iter().collect();
    for triangle in corners.chunks_exact(3) {
        let [a, b, c] = [triangle[0], triangle[1], triangle[2]];
        let (p, q) = (Vec3::from(at[b]) - Vec3::from(at[a]), Vec3::from(at[c]) - Vec3::from(at[a]));
        let (s, t) = (Vec2::from(uv[b]) - Vec2::from(uv[a]), Vec2::from(uv[c]) - Vec2::from(uv[a]));
        // How position changes with v while u stays.
        let direction = (q * s.x - p * t.x) * (s.x * t.y - t.x * s.y).signum();
        for corner in [a, b, c] {
            along[corner] += direction;
        }
    }
    let tangents: Vec<[f32; 4]> = along
        .iter()
        .zip(normals)
        .map(|(strand, normal)| {
            let normal = Vec3::from(*normal);
            strand.cross(normal).try_normalize().unwrap_or(normal.any_orthonormal_vector()).extend(1.0).to_array()
        })
        .collect();
    mesh.insert_attribute(Mesh::ATTRIBUTE_TANGENT, tangents);
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::{asset::RenderAssetUsages, mesh::Indices, render::render_resource::PrimitiveTopology};

    #[test]
    fn strands_run_from_root_to_tip() {
        // A card hanging down: v grows towards -Y. One half has its texture mirrored.
        for (left, right) in [(0.0, 1.0), (1.0, 0.0)] {
            let mut card = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
                .with_inserted_attribute(
                    Mesh::ATTRIBUTE_POSITION,
                    vec![[0., 1., 0.], [1., 1., 0.], [1., 0., 0.], [0., 0., 0.]],
                )
                .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 0., 1.]; 4])
                .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[left, 0.], [right, 0.], [right, 1.], [left, 1.]])
                .with_inserted_indices(Indices::U16(vec![0, 3, 2, 0, 2, 1]));
            add_strand_directions(&mut card);
            let Some(VertexAttributeValues::Float32x4(tangents)) = card.attribute(Mesh::ATTRIBUTE_TANGENT) else {
                panic!("no tangents were made");
            };
            for t in tangents {
                let strand = Vec3::Z.cross(Vec3::new(t[0], t[1], t[2])) * t[3];
                assert!(strand.distance(Vec3::NEG_Y) < 1e-5, "{strand}");
            }
        }
    }
}
