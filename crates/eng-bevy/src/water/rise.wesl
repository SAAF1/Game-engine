//! The sea climbs the side of what stops it. How high comes from the simulation, see `rise.rs`; this is its shape.

const MOST_RISES: u32 = 8u;
const STATIONS: u32 = 32u;

struct Rise {
    ship_from_render: mat4x4<f32>,
    /// The first station and the distance to the next, along z in the object's space.
    first: f32,
    apart: f32,
    /// The highest of all heights, and the furthest that an edge is from the middle.
    highest: f32,
    widest: f32,
    /// At each station: where the edge is and how high the sea has climbed there, on the side of -x and then of x.
    sides: array<vec4<f32>, STATIONS>,
}

struct Rises {
    count: u32,
    each: array<Rise, MOST_RISES>,
}

/// Metres from the side at which nothing is left of it.
const RISE_REACH: f32 = 9.0;
/// The crest is this wide, inward from the edge, and then falls over within so much.
const CREST: f32 = 0.25;
const FALLS_OVER: f32 = 1.1;

/// Which part of the full height the water has at a distance from the edge, less than 0 inside of it: a broad foot that
/// carries a steep front, and a crest that bends over the edge.
fn rise_shape(away: f32) -> f32 {
    if away < 0.0 {
        let over = saturate((-away - CREST) / FALLS_OVER);
        return 1.0 - over * over;
    }
    let broad = away / 3.4;
    return (0.72 * exp(-broad * broad) + 0.28 * exp(-away / 0.8)) * (1.0 - smoothstep(0.7 * RISE_REACH, RISE_REACH, away));
}

/// The two stations around a place along the side, and how far it is from the first of them to the other.
fn rise_station(z: f32, first: f32, apart: f32) -> vec2<f32> {
    let at = clamp((z - first) / apart, 0.0, f32(STATIONS) - 1.0);
    let before = min(floor(at), f32(STATIONS) - 2.0);
    return vec2(before, at - before);
}

/// How high the sea has climbed at a place in the object's space. `a` and `b` are the stations around it.
fn rise_at(p: vec3<f32>, a: vec4<f32>, b: vec4<f32>, part: f32, first: f32, apart: f32) -> f32 {
    let there = mix(a, b, part);
    let side = select(there.xy, there.zw, p.x > 0.0);
    let ends = select(b.x - a.x, b.z - a.z, p.x > 0.0) / apart;
    let last = first + apart * (f32(STATIONS) - 1.0);
    let past = max(max(first - p.z, p.z - last), 0.0);
    // The edge runs at an angle to the keel.
    let beside = (abs(p.x) - side.x) / sqrt(1.0 + ends * ends);
    let away = select(beside, length(vec2(max(beside, 0.0), past)), past > 0.0);
    return side.y * rise_shape(away);
}
