// Moves the beads with their pieces and the water around them, and gives each its shape.

struct Rules {
    cells: vec3u,
    beads: u32,
    pull: vec3f,
    seconds: f32,
    cell: f32,
    step: u32,
    // How fast loose water draws together, m²/s.
    draws_together: f32,
    stirs: f32,
}

struct Piece {
    place: vec3f,
    name: u32,
    speed: vec3f,
    // Millilitres in 16 bits, then air and how dense, 8 each.
    holds: u32,
}

struct Bead {
    place: vec3f,
    name: u32,
    speed: vec3f,
    step: u32,
}

@group(0) @binding(0) var<uniform> rules: Rules;
@group(0) @binding(1) var<storage, read> pieces: array<Piece>;
@group(0) @binding(2) var<storage, read> handfuls: array<u32>;
@group(0) @binding(3) var<storage, read_write> beads: array<Bead>;
@group(0) @binding(4) var<storage, read_write> drawn: array<Drawn>;
@group(0) @binding(5) var flow: texture_3d<f32>;
@group(0) @binding(6) var level: texture_3d<f32>;
@group(0) @binding(7) var walls: texture_3d<f32>;
@group(0) @binding(8) var smoothly: sampler;

const REACH: f32 = 0.24;
const FARTHEST: f32 = 0.45;

fn chance(seed: u32) -> f32 {
    var x = seed * 0x9e3779b9u;
    x = (x ^ (x >> 15u)) * 0x85ebca6bu;
    x = (x ^ (x >> 13u)) * 0xc2b2ae35u;
    return f32((x ^ (x >> 16u)) >> 8u) / 16777216.0 - 0.5;
}

fn share(at: vec3f) -> vec3f {
    return at / (vec3f(rules.cells) * rules.cell);
}

fn away(at: vec3f) -> f32 {
    return textureSampleLevel(walls, smoothly, share(at), 0.0).x;
}

fn full(at: vec3f) -> f32 {
    return textureSampleLevel(flow, smoothly, share(at), 0.0).a;
}

// How fast something changes along each axis.
fn slope_of_walls(at: vec3f) -> vec3f {
    let e = vec2f(0.04, 0.0);
    return vec3f(
        away(at + e.xyy) - away(at - e.xyy),
        away(at + e.yxy) - away(at - e.yxy),
        away(at + e.yyx) - away(at - e.yyx),
    );
}

fn slope_of_water(at: vec3f) -> vec3f {
    let e = vec2f(0.1, 0.0);
    return vec3f(
        full(at + e.xyy) - full(at - e.xyy),
        full(at + e.yxy) - full(at - e.yxy),
        full(at + e.yyx) - full(at - e.yyx),
    ) / 0.2;
}

fn out_of_walls(at: vec3f, room: f32) -> vec3f {
    let far = away(at);
    if far >= room {
        return at;
    }
    let slope = slope_of_walls(at);
    let steep = length(slope);
    return at + select(vec3f(0.0), slope / steep, steep > 1e-4) * (room - far);
}

// Height of the lying water, how deep it is, and how firmly it rests. Between columns it is joined, between floors not.
fn lies(at: vec3f) -> vec3f {
    var place = share(at);
    let row = floor(at.y / rules.cell) + 0.5;
    place.y = row / f32(rules.cells.y);
    let found = textureSampleLevel(level, smoothly, place, 0.0);
    let much = max(found.z, 1e-4);
    return vec3f(found.x / much + row * rules.cell, found.y / much, select(0.0, found.w, found.z > 1e-3));
}

fn wavy(at: vec3f, seed: f32) -> vec3f {
    let a = at * 7.0 + seed;
    let b = at * 17.0 - seed;
    return vec3f(sin(a.y + 1.3 * sin(a.z)), sin(a.z + 1.3 * sin(a.x)), sin(a.x + 1.3 * sin(a.y)))
        + 0.5 * vec3f(sin(b.z + sin(b.y)), sin(b.x + sin(b.z)), sin(b.y + sin(b.x)));
}

@compute @workgroup_size(64)
fn move_beads(@builtin(global_invocation_id) id: vec3u) {
    let i = id.x;
    if i >= rules.beads {
        return;
    }
    let handful = handfuls[i / 4u];
    let slot = handful & 0xfffffu;
    let which = ((handful >> 20u) & 15u) * 4u + (i & 3u);
    let count = f32(((handful >> 24u) & 15u) + 1u) * 4.0;
    let piece = pieces[slot];
    let litres = f32(piece.holds & 0xffffu) / 1000.0;
    let air = f32((piece.holds >> 16u) & 255u) / 255.0;
    let dense = f32(piece.holds >> 24u) / 255.0;
    let seed = piece.name * 64u + which;
    let own = vec3f(chance(seed), chance(seed + 0x10000000u), chance(seed + 0x20000000u));
    let more = chance(seed + 0x30000000u) + 0.5;
    let wide = pow(litres / 1000.0, 1.0 / 3.0);

    var bead = beads[slot * 64u + which];
    var at = bead.place;
    if bead.name != piece.name || rules.step - bead.step > 1u {
        at = piece.place + own * wide * 1.6;
        bead.speed = piece.speed;
        bead.name = piece.name;
    } else {
        let here = textureSampleLevel(flow, smoothly, share(at), 0.0);
        let carried = select(piece.speed, here.xyz / max(here.a, 1e-4), here.a > 0.004);
        let joined = max(dense, smoothstep(0.01, 0.15, here.a));
        var goes = mix(piece.speed, carried, joined * 0.9);
        // Loose water pulls itself together to sheets and strings.
        let loose = 1.0 - dense;
        if loose > 0.05 {
            let pulls = slope_of_water(at) * rules.draws_together * loose;
            goes += pulls / max(1.0, length(pulls) / 0.8);
        }
        goes += wavy(at + own * 0.1, f32(rules.step) * 0.01) * rules.stirs * (0.15 + 0.12 * length(goes));
        let off = at - piece.place;
        let far = length(off);
        goes -= off / max(far, 1e-3) * max(far - REACH, 0.0) * 8.0;
        bead.speed = mix(goes, bead.speed, 0.6 * loose);
        at += bead.speed * rules.seconds;
    }
    let off = at - piece.place;
    at = piece.place + off * min(1.0, FARTHEST / max(length(off), 1e-3));
    at = out_of_walls(at, 0.012);
    bead.place = at;
    bead.step = rules.step;
    beads[slot * 64u + which] = bead;

    // Its shape: a ball, a flat disc across where the water thins out, or a part of a level.
    let side = pow(litres / 1000.0 / count, 1.0 / 3.0);
    let found = lies(at);
    let lie = min(found.z * 1.3, 1.0) * dense;
    var normal = vec3f(0.0, 1.0, 0.0);
    var across = side * (0.55 + 1.1 * more * more * more);
    var along = across;
    if lie < 0.98 {
        let slope = slope_of_water(at);
        let steep = length(slope);
        let flat = smoothstep(0.1, 1.5, steep) * 0.8;
        normal = normalize(own * 0.3 + vec3f(0.0, 0.01, 0.0) - slope / max(steep, 0.05));
        along = across / ((1.0 + flat) * (1.0 + flat));
        across *= 1.0 + flat;
    }
    if lie > 0.02 {
        let e = vec2f(0.1, 0.0);
        let slope = vec2f(
            lies(at + e.xyy).x - lies(at - e.xyy).x,
            lies(at + e.yyx).x - lies(at - e.yyx).x,
        ) / 0.2;
        let up = normalize(vec3f(-clamp(slope.x, -1.0, 1.0), 1.0, -clamp(slope.y, -1.0, 1.0)));
        normal = normalize(mix(normal * sign(normal.y + 1e-5), up, lie));
        at.y = mix(at.y, found.x, lie);
        let deep = clamp(found.y, 0.012, side);
        across = mix(across, 1.6 * sqrt(side * side * side / deep), lie);
        along = mix(along, 0.25 * deep, lie);
    }
    let froth = clamp(air * 1.25 - 0.15 + 0.55 * chance(piece.name * 3u) + 0.35 * own.x, 0.0, 1.0);
    let fast = min(length(bead.speed) * 0.35 + 0.12, 1.0) * 0.44;

    var out: Drawn;
    out.place = at;
    out.normal = pack4x8snorm(vec4f(normal, 0.0));
    out.radii = pack2x16float(1.7 * vec2f(across, max(along, 0.004)));
    out.kinds = pack4x8snorm(vec4f(froth, lie, own.x * fast, own.z * fast));
    out.depth = found.y;
    drawn[i] = out;
}
