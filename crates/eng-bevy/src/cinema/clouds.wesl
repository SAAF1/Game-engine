// Where clouds keep the sun off. The same as in `crates/eng-env/src/clouds.rs`, which explains it.

const CELL: f32 = 640.0;
const EDGE: f32 = 0.05;
const THROUGH: f32 = 0.2;

fn cloud_corner(cell: vec2<i32>, layer: u32) -> f32 {
    let around = vec2<u32>(cell & vec2(63));
    var h = (around.x * 0x8da6b343u) ^ (around.y * 0xd8163841u) ^ (layer * 0xcb1ab31fu);
    h = (h ^ (h >> 15u)) * 0x2c1b3c6du;
    h = (h ^ (h >> 12u)) * 0x297a2d39u;
    h ^= h >> 15u;
    return f32(h >> 8u) / 16777216.0;
}

fn cloud_smooth(at: vec2<f32>, layer: u32) -> f32 {
    let low = floor(at);
    let cell = vec2<i32>(low);
    var part = at - low;
    part = part * part * part * (part * (part * 6.0 - 15.0) + 10.0);
    let near = mix(cloud_corner(cell, layer), cloud_corner(cell + vec2(1, 0), layer), part.x);
    let far = mix(cloud_corner(cell + vec2(0, 1), layer), cloud_corner(cell + vec2(1, 1), layer), part.x);
    return mix(near, far, part.y);
}

/// The share of the light coming from `towards` that gets to `world`. `clouds` is how far they are shifted along x and z,
/// and how thick air has to be to count as cloud.
fn cloud_light(world: vec3<f32>, towards: vec3<f32>, clouds: vec3<f32>) -> f32 {
    var at = (world.xz - towards.xz * (world.y / max(towards.y, 0.02)) + clouds.xy) / CELL;
    var thick = 0.55 * cloud_smooth(at, 0u);
    at = vec2(2.0 * at.x + at.y, 2.0 * at.y - at.x);
    thick += 0.3 * cloud_smooth(at, 1u);
    at = vec2(2.0 * at.x + at.y, 2.0 * at.y - at.x);
    thick += 0.15 * cloud_smooth(at, 2u);
    return 1.0 - (1.0 - THROUGH) * smoothstep(clouds.z - EDGE, clouds.z + EDGE, thick);
}
