// What something that fell into the sea leaves on it, see `splash.rs`.

/// All places are those of the water at rest, so foam rides on the waves.
struct Mark {
    place: vec2<f32>,
    /// How large the splash is, metres.
    size: f32,
    /// Of what fell.
    radius: f32,
    ago: f32,
    life: f32,
    /// Nothing is left further out than this.
    reach: f32,
    seed: f32,
    /// Away from the hull that a wave hit.
    outward: vec2<f32>,
    /// Half the length of what was hit, and 0 for something that fell in.
    half: f32,
    much: f32,
}

struct Left {
    foam: f32,
    milky: f32,
    slope: vec2<f32>,
}

fn scattered(cell: vec2<i32>) -> f32 {
    var h = (bitcast<u32>(cell.x) * 1597334677u) ^ (bitcast<u32>(cell.y) * 3812015801u);
    h = (h ^ (h >> 15u)) * 2246822519u;
    return f32((h ^ (h >> 13u)) >> 8u) / 16777215.0;
}

fn smooth_noise(at: vec2<f32>) -> f32 {
    let c = vec2<i32>(floor(at));
    let f = fract(at);
    let s = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(scattered(c), scattered(c + vec2(1, 0)), s.x),
        mix(scattered(c + vec2(0, 1)), scattered(c + vec2(1, 1)), s.x),
        s.y,
    );
}

/// White water beside a hull: long, ragged, thrown outward at first and then only thinning out.
fn left_by_hull(m: Mark, d: vec2<f32>) -> Left {
    var left = Left(0.0, 0.0, vec2(0.0));
    let t = m.ago;
    let old = t / m.life;
    let out = dot(d, m.outward);
    let along = dot(d, vec2(-m.outward.y, m.outward.x));
    let spread = m.size * (0.5 + 1.5 * (1.0 - exp(-t / 0.9)) + 0.3 * log(1.0 + t));
    let coarse = smooth_noise(d * 1.3 / m.size + m.seed);
    let fine = smooth_noise(d * 4.0 / m.size + m.seed + 9.0);
    let off = length(vec2(out - 0.35 * spread, along) / vec2(0.75 * spread, m.half + 0.4 * spread)) + 0.7 * (coarse - 0.5) + 0.25 * (fine - 0.5);
    let there = m.much * (1.0 - smoothstep(0.35, 1.0, off)) * smoothstep(0.0, 0.5, t);
    left.foam = there * (0.75 * exp(-old * 5.0) + 0.45 * (1.0 - old) * (0.4 + 0.6 * fine)) * (1.0 - smoothstep(0.7, 1.0, old));
    left.milky = there * exp(-t / 1.8);
    return left;
}

/// `pixel` is how much water one of them covers.
fn left_by(m: Mark, rest: vec2<f32>, pixel: f32) -> Left {
    var left = Left(0.0, 0.0, vec2(0.0));
    let d = rest - m.place;
    let r = length(d);
    if r > m.reach {
        return left;
    }
    if m.half > 0.0 {
        return left_by_hull(m, d);
    }
    let beat = sqrt(m.size / 9.81);
    let t = m.ago;
    // Thrown out at first, then carried on by its own waves.
    let spread = 0.8 * m.radius + m.size * (1.2 * (1.0 - exp(-t / (1.5 * beat))) + 0.35 * log(1.0 + 0.5 * t / beat));
    let coarse = smooth_noise(d / (0.55 * spread + 0.1) + m.seed);
    let fine = smooth_noise(d * 3.0 / (m.size + 0.3) + m.seed + 9.0);
    let edge = spread * (0.72 + 0.45 * coarse + 0.12 * fine);
    let old = t / m.life;
    let wide = 0.13 * spread + 0.12 * m.size;
    let off = (r - edge) / wide;
    // The ring outlives what is inside it.
    let ring = exp(-off * off * select(1.0, 0.45, off < 0.0)) * (1.0 - smoothstep(0.35, 1.0, old));
    let inside = (1.0 - smoothstep(0.75 * edge, edge, r)) * (1.1 * exp(-old * 11.0) + 0.32 * exp(-old * 2.5) * fine);
    left.foam = max(ring * (0.42 + 0.6 * fine + 0.35 * exp(-old * 5.0)), inside) * smoothstep(0.0, 0.3 * beat, t);
    left.foam *= (1.0 - smoothstep(0.8, 1.0, old));
    left.milky = (1.0 - smoothstep(0.3 * edge, 1.15 * edge, r)) * exp(-t / (1.0 + 1.5 * m.size));

    // Rings of waves run out from where the water closed again (Cauchy and Poisson): the longer, the faster.
    if r > 0.05 && t > 0.0 {
        let turned = 9.81 * t * t / (4.0 * r);
        let k = turned / r;
        let long = k * m.size;
        let there = smoothstep(0.3, 1.4, long) * exp(-long * long / 14.0) * min(1.0, 1.6 * m.size / r);
        let seen = exp(-0.7 * k * k * pixel * pixel) * (1.0 - smoothstep(0.7, 1.0, r / m.reach)) * (1.0 - smoothstep(0.6, 1.0, old));
        left.slope = d / r * (0.32 * there * seen * sin(turned));
    }
    // There is room for so many marks. The next to go has faded by then.
    left.foam *= m.much;
    left.milky *= m.much;
    left.slope *= m.much;
    return left;
}
