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
    // Seconds, how far the picture is moved to smooth it over frames, and what it has for a 1 in the light of the sky.
    now: vec4f,
    // Metres of all the cells together.
    room: vec4f,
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
    // Of the water it lies on, metres. Of one that falls, how much of its size is water.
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

// The foam's pattern lies in the water's own space like this, and goes along with it. On what falls it is drawn long.
fn pattern(place: vec3f) -> vec2f {
    return place.xz + vec2f(0.28, 0.16) * place.y;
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
    return eye.ahead.xyz + eye.right.xyz * (at.x + eye.now.y) * eye.right.w + eye.up.xyz * (at.y + eye.now.z) * eye.up.w;
}

// Pixels of the smaller picture along the side of a tile. Tiles without water cost nothing.
const TILE: u32 = 16u;

// A corner of a tile, or nowhere if there is no water on it. `size` is that of the smaller picture.
fn on_tile(tiles: texture_2d<f32>, size: vec2u, corner: u32, i: u32) -> vec4f {
    let row = textureDimensions(tiles).x;
    let tile = vec2u(i % row, i / row);
    if textureLoad(tiles, tile, 0).x <= 0.0 {
        return vec4f(0.0, 0.0, -1.0, 1.0);
    }
    let share = vec2f((tile + vec2u(corner & 1u, corner >> 1u)) * TILE) / vec2f(size);
    return vec4f((share * 2.0 - 1.0) * vec2f(1.0, -1.0), 0.0, 1.0);
}

@vertex
fn all_of_it(@builtin(vertex_index) corner: u32) -> @builtin(position) vec4f {
    return vec4f(f32(corner & 1u) * 4.0 - 1.0, f32(corner >> 1u) * 4.0 - 1.0, 0.0, 1.0);
}
