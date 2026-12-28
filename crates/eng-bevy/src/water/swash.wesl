//! What the water at a shore and the wet ground above it must agree on: the sea floor, and how far each wave runs up.
//! Places here are `rest + sea.noise_origin`, which stay the same when the origin moves.

/// Filled in by `shore.rs`.
struct ShoreTerm {
    low: vec2<f32>,
    nodes_per_metre: f32,
    first: u32,
    size: vec2<u32>,
    travel: vec2<f32>,
    rate: f32,
    turns: f32,
    height: f32,
    run_up: f32,
    parts: vec2<f32>,
    curls: f32,
    longness: f32,
}

/// The sea floor at a node, or between nodes.
struct Bed {
    /// Above the sea's middle level.
    height: f32,
    /// Seconds until a wave from here reaches the beach.
    time: f32,
    /// Which way that is.
    way: vec2<f32>,
    /// The way ashore for a whole stretch of coast, also on dry land. `way` turns with each bay and rock.
    coast: vec2<f32>,
    /// How many metres the beach rises per metre, for a whole stretch of coast.
    steep: f32,
}

/// See `packed` in `shore.rs`.
fn unpacked(node: vec4<f32>) -> Bed {
    let high = floor(node.zw / 4096.0);
    let height = floor(node.x / 128.0);
    let steep = (node.x - 128.0 * height) / 127.0;
    return Bed(height / 1024.0 - 64.0, node.y, (node.zw - 4096.0 * high - 2047.0) / 2047.0, (high - 2047.0) / 2047.0,
        steep * steep);
}

fn between(a: Bed, b: Bed, f: f32) -> Bed {
    return Bed(mix(a.height, b.height, f), mix(a.time, b.time, f), mix(a.way, b.way, f), mix(a.coast, b.coast, f),
        mix(a.steep, b.steep, f));
}

fn random(cell: vec2<i32>, period: i32) -> f32 {
    // `period` is a power of two, so this also wraps negative cells.
    return scrambled(vec2<u32>(cell & vec2(period - 1)), u32(period));
}

fn scrambled(c: vec2<u32>, period: u32) -> f32 {
    var h = (c.x * 0x8da6b343u) ^ (c.y * 0xd8163841u) ^ (period * 0xcb1ab31fu);
    h = (h ^ (h >> 15u)) * 0x2c1b3c6du;
    h = (h ^ (h >> 12u)) * 0x297a2d39u;
    h ^= h >> 15u;
    return f32(h >> 8u) / 16777216.0;
}

/// Smooth noise from 0 to 1, `scale` cells per metre. The scale must be a whole number of 1024ths, so that the
/// pattern fits exactly into the 1024 m after which the origin wraps around.
fn noise_at(place: vec2<f32>, scale: f32) -> f32 {
    let at = place * scale;
    let cell = floor(at);
    let f = at - cell;
    let s = f * f * (3.0 - 2.0 * f);
    let n = 1024.0 * scale;
    // The half keeps a division that isn't exact from ending up on the wrong side of a whole number.
    let c = vec2<u32>(cell - n * floor((cell + 0.5) / n));
    let d = vec2<u32>(cell + 1.0 - n * floor((cell + 1.5) / n));
    let period = u32(n);
    return mix(
        mix(scrambled(c, period), scrambled(vec2(d.x, c.y), period), s.x),
        mix(scrambled(vec2(c.x, d.y), period), scrambled(d, period), s.x),
        s.y,
    );
}

/// How far ahead of its time a crest is here, in turns: crests are never quite straight. x is only the widest bends.
fn early(place: vec2<f32>) -> vec2<f32> {
    let bend = noise_at(place, 1.0 / 64.0) * 0.6;
    return vec2(bend, bend + noise_at(place, 1.0 / 16.0) * 0.4 + noise_at(place, 1.0 / 4.0) * 0.07);
}

/// How high a wave is here, as a share of the usual. No wave is equally high all along.
fn size_of(place: vec2<f32>, number: f32) -> f32 {
    return 0.55 + 0.9 * noise_at(place + 97.0 * (number % 8.0), 1.0 / 16.0);
}

/// How high a wave runs up here, as a share of the usual. Its edge comes in tongues, large and small.
fn climb_of(place: vec2<f32>, number: f32) -> f32 {
    let own = place + 97.0 * (number % 8.0);
    return size_of(place, number) + 0.3 * (noise_at(own, 0.25) - 0.5) + 0.14 * (noise_at(own, 1.0) - 0.5);
}

/// 0 to 1, where a thin film of water fills the gaps between the stones, so that it lies smooth and mirrors the sky.
fn filled_at(place: vec2<f32>) -> f32 {
    return smoothstep(0.42, 0.6, 0.65 * noise_at(place, 0.5) + 0.35 * noise_at(place + 7.0, 2.0));
}

/// A beach that faces away from the waves gets only what bends around.
fn faces(way: vec2<f32>, travel: vec2<f32>) -> f32 {
    return 0.55 + 0.45 * saturate(0.3 + dot(way, travel));
}

/// What kind of wave breaks on a beach this steep. Below about 0.4 it crumbles: foam tumbles down its front. Then it
/// curls over, and above about 2.5 it doesn't break at all but surges up the beach. Known from real waves as the surf
/// similarity number.
fn kind_of(steep: f32, longness: f32) -> f32 {
    return steep * longness;
}

/// 0 to 1, how much of a wave crumbles rather than curls.
fn crumbles(kind: f32) -> f32 {
    return 1.0 - smoothstep(0.3, 0.55, kind);
}

/// 0 to 1, how much of a wave surges up the beach without breaking.
fn surges(kind: f32) -> f32 {
    return smoothstep(1.7, 3.0, kind);
}

/// How high waves run up a beach. The same is in `shore.rs`.
fn run_up(shore: ShoreTerm, kind: f32) -> f32 {
    return min(shore.height * min(0.2 + 0.42 * kind, 1.1), 2.3);
}

/// The time between two waves that the water spends on its way up the beach.
const RISING: f32 = 0.42;

/// How high the tongue of a broken wave stands, as a share of the highest it gets. It slows down like a stone thrown
/// uphill, and runs back until the next one comes.
fn climbed(part: f32) -> f32 {
    // Squared by hand: the base turns negative, and `pow` of that is undefined.
    let slowing = 1.0 - part / RISING;
    return 1.0 - slowing * slowing;
}
