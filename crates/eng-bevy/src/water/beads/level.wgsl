// Water that lies, as one smooth surface through the levels of the cells. It goes into the same depth and the same sums
// as the beads, so both are one skin.

@group(0) @binding(0) var<uniform> eye: Eye;
@group(0) @binding(1) var<storage, read> squares: array<Square>;
@group(0) @binding(2) var front: texture_2d<f32>;

struct Square {
    // Its low corner, metres, and how wide it is.
    low: vec3f,
    wide: f32,
    // At the four corners.
    lies: u32,
    air: u32,
    // Above `low`, and how deep, at nine points that pull on the surface.
    points: array<u32, 9>,
    // Speed at the four corners, m/s.
    speeds: array<u32, 4>,
    spare: u32,
}

const PARTS: u32 = 3u;
// Metres behind falling water that a level still shows through it.
const SEEN: f32 = 1.5;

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
    var speed = vec2f(0.0);
    for (var k = 0u; k < 4u; k++) {
        speed += shares[k] * unpack2x16float(square.speeds[k]);
    }
    var out: Corner;
    out.place = square.low + vec3f(t.x * square.wide, found.x, t.y * square.wide);
    out.shape = vec4f(slope / square.wide, found.y, dot(out.place - eye.at.xyz, eye.ahead.xyz));
    out.holds = vec4f(dot(unpack4x8unorm(square.air), shares), dot(unpack4x8unorm(square.lies), shares), speed);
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
    corner.clip = eye.clip * vec4f(eye.at.xyz + off * max(1.0 - SEEN / far, 0.12 / far), 1.0);
    return corner;
}

@fragment
fn close_behind(corner: Corner) -> Sums {
    let off = corner.place - eye.at.xyz;
    let front = nearness(eye, textureLoad(front, vec2u(corner.clip.xy), 0).x);
    let behind = corner.shape.w - 1.0 / max(front, 1e-4);
    let deep = max(corner.shape.z, 0.0);
    // Its edge has lobes a hand wide with fingers on them.
    let p = corner.place.xz + 0.09 * vec2f(noise(corner.place.zx * 6.0 + 3.0), noise(corner.place.xz * 6.0 + 5.0));
    let rough = 0.5 * noise(p * 1.8 + 9.0) + 0.3 * noise(p * 5.0) + 0.2 * noise(p * 14.0);
    let torn = clamp((rough - 0.25) * 2.0, 0.0, 1.0);
    // A little water stands in the hollows of the floor and runs along them, it is no round lens.
    let covers = smoothstep(0.0, 0.005, deep - torn * (0.006 + 0.75 * min(deep, 0.03)));
    // Thin water in front of it must not cut a hole into it. At an outline the nearer one counts.
    let w = covers * select(max(near_the_front(behind), 0.25), 4.0, behind < -0.1);
    let ahead = normalize(off);
    let thick = deep / max(abs(ahead.y), 0.25);
    // Small waves, more where it runs, fewer than the pixels far away can show.
    let fast = length(corner.holds.zw);
    let calm = min(1.0, 3.0 / corner.shape.w) * max(min(1.0, deep * 12.0), min(1.0, deep * 80.0) * min(fast, 1.5));
    let slope = corner.shape.xy + ripples(corner.place, corner.holds.zw) * (0.02 + 0.05 * min(fast, 2.0)) * calm;
    var normal = normalize(vec3f(-slope.x, 1.0, -slope.y));
    normal = select(normal, -normal, dot(normal, ahead) > 0.0);
    let turned = vec2f(dot(normal, eye.right.xyz), dot(normal, eye.up.xyz));
    // Foam is a net that the water carries and that gets thinner as its air goes.
    let net = carried(corner.place, corner.holds.zw);
    let air = clamp(corner.holds.x * 1.3 - 0.75 * net * (1.0 - 0.5 * corner.holds.x), 0.0, 1.0);
    return Sums(vec4f(w, w * (1.0 / corner.shape.w - front), w * air, covers * thick), vec4f(w * vec3f(turned, 1.0), covers));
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

fn carried(at: vec3f, speed: vec2f) -> f32 {
    const TURN: f32 = 1.1;
    let first = fract(eye.now.x / TURN);
    let second = fract(eye.now.x / TURN + 0.5);
    let share = 1.0 - abs(2.0 * first - 1.0);
    return share * cells(at.xz - speed * TURN * (first - 0.5))
        + (1.0 - share) * cells(at.xz + 13.7 - speed * TURN * (second - 0.5));
}

fn spot(cell: vec2f) -> vec2f {
    let p = vec2u(vec2i(cell) + 4096);
    var h = p.x * 0x9e3779b9u ^ p.y * 0x85ebca6bu;
    h = (h ^ (h >> 15u)) * 0xc2b2ae35u;
    return vec2f(f32(h & 0xffffu), f32(h >> 16u)) / 65535.0;
}

fn noise(p: vec2f) -> f32 {
    let low = floor(p);
    let t = (p - low) * (p - low) * (3.0 - 2.0 * (p - low));
    let near = mix(spot(low).x, spot(low + vec2f(1.0, 0.0)).x, t.x);
    return mix(near, mix(spot(low + vec2f(0.0, 1.0)).x, spot(low + vec2f(1.0)).x, t.x), t.y);
}

// 1 in the middle of round clear patches, 0 on the net between them. Large and small ones.
fn cells(p: vec2f) -> f32 {
    let bent = p + 0.05 * sin(p.yx * 11.0) + 0.02 * sin(p.yx * 31.0 + 1.0);
    return 0.6 * patch_at(bent * 4.0) + 0.4 * patch_at(bent * 10.0 + 5.3);
}

fn patch_at(p: vec2f) -> f32 {
    let low = floor(p);
    var near = 2.0;
    var next = 2.0;
    for (var i = 0; i < 9; i++) {
        let cell = low + vec2f(f32(i % 3 - 1), f32(i / 3 - 1));
        let far = distance(p, cell + spot(cell));
        next = min(next, max(far, near));
        near = min(near, far);
    }
    return smoothstep(0.02, 0.5, next - near);
}

fn waves(p: vec2f) -> vec2f {
    let a = p * 9.0 + 1.7 * sin(p.yx * 4.3);
    let b = p * 23.0 + 1.9 * sin(p.yx * 11.0 + 2.0);
    return vec2f(cos(a.x + 0.6 * a.y), cos(a.y - 0.8 * a.x)) + 0.6 * vec2f(cos(b.x - 0.7 * b.y), cos(b.y + 0.5 * b.x));
}
