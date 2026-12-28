// What all parts share: the eye, and beads as they are drawn.

struct Eye {
    clip: mat4x4f,
    // The last numbers are half the picture's width and height at a distance of 1, and the nearest distance.
    right: vec4f,
    up: vec4f,
    ahead: vec4f,
    // And how many pixels wide one of the smaller picture is.
    at: vec4f,
    // And how wide a pixel of the smaller picture is at a distance of 1.
    sun: vec4f,
    // Seconds.
    now: vec4f,
}

struct Drawn {
    place: vec3f,
    // If it is not a part of the skin, `radii` is 0 and this is its speed, FASTEST in each direction being 1.
    // Its fourth part is above 0 if it is dense enough to hide what is behind it.
    normal: u32,
    // Across and along the normal, metres.
    radii: u32,
    // Air, how much it lies, two slopes of small waves.
    kinds: u32,
    // Of the water it lies on, metres.
    depth: f32,
    // How large it is as a drop alone, metres.
    drop: f32,
}

// Metres behind the front that still belong to the same skin.
const SKIN: f32 = 0.14;

const FASTEST: f32 = 12.0;

// Of the front, 1 / metres.
fn nearness(eye: Eye, depth: f32) -> f32 {
    return depth / eye.ahead.w;
}

struct Sums {
    // Weight, how much nearer than the front as a difference of 1 / distance, which stays exact before an empty sky,
    // air, thickness.
    @location(0) skin: vec4f,
    // Which way it turns, how much it lies, and how much of the pixel lying water covers.
    @location(1) turned: vec4f,
}

// 1 at the front and for what is thin and before it, 0 at the end of the skin.
fn near_the_front(behind: f32) -> f32 {
    return clamp(1.0 - behind / SKIN, 0.0, 1.0);
}

// Along the way it looks this is 1 long, so that a number of these is a distance in front of the eye.
fn way(eye: Eye, at: vec2f) -> vec3f {
    return eye.ahead.xyz + eye.right.xyz * at.x * eye.right.w + eye.up.xyz * at.y * eye.up.w;
}

@vertex
fn all_of_it(@builtin(vertex_index) corner: u32) -> @builtin(position) vec4f {
    return vec4f(f32(corner & 1u) * 4.0 - 1.0, f32(corner >> 1u) * 4.0 - 1.0, 0.0, 1.0);
}

// A plain one, until the engine's own is here.
fn sky(way: vec3f) -> vec3f {
    let high = clamp(way.y, 0.0, 1.0);
    let above = mix(vec3f(0.62, 0.68, 0.72), vec3f(0.22, 0.33, 0.46), pow(high, 0.6));
    return mix(vec3f(0.08, 0.07, 0.06), above, smoothstep(-0.15, 0.05, way.y));
}

fn shown(color: vec3f) -> vec3f {
    return clamp(color * 1.25, vec3f(0.0), vec3f(1.0));
}
