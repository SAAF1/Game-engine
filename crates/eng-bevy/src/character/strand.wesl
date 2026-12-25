// Hair as single strands, for men close to the camera.
import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput, decompress_vertex},
    mesh_functions,
    mesh_view_bindings::view,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    skinning,
    view_transformations::position_world_to_clip,
};
import super::ribbon::ribbon;
import super::shine::shine;
import super::strands::{card_of, fill, noise};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> settings: vec4<f32>;  // full, white shine, coloured shine, from behind

struct Drawn {
    @location(0) color: vec4<f32>,
    @if(MULTISAMPLED)
    @builtin(sample_mask) mask: u32,
}

@vertex
fn vertex(packed: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let v = decompress_vertex(packed, packed.instance_index);
    @if(SKINNED)
    let place = skinning::skin_model(v.joint_indices, v.joint_weights, packed.instance_index);
    @if(!SKINNED)
    let place = mesh_functions::get_world_from_local(packed.instance_index);
    let middle = mesh_functions::mesh_position_local_to_world(place, vec4(v.position, 1.0));
    @if(SKINNED)
    out.world_normal = skinning::skin_normals(place, v.normal);
    @if(!SKINNED)
    out.world_normal = mesh_functions::mesh_normal_local_to_world(v.normal, packed.instance_index);
    let along = normalize((place * vec4(v.tangent.xyz, 0.0)).xyz);
    let edge = ribbon(middle.xyz, along, v.tangent.w, v.uv.y * 0.001);
    out.world_position = vec4(middle.xyz + edge.aside, 1.0);
    out.position = position_world_to_clip(out.world_position.xyz);
    out.world_tangent = vec4(along, v.tangent.w);
    out.uv = vec2(v.uv.x, edge.share);
    out.color = v.color;
    @if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = packed.instance_index;
    @if(VISIBILITY_RANGE_DITHER)
    out.visibility_range_dither = mesh_functions::get_visibility_range_dither_level(
        packed.instance_index, mesh_functions::get_world_from_local(packed.instance_index)[3]);
    return out;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> Drawn {
    let card = card_of(in.color);
    let mask = fill(in.uv.y, noise(in.position.xy, card));
    if mask == 0u {
        discard;
    }
    var p = pbr_input_from_standard_material(in, is_front);
    p.material.base_color.a = 1.0;
    let along = normalize(in.world_tangent.xyz);
    // The ribbon stands for a round thread, and the thread for one of many that cover a round head.
    let facing = normalize(p.V - along * dot(p.V, along));
    let bent = saturate(1.0 - in.world_tangent.w * in.world_tangent.w);
    let round = normalize(facing * sqrt(bent) + cross(along, facing) * in.world_tangent.w);
    p.world_normal = normalize(in.world_normal);
    p.N = normalize(p.world_normal + round);
    var color = apply_pbr_lighting(p);
    if settings.x > 0.5 {
        let tone = 0.5 + (card - 0.5) * 0.3;
        // Single hairs line up better than cards, so their shine is clearer.
        let clearer = settings * vec4(1.0, 2.4, 1.4, 1.0);
        color = vec4(color.rgb + shine(p, along, (card - 0.5) * 0.2, tone, clearer) * view.exposure, color.a);
    }
    var out: Drawn;
    @if(MULTISAMPLED)
    out.mask = mask;
    out.color = main_pass_post_lighting_processing(p, color);
    return out;
}
