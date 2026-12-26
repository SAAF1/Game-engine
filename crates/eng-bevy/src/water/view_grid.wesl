// Works out a wind's sea once per picture, on spokes around the eye. See `view_grid.rs`.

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
    /// 1 if the eye is above water or else -1. Only in the first ring in view.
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

    // How far a pixel reaches over flat water here.
    let up = grid.eye.y - grid.level;
    let away = sqrt(r * r + up * up);
    let wide = grid.pixel * away;
    let long = min(wide * away / max(abs(up), 0.5), 0.3 * away);

    // Waves carry water sideways, so the water found here rests somewhere else. This guesses where, and then
    // each round corrects the guess by how much nearby water is carried differently.
    var rest = at;
    var moved = vec2(0.0);
    var stretch = vec3(0.0);
    for (var i = 0u; i < grid.waves; i++) {
        let w = waves[i];
        let d = w.direction;
        let angle = w.k * dot(d, rest) + w.phase;
        let size = drawn_share(w.k, spacing) * w.sideways;
        moved += d * (size * cos(angle));
        stretch -= vec3(d.x * d.x, d.x * d.y, d.y * d.y) * (size * w.k * sin(angle));
    }
    rest += solve(stretch, at - rest - moved);

    var height = 0.0;
    var slope = vec2(0.0);
    var bend = vec3(0.0);
    // How the stretch changes along x, x, x; x, x, z; x, z, z; z, z, z.
    var change = vec4(0.0);
    var seen_slope = vec2(0.0);
    var seen_stretch = vec3(0.0);
    var hidden = 0.0;
    var crest = 0.0;
    var motion = vec3(0.0);
    var off = vec2(0.0);
    // Once is enough, except where huge waves carry the water many metres.
    for (var round = 0; round < 4; round++) {
        height = 0.0;
        slope = vec2(0.0);
        bend = vec3(0.0);
        moved = vec2(0.0);
        stretch = vec3(0.0);
        change = vec4(0.0);
        seen_slope = vec2(0.0);
        seen_stretch = vec3(0.0);
        hidden = 0.0;
        crest = 0.0;
        motion = vec3(0.0);
        for (var i = 0u; i < grid.waves; i++) {
            let w = waves[i];
            let d = w.direction;
            let angle = w.k * dot(d, rest) + w.phase;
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
            hidden += 0.5 * steep * steep * (1.0 - seen * seen);
            crest += steep * s;
            // Deep water waves: the square of the angular frequency is gravity times `k`.
            motion += sqrt(9.81 * w.k) * vec3(size * s * d.x, -a * c, size * s * d.y);
        }
        off = solve(stretch, at - rest - moved);
        if dot(off, off) < 0.01 || round == 3 {
            break;
        }
        rest += off;
    }
    // The last correction, small enough to be worked out from slopes.
    height += dot(slope, off);
    slope += vec2(bend.x * off.x + bend.y * off.y, bend.y * off.x + bend.z * off.y);
    stretch += vec3(
        change.x * off.x + change.y * off.y,
        change.y * off.x + change.z * off.y,
        change.z * off.x + change.w * off.y,
    );
    rest += off;

    // From water at rest to water where it is now.
    let tilt = solve(stretch, slope);
    let bent = bend - vec3(
        tilt.x * change.x + tilt.y * change.y,
        tilt.x * change.y + tilt.y * change.z,
        tilt.x * change.z + tilt.y * change.w,
    );
    let a = solve(stretch, along);
    let b = solve(stretch, across);
    let both = a.x * (bent.x * b.x + bent.y * b.y) + a.y * (bent.y * b.x + bent.z * b.y);

    var out: Point;
    out.height = vec4(height, dot(tilt, along), r * dot(tilt, across), r * both + dot(tilt, across));
    out.moved = pack2x16float(at - rest);
    out.slope = pack2x16float(solve(seen_stretch, seen_slope));
    out.looks = pack2x16float(vec2(hidden, crest));
    out.side = 0.0;
    points[id.y * grid.rings + ring] = out;
    motions[id.y * grid.rings + ring] = vec4(
        pack2x16float(along - solve(stretch, along)),
        pack2x16float(r * (across - solve(stretch, across))),
        pack2x16float(motion.xy),
        pack2x16float(vec2(motion.z, 0.0)),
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

/// Along one spoke at a time, because each cell needs the one before it.
@compute @workgroup_size(16)
fn work_out_climbs(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x + 1u >= grid.spokes {
        return;
    }
    let above = grid.eye.y - grid.level;
    let side = grid.side;
    points[id.x * grid.rings].side = side;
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
