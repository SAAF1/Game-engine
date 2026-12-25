import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;
import bevy_render::{maths::quat_rotate, view::View};

struct Haze {
    /// Turns a direction in the world into one in the sky.
    rotation: vec4<f32>,
    nits: f32,
    /// How much of the light one metre takes away.
    density: f32,
    padding: vec2<f32>,
}

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var<uniform> haze: Haze;
@group(0) @binding(2) var depth: texture_depth_2d;
@group(0) @binding(3) var sky: texture_cube<f32>;
@group(0) @binding(4) var sky_sampler: sampler;

/// Blended over the picture: the color of the haze, and how much of it there is.
@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let distance_code = textureLoad(depth, vec2<i32>(in.position.xy), 0);
    if distance_code == 0.0 {
        discard; // The sky has its haze already.
    }
    let place = view.world_from_clip * vec4(in.uv * vec2(2.0, -2.0) + vec2(-1.0, 1.0), distance_code, 1.0);
    let away = place.xyz / place.w - view.world_position;
    let amount = 1.0 - exp(-length(away) * haze.density);
    // The sky 2 degrees above the horizon, in the direction one looks. Lower, the map blends into the sea.
    var ahead = normalize(vec3(away.x, 0.0, away.z) + vec3(1e-4, 0.0, 0.0));
    ahead = quat_rotate(haze.rotation, normalize(vec3(ahead.x, 0.035, ahead.z)));
    // Cubemaps are left-handed. The second level is smooth enough to hide clouds.
    let color = textureSampleLevel(sky, sky_sampler, ahead * vec3(1.0, 1.0, -1.0), 1.0).rgb;
    return vec4(color * haze.nits * view.exposure, amount);
}
