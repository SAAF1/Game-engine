// Water that lies, as one smooth surface through the levels of the cells. It goes into the same depth and the same sums
// as the beads, so both are one skin.

@group(0) @binding(0) var<uniform> eye: Eye;
@group(0) @binding(1) var<storage, read> squares: array<Square>;
@group(0) @binding(2) var front: texture_2d<f32>;

struct Square {
    // Its low corner, metres, and how wide it is.
    low: vec3f,
    wide: f32,
    // Speed, m/s.
    speed: vec2f,
    // At the four corners.
    lies: u32,
    air: u32,
    // Above `low`, and how deep, at nine points that pull on the surface.
    points: array<u32, 9>,
    // Single numbers: three in one would begin at 80 and make a square 96 bytes.
    spare_a: u32,
    spare_b: u32,
    spare_c: u32,
}

const PARTS: u32 = 3u;

struct Corner {
    @builtin(position) clip: vec4f,
    @location(0) place: vec3f,
    // Two slopes, how deep, how far.
    @location(1) shape: vec4f,
    // Air, how much it lies, speed.
    @location(2) holds: vec4f,
}

fn surface(vertex: u32, i: u32) -> Corner {
    let square = squares[i];
    let part = vertex / 6u;
    let two = array(vec2u(0, 0), vec2u(0, 1), vec2u(1, 0), vec2u(1, 0), vec2u(0, 1), vec2u(1, 1))[vertex % 6u];
    let t = vec2f(vec2u(part % PARTS, part / PARTS) + two) / f32(PARTS);
    let r = 1.0 - t;
    let x = vec3f(r.x * r.x, 2.0 * r.x * t.x, t.x * t.x);
    let z = vec3f(r.y * r.y, 2.0 * r.y * t.y, t.y * t.y);
    let dx = 2.0 * vec3f(-r.x, r.x - t.x, t.x);
    let dz = 2.0 * vec3f(-r.y, r.y - t.y, t.y);
    var found = vec2f(0.0);
    var slope = vec2f(0.0);
    for (var k = 0u; k < 9u; k++) {
        let point = unpack2x16float(square.points[k]);
        found += point * x[k % 3u] * z[k / 3u];
        slope += point.x * vec2f(dx[k % 3u] * z[k / 3u], x[k % 3u] * dz[k / 3u]);
    }
    let shares = vec4f(r.x * r.y, t.x * r.y, r.x * t.y, t.x * t.y);
    var out: Corner;
    out.place = square.low + vec3f(t.x * square.wide, found.x, t.y * square.wide);
    out.shape = vec4f(slope / square.wide, found.y, dot(out.place - eye.at.xyz, eye.ahead.xyz));
    out.holds = vec4f(dot(unpack4x8unorm(square.air), shares), dot(unpack4x8unorm(square.lies), shares), square.speed);
    return out;
}

// Where it hardly lies, beads show it.
@vertex
fn plate(@builtin(vertex_index) vertex: u32, @builtin(instance_index) i: u32) -> @builtin(position) vec4f {
    let corner = surface(vertex, i);
    return eye.clip * vec4f(corner.place, 1.0);
}

@vertex
fn corner(@builtin(vertex_index) vertex: u32, @builtin(instance_index) i: u32) -> Corner {
    var corner = surface(vertex, i);
    let off = corner.place - eye.at.xyz;
    let far = length(off);
    corner.clip = eye.clip * vec4f(eye.at.xyz + off * max(1.0 - SKIN / far, 0.12 / far), 1.0);
    return corner;
}

@fragment
fn close_behind(corner: Corner) -> Sums {
    let off = corner.place - eye.at.xyz;
    let behind = corner.shape.w - eye.ahead.w / max(textureLoad(front, vec2u(corner.clip.xy), 0).x, 1e-5);
    let deep = max(corner.shape.z, 0.0);
    let w = near_the_front(behind) * smoothstep(0.0, 0.006, deep) * smoothstep(0.0, 0.3, corner.holds.y);
    let ahead = normalize(off);
    let thick = deep / max(abs(ahead.y), 0.25);
    // Small waves, more where it runs, fewer than the pixels far away can show.
    let fast = length(corner.holds.zw);
    let calm = min(1.0, 3.0 / corner.shape.w) * min(1.0, deep * 12.0);
    let slope = corner.shape.xy + ripples(corner.place, corner.holds.zw) * (0.05 + 0.1 * min(fast, 2.0)) * calm;
    var normal = normalize(vec3f(-slope.x, 1.0, -slope.y));
    normal = select(normal, -normal, dot(normal, ahead) > 0.0);
    let turned = vec2f(dot(normal, eye.right.xyz), dot(normal, eye.up.xyz));
    return Sums(vec4f(w, w * behind, w * corner.holds.x, w * thick), w * vec4f(turned, 1.0, 0.0));
}

// Two patterns that the water carries take turns, so that neither is pulled out long.
fn ripples(at: vec3f, speed: vec2f) -> vec2f {
    const TURN: f32 = 0.6;
    let first = fract(eye.now.x / TURN);
    let second = fract(eye.now.x / TURN + 0.5);
    let share = 1.0 - abs(2.0 * first - 1.0);
    return share * waves(at.xz - speed * TURN * (first - 0.5))
        + (1.0 - share) * waves(at.xz + 13.7 - speed * TURN * (second - 0.5));
}

fn waves(p: vec2f) -> vec2f {
    let a = p * 9.0 + 1.7 * sin(p.yx * 4.3);
    let b = p * 23.0 + 1.9 * sin(p.yx * 11.0 + 2.0);
    return vec2f(cos(a.x + 0.6 * a.y), cos(a.y - 0.8 * a.x)) + 0.6 * vec2f(cos(b.x - 0.7 * b.y), cos(b.y + 0.5 * b.x));
}
