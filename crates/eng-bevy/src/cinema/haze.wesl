import super::air::{Air, light_left, sunlit};
import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;
import bevy_render::{maths::quat_rotate, view::View};

struct Haze {
    air: Air,
    /// Turns a direction in the world into one in the sky.
    rotation: vec4<f32>,
    nits: f32,
    drizzle: f32,
    /// Seconds.
    time: f32,
}

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var<uniform> terms: Haze;
/// Of everything drawn so far, also of shallow water, which leaves itself out of the depth that is drawn first.
@group(0) @binding(2) var depth: texture_depth_2d;
@group(0) @binding(3) var sky: texture_cube<f32>;
@group(0) @binding(4) var sky_sampler: sampler;

/// Light of the sky 2 degrees above the horizon, in the direction one looks. Lower, the map blends into the sea.
fn horizon(away: vec3<f32>) -> vec3<f32> {
    var ahead = normalize(vec3(away.x, 0.0, away.z) + vec3(1e-4, 0.0, 0.0));
    ahead = quat_rotate(terms.rotation, normalize(vec3(ahead.x, 0.035, ahead.z)));
    // Cubemaps are left-handed. The second level is smooth enough to hide clouds.
    return textureSampleLevel(sky, sky_sampler, ahead * vec3(1.0, 1.0, -1.0), 1.0).rgb * terms.air.tint * terms.nits * view.exposure;
}

fn spot(uv: vec2<f32>) -> vec2<f32> {
    return uv * vec2(2.0, -2.0) + vec2(-1.0, 1.0);
}

/// Smoothing over frames shakes the camera a little, and `view.world_from_clip` with it. This spot is where a steady camera
/// sees what the shaken one sees at `spot` without the shake.
fn steady(spot: vec2<f32>) -> vec2<f32> {
    let there = view.unjittered_clip_from_world * (view.world_from_clip * vec4(spot, 0.001, 1.0));
    return 2.0 * spot - there.xy / there.w;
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
        // The sky has its haze already. Only its lowest part runs into the color of the farthest sea, so no line parts them.
        let away = normalize(from_eye(spot(in.uv), 0.001));
        let low = max(away.y, 0.0) / terms.air.band;
        return vec4(horizon(away), exp(-low * low) * (1.0 - light_left(terms.air, vec3(20000.0, 0.0, 0.0))));
    }
    let away = from_eye(spot(in.uv), distance_code);
    let left = light_left(terms.air, away);
    // The sky behind has the sunlight already, so at the far end only its own color is left.
    let color = horizon(away) + sunlit(terms.air, normalize(away)) * view.exposure * left;
    return vec4(color, 1.0 - left);
}

fn random(at: vec2<i32>, seed: u32) -> f32 {
    var h = (u32(at.x) * 0x8da6b343u) ^ (u32(at.y) * 0xd8163841u) ^ (seed * 0xcb1ab31fu);
    h = (h ^ (h >> 15u)) * 0x2c1b3c6du;
    h = (h ^ (h >> 12u)) * 0x297a2d39u;
    h ^= h >> 15u;
    return f32(h >> 8u) / 16777216.0;
}

/// Fine rain, on a few upright cylinders around the eye. Each drop is a streak as long as it falls while a shutter is
/// open, a little brighter than what is behind it.
@fragment
fn drizzle(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    // Drawn after smoothing, so nothing would smooth the shake.
    let still = steady(spot(in.uv));
    let away = from_eye(still, 0.001);
    // How far one sees around the spot in the shaken depth, and how much each pixel there counts. One pixel alone would make
    // drops flicker at the edges of near things. The code is one over the distance.
    let place = (still * vec2(0.5, -0.5) + 0.5) * view.viewport.zw;
    let middle = vec2<i32>(floor(place));
    var seen: array<f32, 9>;
    var counts: array<f32, 9>;
    for (var i = 0; i < 9; i++) {
        let at = middle + vec2(i % 3 - 1, i / 3 - 1);
        let weight = saturate(1.5 - abs(vec2<f32>(at) + 0.5 - place)) * 0.5;
        seen[i] = length(away) * 0.001 / max(textureLoad(depth, at, 0), 1e-9);
        counts[i] = weight.x * weight.y;
    }
    let ray = normalize(away);
    let level = max(length(ray.xz), 0.05);
    // Radians a pixel covers.
    let pixel = 2.0 / (view.clip_from_view[1][1] * view.viewport.w);
    var amount = 0.0;
    // Nearer drops would be long, thick streaks, most of all through a long lens.
    var radius = 4.0;
    for (var layer = 0u; layer < 5u; layer++) {
        let reach = radius / level;
        var free = 0.0;
        for (var i = 0; i < 9; i++) {
            free += select(0.0, counts[i], reach < seen[i]);
        }
        if free > 0.0 {
            let height = view.world_position.y + reach * ray.y;
            // Wind leans it.
            let around = atan2(ray.x, ray.z) * radius + 0.12 * height;
            let width = 0.05 + 0.02 * f32(layer);
            let column = floor(around / width);
            let own = random(vec2(i32(column), i32(layer)), 1u);
            let spacing = 0.8;
            let fallen = height + terms.time * (4.5 + 1.5 * own) + own * spacing;
            let row = floor(fallen / spacing);
            let drop = vec2(i32(column), i32(row));
            if random(drop, 2u + layer) < 0.9 {
                let aside = abs(fract(around / width) - 0.15 - 0.7 * random(drop, 11u + layer)) * width;
                let along = abs(fract(fallen / spacing) - 0.5) * spacing;
                // Thinner than a pixel, it covers only part of it. Close to the lens it is out of focus.
                let thick = 0.0004;
                let shown = max(0.0022, 0.5 * pixel * reach);
                let across = saturate((shown - aside) / shown + 0.5) * thick / shown;
                amount += free * across * (1.0 - smoothstep(0.01, 0.03, along));
            }
        }
        radius *= 1.7;
    }
    return vec4(horizon(away) * 1.15, min(amount * terms.drizzle, 0.3));
}
