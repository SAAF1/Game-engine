// Single strands in shadows. A shadow map can't be half dark, so a faint strand fills some of its pixels.
import bevy_pbr::{
    prepass::io::{VertexOutput},
    render::{
        mesh_bindings::mesh,
        mesh_functions,
        morph,
        pbr_prepass_functions::calculate_motion_vector,
        skinning,
        view_transformations::position_world_to_clip,
    },
};
import super::common::way;
import super::ribbon::{covered, ribbon};
import super::strands::{card_of, fill, noise};

// Bevy leaves out normals and directions where only depth is wanted, but a ribbon can't be drawn without
// its direction. `surface.rs` asks for all of these.
struct Point {
    @builtin(instance_index) instance_index: u32,
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(3) normal: vec3<f32>,
    @location(4) tangent: vec4<f32>,
    @if(SKINNED)
    @location(5) joint_indices: vec4<u32>,
    @if(SKINNED)
    @location(6) joint_weights: vec4<f32>,
    @location(7) color: vec4<f32>,
    @if(MORPH_TARGETS)
    @builtin(vertex_index) index: u32,
}

struct Depth {
    @if(MULTISAMPLED)
    @builtin(sample_mask) mask: u32,
    @if(NORMAL_PREPASS)
    @location(0) normal: vec4<f32>,
    @if(MOTION_VECTOR_PREPASS)
    @location(1) motion_vector: vec2<f32>,
    @if(UNCLIPPED_DEPTH_ORTHO_EMULATION)
    @builtin(frag_depth) frag_depth: f32,
}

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
fn vertex(point: Point) -> VertexOutput {
    var out: VertexOutput;
    var v = point;
    // Only the argument itself has the right numbers on DirectX: a copy loses where the draw starts (naga #2416).
    let instance = point.instance_index;
    @if(MORPH_TARGETS)
    v.position = with_shapes(v.position, point.index, instance);
    @if(SKINNED)
    let place = skinning::skin_model(v.joint_indices, v.joint_weights, instance);
    @if(!SKINNED)
    let place = mesh_functions::get_world_from_local(instance);
    let middle = mesh_functions::mesh_position_local_to_world(place, vec4(v.position, 1.0));
    let along = way((place * vec4(v.tangent.xyz, 0.0)).xyz);
    let edge = ribbon(middle.xyz, along, v.tangent.w, v.uv.y * 0.001);
    out.world_position = vec4(middle.xyz + edge.aside, 1.0);
    out.position = position_world_to_clip(out.world_position.xyz);
    @if(UNCLIPPED_DEPTH_ORTHO_EMULATION) {
        out.unclipped_depth = out.position.z;
        out.position.z = min(out.position.z, 1.0);
    }
    out.uv = vec2(edge.half, edge.share);
    // Shadows have no directions to pass on; the soft edge doesn't matter there, only the strand's middle.
    out.color = v.color;
    @if(NORMAL_PREPASS_OR_DEFERRED_PREPASS) {
        @if(SKINNED)
        out.world_normal = skinning::skin_normals(place, v.normal);
        @if(!SKINNED)
        out.world_normal = mesh_functions::mesh_normal_local_to_world(v.normal, instance);
        out.world_tangent = vec4(along, v.tangent.w);
    }
    @if(MOTION_VECTOR_PREPASS) {
        @if(SKINNED && HAS_PREVIOUS_SKIN)
        let before = skinning::skin_prev_model(v.joint_indices, v.joint_weights, instance);
        @if(!(SKINNED && HAS_PREVIOUS_SKIN))
        let before = mesh_functions::get_previous_world_from_local(instance);
        let middle_before = mesh_functions::mesh_position_local_to_world(before, vec4(v.position, 1.0));
        out.previous_world_position = vec4(middle_before.xyz + edge.aside, 1.0);
    }
    @if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = instance;
    @if(VISIBILITY_RANGE_DITHER)
    out.visibility_range_dither = mesh_functions::get_visibility_range_dither_level(
        instance, mesh_functions::get_world_from_local(instance)[3]);
    return out;
}

fn hair_here(in: VertexOutput) -> u32 {
    return fill(covered(0.0, in.uv.x, in.uv.y) * 0.5, noise(in.position.xy, card_of(in.color)));
}

@if(NORMAL_PREPASS || MOTION_VECTOR_PREPASS || UNCLIPPED_DEPTH_ORTHO_EMULATION || MULTISAMPLED)
@fragment
fn fragment(in: VertexOutput) -> Depth {
    let mask = hair_here(in);
    if mask == 0u {
        discard;
    }
    var out: Depth;
    @if(MULTISAMPLED)
    out.mask = mask;
    @if(NORMAL_PREPASS)
    out.normal = vec4(normalize(in.world_normal) * 0.5 + 0.5, 1.0);
    @if(MOTION_VECTOR_PREPASS)
    out.motion_vector = calculate_motion_vector(in.world_position, in.previous_world_position);
    @if(UNCLIPPED_DEPTH_ORTHO_EMULATION)
    out.frag_depth = in.unclipped_depth;
    return out;
}
@else
@fragment
fn fragment(in: VertexOutput) {
    if hair_here(in) == 0u {
        discard;
    }
}
