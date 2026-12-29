// Sunbeams: the sunlight that dust and salt in the air near the camera send on to it, wherever no sail, mast or wall keeps
// the sun away. Worked out for a quarter of the dots, and laid over the picture by `join`.

import super::air::{Air, sunlit};
import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;
import bevy_pbr::{
    render::shadows::cloud_shade,
    render::mesh_view_bindings::{globals, lights, view},
    render::shadow_sampling::sample_shadow_map_hardware,
    render::shadows::{get_cascade_index, world_to_directional_light_local},
    render::utils::interleaved_gradient_noise,
};

struct Beams {
    /// The share of the light that a metre of air sends on.
    thick: f32,
    /// How uneven the air is, from 0 to 1.
    uneven: f32,
    /// Where Bevy's (0, 0, 0) lies in the air, in metres.
    origin: vec3<f32>,
}

@group(1) @binding(0) var<uniform> beams: Beams;
/// Of everything that isn't see-through.
@group(1) @binding(1) var depth: texture_depth_2d;
@group(1) @binding(2) var small: texture_2d<f32>;

/// Metres, thinning out towards the end. Farther air is left to the haze: more of it only washes out sky and sea.
const REACH: f32 = 35.0;
const STEPS: i32 = 16;

/// The dot of the whole picture that one of the small one stands for.
fn stands_for(texel: vec2<i32>) -> vec2<i32> {
    return texel * 2 + ((vec2(texel.y, texel.x) + i32(globals.frame_count)) & vec2(1));
}

fn far_at(pixel: vec2<i32>) -> f32 {
    let most = vec2<i32>(textureDimensions(depth)) - 1;
    let code = textureLoad(depth, clamp(pixel, vec2(0), most), 0);
    return min(view.clip_from_view[3][2] / max(code, 1e-6), 1000.0);
}

fn random(at: vec3<i32>) -> f32 {
    var h = (u32(at.x) * 0x8da6b343u) ^ (u32(at.y) * 0xd8163841u) ^ (u32(at.z) * 0xcb1ab31fu);
    h = (h ^ (h >> 15u)) * 0x2c1b3c6du;
    h = (h ^ (h >> 12u)) * 0x297a2d39u;
    h ^= h >> 15u;
    return f32(h >> 8u) / 16777216.0;
}

/// Smooth, from 0 to 1.
fn wisps(at: vec3<f32>) -> f32 {
    let cell = vec3<i32>(floor(at));
    var part = fract(at);
    part = part * part * (3.0 - 2.0 * part);
    var sum = 0.0;
    for (var i = 0; i < 8; i++) {
        let on = vec3(i & 1, (i >> 1u) & 1, i >> 2u);
        let share = mix(1.0 - part, part, vec3<f32>(on));
        sum += share.x * share.y * share.z * random(cell + on);
    }
    return sum;
}

fn in_sun(at: vec3<f32>, deep: f32) -> f32 {
    let map = get_cascade_index(0u, -deep);
    let light = &lights.directional_lights[0];
    if map >= (*light).num_cascades {
        return 1.0;
    }
    let place = world_to_directional_light_local(0u, map, vec4(at, 1.0));
    if place.w == 0.0 {
        return 1.0;
    }
    return sample_shadow_map_hardware(place.xy, place.z, i32((*light).depth_texture_base_index + map));
}

@fragment
fn shine(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    if lights.n_directional_lights == 0u {
        return vec4(0.0);
    }
    let pixel = stands_for(vec2<i32>(in.position.xy));
    let spot = (vec2<f32>(pixel) + 0.5) / view.main_pass_viewport.zw * vec2(2.0, -2.0) + vec2(-1.0, 1.0);
    let ahead = view.world_from_clip * vec4(spot, 0.5, 1.0);
    let way = normalize(ahead.xyz / ahead.w - view.world_position);
    // Metres along the way for each one straight ahead.
    let slant = 1.0 / max(dot(way, -view.world_from_view[2].xyz), 0.1);
    let end = min(far_at(pixel) * slant, REACH);
    let jitter = interleaved_gradient_noise(in.position.xy, globals.frame_count);
    var sum = 0.0;
    var before = 0.0;
    for (var i = 0; i < STEPS; i++) {
        // Shorter ones first: beams close by are the sharpest.
        let part = f32(i + 1) / f32(STEPS);
        let next = end * part * sqrt(part);
        let far = mix(before, next, jitter);
        let at = view.world_position + way * far;
        let lit = in_sun(at, far / slant);
        if lit > 0.0 {
            let much = mix(1.0, 2.0 * wisps((at + beams.origin) * vec3(0.5, 0.8, 0.5)), beams.uneven);
            let near = 1.0 - (far * far) / (REACH * REACH);
            sum += lit * much * (next - before) * near * exp(-beams.thick * far);
        }
        before = next;
    }
    let sun = &lights.directional_lights[0];
    // `sunlit` only asks for the way to the sun and the light averaged over all directions.
    var air: Air;
    air.sun = (*sun).direction_to_light.xyz;
    air.glow = (*sun).color.rgb * (0.0795775 * beams.thick * view.exposure);
    // Clouds are far larger than what this reaches.
    return vec4(sunlit(air, way) * sum * cloud_shade(0u, view.world_position + way * (0.4 * end)), 1.0);
}

/// Of the dots around, those count that are as far away as this one.
@fragment
fn join(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let pixel = vec2<i32>(in.position.xy);
    let middle = vec2<i32>(floor(in.position.xy * 0.5));
    let most = vec2<i32>(textureDimensions(small)) - 1;
    let here = min(far_at(pixel), REACH);
    var sum = vec3(0.0);
    var weight = 0.0;
    for (var i = 0; i < 9; i++) {
        let on = vec2(i % 3, i / 3) - 1;
        let texel = clamp(middle + on, vec2(0), most);
        let apart = abs(min(far_at(stands_for(texel)), REACH) - here) / here;
        let counts = (1.0 - 0.3 * f32(dot(on, on))) / (0.03 + apart);
        sum += textureLoad(small, texel, 0).rgb * counts;
        weight += counts;
    }
    return vec4(sum / weight, 0.0);
}
