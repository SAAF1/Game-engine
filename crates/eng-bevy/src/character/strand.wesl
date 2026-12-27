// Hair as single strands, for men close to the camera.
import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput, decompress_vertex},
    mesh_bindings::mesh,
    mesh_functions,
    mesh_view_bindings::view,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    morph,
    skinning,
    view_transformations::position_world_to_clip,
};
import super::common::way;
import super::dyes::{Dyes, choice, dyed};
import super::ribbon::{covered, ribbon};
import super::shine::shine;
import super::strands::card_of;

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> settings: vec4<f32>;  // full, white shine, coloured shine, from behind
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var<uniform> dyes: Dyes;

// Lashes and brows go where the face goes.
@if(MORPH_TARGETS)
fn with_shapes(at: vec3<f32>, vertex: u32, instance: u32) -> vec3<f32> {
    var moved = at;
    let first = mesh[instance].first_vertex_index;
    let shapes = mesh[instance].morph_descriptor_index;
    for (var i = 0u; i < morph::layer_count(shapes); i++) {
        let weight = morph::weight_at(i, shapes);
        if weight != 0.0 {
            moved += weight * morph::morph_position(vertex - first, i, shapes);
        }
    }
    return moved;
}

@vertex
fn vertex(packed: Vertex) -> VertexOutput {
    var out: VertexOutput;
    var v = decompress_vertex(packed, packed.instance_index);
    @if(MORPH_TARGETS)
    v.position = with_shapes(v.position, packed.index, packed.instance_index);
    @if(SKINNED)
    let place = skinning::skin_model(v.joint_indices, v.joint_weights, packed.instance_index);
    @if(!SKINNED)
    let place = mesh_functions::get_world_from_local(packed.instance_index);
    let middle = mesh_functions::mesh_position_local_to_world(place, vec4(v.position, 1.0));
    @if(SKINNED)
    out.world_normal = skinning::skin_normals(place, v.normal);
    @if(!SKINNED)
    out.world_normal = mesh_functions::mesh_normal_local_to_world(v.normal, packed.instance_index);
    let along = way((place * vec4(v.tangent.xyz, 0.0)).xyz);
    let edge = ribbon(middle.xyz, along, v.tangent.w, v.uv.y * 0.001);
    out.world_position = vec4(middle.xyz + edge.aside, 1.0);
    out.position = position_world_to_clip(out.world_position.xyz);
    out.world_tangent = vec4(along, v.tangent.w);
    out.uv = vec2(edge.half, edge.share);
    out.color = v.color;
    @if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = packed.instance_index;
    @if(VISIBILITY_RANGE_DITHER)
    out.visibility_range_dither = mesh_functions::get_visibility_range_dither_level(
        packed.instance_index, mesh_functions::get_world_from_local(packed.instance_index)[3]);
    return out;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> @location(0) vec4<f32> {
    let card = card_of(in.color);
    let cover = covered(in.world_tangent.w, in.uv.x, in.uv.y);
    if cover < 0.004 {
        discard;
    }
    var p = pbr_input_from_standard_material(in, is_front);
    let man = mesh_functions::get_tag(in.instance_index);
    p.material.base_color = vec4(dyed(p.material.base_color.rgb, dyes.about, dyes.colors[choice(dyes.about, man)], man), cover);
    let along = way(in.world_tangent.xyz);
    // The ribbon stands for a round thread, and the thread for one of many that cover a round head.
    let facing = way(p.V - along * dot(p.V, along));
    let bent = saturate(1.0 - in.world_tangent.w * in.world_tangent.w);
    let round = way(facing * sqrt(bent) + cross(along, facing) * in.world_tangent.w);
    p.world_normal = normalize(in.world_normal);
    p.N = way(p.world_normal + round);
    var color = apply_pbr_lighting(p);
    if settings.x > 0.5 {
        let tone = 0.5 + (card - 0.5) * 0.3;
        // Single hairs line up better than cards, so their shine is clearer.
        let clearer = settings * vec4(1.0, 2.4, 1.4, 1.0);
        color = vec4(color.rgb + shine(p, along, (card - 0.5) * 0.2, tone, clearer) * view.exposure, color.a);
    }
    return main_pass_post_lighting_processing(p, color);
}
