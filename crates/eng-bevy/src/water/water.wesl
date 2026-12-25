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
    wake_count: u32,
    show_depth: u32,
    show_mirror: u32,
    roughness: f32,
    whitecaps: f32,
    time: f32,
    steepest: f32,
    windy: u32,
    wakes: array<WakeTerm, 8>,
    /// For the spyglass: how high the real waves reach, and the angle of a pixel.
    top: f32,
    pixel: f32,
    bunching: f32,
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

/// Filled in by `view_grid.rs`.
struct Grid {
    radii: array<vec4<f32>, 2048>,
    eye: vec3<f32>,
    level: f32,
    ahead: vec2<f32>,
    first_angle: f32,
    step: f32,
    first_ring: u32,
    rings: u32,
    spokes: u32,
    waves: u32,
    sparse: vec4<u32>,
    pixel: f32,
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

struct Varyings {
    @builtin(position) position: vec4<f32>,
    @location(0) world: vec3<f32>,
    /// Where this bit of water would be without waves.
    @location(1) rest: vec2<f32>,
    /// 0 for the sea, otherwise a patch.
    @location(2) @interpolate(flat) part: u32,
    /// Place in the mesh, counted in cells, and that of the cell's first corner.
    @location(3) place: vec2<f32>,
    @location(4) @interpolate(flat) cell: vec2<f32>,
}

@vertex
fn vertex(in: Vertex) -> Varyings {
    let part = get_tag(in.instance_index);
    var out: Varyings;
    out.part = part;
    @if(TRACED) {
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
    if part == 0u {
        let corner = sea_corner(u32(in.position.z), in.position.x);
        out.rest = corner.xy;
        out.world = raise(corner.xy, corner.z);
    } else {
        let p = sea.patches[part - 1u];
        let across = vec2(p.astern.y, -p.astern.x);
        let place = (in.position.xz * 2.0 - 1.0) * p.half_size;
        let cell = 2.0 * p.half_size / PATCH_CELLS;
        out.rest = p.center + across * place.x + p.astern * place.y;
        out.world = raise(out.rest, max(cell.x, cell.y));
        // At its edge the patch follows the sea's coarse triangles, so that the two meet.
        let fine = smoothstep(0.0, 5.0, inside_patches(out.rest));
        if fine < 1.0 {
            out.world = mix(sea_surface(out.rest), out.world, fine);
        }
    }
    out.position = position_world_to_clip(out.world);
    return out;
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
    if all(off == vec2(0.0)) || size == 0.0 || (in.part == 0u && in.cell.x == f32(sea.rings.sectors) - 1.0) {
        return in.world;
    }
    // How many pixels to move, so that the place in the mesh changes by `off`.
    return in.world + (world_x * cross2(off, y) + world_y * cross2(x, off)) / size;
}

/// Where the real waves carry the water that rests at `rest`. Waves too short for corners `spacing`
/// apart would turn into noise, so they fade into the shading.
fn raise(rest: vec2<f32>, spacing: f32) -> vec3<f32> {
    var world = vec3(rest.x, sea.level, rest.y);
    for (var i = 0u; i < sea.real_end; i++) {
        let w = sea.waves[i];
        let drawn = 1.0 - smoothstep(1.4, 2.4, w.k * spacing);
        let angle = w.k * dot(w.direction, rest) + w.phase;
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
fn sea_surface(rest: vec2<f32>) -> vec3<f32> {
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
    return raise(a.xy, a.z) * (1.0 - to_third - to_d) + raise(d.xy, d.z) * to_d + raise(third.xy, third.z) * to_third;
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

/// Traced water draws all of the sea by itself.
@if(TRACED)
fn covered_by_patch(in: Varyings) -> bool {
    return false;
}

/// The sea leaves out what a patch draws, except for a seam where both draw nearly the same surface. With a
/// seam of only 0.1 m, about one pixel in six million stayed empty.
@if(!TRACED)
fn covered_by_patch(in: Varyings) -> bool {
    return in.part == 0u && inside_patches(in.rest) > 0.5;
}

// ---------------------------------------------------------------- Spyglass

/// Triangles as small as a pixel of a spyglass would take a million of them. So there each pixel follows its
/// own ray to the waves, and gets exact water. That also holds still however the camera moves.
@if(TRACED)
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
@if(TRACED)
fn real_water(at: vec2<f32>, sideways: ptr<function, vec2<f32>>) -> vec3<f32> {
    var height = 0.0;
    var slope = vec2(0.0);
    // Waves carry water sideways, so the water found here rests somewhere else. Each round comes several
    // times closer, starting from the last answer.
    var left = vec2(0.0);
    for (var round = 0; round < 2; round++) {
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
    hit.above = start >= sea.top || (start > -sea.top && start > real_water(eye.xz, &sideways).x);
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
        var water = real_water(eye.xz + t * ray.xz, &sideways);
        var gap = height + t * climb - up * water.x;
        // Beside a hull, water has to be right to 5 cm at any distance.
        let close = clamp(0.2 * sea.pixel * t, 0.001, 0.02);
        if gap < -close {
            // The least step below went through the surface. Halves the way back until it is found.
            var under = t;
            for (var half = 0; half < 24 && abs(gap) > close; half++) {
                t = 0.5 * (before + under);
                gap = height + t * climb - up * real_water(eye.xz + t * ray.xz, &sideways).x;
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
            water = real_water(at, &sideways);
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
    // Out of steps or past the end of the sea. Nothing is better than water in a wrong place.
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

/// Finds the first water a ray meets, between the points that `view_grid.wesl` worked out for this picture.
@if(GRID)
fn trace(eye: vec3<f32>, ray: vec3<f32>) -> Hit {
    var hit = Hit(false, true, eye, eye.xz, vec2(0.0), 0u, 0.0, 0.0);
    let side = points[grid.first_ring].side;
    hit.above = side >= 0.0;
    if side == 0.0 {
        return hit;
    }
    // The ray runs along one spoke, or between two.
    let flat_part = max(length(ray.xz), 1e-7);
    var turn = atan2(cross2(grid.ahead, ray.xz), dot(grid.ahead, ray.xz)) - grid.first_angle;
    turn = clamp(turn / grid.step, 0.0, f32(grid.spokes) - 1.001);
    let row = u32(turn) * grid.rings;
    let climb = side * ray.y / flat_part;
    // The first ring where water rises to the ray.
    var ring = grid.first_ring;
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
    for (; ring < grid.rings - 1u; ring++) {
        // It may rise to the ray only beside it, so this looks closer, and further on if there is nothing.
        if climbs[row + ring].x < climb {
            continue;
        }
        let r = ring_radius(ring);
        let size = ring_radius(ring + 1u) - r;
        let near = ring_water(ring, turn);
        let far = ring_water(ring + 1u, turn);
        // How far the water is above the ray, times `flat_part`, as a curve like the above.
        let scale = side * flat_part;
        let gap_a = scale * near.height.x - start - side * ray.y * r;
        let gap_b = scale * far.height.x - start - side * ray.y * (r + size);
        let gap_da = scale * near.rise.x * size - side * ray.y * size;
        let gap_db = scale * far.rise.x * size - side * ray.y * size;
        let x = first_rise(gap_a, gap_da, gap_b, gap_db);
        if x > 1.0 {
            continue;
        }
        let height = curve(near.height.x, near.rise.x * size, far.height.x, far.rise.x * size, x);
        let turned = curve(near.height.y, near.rise.y * size, far.height.y, far.rise.y * size, x).x;
        let place = r + x * size;
        let along = ray.xz / flat_part;
        hit.found = true;
        hit.world = vec3(eye.xz + place * along, grid.level + height.x).xzy;
        hit.slope = along * (height.y / size) + vec2(-along.y, along.x) * (turned / max(place, 0.01));
        hit.ring = ring;
        hit.between = x;
        hit.turn = turn;
        // Beside a hull, water has to be right to 5 cm at any distance.
        if place > 100.0 && near_a_hull(hit.world) {
            var sideways = mix_points(hit).moved;
            var t = place / flat_part;
            for (var i = 0; i < 3; i++) {
                let water = real_water(eye.xz + t * ray.xz, &sideways);
                let gap = eye.y + t * ray.y - grid.level - water.x;
                t += clamp(gap / max(dot(water.yz, ray.xz) - ray.y, 0.01), -5.0, 5.0);
            }
            hit.world = eye + t * ray;
        }
        hit.rest = hit.world.xz - mix_points(hit).moved;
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

@if(GRID)
fn near_a_hull(world: vec3<f32>) -> bool {
    for (var i = 0u; i < sea.hull_count; i++) {
        let p = (sea.hulls[i].ship_from_render * vec4(world, 1.0)).xyz;
        if hull_distance(i, p.xz) < 6.0 {
            return true;
        }
    }
    return false;
}

@if(GRID)
struct Mixed {
    moved: vec2<f32>,
    slope: vec2<f32>,
    hidden: f32,
    crest: f32,
}

/// What is mixed evenly between the four points around a hit.
@if(GRID)
fn mix_points(hit: Hit) -> Mixed {
    let near = ring_water(hit.ring, hit.turn);
    let far = ring_water(hit.ring + 1u, hit.turn);
    let share = vec4((1.0 - hit.between) * vec2(1.0 - near.between, near.between), hit.between * vec2(1.0 - far.between, far.between));
    let at = array(near.a, near.b, far.a, far.b);
    var out = Mixed(vec2(0.0), vec2(0.0), 0.0, 0.0);
    var looks = vec2(0.0);
    for (var i = 0u; i < 4u; i++) {
        var place = at;
        let point = points[place[i]];
        out.moved += share[i] * unpack2x16float(point.moved);
        out.slope += share[i] * unpack2x16float(point.slope);
        looks += share[i] * unpack2x16float(point.looks);
    }
    out.hidden = looks.x;
    out.crest = looks.y;
    return out;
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
@if(TRACED)
fn reach(hit: Hit, eye: vec3<f32>, ray: vec3<f32>, turn: vec3<f32>) -> vec2<f32> {
    let normal = normalize(vec3(-hit.slope.x, 1.0, -hit.slope.y));
    let facing_us = min(dot(normal, ray), -0.01);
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

/// `dx` and `dy` are how far one pixel reaches over the water, `away` how far it is from the eye. `start` holds what
/// is already known of the real waves.
fn surface(rest: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>, away: f32, start: Surface) -> Surface {
    // Gusts make some patches rougher than others.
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
    let edges = exp(-pow((frayed - 0.8 * wide) / (0.3 * wide), 2.0));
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
    let from_bow = behind + half_length;
    let torn = noise(place, 0.5) * 0.6 + noise(place, 0.125) * 0.8;
    let bubbly = 0.6 + 0.5 * noise(place, 0.25);
    if going <= 0.0 || from_bow < 0.0 {
        return Wake(saturate(lace * (0.35 + 0.85 * torn)), saturate(churned * bubbly), vec2(0.0));
    }

    // At the bow the water is pushed up and breaks. It peels off sideways and dies down along the hull.
    let pushed = exp(-from_bow / (1.0 + 0.9 * speed)) * exp(-hull / (0.25 + 0.16 * speed));
    let peeled = hull - 0.2 * from_bow;
    let curl = exp(-peeled * peeled / (0.15 + 0.03 * from_bow)) * exp(-from_bow / (2.0 * speed)) * step(hull, 900.0);
    let from_stern = behind - half_length;
    let milky = saturate(max(churned, going * 0.8 * pushed)) * bubbly;
    let foam = max(going * max(1.25 * pushed, 0.75 * curl), lace) * (0.35 + 0.85 * torn);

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
    let slope = arm_dir * 0.34 * on_arm * cos(arm_phase)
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

// ---------------------------------------------------------------- Picture

@if(!PREPASS_PIPELINE)
struct Picture {
    @location(0) color: vec4<f32>,
    @if(TRACED)
    @builtin(frag_depth) depth: f32,
}

@if(!PREPASS_PIPELINE)
@fragment
fn fragment(seen: Varyings, @builtin(front_facing) facing_us: bool) -> Picture {
    var in = seen;
    var front = facing_us;
    var picture: Picture;
    @if(!TRACED) {
        in.world = back_into_cell(seen);
    }
    @if(!TRACED)
    let dx = dpdx(in.rest);
    @if(!TRACED)
    let dy = dpdy(in.rest);
    @if(TRACED)
    let ray = normalize(in.world - view.world_position);
    @if(TRACED)
    let turn_x = dpdx(ray);
    @if(TRACED)
    let turn_y = dpdy(ray);
    @if(TRACED)
    let hit = trace(view.world_position, ray);
    @if(TRACED)
    let dx = reach(hit, view.world_position, ray, turn_x);
    @if(TRACED)
    let dy = reach(hit, view.world_position, ray, turn_y);
    @if(TRACED) {
        if !hit.found {
            discard;
        }
        in.world = hit.world;
        in.rest = hit.rest;
        front = hit.above;
        picture.depth = traced_depth(hit.world);
    }
    let ships = check_ships(in.world);
    if ships.inside || covered_by_patch(in) {
        @if(!KEEP_EVERY_PIXEL)
        discard;
    }
    if sea.show_depth != 0u {
        // `water_depth` in `mod.rs` puts these together again.
        let depth = -(view.view_from_world * vec4(in.world, 1.0)).z / 32.0;
        let part = fract(depth) * 32.0;
        picture.color = vec4(floor(depth), floor(part), fract(part), 100.0);
        return picture;
    }

    var start = Surface(vec2(0.0), 0.0, 0.0, 0.0, 0.0);
    @if(GRID) {
        let mixed = mix_points(hit);
        start.slope = seen_slope(hit, mixed, view.world_position, dx, dy);
        start.hidden = mixed.hidden;
        start.crest = mixed.crest;
    }
    let water = surface(in.rest, dx, dy, distance(in.world, view.world_position), start);
    let pixel = sqrt(length(dx) * length(dy));
    let passed = wakes(in.world.xz, ships.distance, pixel);
    var slope = water.slope + passed.slope;
    let to_eye = calculate_view(vec4(in.world, 1.0), false);
    let windy = sea.windy != 0u;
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
        let soft = 1.0 + sqrt(lost);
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
    picture.color = main_pass_post_lighting_processing(pbr, light);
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
    }
    if covered_by_patch(in) || check_ships(in.world).inside {
        @if(!KEEP_EVERY_PIXEL)
        discard;
    }
    var out: PrepassOutput;
    @if(TRACED) {
        out.depth = prepass_depth(in.world);
    }
    @if(NORMAL_PREPASS)
    out.normal = vec4(normal * sign(normal.y) * 0.5 + 0.5, 1.0);
    @if(MOTION_VECTOR_PREPASS) {
        // Treats the water as standing still, so only the camera's own motion counts.
        let now = view.unjittered_clip_from_world * vec4(in.world, 1.0);
        let before = previous_view_uniforms.unjittered_clip_from_world * vec4(in.world, 1.0);
        out.motion = (now.xy / now.w - before.xy / before.w) * vec2(0.5, -0.5);
    }
    return out;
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
    if !hit.found || check_ships(hit.world).inside {
        discard;
    }
    return prepass_depth(hit.world);
}

@if(PREPASS_PIPELINE && !PREPASS_FRAGMENT && !TRACED)
@fragment
fn fragment(in: Varyings) {
    if covered_by_patch(in) || check_ships(in.world).inside {
        @if(!KEEP_EVERY_PIXEL)
        discard;
    }
}
