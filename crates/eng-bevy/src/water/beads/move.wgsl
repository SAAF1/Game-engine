// Moves the beads with their pieces and the water around them, and gives each its shape.

struct Rules {
    cells: vec3u,
    beads: u32,
    pull: vec3f,
    seconds: f32,
    cell: f32,
    step: u32,
    // How fast loose water draws together, m/s.
    draws_together: f32,
    stirs: f32,
    wind: vec3f,
    // 1 if beads go with their piece's stretch and spin, 0 if all go at its one speed.
    rides: f32,
    // 1 if falling water keeps together where there is much of it.
    keeps: f32,
}

struct Piece {
    place: vec3f,
    name: u32,
    speed: vec3f,
    // Millilitres in 16 bits, then air and how surely it rests, 8 each.
    holds: u32,
    // Half floats: how much faster the water is a metre further along x, y and z, 1/s, and how much it is a part of a sheet,
    // see sheets.rs.
    stretch: array<u32, 5>,
    // From its middle to the edge of its patch of the sheet: sideways, then along the way it goes.
    patch_of: array<u32, 3>,
}

struct Bead {
    place: vec3f,
    name: u32,
    speed: vec3f,
    // The step it was last moved in, 16 bits, its age in steps up to 63, then whether it flies alone, then 1.
    state: u32,
}

const ALONE: u32 = 0x40000000u;
const THERE: u32 = 0x80000000u;

@group(0) @binding(0) var<uniform> rules: Rules;
@group(0) @binding(1) var<storage, read> pieces: array<Piece>;
@group(0) @binding(2) var<storage, read> handfuls: array<u32>;
@group(0) @binding(3) var<storage, read_write> beads: array<Bead>;
@group(0) @binding(4) var<storage, read_write> drawn: array<Drawn>;
@group(0) @binding(5) var flow: texture_3d<f32>;
@group(0) @binding(6) var level: texture_3d<f32>;
@group(0) @binding(7) var walls: texture_3d<f32>;
@group(0) @binding(8) var smoothly: sampler;
// How full small cells are with beads, in thousandths. The grid is repeated through space: what is FINE * SMALL metres
// apart shares cells, which does no harm.
@group(0) @binding(9) var<storage, read_write> small_cells: array<atomic<u32>>;

const FINE: i32 = 64;
const SMALL: f32 = 0.0625;
const THOUSAND: f32 = 1000.0;

const FARTHEST: f32 = 0.45;

// Whether a bead was there a step ago and belongs to this piece.
fn known(bead: Bead, piece: Piece) -> bool {
    return bead.name == piece.name && bead.state >= THERE && ((rules.step - bead.state) & 0xffffu) <= 1u;
}

// How much faster a bead is than its piece, for its place in it.
fn ride(piece: Piece, off: vec3f) -> vec3f {
    let a = unpack2x16float(piece.stretch[0]);
    let b = unpack2x16float(piece.stretch[1]);
    let c = unpack2x16float(piece.stretch[2]);
    let d = unpack2x16float(piece.stretch[3]);
    let e = unpack2x16float(piece.stretch[4]);
    return mat3x3f(vec3f(a, b.x), vec3f(b.y, c), vec3f(d, e.x)) * off * rules.rides;
}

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

fn small_cell(at: vec3i) -> u32 {
    let wrapped = vec3u(at & vec3i(FINE - 1));
    return wrapped.x + u32(FINE) * (wrapped.y + u32(FINE) * wrapped.z);
}

fn corner_of(i: u32) -> vec3i {
    return vec3i(vec3u(i & 1u, (i >> 1u) & 1u, i >> 2u));
}

// How full of other beads it is around one, and how that changes along each axis, for each metre.
fn others(at: vec3f, own: f32) -> vec4f {
    let place = at / SMALL - 0.5;
    let low = floor(place);
    let part = place - low;
    var sum = vec4f(0.0);
    for (var i = 0u; i < 8u; i++) {
        let on = corner_of(i);
        let w = select(1.0 - part, part, on == vec3i(1));
        let up = select(vec3f(-1.0), vec3f(1.0), on == vec3i(1));
        let share = w.x * w.y * w.z;
        let there = f32(atomicLoad(&small_cells[small_cell(vec3i(low) + on)])) / THOUSAND - own * share;
        sum += there * vec4f(up * w.yzx * w.zxy, share);
    }
    return vec4f(sum.xyz / SMALL, sum.w);
}

struct Which {
    slot: u32,
    bead: u32,
    count: f32,
}

fn which_one(i: u32) -> Which {
    let handful = handfuls[i / 4u];
    return Which(
        handful & 0xfffffu,
        ((handful >> 20u) & 15u) * 4u + (i & 3u),
        f32(((handful >> 24u) & 15u) + 1u) * 4.0,
    );
}

// Tells the small cells where the beads were.
@compute @workgroup_size(64)
fn gather(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= rules.beads {
        return;
    }
    let which = which_one(id.x);
    let piece = pieces[which.slot];
    let bead = beads[which.slot * 64u + which.bead];
    if !known(bead, piece) || (bead.state & ALONE) != 0u {
        return;
    }
    let fills = f32(piece.holds & 0xffffu) * 1e-6 / which.count / (SMALL * SMALL * SMALL);
    let place = bead.place / SMALL - 0.5;
    let low = floor(place);
    let part = place - low;
    for (var i = 0u; i < 8u; i++) {
        let on = corner_of(i);
        let w = select(1.0 - part, part, on == vec3i(1));
        atomicAdd(&small_cells[small_cell(vec3i(low) + on)], u32(w.x * w.y * w.z * fills * THOUSAND + 0.5));
    }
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

// Evenly spread in a ball of size 1.
fn home(seed: u32) -> vec3f {
    let up = 2.0 * chance(seed + 0x40000000u);
    let turn = 6.2832 * chance(seed + 0x50000000u);
    let far = pow(chance(seed + 0x60000000u) + 0.5, 1.0 / 3.0);
    return far * vec3f(sqrt(1.0 - up * up) * vec2f(cos(turn), sin(turn)), up);
}

// Its place on its patch, spread evenly so that no pattern shows, and how near it is to the edge.
fn on_patch(which: Which, name: u32, own: vec3f) -> vec3f {
    let turn = 2.39996 * f32(which.bead) + 6.2832 * chance(name) + own.y;
    let far = sqrt((f32(which.bead) + 0.5) / which.count);
    let at = (1.15 * far + 0.12 * own.x) * vec2f(cos(turn), sin(turn));
    // Its lower end runs out into fingers.
    let finger = 0.5 + 0.5 * sin(at.x * 9.0 + 40.0 * chance(name + 7u)) * cos(at.x * 4.0 + 40.0 * chance(name + 3u));
    return vec3f(at.x, at.y * mix(1.0, 0.7 + 0.9 * finger, smoothstep(0.0, 0.6, at.y)), far);
}

@compute @workgroup_size(64)
fn move_beads(@builtin(global_invocation_id) id: vec3u) {
    let i = id.x;
    if i >= rules.beads {
        return;
    }
    let which = which_one(i);
    let piece = pieces[which.slot];
    let kept = which.slot * 64u + which.bead;
    let litres = f32(piece.holds & 0xffffu) / 1000.0;
    let air = f32((piece.holds >> 16u) & 255u) / 255.0;
    let dense = f32(piece.holds >> 24u) / 255.0;
    let seed = piece.name * 64u + which.bead;
    let own = vec3f(chance(seed), chance(seed + 0x10000000u), chance(seed + 0x20000000u));
    let more = chance(seed + 0x30000000u) + 0.5;
    let wide = pow(litres / 1000.0, 1.0 / 3.0);

    let side = pow(litres / 1000.0 / which.count, 1.0 / 3.0);
    let fills = pow(side / SMALL, 3.0);

    let a = unpack2x16float(piece.patch_of[0]);
    let b = unpack2x16float(piece.patch_of[1]);
    let sheet_across = vec3f(a, b.x);
    let sheet_along = vec3f(b.y, unpack2x16float(piece.patch_of[2]));
    let sheet = unpack2x16float(piece.stretch[4]).y;
    let patch_at = on_patch(which, piece.name, own);
    let in_sheet = piece.place + sheet_across * patch_at.x + sheet_along * patch_at.y;

    var around = vec4f(0.0);
    var bead = beads[kept];
    var at = bead.place;
    let loose = 1.0 - dense;
    var age = (bead.state >> 16u) & 63u;
    var alone = (bead.state & ALONE) != 0u;
    // One that flew too far or landed begins again in its piece.
    if !known(bead, piece) || alone && (distance(at, piece.place) > FARTHEST || away(at) < 0.02) {
        at = mix(piece.place + home(seed) * wide, in_sheet, sheet);
        bead.speed = piece.speed + ride(piece, at - piece.place);
        bead.name = piece.name;
        age = 0u;
        alone = false;
    }
    let off = at - piece.place;
    let here = textureSampleLevel(flow, smoothly, share(at), 0.0);
    around = others(at, select(fills, 0.0, alone));
    // How much it is in the thick of water that falls.
    let body = rules.keeps * loose * smoothstep(0.015, 0.09, here.a);
    if alone {
        let against = bead.speed - rules.wind;
        bead.speed += (rules.pull - against * length(against) * 0.1) * rules.seconds;
        // Back in thick water it is part of it again.
        alone = around.w < 0.5;
    } else {
        let carried = select(piece.speed, here.xyz / max(here.a, 1e-4), here.a > 0.004);
        // Its own piece says how it goes, the more water there is around the more all of them together.
        let joined = max(dense, smoothstep(0.15, 0.6, here.a));
        var goes = mix(piece.speed + ride(piece, off), carried, joined * 0.9);
        // Loose water pulls itself together to sheets and strings, but not into one spot.
        if loose > 0.05 {
            let steep = length(around.xyz);
            let wants = clamp((0.7 - around.w) * 2.0, -1.5, 1.0) * smoothstep(0.2, 3.0, steep);
            goes += around.xyz / max(steep, 1e-3) * wants * rules.draws_together * loose;
        }
        goes += wavy(at + own * 0.1, f32(rules.step) * 0.01) * rules.stirs * (0.15 + 0.12 * length(goes));
        // Each has a place of its own in the room its piece has: the emptier, the more.
        let room = min(clamp(0.75 * wide / pow(clamp(here.a, 0.02, 1.0), 1.0 / 3.0), 0.1, 0.36), mix(0.36, 0.24, body));
        // What falls together is drawn out along its way, or each piece would be a ball of its own.
        let its_way = piece.speed / max(length(piece.speed), 1e-3);
        let long_drawn = body * smoothstep(0.8, 3.0, length(piece.speed));
        let ball = home(seed) * room;
        let homes = ball * (1.0 - 0.35 * long_drawn) + its_way * dot(ball, its_way) * 1.15 * long_drawn;
        goes += (piece.place + homes - at) * mix(mix(mix(3.0, 0.5, rules.rides), 3.0, body), 1.0, dense);
        goes = mix(goes, piece.speed + (in_sheet - at) * 8.0, sheet);
        bead.speed = mix(goes, bead.speed, 0.6 * loose * (1.0 - sheet));
        // Pulled too far, or thin and in the wind, it lets go.
        let hold = mix(mix(0.24, 0.42, more), FARTHEST, body);
        let thin = (1.0 - smoothstep(0.02, 0.12, around.w)) * length(bead.speed - rules.wind) * 0.004 * (1.0 - body);
        alone = rules.rides > 0.0 && age > 10u && dense < 0.3 && sheet < 0.4 && (length(off) > hold || chance(seed ^ rules.step) + 0.5 < thin);
        if alone {
            // What tears it off throws each its own way.
            bead.speed += own * vec3f(1.6, 1.0, 1.6);
        }
    }
    at += bead.speed * rules.seconds;
    let farther = at - piece.place;
    at = piece.place + farther * min(1.0, FARTHEST / max(length(farther), 1e-3));
    if !alone {
        at = out_of_walls(at, 0.012);
    }
    bead.place = at;
    age = min(age + 1u, 63u);
    bead.state = THERE | select(0u, ALONE, alone) | (age << 16u) | (rules.step & 0xffffu);
    beads[kept] = bead;

    // Its shape: a ball, a flat disc across where the water thins out, or a part of a level.
    let found = lies(at);
    let lie = smoothstep(0.25, 0.8, found.z * dense);
    var normal = vec3f(0.0, 1.0, 0.0);
    // One alone is a drop. Among others it reaches over to them.
    var across = side * mix(0.2, 0.62, max(smoothstep(0.0, 0.6, around.w), 0.85 * body)) * (0.6 + 0.6 * more);
    var along = across;
    if lie < 0.98 {
        let steep = length(around.xyz);
        let flat = smoothstep(0.3, 1.2, steep * SMALL / max(around.w, 0.1));
        normal = normalize(own * 0.4 + vec3f(0.0, 0.01, 0.0) - around.xyz / max(steep, 0.5));
        along = across / (1.0 + flat);
        across *= 1.0 + 0.4 * flat;
    }
    // What falls is drawn long, the faster the longer.
    let runs = length(bead.speed);
    let long = smoothstep(0.8, 3.0, runs) * loose * (1.0 - lie);
    if long > 0.0 {
        normal = select(normal, normalize(bead.speed + 0.12 * runs * own), long > 0.15);
        let even = sqrt(across * along);
        across = mix(across, 0.75 * even, long);
        along = mix(along, 1.9 * even, long);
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
        across = mix(across, min(1.6 * sqrt(side * side * side / deep), 0.22), lie);
        along = mix(along, 0.25 * deep, lie);
    }
    // On a sheet all lie side by side as strands along the way it goes, each covering its share of it.
    if sheet > 0.01 && !alone {
        let half = vec2f(length(sheet_across), length(sheet_along));
        let share = sqrt(half.x * half.y * 3.1416 / which.count) * (1.15 - 0.5 * patch_at.z * patch_at.z) * (0.8 + 0.4 * more);
        let strand = smoothstep(0.3, 0.8, sheet);
        along = mix(along, share, smoothstep(0.0, 0.3, sheet)) * mix(1.0, 2.2, strand);
        across = mix(across, share, smoothstep(0.0, 0.3, sheet)) * mix(1.0, 0.5, strand);
        normal = select(normal, normalize(sheet_along + 0.15 * half.y * own), strand > 0.0);
    }
    // What is alone is a drop and no part of the skin.
    // Thin water must not hide what is behind it, and what lies is drawn by its level.
    var joins = max(smoothstep(mix(0.1, 0.03, body), mix(0.45, 0.15, body), around.w), smoothstep(0.2, 0.5, sheet)) * (1.0 - lie);
    if alone {
        joins = 0.0;
    }
    // New ones grow, and those that are about to end shrink.
    let grown = min(f32(age) / 6.0, 1.0) * (1.0 - smoothstep(0.8, 1.0, distance(at, piece.place) / FARTHEST));
    let patches = wavy(piece.place * 0.6 + own * 0.05, f32(rules.step) * 0.005).x;
    let froth = clamp(air * (1.0 - 0.4 * loose) + (0.15 * patches + 0.3 * own.x) * loose, 0.0, 1.0);
    let fast = min(length(bead.speed) * 0.35 + 0.12, 1.0) * 0.44;

    var out: Drawn;
    out.place = at;
    out.radii = select(0u, pack2x16float(1.7 * vec2f(across, max(along, 0.004)) * joins * min(f32(age) / 6.0, 1.0)), joins > 0.35);
    out.normal = pack4x8snorm(vec4f(select(normal, bead.speed / FASTEST, out.radii == 0u), select(0.0, 1.0, joins > 0.85 && (froth > 0.5 || body > 0.6))));
    out.kinds = pack4x8snorm(vec4f(froth, lie, mix(own.xz, own.xz * fast, lie)));
    // It is drawn larger than it is so that it joins the others, but it holds no more water for that.
    let shown = 1.7 * vec2f(across, max(along, 0.004));
    out.depth = mix(min(side * side * side / (4.19 * shown.x * shown.x * shown.y), 1.0), found.y, lie);
    out.drop = clamp(side * 0.25, 0.003, 0.006) * (0.35 + 0.9 * more * more * more) * (1.0 - joins) * (1.0 - lie) * grown;
    drawn[i] = out;
}
