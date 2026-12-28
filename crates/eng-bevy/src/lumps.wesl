// Smooth noise in space, for whatever binds the block of `surface/noise.rs` at these numbers.

@group(constants::MATERIAL_BIND_GROUP) @binding(101) var block: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var block_sampler: sampler;

/// From 0 to 1, with lumps about one unit wide. It repeats after 128 of them.
fn noise(p: vec3<f32>) -> f32 {
    // The sampler blends the eight corners. It would do so in straight lines, so the way between them is bent first.
    let corner = floor(p);
    let part = p - corner;
    return textureSampleLevel(block, block_sampler, (corner + part * part * (3.0 - 2.0 * part) + 0.5) / 128.0, 0.0).r;
}

fn hash(p: vec3<i32>) -> f32 {
    var h = bitcast<u32>(p.x) * 0x8da6b343u + bitcast<u32>(p.y) * 0xd8163841u + bitcast<u32>(p.z) * 0xcb1ab31fu;
    h = (h ^ (h >> 15u)) * 0x2c1b3c6du;
    h = (h ^ (h >> 12u)) * 0x297a2d39u;
    return f32((h ^ (h >> 15u)) >> 8u) / 16777215.0;
}

/// The same without repeating, worked out: eight numbers for each call. For the few calls that give a thing its shape.
fn endless_noise(p: vec3<f32>) -> f32 {
    let cell = vec3<i32>(floor(p));
    let f = fract(p);
    let s = f * f * (3.0 - 2.0 * f);
    let x = vec4(
        mix(hash(cell), hash(cell + vec3(1, 0, 0)), s.x),
        mix(hash(cell + vec3(0, 1, 0)), hash(cell + vec3(1, 1, 0)), s.x),
        mix(hash(cell + vec3(0, 0, 1)), hash(cell + vec3(1, 0, 1)), s.x),
        mix(hash(cell + vec3(0, 1, 1)), hash(cell + vec3(1, 1, 1)), s.x),
    );
    let y = mix(x.xz, x.yw, s.y);
    return mix(y.x, y.y, s.z);
}
