import bevy_pbr::render::{forward_io::VertexOutput, mesh_view_bindings::globals};

/// Only for a test: a checkerboard that swaps its colors with every picture, which no motion vector can tell. Its right half
/// says so, as water does. Not grey: smoothing compares hues too, and between greys these differ only by rounding errors.
@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let odd = (u32(in.position.x) + u32(in.position.y) + globals.frame_count) % 2u;
    return vec4(mix(vec3(0.1, 0.2, 0.3), vec3(0.6, 0.6, 0.5), f32(odd)), select(1.0, 2.0, in.position.x > 64.0));
}
