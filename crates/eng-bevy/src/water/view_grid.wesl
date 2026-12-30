// Works out a wind's sea once per picture, on spokes around the eye. See `view_grid.rs`.

import super::rise::{Rises, RISE_REACH, STATIONS, rise_at, rise_station, unevenness};

struct Wave {
    direction: vec2<f32>,
    k: f32,
    phase: f32,
    amplitude: f32,
    sideways: f32,
    groups: vec2<f32>,
}

/// The same as in `water.wesl`, filled in by `view_grid.rs`.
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
    rises: Rises,
}

/// The same as in `water.wesl`. The middle three are two small numbers each.
struct Point {
    /// Height above the sea's middle level. Then how it changes along the spoke, per radian across the
    /// spokes, and with both.
    height: vec4<f32>,
    /// How far the waves have carried this water sideways.
    moved: u32,
    /// Its slope, as far as a pixel can see it.
    slope: u32,
    /// Slope variance too small to see, and steepness at crests.
    looks: u32,
    /// 1 if the eye is above water or else -1.
    side: f32,
}

@group(0) @binding(0) var<uniform> grid: Grid;
@group(0) @binding(1) var<uniform> waves: array<Wave, 128>;
@group(0) @binding(2) var<storage, read_write> points: array<Point>;
/// For each cell, the steepest that a line from the eye to any of its water can climb. Then the steepest of all
/// cells up to there.
@group(0) @binding(3) var<storage, read_write> climbs: array<vec2<f32>>;
/// How `moved` changes along the spoke, and per radian across the spokes. Then how fast the water moves, x and y,
/// then z, in m/s. Two small numbers each.
@group(0) @binding(4) var<storage, read_write> motions: array<vec4<u32>>;

/// One size of the tiles in `kept.rs`, which has the same.
struct Level {
    corner: vec2<f32>,
    spacing: f32,
    until: f32,
    /// Start, width and depth.
    table: vec3<u32>,
    waves: u32,
    crests: f32,
}

struct Kept {
    levels: array<Level, 12>,
    waves: array<Wave, 128>,
    largest: vec2<f32>,
    count: u32,
    jobs: u32,
    sharp: f32,
}

@group(0) @binding(5) var<uniform> kept: Kept;
/// What the waves add up to at the nodes of all tiles, at two moments. Then, for each ring, where the three boxes
/// of `work_out_slopes` start and end. Then what `work_out_hidden` finds.
@group(0) @binding(6) var<storage, read_write> nodes: array<vec2<u32>>;
@group(0) @binding(7) var<storage, read> table: array<vec4<u32>>;
/// Slopes added up along each spoke.
@group(0) @binding(8) var<storage, read_write> sums: array<vec2<f32>>;

/// The same numbers are in `kept.rs`.
const CELLS: u32 = 8u;
const NODES: u32 = 81u;
const SPREAD: u32 = 24576u * NODES * 6u;
const HIDDEN: u32 = SPREAD + 3u * 8192u;
const HIDDEN_RINGS: u32 = 128u;
const HIDDEN_SPOKES: u32 = 32u;

fn radius(ring: u32) -> f32 {
    return grid.radii[ring / 4u][ring % 4u];
}

/// How many spokes further the next one is that this ring uses.
fn stride(ring: u32) -> u32 {
    return 1u << countOneBits(dot(vec4<u32>(vec4(ring) < grid.sparse), vec4(1u, 2u, 4u, 8u)));
}

fn spoke(number: u32) -> vec2<f32> {
    let angle = grid.first_angle + f32(number) * grid.step;
    let c = cos(angle);
    let s = sin(angle);
    return vec2(grid.ahead.x * c - grid.ahead.y * s, grid.ahead.y * c + grid.ahead.x * s);
}

/// Waves too short for points `spacing` apart would turn into noise. `drawn_share` in `view_grid.rs` is the same.
fn drawn_share(k: f32, spacing: f32) -> f32 {
    return 1.0 - smoothstep(2.0, 3.0, k * spacing);
}

/// All waves added up at one place at rest, and how that changes with the place.
struct Sum {
    /// Whether the nodes around it are there.
    known: bool,
    height: f32,
    slope: vec2<f32>,
    /// Along x twice, x and z, and z twice.
    bend: vec3<f32>,
    moved: vec2<f32>,
    stretch: vec3<f32>,
    /// How the stretch changes along x, x, x; x, x, z; x, z, z; z, z, z.
    change: vec4<f32>,
    motion: vec3<f32>,
}

/// How much two neighbouring nodes count along one direction: value and slope of one, then of the other.
/// Then the same for the first and the second derivative.
fn curve(t: f32) -> array<vec4<f32>, 3> {
    let u = 1.0 - t;
    return array(
        vec4(u * u * (1.0 + 2.0 * t), t * u * u, t * t * (3.0 - 2.0 * t), -t * t * u),
        vec4(-6.0 * t * u, u * (1.0 - 3.0 * t), 6.0 * t * u, t * (3.0 * t - 2.0)),
        vec4(12.0 * t - 6.0, 6.0 * t - 4.0, 6.0 - 12.0 * t, 6.0 * t - 2.0),
    );
}

/// Reads the nodes of a level. `whole` also finds everything that only the last look needs.
fn kept_sum(at: vec2<f32>, level: u32, whole: bool) -> Sum {
    var sum: Sum;
    let size = kept.levels[level].spacing;
    let place = (at - kept.levels[level].corner) / size;
    let cell = vec2<i32>(floor(place));
    let corner = kept.levels[level].table;
    let tile = cell / i32(CELLS);
    if any(cell < vec2(0)) || any(tile >= vec2<i32>(corner.yz)) {
        return sum;
    }
    let entry = table[corner.x + u32(tile.y) * corner.y + u32(tile.x)];
    if entry.x == 0xffffffffu {
        return sum;
    }
    sum.known = true;
    let share = bitcast<f32>(entry.y);
    let within = vec2<u32>(cell - tile * i32(CELLS));
    let first = (entry.x * NODES + within.y * (CELLS + 1u) + within.x) * 6u;
    let t = place - floor(place);
    let x = curve(t.x);
    let z = curve(t.y);
    let scale = vec4(1.0, size, size, size * size);
    for (var i = 0u; i < 4u; i++) {
        let side = vec2(i & 1u, i >> 1u);
        let node = first + (side.y * (CELLS + 1u) + side.x) * 6u;
        let a = array(nodes[node], nodes[node + 1u], nodes[node + 2u]);
        let b = array(nodes[node + 3u], nodes[node + 4u], nodes[node + 5u]);
        let c = 2u * side;
        // For the node's value, its slopes along x and z, and how those change along the other.
        let wx = vec2(x[0][c.x], x[0][c.x + 1u]);
        let wz = vec2(z[0][c.y], z[0][c.y + 1u]);
        let dx = vec2(x[1][c.x], x[1][c.x + 1u]);
        let dz = vec2(z[1][c.y], z[1][c.y + 1u]);
        let here = vec4(wx.x * wz.x, wx.y * wz.x, wx.x * wz.y, wx.y * wz.y) * scale;
        let along_x = vec4(dx.x * wz.x, dx.y * wz.x, dx.x * wz.y, dx.y * wz.y) * scale;
        let along_z = vec4(wx.x * dz.x, wx.y * dz.x, wx.x * dz.y, wx.y * dz.y) * scale;

        let ways_a = vec3(unpack2x16snorm(a[0].x), unpack2x16snorm(a[0].y).x);
        let ways_b = vec3(unpack2x16snorm(b[0].x), unpack2x16snorm(b[0].y).x);
        let ways = mix(ways_a, ways_b, share) * kept.largest.xyy;
        let bends = mix(
            vec4(unpack2x16float(a[1].y), unpack2x16float(a[2].x)),
            vec4(unpack2x16float(b[1].y), unpack2x16float(b[2].x)),
            share,
        );
        let mixed = mix(unpack2x16float(a[2].y), unpack2x16float(b[2].y), share);
        let moved_x = vec4(ways.y, bends.y, bends.z, mixed.x);
        let moved_z = vec4(ways.z, bends.z, bends.w, mixed.y);
        sum.moved += vec2(dot(here, moved_x), dot(here, moved_z));
        sum.stretch += vec3(dot(along_x, moved_x), dot(along_z, moved_x), dot(along_z, moved_z));
        if !whole {
            continue;
        }
        let ddx = vec2(x[2][c.x], x[2][c.x + 1u]);
        let ddz = vec2(z[2][c.y], z[2][c.y + 1u]);
        let along_xx = vec4(ddx.x * wz.x, ddx.y * wz.x, ddx.x * wz.y, ddx.y * wz.y) * scale;
        let along_xz = vec4(dx.x * dz.x, dx.y * dz.x, dx.x * dz.y, dx.y * dz.y) * scale;
        let along_zz = vec4(wx.x * ddz.x, wx.y * ddz.x, wx.x * ddz.y, wx.y * ddz.y) * scale;
        let height = vec4(ways.x, mix(unpack2x16float(a[1].x), unpack2x16float(b[1].x), share), bends.x);
        sum.height += dot(here, height);
        sum.slope += vec2(dot(along_x, height), dot(along_z, height));
        sum.bend += vec3(dot(along_xx, height), dot(along_xz, height), dot(along_zz, height));
        sum.change += vec4(dot(along_xx, moved_x), dot(along_xz, moved_x), dot(along_xz, moved_z), dot(along_zz, moved_z));
        let even = select(1.0 - t.x, t.x, side.x == 1u) * select(1.0 - t.y, t.y, side.y == 1u);
        sum.motion += even * (ways_b - ways_a).yxz;
    }
    // All of these so far were for steps of one node.
    sum.stretch /= size;
    sum.slope /= size;
    sum.bend /= size * size;
    sum.change /= size * size;
    sum.motion *= bitcast<f32>(entry.z) * kept.largest.yxy;
    return sum;
}

/// Adds up the waves at the nodes of one tile for one moment.
@compute @workgroup_size(9, 9)
fn work_out_nodes(@builtin(workgroup_id) job: vec3<u32>, @builtin(local_invocation_id) id: vec3<u32>) {
    let what = table[kept.jobs + 2u * job.x];
    let corner = bitcast<vec3<f32>>(table[kept.jobs + 2u * job.x + 1u].xyz);
    let size = kept.levels[what.y].spacing;
    let at = corner.xy + size * vec2<f32>(id.xy);
    var ways = vec3(0.0);
    var slope = vec2(0.0);
    var mixed = vec3(0.0);
    var stretch = vec3(0.0);
    for (var i = 0u; i < kept.levels[what.y].waves; i++) {
        let w = kept.waves[i];
        let d = w.direction;
        // Deep water waves: the square of the angular frequency is gravity times `k`.
        let angle = w.k * dot(d, at) + w.phase - sqrt(9.81 * w.k) * corner.z;
        let s = sin(angle);
        let c = cos(angle);
        let drawn = drawn_share(w.k, size);
        let a = drawn * w.amplitude;
        let b = drawn * w.sideways;
        ways += vec3(a * s, b * c * d);
        slope += d * (a * w.k * c);
        stretch -= vec3(d.x * d.x, d.x * d.y, d.y * d.y) * (b * w.k * s);
        mixed -= d.x * d.y * w.k * w.k * vec3(a * s, b * c * d);
    }
    let scaled = ways / kept.largest.xyy;
    let node = ((what.x >> 1u) * NODES + id.y * (CELLS + 1u) + id.x) * 6u + (what.x & 1u) * 3u;
    nodes[node] = vec2(pack2x16snorm(scaled.xy), pack2x16snorm(vec2(scaled.z, 0.0)));
    nodes[node + 1u] = vec2(pack2x16float(slope), pack2x16float(vec2(mixed.x, stretch.x)));
    nodes[node + 2u] = vec2(pack2x16float(stretch.yz), pack2x16float(mixed.yz));
}

/// How far a pixel reaches across and along the line of sight, over flat water at a distance `r`.
fn pixel_reach(r: f32) -> vec2<f32> {
    let up = grid.eye.y - grid.level;
    let away = sqrt(r * r + up * up);
    let wide = grid.pixel * away;
    return vec2(wide, min(wide * away / max(abs(up), 0.5), 0.3 * away));
}

/// The level that a ring reads, or `kept.count` where it is flat.
fn level_at(r: f32) -> u32 {
    var level = 0u;
    while level < kept.count && r >= kept.levels[level].until {
        level++;
    }
    return level;
}

/// Slope variance that no pixel can see depends only on distance and direction, and changes slowly with both.
@compute @workgroup_size(8, 8)
fn work_out_hidden(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x > HIDDEN_RINGS || id.y > HIDDEN_SPOKES {
        return;
    }
    let r = radius(id.x * (grid.rings - 1u) / HIDDEN_RINGS);
    let along = spoke(id.y * (grid.spokes - 1u) / HIDDEN_SPOKES);
    let across = vec2(-along.y, along.x);
    let reach = pixel_reach(r);
    let level = level_at(r);
    var hidden = 0.0;
    for (var i = 0u; i < grid.waves; i++) {
        let w = kept.waves[i];
        var drawn = 0.0;
        if level < kept.count {
            drawn = drawn_share(w.k, kept.levels[level].spacing);
        }
        let step = w.k * vec2(dot(w.direction, across), dot(w.direction, along)) * reach;
        let seen = drawn * exp(-0.7 * dot(step, step));
        let steep = w.k * w.amplitude;
        hidden += 0.5 * steep * steep * (1.0 - seen * seen);
    }
    nodes[HIDDEN + id.y * (HIDDEN_RINGS + 1u) + id.x] = vec2(bitcast<u32>(hidden), 0u);
}

fn hidden_at(ring: u32, number: u32) -> f32 {
    let place = vec2(f32(ring), f32(number)) * vec2(f32(HIDDEN_RINGS), f32(HIDDEN_SPOKES))
        / vec2(f32(grid.rings - 1u), f32(grid.spokes - 1u));
    let cell = min(vec2<u32>(place), vec2(HIDDEN_RINGS - 1u, HIDDEN_SPOKES - 1u));
    let t = place - vec2<f32>(cell);
    let start = HIDDEN + cell.y * (HIDDEN_RINGS + 1u) + cell.x;
    let next = start + HIDDEN_RINGS + 1u;
    let near = mix(bitcast<f32>(nodes[start].x), bitcast<f32>(nodes[start + 1u].x), t.x);
    let far = mix(bitcast<f32>(nodes[next].x), bitcast<f32>(nodes[next + 1u].x), t.x);
    return mix(near, far, t.y);
}

/// The place of a distance among the rings.
fn ring_at(r: f32) -> f32 {
    var low = 0u;
    var high = grid.rings - 1u;
    while high - low > 1u {
        let middle = (low + high) / 2u;
        if radius(middle) <= r {
            low = middle;
        } else {
            high = middle;
        }
    }
    let from_here = radius(low);
    return f32(low) + clamp((r - from_here) / max(radius(high) - from_here, 1e-4), 0.0, 1.0);
}

/// Three boxes on top of each other are nearly a bell. These are their half widths, for a bell of width 1.
const BOXES: vec3<f32> = vec3(0.9, 1.5, 2.0);
/// What a pixel's reach makes of a wave, `exp(-0.7 x²)`, is such a bell this many times as wide.
const BELL: f32 = 1.18;

@compute @workgroup_size(64)
fn work_out_spread(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x >= grid.rings {
        return;
    }
    let r = radius(id.x);
    let wide = BELL * pixel_reach(r).y * BOXES;
    for (var i = 0u; i < 3u; i++) {
        nodes[SPREAD + 3u * id.x + i] = bitcast<vec2<u32>>(vec2(ring_at(r - wide[i]), ring_at(r + wide[i])));
    }
}

/// Slopes added up along a spoke as far as a place among the rings.
fn slopes_until(number: u32, place: f32) -> vec2<f32> {
    let ring = min(u32(place), grid.rings - 2u);
    let start = number * grid.rings + ring;
    return mix(sums[start], sums[start + 1u], place - f32(ring));
}

fn radius_at(place: f32) -> f32 {
    let ring = min(u32(place), grid.rings - 2u);
    return mix(radius(ring), radius(ring + 1u), place - f32(ring));
}

/// Replaces the slope of each point by what a pixel sees, the mean over all water it covers.
@compute @workgroup_size(8, 8)
fn work_out_slopes(@builtin(global_invocation_id) id: vec3<u32>) {
    let ring = id.x;
    if ring >= grid.rings || id.y >= grid.spokes || id.y % stride(ring) != 0u {
        return;
    }
    let r = radius(ring);
    let gap = r - radius(max(ring, 1u) - 1u);
    let blur = smoothstep(0.4, 1.0, BELL * pixel_reach(r).y / max(gap, 1e-4));
    if blur == 0.0 {
        return;
    }
    var mean = vec2(0.0);
    for (var i = 0u; i < 3u; i++) {
        let ends = bitcast<vec2<f32>>(nodes[SPREAD + 3u * ring + i]);
        let width = max(radius_at(ends.y) - radius_at(ends.x), 1e-4);
        mean += (slopes_until(id.y, ends.y) - slopes_until(id.y, ends.x)) / (3.0 * width);
    }
    let at = id.y * grid.rings + ring;
    points[at].slope = pack2x16float(mix(unpack2x16float(points[at].slope), mean, blur));
}

/// What light and foam need of all waves.
struct Seen {
    /// The slope, as far as a pixel can see it, or (0, 0) if `work_out_slopes` finds it.
    slope: vec2<f32>,
    stretch: vec3<f32>,
    /// Slope variance too small to see, and steepness at crests.
    hidden: f32,
    crest: f32,
}

/// Adds up all waves for the water that is at `at` now, and finds where it rests.
fn direct_sum(
    at: vec2<f32>,
    spacing: f32,
    along: vec2<f32>,
    reach: vec2<f32>,
    rest: ptr<function, vec2<f32>>,
    looks: ptr<function, Seen>,
) -> Sum {
    let across = vec2(-along.y, along.x);
    let wide = reach.x;
    let long = reach.y;
    // Waves carry water sideways, so the water found here rests somewhere else. This guesses where, and then
    // each round corrects the guess by how much nearby water is carried differently.
    var moved = vec2(0.0);
    var stretch = vec3(0.0);
    for (var i = 0u; i < grid.waves; i++) {
        let w = waves[i];
        let d = w.direction;
        let angle = w.k * dot(d, *rest) + w.phase;
        let size = drawn_share(w.k, spacing) * w.sideways;
        moved += d * (size * cos(angle));
        stretch -= vec3(d.x * d.x, d.x * d.y, d.y * d.y) * (size * w.k * sin(angle));
    }
    *rest += solve(stretch, at - *rest - moved);

    var height = 0.0;
    var slope = vec2(0.0);
    var bend = vec3(0.0);
    moved = vec2(0.0);
    stretch = vec3(0.0);
    var change = vec4(0.0);
    var seen_slope = vec2(0.0);
    var seen_stretch = vec3(0.0);
    var motion = vec3(0.0);
    for (var i = 0u; i < grid.waves; i++) {
        let w = waves[i];
        let d = w.direction;
        let angle = w.k * dot(d, *rest) + w.phase;
        let s = sin(angle);
        let c = cos(angle);
        let drawn = drawn_share(w.k, spacing);
        let a = drawn * w.amplitude;
        let size = drawn * w.sideways;
        let squares = vec3(d.x * d.x, d.x * d.y, d.y * d.y);
        height += a * s;
        slope += d * (a * w.k * c);
        bend -= squares * (a * w.k * w.k * s);
        moved += d * (size * c);
        stretch -= squares * (size * w.k * s);
        change -= vec4(squares * d.x, squares.z * d.y) * (size * w.k * w.k * c);

        let step = w.k * vec2(dot(d, across) * wide, dot(d, along) * long);
        let seen = drawn * exp(-0.7 * dot(step, step));
        let steep = w.k * w.amplitude;
        seen_slope += d * (steep * c * seen);
        seen_stretch -= squares * (w.k * w.sideways * s * seen);
        (*looks).hidden += 0.5 * steep * steep * (1.0 - seen * seen);
        (*looks).crest += steep * s;
        // Deep water waves: the square of the angular frequency is gravity times `k`.
        motion += sqrt(9.81 * w.k) * vec3(size * s * d.x, -a * c, size * s * d.y);
    }
    (*looks).slope = seen_slope;
    (*looks).stretch = seen_stretch;
    return Sum(true, height, slope, bend, moved, stretch, change, motion);
}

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

@compute @workgroup_size(8, 8)
fn work_out_points(@builtin(global_invocation_id) id: vec3<u32>) {
    let ring = id.x;
    if ring >= grid.rings || id.y >= grid.spokes || id.y % stride(ring) != 0u {
        return;
    }
    let r = radius(ring);
    let before = r - radius(max(ring, 1u) - 1u);
    let after = radius(min(ring + 1u, grid.rings - 1u)) - r;
    let spacing = max(max(before, after), r * grid.step * f32(stride(ring)));
    let along = spoke(id.y);
    let across = vec2(-along.y, along.x);
    let at = grid.eye.xz + r * along;

    var rest = at;
    var sum: Sum;
    var seen: Seen;
    let level = level_at(r);
    if level < kept.count {
        // Waves carry water sideways, so the water found here rests somewhere else. This guesses where, and then
        // each round corrects the guess by how much nearby water is carried differently.
        sum = kept_sum(rest, level, false);
        if sum.known {
            rest += solve(sum.stretch, at - rest - sum.moved);
            sum = kept_sum(rest, level, true);
        }
        seen.hidden = hidden_at(ring, id.y);
        seen.crest = -(sum.stretch.x + sum.stretch.z) * kept.sharp * kept.levels[level].crests;
    } else if kept.count > 0u {
        sum.known = true;
        seen.hidden = hidden_at(ring, id.y);
    }
    if !sum.known {
        rest = at;
        // It adds to this.
        seen = Seen();
        sum = direct_sum(at, spacing, along, pixel_reach(r), &rest, &seen);
    }
    var height = sum.height;
    var slope = sum.slope;
    var stretch = sum.stretch;
    let bend = sum.bend;
    let change = sum.change;
    // The last correction, small enough to be worked out from slopes.
    let off = solve(stretch, at - rest - sum.moved);
    height += dot(slope, off);
    slope += vec2(bend.x * off.x + bend.y * off.y, bend.y * off.x + bend.z * off.y);
    stretch += vec3(
        change.x * off.x + change.y * off.y,
        change.y * off.x + change.z * off.y,
        change.z * off.x + change.w * off.y,
    );
    rest += off;

    // From water at rest to water where it is now.
    var tilt = solve(stretch, slope);
    let bent = bend - vec3(
        tilt.x * change.x + tilt.y * change.y,
        tilt.x * change.y + tilt.y * change.z,
        tilt.x * change.z + tilt.y * change.w,
    );
    let a = solve(stretch, along);
    let b = solve(stretch, across);
    let both = a.x * (bent.x * b.x + bent.y * b.y) + a.y * (bent.y * b.x + bent.z * b.y);

    if grid.rises.count > 0u {
        let here = vec3(at.x, grid.level + height, at.y);
        let climbed = risen(here);
        if climbed > 0.0 {
            const STEP: f32 = 0.12;
            let beside = vec2(
                risen(here + vec3(STEP, STEP * tilt.x, 0.0)) - risen(here - vec3(STEP, STEP * tilt.x, 0.0)),
                risen(here + vec3(0.0, STEP * tilt.y, STEP)) - risen(here - vec3(0.0, STEP * tilt.y, STEP)),
            );
            height += climbed;
            tilt += beside / (2.0 * STEP);
        }
    }

    var out: Point;
    out.height = vec4(height, dot(tilt, along), r * dot(tilt, across), r * both + dot(tilt, across));
    out.moved = pack2x16float(at - rest);
    if kept.count > 0u {
        out.slope = pack2x16float(tilt);
    } else {
        out.slope = pack2x16float(solve(seen.stretch, seen.slope));
    }
    out.looks = pack2x16float(vec2(seen.hidden, seen.crest));
    out.side = grid.side;
    points[id.y * grid.rings + ring] = out;
    motions[id.y * grid.rings + ring] = vec4(
        pack2x16float(along - solve(stretch, along)),
        pack2x16float(r * (across - solve(stretch, across))),
        pack2x16float(sum.motion.xy),
        pack2x16float(vec2(sum.motion.z, 0.0)),
    );
}

/// Undoes a stretch: solves (1 + stretch) x = v.
fn solve(stretch: vec3<f32>, v: vec2<f32>) -> vec2<f32> {
    let a = 1.0 + stretch.x;
    let b = stretch.y;
    let c = 1.0 + stretch.z;
    return vec2(c * v.x - b * v.y, a * v.y - b * v.x) / max(a * c - b * b, 0.05);
}

/// A piece of water between four points is a mix of 16 heights, and never leaves the range they span.
/// These are the eight that belong to one ring: at the ring, and then a third of the way to the ring that is
/// `length` further out.
fn eight_heights(ring: u32, number: u32, length: f32) -> array<vec4<f32>, 2> {
    let gap = stride(ring);
    let near = number / gap * gap;
    let a = points[near * grid.rings + ring].height;
    let b = points[(near + gap) * grid.rings + ring].height;
    let turn = f32(gap) * grid.step / 3.0;
    let third = length / 3.0;
    let at = vec4(a.x, a.x + a.z * turn, b.x - b.z * turn, b.x);
    let rise = vec4(a.y, a.y + a.w * turn, b.y - b.w * turn, b.y);
    return array(at, at + rise * third);
}

fn largest(v: vec4<f32>) -> f32 {
    return max(max(v.x, v.y), max(v.z, v.w));
}

/// The unfiltered slope at any spoke, also where a ring leaves it out.
fn tilt_at(ring: u32, number: u32) -> vec2<f32> {
    let gap = stride(ring);
    let near = number / gap * gap;
    let tilt = unpack2x16float(points[near * grid.rings + ring].slope);
    if near == number {
        return tilt;
    }
    let next = unpack2x16float(points[(near + gap) * grid.rings + ring].slope);
    return mix(tilt, next, f32(number - near) / f32(gap));
}

/// Along one spoke at a time, because each sum needs the one before it.
@compute @workgroup_size(16)
fn add_up_slopes(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x >= grid.spokes {
        return;
    }
    var sum = vec2(0.0);
    var before = tilt_at(0u, id.x);
    sums[id.x * grid.rings] = sum;
    for (var ring = 1u; ring < grid.rings; ring++) {
        let here = tilt_at(ring, id.x);
        sum += 0.5 * (radius(ring) - radius(ring - 1u)) * (before + here);
        sums[id.x * grid.rings + ring] = sum;
        before = here;
    }
}

/// Along one spoke at a time, because each cell needs the one before it.
@compute @workgroup_size(16)
fn work_out_climbs(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x + 1u >= grid.spokes {
        return;
    }
    let above = grid.eye.y - grid.level;
    let side = grid.side;
    var most = -1e30;
    for (var ring = 0u; ring + 1u < grid.rings; ring++) {
        let r = radius(ring);
        let length = radius(ring + 1u) - r;
        let places = max(r + length * vec4(0.0, 1.0 / 3.0, 2.0 / 3.0, 1.0), vec4(1e-4));
        let near = eight_heights(ring, id.x, length);
        let far = eight_heights(ring + 1u, id.x, -length);
        let here = max(
            max(largest(side * (near[0] - above) + grid.chop) / places.x, largest(side * (near[1] - above) + grid.chop) / places.y),
            max(largest(side * (far[1] - above) + grid.chop) / places.z, largest(side * (far[0] - above) + grid.chop) / places.w),
        );
        most = max(most, here);
        climbs[id.x * grid.rings + ring] = vec2(here, most);
    }
}
