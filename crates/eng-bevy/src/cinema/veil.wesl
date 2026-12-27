// For a test in `tests.rs`: something black that brings its own haze, or leaves it to the haze pass.
import super::{air::Air, through_air::through_air};
import bevy_pbr::render::forward_io::VertexOutput;

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> air: Air;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    return through_air(air, vec4(0.0, 0.0, 0.0, 1.0), in.world_position.xyz);
}
