// One hour of a day of skies: a mix of the two nearest that were cooked, and the sun, the moon and the stars where they stand
// now. See `mixed_sky.rs`.

struct SkyTerms {
    /// Toward the sun, in the pictures. A full moon stands opposite.
    sun: vec3<f32>,
    /// How far it is from the first hour to the second.
    part: f32,
    sun_disc: vec3<f32>,
    /// Whether the glow kept apart is the moon's.
    first_moonlit: u32,
    moon_disc: vec3<f32>,
    second_moonlit: u32,
    /// Turns the pictures into a sky in which the stars stand still.
    to_stars: vec4<f32>,
    stars: f32,
}

@group(0) @binding(0) var<uniform> terms: SkyTerms;
@group(0) @binding(1) var smoothly: sampler;
@group(0) @binding(2) var first: texture_cube<f32>;
@group(0) @binding(3) var second: texture_cube<f32>;
@group(0) @binding(4) var first_glow: texture_cube<f32>;
@group(0) @binding(5) var second_glow: texture_cube<f32>;
/// How much shows through the clouds.
@group(0) @binding(6) var clear: texture_cube<f32>;

const PI: f32 = 3.14159265;
/// Of the sun and the moon, in radians. Both a little larger than they are, as they seem to be.
const SUN: f32 = 0.0065;
const MOON: f32 = 0.0083;

struct Dot {
    @builtin(position) place: vec4<f32>,
    @location(0) at: vec2<f32>,
    @location(1) @interpolate(flat) face: u32,
    @location(2) @interpolate(flat) level: u32,
}

/// One triangle over the whole of a face. The instance says which face of which level.
@vertex
fn face(@builtin(vertex_index) corner: u32, @builtin(instance_index) number: u32) -> Dot {
    let at = vec2(f32((corner << 1u) & 2u), f32(corner & 2u)) * 2.0 - 1.0;
    return Dot(vec4(at.x, -at.y, 0.0, 1.0), at, number % 6u, number / 6u);
}

/// The way into a cubemap.
fn way_into(face: u32, at: vec2<f32>) -> vec3<f32> {
    switch face {
        case 0u: { return vec3(1.0, -at.y, -at.x); }
        case 1u: { return vec3(-1.0, -at.y, at.x); }
        case 2u: { return vec3(at.x, 1.0, at.y); }
        case 3u: { return vec3(at.x, -1.0, -at.y); }
        case 4u: { return vec3(at.x, -at.y, 1.0); }
        default: { return vec3(-at.x, -at.y, -1.0); }
    }
}

@fragment
fn plain(in: Dot) -> @location(0) vec4<f32> {
    return vec4(mixed(in), 1.0);
}

fn mixed(in: Dot) -> vec3<f32> {
    let way = way_into(in.face, in.at);
    let level = f32(in.level);
    let a = textureSampleLevel(first, smoothly, way, level).rgb;
    let b = textureSampleLevel(second, smoothly, way, level).rgb;
    return mix(a, b, terms.part);
}

fn ahead(c: f32, g: f32) -> f32 {
    let d = 1.0 + g * g - 2.0 * g * c;
    return (1.0 - g * g) / (4.0 * PI * d * sqrt(d));
}

/// As in `painted.rs` of the sky cooker, which kept this out of the pictures.
fn dust_ahead(c: f32) -> f32 {
    return mix(ahead(c, 0.8), ahead(c, 0.5), 0.25);
}

fn chance(at: vec3<f32>) -> vec4<f32> {
    var p = fract(vec4(at.xyzx) * vec4(0.1031, 0.1030, 0.0973, 0.1099));
    p += dot(p, p.wzxy + 33.33);
    return fract((p.xxyz + p.yzzw) * p.zywx);
}

fn patches(at: vec2<f32>) -> f32 {
    let cell = floor(at);
    let part = smoothstep(vec2(0.0), vec2(1.0), at - cell);
    let a = mix(chance(vec3(cell, 5.0)).x, chance(vec3(cell + vec2(1.0, 0.0), 5.0)).x, part.x);
    let b = mix(chance(vec3(cell + vec2(0.0, 1.0), 5.0)).x, chance(vec3(cell + 1.0, 5.0)).x, part.x);
    return mix(a, b, part.y);
}

/// The dark seas on the moon.
fn moon_face(way: vec3<f32>, moon: vec3<f32>) -> f32 {
    let side = normalize(cross(vec3(0.0, 1.0, 0.0), moon) + vec3(1e-5, 0.0, 0.0));
    let spot = vec2(dot(way, side), dot(way, cross(moon, side))) / MOON;
    let seas = 0.6 * patches(spot * 1.3 + 9.0) + 0.27 * patches(spot * 2.7 + 31.0) + 0.13 * patches(spot * 5.6 + 57.0);
    return 1.0 - 0.6 * smoothstep(0.42, 0.62, seas);
}

fn turned(by: vec4<f32>, way: vec3<f32>) -> vec3<f32> {
    return way + 2.0 * cross(by.xyz, cross(by.xyz, way) + by.w * way);
}

/// Cells along each side of a cube around the stars. Each has one, most of them too faint to see.
const CELLS: f32 = 30.0;
const STAR: f32 = 0.001;

fn stars(way: vec3<f32>) -> vec3<f32> {
    let size = abs(way);
    let most = max(size.x, max(size.y, size.z));
    var at = way.xy;
    var side = 4.0 + sign(way.z);
    if most == size.x {
        at = way.yz;
        side = sign(way.x);
    } else if most == size.y {
        at = way.zx;
        side = 2.0 + sign(way.y);
    }
    at = (at / most * 0.5 + 0.5) * CELLS;
    let cell = min(floor(at), vec2(CELLS - 1.0));
    let pick = chance(vec3(cell, side + 11.0));
    let star = cell + 0.12 + 0.76 * pick.xy;
    // The corners of a cube are farther away, and seen at a slant.
    let flat = 2.0 / CELLS / length(vec3(at / CELLS * 2.0 - 1.0, 1.0));
    let far = length(at - star) * flat / STAR;
    let bright = 2.4 * pow(max(pick.z, 4e-4), -0.62);
    return vec3(0.75 + 0.5 * pick.w, 0.95, 1.3 - 0.55 * pick.w) * bright * exp(-far * far);
}

@fragment
fn background(in: Dot) -> @location(0) vec4<f32> {
    let into = way_into(in.face, in.at);
    // Pictures of this kind are mirrored.
    let way = normalize(into) * vec3(1.0, 1.0, -1.0);
    var light = mixed(in);
    // Where the sea ends.
    let above = clamp(way.y / 0.004 + 1.0, 0.0, 1.0);
    if above == 0.0 {
        return vec4(light, 1.0);
    }
    let c = dot(way, terms.sun);
    let first_ahead = dust_ahead(select(c, -c, terms.first_moonlit == 1u));
    let second_ahead = dust_ahead(select(c, -c, terms.second_moonlit == 1u));
    light += textureSampleLevel(first_glow, smoothly, into, 0.0).rgb * first_ahead * (1.0 - terms.part);
    light += textureSampleLevel(second_glow, smoothly, into, 0.0).rgb * second_ahead * terms.part;
    let through = textureSampleLevel(clear, smoothly, into, 0.0).r * above;
    // The dots of a picture are as wide as this. A disc needs a soft edge, or it moves in steps.
    let edge = 0.0008;
    light += terms.sun_disc * through * (1.0 - smoothstep(SUN - edge, SUN + edge, distance(way, terms.sun)));
    let from_moon = distance(way, -terms.sun);
    if from_moon < MOON + edge {
        let disc = 1.0 - smoothstep(MOON - edge, MOON + edge, from_moon);
        light += terms.moon_disc * (pow(max(through, 0.0), 0.6) * disc * moon_face(way, -terms.sun));
    } else if terms.stars > 2e-3 && way.y > 0.0 {
        // The moon outshines those near it, and low ones shine through more air.
        let seen = terms.stars * through * exp(-0.12 / max(way.y, 0.01)) * smoothstep(0.05, 0.5, from_moon);
        light += stars(turned(terms.to_stars, way)) * seen;
    }
    return vec4(light, 1.0);
}
