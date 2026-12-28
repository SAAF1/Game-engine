//! The shape of a wave that falls over, see `breaker.rs`. Only that: `water.wesl` says where and when.
//!
//! A sheet of heights can't hang over, so here the water is also moved towards the beach. Seen from the side, the
//! front of the wave hangs on eight knots. Each has a place for every moment of the fall, and a smooth curve runs
//! through them. Lengths count in heights of the wave, from trough to crest.

import super::swash::noise_at;

struct Curl {
    /// How far the water is moved, towards the beach and up.
    moved: vec2<f32>,
    /// 0 to 1, how close this is to the thin edge of the falling sheet.
    lip: f32,
    /// How far it is from that edge, below zero on the outside of the sheet. About 1 for the sheet's own length.
    from_edge: f32,
    /// 0 to 1, how near the edge has come to the water in front.
    landed: f32,
    /// 0 to 1, how deep inside the hollow under it.
    hollow: f32,
    /// 0 to 1, whether a clear sheet hangs here, and no heap of foam yet.
    clear: f32,
    /// 0 to 1, whether a rolling heap of foam is here, after the fall.
    heap: f32,
    /// How much further along the surface this is than along the plain front. A pattern looked up without it would
    /// be drawn out into threads.
    longer: f32,
    /// How fast `longer` grows towards the beach.
    stretch: f32,
}

const NO_CURL: Curl = Curl(vec2(0.0), 0.0, -9.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);

const KNOTS: f32 = 6.0;
/// Where the sheet's edge is, as `ahead`.
const LIP: f32 = 2.0 / KNOTS;

/// Height of a plain wave's front. `ahead` is 0 at its crest and 1 where the front ends.
fn front(ahead: f32) -> f32 {
    return pow(max(0.5 + 0.5 * cos(3.14159265 * clamp(ahead, 0.0, 1.0)), 0.0), 1.8) - 0.3;
}

/// Where a knot hangs on a plain wave's front.
fn plain_front(knot: f32, long: f32) -> vec2<f32> {
    return vec2(knot / KNOTS * long, front(knot / KNOTS));
}

/// `stage` is 0 when the wave starts to fall over, 1 when its edge hits the water in front, and about 3.5 when a
/// plain front is left. `long` is how long the front is.
fn topple(ahead: f32, long: f32, stage: f32) -> Curl {
    let at = ahead * KNOTS;
    if stage <= 0.0 || stage >= 3.5 || at <= -1.0 || at >= KNOTS {
        return NO_CURL;
    }
    let fall = min(stage, 1.0);
    let drop = fall * fall;
    // Then the hollow closes: its water bursts out from under the edge as a low toe of foam. The edge stays down in
    // it, and only then does the rolling heap swell that is left. If the edge rose at once, the place where it lands
    // would stick out of the wave as a needle.
    let closed = smoothstep(0.8, 1.05, stage);
    let spread = smoothstep(1.0, 1.7, stage);
    let heap = smoothstep(1.15, 2.0, stage);
    // The sheet flies on as it left the crest, and falls ever faster.
    let k3 = mix(vec2(0.30 + 0.52 * fall, 0.70 - 0.13 * drop), vec2(0.62, 0.60), heap) - plain_front(1.0, long);
    let edge = vec2(0.55 + 1.05 * fall, 0.52 - 0.75 * drop);
    let k4 = mix(edge, vec2(1.15, 0.38), heap) - plain_front(2.0, long);
    // Back under it: the roof of the hollow, its wall, and its floor.
    let roof = vec2(0.62 + 0.05 * fall, 0.34 + 0.02 * fall);
    let wall = vec2(0.62 - 0.30 * fall, -0.05 * fall);
    let floor_of_it = vec2(0.8 * long - 0.55 * fall, -0.24 - 0.03 * fall);
    let k5 = mix(mix(roof, vec2(edge.x + 0.05 + 0.07 * spread, -0.20), closed), vec2(1.45, 0.05), heap) - plain_front(3.0, long);
    let k6 = mix(mix(wall, vec2(edge.x + 0.09 + 0.17 * spread, -0.25), closed), vec2(1.62, -0.15), heap) - plain_front(4.0, long);
    let k7 = mix(floor_of_it, vec2(edge.x + 0.13 + 0.27 * spread, -0.27), closed) - plain_front(5.0, long);
    // The curve through the four knots around this place. All others are nought. No list with a place looked up in it:
    // for that a graphics card puts aside slow memory for every pixel, also where nothing falls over.
    let knot = i32(floor(at)) + 2;
    let f = fract(at);
    var a = vec2(0.0);
    var b = vec2(0.0);
    var c = vec2(0.0);
    var d = vec2(0.0);
    switch knot {
        case 1: { d = k3; }
        case 2: { c = k3; d = k4; }
        case 3: { b = k3; c = k4; d = k5; }
        case 4: { a = k3; b = k4; c = k5; d = k6; }
        case 5: { a = k4; b = k5; c = k6; d = k7; }
        case 6: { a = k5; b = k6; c = k7; }
        case 7: { a = k6; b = k7; }
        default: {}
    }
    // Along the surface, counted from the crest down to the lip, and from the lip on from the far end: the pattern
    // may only jump at the lip, where all is white. How much longer each piece is than on the plain front:
    let plain = long / KNOTS;
    let m2 = length(k3 + plain_front(1.0, long) - plain_front(0.0, long)) - plain;
    let m3 = length(k4 - k3 + plain_front(2.0, long) - plain_front(1.0, long)) - plain;
    let m4 = length(k5 - k4 + plain_front(3.0, long) - plain_front(2.0, long)) - plain;
    let m5 = length(k6 - k5 + plain_front(4.0, long) - plain_front(3.0, long)) - plain;
    let m6 = length(k7 - k6 + plain_front(5.0, long) - plain_front(4.0, long)) - plain;
    let m7 = length(plain_front(6.0, long) - plain_front(5.0, long) - k7) - plain;
    var longer = 0.0;
    var more = 0.0;
    switch knot {
        case 2: { more = m2; longer = m2 * f; }
        case 3: { more = m3; longer = m2 + m3 * f; }
        case 4: { more = m4; longer = -(m4 * (1.0 - f) + m5 + m6 + m7); }
        case 5: { more = m5; longer = -(m5 * (1.0 - f) + m6 + m7); }
        case 6: { more = m6; longer = -(m6 * (1.0 - f) + m7); }
        case 7: { more = m7; longer = -m7 * (1.0 - f); }
        default: {}
    }
    let stretch = more / plain;
    let moved = 0.5 * (2.0 * b + (c - a) * f + (2.0 * a - 5.0 * b + 4.0 * c - d) * f * f + (3.0 * b - a - 3.0 * c + d) * f * f * f);
    let shown = smoothstep(0.0, 0.12, stage) * (1.0 - smoothstep(1.7, 3.5, stage));
    let lip = shown * (1.0 - heap) * smoothstep(0.0, 0.3, fall) * (1.0 - smoothstep(0.0, 1.3, abs(at - 2.0)));
    let hollow = shown * (1.0 - closed) * smoothstep(0.0, 0.4, fall) * smoothstep(2.0, 2.03, at) * (1.0 - smoothstep(4.2, 5.6, at));
    let on_it = shown * smoothstep(-0.8, 0.4, at) * (1.0 - smoothstep(4.6, 5.8, at));
    let foam = max(heap, closed * smoothstep(1.3, 2.2, at));
    return Curl(shown * moved, lip, at - 2.0, smoothstep(0.35, 0.85, stage), hollow, on_it * (1.0 - foam), on_it * foam, shown * longer, shown * stretch);
}

/// Where the falling edge strikes, the water bursts up again in tumbling lumps. How far that moves it, towards the
/// beach and up, in heights of the wave. `place` counts metres, first along the beach.
fn boil(ahead: f32, stage: f32, place: vec2<f32>) -> vec2<f32> {
    let at = ahead * KNOTS;
    let here = smoothstep(0.4, 3.2, at) * (1.0 - smoothstep(3.4, 5.6, at));
    if here <= 0.0 || stage <= 0.9 || stage >= 3.0 {
        return vec2(0.0);
    }
    // Not everywhere at once, nor equally high. It bursts up fast and sinks slowly.
    let late = stage - 0.9 - 0.5 * noise_at(place, 0.375);
    let burst = smoothstep(0.0, 0.45, late) * (1.0 - smoothstep(0.5, 1.7, late));
    let much = 0.25 + 0.75 * smoothstep(0.3, 0.7, noise_at(place + 5.0, 0.4375));
    // The lumps tumble over as the wave moves on.
    let rolling = vec2(place.x, place.y + 37.0 + ahead * 7.0 - 1.5 * stage);
    let big = noise_at(rolling, 0.875);
    let small = noise_at(rolling + 11.0, 2.25);
    let lump = smoothstep(0.2, 0.85, 0.6 * big + 0.4 * small);
    return here * burst * much * vec2(0.9 * (small - 0.35), 0.05 + 0.75 * lump);
}
