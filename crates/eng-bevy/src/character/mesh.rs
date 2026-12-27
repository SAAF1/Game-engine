//! Hair needs to know which way its strands run.

use bevy::{
    mesh::{Indices, VertexAttributeValues},
    prelude::*,
    render::render_resource::PrimitiveTopology,
};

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

pub fn is_lines(mesh: &Mesh) -> bool {
    mesh.primitive_topology() == PrimitiveTopology::LineList
}

/// Single hairs come as lines, to keep files small. `ribbon.wesl` wants every point twice, with the hair's direction and
/// the edge of the ribbon, -1 or 1, as its tangent.
pub fn make_ribbons(mesh: &mut Mesh) {
    let (Some(VertexAttributeValues::Float32x3(at)), Some(indices)) =
        (mesh.attribute(Mesh::ATTRIBUTE_POSITION), mesh.indices())
    else {
        warn!("a mesh of single hairs has no positions or indices, so they stay lines");
        return;
    };
    let lines: Vec<u32> = indices.iter().map(|i| i as u32).collect();
    let mut along = vec![Vec3::ZERO; at.len()];
    let mut triangles = Vec::with_capacity(lines.len() * 3);
    for piece in lines.chunks_exact(2) {
        let (a, b) = (piece[0], piece[1]);
        let way = (Vec3::from(at[b as usize]) - Vec3::from(at[a as usize])).normalize_or_zero();
        along[a as usize] += way;
        along[b as usize] += way;
        triangles.extend([2 * a, 2 * a + 1, 2 * b, 2 * a + 1, 2 * b + 1, 2 * b]);
    }
    let tangents: Vec<[f32; 4]> = along
        .iter()
        .flat_map(|way| {
            let way = way.normalize_or(Vec3::Y);
            [way.extend(1.0).to_array(), way.extend(-1.0).to_array()]
        })
        .collect();
    let twice = (0..at.len() as u32).flat_map(|i| [i, i]).collect();
    // Copies each point for every time it is named.
    mesh.insert_indices(Indices::U32(twice));
    mesh.duplicate_vertices();
    let ribbons = Mesh::new(PrimitiveTopology::TriangleList, mesh.asset_usage);
    let mut old = std::mem::replace(mesh, ribbons);
    // Without them a man who bends or lies down is culled as if he stood.
    mesh.set_skinned_mesh_bounds(old.skinned_mesh_bounds().cloned());
    for (attribute, _) in old.attributes().map(|(a, v)| (*a, v.len())).collect::<Vec<_>>() {
        if let Some(values) = old.remove_attribute(attribute) {
            mesh.insert_attribute(attribute, values);
        }
    }
    mesh.insert_attribute(Mesh::ATTRIBUTE_TANGENT, tangents);
    mesh.insert_indices(Indices::U32(triangles));
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::asset::RenderAssetUsages;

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

    #[test]
    fn a_line_becomes_a_ribbon() {
        let mut hair = Mesh::new(PrimitiveTopology::LineList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0., 0., 0.], [0., 1., 0.], [1., 1., 0.]])
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0., 5.], [0.5, 4.], [1., 3.]])
            .with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_INDEX, VertexAttributeValues::Uint16x4(vec![[0; 4]; 3]))
            .with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, vec![[1., 0., 0., 0.]; 3])
            .with_inserted_indices(Indices::U16(vec![0, 1, 1, 2]))
            .with_generated_skinned_mesh_bounds()
            .unwrap();
        let bounds = hair.skinned_mesh_bounds().cloned();
        make_ribbons(&mut hair);
        assert!(bounds.is_some() && hair.skinned_mesh_bounds() == bounds.as_ref());
        assert!(!is_lines(&hair));
        assert_eq!((hair.count_vertices(), hair.indices().unwrap().len()), (6, 12));
        let Some(VertexAttributeValues::Float32x4(way)) = hair.attribute(Mesh::ATTRIBUTE_TANGENT) else { panic!() };
        assert_eq!((way[0], way[1]), ([0., 1., 0., 1.], [0., 1., 0., -1.]));
        assert!((way[2][0] - way[2][1]).abs() < 1e-6, "{:?}", way[2]);
        let Some(VertexAttributeValues::Float32x2(uv)) = hair.attribute(Mesh::ATTRIBUTE_UV_0) else { panic!() };
        assert_eq!((uv[2], uv[3]), ([0.5, 4.], [0.5, 4.]));
    }
}
