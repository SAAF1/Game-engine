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

struct Sums {
    // Weight, distance behind the front, air, thickness.
    @location(0) skin: vec4f,
    // Which way it turns, how much it lies.
    @location(1) turned: vec4f,
}

// 1 at the front, 0 at the end of the skin and for what is not where the front is.
fn near_the_front(behind: f32) -> f32 {
    return select(0.0, clamp(1.0 - behind / SKIN, 0.0, 1.0), behind > -0.1);
}

// Along the way it looks this is 1 long, so that a number of these is a distance in front of the eye.
fn way(eye: Eye, at: vec2f) -> vec3f {
    return eye.ahead.xyz + eye.right.xyz * at.x * eye.right.w + eye.up.xyz * at.y * eye.up.w;
}

@vertex
fn all_of_it(@builtin(vertex_index) corner: u32) -> @builtin(position) vec4f {
    return vec4f(f32(corner & 1u) * 4.0 - 1.0, f32(corner >> 1u) * 4.0 - 1.0, 0.0, 1.0);
}
