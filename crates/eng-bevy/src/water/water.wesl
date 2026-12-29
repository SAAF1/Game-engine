import super::super::drops::drops;
import super::super::cinema::air::Air;
@if(SPRAY)
import super::super::cinema::through_air::through_air;
import bevy_pbr::render::{
    mesh_functions::get_tag,
    mesh_view_bindings::lights,
    shadows::{cloud_shade, fetch_directional_shadow},
    mesh_types::MESH_FLAGS_SHADOW_RECEIVER_BIT,
    mesh_view_bindings::view,
    pbr_lighting::F_AB,
    pbr_functions::{apply_pbr_lighting, calculate_view, main_pass_post_lighting_processing},
    pbr_types::{pbr_input_new, STANDARD_MATERIAL_FLAGS_FOG_ENABLED_BIT},
    view_transformations::position_world_to_clip,
};
import super::splash::{left_by, Left, Mark};
@if(GRID)
import super::rise::{Rises, RISE_REACH, STATIONS, behind_edge, rise_at, rise_station, unevenness};
@if(!PREPASS_PIPELINE)
import super::lamplight::lamp_glints;
@if(!PREPASS_PIPELINE)
import super::super::smoke::flashes::lit_by_flashes;
import super::breaker::{boil, topple, Curl, LIP, NO_CURL};
import super::swash::{between, climb_of, climbed, early, faces, filled_at, noise_at, random, size_of, unpacked, Bed, RISING, ShoreTerm};
@if(PREPASS_PIPELINE)
import bevy_pbr::prepass::io::Vertex;
@if(!PREPASS_PIPELINE)
import bevy_pbr::render::forward_io::Vertex;
@if(!PREPASS_PIPELINE && MOTION_VECTOR_PREPASS)
import bevy_pbr::prepass::utils::prepass_motion_vector;
@if(!PREPASS_PIPELINE && DEPTH_PREPASS && GRID)
import bevy_pbr::prepass::utils::prepass_depth as drawn_before;
@if(FROM_DEPTH && NORMAL_PREPASS && DEPTH_PREPASS && !MULTISAMPLED)
import bevy_pbr::render::mesh_view_bindings::normal_prepass_texture;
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
// See `breaker.rs`.
const SQUARE_CELLS: f32 = 44.0;
const SQUARE: f32 = 8.0;
const FIRST_SQUARE: u32 = 1048576u;
/// A triangle that only makes a shader ready. The same number is in `mod.rs`.
const UNSEEN: u32 = 0xffffffffu;

struct WakeTerm {
    points: array<vec4<f32>, 25>,
    count: u32,
    half_length: f32,
    half_beam: f32,
    reach: f32,
    corner: vec2<f32>,
    along: vec2<f32>,
    across: vec2<f32>,
    cells: array<vec4<u32>, 48>,
}

struct Bow {
    place: vec3<f32>,
    speed: f32,
    half_width: vec4<f32>,
    ahead: vec2<f32>,
    sailed: f32,
    length: f32,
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
    tiles: array<vec4<f32>, 5>,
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
    rain: f32,
    steepest: f32,
    windy: u32,
    foam_grid: vec4<f32>,
    wakes: array<WakeTerm, 8>,
    shore: ShoreTerm,
    bursts: array<Burst, 16>,
    bows: array<Bow, 8>,
    eye: vec3<f32>,
    /// How steep long waves and chop are together, at most.
    steep_shape: f32,
    /// For the spyglass: how high the real waves reach, and the angle of a pixel.
    top: f32,
    pixel: f32,
    bunching: f32,
    wind: f32,
    chop_ends: vec2<f32>,
    mark_count: u32,
    since: f32,
    marks: array<Mark, 24>,
    /// The real waves' phases when the last picture was drawn, four to a vector.
    phases_before: array<vec4<f32>, 32>,
    /// For the spray. The haze pass covers the sea itself.
    air: Air,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> sea: Sea;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var<storage, read> interiors: array<vec4<f32>>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var mirror_picture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var mirror_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var ripples_0: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(5) var ripple_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(6) var ripples_1: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(7) var ripples_2: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(8) var ripples_3: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(12) var streaks: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(13) var chop_shape: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(14) var chop_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(17) var lace: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(18) var clusters: texture_2d<f32>;
/// How many cards of the spray look for breaking crests.
@if(SPRAY)
@group(constants::MATERIAL_BIND_GROUP) @binding(19) var<uniform> crest_cards: u32;

/// Filled in by `view_grid.rs`.
struct Grid {
    radii: array<vec4<f32>, 2048>,
    eye: vec3<f32>,
    level: f32,
    ahead: vec2<f32>,
    first_angle: f32,
    step: f32,
    rings: u32,
    spokes: u32,
    waves: u32,
    sparse: vec4<u32>,
    pixel: f32,
    side: f32,
    chop: f32,
    @if(GRID)
    rises: Rises,
    corners: Corners,
}

/// See `corners.rs`.
struct Corners {
    turns: array<vec4<f32>, 256>,
    rings: u32,
    spokes: u32,
    twice: u32,
    searched: u32,
}

/// `view_grid.wesl` says what is in them.
struct Point {
    height: vec4<f32>,
    moved: u32,
    slope: u32,
    looks: u32,
    side: f32,
}

@if(GRID)
@group(constants::MATERIAL_BIND_GROUP) @binding(9) var<uniform> grid: Grid;
@if(GRID)
@group(constants::MATERIAL_BIND_GROUP) @binding(10) var<storage, read> points: array<Point>;
@if(GRID)
@group(constants::MATERIAL_BIND_GROUP) @binding(11) var<storage, read> climbs: array<vec2<f32>>;
@if(GRID)
@group(constants::MATERIAL_BIND_GROUP) @binding(16) var<storage, read> motions: array<vec4<u32>>;

struct Varyings {
    @builtin(position) position: vec4<f32>,
    @location(0) world: vec3<f32>,
    /// Where this bit of water would be without waves.
    @location(1) rest: vec2<f32>,
    /// 0 for the sea, otherwise a patch, or a square of breaking waves.
    @location(2) @interpolate(flat) part: u32,
    /// Place in the mesh, counted in cells, and that of the cell's first corner.
    @location(3) place: vec2<f32>,
    @location(4) @interpolate(flat) cell: vec2<f32>,
    /// Where the same water was when the last picture was drawn.
    @if(PREPASS_PIPELINE && MOTION_VECTOR_PREPASS)
    @location(5) before: vec3<f32>,
    /// `Floor.share`.
    @if(CORNERS)
    @location(6) share: f32,
    /// See `shows`. Where it is 0 at all corners of a triangle, the depth prepass draws it.
    @if(CORNERS)
    @location(7) shows: f32,
}

@if(!SPRAY)
@vertex
fn vertex(in: Vertex) -> Varyings {
    let part = get_tag(in.instance_index);
    var out: Varyings;
    out.part = part;
    // The `SEA_NO_…` ones only measure what a piece costs, see `SeaPiece`.
    @if(SEA_NO_DEPTH && PREPASS_PIPELINE) {
        out.position = vec4(2.0, 2.0, 2.0, 1.0);
        return out;
    }
    @if(FROM_DEPTH) {
        // One triangle over the whole picture, see `once.rs`.
        let at = 4.0 * in.position.xz - 1.0;
        let toward = view.view_from_clip * vec4(at, 1.0, 1.0);
        out.world = view.world_position + (view.world_from_view * vec4(200.0 * toward.xyz / -toward.z, 0.0)).xyz;
        out.position = vec4(at, 1.0, 1.0);
        return out;
    }
    @if(TRACED) {
        if part == UNSEEN {
            out.position = vec4(2.0, 2.0, 2.0, 1.0);
            return out;
        }
        // Only finds the pixels. A ball around the eye that covers every direction, finest inside the view.
        let ring = sea_corner(u32(in.position.z), in.position.x);
        let toward = ring.xy - sea.rings.center;
        let up = (in.position.z / f32(sea.rings.rings - 1u) - 0.5) * TAU / 2.0;
        let flat_part = cos(up) * toward / max(length(toward), 1e-6);
        out.place = vec2(0.0);
        out.cell = vec2(0.0);
        out.rest = ring.xy;
        out.world = view.world_position + 200.0 * vec3(flat_part.x, sin(up), flat_part.y);
        out.position = position_world_to_clip(out.world);
        return out;
    }
    out.place = in.position.xz * select(PATCH_CELLS, vec2(1.0), part == 0u);
    out.cell = out.place;
    @if(CORNERS) {
        var here: Corner;
        if part >= FIRST_SQUARE {
            out.place = in.position.xz * SQUARE_CELLS;
            out.cell = out.place;
            @if(PREPASS_PIPELINE)
            if hidden_from_depth(square_shows(part, in.position.xz)) {
                out.position = NOWHERE;
                return out;
            }
            here = square_corner(part, in.position.xz);
        } else {
            @if(ONLY_SHORE && SEA_NO_BEACH) {
                out.position = NOWHERE;
                return out;
            }
            @if(ONLY_SHORE)
            if !shore_beside(u32(in.position.z), u32(in.position.x)) {
                out.position = NOWHERE;
                return out;
            }
            @if(PREPASS_PIPELINE)
            if hidden_from_depth(shows_at(u32(in.position.z), u32(in.position.x))) {
                out.position = NOWHERE;
                return out;
            }
            here = corner(u32(in.position.z), u32(in.position.x));
        }
        out.world = here.world;
        out.rest = here.rest;
        out.share = here.share;
        out.shows = here.shows;
        out.position = position_world_to_clip(out.world);
        @if(ONLY_SHORE && SEA_BEACH_UNSEEN) {
            out.position = NOWHERE;
        }
        @if(PREPASS_PIPELINE && MOTION_VECTOR_PREPASS)
        out.before = here.before;
        return out;
    }
    if part >= FIRST_SQUARE {
        out.place = in.position.xz * SQUARE_CELLS;
        out.cell = out.place;
        let square = vec2(f32(part & 1023u), f32((part >> 10u) & 1023u));
        out.rest = onto_lip(sea.shore.low + (square + in.position.xz) * SQUARE);
        out.world = ashore(raise(out.rest, SQUARE / SQUARE_CELLS, false), out.rest);
        @if(PREPASS_PIPELINE && MOTION_VECTOR_PREPASS)
        out.before = ashore(raise(out.rest, SQUARE / SQUARE_CELLS, true), out.rest);
        // As below for patches.
        let fine = smoothstep(0.0, 1.0, inside_squares(out.rest));
        if fine < 1.0 {
            out.world = mix(sea_surface(out.rest, false, true), out.world, fine);
            @if(PREPASS_PIPELINE && MOTION_VECTOR_PREPASS)
            out.before = mix(sea_surface(out.rest, true, true), out.before, fine);
        }
        out.position = position_world_to_clip(out.world);
        return out;
    }
    if part == 0u {
        let corner = sea_corner(u32(in.position.z), in.position.x);
        out.rest = corner.xy;
        out.world = ashore(raise(corner.xy, corner.z, false), corner.xy);
        @if(PREPASS_PIPELINE && MOTION_VECTOR_PREPASS)
        out.before = ashore(raise(corner.xy, corner.z, true), corner.xy);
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
            out.world = mix(sea_surface(out.rest, false, false), out.world, fine);
            @if(PREPASS_PIPELINE && MOTION_VECTOR_PREPASS)
            out.before = mix(sea_surface(out.rest, true, false), out.before, fine);
        }
        out.world = ashore(out.world, out.rest);
        @if(PREPASS_PIPELINE && MOTION_VECTOR_PREPASS)
        out.before = ashore(out.before, out.rest);
    }
    out.position = position_world_to_clip(out.world);
    return out;
}

/// Straight away from the eye without end. A triangle with a corner there covers no pixel, wherever its others are.
@if(CORNERS)
const NOWHERE: vec4<f32> = vec4(0.0, 0.0, -1.0, 0.0);

@if(CORNERS)
struct Corner {
    world: vec3<f32>,
    rest: vec2<f32>,
    /// Where the same water was when the last picture was drawn.
    before: vec3<f32>,
    share: f32,
    shows: f32,
}

@if(CORNERS)
fn corner_turn(spoke: u32) -> f32 {
    let s = min(spoke, grid.corners.spokes - 1u);
    return min(grid.corners.turns[s / 4u][s % 4u], f32(grid.spokes) - 1.001);
}

/// Which way a corner of the mesh of `corners.rs` lies from the eye, and how far. Those there is no use for all lie on
/// the last ones.
@if(CORNERS)
fn corner_way(n: u32, spoke: u32) -> vec3<f32> {
    let angle = grid.first_angle + corner_turn(spoke) * grid.step;
    let along = grid.ahead * cos(angle) + vec2(-grid.ahead.y, grid.ahead.x) * sin(angle);
    return vec3(along, climbs[min(n, grid.corners.rings - 1u)].x);
}

@if(CORNERS)
fn corner_place(n: u32, spoke: u32) -> vec2<f32> {
    let way = corner_way(n, spoke);
    return grid.eye.xz + way.z * way.xy;
}

/// How much of the ground's light comes through still water, at the slant it is seen from. Waves don't change it, so
/// nothing flickers while they pass.
fn comes_through(place: vec2<f32>, ground: Floor) -> f32 {
    let deep = max(sea.level - ground.height, 0.0);
    let to_eye = normalize(sea.eye - vec3(place.x, min(sea.level, sea.eye.y - 0.01), place.y));
    // As for `hides` in `fragment`.
    let down = sqrt(1.0 - (1.0 - to_eye.y * to_eye.y) / 1.77);
    return ground.share * exp(-0.9 * deep * (1.0 + 1.0 / down) * 0.5);
}

/// Water that lets less than this through counts as solid.
const UNSEEN_GROUND: f32 = 0.01;

/// Above 0 where water has to be drawn over the ground: it shows through, or a wave may curl over.
@if(CORNERS)
fn shows(place: vec2<f32>, ground: Floor) -> f32 {
    @if(SEA_NO_BEACH || SEA_BEACH_OVER) {
        return ground.share;
    }
    if ground.share <= 0.0 {
        return 0.0;
    }
    let near = distance(place, sea.eye.xz) < sea.shore.curls + 1.0;
    @if(SEA_NEAR_OVER)
    if near {
        return ground.share;
    }
    let through = max(comes_through(place, ground) - UNSEEN_GROUND, 0.0);
    if near && through <= 0.0 {
        return select(0.0, ground.share, curls_over(place, ground));
    }
    return through;
}

/// Whether a wave falls over here just now, or what is left of its fall lies here. A little more than what `topple` moves,
/// so that no triangle beside it is missed.
@if(CORNERS)
fn curls_over(place: vec2<f32>, ground: Floor) -> bool {
    // No wave stands too tall for so deep water, see `standing`.
    if sea.level - ground.height > 2.2 * sea.shore.height {
        return false;
    }
    let w = front_at(place, ground, swash(place, ground, 0.0));
    let ahead = w.ahead / w.long;
    return w.strength > 0.0 && w.stage > -0.1 && w.stage < 3.6 && ahead > -0.3 && ahead < 1.1;
}

@if(CORNERS)
fn shows_at(n: u32, spoke: u32) -> f32 {
    let place = corner_place(n, spoke);
    return shows(place, floor_at(place));
}

/// Whether the ground can show through any triangle at this corner.
@if(CORNERS)
fn shore_beside(n: u32, spoke: u32) -> bool {
    if sea.shore.size.x == 0u {
        return false;
    }
    // The first corner of a ring, or ring, has itself as its neighbour. See `corner_mesh`.
    let n0 = max(n, 1u) - 1u;
    let s0 = max(spoke, 1u) - 1u;
    if grid.corners.searched == 0u && far_from_shore(n0, n, s0, spoke) {
        return false;
    }
    return shows_at(n, spoke) > 0.0
        || shows_at(n0, spoke) > 0.0
        || shows_at(n + 1u, spoke) > 0.0
        || shows_at(n, s0) > 0.0
        || shows_at(n, spoke + 1u) > 0.0
        || shows_at(n0, s0) > 0.0
        || shows_at(n + 1u, spoke + 1u) > 0.0;
}

/// Whether shallow water is further away than any neighbour of a corner. Most of the sea is, and this takes one look
/// instead of seven.
@if(CORNERS)
fn far_from_shore(n0: u32, n: u32, s0: u32, spoke: u32) -> bool {
    let r = climbs[min(n, grid.corners.rings - 1u)].x;
    let outer = climbs[min(n + 1u, grid.corners.rings - 1u)].x;
    let inner = climbs[min(n0, grid.corners.rings - 1u)].x;
    let turn = corner_turn(spoke);
    let step = max(corner_turn(spoke + 1u) - turn, turn - corner_turn(s0)) * grid.step;
    let furthest = max(outer - r, r - inner) + outer * abs(step);
    // In nodes, and the larger of both axes. All shallow water lies between the first node and the last.
    let at = (corner_place(n, spoke) - sea.shore.low) * sea.shore.nodes_per_metre;
    let size = sea.shore.size;
    let inside = clamp(at, vec2(0.0), vec2<f32>(size - 1u));
    let out = abs(at - inside);
    let node = vec2<u32>(inside + 0.5);
    let i = node.y * size.x + node.x;
    let away = interiors[sea.shore.first + size.x * size.y + i / 4u][i % 4u] - 0.5;
    // A little more, against rounding.
    return max(max(out.x, out.y), away) > 1.01 * furthest * sea.shore.nodes_per_metre + 0.01;
}

/// Whether `see_through` leaves out each pixel of all triangles at a corner with this `shows`, so that the prepass has
/// nothing to draw. It has to be the same number as in `Corner`, or neither pass draws the water there.
@if(CORNERS)
fn hidden_from_depth(shows: f32) -> bool {
    return grid.corners.twice == 0u && shows > 0.0;
}

/// The water at a corner of the mesh, with the shore's own waves in place of the simulation's where it is shallow. Those
/// count as standing still for motion vectors, and carry no water sideways, so there corners rest where they are.
@if(CORNERS)
fn corner(n: u32, spoke: u32) -> Corner {
    let at = corner_place(n, spoke);
    let ground = floor_at(at);
    if ground.share >= 1.0 {
        let world = shore_water(at, ground);
        return Corner(world, at, world, 1.0, shows(at, ground));
    }
    let hit = sea_at_corner(n, spoke);
    var here = Corner(hit.world, hit.rest, hit.world, ground.share, shows(at, ground));
    @if(PREPASS_PIPELINE && MOTION_VECTOR_PREPASS)
    here.before = hit.world - sea.since * water_motion(hit);
    if ground.share > 0.0 {
        let own = shore_water(at, ground);
        here.world = mix(here.world, own, ground.share);
        here.before = mix(here.before, own, ground.share);
        here.rest = mix(here.rest, at, ground.share);
    }
    return here;
}

/// The mesh's surface at any place where only the shore's own waves are: finds the triangle there and blends its corners.
@if(CORNERS)
fn corners_surface(rest: vec2<f32>) -> Corner {
    let away = rest - grid.eye.xz;
    let r = length(away);
    var ring = 0u;
    var end = grid.corners.rings - 1u;
    while ring + 1u < end {
        let middle = (ring + end) / 2u;
        if climbs[middle].x <= r {
            ring = middle;
        } else {
            end = middle;
        }
    }
    let turn = turn_of(vec3(away.x, 0.0, away.y));
    var spoke = 0u;
    end = grid.corners.spokes - 1u;
    while spoke + 1u < end {
        let middle = (spoke + end) / 2u;
        if corner_turn(middle) <= turn {
            spoke = middle;
        } else {
            end = middle;
        }
    }
    let a = corner_place(ring, spoke);
    let b = corner_place(ring, spoke + 1u);
    let c = corner_place(ring + 1u, spoke);
    let d = corner_place(ring + 1u, spoke + 1u);
    // Cells are split from `a` to `d`, as in `corner_mesh`.
    let diagonal = d - a;
    let first = cross2(diagonal, rest - a) * cross2(diagonal, b - a) > 0.0;
    let third = select(c, b, first);
    let whole = cross2(diagonal, third - a);
    let to_third = cross2(diagonal, rest - a) / whole;
    let to_d = cross2(rest - a, third - a) / whole;
    let one = corner(ring, spoke);
    let two = corner(ring + 1u, spoke + 1u);
    let three = corner(ring + select(1u, 0u, first), spoke + select(0u, 1u, first));
    let near = 1.0 - to_third - to_d;
    return Corner(
        one.world * near + two.world * to_d + three.world * to_third,
        rest,
        one.before * near + two.before * to_d + three.before * to_third,
        1.0,
        1.0,
    );
}

@if(CORNERS)
fn square_rest(part: u32, at: vec2<f32>) -> vec2<f32> {
    let square = vec2(f32(part & 1023u), f32((part >> 10u) & 1023u));
    return onto_lip(sea.shore.low + (square + at) * SQUARE);
}

@if(CORNERS)
fn square_shows(part: u32, at: vec2<f32>) -> f32 {
    let rest = square_rest(part, at);
    return shows(rest, floor_at(rest));
}

/// A corner of a square of breaking waves, see `breaker.rs`.
@if(CORNERS)
fn square_corner(part: u32, at: vec2<f32>) -> Corner {
    let rest = square_rest(part, at);
    let ground = floor_at(rest);
    var here = Corner(shore_water(rest, ground), rest, vec3(0.0), ground.share, shows(rest, ground));
    here.before = here.world;
    // At its edge it follows the sea's coarse triangles, so that the two meet.
    let fine = smoothstep(0.0, 1.0, inside_squares(rest));
    if fine < 1.0 {
        let coarse = corners_surface(rest);
        here.world = mix(coarse.world, here.world, fine);
        here.before = mix(coarse.before, here.before, fine);
    }
    return here;
}

@if(GRID)
/// How high the sea has climbed up something at a place in the world, above where it would stand.
fn risen(at: vec3<f32>) -> f32 {
    var highest = 0.0;
    for (var i = 0u; i < grid.rises.count; i++) {
        let p = (grid.rises.each[i].ship_from_render * vec4(at, 1.0)).xyz;
        let first = grid.rises.each[i].first;
        let apart = grid.rises.each[i].apart;
        let last = first + apart * f32(STATIONS - 1u);
        let reach = RISE_REACH + grid.rises.each[i].highest;
        if abs(p.x) > grid.rises.each[i].widest + reach || p.z < first - reach || p.z > last + reach {
            continue;
        }
        let near = rise_station(p.z, first, apart);
        let n = u32(near.x);
        let once = rise_at(p, grid.rises.each[i].sides[n], grid.rises.each[i].sides[n + 1u], near.y, first, apart);
        // Something that leans is closer or further away up there.
        let up = p + once * (grid.rises.each[i].ship_from_render * vec4(0.0, 1.0, 0.0, 0.0)).xyz;
        let there = rise_station(up.z, first, apart);
        let m = u32(there.x);
        highest = max(highest, rise_at(up, grid.rises.each[i].sides[m], grid.rises.each[i].sides[m + 1u], there.y, first, apart));
    }
    if highest <= 0.0 {
        return 0.0;
    }
    return highest * unevenness(at.xz);
}

/// Whether an edge hides raised water: it stands inside of it and no higher.
@if(GRID)
fn behind_an_edge(at: vec3<f32>) -> bool {
    for (var i = 0u; i < grid.rises.count; i++) {
        let p = (grid.rises.each[i].ship_from_render * vec4(at, 1.0)).xyz;
        let first = grid.rises.each[i].first;
        let apart = grid.rises.each[i].apart;
        if abs(p.x) > grid.rises.each[i].widest || p.z < first || p.z > first + apart * f32(STATIONS - 1u) {
            continue;
        }
        let near = rise_station(p.z, first, apart);
        let n = u32(near.x);
        let a = grid.rises.each[i].sides[n];
        let b = grid.rises.each[i].sides[n + 1u];
        if behind_edge(p, a, b, grid.rises.each[i].tops[n], grid.rises.each[i].tops[n + 1u], near.y) {
            return risen(at) > 0.05;
        }
    }
    return false;
}

@if(CORNERS)
fn sea_at_corner(n: u32, spoke: u32) -> Hit {
    let ring = min(n, grid.corners.rings - 1u);
    let before = u32(climbs[ring].y);
    let turn = corner_turn(spoke);
    let way = corner_way(n, spoke);
    let along = way.xy;
    let r = way.z;
    let cell = cell_at(before, turn);
    let x = saturate((r - cell.r) / cell.size);
    var drift = vec2(0.0);
    var water = look(cell, grid.eye, along, x, r, &drift, 3);
    let at = grid.eye.xz + r * along;
    // Around ships the points are too far apart when they are far from the eye.
    let fine = select(0.0, smoothstep(0.0, 3.0, inside_patches(at)), r > 40.0);
    if fine > 0.0 {
        var moved = water.moved;
        // The points around it already say to a few centimetres how far the waves carry this water. So one round is
        // enough, and what is left is made up for with the slope.
        let exact = real_water(at - drift, &moved, 1);
        let chop = chop_at(at - drift - moved, 0.0);
        var height = exact.x + chop.x - dot(exact.yz, chop.yz - drift);
        height += risen(vec3(at.x, grid.level + height, at.y));
        drift = chop.yz;
        water.height = mix(water.height, height, fine);
        water.moved = moved;
    }
    let world = vec3(at.x, grid.level + water.height, at.y);
    return Hit(true, true, world, at - drift - water.moved, water.slope, before, x, turn);
}

/// A triangle seen edge-on can be thinner than a pixel. GPUs round its corners to a fraction of a pixel, which
/// then puts the pixel many metres outside the triangle. This moves it back into its cell of the mesh.
fn back_into_cell(in: Varyings) -> vec3<f32> {
    let x = dpdx(in.place);
    let y = dpdy(in.place);
    let world_x = dpdx(in.world);
    let world_y = dpdy(in.world);
    let inside = in.place - in.cell;
    let off = clamp(inside, vec2(0.0), vec2(1.0)) - inside;
    let size = cross2(x, y);
    // Cells between the last sector and the first count backwards. They lie behind the camera.
    if all(off == vec2(0.0)) || size == 0.0 || (wraps(in.part) && in.cell.x == f32(sea.rings.sectors) - 1.0) {
        return in.world;
    }
    // How many pixels to move, so that the place in the mesh changes by `off`.
    return in.world + (world_x * cross2(off, y) + world_y * cross2(x, off)) / size;
}

@if(CORNERS)
fn wraps(part: u32) -> bool {
    return false;
}

@if(!CORNERS)
fn wraps(part: u32) -> bool {
    return part == 0u;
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

/// The sea mesh's surface at any undisturbed place: finds the triangle there and blends its corners. `shore` is
/// whether to add the shore's own waves.
fn sea_surface(rest: vec2<f32>, before: bool, shore: bool) -> vec3<f32> {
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
    return raise_corner(a, before, shore) * (1.0 - to_third - to_d)
        + raise_corner(d, before, shore) * to_d
        + raise_corner(third, before, shore) * to_third;
}

fn raise_corner(corner: vec3<f32>, before: bool, shore: bool) -> vec3<f32> {
    let world = raise(corner.xy, corner.z, before);
    if shore {
        return ashore(world, corner.xy);
    }
    return world;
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
@if(!CORNERS)
fn see_through(in: Varyings) -> bool {
    return floor_at(in.rest).share > 0.0;
}

@if(CORNERS)
fn see_through(in: Varyings) -> bool {
    return in.shows > 0.0;
}

/// Traced water draws all of the sea by itself.
@if(TRACED || FROM_DEPTH)
fn covered_by_patch(in: Varyings) -> bool {
    return false;
}

/// The mesh of `corners.rs` only leaves room for breaking waves.
@if(CORNERS)
fn covered_by_patch(in: Varyings) -> bool {
    if in.share <= 0.0 {
        return false;
    }
    if in.part >= FIRST_SQUARE {
        return inside_squares(in.rest) < 0.0;
    }
    return inside_squares(in.rest) > 0.15;
}

/// The sea leaves out what a patch draws, except for a seam where both draw nearly the same surface. With a
/// seam of only 0.1 m, about one pixel in six million stayed empty.
@if(!TRACED && !CORNERS && !FROM_DEPTH)
fn covered_by_patch(in: Varyings) -> bool {
    if in.part >= FIRST_SQUARE {
        return inside_squares(in.rest) < 0.0;
    }
    return in.part == 0u && (inside_patches(in.rest) > 0.5 || inside_squares(in.rest) > 0.15);
}

// ---------------------------------------------------------------- Spyglass

/// Triangles as small as a pixel of a spyglass would take a million of them. So there each pixel follows its
/// own ray to the waves, and gets exact water. That also holds still however the camera moves.
@if(TRACED || GRID)
struct Hit {
    found: bool,
    above: bool,
    world: vec3<f32>,
    rest: vec2<f32>,
    /// Of the real waves alone.
    slope: vec2<f32>,
    /// The ring before it, how far it is to the next one, and how many spokes away. Only for the grid.
    ring: u32,
    between: f32,
    turn: f32,
}

/// Real water at a place in the world: height, slope along x and z.
@if(TRACED || CORNERS)
fn real_water(at: vec2<f32>, sideways: ptr<function, vec2<f32>>, rounds: i32) -> vec3<f32> {
    var height = 0.0;
    var slope = vec2(0.0);
    // Waves carry water sideways, so the water found here rests somewhere else. Each round comes several
    // times closer, starting from the last answer.
    var left = vec2(0.0);
    for (var round = 0; round < rounds; round++) {
        let rest = at - *sideways;
        var moved = vec2(0.0);
        height = 0.0;
        slope = vec2(0.0);
        for (var i = 0u; i < sea.real_end; i++) {
            let w = sea.waves[i];
            let angle = w.k * dot(w.direction, rest) + w.phase;
            let c = cos(angle);
            height += w.amplitude * sin(angle);
            slope += w.direction * (w.amplitude * w.k * c);
            moved += w.direction * (w.sideways * c);
        }
        left = *sideways - moved;
        *sideways = moved;
    }
    return vec3(height + dot(slope, left), slope);
}

/// Only rays less than a pixel below the horizon come near this, where they run along a crest for kilometres.
@if(TRACED)
const MOST_STEPS: i32 = 4000;

/// How sharply the surface can bend along a ray at most, in 1 / metres. Along a crest that is far less than
/// across it, and rays that run along crests are the ones that take most steps.
@if(TRACED)
fn sharpest_bend(ray: vec2<f32>) -> f32 {
    var bunched = 0.0;
    var steepest = 0.0;
    for (var i = 0u; i < sea.real_end; i++) {
        bunched += sea.waves[i].k * sea.waves[i].sideways;
        steepest += sea.waves[i].k * sea.waves[i].amplitude;
    }
    let along = ray / max(length(ray), 1e-6);
    var bend = 0.0;
    var bunched_bend = 0.0;
    for (var i = 0u; i < sea.real_end; i++) {
        let w = sea.waves[i];
        // Water that bunches up sideways is crossed faster, and not quite along the ray.
        let k = w.k * (abs(dot(w.direction, along)) + bunched / (1.0 - bunched));
        bend += w.amplitude * k * k;
        bunched_bend += w.sideways * k * k;
    }
    return max(bend + steepest / (1.0 - bunched) * bunched_bend, 1e-6);
}

/// Follows a ray to the first water it meets.
@if(TRACED && !GRID)
fn trace(eye: vec3<f32>, ray: vec3<f32>) -> Hit {
    var hit = Hit(false, true, eye, eye.xz, vec2(0.0), 0u, 0.0, 0.0);
    var sideways = vec2(0.0);
    let start = eye.y - sea.level;
    hit.above = start >= sea.top || (start > -sea.top && start > real_water(eye.xz, &sideways, 2).x);
    // Seen from below, everything is upside down.
    let up = select(-1.0, 1.0, hit.above);
    let height = up * start;
    let climb = up * ray.y;
    if height >= sea.top && climb >= 0.0 {
        return hit;
    }
    let bend = sharpest_bend(ray.xz);
    let furthest = 40000.0 / max(length(ray.xz), 0.01);
    var t = max(height - sea.top, 0.0) / max(-climb, 1e-9);
    // Where the ray leaves the layer that waves reach.
    let leaves = select((sea.top - height) / max(climb, 1e-9), (height + sea.top) / max(-climb, 1e-9), climb < 0.0);
    let end = min(leaves * 1.0001 + 0.1, furthest);
    if t >= end {
        return hit;
    }
    var before = t;
    sideways = vec2(0.0);
    for (var i = 0; i < MOST_STEPS; i++) {
        var water = real_water(eye.xz + t * ray.xz, &sideways, 2);
        var gap = height + t * climb - up * water.x;
        // Beside a hull, water has to be right to 5 cm at any distance.
        let close = clamp(0.2 * sea.pixel * t, 0.001, 0.02);
        if gap < -close {
            // The least step below went through the surface. Halves the way back until it is found.
            var under = t;
            for (var half = 0; half < 24 && abs(gap) > close; half++) {
                t = 0.5 * (before + under);
                gap = height + t * climb - up * real_water(eye.xz + t * ray.xz, &sideways, 2).x;
                if gap > 0.0 {
                    before = t;
                } else {
                    under = t;
                }
            }
            gap = 0.0;
        }
        if gap <= close {
            let at = eye.xz + t * ray.xz;
            water = real_water(at, &sideways, 2);
            hit.found = true;
            hit.world = eye + t * ray;
            hit.rest = at - sideways;
            hit.slope = water.yz;
            return hit;
        }
        if t >= end {
            break;
        }
        // The surface can't reach the ray before this.
        let closing = climb - up * dot(water.yz, ray.xz);
        let root = sqrt(closing * closing + 2.0 * bend * gap);
        let safe = select(2.0 * gap / (root - closing), (closing + root) / bend, closing > 0.0);
        // Far away that is needlessly careful. In a step this long, a crest rises at most 0.6 pixels above the ray.
        let least = sqrt(8.0 * 0.6 * sea.pixel * t / bend);
        before = t;
        // Never past the end without a look there: a ray that falls below all troughs has met water on the way.
        t = min(t + max(max(safe, 0.5 * close), least), end);
    }
    // Rays a hair below the horizon can run out of steps, and then the middle level is close enough. Nothing at
    // all would leave a hole.
    if climb < 0.0 && t < end {
        t = clamp(height / -climb, t, end);
        hit.found = true;
        hit.world = eye + t * ray;
        hit.rest = hit.world.xz;
    }
    return hit;
}

@if(GRID)
fn ring_radius(ring: u32) -> f32 {
    return grid.radii[ring / 4u][ring % 4u];
}

/// The water along one ring, at a place between two spokes.
@if(GRID)
struct RingWater {
    /// The points on both sides, and how far it is from one to the other.
    a: u32,
    b: u32,
    between: f32,
    /// Height, and how that changes per radian across the spokes.
    height: vec2<f32>,
    /// The same for how the height changes along the spoke.
    rise: vec2<f32>,
}

@if(GRID)
fn ring_water(ring: u32, turn: f32) -> RingWater {
    // `view_grid.wesl` has the same.
    let gap = 1u << countOneBits(dot(vec4<u32>(vec4(ring) < grid.sparse), vec4(1u, 2u, 4u, 8u)));
    let near = u32(turn) / gap * gap;
    let between = (turn - f32(near)) / f32(gap);
    let first = near * grid.rings + ring;
    let second = first + gap * grid.rings;
    let angle = f32(gap) * grid.step;
    let a = points[first].height;
    let b = points[second].height;
    let height = curve(a.x, a.z * angle, b.x, b.z * angle, between);
    let rise = curve(a.y, a.w * angle, b.y, b.w * angle, between);
    return RingWater(first, second, between, vec2(height.x, height.y / angle), vec2(rise.x, rise.y / angle));
}

/// Value and slope of the curve through (0, a) and (1, b) that starts and ends with the slopes `da` and `db`.
@if(GRID)
fn curve(a: f32, da: f32, b: f32, db: f32, x: f32) -> vec2<f32> {
    let rise = b - a;
    let bow = da + db - 2.0 * rise;
    let sag = 3.0 * rise - 2.0 * da - db;
    return vec2(a + x * (da + x * (sag + x * bow)), da + x * (2.0 * sag + x * 3.0 * bow));
}

/// Rays along the horizon stay in the layer of the chop for kilometres.
@if(GRID)
const MOST_CHOP_STEPS: i32 = 600;

/// How far the long waves carry the water at one ring sideways, and how that changes along the spoke and per radian
/// across the spokes.
@if(GRID)
struct Moved {
    here: vec2<f32>,
    rise: vec2<f32>,
    turned: vec2<f32>,
}

@if(GRID)
fn moved_there(water: RingWater) -> Moved {
    let angle = f32((water.b - water.a) / grid.rings) * grid.step;
    let a = unpack2x16float(points[water.a].moved);
    let b = unpack2x16float(points[water.b].moved);
    let da = unpack2x16float(motions[water.a].y) * angle;
    let db = unpack2x16float(motions[water.b].y) * angle;
    let x = curve(a.x, da.x, b.x, db.x, water.between);
    let y = curve(a.y, da.y, b.y, db.y, water.between);
    let rise = mix(unpack2x16float(motions[water.a].x), unpack2x16float(motions[water.b].x), water.between);
    return Moved(vec2(x.x, y.x), rise, vec2(x.y, y.y) / angle);
}

/// The chop's height and how far it carries the water that rests here along x and z, `t` metres away. The same
/// curves as in `chop.rs` of `eng-ocean`, with four reads for sixteen points (Sigg and Hadwiger 2005).
@if(GRID)
fn chop_at(rest: vec2<f32>, t: f32) -> vec3<f32> {
    return chop_curves(rest, t, 0u);
}

/// `kind` is 0 for that, and 2 for how fast it changes.
@if(GRID)
fn chop_curves(rest: vec2<f32>, t: f32, kind: u32) -> vec3<f32> {
    var sum = vec3(0.0);
    for (var i = 0u; i < 2u; i++) {
        let share = 1.0 - smoothstep(sea.chop_ends[i], 1.3 * sea.chop_ends[i], t);
        if share == 0.0 {
            continue;
        }
        let tile = sea.tiles[i];
        let place = 128.0 * (mat2x2(vec2(tile.w, -tile.z), vec2(tile.z, tile.w)) * rest + tile.xy);
        let first = floor(place);
        let f = place - first;
        let g = 1.0 - f;
        let w0 = g * g * g / 6.0;
        let w1 = (4.0 + f * f * (3.0 * f - 6.0)) / 6.0;
        let w3 = f * f * f / 6.0;
        let left = w0 + w1;
        let right = 1.0 - left;
        let low = (first - 0.5 + w1 / left) / 128.0;
        let high = (first + 1.5 + w3 / right) / 128.0;
        let a = textureSampleLevel(chop_shape, chop_sampler, low, i + kind, 0.0).xyz;
        let b = textureSampleLevel(chop_shape, chop_sampler, vec2(high.x, low.y), i + kind, 0.0).xyz;
        let c = textureSampleLevel(chop_shape, chop_sampler, vec2(low.x, high.y), i + kind, 0.0).xyz;
        let d = textureSampleLevel(chop_shape, chop_sampler, high, i + kind, 0.0).xyz;
        sum += share * mix(mix(d, c, left.x), mix(b, a, left.x), left.y);
    }
    return sum;
}

/// Between two rings, along the spoke or between the two spokes where a ray runs.
@if(GRID)
struct Cell {
    ring: u32,
    turn: f32,
    r: f32,
    size: f32,
    near: RingWater,
    far: RingWater,
}

@if(GRID)
fn cell_at(ring: u32, turn: f32) -> Cell {
    let r = ring_radius(ring);
    return Cell(ring, turn, r, ring_radius(ring + 1u) - r, ring_water(ring, turn), ring_water(ring + 1u, turn));
}

@if(GRID)
struct Look {
    height: f32,
    /// Of the long waves alone.
    slope: vec2<f32>,
    /// How far they carry this water sideways. The chop does too, by `drift`.
    moved: vec2<f32>,
}

/// The water at a share `x` of a cell. `t` says how far along the ray that is.
/// The chop carries water sideways too. So what is here lies on another part of the long waves, and rests somewhere
/// else again. Each round comes closer, starting from the last answer in `drift`.
@if(GRID)
fn look(cell: Cell, eye: vec3<f32>, along: vec2<f32>, x: f32, t: f32, drift: ptr<function, vec2<f32>>, rounds: i32) -> Look {
    let near = cell.near;
    let far = cell.far;
    let size = cell.size;
    let near_moved = moved_there(near);
    let far_moved = moved_there(far);
    let place = cell.r + x * size;
    let at = eye.xz + place * along;
    let beside = vec2(-along.y, along.x);
    var chop = vec3(0.0);
    var height = vec2(0.0);
    var turned = 0.0;
    var moved = vec2(0.0);
    for (var round = 0; round < rounds; round++) {
        let there = x - dot(*drift, along) / size;
        let aside = -dot(*drift, beside) / max(place, 0.01);
        height = curve(near.height.x, near.rise.x * size, far.height.x, far.rise.x * size, there);
        turned = curve(near.height.y, near.rise.y * size, far.height.y, far.rise.y * size, there).x;
        height.x += turned * aside;
        let ring_apart = near_moved.rise * size;
        let far_apart = far_moved.rise * size;
        moved = vec2(
            curve(near_moved.here.x, ring_apart.x, far_moved.here.x, far_apart.x, there).x,
            curve(near_moved.here.y, ring_apart.y, far_moved.here.y, far_apart.y, there).x,
        ) + mix(near_moved.turned, far_moved.turned, there) * aside;
        chop = chop_at(at - *drift - moved, t);
        if round + 1 < rounds {
            *drift = chop.yz;
        }
    }
    let slope = along * (height.y / size) + beside * (turned / max(place, 0.01));
    return Look(height.x + chop.x, slope, moved);
}

/// Where a place on the mesh lies between the points, and how the long waves slope there.
@if(GRID && !TRACED)
fn place_in_grid(world: vec3<f32>, rest: vec2<f32>) -> Hit {
    let away = world.xz - grid.eye.xz;
    let turn = turn_of(vec3(away.x, 0.0, away.y));
    let r = max(length(away), 0.01);
    var ring = 0u;
    var end = grid.rings - 1u;
    while ring + 1u < end {
        let middle = (ring + end) / 2u;
        if ring_radius(middle) <= r {
            ring = middle;
        } else {
            end = middle;
        }
    }
    let cell = cell_at(ring, turn);
    let near = cell.near;
    let far = cell.far;
    let x = saturate((r - cell.r) / cell.size);
    let rise = curve(near.height.x, near.rise.x * cell.size, far.height.x, far.rise.x * cell.size, x).y / cell.size;
    let turned = curve(near.height.y, near.rise.y * cell.size, far.height.y, far.rise.y * cell.size, x).x / r;
    let along = away / r;
    return Hit(true, true, world, rest, along * rise + vec2(-along.y, along.x) * turned, ring, x, turn);
}

/// How far from a hit the exact water can be. The flatter the ray, the further.
@if(GRID)
fn exact_within(hit: Hit, ray: vec3<f32>, side: f32, t: f32) -> f32 {
    let closing = max(side * (dot(hit.slope, ray.xz) - ray.y), 0.002);
    return min(2.0 * sea.pixel * t / closing, 100.0) + 1.0;
}

/// Which spoke a ray runs along, or between which two.
@if(GRID)
fn turn_of(ray: vec3<f32>) -> f32 {
    let turn = atan2(cross2(grid.ahead, ray.xz), dot(grid.ahead, ray.xz)) - grid.first_angle;
    return clamp(turn / grid.step, 0.0, f32(grid.spokes) - 1.001);
}

/// What `trace` finds, but quickly: the depth prepass already followed this ray, so this only looks at the water where
/// the prepass ended. If it ended at something else, no water is seen here, and nothing is found. The sea writes its own
/// depth, so without this the graphics card would work out all water behind ships and decks too.
@if(!PREPASS_PIPELINE && TRACED && DEPTH_PREPASS && GRID && !TRACED_TWICE)
fn trace_again(eye: vec3<f32>, ray: vec3<f32>, pixel: vec4<f32>) -> Hit {
    var hit = Hit(false, true, eye, eye.xz, vec2(0.0), 0u, 0.0, 0.0);
    let side = points[0].side;
    hit.above = side >= 0.0;
    // Undoes `prepass_depth`.
    let depth = drawn_before(pixel, 0u) / 0.99999;
    let ahead = -(view.view_from_world * vec4(ray, 0.0)).z;
    let t = view.clip_from_view[3][2] / max(depth, 1e-12) / ahead;
    let flat_part = max(length(ray.xz), 1e-7);
    let place = t * flat_part;
    // Water in the shallows isn't in the prepass, because the ground shows through it. Right at the eye the ray has to
    // be followed too.
    let slow = side == 0.0 || place < ring_radius(1u) || crosses_shore(eye.xz, eye.xz + min(t, 1e5) * ray.xz);
    if slow {
        return visible(trace(eye, ray), depth);
    }
    if depth <= 0.0 || place >= ring_radius(grid.rings - 1u) {
        return hit;
    }
    // The last ring before it.
    var ring = 0u;
    var end = grid.rings - 1u;
    while ring + 1u < end {
        let middle = (ring + end) / 2u;
        if ring_radius(middle) <= place {
            ring = middle;
        } else {
            end = middle;
        }
    }
    let cell = cell_at(ring, turn_of(ray));
    let x = (place - cell.r) / cell.size;
    let at = eye + t * ray;
    var drift = vec2(0.0);
    let water = look(cell, eye, ray.xz / flat_part, x, t, &drift, 5);
    // `trace` stops this close to the water. Further off, it is a ship, or water that `exact_water` found.
    let gap = abs(at.y - grid.level - water.height);
    let close = clamp(0.1 * sea.pixel * t, 0.0005, 0.01);
    if gap > 1.0 + 4.0 * sea.pixel * t {
        return hit;
    }
    hit.world = at;
    hit.slope = water.slope;
    hit.ring = ring;
    hit.between = x;
    hit.turn = cell.turn;
    hit.rest = at.xz - water.moved - drift;
    @if(!WITHOUT_SECOND_LOOK)
    if gap > 1.5 * close + 1e-6 * t || (place > 100.0 && near_a_hull(at, 6.0 + exact_within(hit, ray, side, t))) {
        return visible(trace(eye, ray), depth);
    }
    hit.found = true;
    return hit;
}

/// The water that the depth prepass put into this pixel. Finds what `trace` finds, as far as the mesh is right. `turn`
/// is the angle of a pixel.
@if(FROM_DEPTH && DEPTH_PREPASS && !PREPASS_PIPELINE)
fn from_depth(eye: vec3<f32>, ray: vec3<f32>, pixel: vec4<f32>, turn: f32) -> Hit {
    let ahead = -(view.view_from_world * vec4(ray, 0.0)).z;
    let t = view.clip_from_view[3][2] / max(drawn_before(pixel, 0u), 1e-12) / ahead;
    var water: Look;
    let hit = water_at(eye, ray, t, &water);
    @if(FROM_DEPTH_ASHORE)
    lift_ashore(hit, pixel, &water);
    // GPUs put a pixel far from a triangle that is seen edge-on, which shows at crests far away. From there the ray
    // goes on to the water.
    let off = hit.world.y - grid.level - water.height;
    let closing = dot(water.slope, ray.xz) - ray.y;
    if abs(off) < 2.0 * turn * t + 0.05 || abs(closing) < 0.001 {
        return hit;
    }
    let better = water_at(eye, ray, max(t + off / closing, 0.0), &water);
    @if(FROM_DEPTH_ASHORE)
    lift_ashore(better, pixel, &water);
    let still_off = better.world.y - grid.level - water.height;
    if abs(still_off) < abs(off) {
        return better;
    }
    return hit;
}

/// The water above or below the place `t` metres along a ray.
@if(FROM_DEPTH && DEPTH_PREPASS && !PREPASS_PIPELINE)
fn water_at(eye: vec3<f32>, ray: vec3<f32>, t: f32, water: ptr<function, Look>) -> Hit {
    let flat_part = max(length(ray.xz), 1e-7);
    let place = t * flat_part;
    // The last ring before it.
    var ring = 0u;
    var end = grid.rings - 1u;
    while ring + 1u < end {
        let middle = (ring + end) / 2u;
        if ring_radius(middle) <= place {
            ring = middle;
        } else {
            end = middle;
        }
    }
    let cell = cell_at(ring, turn_of(ray));
    let x = saturate((place - cell.r) / cell.size);
    let at = eye + t * ray;
    var drift = vec2(0.0);
    *water = look(cell, eye, ray.xz / flat_part, x, t, &drift, 3);
    return Hit(true, points[0].side >= 0.0, at, at.xz - (*water).moved - drift, (*water).slope, ring, x, cell.turn);
}

/// The last swash that `lift_ashore` worked out, and where. `fragment` mostly wants the same one.
@if(FROM_DEPTH_ASHORE)
var<private> swash_there: Swash;
@if(FROM_DEPTH_ASHORE)
var<private> swash_place: vec2<f32>;

/// Puts the shore's own waves in place of the simulation's, as `corner` does.
@if(FROM_DEPTH_ASHORE && DEPTH_PREPASS && !PREPASS_PIPELINE)
fn lift_ashore(hit: Hit, pixel: vec4<f32>, water: ptr<function, Look>) {
    let ground = floor_at(hit.world.xz);
    if ground.share <= 0.0 {
        return;
    }
    swash_there = swash(hit.world.xz, ground, 0.0);
    swash_place = hit.world.xz;
    (*water).height = mix((*water).height, sea.level + swash_there.height - grid.level, ground.share);
    (*water).slope = lies(pixel);
}

/// How the mesh slopes in this pixel, from the depth prepass.
@if(FROM_DEPTH_ASHORE && DEPTH_PREPASS && !PREPASS_PIPELINE)
fn lies(pixel: vec4<f32>) -> vec2<f32> {
    @if(NORMAL_PREPASS && !MULTISAMPLED) {
        let up = 2.0 * textureLoad(normal_prepass_texture, vec2<i32>(pixel.xy), 0).xyz - 1.0;
        return -up.xz / max(up.y, 0.05);
    }
    return vec2(0.0);
}

/// Leaves out what lies behind something.
@if(!PREPASS_PIPELINE && TRACED && DEPTH_PREPASS && GRID)
fn visible(found: Hit, depth: f32) -> Hit {
    var hit = found;
    // Water itself is there too, a rounding error nearer or further.
    hit.found = found.found && traced_depth(found.world) >= depth * 0.9999;
    return hit;
}

/// Whether a line passes over the box with the shore in it.
@if(!PREPASS_PIPELINE && TRACED && DEPTH_PREPASS && GRID)
fn crosses_shore(a: vec2<f32>, b: vec2<f32>) -> bool {
    if sea.shore.size.x == 0u {
        return false;
    }
    let low = sea.shore.low - 5.0;
    let high = sea.shore.low + vec2<f32>(sea.shore.size) / sea.shore.nodes_per_metre + 5.0;
    let way = b - a;
    let safe = select(way, vec2(1e-6), abs(way) < vec2(1e-6));
    let one = (low - a) / safe;
    let other = (high - a) / safe;
    let into = max(min(one.x, other.x), min(one.y, other.y));
    let out = min(max(one.x, other.x), max(one.y, other.y));
    return max(into, 0.0) <= min(out, 1.0);
}

/// Finds the first water a ray meets, between the points that `view_grid.wesl` worked out for this picture.
@if(TRACED && GRID)
fn trace(eye: vec3<f32>, ray: vec3<f32>) -> Hit {
    var hit = Hit(false, true, eye, eye.xz, vec2(0.0), 0u, 0.0, 0.0);
    let side = points[0].side;
    hit.above = side >= 0.0;
    if side == 0.0 {
        return hit;
    }
    // The ray runs along one spoke, or between two.
    let flat_part = max(length(ray.xz), 1e-7);
    let turn = turn_of(ray);
    let row = u32(turn) * grid.rings;
    let climb = side * ray.y / flat_part;
    // The first ring where water rises to the ray.
    var ring = 0u;
    var end = grid.rings - 1u;
    while ring < end {
        let middle = (ring + end) / 2u;
        if climbs[row + middle].y >= climb {
            end = middle;
        } else {
            ring = middle + 1u;
        }
    }
    let start = side * (eye.y - grid.level) * flat_part;
    var passed = 0.0;
    var drift = vec2(0.0);
    var steps = 0;
    for (; ring < grid.rings - 1u; ring++) {
        // It may rise to the ray only beside it, so this looks closer, and further on if there is nothing.
        if climbs[row + ring].x < climb {
            continue;
        }
        let r = ring_radius(ring);
        let size = ring_radius(ring + 1u) - r;
        let cell = cell_at(ring, turn);
        let near = cell.near;
        let far = cell.far;
        // How far the water is above the ray, times `flat_part`, as a curve like the above.
        let scale = side * flat_part;
        let gap_a = scale * near.height.x - start - side * ray.y * r;
        let gap_b = scale * far.height.x - start - side * ray.y * (r + size);
        let gap_da = scale * near.rise.x * size - side * ray.y * size;
        let gap_db = scale * far.rise.x * size - side * ray.y * size;
        // Nothing but chop reaches this high, and it reaches no higher.
        let top = grid.chop * flat_part;
        var x = first_rise(gap_a + top, gap_da, gap_b + top, gap_db);
        if x > 1.0 {
            continue;
        }
        x = max(x, (passed - r) / size);
        let along = ray.xz / flat_part;
        var before = x;
        var under = 2.0;
        var halvings = 0;
        // From there, step by step through the chop. No step is so long that the water could climb to the ray.
        for (; steps < MOST_CHOP_STEPS && x <= 1.0; steps++) {
            let place = r + x * size;
            let t = place / flat_part;
            let at = eye.xz + place * along;
            let water = look(cell, eye, along, x, t, &drift, 3);
            let gap = side * (eye.y + t * ray.y - grid.level - water.height);
            let close = clamp(0.1 * sea.pixel * t, 0.0005, 0.01);
            if gap < -close && x > before && halvings < 14 {
                under = x;
                x = 0.5 * (before + under);
                halvings += 1;
                continue;
            }
            if gap > close && steps + 1 < MOST_CHOP_STEPS {
                if x >= 1.0 {
                    break;
                }
                before = x;
                if under <= 1.0 && halvings < 14 {
                    x = 0.5 * (before + under);
                    halvings += 1;
                } else {
                    let least = 0.7 * sqrt(sea.pixel * t);
                    // Always with a look at the end, because the next piece begins there.
                    x = min(x + max(max(gap / (sea.steep_shape - climb), least), 0.005) / size, 1.0);
                }
                continue;
            }
            hit.found = true;
            hit.world = vec3(at.x, grid.level + water.height, at.y);
            hit.slope = water.slope;
            hit.ring = ring;
            hit.between = x;
            hit.turn = turn;
            hit.rest = at - water.moved - drift;
            break;
        }
        if !hit.found {
            continue;
        }
        let place = r + x * size;
        // Beside a hull, water has to be right to 5 cm at any distance. The flatter the ray, the further away the
        // exact water can be.
        let t = place / flat_part;
        let further = exact_within(hit, ray, side, t);
        if place > 100.0 && near_a_hull(hit.world, 6.0 + further) {
            let exact = exact_water(eye, ray, side, vec2(t - further, t + 2.0 * further), hit.world.xz - hit.rest);
            if exact.found {
                hit.world = exact.world;
                hit.rest = exact.rest;
                hit.slope = exact.slope;
            } else if exact_steps < MOST_EXACT_STEPS {
                // The ray only just clears this crest.
                hit.found = false;
                passed = place + 2.0 * further * flat_part;
                continue;
            }
        }
        return hit;
    }
    return hit;
}

/// Where a curve that starts at `a` first reaches 0 from below, or 2 if it doesn't before 1.
@if(GRID)
fn first_rise(a: f32, da: f32, b: f32, db: f32) -> f32 {
    if a >= 0.0 {
        return 0.0;
    }
    // It can turn around twice. Between the turns it only rises or only falls.
    let rise = b - a;
    let bow = 3.0 * (da + db - 2.0 * rise);
    let sag = 3.0 * rise - 2.0 * da - db;
    var turns = vec2(1.0);
    let inside = sag * sag - bow * da;
    if inside > 0.0 {
        let q = -(sag + select(-1.0, 1.0, sag >= 0.0) * sqrt(inside));
        let one = select(1.0, q / bow, abs(bow) > 1e-12);
        let other = select(1.0, da / q, abs(q) > 1e-12);
        turns = clamp(vec2(min(one, other), max(one, other)), vec2(0.0), vec2(1.0));
    }
    var low = 0.0;
    var high = 2.0;
    if curve(a, da, b, db, turns.x).x >= 0.0 {
        high = turns.x;
    } else if curve(a, da, b, db, turns.y).x >= 0.0 {
        low = turns.x;
        high = turns.y;
    } else if b >= 0.0 {
        low = turns.y;
        high = 1.0;
    } else {
        return 2.0;
    }
    for (var i = 0; i < 14; i++) {
        let middle = 0.5 * (low + high);
        if curve(a, da, b, db, middle).x >= 0.0 {
            high = middle;
        } else {
            low = middle;
        }
    }
    return high;
}

/// Whether a hull's box is within `reach` metres.
@if(GRID)
fn near_a_hull(world: vec3<f32>, reach: f32) -> bool {
    for (var i = 0u; i < sea.hull_count; i++) {
        let p = (sea.hulls[i].ship_from_render * vec4(world, 1.0)).xyz;
        let off = max(max(sea.hulls[i].low.xz - p.xz, p.xz - sea.hulls[i].high.xz), vec2(0.0));
        if dot(off, off) < reach * reach {
            return true;
        }
    }
    return false;
}

/// As `real_water`, with chop. `drift` is how far the chop carries this water sideways.
@if((TRACED || CORNERS) && GRID)
fn whole_water(at: vec2<f32>, sideways: ptr<function, vec2<f32>>, drift: ptr<function, vec2<f32>>, t: f32) -> vec3<f32> {
    var water = real_water(at - *drift, sideways, 2);
    var chop = chop_at(at - *drift - *sideways, t);
    for (var round = 0; round < 2; round++) {
        *drift = chop.yz;
        water = real_water(at - *drift, sideways, 2);
        chop = chop_at(at - *drift - *sideways, t);
    }
    water.x += chop.x;
    return water;
}

/// How often a ray may look at the exact waves, all crests that it only just clears together. One that needs more ends
/// at the water between the points, so that no pixel can hold the graphics card up for long.
@if(TRACED && GRID)
const MOST_EXACT_STEPS: i32 = 400;

@if(TRACED && GRID)
var<private> exact_steps: i32 = 0;

/// Follows a ray along a short `stretch` to the exact waves. Too slow for every pixel.
@if(TRACED && GRID)
fn exact_water(eye: vec3<f32>, ray: vec3<f32>, side: f32, stretch: vec2<f32>, moved: vec2<f32>) -> Hit {
    var hit = Hit(false, side > 0.0, eye, eye.xz, vec2(0.0), 0u, 0.0, 0.0);
    var sideways = moved;
    var drift = vec2(0.0);
    var t = max(stretch.x, 0.0);
    var before = t;
    for (var i = 0; exact_steps < MOST_EXACT_STEPS; i++) {
        exact_steps += 1;
        var water = whole_water(eye.xz + t * ray.xz, &sideways, &drift, t);
        var gap = side * (eye.y + t * ray.y - sea.level - water.x);
        if gap < -0.01 && i > 0 {
            // One step too far. Halves the way back.
            var under = t;
            for (var half = 0; half < 16 && abs(gap) > 0.01; half++) {
                t = 0.5 * (before + under);
                water = whole_water(eye.xz + t * ray.xz, &sideways, &drift, t);
                gap = side * (eye.y + t * ray.y - sea.level - water.x);
                if gap > 0.0 {
                    before = t;
                } else {
                    under = t;
                }
            }
            gap = 0.0;
        }
        if gap <= 0.01 {
            let at = eye.xz + t * ray.xz;
            hit.found = true;
            hit.world = eye + t * ray;
            hit.rest = at - drift - sideways;
            hit.slope = water.yz;
            return hit;
        }
        if t >= stretch.y {
            break;
        }
        // The surface can't reach the ray before this.
        before = t;
        t = min(t + max(gap / (sea.steep_shape * length(ray.xz) - side * ray.y), 0.02), stretch.y);
    }
    return hit;
}

@if(GRID)
struct Mixed {
    moved: vec2<f32>,
    slope: vec2<f32>,
    hidden: f32,
    crest: f32,
}

@if(GRID)
fn mixed_pair(share: vec4<f32>, one: u32, two: u32, three: u32, four: u32) -> vec2<f32> {
    return share.x * unpack2x16float(one) + share.y * unpack2x16float(two) + share.z * unpack2x16float(three)
        + share.w * unpack2x16float(four);
}

/// What is mixed evenly between the four points around a hit.
@if(GRID)
fn mix_points(hit: Hit) -> Mixed {
    let near = ring_water(hit.ring, hit.turn);
    let far = ring_water(hit.ring + 1u, hit.turn);
    let share = vec4((1.0 - hit.between) * vec2(1.0 - near.between, near.between), hit.between * vec2(1.0 - far.between, far.between));
    // One after another, not looked up in a list: a graphics card can put aside slow memory for that.
    let one = points[near.a];
    let two = points[near.b];
    let three = points[far.a];
    let four = points[far.b];
    var out = Mixed(vec2(0.0), vec2(0.0), 0.0, 0.0);
    out.moved = mixed_pair(share, one.moved, two.moved, three.moved, four.moved);
    out.slope = mixed_pair(share, one.slope, two.slope, three.slope, four.slope);
    let looks = mixed_pair(share, one.looks, two.looks, three.looks, four.looks);
    out.hidden = looks.x;
    out.crest = looks.y;
    return out;
}

/// How fast the water at a hit moves, in m/s.
@if(PREPASS_PIPELINE && GRID)
fn water_motion(hit: Hit) -> vec3<f32> {
    let near = ring_water(hit.ring, hit.turn);
    let far = ring_water(hit.ring + 1u, hit.turn);
    let start = mix(motion_of(near.a), motion_of(near.b), near.between);
    let long = mix(start, mix(motion_of(far.a), motion_of(far.b), far.between), hit.between);
    let chop = chop_curves(hit.rest, distance(hit.world, grid.eye), 2u);
    return long + chop.yxz;
}

@if(PREPASS_PIPELINE && GRID)
fn motion_of(point: u32) -> vec3<f32> {
    let motion = motions[point];
    return vec3(unpack2x16float(motion.z), unpack2x16float(motion.w).x);
}

/// The slope a pixel sees. The points have it already averaged over a pixel, but mixing evenly between them loses
/// some of the shortest waves. Close by, where a pixel is small, the exact shape brings them back.
@if(GRID)
fn seen_slope(hit: Hit, mixed: Mixed, eye: vec3<f32>, dx: vec2<f32>, dy: vec2<f32>) -> vec2<f32> {
    let near = ring_water(hit.ring, hit.turn);
    let far = ring_water(hit.ring + 1u, hit.turn);
    let start = mix(points[near.a].height.yz, points[near.b].height.yz, near.between);
    let end = mix(points[far.a].height.yz, points[far.b].height.yz, far.between);
    let r = max(ring_radius(hit.ring), 0.01);
    let even = mix(start * vec2(1.0, 1.0 / r), end * vec2(1.0, 1.0 / ring_radius(hit.ring + 1u)), hit.between);
    let along = normalize(hit.world.xz - eye.xz + vec2(1e-6, 0.0));
    let lost = hit.slope - along * even.x - vec2(-along.y, along.x) * even.y;
    // For a wave of 10 m, as in `seen_share`.
    return mixed.slope + lost * exp(-0.7 * 0.4 * (dot(dx, dx) + dot(dy, dy)));
}

/// How far one pixel reaches over water that slopes like this, along x and z. `turn` is how much the ray
/// turns from one pixel to the next.
@if(TRACED || FROM_DEPTH)
fn reach(hit: Hit, eye: vec3<f32>, ray: vec3<f32>, turn: vec3<f32>) -> vec2<f32> {
    let normal = normalize(vec3(-hit.slope.x, 1.0, -hit.slope.y));
    // Only so that it never divides by zero: far out the eye looks along the water at a hundredth and less.
    let facing_us = min(dot(normal, ray), -0.0005);
    let t = distance(hit.world, eye);
    return t * (turn - ray * dot(normal, turn) / facing_us).xz;
}

/// Its own depth, because the ball around the eye says nothing about where the water is.
@if(TRACED)
fn traced_depth(world: vec3<f32>) -> f32 {
    let clip = position_world_to_clip(world);
    // Water right at the eye would divide by zero.
    return clip.z / max(clip.w, clip.z);
}

// ---------------------------------------------------------------- Ships

struct Ships {
    inside: bool,
    /// Metres to the nearest hull, 1000 when none is near.
    distance: f32,
}

fn check_ships(world: vec3<f32>) -> Ships {
    var result = Ships(false, 1000.0);
    @if(!SEA_NO_HULLS)
    for (var i = 0u; i < sea.hull_count; i++) {
        let p = (sea.hulls[i].ship_from_render * vec4(world, 1.0)).xyz;
        // The prepass leaves out what is inside a ship.
        @if(!FROM_DEPTH || PREPASS_PIPELINE)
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
    /// How steeply long waves rise the way the wind blows, in standard deviations: more than 0 behind a crest, where it
    /// has just passed.
    behind: f32,
    /// How much of the sky ripples leave free here: less than 1 between them, more on their tops, 1 on average.
    open: f32,
    /// The slope of the ripples alone.
    chop: vec2<f32>,
    /// Slope variance of the shortest ripples, which nobody ever sees one by one.
    rough: f32,
}

/// Metres per second of wind that begin to raise ripples, and that raise all of them. In a light wind the lulls are
/// below that, and the water there lies like glass between ruffled patches.
const LULL: vec2<f32> = vec2(1.4, 2.6);

/// How strong the finest ripples are, and up to which size of a pixel in metres they are worked out.
const FINEST: f32 = 0.6;
const FINEST_ENDS: f32 = 0.03;

/// How much darker the sides of small waves are that face the eye, and how much paler the others. A side mirrors little
/// of what it faces and hides the bright sky low behind it, so this is what draws small waves under an even grey sky.
const FACES: f32 = 4.0;

/// How much more sky far water mirrors than its slopes alone say. Seen from a ship it is paler than the water below her.
const FAR_LIGHT: f32 = 1.8;

/// Waves less steep than this hide less of the sky from each other. A breeze's are a little steeper. A calm's swell
/// tilts by a degree and hides nothing: measured against its own steepness, it lay on the horizon in black and white bars.
const HIDES: f32 = 0.25;

/// Share of the measured threshold at which crests turn white. Below 1 there are more white caps than were counted at
/// sea, mostly in a breeze: a gale has plenty already.
const CAPS: f32 = 0.93;

/// The lowest threshold far away, in standard deviations. A gale's own is lower, and there the thin foam between caps
/// joined them into flat bands.
const FAR_CAPS: f32 = 1.6;

/// Tint of murky northern water.
const SLATE: vec3<f32> = vec3(0.93, 0.96, 0.985);

/// `dx` and `dy` are how far one pixel reaches over the water, `away` how far it is from the eye. `start` holds what
/// is already known of the real waves.
fn surface(rest: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>, away: f32, start: Surface) -> Surface {
    // Gusts make some patches rougher than others.
    @if(SEA_NO_NOISE)
    let gusts = 1.0;
    @if(!SEA_NO_NOISE)
    let gusts = 0.4 + 1.2 * mix(noise(rest, 1.0 / 32.0), noise(rest, 1.0 / 128.0), 0.5);
    // The simulation has only a few waves. Close by they must be seen as they are, but toward the
    // horizon they line up in rows, so there the light comes from many made-up waves instead.
    // A wind makes enough waves by itself.
    let windy = sea.windy != 0u;
    let far = select(smoothstep(60.0, 350.0, away), 0.0, windy);
    let real_share = 1.0 - 0.75 * far;
    var out = start;
    var squeeze = vec3(0.0);
    var steepest = 0.0;
    var crest = start.crest;

    @if(!GRID)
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
        out.behind = 3.5 * dot(out.slope, FOAM_LONG * sea.foam_grid.zw) / max(sea.steepest, 1e-3);
        var ripples = vec2(0.0);
        var bunched = 0.0;
        var long = 0.0;
        let raised = smoothstep(LULL.x, LULL.y, gusts * sea.wind);
        out.rough *= max(raised * raised, 0.02);
        for (var i = 0u; i < 4u; i++) {
            var ripple = tile(i, rest, dx, dy);
            // Measured spectra leave the shortest ripples too faint to be seen crisply on a screen.
            if i == 2u {
                ripple *= vec4(1.3, 1.3, 1.69, 1.3);
            }
            if i == 3u {
                ripple *= vec4(1.5, 1.5, 2.25, 1.5);
            }
            // The chop came from further off, so it runs on through a lull.
            if i > 1u {
                ripple *= vec4(raised, raised, raised * raised, raised);
            }
            if i == 0u {
                long = gusts * ripple.w;
            }
            ripples += gusts * ripple.xy;
            bunched += gusts * ripple.w;
            let lost = max(ripple.z - dot(ripple.xy, ripple.xy), 0.0);
            out.hidden += gusts * gusts * lost;
            if i < 2u {
                out.bunched += ripple.w / sea.bunching;
                out.unseen += lost / (sea.bunching * sea.bunching);
            }
        }
        @if(!SEA_NO_FINEST) {
            let near = 1.0 - smoothstep(0.4 * FINEST_ENDS, FINEST_ENDS, sqrt(length(dx) * length(dy)));
            if sea.windy == 2u && near > 0.0 {
                let fine = FINEST * near * raised * gusts * finest(rest, dx, dy);
                ripples += fine.xy;
                bunched += fine.w;
                // What is seen one by one no longer blurs the rest.
                out.hidden -= 0.5 * near * out.rough;
            }
        }
        // Water bunches up at crests, which makes them sharp and troughs flat. This is exact for waves that
        // all run one way.
        out.chop = ripples / max(1.0 - bunched, 0.35);
        out.slope += out.chop;
        // Far away the ripples between which it is dark can't be seen one by one. There whole waves do it: their tops see
        // the open sky, their hollows less. `coarse` is how much of that a pixel holds.
        let coarse = smoothstep(0.02, 0.3, sqrt(length(dx) * length(dy)));
        let wave = 1.6 * long + 1.4 * crest / max(sea.steepest, HIDES);
        let far_light = mix(1.0, FAR_LIGHT, saturate(sea.steepest / HIDES));
        out.open = clamp(mix(0.9, far_light, coarse) + coarse * wave, 0.3, mix(1.1, 2.8, coarse));
    }
    out.crest = clamp(crest / max(select(steepest, sea.steepest, windy), 1e-6), -1.0, 1.0);
    return out;
}

/// How rough the wind makes the sea: 0.2 in a calm, 1 from about 10 m/s on. Then waves hide the sky from each other.
fn rough_share() -> f32 {
    return min(sea.roughness / 0.011, 1.0);
}

/// Average slope of the ripples in one pixel, and of its square. `ripples.rs` lays the tiles out.
fn tile(i: u32, rest: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> vec4<f32> {
    @if(SEA_NO_RIPPLES) {
        return vec4(0.0);
    }
    let t = sea.tiles[i];
    let turn = mat2x2(vec2(t.w, -t.z), vec2(t.z, t.w));
    let at = turn * rest + t.xy;
    switch i {
        case 0u: { return textureSampleGrad(ripples_0, ripple_sampler, at, turn * dx, turn * dy); }
        case 1u: { return textureSampleGrad(ripples_1, ripple_sampler, at, turn * dx, turn * dy); }
        case 3u: { return textureSampleGrad(ripples_3, ripple_sampler, at, turn * dx, turn * dy); }
        case 4u: { return textureSampleGrad(streaks, ripple_sampler, at, turn * dx, turn * dy); }
        default: { return textureSampleGrad(ripples_2, ripple_sampler, at, turn * dx, turn * dy); }
    }
}

/// The shortest ripples, of 2 to 9 cm: the last tile again, five times as small and turned. Whole numbers, so that it
/// still fits together where the tile repeats.
fn finest(rest: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> vec4<f32> {
    let t = sea.tiles[3];
    let turn = mat2x2(vec2(t.w, -t.z), vec2(t.z, t.w));
    let again = mat2x2(vec2(4.0, -3.0), vec2(3.0, 4.0));
    let ripple = textureSampleGrad(ripples_3, ripple_sampler, again * (turn * rest + t.xy), again * turn * dx, again * turn * dy);
    return vec4(transpose(again) * ripple.xy / 5.0, ripple.zw);
}

/// How much of a wave is left after averaging it over one pixel. Picking a single point instead would
/// make distant water flicker.
fn seen_share(w: Wave, dx: vec2<f32>, dy: vec2<f32>) -> f32 {
    return left_of(w.k * w.direction, dx, dy);
}

/// The same for waves of which `turn` radians pass per metre.
fn left_of(turn: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> f32 {
    let step = vec2(dot(turn, dx), dot(turn, dy));
    return exp(-0.7 * dot(step, step));
}

/// See `noise_at`.
fn noise(rest: vec2<f32>, scale: f32) -> f32 {
    return noise_at(rest + sea.noise_origin, scale);
}

/// How much a crest breaks here, from 0 to 1.
fn breaks(rest: vec2<f32>, crest: f32) -> f32 {
    // Of a wind's sea this knows only the long waves, so it is for spray. `fragment` decides about foam.
    if sea.windy != 0u {
        return smoothstep(0.0, 0.8, 3.5 * crest - sea.whitecaps);
    }
    let patches = noise(rest, 1.0 / 128.0) * 0.4 + noise(rest, 1.0 / 32.0) * 0.4 + noise(rest, 1.0 / 8.0) * 0.2;
    return smoothstep(1.02, 1.4, 0.45 * crest + 1.35 * patches) * sea.whitecaps;
}

/// Thick foam sends back about three quarters of the light. Thin foam lets most of the water through.
fn foam_color(thick: f32) -> vec3<f32> {
    return mix(vec3(0.36, 0.45, 0.48), vec3(0.70, 0.77, 0.83), thick);
}

struct Foam {
    /// How much of this pixel is foam, from 0 to 1.
    cover: f32,
    /// 0 at the edge of a strand, 1 where foam is thickest.
    thick: f32,
    /// Of the foam's top, on that of the water.
    slope: vec2<f32>,
    /// How high its lumps stand here, from 0 to 1. Less light gets down between them.
    lump: f32,
}

/// Length of the pattern that a wind draws out, `LONG` in `foam_grid`.
const FOAM_LONG: f32 = 20.0;
const LACE_TILE: f32 = 2.0;
const WIDE_LACE_TILE: f32 = 4.096;

/// Foam where `amount` of the water is covered: thin strands around holes at first, then ever smaller holes. In the
/// pattern each spot knows from how much foam on it is white. So the share is right however small the pattern gets.
/// `old` is the same for what is left of foam long after: thin grey threads along the wind.
fn foam(rest: vec2<f32>, amount: f32, old: f32, dx: vec2<f32>, dy: vec2<f32>) -> Foam {
    if max(amount, old) <= 0.003 {
        return Foam(0.0, 0.0, vec2(0.0), 0.0);
    }
    let drift = vec2(noise(rest, 0.5), noise(rest + 37.0, 0.5)) * 0.5 + vec2(0.13, 0.07) * sea.time;
    let at = rest + drift + sea.noise_origin;
    // Also larger and turned, so that no one sees the pattern repeat. A wind draws this one out into streaks.
    let grid = mat2x2(sea.foam_grid.xz, sea.foam_grid.yw);
    let wide = textureSampleGrad(lace, ripple_sampler, grid * at, grid * dx, grid * dy);
    // Holes too small to see from here would blur to grey. From there on they are larger, as in foam that has drifted.
    let coarse = smoothstep(0.010, 0.018, sqrt(length(dx) * length(dy)));
    var near = vec4(0.0);
    if coarse < 1.0 {
        near = (1.0 - coarse) * textureSampleGrad(lace, ripple_sampler, at / LACE_TILE, dx / LACE_TILE, dy / LACE_TILE);
    }
    if coarse > 0.0 {
        near += coarse * textureSampleGrad(lace, ripple_sampler, at.yx / WIDE_LACE_TILE, dx.yx / WIDE_LACE_TILE, dy.yx / WIDE_LACE_TILE).xywz
            * vec4(1.0, 1.0, 0.5, 0.5);
    }
    // Threads of the long pattern, frayed by the small one. Water shows through all of them.
    let blur = 0.36 * max(wide.y - wide.x * wide.x, 0.0) + 0.16 * max(near.y - near.x * near.x, 0.0);
    let threads = 0.1 + 1.3 * sqrt(blur);
    let grey = 0.34 * smoothstep(-threads, threads, 0.6 * wide.x + 0.4 * near.x - (0.95 - 0.8 * old)) * smoothstep(0.0, 0.1, old);
    if amount <= 0.003 {
        return Foam(grey, 0.0, vec2(0.0), 0.0);
    }
    // It never closes quite.
    let much = 0.94 * saturate(amount);
    let local = saturate(much + 3.6 * much * (1.0 - much) * (wide.x - 0.5));
    // Where a pixel holds many strands, how many of them are white.
    let soft = 0.12 + 1.3 * sqrt(max(near.y - near.x * near.x, 0.0));
    let over = near.x - (1.0 - local);
    // Fine bubbles drift off the strands, a thin veil that water shows through.
    let veil = 0.2 * smoothstep(-0.55, 0.1, over);
    let cover = max(smoothstep(-soft, soft, over), veil) * smoothstep(0.0, 0.05, local);
    let thick = saturate(0.1 + over / 0.7) * (0.6 + 0.4 * wide.x);
    return Foam(max(cover, grey), thick * smoothstep(0.0, 0.2, cover), 2.0 * near.zw * cover, 0.4 * near.x + 0.6 * wide.x);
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

/// How much of the light water mirrors, seen at this cosine, when ripples too small to see tilt it by `variance`
/// along one direction (Bruneton, Neyret and Holzschuch 2010).
fn water_mirrors(cosine: f32, variance: f32) -> f32 {
    let deviation = sqrt(variance);
    return 0.02 + 0.98 * pow(1.0 - saturate(cosine), 5.0 * exp(-2.69 * deviation)) / (1.0 + 22.7 * pow(deviation, 1.5));
}

/// How much more of the sun ripples mirror here than Bevy's curve says. Real slopes follow a bell curve. Bevy's has long
/// tails, in which a low sun paints water brown that is nowhere near its glitter. Then how densely slopes that mirror the
/// sun lie. Bevy is `shown` a surface that leans to the eye, see `unseen_tilt`, and `normal` is without that.
fn glint_shape(
    rest: vec2<f32>,
    dx: vec2<f32>,
    dy: vec2<f32>,
    shown: vec3<f32>,
    normal: vec3<f32>,
    to_eye: vec3<f32>,
    roughness: f32,
) -> vec2<f32> {
    if lights.n_directional_lights == 0u {
        return vec2(1.0, 0.0);
    }
    let between = normalize(to_eye + lights.directional_lights[0].direction_to_light);
    let up = max(dot(normal, between), 0.03);
    let spread = max(pow(roughness, 4.0), 1e-6);
    // The slope that would mirror it, squared, in parts of the usual one.
    let steep = (1.0 / (up * up) - 1.0) / spread;
    let up_shown = max(dot(shown, between), 0.03);
    let steep_shown = (1.0 / (up_shown * up_shown) - 1.0) / spread;
    let bevys = (1.0 + steep_shown) * (1.0 + steep_shown);
    @if(!SEA_NO_GLINTS)
    if sea.windy == 2u && steep < GLINTS_END {
        // Part of what a pixel can't show leans one way in it and another way in the next, so the sun breaks into points.
        // The more water a pixel holds, the more ripples in it lean every way and only widen the path, and so do the few
        // that still mirror the sun far beside it: single dots there would look like dust.
        let holds = sqrt(length(dx) * length(dy));
        let alike = mix(GLINTS_FAR, GLINTS, 1.0 / (1.0 + holds / HOLDS_MANY)) * (1.0 - smoothstep(0.1 * GLINTS_END, GLINTS_END, steep));
        let lean = sqrt(0.5 * alike * spread) * small_leans(rest, dx, dy);
        let leaning = normalize(normal - vec3(lean.x, 0.0, lean.y));
        let there = max(dot(leaning, between), 0.03);
        let shape = exp((1.0 - 1.0 / (there * there)) / ((1.0 - alike) * spread)) / (1.0 - alike);
        return vec2(clamp(shape * bevys, 0.02, 16.0), shape / (3.14159 * spread));
    }
    return vec2(max(exp(-steep) * bevys, 0.02), exp(-steep) / (3.14159 * spread));
}

/// The first number of `glint_shape` for water near the eye that is no sea, with no single points in it.
fn smooth_glint(normal: vec3<f32>, to_eye: vec3<f32>, roughness: f32) -> f32 {
    if lights.n_directional_lights == 0u {
        return 1.0;
    }
    let half_way = saturate(dot(normal, normalize(to_eye + lights.directional_lights[0].direction_to_light)));
    let up = max(half_way * half_way, 0.001);
    let steep = (1.0 - up) / (up * max(pow(roughness, 4.0), 1e-6));
    return max(exp(-steep) * (1.0 + steep) * (1.0 + steep), 0.02);
}

/// The sun on far water. Ripples there hide those of their sides that lean away from the eye, so the surface seen leans
/// towards it and away from a low sun, and Bevy lights nothing that does. But some sides mirror the sun all the same.
@if(!SEA_NO_GLINTS)
fn far_glitter(in: Varyings, normal: vec3<f32>, to_eye: vec3<f32>, density: f32) -> vec3<f32> {
    if lights.n_directional_lights == 0u {
        return vec3(0.0);
    }
    let sun = lights.directional_lights[0];
    let missing = 1.0 - smoothstep(0.0, 0.15, dot(normal, sun.direction_to_light));
    if missing * density < 1e-3 {
        return vec3(0.0);
    }
    let mirrored = 0.02 + 0.98 * pow(1.0 - saturate(dot(normalize(to_eye + sun.direction_to_light), to_eye)), 5.0);
    let depth = (view.view_from_world * vec4(in.world, 1.0)).z;
    let lit = fetch_directional_shadow(0u, vec4(in.world, 1.0), vec3(0.0, 1.0, 0.0), depth, in.position.xy);
    return sun.color.rgb * view.exposure * lit * missing * FAR_GLITTER * density * mirrored;
}

/// How much brighter than its density says, chosen to go on from where Bevy's light ends.
const FAR_GLITTER: f32 = 0.15;

/// Share of the ripples too small to see that lean alike across a pixel, when it shows a speck of water and when it shows
/// a lot. Half way between them it is `HOLDS_MANY` metres wide.
const GLINTS: f32 = 0.85;
const GLINTS_FAR: f32 = 0.12;
const HOLDS_MANY: f32 = 0.15;
/// How far from the middle of the sun's path there are points, in squared slopes.
const GLINTS_END: f32 = 3.0;
/// Size of a glint in pixels.
const GLINT: f32 = 2.2;

/// How the smallest waves in a pixel lean, 1 on average. It is the pattern of the short ripples, drawn as large as a pixel
/// however far away that is. Sizes go in steps of two, which fade into each other.
@if(!SEA_NO_GLINTS)
fn small_leans(rest: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> vec2<f32> {
    let t = sea.tiles[3];
    let turn = mat2x2(vec2(t.w, -t.z), vec2(t.z, t.w));
    let at = turn * rest + t.xy;
    let points = f32(textureDimensions(ripples_3).x);
    let across = min(length(turn * dx), length(turn * dy)) * points * GLINT / SHORTEST;
    let size = log2(max(across, 1e-6));
    let one = exp2(-floor(size));
    let part = fract(size);
    let a = textureSampleLevel(ripples_3, ripple_sampler, one * at, 0.0).xy;
    let b = textureSampleLevel(ripples_3, ripple_sampler, 0.5 * one * at + vec2(0.37, 0.71), 0.0).xy;
    let usual = textureSampleLevel(ripples_3, ripple_sampler, at, 20.0).z;
    return mix(a, b, part) / sqrt(max(0.5 * usual * (part * part + (1.0 - part) * (1.0 - part)), 1e-9));
}
/// Points of that pattern from one short ripple to the next.
const SHORTEST: f32 = 6.0;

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
    /// See `Bed`.
    coast: vec2<f32>,
    /// 0 where the simulation's waves are drawn, 1 where only the shore's own are.
    share: f32,
}

fn floor_node(at: vec2<u32>) -> Bed {
    return unpacked(interiors[sea.shore.first + at.y * sea.shore.size.x + at.x]);
}

fn floor_at(place: vec2<f32>) -> Floor {
    let at = (place - sea.shore.low) * sea.shore.nodes_per_metre;
    if sea.shore.size.x == 0u || any(at < vec2(0.0)) || any(at >= vec2<f32>(sea.shore.size - 1u)) {
        return Floor(-1000.0, 0.0, vec2(0.0), vec2(0.0), 0.0);
    }
    let node = vec2<u32>(at);
    let f = fract(at);
    let bed = between(
        between(floor_node(node), floor_node(node + vec2(1u, 0u)), f.x),
        between(floor_node(node + vec2(0u, 1u)), floor_node(node + vec2(1u, 1u)), f.x),
        f.y,
    );
    // Beside a floating hull the picture stays with the simulation.
    let clear = 1.0 - smoothstep(-8.0, 3.0, inside_patches(place));
    let share = (1.0 - smoothstep(sea.shore.parts.y, sea.shore.parts.x, -bed.height)) * clear;
    return Floor(bed.height + sea.level, bed.time, bed.way, bed.coast, share);
}

struct Swash {
    /// Above the sea's middle level. On dry ground it lies below the ground.
    height: f32,
    /// 0 just behind a crest, 1 just ahead of the next.
    since: f32,
    /// 0 to 1, how far the waves here have fallen over.
    broken: f32,
    /// How many metres towards the beach the wave has moved the water.
    carried: f32,
    /// Which wave is ahead of its crest here, or which one has just passed.
    number: f32,
}

/// The larger of the two, without a crease where they meet.
fn smooth_max(a: f32, b: f32, round: f32) -> f32 {
    let near = max(round - abs(a - b), 0.0) / round;
    return max(a, b) + 0.25 * near * near * round;
}

/// A wave where the water has some depth.
struct Stand {
    /// From trough to crest.
    high: f32,
    /// Above 1 it is too tall for the water, and falls over.
    tall: f32,
    /// How much of the time between two waves its front takes.
    front: f32,
}

fn standing(offshore: f32, depth: f32) -> Stand {
    // Waves pile the water up against the beach a little.
    let wet = max(depth, 0.0) + 0.15 * offshore;
    // Green's law: they grow as they slow down, until they stand too tall for the water and fall over. What is
    // left then is never much more than half as high as the water is deep, so it is gone at the beach.
    let grown = offshore * clamp(pow(4.0 / max(wet, 0.3), 0.25), 0.8, 1.5);
    let tall = grown / max(0.9 * wet, 0.01);
    let high = min(grown, wet * mix(0.9, 0.55, smoothstep(1.2, 2.0, tall)));
    // The front gets ever steeper.
    return Stand(high, tall, mix(0.42, 0.16, smoothstep(0.4, 1.1, tall)));
}

/// How high the thin tongue of water stands that wave `number` throws up the beach. Before its wave comes, `part` is
/// below zero.
fn tongue_at(place: vec2<f32>, number: f32, part: f32, usual: f32, depth: f32) -> f32 {
    let up = max(usual * climb_of(place + sea.noise_origin, number), 0.01);
    let left = min(climbed(part) + depth / up, 1.5);
    // Blunt on its way up, and drawn out thin on its way back.
    let thick = select(left, 0.24 * pow(max(left, 0.0), mix(0.6, 1.7, smoothstep(0.1, 0.7, part))), left > 0.0);
    return up * thick - depth;
}

/// The shore's own waves. Their crests lie where a wave takes equally long to the beach.
fn swash(place: vec2<f32>, ground: Floor, ago: f32) -> Swash {
    // Below zero on land.
    let depth = sea.level - ground.height;
    let ahead = early(place + sea.noise_origin);
    // 256 more, because a moment ago can lie before the count began again.
    let turns = 256.0 + sea.shore.turns + sea.shore.rate * (ground.time - ago) + ahead.y;
    let number = floor(turns);
    let part = turns - number;
    let one = size_of(place + sea.noise_origin, number);
    let next = size_of(place + sea.noise_origin, number + 1.0);
    let size = mix(one, next, smoothstep(0.3, 0.7, part));
    let offshore = sea.shore.height * size * faces(ground.way, sea.shore.travel);
    let stand = standing(offshore, depth);
    let broken = smoothstep(1.05, 1.5, stand.tall) * smoothstep(0.02, 0.1, sea.shore.height);
    let front = stand.front;
    let bent = select(0.5 * part / (1.0 - front), 0.5 + 0.5 * (part - 1.0 + front) / front, part > 1.0 - front);
    let shape = pow(max(0.5 + 0.5 * cos(TAU * bent), 0.0), mix(1.2, 2.2, broken));
    let wave = stand.high * (shape - 0.3);

    // The beach throws the broken wave's water up as a thin tongue.
    let usual = sea.shore.run_up * faces(ground.coast, sea.shore.travel);
    let most = max(usual, 0.01);
    var height = wave;
    // No tongue stands higher than 0.8 times `most` above still water: `climb_of` stays below 1.67 and `thick` below 0.48.
    // Where even that is too low for `smooth_max` to notice, none is worked out.
    @if(SEA_SWASH_AGAIN)
    let reaches = true;
    @if(!SEA_SWASH_AGAIN)
    let reaches = 0.8 * most - depth > wave - 0.3 * most;
    if reaches {
        var tongue = tongue_at(place, number, part, usual, depth);
        // Where the next one starts, the last one is still running back: without it the water would jump there.
        if part > 0.7 {
            tongue = max(tongue, tongue_at(place, number + 1.0, part - 1.0, usual, depth));
        } else if part < 0.3 {
            tongue = max(tongue, tongue_at(place, number - 1.0, part + 1.0, usual, depth));
        }
        height = smooth_max(wave, tongue, 0.3 * most);
    }
    // The whole tongue slides as one, by the time at the water's edge, and without the smaller bends of the crest: they
    // would tear its foam into streaks.
    let edge = 256.0 + sea.shore.turns - sea.shore.rate * ago + ahead.x + 0.23;
    let slid = usual * max(climbed(fract(edge)), 0.0) * (1.0 - smoothstep(0.0, 7.0 * max(usual, 0.01), depth));
    return Swash(height, part, broken, 7.0 * slid, number + step(0.45, part));
}

/// How much the shore's own wave rises towards x and z, and then the ground. `here` is the wave at `rest`.
fn slopes_at(rest: vec2<f32>, ground: Floor, here: Swash, step: f32) -> vec4<f32> {
    let ground_east = floor_at(rest + vec2(step, 0.0));
    let ground_south = floor_at(rest + vec2(0.0, step));
    let east = swash(rest + vec2(step, 0.0), ground_east, 0.0);
    let south = swash(rest + vec2(0.0, step), ground_south, 0.0);
    return vec4(east.height - here.height, south.height - here.height, ground_east.height - ground.height,
        ground_south.height - ground.height) / step;
}

/// How far inside the squares of `breaker.rs` a place lies, in metres. Below zero outside.
fn inside_squares(rest: vec2<f32>) -> f32 {
    let near = sea.shore.curls - distance(rest, sea.eye.xz);
    if near <= 0.0 {
        return near;
    }
    let depth = sea.level - floor_at(rest).height;
    // Only where `floor_at` has none of the simulation's waves, and a metre further, so that no triangle reaches into them.
    // Those carry water sideways, so beside a hull the squares and the mesh around them would each end somewhere else, with
    // bare ground between.
    let clear = -9.0 - inside_patches(rest);
    return min(min(near, clear), 4.0 * min(depth + 0.2 * sea.shore.height, sea.shore.parts.y - depth));
}

/// The wave whose front is here, for `topple`.
struct Front {
    /// Metres from its crest towards the beach, and how far the front reaches.
    ahead: f32,
    long: f32,
    high: f32,
    stage: f32,
    /// 0 to 1, how much of the fall to draw.
    strength: f32,
}

fn front_at(place: vec2<f32>, ground: Floor, here: Swash) -> Front {
    let nothing = Front(0.0, 1.0, 1.0, 0.0, 0.0);
    // Where nothing curls the step below would have no width, and be no number on some cards.
    if sea.shore.curls <= 0.0 || ground.share <= 0.0 {
        return nothing;
    }
    let near = smoothstep(0.0, 0.35 * sea.shore.curls, sea.shore.curls - distance(place, sea.eye.xz));
    if near <= 0.0 {
        return nothing;
    }
    // Everything along the front follows its crest. Seconds until that gets here, below zero once it has passed.
    let wait = (here.since - step(0.45, here.since)) / -sea.shore.rate;
    let speed = sqrt(9.81 * max(sea.level - ground.height, 0.15));
    let crest = place - ground.way * wait * speed;
    let below = floor_at(crest);
    let depth = sea.level - below.height;
    let mean = 0.5 * (speed + sqrt(9.81 * max(depth, 0.15)));
    let size = size_of(crest + sea.noise_origin, here.number);
    let stand = standing(sea.shore.height * size * faces(below.way, sea.shore.travel), depth);
    // Seconds since it stood too tall for the water, if the ground rises evenly.
    let ago = below.time * (sqrt(stand.tall) - 1.0);
    let stage = ago / sqrt(2.5 * stand.high / 9.81);
    let long = stand.front / sea.shore.rate * mean;
    let strength = near * below.share * smoothstep(0.2, 0.45, stand.high);
    return Front(wait * mean, long, stand.high, stage, strength);
}

/// A place on a line along the beach, the same all the way up it, and other for every wave.
fn along_beach(place: vec2<f32>, number: f32) -> vec2<f32> {
    return vec2(dot(place + sea.noise_origin, vec2(-sea.shore.travel.y, sea.shore.travel.x)), 37.0 * (number % 64.0));
}

/// How the wave falls over here.
fn falling(place: vec2<f32>, ground: Floor, here: Swash) -> Curl {
    let w = front_at(place, ground, here);
    if w.strength <= 0.0 {
        return NO_CURL;
    }
    let c = topple(w.ahead / w.long, w.long / w.high, w.stage);
    let moved = c.moved + boil(w.ahead / w.long, w.stage, along_beach(place, here.number));
    return Curl(moved * w.high * w.strength, c.lip * w.strength, c.from_edge, c.landed, c.hollow * w.strength, c.clear * w.strength,
        c.heap * w.strength, c.longer * w.high * w.strength, c.stretch * w.strength);
}

/// Moves a corner of a square that is close to it onto the edge of the falling sheet. Cells that lie across that
/// sharp fold would show as saw teeth.
fn onto_lip(rest: vec2<f32>) -> vec2<f32> {
    let ground = floor_at(rest);
    let w = front_at(rest, ground, swash(rest, ground, 0.0));
    if w.strength <= 0.0 || w.stage <= 0.0 {
        return rest;
    }
    let off = LIP * w.long - w.ahead;
    // Of every two corners on either side of the edge at least one must move, or a tooth is left. Half a cell would do
    // if the distance were exact, but it is an estimate.
    let near = 0.65 * SQUARE / SQUARE_CELLS * (abs(ground.way.x) + abs(ground.way.y));
    if abs(off) > near {
        return rest;
    }
    let moved = rest + ground.way * off;
    let below = floor_at(moved);
    let again = front_at(moved, below, swash(moved, below, 0.0));
    return moved + ground.way * clamp(LIP * again.long - again.ahead, -near, near);
}

/// Where the shore's own waves put the water that rests at `rest`.
fn shore_water(rest: vec2<f32>, ground: Floor) -> vec3<f32> {
    let here = swash(rest, ground, 0.0);
    let moved = falling(rest, ground, here).moved;
    return vec3(rest.x, sea.level + here.height + moved.y, rest.y) + vec3(ground.way.x, 0.0, ground.way.y) * moved.x;
}

fn lumps(at: vec2<f32>) -> f32 {
    return noise(at, 1.0) * 0.3 + noise(at, 4.0) * 0.1 + noise(at, 16.0) * 0.025;
}

/// The water that rests at `rest`, with the shore's waves in place of the simulation's where it is shallow.
/// The shore's own waves count as standing still for motion vectors.
fn ashore(world: vec3<f32>, rest: vec2<f32>) -> vec3<f32> {
    let ground = floor_at(rest);
    if ground.share <= 0.0 {
        return world;
    }
    let water = shore_water(rest, ground);
    let above = above_beach(water.y - ground.height);
    return mix(world, water + vec3(0.0, above, 0.0), ground.share);
}

/// How deep the water is, given how far the mesh lies above the ground. Zero or less past the water's edge.
fn depth_ashore(above_ground: f32, ground: Floor, here: Swash) -> f32 {
    let thin = sea.level + here.height - ground.height;
    return mix(above_ground, mix(thin, above_ground, smoothstep(0.1, 0.15, thin)), ground.share);
}

/// How far the mesh lies above water that is `thin` metres deep. Its cells would cut a jagged waterline out of the
/// ground, so near the edge it stays above the ground, and each pixel finds the edge by itself.
fn above_beach(thin: f32) -> f32 {
    return 0.05 * (1.0 - smoothstep(0.0, 0.15, thin));
}

// ---------------------------------------------------------------- Bow wave and wake

struct Wake {
    /// 0 to 1, how much of the water is churned up.
    foam: f32,
    /// 0 to 1, fine bubbles under the surface. They make the water pale.
    milky: f32,
    slope: vec2<f32>,
}

/// What passing ships left here. `hull` is the distance to the nearest hull, `dx` and `dy` how far one pixel reaches.
fn wakes(place: vec2<f32>, hull: f32, dx: vec2<f32>, dy: vec2<f32>) -> Wake {
    var out = Wake(0.0, 0.0, vec2(0.0));
    for (var i = 0u; i < sea.wake_count; i++) {
        // See `sort` in `wake.rs`.
        let at = vec2(dot(place, sea.wakes[i].along), dot(place, sea.wakes[i].across)) - sea.wakes[i].corner;
        if sea.wakes[i].count < 2u || any(at < vec2(0.0)) || any(at >= vec2(32.0, 12.0)) {
            continue;
        }
        let cell = u32(at.y) * 32u + u32(at.x);
        let pieces = (sea.wakes[i].cells[cell / 8u][cell / 2u % 4u] >> (16u * (cell % 2u))) & 0xffffu;
        if pieces == 0u {
            continue;
        }
        let first = pieces & 0xffu;
        let one = wake(i, first, first + (pieces >> 8u), place, hull, dx, dy);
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

/// Looks at the pieces of the path from `first` up to `end`.
fn wake(i: u32, first_piece: u32, end: u32, place: vec2<f32>, hull: f32, dx: vec2<f32>, dy: vec2<f32>) -> Wake {
    let half_length = sea.wakes[i].half_length;
    let beam = sea.wakes[i].half_beam;
    // The nearest point on the ship's path: metres behind her middle, metres to the side, when, how fast.
    var nearest = 1e9;
    var behind = 0.0;
    var side = 0.0;
    var ago = 0.0;
    var speed = 0.0;
    var ahead = vec2(0.0);
    var all = 0.0;
    // Where a path crosses or doubles back on itself, both of its bands are there. So each piece counts, and not
    // only the nearest one.
    var lace = 0.0;
    var churned = 0.0;
    let eddies = noise(place, 0.125) + 0.6 * noise(place, 0.5) - 0.8;
    for (var n = first_piece; n < end; n++) {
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
            side = length(away) * sign(dot(away, vec2(path.y, -path.x)));
        }
        // The path is made of straight pieces. Taking only the nearest would draw a line across the waves where two
        // meet, so pieces about as near count too.
        let near = 1.0 / (1.0 + dot(away, away) / (beam * beam));
        let counts = near * near * near * near * near * near * near * near;
        all += counts;
        behind += counts * (a.w + long * t);
        ago += counts * mix(a.z, b.z, t);
        speed += counts * long / max(b.z - a.z, 0.05);
        ahead -= counts * path / long;
    }
    behind /= max(all, 1e-37);
    ago /= max(all, 1e-37);
    speed /= max(all, 1e-37);
    ahead /= max(length(ahead), 1e-37);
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
    // What broke there drifts aft beside the hull in loose patches, with dark water between them.
    let patches = smoothstep(0.45, 0.7, noise(place, 0.125));
    let beside = lead * smoothstep(0.0, 3.0, from_bow) * exp(-from_bow / (5.0 * speed)) * (1.0 - smoothstep(0.3, 1.0 + 0.2 * from_bow, hull)) * step(from_bow, 2.0 * half_length);
    let from_stern = behind - half_length;
    let milky = saturate(max(churned, going * 0.8 * pushed)) * bubbly;
    let foam = max(going * max(max(1.25 * pushed, 1.05 * curl * mix(1.0, patches, smoothstep(4.0, 14.0, from_bow))), 0.62 * patches * beside), lace) * (0.35 + 0.85 * torn);

    // The V behind every ship (Kelvin): short waves along both arms, 19.5 degrees off her course, and long
    // ones across between them. They keep pace with her, so their length follows from her speed.
    let k = 9.81 / (speed * speed);
    let arm = 0.354 * from_bow;
    let off_arm = (abs(side) - arm) / (0.07 * from_bow + 0.4 * beam);
    // Behind a ship that turned round, the waves of both courses would meet in a hard line.
    let first = sea.wakes[i].points[0].xy - sea.wakes[i].points[1].xy;
    let onward = smoothstep(0.2, 0.7, dot(ahead, first / max(length(first), 1e-3)));
    let fades = onward * going * exp(-from_bow / 140.0) * (1.0 - smoothstep(26.0, 34.0, ago));
    let out_dir = vec2(-ahead.y, ahead.x) * sign(side);
    let arm_dir = 0.816 * ahead + 0.577 * out_dir;
    let on_arm = fades * exp(-off_arm * off_arm) * left_of(1.5 * k * arm_dir, dx, dy);
    let arm_phase = 1.5 * k * (0.816 * -from_bow + 0.577 * abs(side));
    let between = fades * (1.0 - smoothstep(0.7 * arm, arm, abs(side))) * smoothstep(0.0, 6.0, from_stern);
    let begins = smoothstep(0.0, 5.0, from_bow);
    let slope = arm_dir * 0.34 * begins * on_arm * cos(arm_phase)
        + ahead * 0.1 * between * left_of(k * ahead, dx, dy) * cos(-k * from_bow);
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
        let bent = normalize(ray + vec3(0.0, f32(i) * roughness * roughness, 0.0));
        let hit = world + bent * reach;
        var clip = view.unjittered_clip_from_world * vec4(hit.x, 2.0 * sea.level - hit.y, hit.z, 1.0);
        // See `mirror.wesl`.
        clip.y = 0.5 * (clip.y + clip.w);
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

/// What sunlight a wave at the shore gives back, beyond what a dull solid of its shape would. Light that enters
/// water spreads in it, so how bright the water is hardly depends on where its face is turned.
@if(!PREPASS_PIPELINE)
fn spread_in(world: vec3<f32>, normal: vec3<f32>, at: vec4<f32>, body: vec3<f32>) -> vec3<f32> {
    if lights.n_directional_lights == 0u {
        return vec3(0.0);
    }
    let sun = lights.directional_lights[0];
    let solid = saturate(dot(normal, sun.direction_to_light));
    let water = mix(saturate(sun.direction_to_light.y), solid, 0.1);
    let depth = (view.view_from_world * vec4(world, 1.0)).z;
    let lit = fetch_directional_shadow(0u, vec4(world, 1.0), vec3(0.0, 1.0, 0.0), depth, at.xy);
    return sun.color.rgb * view.exposure * lit * (water - solid) * body / 3.14159265;
}

// ---------------------------------------------------------------- Picture

/// What water ashore writes as the alpha of its normal. The texture has two bits for it.
const ASHORE_MARK: f32 = 1.0 / 3.0;

/// What solid water writes as its alpha, see `specialize` in `mod.rs`. With a shore, blending adds it up.
@if(!PREPASS_PIPELINE)
fn solid() -> f32 {
    @if(FROM_DEPTH)
    let blended = false;
    @if(!FROM_DEPTH)
    let blended = sea.shore.size.x != 0u;
    return select(1.0, 2.0, view.mip_bias < 0.0 && !blended);
}

@if(!PREPASS_PIPELINE)
struct Picture {
    @location(0) color: vec4<f32>,
    @if(TRACED)
    @builtin(frag_depth) depth: f32,
}

@if(!PREPASS_PIPELINE && !SPRAY)
@fragment
fn fragment(seen: Varyings, @builtin(front_facing) facing_us: bool) -> Picture {
    var in = seen;
    var front = facing_us;
    var picture: Picture;
    // Smoothing over several frames asks for finer detail than one frame can hold. Not quite
    // what textures get, because the whole of it makes the ripples crawl.
    let finer = exp2(0.8 * view.mip_bias);
    @if(!TRACED && !FROM_DEPTH) {
        in.world = back_into_cell(seen);
    }
    @if(!TRACED && !FROM_DEPTH)
    let dx = dpdx(in.rest) * finer;
    @if(!TRACED && !FROM_DEPTH)
    let dy = dpdy(in.rest) * finer;
    // How the shore's own wave and the ground slope here, from the pixels beside this one. Those of `in.rest` lie on one
    // triangle, so nothing jumps between them. Before any `discard`: a pixel that is gone has no numbers for its neighbours.
    @if(ONLY_SHORE && !SEA_SLOPES_AGAIN)
    let seen_ground = floor_at(in.rest);
    @if(ONLY_SHORE && !SEA_SLOPES_AGAIN)
    let seen_wave = swash(in.rest, seen_ground, 0.0);
    @if(ONLY_SHORE && !SEA_SLOPES_AGAIN)
    let to_right = vec4(dpdx(in.rest), dpdx(seen_wave.height), dpdx(seen_ground.height));
    @if(ONLY_SHORE && !SEA_SLOPES_AGAIN)
    let to_below = vec4(dpdy(in.rest), dpdy(seen_wave.height), dpdy(seen_ground.height));
    @if(TRACED || FROM_DEPTH)
    let ray = normalize(in.world - view.world_position);
    @if(TRACED || FROM_DEPTH)
    let turn_x = dpdx(ray);
    @if(TRACED || FROM_DEPTH)
    let turn_y = dpdy(ray);
    @if(FROM_DEPTH && !(NORMAL_PREPASS && DEPTH_PREPASS && !MULTISAMPLED)) {
        discard;
        return picture;
    }
    @if(FROM_DEPTH && NORMAL_PREPASS && DEPTH_PREPASS && !MULTISAMPLED)
    let marked = textureLoad(normal_prepass_texture, vec2<i32>(seen.position.xy), 0).a;
    @if(FROM_DEPTH_ASHORE && NORMAL_PREPASS && DEPTH_PREPASS && !MULTISAMPLED)
    let other = marked < 0.5 * ASHORE_MARK || marked > 0.5;
    @if(FROM_DEPTH && !FROM_DEPTH_ASHORE && NORMAL_PREPASS && DEPTH_PREPASS && !MULTISAMPLED)
    let other = marked > 0.5 * ASHORE_MARK;
    @if(FROM_DEPTH && NORMAL_PREPASS && DEPTH_PREPASS && !MULTISAMPLED)
    if other {
        discard;
        return picture;
    }
    @if(FROM_DEPTH && DEPTH_PREPASS)
    let hit = from_depth(view.world_position, ray, seen.position, length(turn_y));
    @if(TRACED && !(DEPTH_PREPASS && GRID && !TRACED_TWICE))
    let hit = trace(view.world_position, ray);
    @if(TRACED && DEPTH_PREPASS && GRID && !TRACED_TWICE)
    let hit = trace_again(view.world_position, ray, seen.position);
    @if(TRACED || (FROM_DEPTH && DEPTH_PREPASS))
    var lying = hit;
    @if(FROM_DEPTH_ASHORE && DEPTH_PREPASS)
    lying.slope = lies(seen.position);
    @if(TRACED || (FROM_DEPTH && DEPTH_PREPASS))
    let dx = reach(lying, view.world_position, ray, turn_x) * finer;
    @if(TRACED || (FROM_DEPTH && DEPTH_PREPASS))
    let dy = reach(lying, view.world_position, ray, turn_y) * finer;
    @if(TRACED) {
        if !hit.found {
            discard;
        }
        in.world = hit.world;
        in.rest = hit.rest;
        front = hit.above;
        picture.depth = traced_depth(hit.world);
    }
    @if(FROM_DEPTH && DEPTH_PREPASS) {
        in.world = hit.world;
        in.rest = hit.rest;
        @if(FROM_DEPTH_ASHORE) {
            in.rest = mix(hit.rest, hit.world.xz, floor_at(hit.world.xz).share);
        }
        in.position = position_world_to_clip(hit.world);
        in.position = vec4(seen.position.xy, in.position.z / in.position.w, in.position.w);
        front = hit.above;
    }
    // Only used where a wave falls over at a shore, and there no pixel starts from the depth.
    @if(!FROM_DEPTH)
    let across = dpdx(in.world) * finer;
    @if(!FROM_DEPTH)
    let upward = dpdy(in.world) * finer;
    @if(FROM_DEPTH)
    let across = vec3(0.0);
    @if(FROM_DEPTH)
    let upward = vec3(0.0);
    let ships = check_ships(in.world);
    // The rest is worked out from the depth, see `once.rs`. Asked any earlier, Lavapipe crashed.
    @if(ONLY_SHORE)
    if !see_through(seen) {
        discard;
    }
    var hidden = ships.inside || covered_by_patch(in);
    @if(GRID && !FROM_DEPTH)
    hidden = hidden || behind_an_edge(in.world);
    if hidden {
        @if(!KEEP_EVERY_PIXEL)
        discard;
    }
    @if(MOTION_VECTOR_PREPASS)
    if sea.show_depth == 2u {
        picture.color = vec4(prepass_motion_vector(vec4(seen.position.xy, 0.0, 0.0), 0u), 0.0, 101.0);
        return picture;
    }
    if sea.show_depth != 0u {
        let below = floor_at(in.rest);
        if below.share > 0.0 && depth_ashore(in.world.y - below.height, below, swash(in.rest, below, 0.0)) <= 0.0 {
            @if(!KEEP_EVERY_PIXEL)
            discard;
        }
        // `water_depth` in `mod.rs` puts these together again.
        let depth = -(view.view_from_world * vec4(in.world, 1.0)).z / 32.0;
        let part = fract(depth) * 32.0;
        picture.color = vec4(floor(depth), floor(part), fract(part), 100.0);
        return picture;
    }

    @if(SEA_FLAT) {
        picture.color = vec4(vec3(0.02, 0.05, 0.06) * view.exposure * 1000.0, solid());
        return picture;
    }
    var start = Surface(vec2(0.0), 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, vec2(0.0), sea.roughness);
    @if(GRID && !TRACED && !FROM_DEPTH)
    let hit = place_in_grid(in.world, in.rest);
    @if(GRID) {
        let mixed = mix_points(hit);
        start.slope = seen_slope(hit, mixed, view.world_position, dx, dy);
        start.hidden = mixed.hidden;
        start.crest = mixed.crest;
    }
    var water = surface(in.rest, dx, dy, distance(in.world, view.world_position), start);
    let pixel = sqrt(length(dx) * length(dy));
    @if(!SEA_NO_WAKES)
    var passed = wakes(in.world.xz, ships.distance, dx, dy);
    @if(SEA_NO_WAKES)
    var passed = Wake(0.0, 0.0, vec2(0.0));
    // Where something fell in, see `splash.wesl`.
    for (var i = 0u; i < sea.mark_count; i++) {
        let fell = left_by(sea.marks[i], in.rest, pixel);
        passed = Wake(max(passed.foam, fell.foam), max(passed.milky, fell.milky), passed.slope + fell.slope);
    }
    let fallen = drops(in.rest + sea.noise_origin, dx, dy, sea.time, sea.rain);
    var slope = water.slope + passed.slope;
    // Not from where the water is, because the eye can be right on it.
    @if(TRACED || FROM_DEPTH)
    let to_eye = -ray;
    @if(!TRACED && !FROM_DEPTH)
    let to_eye = calculate_view(vec4(in.world, 1.0), false);
    let windy = sea.windy != 0u;
    var tilt = vec2(0.0);
    if windy {
        water.open = max(water.open + FACES * rough_share() * dot(water.chop, to_eye.xz), 0.2);
        tilt = unseen_tilt(0.5 * (water.rough + water.hidden), to_eye);
        slope -= tilt;
    }
    @if(!SEA_NO_SHORE)
    let ground = floor_at(in.rest);
    @if(SEA_NO_SHORE)
    let ground = Floor(-1000.0, 0.0, vec2(1.0, 0.0), vec2(0.0), 0.0);
    var depth = in.world.y - ground.height;
    var surf = 0.0;
    var crest = water.crest;
    var carried = vec2(0.0);
    var fall = NO_CURL;
    // Leans the water's face where a wave falls over: there it is no sheet of heights.
    var leaning = vec3(0.0);
    // On tumbling lumps patterns are laid by where the water is, and run on down their sides: towards the beach, or away.
    var downhill = vec2(0.0);
    // How much deeper the water is a little further along the line of sight: much, where a steep front is seen.
    var beyond = 0.0;
    // 0 to 1, how much of a roll of foam lies along the water's edge.
    var roll = 0.0;
    // How much light comes through a steep wave from behind: much, near its thin top.
    var thinned = 0.0;
    var ground_slope = vec2(0.0);
    if ground.share > 0.0 {
        let step = max(0.08, pixel);
        @if(ONLY_SHORE && !SEA_SLOPES_AGAIN)
        let here = seen_wave;
        @if((!FROM_DEPTH_ASHORE || SEA_SWASH_AGAIN) && !(ONLY_SHORE && !SEA_SLOPES_AGAIN))
        let here = swash(in.rest, ground, 0.0);
        @if(FROM_DEPTH_ASHORE && !SEA_SWASH_AGAIN)
        var here = swash_there;
        @if(FROM_DEPTH_ASHORE && !SEA_SWASH_AGAIN)
        if any(swash_place != in.rest) {
            here = swash(in.rest, ground, 0.0);
        }
        depth = depth_ashore(depth, ground, here);
        if depth <= 0.0 {
            @if(!KEEP_EVERY_PIXEL)
            discard;
        }
        // Water that is colored from the depth is too deep for a roll or film, and too far away for curls.
        @if(!FROM_DEPTH)
        fall = falling(in.rest, ground, here);
        var own = vec2(0.0);
        @if(ONLY_SHORE && !SEA_SLOPES_AGAIN) {
            let area = cross2(to_right.xy, to_below.xy);
            var known = abs(area) > 0.1 * length(to_right.xy) * length(to_below.xy);
            if known {
                let east_of = vec2(to_below.y, -to_right.y) / area;
                let south_of = vec2(-to_below.x, to_right.x) / area;
                own = vec2(dot(east_of, vec2(to_right.z, to_below.z)), dot(south_of, vec2(to_right.z, to_below.z)));
                ground_slope = vec2(dot(east_of, vec2(to_right.w, to_below.w)), dot(south_of, vec2(to_right.w, to_below.w)));
                // On triangles seen edge-on at a crest the pixel beside this one can lie far away.
                known = dot(own, own) < 0.25;
            }
            // Where a wave falls over, `in.rest` hardly moves from pixel to pixel.
            if !known || any(fall.moved != vec2(0.0)) {
                let slopes = slopes_at(in.rest, ground, here, step);
                own = slopes.xy;
                ground_slope = slopes.zw;
            }
        }
        @if(!(ONLY_SHORE && !SEA_SLOPES_AGAIN)) {
            let slopes = slopes_at(in.rest, ground, here, step);
            own = slopes.xy;
            ground_slope = slopes.zw;
        }
        beyond = ground.share * max(-dot(own, to_eye.xz), 0.0);
        slope = mix(slope, own + 0.6 * passed.slope + 0.35 * water.slope * smoothstep(0.0, 0.5, depth), ground.share);
        // White from where the front falls over, thinning out behind it until the next wave comes.
        let front = max(smoothstep(0.86, 0.97, here.since), 1.0 - smoothstep(0.0, 0.08, here.since));
        // The water carries its foam up the beach and back.
        carried = -ground.coast * ground.share * min(here.carried, 9.0);
        // Foam gathers in patches with clear water between them, and the clear ones grow.
        let patchy = 0.7 * noise(in.rest + carried, 0.25) + 0.3 * noise(in.rest + carried + 19.0, 1.0);
        let left = exp(-here.since * 1.6);
        let trail = left * smoothstep(0.62 - 0.45 * left, 0.95 - 0.35 * left, patchy);
        // The first of the water pushes a thick roll of foam up the beach. It stays behind as a thread.
        let climbing = 1.0 - smoothstep(0.6, 1.0, here.since / RISING);
        @if(!FROM_DEPTH) {
            roll = (1.0 - smoothstep(0.03, mix(0.06, 0.14, climbing), depth + 0.05 * (noise(in.rest + carried, 2.0) - 0.5))) * mix(0.35, 1.0, climbing) * ground.share;
        }
        surf = ground.share * max(here.broken * max(front * (0.7 + 0.3 * noise(in.rest, 0.5)), 0.08 + 0.8 * trail), 0.95 * roll);
        @if(!FROM_DEPTH)
        if any(fall.moved != vec2(0.0)) {
            let at = shore_water(in.rest, ground);
            let east = in.rest + vec2(step, 0.0);
            let south = in.rest + vec2(0.0, step);
            let to_east = shore_water(east, floor_at(east)) - at;
            let to_south = shore_water(south, floor_at(south)) - at;
            // Instead of the plain wave's slope, which `slope` holds.
            let face = normalize(cross(to_south, to_east));
            leaning = face - normalize(vec3(-own.x, 1.0, -own.y));
            downhill = select(-1.0, 1.0, dot(face.xz, ground.way) * face.y > 0.0) * ground.way;
            // Where a curl begins or ends its wall turns along the beach, and would catch a low sun that the rest of
            // the wave keeps from it.
            let lengthwise = vec3(-ground.way.y, 0.0, ground.way.x);
            leaning -= 0.8 * lengthwise * dot(leaning, lengthwise);
            // Fingers hang from the edge, not a straight hem. Between them one looks under the sheet, where it is dark.
            // These gaps are only drawn: behind real ones there would be the empty inside of the wave. They close as
            // the edge comes down, or a dark band would lie on the bright beach.
            let place = along_beach(in.rest, here.number) + vec2(0.0, 0.7 * fall.from_edge);
            let finger = 0.35 * noise_at(place, 1.25) + 0.45 * noise_at(place + 31.0, 4.0) + 0.2 * noise_at(place, 9.0);
            let gap = mix(0.45, 0.08, fall.landed) * smoothstep(0.3, 0.7, finger) + fall.from_edge * sea.shore.height;
            // Where corners were moved together a pixel can have no width.
            let soft = max(0.5 * pixel, 1e-4);
            let under = smoothstep(-soft, soft, gap) * smoothstep(0.1, 0.5, fall.lip) * fall.clear;
            fall.lip *= 1.0 - under;
            fall.hollow = max(fall.hollow, under);
            // The falling sheet is clear water. Only its edge is torn to foam.
            surf = mix(surf, max(0.3 * surf, smoothstep(0.55, 1.0, fall.lip + 0.25 * noise(in.rest, 1.0) - 0.12)), fall.clear);
            // White all through where it tumbles. Light gets around the lumps inside foam, so their dark sides are soft.
            surf = max(surf, smoothstep(0.0, 0.7, fall.heap) * (0.86 + 0.14 * noise(in.rest + carried, 2.0)));
            leaning *= 1.0 - 0.55 * fall.heap;
            // Ripples would be drawn out into ribs there.
            slope = mix(slope, own, smoothstep(0.0, 0.4, fall.heap));
            // Seen from inside, the sheet is a dark wall with a little foam, up to its very edge.
            surf *= 1.0 - 0.7 * fall.hollow;
        }
        let top = smoothstep(0.1, 0.65, here.height / max(sea.shore.height, 0.1)) * smoothstep(0.15, 0.7, length(own));
        thinned = ground.share * max(top * (1.0 - fall.hollow), fall.lip);
        crest = mix(crest, clamp(2.5 * here.height / max(sea.shore.height, 0.1), -1.0, 1.0), ground.share);
        // Broken water is lumpy.
        let lump = max(pixel, 0.04);
        let rough = surf * 0.8;
        let place = select(in.rest + carried, in.world.xz - downhill * in.world.y, fall.heap > 0.1);
        // The roll is round: its front stands up steeply, and it slopes down again behind.
        let deeper = own - ground_slope;
        slope += roll * mix(7.0, -3.0, smoothstep(0.02, 0.08, depth)) * deeper;
        slope += rough * (vec2(lumps(place + vec2(lump, 0.0)), lumps(place + vec2(0.0, lump))) - lumps(place)) / lump;
    }
    // A thin film lies as the ground does and follows every pebble, as in `wet.wesl`.
    @if(!FROM_DEPTH)
    let film = ground.share * (1.0 - smoothstep(0.02, 0.1, depth)) * (1.0 - roll);
    @if(FROM_DEPTH)
    let film = 0.0;
    var filled = 0.0;
    @if(!FROM_DEPTH)
    if film > 0.0 {
        // Where it fills the gaps between them, it is smooth and mirrors the sky.
        filled = filled_at(in.rest + sea.noise_origin);
        let uneven = mix(0.6, 0.05, filled) * (1.0 - smoothstep(0.02, 0.1, pixel));
        let pebbles = vec2(noise(in.rest, 16.0), noise(in.rest + 9.0, 16.0)) - 0.5;
        slope = mix(slope, ground_slope - uneven * pebbles, film);
    }
    slope += fallen.slope;
    var normal = normalize(normalize(vec3(-slope.x, 1.0, -slope.y)) + leaning);
    // The end of a curl's wall, which `leaning` turns away from us, would mirror the bright horizon.
    let turned = 1.0 - smoothstep(-0.15, 0.1, dot(normal, to_eye));
    fall.hollow = max(fall.hollow, 0.8 * turned * smoothstep(0.0, 0.2, fall.clear) * step(0.0, fall.from_edge));

    // Crests break where the big waves pile up, but only here and there: three waves alone would
    // break in a pattern that visibly repeats. Water also churns along a hull.
    var breaking = breaks(in.rest, water.crest);
    var old = 0.0;
    if windy {
        // Three parts, each with a standard deviation of 1, mixed so that the sum has one too. `sea.rs` picks
        // the threshold.
        let streak = tile(4u, in.rest, dx, dy);
        let mixed = 0.65 * 3.5 * water.crest + 0.6 * water.bunched + 0.466 * streak.x;
        // Far away, where the parts are too small to see, show how much of them is above the threshold.
        let lost = 0.36 * water.unseen + 0.217 * max(streak.y - streak.x * streak.x, 0.0);
        // A narrow edge and a full middle, or caps would be gray smears. Holes stay in all of it.
        // Far away no lace fills a wide edge, so it would be a flat smear.
        let blurred = smoothstep(0.02, 0.12, pixel);
        let soft = mix(1.2, 0.45, blurred) + sqrt(lost);
        let least = max(CAPS * sea.whitecaps, FAR_CAPS * blurred);
        @if(SEA_NO_AGES) {
            breaking = min(1.35 * smoothstep(-soft, soft, mixed - least), 0.72);
        }
        @if(!SEA_NO_AGES) {
            // Foam stays where a crest broke while the crest runs on. So behind the crest it is as old as the wave has
            // moved on since: an eighth of its length for torn lace, a third for the last grey threads.
            let others = mixed - 0.65 * 3.5 * water.crest;
            let torn = others + 0.65 * (0.71 * 3.5 * water.crest + 0.71 * water.behind);
            let long_ago = 0.8 * streak.x + 0.6 * (0.9 * water.behind - 0.4 * 3.5 * water.crest);
            let fresh = min(1.45 * smoothstep(-0.85 * soft, soft, mixed - least), 0.88);
            breaking = max(fresh, 0.62 * smoothstep(-0.95 * soft, 0.8 * soft, torn - least));
            // Only strong winds blow foam into streaks. Far away they would be a grey haze.
            old = 0.5 * smoothstep(-0.6, 1.5, long_ago - least + 1.0) * smoothstep(7.0, 16.0, sea.wind) * (1.0 - 0.7 * smoothstep(0.1, 0.6, pixel)) * (1.0 - ground.share);
        }
    }
    // Along a hull at rest, waves slap and leave ragged patches: wide in some places, none in others. The
    // foam rides on the water, so it stays behind when the ship moves on.
    var churned = 0.0;
    // Farther out there is none, however ragged. `noise` is never above 1.
    if ships.distance < 1.6 {
        @if(!SEA_NO_NOISE)
        let ragged = noise(in.rest, 0.25) * 0.5 + noise(in.rest, 0.5) * 0.3 + noise(in.rest, 1.0) * 0.2;
        @if(SEA_NO_NOISE)
        let ragged = 0.5;
        let slapped = smoothstep(-0.5, 0.9, water.crest) * 0.7 + 0.3;
        churned = 0.85 * slapped * smoothstep(0.0, 0.3, ragged - 0.3 - 0.5 * max(ships.distance - 0.15, 0.0));
    }
    // Water that a side has thrown up is torn and full of air, most of all near its crest.
    @if(GRID)
    if ships.distance < RISE_REACH && grid.rises.count > 0u {
        let climbed = risen(in.world);
        let torn = noise(in.rest, 0.5) * 0.5 + noise(in.rest, 1.0) * 0.3 + noise(in.rest, 2.0) * 0.2;
        churned = max(churned, 0.95 * smoothstep(0.25, 1.7, climbed) * smoothstep(0.1, 0.55, torn));
    }
    let open_sea = max(breaking * (1.0 - ground.share), churned);
    let along = ground.way * fall.stretch;
    @if(SEA_NO_FOAM)
    var froth = Foam(0.0, 0.0, vec2(0.0), 0.0);
    @if(!SEA_NO_FOAM)
    var froth = foam(in.rest + carried + ground.way * fall.longer, max(max(open_sea, surf), passed.foam), old, dx + along * dot(dx, ground.way), dy + along * dot(dy, ground.way));
    @if(!SEA_NO_FOAM && !FROM_DEPTH)
    if fall.heap > 0.0 {
        let on_lumps = foam(in.world.xz - downhill * in.world.y, surf, 0.0, across.xz - downhill * across.y, upward.xz - downhill * upward.y);
        let lumpy = smoothstep(0.0, 0.4, fall.heap);
        froth = Foam(mix(froth.cover, on_lumps.cover, lumpy), mix(froth.thick, on_lumps.thick, lumpy), mix(froth.slope, on_lumps.slope, lumpy), froth.lump);
    }
    var shaded = vec3(1.0);
    @if(!SEA_NO_AGES && !SEA_NO_FOAM)
    if windy && breaking > 0.0 {
        // A broken crest is a heap of lumps, not a coat of paint: gray-blue in its hollows and where it is thin.
        let heap = breaking * (1.0 - ground.share) / max(max(max(open_sea, surf), passed.foam), 1e-3);
        let lit_top = smoothstep(0.25, 0.65, froth.lump) * smoothstep(0.4, 1.0, water.open);
        shaded = mix(vec3(1.0), mix(vec3(0.34, 0.44, 0.50), vec3(1.0), lit_top), heap);
        froth.slope *= 1.0 + 1.5 * heap;
    }
    // No veil of fine bubbles over the beach: the water there is thin, and clear between the strands.
    froth.cover *= mix(1.0, smoothstep(0.1, 0.34, froth.cover), ground.share * (1.0 - smoothstep(0.02, 0.1, pixel)));
    // The last film of water at its very edge is too thin to carry foam.
    let bubbles = max(froth.cover, 0.7 * fallen.white) * mix(1.0, smoothstep(0.0, 0.02, depth), ground.share);
    // Its lumps have a bright and a dark side.
    normal = normalize(normal - vec3(froth.slope.x, 0.0, froth.slope.y));

    // Light that entered the water and came back out: dark blue from the deep, and green where it
    // only passed through the thin top of a wave.
    let thin = max(smoothstep(-0.2, 1.0, crest) * (1.0 - 0.7 * abs(to_eye.y)), fall.lip);
    // Beside a hull less light gets in: she covers half of the sky, and shades the water under her.
    let lit = mix(0.35, 1.0, smoothstep(0.0, 6.0, ships.distance));
    let clear = lit * mix(vec3(0.004, 0.0145, 0.017), vec3(0.012, 0.045, 0.044), thin * 0.5);
    // Over pale ground more light comes back, and what is left of it is green.
    // Northern water is murky, so it is a dull green and not a bright one.
    let shoal = mix(clear, vec3(0.022, 0.06, 0.05), ground.share * exp(-0.25 * max(depth, 0.0)));
    let backlit = mix(shoal, vec3(0.045, 0.13, 0.105), thinned);
    let body = mix(backlit, vec3(0.08, 0.15, 0.145), 0.75 * max(passed.milky, 0.5 * bubbles));

    // How much the water hides of what lies under it. Light goes down to the ground at a steep angle, because
    // water bends it.
    let down = sqrt(1.0 - (1.0 - to_eye.y * to_eye.y) / 1.77);
    // Mostly by how deep it is here without waves: a trough in front of a crest would otherwise look like a hole.
    let usual = max(sea.level - ground.height, 0.0) + 0.1;
    let murk = 1.0 - exp(-0.9 * (mix(max(depth, 0.0), min(usual, 2.5 * max(depth, 0.0)), 0.7) + 5.0 * beyond * smoothstep(0.1, 0.5, usual)) * (1.0 + 1.0 / down) * 0.5);
    @if(!CORNERS || SEA_BEACH_OVER)
    let faint = 1.0;
    // Water that lets even less through is drawn as if it were solid. No edge shows where it begins.
    @if(CORNERS && !SEA_BEACH_OVER)
    let faint = smoothstep(1.5 * UNSEEN_GROUND, 4.0 * UNSEEN_GROUND, comes_through(in.rest, ground));
    // Behind a falling sheet lies more water, not the ground.
    @if(FROM_DEPTH)
    let hides = 1.0;
    @if(!FROM_DEPTH)
    let hides = select(max(max(1.0 - faint * ground.share * (1.0 - murk), bubbles), smoothstep(0.0, 0.5, fall.clear + fall.heap)), 1.0, to_eye.y <= 0.0);

    var pbr = pbr_input_new();
    pbr.frag_coord = in.position;
    pbr.world_position = vec4(in.world, 1.0);
    pbr.V = to_eye;
    @if(!SEA_NO_SHADOWS)
    pbr.flags = MESH_FLAGS_SHADOW_RECEIVER_BIT;
    // A crest seen edge-on can show a sliver of its back, which isn't a view from under water.
    // But a steep back is: that of water which stands higher than the eye against a side.
    if (front || to_eye.y > 0.0) && dot(normal, to_eye) > -0.15 {
        pbr.world_normal = normal;
        pbr.N = facing(normal, to_eye);
    } else {
        pbr.world_normal = -normal;
        pbr.N = -normal;
    }
    // Wind can't ripple a film.
    let mirror = mix(sqrt(sqrt(water.rough + 2.0 * (water.hidden + fallen.hidden))), mix(0.2, 0.08, filled), film);
    pbr.material.base_color = vec4(mix(body * hides, foam_color(froth.thick) * shaded, bubbles), 1.0);
    pbr.material.perceptual_roughness = mix(mirror, 0.95, bubbles);
    // Water reflects 2% of light that hits it straight on.
    let level = normalize(normal / max(abs(normal.y), 0.05) - vec3(tilt.x, 0.0, tilt.y));
    let glint = glint_shape(in.rest, dx, dy, pbr.N, level, to_eye, mirror);
    let bell = select(1.0, mix(glint.x, 1.0, bubbles), windy);
    pbr.material.reflectance = vec3(0.354 * sqrt(bell));
    pbr.material.flags = STANDARD_MATERIAL_FLAGS_FOG_ENABLED_BIT;
    var ship = vec4(0.0);
    @if(!SEA_NO_MIRROR)
    if sea.show_mirror != 0u && to_eye.y > 0.0 {
        ship = mirrored_ship(in.world, pbr.N, to_eye, mirror) * (1.0 - bubbles);
    }
    let square = max(dot(pbr.N, to_eye), 0.0001);
    // Bevy's curve for rough surfaces is nearly level at the low angles that the sea is seen from, so all sides of
    // the waves would look alike. This puts that of water in its place, for the sky here and for the ship below.
    let usual_share = F_AB(pbr.material.perceptual_roughness, square);
    let share = water_mirrors(square, 0.5 * (water.rough + water.hidden) * (1.0 - film));
    // Bevy also dims the sky in what mirrors less than 2%. `bell` is about the sun alone.
    let dimmed = min(0.99 * bell, 1.0) / 0.99;
    let corrected = mix(share / (0.02 * bell * usual_share.x + usual_share.y), 1.0, bubbles) / dimmed;
    let open = mix(water.open, 1.0, max(bubbles, film));
    // The ship hides the sky behind it.
    pbr.specular_occlusion = corrected * open * (1.0 - ship.a);
    @if(!SEA_NO_LIGHT)
    var light = apply_pbr_lighting(pbr);
    @if(SEA_NO_LIGHT)
    var light = vec4(pbr.material.base_color.rgb * view.exposure * 1000.0, 1.0);
    @if(!SEA_NO_LIGHT)
    light += vec4(lamp_glints(pbr) * (view.exposure * (1.0 - bubbles) * open), 0.0);
    light += vec4(lit_by_flashes(pbr) * open, 0.0);
    let edge = pow(1.0 - saturate(dot(pbr.N, to_eye)), 5.0);
    light += vec4(ship.rgb * share * water.open, 0.0);
    @if(!SEA_NO_GLINTS)
    if sea.windy == 2u {
        light += vec4(far_glitter(in, pbr.N, to_eye, glint.y) * open * (1.0 - bubbles), 0.0);
    }
    let beside_hull = mix(0.25, 1.0, smoothstep(0.0, 0.6, ships.distance));
    light *= vec4(mix(SLATE, vec3(1.0), bubbles) * beside_hull, 1.0);
    @if(!SEA_NO_SHINE)
    light += vec4(shine_through(in, pbr.N, to_eye, thin) * (1.0 - bubbles) * hides, 0.0);
    if ground.share > 0.0 {
        // It also takes light away, never more than there is, and beside a hull it is as dim as the rest.
        let spread = spread_in(in.world, pbr.N, in.position, body) * ground.share * hides * (1.0 - bubbles);
        light = vec4(max(light.rgb + spread * beside_hull, vec3(0.0)), light.a);
    }
    // Water casts no shadow, but neither sun nor sky shines into the hollow under a falling sheet.
    // On steep edges the sum can come out below zero, and the smoothing over frames would turn that into a spark.
    light = vec4(max(light.rgb, vec3(0.0)) * (1.0 - 0.75 * fall.hollow), light.a);
    if hides >= 0.995 {
        picture.color = main_pass_post_lighting_processing(pbr, light);
        // See `specialize` in `mod.rs`. With a shore, blending adds this up.
        picture.color.a = solid();
        return picture;
    }
    // What is reflected can't come up from the ground.
    let shown = (1.0 - hides) * (1.0 - 0.02 - 0.98 * edge);
    // Ground under water is as dark as `wet.wesl` makes it beside the water. That film lies hidden below.
    let through = shown * mix(1.0, 0.36, ground.share);
    picture.color = main_pass_post_lighting_processing(pbr, vec4(light.rgb, 1.0 - through));
    return picture;
}

// ---------------------------------------------------------------- Prepass

@if(PREPASS_PIPELINE && PREPASS_FRAGMENT)
struct PrepassOutput {
    @if(NORMAL_PREPASS)
    @location(0) normal: vec4<f32>,
    @if(MOTION_VECTOR_PREPASS)
    @location(1) motion: vec2<f32>,
    @if(TRACED)
    @builtin(frag_depth) depth: f32,
}

@if(PREPASS_PIPELINE && PREPASS_FRAGMENT)
@fragment
fn fragment(seen: Varyings) -> PrepassOutput {
    var in = seen;
    // Only used for ambient occlusion, so the shape of the mesh will do.
    @if(!TRACED)
    let normal = normalize(cross(dpdy(in.world), dpdx(in.world)));
    @if(TRACED)
    let hit = trace(view.world_position, normalize(in.world - view.world_position));
    @if(TRACED)
    let normal = normalize(vec3(-hit.slope.x, 1.0, -hit.slope.y));
    @if(TRACED) {
        if !hit.found {
            discard;
        }
        in.world = hit.world;
        @if(MOTION_VECTOR_PREPASS && !GRID)
        // The ray stops a hair above the water, so only the difference is exact.
        in.before = hit.world + raise(hit.rest, 0.0, true) - raise(hit.rest, 0.0, false);
        @if(MOTION_VECTOR_PREPASS && GRID)
        in.before = hit.world - sea.since * water_motion(hit);
        in.rest = hit.rest;
    }
    if covered_by_patch(in) || check_ships(in.world).inside || see_through(in) {
        @if(!KEEP_EVERY_PIXEL)
        discard;
    }
    var out: PrepassOutput;
    @if(TRACED) {
        out.depth = prepass_depth(in.world);
    }
    @if(NORMAL_PREPASS)
    // Everything else writes an alpha of 1. So `from_depth` knows what is water.
    out.normal = vec4(normal * sign(normal.y) * 0.5 + 0.5, ashore_mark(seen));
    @if(MOTION_VECTOR_PREPASS) {
        let now = view.unjittered_clip_from_world * vec4(in.world, 1.0);
        let before = previous_view_uniforms.unjittered_clip_from_world * vec4(in.before, 1.0);
        out.motion = (now.xy / now.w - before.xy / before.w) * vec2(0.5, -0.5);
    }
    return out;
}

/// Water with waves of the shore's own has another color shader, see `once.rs`.
@if(PREPASS_PIPELINE && PREPASS_FRAGMENT)
fn ashore_mark(in: Varyings) -> f32 {
    @if(CORNERS && !SEA_NO_BEACH && !SEA_BEACH_OVER) {
        return select(0.0, ASHORE_MARK, in.share > 0.0);
    }
    return 0.0;
}

/// A hair further away than the picture's own depth, so that rounding never hides water behind itself.
@if(PREPASS_PIPELINE && TRACED)
fn prepass_depth(world: vec3<f32>) -> f32 {
    return traced_depth(world) * 0.99999;
}

@if(PREPASS_PIPELINE && !PREPASS_FRAGMENT && TRACED)
@fragment
fn fragment(in: Varyings) -> @builtin(frag_depth) f32 {
    let hit = trace(view.world_position, normalize(in.world - view.world_position));
    if !hit.found || check_ships(hit.world).inside || floor_at(hit.rest).share > 0.0 {
        discard;
    }
    return prepass_depth(hit.world);
}

@if(PREPASS_PIPELINE && !PREPASS_FRAGMENT && !TRACED)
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
const CARDS_PER_CELL: u32 = 18u;
const CELLS: u32 = 12u;
/// Metres. Around these cells lie as many three times as large, with fewer and larger clouds of spray.
const CELL: f32 = 10.0;
/// Seconds after which a cell looks for a crest again.
const LOOKS: f32 = 2.2;

@if(SPRAY)
struct Card {
    @builtin(position) position: vec4<f32>,
    @location(0) world: vec3<f32>,
    /// On the curl: along and across it. On a card: how far above the water it is, for its size, and how much of a sheet's
    /// length is seen.
    @location(1) corner: vec2<f32>,
    /// How dense it is, its share of its life, and 0 for drops, 1 for mist, 2 for a sheet torn off a crest. The curl at a bow has -1 as its share.
    @location(2) state: vec3<f32>,
    /// Of the curl. On a card, the way it flies.
    @location(3) normal: vec3<f32>,
    /// On the curl: metres along the hull, and up and over the sheet. On a card: where in the picture of clusters (on a
    /// sheet: from -1 to 1 across and along it), and metres along the card for the holes in mist.
    @location(4) sheet: vec4<f32>,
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

/// How fast it is then.
@if(SPRAY)
fn thrown_speed(v: vec3<f32>, t: f32) -> vec3<f32> {
    let left = exp(-1.3 * t);
    return v * left - vec3(0.0, 7.5 * (1.0 - left), 0.0);
}

/// How much a crest breaks `ago` seconds before now, from 0 to 1.
@if(SPRAY)
fn broke(rest: vec2<f32>, ago: f32) -> f32 {
    var crest = 0.0;
    var steepest = 1e-6;
    var high = 0.0;
    for (var i = 0u; i < sea.real_end; i++) {
        let w = sea.waves[i];
        let steep = w.k * w.amplitude;
        let up = sin(w.k * dot(w.direction, rest) + w.phase + sqrt(9.81 * w.k) * ago);
        crest += steep * up;
        steepest += steep;
        high += w.amplitude * up;
    }
    if sea.windy != 0u {
        // Of a wind's many waves the short ones are the steepest, but the wind takes the tops off the long ones.
        let both = 3.5 * (0.45 * crest / max(sea.steepest, 1e-6) + 0.75 * high / max(sea.top, 1e-3));
        return smoothstep(-0.3, 0.7, both - sea.whitecaps);
    }
    return breaks(rest, clamp(crest / steepest, -1.0, 1.0));
}

/// How fast and which way the crests run: that of all the waves together.
@if(SPRAY)
fn crests_run() -> vec2<f32> {
    var sum = vec3(0.0);
    for (var i = 0u; i < sea.real_end; i++) {
        let w = sea.waves[i];
        sum += w.amplitude * w.amplitude * vec3(w.direction * sqrt(9.81 / max(w.k, 1e-3)), 1.0);
    }
    return sum.xy / max(sum.z, 1e-6);
}

/// Where the line of a crest is, `ago` seconds before now: metres from `rest` along `heading`, how high it is there, and
/// how much it breaks. `peak` is the wave number of the waves that carry most of the sea. The short ones on their backs do
/// not count for where the line is.
@if(SPRAY)
fn lip(rest: vec2<f32>, heading: vec2<f32>, ago: f32, peak: f32) -> vec3<f32> {
    let most = 0.8 / peak;
    var moved = 0.0;
    var height = 0.0;
    var both = 0.0;
    for (var n = 0u; n < 2u; n++) {
        var slope = 0.0;
        var bend = 0.0;
        var steep = 0.0;
        height = 0.0;
        for (var i = 0u; i < sea.real_end; i++) {
            let w = sea.waves[i];
            let angle = w.k * dot(w.direction, rest + heading * moved) + w.phase + sqrt(9.81 * w.k) * ago;
            let along = w.k * dot(w.direction, heading);
            let up = w.amplitude * sin(angle);
            let counts = exp(-0.3 * w.k / peak);
            slope += counts * along * w.amplitude * cos(angle);
            bend -= counts * along * along * up;
            steep += w.k * up;
            height += up;
        }
        both = 3.5 * (0.45 * steep / max(sea.steepest, 1e-6) + 0.75 * height / max(sea.top, 1e-3)) - sea.whitecaps;
        // To the top of the parabola that fits here. In a trough, up the slope.
        let there = select(sign(slope) * most, clamp(-slope / min(bend, -1e-6), -most, most), bend < 0.0);
        moved += there;
        height += max(slope * there + 0.5 * bend * there * there, 0.0);
    }
    return vec3(moved, height, smoothstep(-0.6, 0.6, both));
}

/// Noise for things that move with a ship. `noise` stays with the world, and would jump when the origin moves.
@if(SPRAY)
fn own_noise(at: vec2<f32>, scale: f32) -> f32 {
    return noise(at - sea.noise_origin, scale);
}

/// A place on the curl: `along` from 0 at the stem to 1, `across` from -1 at the hull to 1 outside.
@if(SPRAY)
fn curl_at(b: Bow, side: f32, along: f32, across: f32) -> vec3<f32> {
    let behind = b.length * along;
    let third = min(u32(3.0 * along), 2u);
    let hull = mix(b.half_width[third], b.half_width[third + 1u], min(3.0 * along - f32(third), 1.0));
    let out_dir = side * vec2(-b.ahead.y, b.ahead.x);
    let at_stem = b.place.xz - b.ahead * behind;
    // The pattern stays with the water while she moves on.
    let passed = vec2(b.sailed - behind, 16.0 * side);
    let lumps_here = lumps(passed - sea.noise_origin) - 0.2;
    // It peels off the hull as it runs aft, and gets wider and lower.
    let wide = 0.4 + 0.09 * behind;
    let middle = hull + 0.2 + 0.09 * behind + 0.3 * lumps_here;
    // A bow throws water up about as high as it would fall from to be this fast, up to a limit, because it breaks up.
    // The highest tongue is about 1 m at 4 m/s and 2.3 m at 8.
    let head = 2.0 * (1.0 - exp(-b.speed * b.speed / 39.24));
    let high = 0.9 * head * smoothstep(0.0, 0.05, along) * exp(-behind / (1.0 + 1.1 * b.speed))
        * (0.7 + 0.8 * lumps_here) * (1.0 - smoothstep(0.7, 1.0, along));
    // Torn along its top into tongues.
    let tongue = own_noise(passed + 5.0, 2.0) * 0.6 + own_noise(passed + 9.0, 4.0) * 0.6;
    let torn = min(1.6 * tongue * tongue - 0.5, 0.8);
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
    let from_stem = out.world - b.place;
    out.sheet = vec4(b.sailed + dot(from_stem.xz, b.ahead), dot(from_stem.xz, side * vec2(-b.ahead.y, b.ahead.x)) + 1.2 * from_stem.y, 0.0, 0.0);
    out.state = vec3(going, -1.0, 0.0);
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
    var place = vec3(0.0);
    var velocity = vec3(0.0);
    // Where the water is below it.
    var water = 0.0;
    var mist = false;
    // Half of a sheet of spray along the wind, along the crest and upward, and the way the wind blows it.
    var sheet = vec3(0.0);
    var blows = vec2(0.0);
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
            velocity = thrown_speed(v, age);
            water = b.place.y - 0.3;
            life = 0.35 + 0.75 * up * (0.5 + 0.5 * b.strength);
            mist = card % 5u == 4u;
            size = select(0.14 + 0.35 * age, 0.25 + 0.7 * age, mist) * (0.6 + 0.9 * chance(card, seed, 4u));
            // The mass low down is thick. What flies high is only drops.
            dense = (0.6 + 0.6 * smoothstep(0.0, 0.5, b.strength)) * (1.15 - 0.75 * up) * smoothstep(0.0, 0.08, b.strength);
        }
    } else if card < BURST_CARDS + crest_cards {
        // Each cell of a grid around the camera looks for a breaking crest, once in a while.
        let which = (card - BURST_CARDS) / CARDS_PER_CELL;
        let far = which >= CELLS * CELLS;
        let wide_cell = select(CELL, 3.0 * CELL, far);
        let larger = select(1.0, 2.2, far);
        let first = floor((sea.eye.xz + sea.noise_origin) / wide_cell) + vec2(f32(which % CELLS), f32(which / CELLS % CELLS)) - f32(CELLS / 2u);
        let middle = (first + 0.5) * wide_cell - sea.noise_origin;
        // The grid moves with the camera, so nothing may be seen at its edge.
        let edge = 0.5 * CELL * f32(CELLS);
        let away = distance(middle, sea.eye.xz);
        let nearer = 1.0 - smoothstep(0.6 * edge, 0.85 * edge, away);
        let shown = select(nearer, (1.0 - nearer) * (1.0 - smoothstep(1.8 * edge, 2.55 * edge, away)), far);
        let ahead = (view.clip_from_world * vec4(middle.x, sea.level, middle.y, 1.0)).w;
        // Only a strong wind tears water off a crest. Surf on a beach throws it up by itself.
        let gale = smoothstep(11.0, 13.5, sea.wind);
        if shown <= 0.0 || ahead < -3.0 * wide_cell || (gale <= 0.0 && floor_at(middle).share <= 0.0) {
            out.position = vec4(2.0, 2.0, 2.0, 1.0);
            return out;
        }
        let cell = random(vec2<i32>(first), 1 << 12u);
        let rhythm = sea.time / LOOKS + 16.0 * cell;
        seed = floor(rhythm) % 512.0 + 512.0 * floor(16.0 * cell);
        let started = fract(rhythm) * LOOKS;
        let waits = 0.7 * chance(card, seed, 0u);
        age = started - waits;
        var most = 0.0;
        var best = vec2(0.0);
        for (var n = 0u; n < 6u; n++) {
            let rest = (first + vec2(chance(which, seed, 8u + n), chance(which, seed, 16u + n))) * wide_cell - sea.noise_origin;
            let ground = floor_at(rest);
            var much = broke(rest, started) * (1.0 - ground.share);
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
            let crests = crests_run();
            let runs = max(length(crests), 1e-3);
            let heading = crests / runs;
            let wide = 2.0 * chance(card, seed, 1u) - 1.0;
            let beside = best + vec2(-heading.y, heading.x) * 7.0 * larger * wide;
            let on = floor_at(beside);
            let way = normalize(mix(heading, on.way, on.share) + vec2(1e-5));
            let up = chance(card, seed, 2u);
            mist = card % 2u != 0u;
            // It leaves the crest's line, wherever that has got to by then.
            let carried = beside + way * mix(runs, 2.0, on.share) * waits;
            let line = lip(carried, heading, age, 9.81 / (runs * runs));
            // It starts as fast as the crest, and the wind makes it faster.
            let lead = 0.32 * sea.wind * (age - 0.5 * (1.0 - exp(-2.0 * age)));
            let speed = mix(runs + 0.32 * sea.wind * (1.0 - exp(-2.0 * age)), 4.0, on.share);
            let rest = carried + way * mix(line.x + runs * age + lead, 4.0 * age, on.share);
            let here = floor_at(rest);
            var top = raise(rest, 0.5, false);
            top = mix(top, vec3(rest.x, sea.level + swash(rest, here, 0.0).height, rest.y), here.share);
            let v = vec3(0.0, 0.3 + (0.7 + 1.3 * here.share) * up, 0.0);
            // The water may drop away below it, but it stays low.
            let from_lip = mix(min(sea.level + line.y, top.y + 0.2 + 1.2 * age), top.y, max(on.share, here.share));
            place = vec3(top.x, max(from_lip + thrown(v, age).y, top.y), top.z);
            let strays = 1.5 * (chance(card, seed, 3u) - 0.5) * vec2(-way.y, way.x);
            place += vec3(strays.x, 0.0, strays.y) * age;
            velocity = vec3(way.x * speed + strays.x, 0.0, way.y * speed + strays.y) + thrown_speed(v, age);
            water = top.y;
            life = 0.8 + 0.6 * up;
            size = select(larger, sqrt(larger), mist) * select(0.08 + 0.12 * age, 0.15 + 0.32 * age, mist) * (0.6 + 0.8 * chance(card, seed, 4u));
            if mist {
                // Its tail stays near the lip while its head runs ahead.
                sheet = vec3(larger * 0.6 + 0.55 * lead, larger * (0.8 + 0.4 * age), size);
                blows = way;
            }
            place.y += 0.6 * size;
            let torn_off = mix(gale * select(most, line.z, sea.windy != 0u), most, on.share);
            dense = torn_off * (1.0 - wide * wide * wide * wide) * shown;
        }
    }
    let part = age / life;
    if dense <= 0.0 || age < 0.0 || part >= 1.0 {
        // Outside the picture.
        out.position = vec4(2.0, 2.0, 2.0, 1.0);
        return out;
    }
    // Never less than about a pixel, but then see-through.
    let away = (view.clip_from_world * vec4(place, 1.0)).w;
    let pixel = 2.0 * max(away, 0.01) / (view.clip_from_view[1][1] * view.viewport.w);
    let drawn = max(size, 1.3 * pixel);
    // A picture shows drops as streaks along their way, and mist is drawn out by the wind.
    let to_eye = normalize(view.world_position - place);
    let across = velocity - to_eye * dot(velocity, to_eye);
    let fast = length(across);
    let turn = TAU * chance(card, seed, 5u);
    let level = normalize(cross(vec3(0.0, 1.0, 0.0), to_eye) + vec3(1e-4, 0.0, 0.0));
    let any = level * cos(turn) + cross(to_eye, level) * sin(turn);
    var on = normalize(mix(any, across / max(fast, 1e-3), smoothstep(0.2, 1.5, fast)));
    // Mist hangs in the air: it lies along the wind, a little askew, whether it comes towards the eye or not.
    let blown = dot(velocity, level);
    if mist {
        let askew = 0.35 * (chance(card, seed, 5u) - 0.5);
        on = normalize(level + cross(to_eye, level) * askew) * select(-1.0, 1.0, blown >= 0.0);
    }
    var long = drawn * (1.0 + select(min(0.03 * fast, 0.3), min(0.12 * abs(blown), 1.5), mist));
    var broad = drawn * select(1.0, 0.55, mist);
    // How much of a sheet's length is seen. Blowing straight at the eye it is only a line along the crest.
    var seen = 0.0;
    if sheet.x > 0.0 {
        let wind = vec3(blows.x, 0.0, blows.y);
        let crest = vec3(-blows.y, 0.0, blows.x);
        let flat = wind - to_eye * dot(wind, to_eye);
        seen = length(flat);
        let same = select(-1.0, 1.0, dot(level, flat) >= 0.0);
        on = normalize(flat * sheet.x + level * same * abs(dot(crest, level)) * sheet.y);
        // The outline of a blob with these three half-lengths.
        let upright = cross(on, to_eye);
        long = max(length(vec3(dot(on, wind) * sheet.x, dot(on, crest) * sheet.y, on.y * drawn)), drawn);
        broad = max(length(vec3(dot(upright, wind) * sheet.x, dot(upright, crest) * sheet.y, upright.y * drawn)), drawn);
    }
    let side = cross(on, to_eye) * select(-1.0, 1.0, chance(card, seed, 8u) < 0.5);
    out.world = place + side * in.position.x * broad + on * in.position.y * long;
    out.position = position_world_to_clip(out.world);
    // The tiles of the picture: see `clusters` in `splash.rs`.
    let four = u32(3.99 * chance(card, seed, 6u));
    let streaks = select(8u + four % 2u, 6u + four % 2u + 4u * (four / 2u), fast > 1.5 && card < BURST_CARDS);
    let tile = select(select(four + four / 3u, streaks, part > 0.15), 12u + four, mist);
    let shrunk = in.position.xy * 0.49;
    let torn = vec2(in.position.x * broad, in.position.y * long * 0.5) + 64.0 * vec2(chance(card, seed, 7u), chance(card, seed, 9u));
    out.sheet = vec4((vec2(f32(tile % 4u), f32(tile / 4u)) + 0.5 + shrunk) / 4.0, torn);
    out.normal = on;
    out.corner = vec2((out.world.y - water) / drawn, 0.0);
    if sheet.x > 0.0 {
        // Its own shape instead of a picture, and streaks along the wind.
        out.sheet = vec4(in.position.xy, vec2(in.position.x * broad * 3.0, in.position.y * long * 0.5) + torn - vec2(in.position.x * broad, in.position.y * long * 0.5));
        out.corner.y = seen;
    }
    // Right in front of the camera mist is only a blur.
    let clear = select(1.0, smoothstep(4.0, 16.0, away), mist);
    if sheet.x > 0.0 && dense * clear * (1.0 - part) < 0.07 {
        // Hardly to be seen, but it would cost as much as any other.
        out.position = vec4(2.0, 2.0, 2.0, 1.0);
        return out;
    }
    out.state = vec3(dense * clear * (size / drawn) * (size / drawn), part, select(f32(mist), 2.0, sheet.x > 0.0));
    return out;
}

/// Broken water: solid low down, torn into strands along its top. It has holes and is never half see-through, because
/// that looks like smoke in front of a dark hull.
@if(SPRAY)
fn shade_curl(in: Card, dx: vec2<f32>, dy: vec2<f32>) -> vec4<f32> {
    let along = in.corner.x;
    let across = in.corner.y;
    // The strands are finer than on flat water, and run up the sheet.
    let finer = vec2(0.8, 0.5);
    let pattern = textureSampleGrad(lace, ripple_sampler, in.sheet.xy * finer, dx * finer, dy * finer);
    let ridge = 1.0 - abs(across);
    let ends = 0.3 * smoothstep(0.6, 1.0, abs(across)) + 0.4 * (1.0 - smoothstep(0.0, 0.05, along)) + 0.5 * smoothstep(0.8, 1.0, along);
    let much = 0.95 - 0.5 * ridge * ridge - 0.35 * along - ends;
    let soft = 0.06 + 1.7 * sqrt(max(pattern.y - pattern.x * pattern.x, 0.0));
    let over = pattern.x - (1.0 - much);
    let alpha = saturate(in.state.x * smoothstep(-soft, soft, over) * smoothstep(0.0, 0.1, much));
    if alpha < 0.004 {
        discard;
    }
    let to_eye = normalize(view.world_position - in.world);
    var pbr = pbr_input_new();
    pbr.frag_coord = in.position;
    pbr.world_position = vec4(in.world, 1.0);
    pbr.V = to_eye;
    pbr.flags = MESH_FLAGS_SHADOW_RECEIVER_BIT;
    // Lumps, each with a bright and a dark side.
    let place = in.sheet.xy;
    let lumps_here = (vec3(own_noise(place, 4.0), own_noise(place + 3.0, 4.0), own_noise(place + 7.0, 4.0)) - 0.5) * 1.2;
    let normal = normalize(in.normal + vec3(0.0, 0.5, 0.0) + lumps_here - vec3(pattern.z, 0.0, pattern.w));
    pbr.world_normal = normal;
    pbr.N = facing(normal, to_eye);
    // Hollows between the strands are darker, because little light gets into them.
    let thick = saturate(over / 0.5);
    pbr.material.base_color = vec4(foam_color(thick) * mix(0.6, 1.0, smoothstep(0.0, 0.5, thick)), 1.0);
    pbr.material.perceptual_roughness = 0.95;
    pbr.material.reflectance = vec3(0.354);
    let light = apply_pbr_lighting(pbr).rgb;
    return through_air(sea.air, main_pass_post_lighting_processing(pbr, vec4(light * alpha, alpha)), in.world);
}

@if(SPRAY)
@fragment
fn fragment(in: Card) -> @location(0) vec4<f32> {
    let dx = dpdx(in.sheet.xy);
    let dy = dpdy(in.sheet.xy);
    let drops = textureSample(clusters, ripple_sampler, in.sheet.xy);
    let pixel = length(fwidth(in.sheet.zw));
    // Ships stay dry inside, also from spray.
    if check_ships(in.world).inside {
        discard;
    }
    if in.state.y < 0.0 {
        return shade_curl(in, dx, dy);
    }
    let mist = in.state.z > 0.5;
    let sheet = in.state.z > 1.5;
    // The slopes of the water's skin, how thick it is, and that squared.
    var water = drops;
    let soft = 0.06 + 1.2 * sqrt(max(water.a - water.b * water.b, 0.0));
    // It breaks up into ever fewer pieces. Turning see-through would look like smoke.
    let least = mix(0.12, 0.55, in.state.y);
    var alpha = smoothstep(least - soft, least + soft, water.b) * smoothstep(0.0, 0.06, water.b);
    if mist {
        // The wind tears it to ever smaller wisps. Where a pixel holds many it is even.
        let p = in.sheet.zw + 16.0;
        let coarse = noise_at(p, 2.0) * 0.55 + noise_at(p + 5.0, 4.0) * 0.45;
        let finer = mix(noise_at(p + 9.0, 16.0) * 0.6 + noise_at(p + 3.0, 32.0) * 0.4, 0.5, smoothstep(0.02, 0.08, pixel));
        let wisps = smoothstep(0.34, 0.66, coarse + 0.5 * (finer - 0.5) - 0.2 * in.state.y);
        alpha = 0.9 * water.b * wisps * (1.0 - in.state.y);
        if sheet {
            // Thick at the lip, and thinner and thinner the farther the wind has carried it.
            let q = in.sheet.xy;
            let blown = smoothstep(-1.0, -0.4, q.y) * (1.0 - smoothstep(-0.3, 1.0, q.y));
            // Narrow where it leaves the water, and wider and wider downwind.
            let opened = mix(1.0, mix(0.3, 1.0, smoothstep(-1.0, 0.2, q.y)), in.corner.y);
            let across = saturate(1.0 - q.x * q.x / (opened * opened));
            let ends = 1.0 - q.y * q.y;
            let body = across * across * mix(ends * ends, blown, in.corner.y);
            // Torn from its edges inward, so that it never shows its outline.
            let ragged = 0.5 * body + coarse + 0.5 * (finer - 0.5) - 0.2 * in.state.y;
            alpha = 0.5 * body * smoothstep(0.4, 0.95, ragged) * (1.0 - in.state.y);
            water = vec4(0.5, 0.5, 1.0, 1.0);
        }
    }
    // Where it meets the water there is no edge.
    alpha = saturate(alpha * in.state.x * smoothstep(0.0, 0.08, in.state.y) * (1.0 - in.state.y * in.state.y))
        * smoothstep(-0.3, 0.5, in.corner.x);
    if alpha < 0.004 {
        discard;
    }
    let to_eye = normalize(view.world_position - in.world);
    var pbr = pbr_input_new();
    pbr.frag_coord = in.position;
    pbr.world_position = vec4(in.world, 1.0);
    pbr.V = to_eye;
    pbr.flags = MESH_FLAGS_SHADOW_RECEIVER_BIT;
    // Light finds its way around in broken water, so it is brighter above than below but never dark.
    let bump = (water.rg * 2.0 - 1.0) * 1.3;
    let thick = select(smoothstep(least, least + 0.5, water.b), 1.0, mist);
    var normal = cross(in.normal, to_eye) * bump.x + in.normal * bump.y + to_eye + vec3(0.0, 0.6, 0.0);
    if lights.n_directional_lights > 0u {
        // In dense water light goes from drop to drop and comes out on all sides.
        normal += 0.9 * thick * lights.directional_lights[0].direction_to_light;
    }
    normal = normalize(normal);
    pbr.world_normal = normal;
    pbr.N = normal;
    pbr.material.base_color = vec4(mix(vec3(0.5, 0.55, 0.56), vec3(0.9, 0.92, 0.93), thick), 1.0);
    pbr.material.perceptual_roughness = 1.0;
    pbr.material.reflectance = vec3(0.0);
    var light = apply_pbr_lighting(pbr).rgb;
    if mist {
        // Light that went in at one side comes out at the other, and that of the sun mixes with the sky's.
        light = select(2.8, 1.75, sheet) * mix(vec3(dot(light, vec3(0.2126, 0.7152, 0.0722))), light, 0.6);
    }
    if lights.n_directional_lights > 0u {
        // Against the sun they light up.
        let sun = lights.directional_lights[0];
        let toward = saturate(dot(-to_eye, sun.direction_to_light));
        light += sun.color.rgb * cloud_shade(0u, in.world) * view.exposure * select(mix(0.3, 0.12, thick), 1.0, sheet) * pow(toward, 6.0);
    }
    return through_air(sea.air, main_pass_post_lighting_processing(pbr, vec4(light * alpha, alpha)), in.world);
}
