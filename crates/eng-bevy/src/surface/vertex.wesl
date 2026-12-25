// Bevy's own vertex shader for meshes (0.20.1, mesh.wesl), except that thin ropes get stouter. Without morph targets.
import super::thin::stouter;
import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput, decompress_vertex},
    mesh_functions,
    skinning,
    view_transformations::position_world_to_clip,
};

@vertex
fn vertex(packed: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let vertex = decompress_vertex(packed, packed.instance_index);
@if(SKINNED)
    let place = skinning::skin_model(vertex.joint_indices, vertex.joint_weights, packed.instance_index);
@else
    let place = mesh_functions::get_world_from_local(packed.instance_index);

@if(VERTEX_NORMALS && SKINNED)
    out.world_normal = skinning::skin_normals(place, vertex.normal);
@if(VERTEX_NORMALS && !SKINNED)
    out.world_normal = mesh_functions::mesh_normal_local_to_world(vertex.normal, packed.instance_index);

    out.world_position = mesh_functions::mesh_position_local_to_world(place, vec4(vertex.position, 1.0));
@if(VERTEX_NORMALS && VERTEX_UVS_B)
    out.world_position += vec4(out.world_normal * stouter(out.world_position.xyz, vertex.uv_b.y), 0.0);
    out.position = position_world_to_clip(out.world_position.xyz);

@if(VERTEX_UVS_A)
    out.uv = vertex.uv;
@if(VERTEX_UVS_B)
    out.uv_b = vertex.uv_b;
@if(VERTEX_TANGENTS)
    out.world_tangent = mesh_functions::mesh_tangent_local_to_world(place, vertex.tangent, packed.instance_index);
@if(VERTEX_COLORS)
    out.color = vertex.color;
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = packed.instance_index;
@if(VISIBILITY_RANGE_DITHER)
    out.visibility_range_dither = mesh_functions::get_visibility_range_dither_level(
        packed.instance_index, mesh_functions::get_world_from_local(packed.instance_index)[3]);
    return out;
}
