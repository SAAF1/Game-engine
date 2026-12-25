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
    radii: array<vec4<f32>, 256>,
    eye: vec3<f32>,
    level: f32,
    ahead: vec2<f32>,
    first_angle: f32,
    step: f32,
    first_ring: u32,
    rings: u32,
    spokes: u32,
    waves: u32,
    pixel: f32,
}

/// The same as in `water.wesl`.
struct Point {
    /// Height above the sea's middle level. Then how it changes along the spoke, per radian across the
    /// spokes, and with both.
    height: vec4<f32>,
    /// How far the waves have carried this water sideways, and its slope as far as a pixel can see it.
    moved_and_slope: vec4<f32>,
    /// Slope variance too small to see, steepness at crests, 1 if the eye is above water or else -1, unused.
    looks: vec4<f32>,
}

@group(0) @binding(0) var<uniform> grid: Grid;
@group(0) @binding(1) var<uniform> waves: array<Wave, 128>;
@group(0) @binding(2) var<storage, read_write> points: array<Point>;
/// For each cell, the steepest that a line from the eye to any of its water can climb. Then the steepest of all
/// cells up to there.
@group(0) @binding(3) var<storage, read_write> climbs: array<vec2<f32>>;

fn radius(ring: u32) -> f32 {
    return grid.radii[ring / 4u][ring % 4u];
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
    let ring = grid.first_ring + id.x;
    if ring >= grid.rings || id.y >= grid.spokes {
        return;
    }
    let r = radius(ring);
    let before = r - radius(max(ring, 1u) - 1u);
    let after = radius(min(ring + 1u, grid.rings - 1u)) - r;
    let spacing = max(max(before, after), r * grid.step);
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
    moved = vec2(0.0);
    stretch = vec3(0.0);
    // How the stretch changes along x, x, x; x, x, z; x, z, z; z, z, z.
    var change = vec4(0.0);
    var seen_slope = vec2(0.0);
    var seen_stretch = vec3(0.0);
    var hidden = 0.0;
    var crest = 0.0;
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
    }
    // The last correction, small enough to be worked out from slopes.
    let off = solve(stretch, at - rest - moved);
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
    out.moved_and_slope = vec4(at - rest, solve(seen_stretch, seen_slope));
    // The eye stands on ring 0, which isn't always worked out.
    out.looks = vec4(hidden, crest, 0.0, 0.0);
    points[id.y * grid.rings + ring] = out;
}

/// Undoes a stretch: solves (1 + stretch) x = v.
fn solve(stretch: vec3<f32>, v: vec2<f32>) -> vec2<f32> {
    let a = 1.0 + stretch.x;
    let b = stretch.y;
    let c = 1.0 + stretch.z;
    return vec2(c * v.x - b * v.y, a * v.y - b * v.x) / max(a * c - b * b, 0.05);
}

/// A piece of water between four points is a mix of 16 heights, and never leaves the range they span.
/// These are four of them, along the spoke, for one place across. `part` is 0 to 3.
fn four_heights(ring: u32, number: u32, part: u32, length: f32) -> vec4<f32> {
    let start_at = number * grid.rings + ring;
    let to = start_at + grid.rings;
    let first = select(start_at, to, part >= 2u);
    let turn = (select(0.0, 1.0, part == 1u) - select(0.0, 1.0, part == 2u)) * grid.step / 3.0;
    let near = points[first].height;
    let far = points[first + 1u].height;
    let start = near.xy + near.zw * turn;
    let end = far.xy + far.zw * turn;
    return vec4(start.x, start.x + start.y * length / 3.0, end.x - end.y * length / 3.0, end.x);
}

/// Along one spoke at a time, because each cell needs the one before it.
@compute @workgroup_size(16)
fn work_out_climbs(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x + 1u >= grid.spokes {
        return;
    }
    let above = grid.eye.y - grid.level;
    let side = select(-1.0, 1.0, above >= eye_level());
    points[id.x * grid.rings + grid.first_ring].looks.z = side;
    var most = -1e30;
    for (var ring = grid.first_ring; ring + 1u < grid.rings; ring++) {
        let r = radius(ring);
        let length = radius(ring + 1u) - r;
        let places = max(r + length * vec4(0.0, 1.0 / 3.0, 2.0 / 3.0, 1.0), vec4(1e-4));
        var here = -1e30;
        for (var part = 0u; part < 4u; part++) {
            let climb = side * (four_heights(ring, id.x, part, length) - above) / places;
            here = max(here, max(max(climb.x, climb.y), max(climb.z, climb.w)));
        }
        most = max(most, here);
        climbs[id.x * grid.rings + ring] = vec2(here, most);
    }
}

/// Height of the water above or below the eye.
fn eye_level() -> f32 {
    var rest = grid.eye.xz;
    var height = 0.0;
    for (var round = 0; round < 4; round++) {
        var moved = vec2(0.0);
        height = 0.0;
        for (var i = 0u; i < grid.waves; i++) {
            let w = waves[i];
            let angle = w.k * dot(w.direction, rest) + w.phase;
            height += w.amplitude * sin(angle);
            moved += w.direction * (w.sideways * cos(angle));
        }
        rest = grid.eye.xz - moved;
    }
    return height;
}
