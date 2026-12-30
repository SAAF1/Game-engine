import bevy_pbr::render::{forward_io::VertexOutput, mesh_view_bindings::globals};

/// Only for a test: an even board where a single pixel is no number, as a mistake in some shader would leave it. The shader
/// compiler can't know, because it depends on the picture.
@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let here = all(vec2<u32>(in.position.xy) == vec2(40u, 40u));
    return vec4(select(vec3(0.5), vec3(bitcast<f32>(0x7fc00000u + globals.frame_count)), here), 1.0);
}
