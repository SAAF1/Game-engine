import bevy_core_pipeline::{
    fullscreen_vertex_shader::FullscreenVertexOutput,
    tonemapping::{screen_space_dither, tone_mapping},
};
import bevy_render::view::View;

/// Glow, tones, sharpness, darker corners and grain at once. See `last.rs` and `finish.wesl`.

struct Last {
    grain: f32,
    corners: f32,
    sharpness: f32,
    frame: u32,
    glow: f32,
}

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var<uniform> last: Last;
@group(0) @binding(2) var picture: texture_2d<f32>;
/// The coarser half of the glow. Its finest level is still far coarser than the picture.
@group(0) @binding(3) var glow: texture_2d<f32>;
@group(0) @binding(4) var smooth_sampler: sampler;
@group(0) @binding(5) var dt_lut_texture: texture_3d<f32>;
@group(0) @binding(6) var dt_lut_sampler: sampler;

fn glowing(uv: vec2<f32>) -> vec3<f32> {
    let step = 1.0 / vec2<f32>(textureDimensions(glow));
    var sum = textureSampleLevel(glow, smooth_sampler, uv, 0.0).rgb * 0.25;
    sum += textureSampleLevel(glow, smooth_sampler, uv + vec2(step.x, 0.0), 0.0).rgb * 0.125;
    sum += textureSampleLevel(glow, smooth_sampler, uv - vec2(step.x, 0.0), 0.0).rgb * 0.125;
    sum += textureSampleLevel(glow, smooth_sampler, uv + vec2(0.0, step.y), 0.0).rgb * 0.125;
    sum += textureSampleLevel(glow, smooth_sampler, uv - vec2(0.0, step.y), 0.0).rgb * 0.125;
    sum += textureSampleLevel(glow, smooth_sampler, uv + step, 0.0).rgb * 0.0625;
    sum += textureSampleLevel(glow, smooth_sampler, uv - step, 0.0).rgb * 0.0625;
    sum += textureSampleLevel(glow, smooth_sampler, uv + vec2(step.x, -step.y), 0.0).rgb * 0.0625;
    sum += textureSampleLevel(glow, smooth_sampler, uv - vec2(step.x, -step.y), 0.0).rgb * 0.0625;
    return sum;
}

/// A pixel with the glow around it and with film's tones. The glow is the same for its neighbors.
fn pixel(at: vec2<i32>, shine: vec3<f32>) -> vec3<f32> {
    let most = vec2<i32>(textureDimensions(picture)) - 1;
    let color = mix(textureLoad(picture, clamp(at, vec2(0), most), 0).rgb, shine, last.glow);
@if(TONES)
    return tone_mapping(vec4(color, 1.0), view.color_grading).rgb;
@else
    return color;
}

fn brightness(color: vec3<f32>) -> f32 {
    return dot(color, vec3(0.2126, 0.7152, 0.0722));
}

fn random(at: vec2<u32>, seed: u32) -> f32 {
    var h = (at.x * 0x8da6b343u) ^ (at.y * 0xd8163841u) ^ (seed * 0xcb1ab31fu);
    h = (h ^ (h >> 15u)) * 0x2c1b3c6du;
    h = (h ^ (h >> 12u)) * 0x297a2d39u;
    h ^= h >> 15u;
    return f32(h >> 8u) / 16777216.0;
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let at = vec2<i32>(in.position.xy);
    var shine = vec3(0.0);
    if last.glow > 0.0 {
        shine = glowing(in.uv);
    }
    var color = pixel(at, shine);
    if last.sharpness > 0.0 {
        let a = pixel(at + vec2(0, -1), shine);
        let b = pixel(at + vec2(-1, 0), shine);
        let c = pixel(at + vec2(1, 0), shine);
        let d = pixel(at + vec2(0, 1), shine);
        let low = min(color, min(min(a, b), min(c, d)));
        let high = max(color, max(max(a, b), max(c, d)));
        color = clamp(color + (color - (a + b + c + d) * 0.25) * last.sharpness, low, high);
    }

    let size = vec2<f32>(textureDimensions(picture));
    let from_middle = (in.uv - 0.5) * vec2(size.x / size.y, 1.0);
    let corner = 0.25 * (size.x * size.x / (size.y * size.y) + 1.0);
    let edge = dot(from_middle, from_middle) / corner;
    color *= 1.0 - last.corners * edge * edge;

    let place = vec2<u32>(in.position.xy);
    let noise = random(place, 2u * last.frame) + random(place, 2u * last.frame + 1u) - 1.0;
    let seen = sqrt(max(color, vec3(0.0)));
    let tone = sqrt(clamp(brightness(color), 0.0, 1.0));
    var grained = seen + noise * last.grain * 4.0 * tone * (1.0 - tone) * 1.5;
@if(DEBAND_DITHER)
    grained += screen_space_dither(in.position.xy);
    grained = max(grained, vec3(0.0));
    return vec4(grained * grained, 1.0);
}
