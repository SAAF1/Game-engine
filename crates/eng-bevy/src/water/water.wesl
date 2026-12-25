import bevy_pbr::render::{
    mesh_functions::get_tag,
    mesh_types::MESH_FLAGS_SHADOW_RECEIVER_BIT,
    mesh_view_bindings::view,
    pbr_functions::{apply_pbr_lighting, calculate_view, main_pass_post_lighting_processing},
    pbr_types::{pbr_input_new, STANDARD_MATERIAL_FLAGS_FOG_ENABLED_BIT},
    view_transformations::position_world_to_clip,
};
@if(PREPASS_PIPELINE)
import bevy_pbr::prepass::io::Vertex;
@if(!PREPASS_PIPELINE)
import bevy_pbr::render::forward_io::Vertex;
@if(PREPASS_PIPELINE && MOTION_VECTOR_PREPASS)
import bevy_pbr::prepass::bindings::previous_view_uniforms;

// These structs are filled in by `sea.rs`, `hulls.rs` and `mod.rs`.
struct Wave {
    direction: vec2<f32>,
    k: f32,
    phase: f32,
    amplitude: f32,
    sideways: f32,
    groups: vec2<f32>,
}

struct Hull {
    ship_from_render: mat4x4<f32>,
    low: vec3<f32>,
    cells_per_metre: f32,
    high: vec3<f32>,
    first_cell: u32,
    cells: vec2<u32>,
    foam_size: vec2<u32>,
    foam_low: vec2<f32>,
    foam_per_metre: f32,
    first_foam: u32,
}

struct Patch {
    center: vec2<f32>,
    astern: vec2<f32>,
    half_size: vec2<f32>,
    spare: vec2<f32>,
}

const PATCH_CELLS: vec2<f32> = vec2(40.0, 96.0);

struct WakeTerm {
    points: array<vec4<f32>, 25>,
    count: u32,
    half_length: f32,
    half_beam: f32,
    reach: f32,
}

struct Rings {
    radii: array<vec4<f32>, 80>,
    center: vec2<f32>,
    middle: f32,
    half_width: f32,
    rings: u32,
    sectors: u32,
}

struct Sea {
    waves: array<Wave, 128>,
    hulls: array<Hull, 8>,
    patches: array<Patch, 8>,
    rings: Rings,
    tiles: array<vec4<f32>, 4>,
    noise_origin: vec2<f32>,
    level: f32,
    real_end: u32,
    distant_end: u32,
    ripple_end: u32,
    hull_count: u32,
    patch_count: u32,
    show_depth: u32,
    show_mirror: u32,
    roughness: f32,
    whitecaps: f32,
    time: f32,
    steepest: f32,
    bunching: f32,
    wakes: array<WakeTerm, 8>,
    /// The real waves' phases when the last picture was drawn, four to a vector.
    phases_before: array<vec4<f32>, 32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> sea: Sea;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var<storage, read> interiors: array<vec4<f32>>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var mirror_picture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var mirror_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var ripples_0: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(5) var ripple_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(6) var ripples_1: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(7) var ripples_2: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(8) var streaks: texture_2d<f32>;

struct Varyings {
    @builtin(position) position: vec4<f32>,
    @location(0) world: vec3<f32>,
    /// Where this bit of water would be without waves.
    @location(1) rest: vec2<f32>,
    /// 0 for the sea, otherwise a patch.
    @location(2) @interpolate(flat) part: u32,
    /// Where the same water was when the last picture was drawn.
    @if(PREPASS_PIPELINE && MOTION_VECTOR_PREPASS)
    @location(3) before: vec3<f32>,
}

@vertex
fn vertex(in: Vertex) -> Varyings {
    let part = get_tag(in.instance_index);
    var out: Varyings;
    out.part = part;
    if part == 0u {
        let corner = sea_corner(u32(in.position.z), in.position.x);
        out.rest = corner.xy;
        out.world = raise(corner.xy, corner.z, false);
        @if(PREPASS_PIPELINE && MOTION_VECTOR_PREPASS)
        out.before = raise(corner.xy, corner.z, true);
    } else {
        let p = sea.patches[part - 1u];
        let across = vec2(p.astern.y, -p.astern.x);
        let place = (in.position.xz * 2.0 - 1.0) * p.half_size;
        let cell = 2.0 * p.half_size / PATCH_CELLS;
        out.rest = p.center + across * place.x + p.astern * place.y;
        out.world = raise(out.rest, max(cell.x, cell.y), false);
        @if(PREPASS_PIPELINE && MOTION_VECTOR_PREPASS)
        out.before = raise(out.rest, max(cell.x, cell.y), true);
        // At its edge the patch follows the sea's coarse triangles, so that the two meet.
        let fine = smoothstep(0.0, 5.0, inside_patches(out.rest));
        if fine < 1.0 {
            out.world = mix(sea_surface(out.rest, false), out.world, fine);
            @if(PREPASS_PIPELINE && MOTION_VECTOR_PREPASS)
            out.before = mix(sea_surface(out.rest, true), out.before, fine);
        }
    }
    out.position = position_world_to_clip(out.world);
    return out;
}

/// Where the real waves carry the water that rests at `rest`. Waves too short for corners `spacing`
/// apart would turn into noise, so they fade into the shading. `before` is when the last picture was drawn.
fn raise(rest: vec2<f32>, spacing: f32, before: bool) -> vec3<f32> {
    var world = vec3(rest.x, sea.level, rest.y);
    for (var i = 0u; i < sea.real_end; i++) {
        let w = sea.waves[i];
        let drawn = 1.0 - smoothstep(1.4, 2.4, w.k * spacing);
        let phase = select(w.phase, sea.phases_before[i / 4u][i % 4u], before);
        let angle = w.k * dot(w.direction, rest) + phase;
        let sideways = drawn * w.sideways * cos(angle) * w.direction;
        world += vec3(sideways.x, drawn * w.amplitude * sin(angle), sideways.y);
    }
    return world;
}

fn radius(ring: u32) -> f32 {
    return sea.rings.radii[ring / 4u][ring % 4u];
}

const TAU: f32 = 6.283185307;
/// Half of the sectors inside the view, as a share of all of them. The rest lie outside it.
const HALF_IN_SHARE: f32 = 0.4375;

/// Undisturbed place of a corner of the sea, and how far it is from its neighbours.
fn sea_corner(ring: u32, sector: f32) -> vec3<f32> {
    let sectors = f32(sea.rings.sectors);
    let half_in = sectors * HALF_IN_SHARE;
    let half_out = sectors * 0.5 - half_in;
    // Sectors count from the middle of the view, to both sides.
    let s = sector - sectors / 2.0;
    let wide = sea.rings.half_width;
    let outside = max(abs(s) - half_in, 0.0) / half_out;
    let angle = min(abs(s), half_in) / half_in * wide + outside * (TAU / 2.0 - wide);
    let turn = select(wide / half_in, (TAU / 2.0 - wide) / half_out, outside > 0.0);
    let r = radius(ring);
    let gap = max(radius(min(ring + 1u, sea.rings.rings - 1u)) - r, r - radius(max(ring, 1u) - 1u));
    let bearing = sea.rings.middle + sign(s) * angle;
    return vec3(sea.rings.center + r * vec2(cos(bearing), sin(bearing)), max(gap, r * turn));
}

/// The sea mesh's surface at any undisturbed place: finds the triangle there and blends its corners.
fn sea_surface(rest: vec2<f32>, before: bool) -> vec3<f32> {
    let sectors = f32(sea.rings.sectors);
    let half_in = sectors * HALF_IN_SHARE;
    let half_out = sectors * 0.5 - half_in;
    let away = rest - sea.rings.center;
    let r = length(away);
    var ring = 0u;
    // Starts at the largest power of two below the most rings there can be.
    for (var jump = 256u; jump > 0u; jump /= 2u) {
        if ring + jump < sea.rings.rings - 1u && radius(ring + jump) <= r {
            ring += jump;
        }
    }
    let bearing = atan2(away.y, away.x) - sea.rings.middle;
    let turned = bearing - TAU * round(bearing / TAU);
    let wide = sea.rings.half_width;
    let inside = min(abs(turned), wide) / wide * half_in;
    let outside = max(abs(turned) - wide, 0.0) / (TAU / 2.0 - wide) * half_out;
    let sector = clamp(floor(sign(turned) * (inside + outside) + sectors / 2.0), 0.0, sectors - 1.0);

    let a = sea_corner(ring, sector);
    let b = sea_corner(ring, sector + 1.0);
    let c = sea_corner(ring + 1u, sector);
    let d = sea_corner(ring + 1u, sector + 1.0);
    // Cells are split from `a` to `d`, as in `sea_mesh`.
    let diagonal = d.xy - a.xy;
    let first = cross2(diagonal, rest - a.xy) * cross2(diagonal, b.xy - a.xy) > 0.0;
    let third = select(c, b, first);
    let whole = cross2(diagonal, third.xy - a.xy);
    let to_third = cross2(diagonal, rest - a.xy) / whole;
    let to_d = cross2(rest - a.xy, third.xy - a.xy) / whole;
    return raise(a.xy, a.z, before) * (1.0 - to_third - to_d)
        + raise(d.xy, d.z, before) * to_d
        + raise(third.xy, third.z, before) * to_third;
}

fn cross2(a: vec2<f32>, b: vec2<f32>) -> f32 {
    return a.x * b.y - a.y * b.x;
}

/// Metres to the nearest way out of the patches, or less than 0 outside all of them.
fn inside_patches(rest: vec2<f32>) -> f32 {
    var deepest = -1000.0;
    for (var i = 0u; i < sea.patch_count; i++) {
        let p = sea.patches[i];
        let away = rest - p.center;
        let place = vec2(dot(away, vec2(p.astern.y, -p.astern.x)), dot(away, p.astern));
        let left = p.half_size - abs(place);
        deepest = max(deepest, min(left.x, left.y));
    }
    return deepest;
}

/// The sea leaves out what a patch draws, except for a seam where both draw nearly the same surface. With a
/// seam of only 0.1 m, about one pixel in six million stayed empty.
fn covered_by_patch(in: Varyings) -> bool {
    return in.part == 0u && inside_patches(in.rest) > 0.5;
}

// ---------------------------------------------------------------- Ships

struct Ships {
    inside: bool,
    /// Metres to the nearest hull, 1000 when none is near.
    distance: f32,
}

fn check_ships(world: vec3<f32>) -> Ships {
    var result = Ships(false, 1000.0);
    for (var i = 0u; i < sea.hull_count; i++) {
        let p = (sea.hulls[i].ship_from_render * vec4(world, 1.0)).xyz;
        if all(p >= sea.hulls[i].low) && all(p <= sea.hulls[i].high) && is_inside(i, p) {
            result.inside = true;
        }
        result.distance = min(result.distance, hull_distance(i, p.xz));
    }
    return result;
}

/// Looking up from inside a closed volume, more of its triangles lead out than in.
fn is_inside(i: u32, p: vec3<f32>) -> bool {
    let cells = sea.hulls[i].cells;
    let cell = min(vec2<u32>(max(floor((p.xz - sea.hulls[i].low.xz) * sea.hulls[i].cells_per_metre), vec2(0.0))), cells - 1u);
    let list = interiors[sea.hulls[i].first_cell + cell.y * cells.x + cell.x];
    let end = u32(list.x) + 3u * u32(list.y);
    var out = 0.0;
    for (var at = u32(list.x); at < end; at += 3u) {
        let ab = interiors[at];
        let c = interiors[at + 1u];
        let below = (crosses(p.xz, ab.xy, ab.zw) != crosses(p.xz, ab.zw, c.xy)) != crosses(p.xz, c.xy, ab.xy);
        let height_and_way = interiors[at + 2u].xy;
        if below && height_and_way.x + dot(c.zw, p.xz - ab.xy) > p.y {
            out += height_and_way.y;
        }
    }
    return out != 0.0;
}

/// Whether a line from `p` towards +x crosses the edge. Two triangles that share an edge get exactly
/// the same answer, so no point is ever under both or neither of them.
fn crosses(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> bool {
    if (a.y > p.y) == (b.y > p.y) {
        return false;
    }
    let low = select(b, a, a.y < b.y);
    let high = select(a, b, a.y < b.y);
    return p.x < low.x + (p.y - low.y) / (high.y - low.y) * (high.x - low.x);
}

fn hull_distance(i: u32, p: vec2<f32>) -> f32 {
    let size = sea.hulls[i].foam_size;
    let at = (p - sea.hulls[i].foam_low) * sea.hulls[i].foam_per_metre;
    if any(at < vec2(0.0)) || any(at >= vec2<f32>(size) - 1.0) {
        return 1000.0;
    }
    let node = vec2<u32>(at);
    let f = fract(at);
    let first = node.y * size.x + node.x;
    return mix(
        mix(foam_node(i, first), foam_node(i, first + 1u), f.x),
        mix(foam_node(i, first + size.x), foam_node(i, first + size.x + 1u), f.x),
        f.y,
    );
}

fn foam_node(i: u32, n: u32) -> f32 {
    return interiors[sea.hulls[i].first_foam + n / 4u][n % 4u];
}

// ---------------------------------------------------------------- Surface

struct Surface {
    slope: vec2<f32>,
    /// Slope variance of the waves too small to see from here.
    hidden: f32,
    /// From -1 in the deepest trough to 1 where the crests of all real waves meet.
    crest: f32,
    /// How much waves of 2 to 10 m bunch the water up here, in standard deviations. Then the share of their
    /// variance that is too small to see from here.
    bunched: f32,
    unseen: f32,
}

/// `dx` and `dy` are how far one pixel reaches over the water, `away` how far it is from the eye.
fn surface(rest: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>, away: f32) -> Surface {
    // Gusts make some patches rougher than others.
    let gusts = 0.4 + 1.2 * mix(noise(rest, 1.0 / 32.0), noise(rest, 1.0 / 128.0), 0.5);
    // The simulation has only a few waves. Close by they must be seen as they are, but toward the
    // horizon they line up in rows, so there the light comes from many made-up waves instead.
    // A wind makes enough waves by itself.
    let windy = sea.steepest > 0.0;
    let far = select(smoothstep(60.0, 350.0, away), 0.0, windy);
    let real_share = 1.0 - 0.75 * far;
    var out = Surface(vec2(0.0), 0.0, 0.0, 0.0, 0.0);
    var squeeze = vec3(0.0);
    var steepest = 0.0;
    var crest = 0.0;

    for (var i = 0u; i < sea.real_end; i++) {
        let w = sea.waves[i];
        let d = w.direction;
        let angle = w.k * dot(d, rest) + w.phase;
        let seen = seen_share(w, dx, dy);
        let steep = w.k * w.amplitude;
        out.slope += d * steep * real_share * cos(angle) * seen;
        out.hidden += 0.5 * steep * steep * (1.0 - seen * seen);
        squeeze += w.k * w.sideways * sin(angle) * seen * vec3(d.x * d.x, d.x * d.y, d.y * d.y);
        crest += steep * real_share * sin(angle);
        steepest += steep;
    }
    // The real waves also bunch the water up sideways, which steepens their slopes.
    let a = 1.0 - squeeze.x;
    let b = -squeeze.y;
    let c = 1.0 - squeeze.z;
    out.slope = vec2(c * out.slope.x - b * out.slope.y, a * out.slope.y - b * out.slope.x) / (a * c - b * b);

    for (var i = sea.real_end; i < sea.ripple_end; i++) {
        let w = sea.waves[i];
        let distant = i < sea.distant_end;
        if distant && far == 0.0 {
            continue;
        }
        let steep = w.k * w.amplitude * select(gusts, far, distant);
        let seen = seen_share(w, dx, dy);
        out.hidden += 0.5 * steep * steep * (1.0 - seen * seen);
        if seen < 0.02 {
            continue;
        }
        let d = w.direction;
        let side = vec2(-d.y, d.x);
        // `GROUPS` in `sea.rs`. The factor keeps the average steepness the same.
        let slow = w.k * vec2(dot(0.11 * d + 0.17 * side, rest), dot(0.13 * d - 0.19 * side, rest)) + w.groups;
        let group = 2.48 * (0.55 + 0.45 * sin(slow.x)) * (0.55 + 0.45 * sin(slow.y));
        let angle = w.k * dot(d, rest) + w.phase;
        out.slope += d * steep * group * cos(angle) * seen;
        if distant {
            crest += steep * group * sin(angle);
        }
    }
    if windy {
        var ripples = vec2(0.0);
        var bunched = 0.0;
        for (var i = 0u; i < 3u; i++) {
            let ripple = tile(i, rest, dx, dy);
            ripples += gusts * ripple.xy;
            bunched += gusts * ripple.w;
            let lost = max(ripple.z - dot(ripple.xy, ripple.xy), 0.0);
            out.hidden += gusts * gusts * lost;
            if i == 0u {
                out.bunched += ripple.w / sea.bunching;
                out.unseen += lost / (sea.bunching * sea.bunching);
            }
        }
        // Water bunches up at crests, which makes them sharp and troughs flat. This is exact for waves that
        // all run one way.
        out.slope += ripples / max(1.0 - bunched, 0.35);
    }
    out.crest = clamp(crest / max(select(steepest, sea.steepest, windy), 1e-6), -1.0, 1.0);
    return out;
}

/// Average slope of the ripples in one pixel, and of its square. `ripples.rs` lays the tiles out.
fn tile(i: u32, rest: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> vec4<f32> {
    let t = sea.tiles[i];
    let turn = mat2x2(vec2(t.w, -t.z), vec2(t.z, t.w));
    let at = turn * rest + t.xy;
    switch i {
        case 0u: { return textureSampleGrad(ripples_0, ripple_sampler, at, turn * dx, turn * dy); }
        case 1u: { return textureSampleGrad(ripples_1, ripple_sampler, at, turn * dx, turn * dy); }
        case 3u: { return textureSampleGrad(streaks, ripple_sampler, at, turn * dx, turn * dy); }
        default: { return textureSampleGrad(ripples_2, ripple_sampler, at, turn * dx, turn * dy); }
    }
}

/// How much of a wave is left after averaging it over one pixel. Picking a single point instead would
/// make distant water flicker.
fn seen_share(w: Wave, dx: vec2<f32>, dy: vec2<f32>) -> f32 {
    let step = w.k * vec2(dot(w.direction, dx), dot(w.direction, dy));
    return exp(-0.7 * dot(step, step));
}

/// Smooth noise from 0 to 1, `scale` cells per metre. The scale must be a power of two, so that the
/// pattern fits exactly into the 1024 m after which the origin wraps around.
fn noise(rest: vec2<f32>, scale: f32) -> f32 {
    let at = (rest + sea.noise_origin) * scale;
    let cell = floor(at);
    let f = at - cell;
    let s = f * f * (3.0 - 2.0 * f);
    let n = i32(1024.0 * scale);
    let c = vec2<i32>(cell);
    return mix(
        mix(random(c, n), random(c + vec2(1, 0), n), s.x),
        mix(random(c + vec2(0, 1), n), random(c + vec2(1, 1), n), s.x),
        s.y,
    );
}

fn random(cell: vec2<i32>, period: i32) -> f32 {
    // `period` is a power of two, so this also wraps negative cells.
    let c = vec2<u32>(cell & vec2(period - 1));
    var h = (c.x * 0x8da6b343u) ^ (c.y * 0xd8163841u) ^ (u32(period) * 0xcb1ab31fu);
    h = (h ^ (h >> 15u)) * 0x2c1b3c6du;
    h = (h ^ (h >> 12u)) * 0x297a2d39u;
    h ^= h >> 15u;
    return f32(h >> 8u) / 16777216.0;
}

/// How much of the water is covered in bubbles, from 0 to 1. Thin foam is torn into lines.
fn foam(rest: vec2<f32>, amount: f32, pixel: f32) -> f32 {
    if amount <= 0.003 {
        return 0.0;
    }
    let drift = vec2(noise(rest, 0.5), noise(rest + 37.0, 0.5)) * 1.6 + vec2(0.13, 0.07) * sea.time;
    let at = rest + drift;
    // Far away, larger and larger tears take over from the ones too small to see. Noise needs a power
    // of two, so this blends between the two nearest.
    let level = clamp(log2(8.0 * pixel), 0.0, 5.0);
    let scale = exp2(-floor(level));
    let pattern = mix(torn(at, scale, pixel), torn(at, scale * 0.5, pixel), fract(level));
    let edge = 1.0 - 0.8 * amount;
    let near = smoothstep(edge - 0.15, edge + 0.25, pattern) * (0.45 + 0.55 * amount);
    // Beyond that, show how much of the water the tears cover.
    return mix(near, amount * amount * 0.4, smoothstep(3.0, 8.0, pixel));
}

fn torn(at: vec2<f32>, scale: f32, pixel: f32) -> f32 {
    let lines = 1.0 - abs(noise(at, scale) - 0.5) * 2.0;
    let fine = 1.0 - abs(noise(at + 11.0, scale * 4.0) - 0.5) * 2.0;
    let bubbles = mix(noise(at + 23.0, scale * 16.0), 0.5, smoothstep(0.03, 0.1, pixel * scale));
    return lines * 0.55 + fine * 0.3 + bubbles * 0.15;
}

/// At a flat angle the eye mostly sees the sides of small waves that face it, and hardly any that face away.
/// So on average, water it can't resolve seems to lean toward it, and mirrors higher, darker sky. Each slope
/// counts by the area it shows (Bruneton, Neyret and Holzschuch 2010). `variance` is that along one direction.
fn unseen_tilt(variance: f32, to_eye: vec3<f32>) -> vec2<f32> {
    let flat_angle = length(to_eye.xz) / max(abs(to_eye.y), 0.001);
    let deviation = sqrt(variance);
    let lean = deviation * flat_angle;
    // Exact for small and for large `lean`, where only the sides facing the eye are left.
    return normalize(to_eye.xz + vec2(1e-6, 0.0)) * deviation * lean / (1.0 + 0.8 * lean);
}

/// Tilts a normal so the eye sees its front and it reflects sky instead of more water. Both limits
/// are rounded off, because a hard one draws dark blobs with sharp edges.
fn facing(normal: vec3<f32>, to_eye: vec3<f32>) -> vec3<f32> {
    let toward = dot(normal, to_eye);
    let n = normalize(normal + to_eye * (0.5 * (toward + sqrt(toward * toward + 0.02)) - toward));
    var mirrored = reflect(-to_eye, n);
    mirrored.y = sqrt(mirrored.y * mirrored.y + 0.002);
    return normalize(to_eye + normalize(mirrored));
}

// ---------------------------------------------------------------- Bow wave and wake

struct Wake {
    /// 0 to 1, how much of the water is churned up.
    foam: f32,
    /// 0 to 1, fine bubbles under the surface. They make the water pale.
    milky: f32,
    slope: vec2<f32>,
}

/// What passing ships left here. `hull` is the distance to the nearest hull, `pixel` how far one reaches.
fn wakes(place: vec2<f32>, hull: f32, pixel: f32) -> Wake {
    var out = Wake(0.0, 0.0, vec2(0.0));
    for (var i = 0u; i < sea.patch_count; i++) {
        if sea.wakes[i].count < 2u || distance(place, sea.wakes[i].points[0].xy) > sea.wakes[i].reach {
            continue;
        }
        let one = wake(i, place, hull, pixel);
        out.foam = max(out.foam, one.foam);
        out.milky = max(out.milky, one.milky);
        out.slope += one.slope;
    }
    return out;
}

fn wake(i: u32, place: vec2<f32>, hull: f32, pixel: f32) -> Wake {
    let half_length = sea.wakes[i].half_length;
    let beam = sea.wakes[i].half_beam;
    // The nearest point on the ship's path: metres behind her middle, metres to the side, when, how fast.
    var nearest = 1e9;
    var behind = 0.0;
    var side = 0.0;
    var ago = 0.0;
    var speed = 0.0;
    var ahead = vec2(0.0);
    for (var n = 0u; n + 1u < sea.wakes[i].count; n++) {
        let a = sea.wakes[i].points[n];
        let b = sea.wakes[i].points[n + 1u];
        let path = b.xy - a.xy;
        let long = max(length(path), 1e-3);
        let along = dot(place - a.xy, path) / (long * long);
        // The path goes on ahead of the ship's middle, up to and past her bow.
        let t = clamp(along, select(0.0, -(half_length + 10.0) / long, n == 0u), 1.0);
        let away = place - (a.xy + path * t);
        if dot(away, away) < nearest {
            nearest = dot(away, away);
            behind = a.w + long * t;
            ago = mix(a.z, b.z, t);
            speed = long / max(b.z - a.z, 0.05);
            ahead = -path / long;
            side = dot(away, vec2(-ahead.y, ahead.x));
        }
    }
    let going = smoothstep(1.0, 3.5, speed);
    let from_bow = behind + half_length;
    if going <= 0.0 || from_bow < 0.0 {
        return Wake(0.0, 0.0, vec2(0.0));
    }

    // At the bow the water is pushed up and breaks. It peels off sideways and dies down along the hull.
    let torn = noise(place, 0.5) * 0.6 + noise(place, 0.125) * 0.8;
    let pushed = exp(-from_bow / (1.0 + 0.9 * speed)) * exp(-hull / (0.25 + 0.16 * speed));
    let peeled = hull - 0.2 * from_bow;
    let curl = exp(-peeled * peeled / (0.15 + 0.03 * from_bow)) * exp(-from_bow / (2.0 * speed)) * step(hull, 900.0);
    // Behind the stern lies a band of churned water that spreads and settles.
    let from_stern = behind - half_length;
    let since = ago - half_length / max(speed, 0.1);
    let wide = beam * (0.55 + 0.22 * sqrt(max(from_stern, 0.0) / beam));
    // Eddies fray the edges more and more.
    let frayed = abs(side) + (noise(place, 0.125) + 0.6 * noise(place, 0.5) - 0.8) * min(0.4 + 0.05 * from_stern, 2.5);
    let band = (1.0 - smoothstep(0.4 * wide, 1.2 * wide, frayed)) * smoothstep(-0.15 * half_length, 1.0, from_stern)
        // The recorded path ends after 36 s, so everything has to be gone by then.
        * (1.0 - smoothstep(26.0, 34.0, ago));
    let age = max(since, 0.0);
    // Most of it is water full of fine bubbles. Lace floats on top, longest along the two edges.
    let edges = exp(-pow((frayed - 0.8 * wide) / (0.3 * wide), 2.0));
    let lace = band * (0.75 * exp(-age / 3.5) + 0.42 * edges * exp(-age / 14.0));
    let milky = going * saturate(max(band * exp(-age / 11.0), 0.8 * pushed)) * (0.6 + 0.5 * noise(place, 0.25));
    let foam = going * max(max(1.25 * pushed, 0.75 * curl), lace) * (0.35 + 0.85 * torn);

    // The V behind every ship (Kelvin): short waves along both arms, 19.5 degrees off her course, and long
    // ones across between them. They keep pace with her, so their length follows from her speed.
    let k = 9.81 / (speed * speed);
    let arm = 0.354 * from_bow;
    let off_arm = (abs(side) - arm) / (0.07 * from_bow + 0.4 * beam);
    let fades = going * exp(-from_bow / 140.0) * (1.0 - smoothstep(26.0, 34.0, ago));
    let on_arm = fades * exp(-off_arm * off_arm) * exp(-0.7 * pow(1.5 * k * pixel, 2.0));
    let out_dir = vec2(-ahead.y, ahead.x) * sign(side);
    let arm_dir = 0.816 * ahead + 0.577 * out_dir;
    let arm_phase = 1.5 * k * (0.816 * -from_bow + 0.577 * abs(side));
    let between = fades * (1.0 - smoothstep(0.7 * arm, arm, abs(side))) * smoothstep(0.0, 6.0, from_stern);
    let slope = arm_dir * 0.34 * on_arm * cos(arm_phase)
        + ahead * 0.1 * between * exp(-0.7 * pow(k * pixel, 2.0)) * cos(-k * from_bow);
    // Close to the ship the steepest of them spill over.
    let spilling = going * on_arm * smoothstep(0.55, 1.0, sin(arm_phase)) * exp(-from_bow / 30.0) * smoothstep(3.0, 6.0, speed);
    return Wake(saturate(max(foam, 0.6 * spilling * (0.4 + torn))), saturate(milky), slope);
}

// ---------------------------------------------------------------- Mirror

/// Metres along the water to the nearest hull that has a patch. The numbers are the patch's margins, see
/// `PATCH_SIDE` and `PATCH_BEHIND` in `grid.rs`.
fn to_nearest_ship(world: vec3<f32>) -> f32 {
    var nearest = 1000.0;
    for (var i = 0u; i < sea.patch_count; i++) {
        let p = sea.patches[i];
        let away = world.xz - p.center;
        let place = vec2(dot(away, vec2(p.astern.y, -p.astern.x)), dot(away, p.astern) + 7.5);
        let outside = max(abs(place) - (p.half_size - vec2(10.0, 17.5)), vec2(0.0));
        nearest = min(nearest, length(outside));
    }
    return nearest;
}

/// The mirrored ship seen in the water at `world`: color, and how much of it there is.
///
/// The picture was drawn for a flat sea. A ray that a wave sends another way hits the ship somewhere else,
/// so this follows the ray to about where the ship is and looks up the mirror image of that point.
fn mirrored_ship(world: vec3<f32>, normal: vec3<f32>, to_eye: vec3<f32>, roughness: f32) -> vec4<f32> {
    let far = to_nearest_ship(world);
    if far >= 1000.0 {
        return vec4(0.0);
    }
    let ray = reflect(-to_eye, normal);
    let reach = clamp(far / max(length(ray.xz), 0.2), 0.3, 80.0);
    var sum = vec4(0.0);
    // Ripples too small to see spread the reflection up and down.
    for (var i = -2; i <= 2; i++) {
        let bent = normalize(ray + vec3(0.0, f32(i) * 0.5 * roughness * roughness, 0.0));
        let hit = world + bent * reach;
        let clip = view.unjittered_clip_from_world * vec4(hit.x, 2.0 * sea.level - hit.y, hit.z, 1.0);
        let uv = clip.xy / clip.w * vec2(0.5, -0.5) + 0.5;
        if clip.w > 0.0 && all(uv >= vec2(0.0)) && all(uv <= vec2(1.0)) {
            sum += textureSampleLevel(mirror_picture, mirror_sampler, uv, 0.0);
        }
    }
    return sum / 5.0;
}

// ---------------------------------------------------------------- Picture

@if(!PREPASS_PIPELINE)
@fragment
fn fragment(in: Varyings, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    // Smoothing over several frames asks for finer detail than one frame can hold. Half of
    // what textures get, because the whole of it makes the ripples crawl.
    let dx = dpdx(in.rest) * exp2(0.5 * view.mip_bias);
    let dy = dpdy(in.rest) * exp2(0.5 * view.mip_bias);
    let ships = check_ships(in.world);
    if ships.inside || covered_by_patch(in) {
        discard;
    }
    if sea.show_depth != 0u {
        // `water_depth` in `mod.rs` puts these together again.
        let depth = -(view.view_from_world * vec4(in.world, 1.0)).z / 32.0;
        let part = fract(depth) * 32.0;
        return vec4(floor(depth), floor(part), fract(part), 100.0);
    }

    let pixel = sqrt(length(dx) * length(dy));
    let water = surface(in.rest, dx, dy, distance(in.world, view.world_position));
    let passed = wakes(in.world.xz, ships.distance, pixel);
    let to_eye = calculate_view(vec4(in.world, 1.0), false);
    let windy = sea.steepest > 0.0;
    var slope = water.slope + passed.slope;
    if windy {
        slope -= unseen_tilt(0.5 * (sea.roughness + water.hidden), to_eye);
    }
    var normal = normalize(vec3(-slope.x, 1.0, -slope.y));

    // Crests break where the big waves pile up, but only here and there: three waves alone would
    // break in a pattern that visibly repeats. Water also churns along a hull.
    let patches = noise(in.rest, 1.0 / 128.0) * 0.4 + noise(in.rest, 1.0 / 32.0) * 0.4 + noise(in.rest, 1.0 / 8.0) * 0.2;
    var breaking = smoothstep(1.02, 1.4, 0.45 * water.crest + 1.35 * patches) * sea.whitecaps;
    if windy {
        // Three parts, each with a standard deviation of 1, mixed so that the sum has one too. `sea.rs` picks
        // the threshold.
        let streak = tile(3u, in.rest, dx, dy);
        let mixed = 0.65 * 3.5 * water.crest + 0.6 * water.bunched + 0.466 * streak.x;
        // Far away, where the parts are too small to see, show how much of them is above the threshold.
        let lost = 0.36 * water.unseen + 0.217 * max(streak.y - streak.x * streak.x, 0.0);
        let soft = 0.3 + sqrt(lost);
        breaking = smoothstep(-soft, soft, mixed - sea.whitecaps);
    }
    // Along a hull at rest, waves slap and leave ragged patches: wide in some places, none in others. The
    // foam rides on the water, so it stays behind when the ship moves on.
    let ragged = noise(in.rest, 0.25) * 0.5 + noise(in.rest, 0.5) * 0.3 + noise(in.rest, 1.0) * 0.2;
    let slapped = smoothstep(-0.5, 0.9, water.crest) * 0.7 + 0.3;
    let churned = 0.85 * slapped * smoothstep(0.0, 0.3, ragged - 0.3 - 0.5 * max(ships.distance - 0.15, 0.0));
    let bubbles = foam(in.rest, saturate(max(max(breaking, churned), passed.foam)), pixel);

    // Light that entered the water and came back out: dark blue from the deep, and green where it
    // only passed through the thin top of a wave.
    let thin = smoothstep(-0.2, 1.0, water.crest) * (1.0 - 0.7 * abs(to_eye.y));
    let clear = mix(vec3(0.004, 0.022, 0.034), vec3(0.012, 0.07, 0.072), thin * 0.5);
    let body = mix(clear, vec3(0.06, 0.2, 0.2), 0.75 * max(passed.milky, 0.5 * bubbles));

    var pbr = pbr_input_new();
    pbr.frag_coord = in.position;
    pbr.world_position = vec4(in.world, 1.0);
    pbr.V = to_eye;
    pbr.flags = MESH_FLAGS_SHADOW_RECEIVER_BIT;
    // A crest seen edge-on can show a sliver of its back, which isn't a view from under water.
    if front || to_eye.y > 0.0 {
        pbr.world_normal = normal;
        pbr.N = facing(normal, to_eye);
    } else {
        pbr.world_normal = -normal;
        pbr.N = -normal;
    }
    let mirror = sqrt(sqrt(sea.roughness + 2.0 * water.hidden));
    pbr.material.base_color = vec4(mix(body, mix(vec3(0.5, 0.58, 0.6), vec3(0.8, 0.83, 0.84), bubbles), bubbles), 1.0);
    pbr.material.perceptual_roughness = mix(mirror, 0.95, bubbles);
    // Water reflects 2% of light that hits it straight on.
    pbr.material.reflectance = vec3(0.354);
    pbr.material.flags = STANDARD_MATERIAL_FLAGS_FOG_ENABLED_BIT;
    var ship = vec4(0.0);
    if sea.show_mirror != 0u && to_eye.y > 0.0 {
        ship = mirrored_ship(in.world, pbr.N, to_eye, mirror) * (1.0 - bubbles);
        // The ship hides the sky behind it.
        pbr.specular_occlusion = 1.0 - ship.a;
    }
    var light = apply_pbr_lighting(pbr);
    let edge = pow(1.0 - saturate(dot(pbr.N, to_eye)), 5.0);
    light += vec4(ship.rgb * (0.02 + (max(1.0 - mirror, 0.02) - 0.02) * edge), 0.0);
    return main_pass_post_lighting_processing(pbr, light);
}

// ---------------------------------------------------------------- Prepass

@if(PREPASS_PIPELINE && PREPASS_FRAGMENT)
struct PrepassOutput {
    @if(NORMAL_PREPASS)
    @location(0) normal: vec4<f32>,
    @if(MOTION_VECTOR_PREPASS)
    @location(1) motion: vec2<f32>,
}

@if(PREPASS_PIPELINE && PREPASS_FRAGMENT)
@fragment
fn fragment(in: Varyings) -> PrepassOutput {
    // Only used for ambient occlusion, so the shape of the mesh will do.
    let normal = normalize(cross(dpdy(in.world), dpdx(in.world)));
    if covered_by_patch(in) || check_ships(in.world).inside {
        discard;
    }
    var out: PrepassOutput;
    @if(NORMAL_PREPASS)
    out.normal = vec4(normal * sign(normal.y) * 0.5 + 0.5, 1.0);
    @if(MOTION_VECTOR_PREPASS) {
        let now = view.unjittered_clip_from_world * vec4(in.world, 1.0);
        let before = previous_view_uniforms.unjittered_clip_from_world * vec4(in.before, 1.0);
        out.motion = (now.xy / now.w - before.xy / before.w) * vec2(0.5, -0.5);
    }
    return out;
}

@if(PREPASS_PIPELINE && !PREPASS_FRAGMENT)
@fragment
fn fragment(in: Varyings) {
    if covered_by_patch(in) || check_ships(in.world).inside {
        discard;
    }
}
