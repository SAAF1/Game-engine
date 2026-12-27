// Large flat things that a wet floor mirrors, see `flats.rs`.

const MOST_FLATS = 12;
/// How much sun reaches a sail that others stand around.
const SUNNY = 0.6;

struct Flat {
    plane: vec4<f32>,
    edges: mat4x4<f32>,
    front: vec3<f32>,
    back: vec3<f32>,
    color: vec3<f32>,
}

struct Flats {
    flats: array<Flat, MOST_FLATS>,
    /// The first ones are in use.
    count: u32,
}

/// Metres to it along a ray, and how much of the ray's cone it fills.
fn meets(it: Flat, start: vec3<f32>, ray: vec3<f32>, rough: f32) -> vec2<f32> {
    let along = -dot(it.plane, vec4(start, 1.0)) / dot(it.plane.xyz, ray);
    // Also leaves out what isn't a number, for rays along the plane.
    if !(along > 0.05 && along < 100.0) {
        return vec2(0.0);
    }
    let edges = saturate(it.edges * vec4(start + along * ray, 1.0) / (0.2 + 2.0 * rough * along) + 0.5);
    return vec2(along, edges.x * edges.y * edges.z * edges.w);
}

/// Which way the side looks that is seen from `start`.
fn faces(it: Flat, start: vec3<f32>) -> vec3<f32> {
    return select(-1.0, 1.0, dot(it.plane, vec4(start, 1.0)) > 0.0) * it.plane.xyz;
}

/// Its light, cd/m². `sky` is what comes to that side from the sky, averaged.
fn shines(it: Flat, start: vec3<f32>, sky: vec3<f32>) -> vec3<f32> {
    return SUNNY * select(it.back, it.front, dot(it.plane, vec4(start, 1.0)) > 0.0) + it.color * sky;
}
