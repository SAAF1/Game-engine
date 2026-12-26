import bevy_pbr::render::{
    mesh_functions::get_tag,
    mesh_view_bindings::lights,
    shadows::fetch_directional_shadow,
    mesh_types::MESH_FLAGS_SHADOW_RECEIVER_BIT,
    mesh_view_bindings::view,
    pbr_lighting::F_AB,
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

struct ShoreTerm {
    low: vec2<f32>,
    nodes_per_metre: f32,
    first: u32,
    size: vec2<u32>,
    travel: vec2<f32>,
    rate: f32,
    turns: f32,
    height: f32,
    run_up: f32,
}

struct Bow {
    place: vec3<f32>,
    speed: f32,
    half_width: vec4<f32>,
    ahead: vec2<f32>,
    spare: vec2<f32>,
}

struct Burst {
    place: vec3<f32>,
    strength: f32,
    velocity: vec2<f32>,
    ago: f32,
    seed: f32,
    half_width: vec4<f32>,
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
    wake_count: u32,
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
    shore: ShoreTerm,
    bursts: array<Burst, 16>,
    bows: array<Bow, 8>,
    eye: vec3<f32>,
    spare: f32,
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

@if(!SPRAY)
@vertex
fn vertex(in: Vertex) -> Varyings {
    let part = get_tag(in.instance_index);
    var out: Varyings;
    out.part = part;
    if part == 0u {
        let corner = sea_corner(u32(in.position.z), in.position.x);
        out.rest = corner.xy;
        out.world = ashore(raise(corner.xy, corner.z, false), corner.xy);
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
        out.world = ashore(out.world, out.rest);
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

/// Shallow water lets the ground show, so the ground has to be drawn there too.
fn see_through(in: Varyings) -> bool {
    return floor_at(in.rest).share > 0.0;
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
    /// How steeply the eye looks onto the visible faces of the waves, as a sine. Seen from low down, much more
    /// steeply than onto flat water.
    onto: f32,
}

/// Wavenumbers that stand for all waves of the first two tiles. Their height is about their squeeze divided by it.
const TILE_K: array<f32, 2> = array(1.3, 6.0);
/// Steps of the search for the visible face.
const LOOKS: u32 = 10u;

struct Face {
    place: vec2<f32>,
    slope: vec2<f32>,
}

/// Where the line of sight that would reach flat water at `rest` first meets the waves of a tile. `back` leads to
/// the eye, `climb` is how fast the line rises that way, `share` how much of a pixel's length lies on one face.
fn first_face(i: u32, rest: vec2<f32>, back: vec2<f32>, climb: f32, gusts: f32, near: f32, share: f32, dx: vec2<f32>, dy: vec2<f32>) -> Face {
    let dx0 = dx + back * dot(dx, back) * (share - 1.0);
    let dy0 = dy + back * dot(dy, back) * (share - 1.0);
    let tall = near * gusts / TILE_K[i];
    let highest = 3.0 * sea.bunching * tall;
    // Further than two waves ahead it would only find another crest like this one.
    let reach = min(highest / climb, 10.0 / TILE_K[i]);
    let stride = 2.0 * reach / f32(LOOKS);
    var ahead = reach;
    var gap = max(reach * climb, 1e-4);
    for (var n = 0u; n < LOOKS; n++) {
        let at = ahead - stride;
        let now = at * climb - tall * tile(i, rest + back * at, dx0, dy0).w;
        if now <= 0.0 {
            ahead -= stride * gap / max(gap - now, 1e-5);
            break;
        }
        ahead = at;
        gap = now;
    }
    let place = rest + back * ahead;
    return Face(place, gusts * tile(i, place, dx0, dy0).xy);
}

/// `dx` and `dy` are how far one pixel reaches over the water, `away` how far it is from the eye.
fn surface(rest: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>, away: f32, to_eye: vec3<f32>) -> Surface {
    // Gusts make some patches rougher than others.
    let gusts = 0.4 + 1.2 * mix(noise(rest, 1.0 / 32.0), noise(rest, 1.0 / 128.0), 0.5);
    // The simulation has only a few waves. Close by they must be seen as they are, but toward the
    // horizon they line up in rows, so there the light comes from many made-up waves instead.
    // A wind makes enough waves by itself.
    let windy = sea.steepest > 0.0;
    let far = select(smoothstep(60.0, 350.0, away), 0.0, windy);
    let real_share = 1.0 - 0.75 * far;
    var out = Surface(vec2(0.0), 0.0, 0.0, 0.0, 0.0, abs(to_eye.y));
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
        // The mesh has no waves shorter than 10 m. Seen from low down they still hide each other: only the faces
        // toward the eye show, and those are seen far less flatly than the sea as a whole. So this looks for the
        // place where the line of sight first meets a wave of 2 to 10 m. It only picks which water is shown here.
        let level = max(length(to_eye.xz), 1e-4);
        let back = to_eye.xz / level;
        let climb = max(abs(to_eye.y), 0.01) / level;
        let near = 1.0 - smoothstep(80.0, 200.0, away);
        var place = rest;
        // How much of the length that one pixel covers along the line of sight is left on one face.
        var left = 1.0;
        if near > 0.0 && climb < 0.6 {
            let first = first_face(0u, rest, back, climb, gusts, near, 0.35, dx, dy);
            place = first.place;
            let face = normalize(vec3(-out.slope.x - first.slope.x, 1.0, -out.slope.y - first.slope.y));
            let flat_view = abs(to_eye.y);
            let onto = max(dot(face, to_eye), 0.05 + 0.5 * flat_view);
            // The same again for waves of half a metre to 2 m, on the face just found.
            let second = first_face(1u, place, back, onto, gusts, near, clamp(flat_view / onto, 0.12, 1.0), dx, dy);
            place = second.place;
            let slope = first.slope + second.slope;
            let small_face = normalize(vec3(-out.slope.x - slope.x, 1.0, -out.slope.y - slope.y));
            out.onto = mix(flat_view, max(dot(small_face, to_eye), 0.05 + 0.5 * flat_view), near);
            left = clamp(flat_view / out.onto, 0.1, 1.0);
        }
        let dx1 = dx + back * dot(dx, back) * (left - 1.0);
        let dy1 = dy + back * dot(dy, back) * (left - 1.0);
        var ripples = vec2(0.0);
        var bunched = 0.0;
        for (var i = 0u; i < 3u; i++) {
            let ripple = tile(i, place, dx1, dy1);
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

/// How much a crest breaks here, from 0 to 1.
fn breaks(rest: vec2<f32>, crest: f32) -> f32 {
    let patches = noise(rest, 1.0 / 128.0) * 0.4 + noise(rest, 1.0 / 32.0) * 0.4 + noise(rest, 1.0 / 8.0) * 0.2;
    return smoothstep(1.02, 1.4, 0.45 * crest + 1.35 * patches) * sea.whitecaps;
}

/// The same for spray, which knows only how high the waves stand.
@if(SPRAY)
fn throws(rest: vec2<f32>, crest: f32) -> f32 {
    if sea.steepest > 0.0 {
        return smoothstep(-0.4, 0.8, 3.5 * crest - sea.whitecaps);
    }
    return breaks(rest, crest);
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
fn unseen_tilt(variance: f32, to_eye: vec3<f32>, onto: f32) -> vec2<f32> {
    let flat_angle = length(to_eye.xz) / max(onto, 0.001);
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

// ---------------------------------------------------------------- Shore, see `shore.rs`

struct Floor {
    /// Bevy's height of the ground, or far below when there is none.
    height: f32,
    /// Seconds until a wave from here reaches the beach.
    time: f32,
    /// Which way that is.
    way: vec2<f32>,
    /// 0 where the simulation's waves are drawn, 1 where only the shore's own are.
    share: f32,
}

fn floor_node(at: vec2<u32>) -> vec4<f32> {
    return interiors[sea.shore.first + at.y * sea.shore.size.x + at.x];
}

fn floor_at(place: vec2<f32>) -> Floor {
    let at = (place - sea.shore.low) * sea.shore.nodes_per_metre;
    if sea.shore.size.x == 0u || any(at < vec2(0.0)) || any(at >= vec2<f32>(sea.shore.size - 1u)) {
        return Floor(-1000.0, 0.0, vec2(0.0), 0.0);
    }
    let node = vec2<u32>(at);
    let f = fract(at);
    let mixed = mix(
        mix(floor_node(node), floor_node(node + vec2(1u, 0u)), f.x),
        mix(floor_node(node + vec2(0u, 1u)), floor_node(node + vec2(1u, 1u)), f.x),
        f.y,
    );
    // Beside a floating hull the picture stays with the simulation.
    let clear = 1.0 - smoothstep(-8.0, 3.0, inside_patches(place));
    let share = (1.0 - smoothstep(1.5, 4.5, -mixed.x)) * clear;
    return Floor(mixed.x + sea.level, mixed.y, mixed.zw, share);
}

struct Swash {
    /// Above the sea's middle level.
    height: f32,
    /// 0 just behind a crest, 1 just ahead of the next.
    since: f32,
    /// 0 to 1, how far the waves here have fallen over.
    broken: f32,
}

/// The shore's own waves. Their crests lie where a wave takes equally long to the beach.
fn swash(place: vec2<f32>, ground: Floor, ago: f32) -> Swash {
    let depth = max(sea.level - ground.height, 0.0);
    // Crests are never quite straight, nor equally high all along.
    let uneven = noise(place, 1.0 / 64.0) * 0.6 + noise(place, 1.0 / 16.0) * 0.4 + noise(place, 1.0 / 4.0) * 0.07;
    // 256 more, because a moment ago can lie before the count began again.
    let turns = 256.0 + sea.shore.turns + sea.shore.rate * (ground.time - ago) + uneven;
    let number = floor(turns);
    let part = turns - number;
    let one = noise(place + 97.0 * (number % 8.0), 1.0 / 16.0);
    let next = noise(place + 97.0 * ((number + 1.0) % 8.0), 1.0 / 16.0);
    let size = 0.55 + 0.9 * mix(one, next, smoothstep(0.3, 0.7, part));
    // A beach that faces away from the waves gets only what bends around.
    let faces = 0.55 + 0.45 * saturate(0.3 + dot(ground.way, sea.shore.travel));
    let offshore = sea.shore.height * size * faces;
    // Green's law: they grow as they slow down, until they stand too tall for the water and fall over.
    let grown = offshore * clamp(pow(4.0 / max(depth, 0.3), 0.25), 0.8, 1.5);
    let most = 0.55 * depth + sea.shore.run_up * size * faces;
    let height = min(grown, most);
    let broken = smoothstep(0.55, 1.05, grown / max(0.75 * depth, 0.01)) * smoothstep(0.02, 0.1, sea.shore.height);
    // The front gets ever steeper. On the beach the water rushes up and takes its time to run back.
    let front = mix(mix(0.42, 0.16, smoothstep(3.0, 0.8, depth)), 0.3, smoothstep(0.4, 0.0, depth));
    let bent = select(0.5 * part / (1.0 - front), 0.5 + 0.5 * (part - 1.0 + front) / front, part > 1.0 - front);
    let peaked = mix(1.2, 2.2, broken);
    let shape = pow(max(0.5 + 0.5 * cos(TAU * bent), 0.0), peaked);
    return Swash(height * (shape - 0.3), part, broken);
}

fn lumps(at: vec2<f32>) -> f32 {
    return noise(at, 1.0) * 0.3 + noise(at, 4.0) * 0.1 + noise(at, 16.0) * 0.025;
}

/// The water that rests at `rest`, with the shore's waves in place of the simulation's where it is shallow.
fn ashore(world: vec3<f32>, rest: vec2<f32>) -> vec3<f32> {
    let ground = floor_at(rest);
    if ground.share <= 0.0 {
        return world;
    }
    let own = vec3(rest.x, sea.level + swash(rest, ground, 0.0).height, rest.y);
    return mix(world, own, ground.share);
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
    for (var i = 0u; i < sea.wake_count; i++) {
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

/// The band of churned water behind a stern: lace on top, and pale water full of fine bubbles. It spreads, settles
/// and frays, longest visible along its two edges.
fn band_behind(from_stern: f32, ago: f32, speed: f32, side: f32, eddies: f32, half_length: f32, beam: f32) -> vec2<f32> {
    let going = smoothstep(1.0, 3.5, speed);
    if going <= 0.0 || side > 4.0 * beam + 3.0 {
        return vec2(0.0);
    }
    let age = max(ago - half_length / max(speed, 0.1), 0.0);
    let wide = beam * (0.55 + 0.22 * sqrt(max(from_stern, 0.0) / beam));
    let frayed = side + eddies * min(0.4 + 0.05 * from_stern, 2.5);
    let band = going * (1.0 - smoothstep(0.4 * wide, 1.2 * wide, frayed)) * smoothstep(-0.15 * half_length, 1.0, from_stern)
        // The recorded path ends after 36 s, so everything has to be gone by then.
        * (1.0 - smoothstep(26.0, 34.0, ago));
    // Not `pow`: it promises nothing for negative numbers.
    let from_edge = (frayed - 0.8 * wide) / (0.3 * wide);
    let edges = exp(-from_edge * from_edge);
    return band * vec2(0.75 * exp(-age / 3.5) + 0.42 * edges * exp(-age / 14.0), exp(-age / 11.0));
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
    // Where a path crosses or doubles back on itself, both of its bands are there. So each piece counts, and not
    // only the nearest one.
    var lace = 0.0;
    var churned = 0.0;
    let eddies = noise(place, 0.125) + 0.6 * noise(place, 0.5) - 0.8;
    for (var n = 0u; n + 1u < sea.wakes[i].count; n++) {
        let a = sea.wakes[i].points[n];
        let b = sea.wakes[i].points[n + 1u];
        let path = b.xy - a.xy;
        let long = max(length(path), 1e-3);
        let along = dot(place - a.xy, path) / (long * long);
        // The path goes on ahead of the ship's middle, up to and past her bow.
        let t = clamp(along, select(0.0, -(half_length + 10.0) / long, n == 0u), 1.0);
        let away = place - (a.xy + path * t);
        let band = band_behind(a.w + long * t - half_length, mix(a.z, b.z, t), long / max(b.z - a.z, 0.05), length(away), eddies, half_length, beam);
        lace = max(lace, band.x);
        churned = max(churned, band.y);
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
    let past_bow = behind + half_length;
    let torn = noise(place, 0.5) * 0.6 + noise(place, 0.125) * 0.8;
    let bubbly = 0.6 + 0.5 * noise(place, 0.25);
    // Broken water is pushed a little ahead of her, in lumps.
    let lead = smoothstep(-1.4, 0.2, past_bow + 1.2 * noise(place, 0.5) - 0.6);
    if going <= 0.0 || lead <= 0.0 {
        return Wake(saturate(lace * (0.35 + 0.85 * torn)), saturate(churned * bubbly), vec2(0.0));
    }
    let from_bow = max(past_bow, 0.0);

    // At the bow the water is pushed up and breaks. It peels off sideways and dies down along the hull.
    let pushed = lead * exp(-from_bow / (1.0 + 1.5 * speed)) * exp(-hull / (0.3 + 0.22 * speed));
    let peeled = hull - 0.2 * from_bow;
    let curl = lead * exp(-peeled * peeled / (0.25 + 0.05 * from_bow)) * exp(-from_bow / (3.0 * speed)) * step(hull, 900.0);
    // What broke there drifts aft beside the hull in a loose sheet.
    let beside = lead * smoothstep(0.0, 3.0, from_bow) * exp(-from_bow / (5.0 * speed)) * (1.0 - smoothstep(0.3, 1.0 + 0.2 * from_bow, hull)) * step(from_bow, 2.0 * half_length);
    let from_stern = behind - half_length;
    let milky = saturate(max(churned, going * 0.8 * pushed)) * bubbly;
    let foam = max(going * max(max(1.25 * pushed, 1.05 * curl), 0.62 * beside), lace) * (0.35 + 0.85 * torn);

    // The V behind every ship (Kelvin): short waves along both arms, 19.5 degrees off her course, and long
    // ones across between them. They keep pace with her, so their length follows from her speed.
    let k = 9.81 / (speed * speed);
    let arm = 0.354 * from_bow;
    let off_arm = (abs(side) - arm) / (0.07 * from_bow + 0.4 * beam);
    // Behind a ship that turned round, the waves of both courses would meet in a hard line.
    let first = sea.wakes[i].points[0].xy - sea.wakes[i].points[1].xy;
    let onward = smoothstep(0.2, 0.7, dot(ahead, first / max(length(first), 1e-3)));
    let fades = onward * going * exp(-from_bow / 140.0) * (1.0 - smoothstep(26.0, 34.0, ago));
    let on_arm = fades * exp(-off_arm * off_arm) * exp(-0.7 * pow(1.5 * k * pixel, 2.0));
    let out_dir = vec2(-ahead.y, ahead.x) * sign(side);
    let arm_dir = 0.816 * ahead + 0.577 * out_dir;
    let arm_phase = 1.5 * k * (0.816 * -from_bow + 0.577 * abs(side));
    let between = fades * (1.0 - smoothstep(0.7 * arm, arm, abs(side))) * smoothstep(0.0, 6.0, from_stern);
    let begins = smoothstep(0.0, 5.0, from_bow);
    let slope = arm_dir * 0.34 * begins * on_arm * cos(arm_phase)
        + ahead * 0.1 * between * exp(-0.7 * pow(k * pixel, 2.0)) * cos(-k * from_bow);
    // Close to the ship the steepest of them spill over.
    let spilling = going * on_arm * smoothstep(0.55, 1.0, sin(arm_phase)) * exp(-from_bow / 30.0) * smoothstep(3.0, 6.0, speed);
    return Wake(saturate(max(foam, 0.6 * spilling * (0.4 + torn))), saturate(milky), slope);
}

// ---------------------------------------------------------------- Mirror

/// The nearest hull with a patch that a mirrored ray heads for: how much it does, from 0 to 1, and how far she is.
struct Ahead {
    toward: f32,
    far: f32,
}

/// The numbers are the patch's margins, see `PATCH_SIDE` and `PATCH_BEHIND` in `grid.rs`.
fn ship_ahead(world: vec3<f32>, ray: vec3<f32>) -> Ahead {
    var nearest = Ahead(0.0, 1000.0);
    let heading = ray.xz / max(length(ray.xz), 1e-4);
    for (var i = 0u; i < sea.patch_count; i++) {
        let p = sea.patches[i];
        let away = world.xz - p.center;
        let across = vec2(p.astern.y, -p.astern.x);
        let place = vec2(dot(away, across), dot(away, p.astern) + 7.5);
        let half_size = p.half_size - vec2(10.0, 17.5);
        let far = length(max(abs(place) - half_size, vec2(0.0)));
        // Toward her keel and not her side, so that it also makes sense right beside her.
        let keel = max(half_size.y - half_size.x, 0.0);
        let to_keel = vec2(0.0, clamp(place.y, -keel, keel)) - place;
        let way = normalize(across * to_keel.x + p.astern * to_keel.y + vec2(1e-6, 0.0));
        // Water behind a ship sends the eye further away from her, but maybe on to the next one.
        let toward = smoothstep(0.0, 0.1, dot(heading, way));
        if toward > 0.0 && far < nearest.far {
            nearest = Ahead(toward, far);
        }
    }
    return nearest;
}

/// The mirrored ship seen in the water at `world`: color, and how much of it there is.
///
/// The picture was drawn for a flat sea. A ray that a wave sends another way hits the ship somewhere else,
/// so this follows the ray to about where the ship is and looks up the mirror image of that point.
fn mirrored_ship(world: vec3<f32>, normal: vec3<f32>, to_eye: vec3<f32>, roughness: f32) -> vec4<f32> {
    let ray = reflect(-to_eye, normal);
    // The picture shows every ship, also to water that can't see her.
    let ship = ship_ahead(world, ray);
    if ship.toward <= 0.0 {
        return vec4(0.0);
    }
    let reach = clamp(ship.far / max(length(ray.xz), 0.2), 0.3, 80.0);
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
    return sum * ship.toward / 5.0;
}

/// Sunlight that comes through a wave from behind. It is strongest looking toward the sun at the thin top of a
/// steep wave, and green, because that is what water lets through.
@if(!PREPASS_PIPELINE)
fn shine_through(in: Varyings, normal: vec3<f32>, to_eye: vec3<f32>, thin: f32) -> vec3<f32> {
    if lights.n_directional_lights == 0u || thin <= 0.0 {
        return vec3(0.0);
    }
    let sun = lights.directional_lights[0];
    let toward = saturate(dot(-to_eye, normalize(sun.direction_to_light * vec3(1.0, 0.4, 1.0))));
    // A face turned to the eye and away from the sun.
    let face = smoothstep(0.02, 0.45, dot(normal.xz, to_eye.xz));
    let glow = thin * thin * pow(toward, 3.0) * face;
    if glow <= 0.001 {
        return vec3(0.0);
    }
    let depth = (view.view_from_world * vec4(in.world, 1.0)).z;
    let lit = fetch_directional_shadow(0u, vec4(in.world, 1.0), vec3(0.0, 1.0, 0.0), depth, in.position.xy);
    return sun.color.rgb * view.exposure * lit * glow * vec3(0.009, 0.034, 0.021);
}

// ---------------------------------------------------------------- Picture

@if(!PREPASS_PIPELINE && !SPRAY)
@fragment
fn fragment(in: Varyings, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    // Smoothing over several frames asks for finer detail than one frame can hold. Half of
    // what textures get, because the whole of it makes the ripples crawl.
    let dx = dpdx(in.rest) * exp2(1.5 * view.mip_bias);
    let dy = dpdy(in.rest) * exp2(1.5 * view.mip_bias);
    let ships = check_ships(in.world);
    if ships.inside || covered_by_patch(in) {
        @if(!KEEP_EVERY_PIXEL)
        discard;
    }
    if sea.show_depth != 0u {
        // `water_depth` in `mod.rs` puts these together again.
        let depth = -(view.view_from_world * vec4(in.world, 1.0)).z / 32.0;
        let part = fract(depth) * 32.0;
        return vec4(floor(depth), floor(part), fract(part), 100.0);
    }

    let pixel = sqrt(length(dx) * length(dy));
    let to_eye = calculate_view(vec4(in.world, 1.0), false);
    let water = surface(in.rest, dx, dy, distance(in.world, view.world_position), to_eye);
    let passed = wakes(in.world.xz, ships.distance, pixel);
    let windy = sea.steepest > 0.0;
    var slope = water.slope + passed.slope;
    if windy {
        slope -= unseen_tilt(0.5 * (sea.roughness + water.hidden), to_eye, water.onto);
    }
    let ground = floor_at(in.rest);
    let depth = in.world.y - ground.height;
    var surf = 0.0;
    var crest = water.crest;
    var carried = vec2(0.0);
    if ground.share > 0.0 {
        let step = max(0.08, pixel);
        let here = swash(in.rest, ground, 0.0);
        let east = swash(in.rest + vec2(step, 0.0), floor_at(in.rest + vec2(step, 0.0)), 0.0);
        let south = swash(in.rest + vec2(0.0, step), floor_at(in.rest + vec2(0.0, step)), 0.0);
        let own = vec2(east.height - here.height, south.height - here.height) / step;
        slope = mix(slope, own + 0.6 * passed.slope + 0.35 * water.slope * smoothstep(0.0, 0.5, depth), ground.share);
        // White from where the front falls over, thinning out behind it until the next wave comes.
        let front = smoothstep(0.86, 0.97, here.since);
        let trail = exp(-here.since * 4.5) * (0.35 + 0.9 * noise(in.rest, 0.25));
        let edge = (1.0 - smoothstep(0.02, 0.16, depth)) * (0.45 + 0.4 * smoothstep(0.5, 0.1, here.since) + 0.4 * front);
        surf = ground.share * max(here.broken * max(front * (0.7 + 0.3 * noise(in.rest, 0.5)), 0.24 + 0.6 * trail), 0.9 * edge);
        crest = mix(crest, clamp(2.5 * here.height / max(sea.shore.height, 0.1), -1.0, 1.0), ground.share);
        // The water carries its foam up the beach and back.
        carried = -ground.way * ground.share * clamp(5.0 * here.height, -3.0, 4.0);
        // Broken water is lumpy.
        let lump = max(pixel, 0.04);
        let rough = surf * 0.8;
        slope += rough * (vec2(lumps(in.rest + carried + vec2(lump, 0.0)), lumps(in.rest + carried + vec2(0.0, lump))) - lumps(in.rest + carried)) / lump;
    }
    var normal = normalize(vec3(-slope.x, 1.0, -slope.y));

    // Crests break where the big waves pile up, but only here and there: three waves alone would
    // break in a pattern that visibly repeats. Water also churns along a hull.
    var breaking = breaks(in.rest, water.crest);
    if windy {
        // Three parts, each with a standard deviation of 1, mixed so that the sum has one too. `sea.rs` picks
        // the threshold.
        let streak = tile(3u, in.rest, dx, dy);
        let mixed = 0.65 * 3.5 * water.crest + 0.6 * water.bunched + 0.466 * streak.x;
        // Far away, where the parts are too small to see, show how much of them is above the threshold.
        let lost = 0.36 * water.unseen + 0.217 * max(streak.y - streak.x * streak.x, 0.0);
        let soft = 1.0 + sqrt(lost);
        breaking = smoothstep(-soft, soft, mixed - sea.whitecaps);
    }
    // Along a hull at rest, waves slap and leave ragged patches: wide in some places, none in others. The
    // foam rides on the water, so it stays behind when the ship moves on.
    let ragged = noise(in.rest, 0.25) * 0.5 + noise(in.rest, 0.5) * 0.3 + noise(in.rest, 1.0) * 0.2;
    let slapped = smoothstep(-0.5, 0.9, water.crest) * 0.7 + 0.3;
    let churned = 0.85 * slapped * smoothstep(0.0, 0.3, ragged - 0.3 - 0.5 * max(ships.distance - 0.15, 0.0));
    let open_sea = max(breaking * (1.0 - ground.share), churned);
    let bubbles = foam(in.rest + carried, saturate(max(max(open_sea, surf), passed.foam)), pixel);

    // Light that entered the water and came back out: dark blue from the deep, and green where it
    // only passed through the thin top of a wave.
    let thin = smoothstep(-0.2, 1.0, crest) * (1.0 - 0.7 * abs(to_eye.y));
    // Beside a hull less light gets in: she covers half of the sky, and shades the water under her.
    let lit = mix(0.35, 1.0, smoothstep(0.0, 6.0, ships.distance));
    let clear = lit * mix(vec3(0.004, 0.016, 0.018), vec3(0.012, 0.06, 0.052), thin * 0.5);
    // Over pale ground more light comes back, and what is left of it is green.
    let shoal = mix(clear, vec3(0.03, 0.15, 0.13), ground.share * exp(-0.25 * max(depth, 0.0)));
    let body = mix(shoal, vec3(0.06, 0.2, 0.2), 0.75 * max(passed.milky, 0.5 * bubbles));

    // How much the water hides of what lies under it. Light goes down to the ground at a steep angle, because
    // water bends it.
    let down = sqrt(1.0 - (1.0 - to_eye.y * to_eye.y) / 1.77);
    // Mostly by how deep it is here without waves: a trough in front of a crest would otherwise look like a hole.
    let usual = max(sea.level - ground.height, 0.0) + 0.1;
    let murk = 1.0 - exp(-0.9 * mix(max(depth, 0.0), min(usual, 2.5 * max(depth, 0.0)), 0.7) * (1.0 + 1.0 / down) * 0.5);
    let hides = select(max(mix(1.0, murk, ground.share), bubbles), 1.0, to_eye.y <= 0.0);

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
    // The faces that show are found one by one, so only what is finer than those makes them rough.
    let mirror = sqrt(sqrt(0.5 * sea.roughness + 0.7 * water.hidden));
    pbr.material.base_color = vec4(mix(body * hides, mix(vec3(0.5, 0.58, 0.6), vec3(0.8, 0.83, 0.84), bubbles), bubbles), 1.0);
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
    // The same share as of the sky she hides. With more, her dark side would not darken the water.
    let share = F_AB(pbr.material.perceptual_roughness, max(dot(pbr.N, to_eye), 0.0001));
    light += vec4(ship.rgb * (0.02 * share.x + share.y), 0.0);
    light += vec4(shine_through(in, pbr.N, to_eye, thin) * (1.0 - bubbles) * hides, 0.0);
    if hides >= 0.995 {
        var out = main_pass_post_lighting_processing(pbr, light);
        // See `specialize` in `mod.rs`. With a shore, blending adds this up.
        out.a = select(1.0, 2.0, view.mip_bias < 0.0 && sea.shore.size.x == 0u);
        return out;
    }
    // What is reflected can't come up from the ground.
    let shown = (1.0 - hides) * (1.0 - 0.02 - 0.98 * edge);
    // The last film of water at its very edge is too thin to see.
    let thick = smoothstep(0.0, 0.02, depth);
    return main_pass_post_lighting_processing(pbr, vec4(light.rgb, 1.0 - shown) * thick);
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
    if covered_by_patch(in) || check_ships(in.world).inside || see_through(in) {
        @if(!KEEP_EVERY_PIXEL)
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
    if covered_by_patch(in) || check_ships(in.world).inside || see_through(in) {
        @if(!KEEP_EVERY_PIXEL)
        discard;
    }
}

// ---------------------------------------------------------------- Spray, see `spray.rs`

const CARDS_PER_BURST: u32 = 220u;
const BURST_CARDS: u32 = 16u * CARDS_PER_BURST;
const CARDS_PER_CELL: u32 = 10u;
const CELLS: u32 = 12u;
const CELL: f32 = 10.0;

@if(SPRAY)
struct Card {
    @builtin(position) position: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) corner: vec2<f32>,
    @location(2) @interpolate(flat) seed: vec2<f32>,
    /// How dense it is, and its share of its life. The curl at a bow has -1 as its share.
    @location(3) state: vec2<f32>,
    @location(4) normal: vec3<f32>,
    /// On the curl: metres along the hull, and up and over the sheet.
    @location(5) sheet: vec2<f32>,
}

/// The `n`th random number of card `card` in throw `seed`.
@if(SPRAY)
fn chance(card: u32, seed: f32, n: u32) -> f32 {
    return random(vec2<i32>(vec2(card * 7u + n, u32(seed))), 1 << 20u);
}

/// How far something thrown at `v` gets in `t` seconds against the air, and how far it falls.
@if(SPRAY)
fn thrown(v: vec3<f32>, t: f32) -> vec3<f32> {
    let slowed = (1.0 - exp(-1.3 * t)) / 1.3;
    return v * slowed - vec3(0.0, 7.5 * (t - slowed), 0.0);
}

/// How high the real waves stood `ago` seconds before now, from -1 to 1.
@if(SPRAY)
fn crest_then(rest: vec2<f32>, ago: f32) -> f32 {
    var crest = 0.0;
    var steepest = 1e-6;
    for (var i = 0u; i < sea.real_end; i++) {
        let w = sea.waves[i];
        let steep = w.k * w.amplitude;
        crest += steep * sin(w.k * dot(w.direction, rest) + w.phase + sqrt(9.81 * w.k) * ago);
        steepest += steep;
    }
    return crest / select(steepest, sea.steepest, sea.steepest > 0.0);
}

const CURL_LENGTH: f32 = 13.0;

/// A place on the curl: `along` from 0 at the stem to 1, `across` from -1 at the hull to 1 outside.
@if(SPRAY)
fn curl_at(b: Bow, side: f32, along: f32, across: f32) -> vec3<f32> {
    let behind = CURL_LENGTH * along;
    let third = min(u32(behind / 3.0), 2u);
    let hull = mix(b.half_width[third], b.half_width[third + 1u], min(behind / 3.0 - f32(third), 1.0));
    let out_dir = side * vec2(-b.ahead.y, b.ahead.x);
    let at_stem = b.place.xz - b.ahead * behind;
    let lumps_here = lumps(at_stem * 1.5 + b.ahead * b.speed * sea.time * 1.5) - 0.2;
    // It peels off the hull as it runs aft, and gets wider and lower.
    let wide = 0.4 + 0.09 * behind;
    let middle = hull + 0.2 + 0.09 * behind + 0.3 * lumps_here;
    // A bow throws water up about as high as it would fall from to be this fast, and the thin top goes higher.
    let high = 1.25 * b.speed * b.speed / 19.62 * smoothstep(0.0, 0.05, along) * exp(-behind / (1.0 + 1.1 * b.speed))
        * (0.55 + 2.2 * lumps_here) * smoothstep(1.0, 0.7, along);
    // Torn along its top into tongues, which stay with the water while she moves on.
    let tongue = noise(at_stem + 5.0, 2.0) * 0.6 + noise(at_stem + 9.0, 4.0) * 0.6;
    let torn = tongue * tongue * 2.2 - 0.5;
    let round = (1.0 - across * across) * (1.0 + torn);
    // The top leans outward.
    let aside = middle + wide * across + 0.35 * high * round;
    let rest = at_stem + out_dir * aside;
    var place = raise(rest, 0.5, false);
    place = vec3(rest.x, place.y + high * round - 0.03, rest.y);
    return place;
}

@if(SPRAY)
fn curl(number: u32, at: vec2<f32>) -> Card {
    var out: Card;
    let b = sea.bows[number / 2u];
    let going = smoothstep(1.2, 3.0, b.speed);
    if going <= 0.0 {
        out.position = vec4(2.0, 2.0, 2.0, 1.0);
        return out;
    }
    let side = select(-1.0, 1.0, number % 2u == 0u);
    out.world = curl_at(b, side, at.x, at.y);
    let aft = curl_at(b, side, at.x + 0.02, at.y) - out.world;
    let outward = curl_at(b, side, at.x, at.y + 0.1) - out.world;
    let normal = normalize(cross(aft, outward));
    out.normal = normal * sign(normal.y + 1e-6);
    out.position = position_world_to_clip(out.world);
    out.corner = at;
    // The foam's pattern stays with the water while she moves on.
    out.sheet = vec2(dot(out.world.xz, b.ahead), dot(out.world.xz, side * vec2(-b.ahead.y, b.ahead.x)) + 1.2 * out.world.y);
    out.state = vec2(going, -1.0);
    return out;
}

@if(SPRAY)
@vertex
fn vertex(in: Vertex) -> Card {
    if in.position.z < 0.0 {
        return curl(u32(-in.position.z - 1.0), in.position.xy);
    }
    let card = u32(in.position.z);
    var out: Card;
    out.position = vec4(0.0, 0.0, 0.0, 1.0);
    out.corner = in.position.xy;
    var place = vec3(0.0);
    var size = 0.0;
    var life = 1.0;
    var dense = 0.0;
    var age = -1.0;
    var seed = 0.0;
    if card < BURST_CARDS {
        let b = sea.bursts[card / CARDS_PER_BURST];
        seed = b.seed;
        age = b.ago - 0.5 * chance(card, seed, 0u);
        if b.strength > 0.0 && age >= 0.0 {
            let speed = max(length(b.velocity), 0.1);
            let ahead = b.velocity / speed;
            let side = select(-1.0, 1.0, (card & 1u) == 0u);
            let out_dir = side * vec2(-ahead.y, ahead.x);
            let far = chance(card, seed, 1u);
            let up = chance(card, seed, 2u);
            // Thrown by the bow as it moves on, up to three metres behind the stem.
            let thrown_from = b.place.xz + b.velocity * (b.ago - age) + out_dir * (0.5 * chance(card, seed, 9u) + 0.5 * far + mix(b.half_width[u32(3.0 * far)], b.half_width[min(u32(3.0 * far) + 1u, 3u)], fract(3.0 * far))) - ahead * 3.0 * far * far;
            let v = vec3(out_dir * (1.0 + 2.6 * chance(card, seed, 3u)) + (0.75 + 0.45 * chance(card, seed, 11u)) * b.velocity, 0.0).xzy
                + vec3(0.0, (0.7 + 2.3 * up * up) * (0.5 + 0.9 * b.strength), 0.0);
            place = vec3(thrown_from.x, b.place.y, thrown_from.y) + thrown(v, age);
            life = 0.35 + 0.75 * up * (0.5 + 0.5 * b.strength);
            size = (0.13 + 0.3 * age) * (0.7 + 0.9 * chance(card, seed, 4u));
            // The mass low down is thick. What flies high is only drops.
            dense = (0.6 + 0.6 * smoothstep(0.0, 0.5, b.strength)) * (1.15 - 0.75 * up) * smoothstep(0.0, 0.08, b.strength);
        }
    } else {
        // Each cell of a grid around the camera looks for a breaking crest, once in a while.
        let number = card - BURST_CARDS;
        let which = number / CARDS_PER_CELL;
        let first = floor((sea.eye.xz + sea.noise_origin) / CELL) + vec2(f32(which % CELLS), f32(which / CELLS)) - f32(CELLS / 2u);
        let cell = random(vec2<i32>(first), 1 << 12u);
        let rhythm = sea.time / 1.7 + 16.0 * cell;
        seed = floor(rhythm) % 512.0 + 512.0 * floor(16.0 * cell);
        let started = fract(rhythm) * 1.7;
        age = started - 0.35 * chance(card, seed, 0u);
        var most = 0.0;
        var best = vec2(0.0);
        for (var n = 0u; n < 6u; n++) {
            let rest = (first + vec2(chance(which, seed, 8u + n), chance(which, seed, 16u + n))) * CELL - sea.noise_origin;
            let ground = floor_at(rest);
            var much = throws(rest, crest_then(rest, started)) * (1.0 - ground.share);
            if ground.share > 0.5 {
                let then = swash(rest, ground, started);
                much = then.broken * step(0.84, then.since) * smoothstep(0.2, 0.7, sea.level - ground.height);
            }
            if much > most {
                most = much;
                best = rest;
            }
        }
        if most > 0.25 && age >= 0.0 {
            // Off the crest, on with the wave and up.
            let heading = sea.waves[0].direction;
            let along = vec2(-heading.y, heading.x);
            let wide = chance(card, seed, 1u) - 0.5;
            let rest = best + along * 2.6 * wide;
            let on = floor_at(rest);
            var top = raise(rest, 0.5, false);
            top = mix(top, vec3(rest.x, sea.level + swash(rest, on, 0.0).height, rest.y), on.share);
            let way = normalize(mix(heading, on.way, on.share) + vec2(1e-5));
            let up = chance(card, seed, 2u);
            let v = vec3(way.x * (2.0 + 2.5 * up), 0.6 + 2.0 * up * most, way.y * (2.0 + 2.5 * up));
            place = top + thrown(v, age);
            life = 0.5 + 0.6 * up;
            size = (0.15 + 0.55 * age) * (0.7 + 0.8 * chance(card, seed, 4u));
            dense = most;
        }
    }
    let part = age / life;
    if dense <= 0.0 || age < 0.0 || part >= 1.0 {
        // Outside the picture.
        out.position = vec4(2.0, 2.0, 2.0, 1.0);
        return out;
    }
    let right = view.world_from_view[0].xyz;
    let up = view.world_from_view[1].xyz;
    let turn = TAU * chance(card, seed, 5u);
    let c = vec2(cos(turn), sin(turn));
    let corner = vec2(c.x * in.position.x - c.y * in.position.y, c.y * in.position.x + c.x * in.position.y) * size * vec2(0.75, 1.3);
    out.world = place + right * corner.x + up * corner.y;
    out.position = position_world_to_clip(out.world);
    out.seed = vec2(chance(card, seed, 6u), chance(card, seed, 7u)) * 64.0;
    out.state = vec2(dense, part);
    return out;
}

/// Broken water: solid low down, torn into strands along its top. It has holes and is never half see-through, because
/// that looks like smoke in front of a dark hull.
@if(SPRAY)
fn shade_curl(in: Card) -> vec4<f32> {
    let along = in.corner.x;
    let across = in.corner.y;
    // Strands run up the sheet.
    let strand = in.sheet * vec2(1.0, 0.45);
    let streaks = noise(strand, 2.0) * 0.25 + noise(strand + 5.0, 8.0) * 0.4 + noise(in.sheet, 32.0) * 0.35;
    let ridge = 1.0 - abs(across);
    let thins = 0.3 * ridge * ridge + 0.28 * along + 0.25 * smoothstep(0.6, 1.0, abs(across)) + 0.3 * smoothstep(0.05, 0.0, along);
    let alpha = saturate(in.state.x * smoothstep(0.0, 0.1, streaks - 0.12 - thins) * (1.0 - smoothstep(0.85, 1.0, along)));
    // Thick foam is white. Where it is thin, the water shows green.
    let white = smoothstep(0.02, 0.2, streaks - 0.12 - thins);
    let place = in.sheet;
    if alpha < 0.004 {
        discard;
    }
    let to_eye = normalize(view.world_position - in.world);
    var pbr = pbr_input_new();
    pbr.frag_coord = in.position;
    pbr.world_position = vec4(in.world, 1.0);
    pbr.V = to_eye;
    pbr.flags = MESH_FLAGS_SHADOW_RECEIVER_BIT;
    let bumps = (vec3(noise(place, 8.0), noise(place + 3.0, 8.0), noise(place + 7.0, 8.0)) - 0.5) * 1.6;
    let normal = normalize(0.6 * in.normal + vec3(0.0, 1.0, 0.0) + bumps);
    pbr.world_normal = normal;
    pbr.N = facing(normal, to_eye);
    // Hollows between the strands are darker, because little light gets into them.
    let hollow = smoothstep(0.62, 0.38, streaks) * (0.4 + 0.6 * ridge);
    pbr.material.base_color = vec4(mix(vec3(0.45, 0.58, 0.58), vec3(0.86, 0.9, 0.91), white) * (1.0 - 0.6 * hollow), 1.0);
    pbr.material.perceptual_roughness = 0.95;
    pbr.material.reflectance = vec3(0.354);
    let light = apply_pbr_lighting(pbr).rgb;
    return main_pass_post_lighting_processing(pbr, vec4(light * alpha, alpha));
}

@if(SPRAY)
@fragment
fn fragment(in: Card) -> @location(0) vec4<f32> {
    if in.state.y < 0.0 {
        return shade_curl(in);
    }
    // No two are the same shape, and none is round.
    let from_middle = length(in.corner) + 0.9 * (noise(in.corner * 1.5 + in.seed, 1.0) - 0.35);
    if from_middle >= 1.0 || length(in.corner) >= 1.0 {
        discard;
    }
    // Torn water first, then drops, then mist.
    let at = in.corner * 2.0 + in.seed;
    let clumps = noise(at, 1.0) * 0.6 + noise(at, 4.0) * 0.4;
    let drops = smoothstep(0.62, 0.8, noise(at + 11.0, 8.0));
    // It breaks up into ever fewer pieces. Turning see-through would look like smoke.
    let least = 0.45 + 0.45 * in.state.y;
    let body = smoothstep(least, least + 0.16, clumps + 0.45 * (1.0 - from_middle));
    let falls_off = (1.0 - smoothstep(0.5, 1.0, from_middle)) * (1.0 - smoothstep(0.7, 1.0, length(in.corner)));
    let fades = smoothstep(0.0, 0.08, in.state.y) * (1.0 - in.state.y * in.state.y);
    let alpha = saturate(in.state.x * fades * falls_off * (0.95 * body + (0.15 + 0.35 * in.state.y) * drops));
    if alpha < 0.004 {
        discard;
    }
    let to_eye = normalize(view.world_position - in.world);
    var pbr = pbr_input_new();
    pbr.frag_coord = in.position;
    pbr.world_position = vec4(in.world, 1.0);
    pbr.V = to_eye;
    pbr.flags = MESH_FLAGS_SHADOW_RECEIVER_BIT;
    // Drops scatter light all around, so they are lit from above whichever way they are seen.
    pbr.world_normal = vec3(0.0, 1.0, 0.0);
    pbr.N = normalize(vec3(0.0, 1.0, 0.0) + 0.6 * to_eye);
    pbr.material.base_color = vec4(0.85, 0.88, 0.89, 1.0);
    pbr.material.perceptual_roughness = 1.0;
    pbr.material.reflectance = vec3(0.0);
    var light = apply_pbr_lighting(pbr).rgb;
    if lights.n_directional_lights > 0u {
        // Against the sun they light up.
        let sun = lights.directional_lights[0];
        let toward = saturate(dot(-to_eye, sun.direction_to_light));
        light += sun.color.rgb * view.exposure * 0.22 * pow(toward, 6.0);
    }
    return main_pass_post_lighting_processing(pbr, vec4(light * alpha, alpha));
}
