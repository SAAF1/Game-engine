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
    var knots: array<vec2<f32>, 10>;
    // The sheet flies on as it left the crest, and falls ever faster.
    knots[3] = mix(vec2(0.30 + 0.52 * fall, 0.70 - 0.13 * drop), vec2(0.62, 0.60), heap);
    let edge = vec2(0.55 + 1.05 * fall, 0.52 - 0.75 * drop);
    knots[4] = mix(edge, vec2(1.15, 0.38), heap);
    // Back under it: the roof of the hollow, its wall, and its floor.
    let roof = vec2(0.62 + 0.05 * fall, 0.34 + 0.02 * fall);
    let wall = vec2(0.62 - 0.30 * fall, -0.05 * fall);
    let floor_of_it = vec2(0.8 * long - 0.55 * fall, -0.24 - 0.03 * fall);
    knots[5] = mix(mix(roof, vec2(edge.x + 0.05 + 0.07 * spread, -0.20), closed), vec2(1.45, 0.05), heap);
    knots[6] = mix(mix(wall, vec2(edge.x + 0.09 + 0.17 * spread, -0.25), closed), vec2(1.62, -0.15), heap);
    knots[7] = mix(floor_of_it, vec2(edge.x + 0.13 + 0.27 * spread, -0.27), closed);
    for (var i = 3u; i <= 7u; i++) {
        let share = f32(i - 2u) / KNOTS;
        knots[i] -= vec2(share * long, front(share));
    }
    let knot = u32(floor(at) + 2.0);
    let f = fract(at);
    // Along the surface, counted from the crest down to the lip, and from the lip on from the far end: the pattern
    // may only jump at the lip, where all is white.
    let plain = long / KNOTS;
    var longer = 0.0;
    var stretch = 0.0;
    for (var i = 2u; i <= 7u; i++) {
        let here = f32(i - 2u) / KNOTS;
        let next = f32(i - 1u) / KNOTS;
        let span = knots[i + 1u] - knots[i] + vec2(plain, front(next) - front(here));
        let more = length(span) - plain;
        if i == knot {
            stretch = more / plain;
        }
        if knot < 4u && i <= knot {
            longer += more * select(1.0, f, i == knot);
        } else if knot >= 4u && i >= knot {
            longer -= more * select(1.0, 1.0 - f, i == knot);
        }
    }
    let a = knots[knot - 1u];
    let b = knots[knot];
    let c = knots[knot + 1u];
    let d = knots[knot + 2u];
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
