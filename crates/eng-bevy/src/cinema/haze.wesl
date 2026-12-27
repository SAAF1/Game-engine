import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;
import bevy_render::{maths::quat_rotate, view::View};

struct Haze {
    /// Turns a direction in the world into one in the sky.
    rotation: vec4<f32>,
    nits: f32,
    /// How much of the light one metre takes away.
    density: f32,
    /// Metres that stay free of haze.
    clear: f32,
}

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var<uniform> terms: Haze;
@group(0) @binding(2) var depth: texture_depth_2d;
@group(0) @binding(3) var sky: texture_cube<f32>;
@group(0) @binding(4) var sky_sampler: sampler;

/// Light of the sky 2 degrees above the horizon, in the direction one looks. Lower, the map blends into the sea.
fn horizon(away: vec3<f32>) -> vec3<f32> {
    var ahead = normalize(vec3(away.x, 0.0, away.z) + vec3(1e-4, 0.0, 0.0));
    ahead = quat_rotate(terms.rotation, normalize(vec3(ahead.x, 0.035, ahead.z)));
    // Cubemaps are left-handed. The second level is smooth enough to hide clouds.
    return textureSampleLevel(sky, sky_sampler, ahead * vec3(1.0, 1.0, -1.0), 1.0).rgb * terms.nits * view.exposure;
}

fn spot(uv: vec2<f32>) -> vec2<f32> {
    return uv * vec2(2.0, -2.0) + vec2(-1.0, 1.0);
}

fn from_eye(spot: vec2<f32>, distance_code: f32) -> vec3<f32> {
    let place = view.world_from_clip * vec4(spot, distance_code, 1.0);
    return place.xyz / place.w - view.world_position;
}

/// Blended over the picture: the color of the haze, and how much of it there is.
@fragment
fn haze(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let distance_code = textureLoad(depth, vec2<i32>(in.position.xy), 0);
    if distance_code == 0.0 {
        discard; // The sky has its haze already.
    }
    let away = from_eye(spot(in.uv), distance_code);
    return vec4(horizon(away), 1.0 - exp(-max(length(away) - terms.clear, 0.0) * terms.density));
}
