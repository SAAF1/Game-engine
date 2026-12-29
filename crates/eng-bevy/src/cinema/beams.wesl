// Sunbeams, and the glow around lamps: the light that dust and salt in the air near the camera send on to it, wherever no sail, mast or wall keeps
// the sun away. Worked out for a quarter of the dots, and laid over the picture by `join`.

import super::air::{Air, sunlit};
import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;
import bevy_pbr::{
    render::shadows::cloud_shade,
    render::mesh_view_bindings::{clustered_lights, globals, lights, view},
    render::mesh_view_types::POINT_LIGHT_FLAGS_SHADOWS_ENABLED_BIT,
    render::shadow_sampling::{sample_shadow_cubemap_hardware, sample_shadow_map_hardware},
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
    sun: u32,
    lamps: vec4<u32>,
    count: u32,
    dust: f32,
    rides: mat4x4<f32>,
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

/// The line of sight through a dot of the whole picture.
fn way_through(place: vec2<f32>) -> vec3<f32> {
    let spot = place / view.main_pass_viewport.zw * vec2(2.0, -2.0) + vec2(-1.0, 1.0);
    let ahead = view.world_from_clip * vec4(spot, 0.5, 1.0);
    return normalize(ahead.xyz / ahead.w - view.world_position);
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

/// The share of the light that each metre of a room's air sends on, on top of `thick`.
const DUSTY: f32 = 0.02;

const LAMP_STEPS: i32 = 6;

fn past_lamp(number: u32, from_lamp: vec3<f32>) -> f32 {
    let lamp = &clustered_lights.data[number];
    // Less than zero without shadows of its own: see `lamps/turns.rs`.
    if ((*lamp).flags & POINT_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) == 0u || (*lamp).spot_light_tan_angle < 0.0 {
        return 1.0;
    }
    let along = abs(from_lamp);
    let zw = -max(along.x, max(along.y, along.z)) * (*lamp).light_custom_data.xy + (*lamp).light_custom_data.zw;
    return sample_shadow_cubemap_hardware(from_lamp * vec3(1.0, 1.0, -1.0), zw.x / zw.y, number);
}

/// Candelas that a lamp lends to the air on the way to something solid, summed up over its metres. Light spreads with the
/// square of the distance, so equal steps are those of the angle seen from the lamp: Kulla and Fajardo, 2012.
fn around_lamp(number: u32, way: vec3<f32>, solid: f32, jitter: f32) -> vec3<f32> {
    let lamp = &clustered_lights.data[number];
    let place = (*lamp).position_radius.xyz;
    let nearest = dot(place - view.world_position, way);
    let aside = view.world_position + way * nearest - place;
    // Not less than the glass around the flame.
    let h = max(length(aside), max((*lamp).position_radius.w, 0.02));
    let fades = saturate(1.0 - h * h * (*lamp).color_inverse_square_range.w);
    if fades <= 0.0 {
        return vec3(0.0);
    }
    let first = atan(-nearest / h);
    let last = atan((solid - nearest) / h);
    var past = 0.0;
    for (var i = 0; i < LAMP_STEPS; i++) {
        let along = h * tan(mix(first, last, (f32(i) + jitter) / f32(LAMP_STEPS)));
        past += past_lamp(number, aside + way * along);
    }
    return (*lamp).color_inverse_square_range.rgb * (fades * fades * (last - first) / h * past / f32(LAMP_STEPS));
}

@fragment
fn shine(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let pixel = stands_for(vec2<i32>(in.position.xy));
    let way = way_through(vec2<f32>(pixel) + 0.5);
    // Metres along the way for each one straight ahead.
    let slant = 1.0 / max(dot(way, -view.world_from_view[2].xyz), 0.1);
    let solid = far_at(pixel) * slant;
    let jitter = interleaved_gradient_noise(in.position.xy, globals.frame_count);
    var light = vec3(0.0);
    for (var i = 0u; i < beams.count; i++) {
        light += around_lamp(beams.lamps[i], way, solid, jitter);
    }
    light *= 0.0795775 * (beams.thick + 0.3 * beams.dust * DUSTY) * view.exposure;
    if beams.sun != 0u && lights.n_directional_lights > 0u {
        light += in_sunlight(way, slant, min(solid, REACH), jitter);
    }
    return vec4(light, 1.0);
}

fn in_sunlight(way: vec3<f32>, slant: f32, end: f32, jitter: f32) -> vec3<f32> {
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
            // The air of a room is dustier.
            let dusty = beams.thick + beams.dust * DUSTY * exp(-far * far / 40.0);
            sum += lit * much * dusty * (next - before) * near * exp(-beams.thick * far);
        }
        before = next;
    }
    let sun = &lights.directional_lights[0];
    // `sunlit` only asks for the way to the sun and the light averaged over all directions.
    var air: Air;
    air.sun = (*sun).direction_to_light.xyz;
    air.glow = (*sun).color.rgb * (0.0795775 * view.exposure);
    // Clouds are far larger than what this reaches.
    return sunlit(air, way) * sum * cloud_shade(0u, view.world_position + way * (0.4 * end));
}

/// Metres between two specks of dust, and how often a line of sight is looked at. Each speck stays in the middle of its own
/// box, so with steps this long none is missed.
const APART: f32 = 0.15;
const LOOKS: i32 = 36;

/// Specks of dust that the sun or a lamp shines on, as far as an eye can make them out.
fn specks(way: vec3<f32>, solid: f32) -> vec3<f32> {
    let eye = (beams.rides * vec4(view.world_position, 1.0)).xyz;
    let along = (beams.rides * vec4(way, 0.0)).xyz;
    let dot_wide = 2.0 / (view.clip_from_view[1][1] * view.main_pass_viewport.w);
    let sun = &lights.directional_lights[0];
    var air: Air;
    air.sun = (*sun).direction_to_light.xyz;
    air.glow = (*sun).color.rgb;
    let from_sun = sunlit(air, way);
    var sum = vec3(0.0);
    var last = vec3(2147483647);
    for (var i = 0; i < LOOKS; i++) {
        let on = 0.25 + 0.6 * APART * f32(i);
        // A speck is at most a cell's diagonal from where its cell is met.
        if on > solid + 1.8 * APART {
            continue;
        }
        let cell = vec3<i32>(floor((eye + along * on) / APART));
        if all(cell == last) {
            continue;
        }
        last = cell;
        let luck = vec3(random(cell), random(cell + vec3(57, 0, 0)), random(cell + vec3(0, 91, 0)));
        // They wander, each at its own pace.
        let part = 0.5 + 0.2 * sin(6.2831853 * luck + globals.time * (0.15 + 0.35 * luck.yzx));
        let from_eye = (vec3<f32>(cell) + part) * APART - eye;
        let far = dot(from_eye, along);
        let wide = max(far, 0.25) * dot_wide;
        let aside = length(from_eye - along * far) / (1.2 * wide);
        if far < 0.25 || far > solid || aside >= 1.0 {
            continue;
        }
        let at = view.world_position + way * far;
        // Metres across: most are tiny.
        let size = mix(0.0001, 0.0006, luck.x * luck.x * luck.x * luck.x);
        var light = vec3(0.0);
        if beams.sun != 0u && lights.n_directional_lights > 0u {
            light = from_sun * in_sun(at, dot(way, -view.world_from_view[2].xyz) * far);
        }
        for (var j = 0u; j < beams.count; j++) {
            let lamp = &clustered_lights.data[beams.lamps[j]];
            let apart = at - (*lamp).position_radius.xyz;
            let square = max(dot(apart, apart), 0.01);
            let fades = saturate(1.0 - square * (*lamp).color_inverse_square_range.w);
            light += (*lamp).color_inverse_square_range.rgb * (fades * fades / square * past_lamp(beams.lamps[j], apart));
        }
        let share = size * size / (wide * wide) * (1.0 - aside * aside);
        sum += light * share * saturate(2.0 * (3.4 - far) / 3.4);
    }
    return sum * (0.0795775 * SPARKLE * beams.dust * view.exposure);
}

/// Specks as wide as a hair send light on far more strongly than haze does. By eye.
const SPARKLE: f32 = 50.0;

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
    var light = sum / weight;
    // Without any glow in the air, nothing shines on dust either.
    if beams.dust > 0.0 && any(light > vec3(0.0)) {
        let way = way_through(vec2<f32>(pixel) + 0.5);
        light += specks(way, far_at(pixel) / max(dot(way, -view.world_from_view[2].xyz), 0.1));
    }
    return vec4(light, 0.0);
}
