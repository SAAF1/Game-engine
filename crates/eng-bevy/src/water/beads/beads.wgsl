// Draws the beads twice: first as solid plates that hide what is behind them, then softly, added up, those that lie
// close behind the front. The card's own depth test refuses the rest before anything is worked out for them.

@group(0) @binding(0) var<uniform> eye: Eye;
@group(0) @binding(1) var<storage, read> drawn: array<Drawn>;
@group(0) @binding(2) var front: texture_2d<f32>;

const NEAREST: f32 = 0.15;
// Of the half thickness, where a bead's own front counts.
const FRONT: f32 = 0.6;
// How much of a bead hides what is behind it: only where it covers it wholly.
const INSIDE: f32 = 0.6;

// How a flat ball looks from the eye: an oval, its middle plane and how thick it is there.
struct Oval {
    middle: vec3f,
    // To the edge along both axes of the oval, along the middle plane.
    long: vec3f,
    short: vec3f,
    ahead: vec3f,
    half: f32,
    // The two axes across the way it is looked at.
    side: vec3f,
    up: vec3f,
    far: f32,
}

fn oval(bead: Drawn) -> Oval {
    let off = bead.place - eye.at.xyz;
    let far = dot(off, eye.ahead.xyz);
    // Seen from the side the thinnest would fall between pixels.
    let radii = max(unpack2x16float(bead.radii), vec2f(0.8 * eye.sun.w * far));
    let normal = normalize(unpack4x8snorm(bead.normal).xyz);
    let ahead = normalize(off);
    let through = dot(normal, ahead);
    let across = normal - ahead * through;
    let sine = length(across);
    let up = select(eye.up.xyz, across / sine, sine > 0.01);
    let side = normalize(cross(ahead, up));
    let a = radii.x;
    let b = radii.y;
    let s = sqrt(a * a * through * through + b * b * sine * sine);
    let tilt = -sine * through * (a * a - b * b) / s;
    return Oval(bead.place, side * a, up * s + ahead * tilt, ahead, a * b / s, side, up, far);
}

fn nowhere() -> vec4f {
    return vec4f(0.0, 0.0, -1.0, 1.0);
}

// Moved toward the eye, which changes its depth but not where it is seen.
fn nearer(place: vec3f, by: f32) -> vec4f {
    let off = place - eye.at.xyz;
    let far = length(off);
    return eye.clip * vec4f(eye.at.xyz + off * max(1.0 - by / far, 0.12 / far), 1.0);
}

@vertex
fn plate(@builtin(vertex_index) which: u32, @builtin(instance_index) i: u32) -> @builtin(position) vec4f {
    let bead = drawn[i];
    let oval = oval(bead);
    if oval.far < NEAREST || bead.radii == 0u || unpack4x8snorm(bead.normal).w <= 0.0 {
        return nowhere();
    }
    // Six corners as a strip.
    let turn = f32((which + 1u) / 2u) * 1.0472 * select(-1.0, 1.0, (which & 1u) == 1u);
    let at = INSIDE * vec2f(cos(turn), sin(turn));
    return nearer(oval.middle + oval.long * at.x + oval.short * at.y, INSIDE * FRONT * oval.half);
}

struct Corner {
    @builtin(position) place: vec4f,
    // From the middle, 1 at the edge, and how far the middle plane is.
    @location(0) at: vec3f,
    // Which way its side turns, to the right and up. If it lies, two slopes.
    @location(1) turned: vec2f,
    // Half thickness, air, how much it lies, how deep the water is there.
    @location(2) @interpolate(flat) holds: vec4f,
    // Which streaks it has, and how much of a strand it is.
    @location(3) @interpolate(flat) streaks: vec3f,
}

@vertex
fn corner(@builtin(vertex_index) which: u32, @builtin(instance_index) i: u32) -> Corner {
    let bead = drawn[i];
    let oval = oval(bead);
    var out: Corner;
    if oval.far < NEAREST || bead.radii == 0u {
        out.place = nowhere();
        return out;
    }
    let at = vec2f(f32(which & 1u), f32(which >> 1u)) * 2.0 - 1.0;
    let place = oval.middle + oval.long * at.x + oval.short * at.y;
    let kinds = unpack4x8snorm(bead.kinds);
    // The flatter it is, the more of it turns the way its face does.
    let radii = unpack2x16float(bead.radii);
    let flat = 1.0 - clamp(radii.y / max(radii.x, 1e-4), 0.0, 1.0);
    let face = normalize(unpack4x8snorm(bead.normal).xyz);
    let side = mix(oval.side * at.x + oval.up * at.y, face * select(1.0, -1.0, dot(face, oval.ahead) > 0.0), flat * flat);
    let steep = max(-oval.ahead.y, 0.25);
    out.place = nearer(place, FRONT * oval.half + SKIN);
    out.at = vec3f(at, dot(place - eye.at.xyz, eye.ahead.xyz));
    out.turned = mix(vec2f(dot(side, eye.right.xyz), dot(side, eye.up.xyz)), kinds.zw, kinds.y);
    out.holds = vec4f(oval.half, kinds.xy, mix(bead.depth, bead.depth / steep, kinds.y));
    out.streaks = vec3f(kinds.zw * 40.0, smoothstep(1.2, 2.5, radii.y / max(radii.x, 1e-4)) * (1.0 - kinds.y));
    return out;
}

@fragment
fn close_behind(corner: Corner) -> Sums {
    // A strand is many threads side by side, each as long as it likes, and its air lies along them.
    let own = corner.streaks.xy;
    let bent = corner.at.x + 0.12 * sin(corner.at.y * 2.5 + own.x);
    let threads = (0.6 * sin(bent * 8.0 + own.y) + 0.4 * sin(bent * 19.0 + own.x)) * corner.streaks.z;
    let at = corner.at.xy * vec2f(1.0, 1.0 + 0.45 * threads);
    let rim = max(1.0 - dot(at, at), 0.0);
    let half = corner.holds.x * sqrt(rim);
    let far = max(corner.at.z - FRONT * half, 0.05);
    let front = nearness(eye, textureLoad(front, vec2u(corner.place.xy), 0).x);
    let behind = far - 1.0 / max(front, 1e-4);
    let w = rim * rim * near_the_front(behind);
    let lies = corner.holds.z;
    return Sums(
        vec4f(w, w * (1.0 / far - front), w * clamp(corner.holds.y + 0.35 * threads, 0.0, 1.0), w * mix(2.0 * half * min(corner.holds.w, 1.0) * (1.0 + 0.9 * threads), corner.holds.w, lies)),
        w * vec4f(corner.turned, lies, 0.0),
    );
}
