// Rings and white spots where raindrops hit water. See drops.rs.

struct Drops {
    /// Of the rings, as height for each metre along x and z.
    slope: vec2<f32>,
    /// Slope variance of the rings that are too small to see from here.
    hidden: f32,
    /// How much of the pixel is white from drops that have just hit.
    white: f32,
}

/// Seconds that a ring lives, and how far it runs in that time.
const LIFE = 0.75;
/// How many times a drop hits before the same ones come again.
const REPEAT = 4096u;

fn mixed(seed: vec4<u32>) -> vec4<f32> {
    var v = seed * 1664525u + 1013904223u;
    v += v.yzxy * v.wxyz;
    v ^= v >> vec4(16u);
    v += v.yzxy * v.wxyz;
    return vec4<f32>(v >> vec4(8u)) / 16777216.0;
}

/// `at` is a place on level water in metres. The pattern repeats after 1024 m. `dx` and `dy` say how far one pixel
/// reaches. `time` is in seconds, `rain` goes from 0 to 1.
fn drops(at: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>, time: f32, rain: f32) -> Drops {
    var out = Drops(vec2(0.0), 0.0, 0.0);
    if rain <= 0.0 {
        return out;
    }
    let often = 0.15 + 0.85 * rain;
    let pixel = max(length(dx), length(dy));
    // Too far away to see a single ring, the water is only rougher.
    let fine = min(length(dx), length(dy));
    let lost = 1.0 - exp(-4000.0 * pixel * pixel);
    out.hidden = 0.014 * often * lost;
    if fine > 0.03 {
        return out;
    }
    for (var layer = 0u; layer < 4u; layer++) {
        // Large rings of few drops, and small ones of many. Each drop has a cell to itself.
        let small = layer >= 2u;
        let cells = select(2.0, 4.0, small);
        let reach = select(0.21, 0.105, small);
        let life = select(LIFE, 0.55 * LIFE, small);
        let length_of = select(0.055, 0.03, small);
        let other = layer % 2u == 1u;
        let shift = select(select(vec2(0.0), vec2(0.27, 0.23), other), select(vec2(0.06, 0.17), vec2(0.19, 0.04), other), small);
        let spot = (at + shift) * cells;
        let cell = floor(spot);
        let own = vec2<u32>(vec2<i32>(cell)) & vec2(u32(1024.0 * cells) - 1u);
        let phase = mixed(vec4(own, layer, 7u)).x;
        let beat = time / life + phase;
        let count = u32(floor(beat)) % REPEAT;
        let drop = mixed(vec4(own, layer + 8u * count, 3u));
        if drop.x > often {
            continue;
        }
        let age = fract(beat);
        let off = (spot - cell - 0.5) / cells - (drop.yz - 0.5) * (1.0 / cells - 2.0 * reach);
        let away = length(off);
        let way = off / max(away, 1e-4);
        let size = 0.6 + 0.6 * drop.w;
        // A few waves around the ring. The front runs ahead of them and all of them grow fainter.
        let behind = away - reach * age;
        let k = 6.2832 / length_of;
        let across = k * vec2(dot(way, dx), dot(way, dy));
        let seen = exp(-0.35 * dot(across, across));
        let band = behind / length_of;
        let near = smoothstep(0.0, 0.4 * length_of, away);
        let fades = (1.0 - age) * smoothstep(0.0, 0.06, age);
        out.slope += way * (1.3 * size * fades * seen * near * cos(k * behind) * exp(-band * band));
        // The splash itself: over in a moment. Smaller than a pixel, it only brightens it. Up close `rain.wesl` draws it.
        let wide = 0.015 * size;
        let shown = max(wide, 0.6 * pixel);
        let part = wide / shown;
        // Clear water, not foam: it hardly brightens anything.
        out.white += 0.35 * (0.3 + 0.7 * drop.w) * part * part * (1.0 - 0.85 * part) * (1.0 - smoothstep(0.6, 1.2, away / shown)) * (1.0 - smoothstep(0.08, 0.22, age));
    }
    return out;
}
