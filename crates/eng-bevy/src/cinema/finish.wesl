import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

struct Finish {
    grain: f32,
    corners: f32,
    sharpness: f32,
    frame: u32,
}

@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(1) var<uniform> finish: Finish;

fn pixel(at: vec2<i32>) -> vec3<f32> {
    let last = vec2<i32>(textureDimensions(picture)) - 1;
    return textureLoad(picture, clamp(at, vec2(0), last), 0).rgb;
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

/// Works on the finished picture, after tone mapping and in linear light.
@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let at = vec2<i32>(in.position.xy);
    var color = pixel(at);

    // Sharpen against the four neighbours, but never beyond the darkest and brightest of them. That limit
    // is what keeps ropes against the sky from getting a halo.
    let a = pixel(at + vec2(0, -1));
    let b = pixel(at + vec2(-1, 0));
    let c = pixel(at + vec2(1, 0));
    let d = pixel(at + vec2(0, 1));
    let low = min(color, min(min(a, b), min(c, d)));
    let high = max(color, max(max(a, b), max(c, d)));
    color = clamp(color + (color - (a + b + c + d) * 0.25) * finish.sharpness, low, high);

    // Lenses lose light toward the corners with the fourth power of the angle's cosine. 0.25 is the
    // squared distance from the middle to a side.
    let size = vec2<f32>(textureDimensions(picture));
    let from_middle = (in.uv - 0.5) * vec2(size.x / size.y, 1.0);
    let corner = 0.25 * (size.x * size.x / (size.y * size.y) + 1.0);
    let edge = dot(from_middle, from_middle) / corner;
    color *= 1.0 - finish.corners * edge * edge;

    // Film grain is strongest in the middle tones. Two random numbers make small steps likelier than large ones.
    let place = vec2<u32>(in.position.xy);
    let noise = random(place, 2u * finish.frame) + random(place, 2u * finish.frame + 1u) - 1.0;
    // Roughly as the eye sees it, because equal steps in light look far stronger in the dark.
    let seen = sqrt(max(color, vec3(0.0)));
    let tone = sqrt(clamp(brightness(color), 0.0, 1.0));
    // At least one step of a screen with 8 bits, which keeps slow changes of tone from showing as bands.
    let least = min(tone, 1.0 / 255.0);
    let grain = noise * max(finish.grain * 4.0 * tone * (1.0 - tone) * 1.5, least);
    let grained = max(seen + grain, vec3(0.0));
    return vec4(grained * grained, 1.0);
}
