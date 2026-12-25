// Hair in the depth pass and in shadows.
import bevy_pbr::prepass::io::VertexOutput;
import bevy_pbr::render::pbr_prepass_functions::calculate_motion_vector;
import super::strands::{card_of, samples};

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

fn hair_here(in: VertexOutput) -> u32 {
    var card = 0.0;
    @if(VERTEX_COLORS)
    card = card_of(in.color);
    return samples(in.position.xy, in.uv, card);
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
