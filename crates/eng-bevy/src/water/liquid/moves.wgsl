// Moves pieces of liquid (MLS-MPM). Every step the pieces give their amount and push to a grid, the grid feels
// gravity and the walls, and the pieces take their new speed from it. See README.md for where the method comes from.
//
// The grid adds up in whole numbers, because graphics cards can't all add fractions from many places at once.

struct Rules {
    cells: vec3<u32>,
    pieces: u32,
    /// What everything in the box feels, in m/s².
    pull: vec3<f32>,
    /// Length of a step in seconds.
    dt: f32,
    /// How the box turns, in its own axes, in rad/s, and how fast that changes.
    turning: vec3<f32>,
    /// Side of a cell in metres.
    cell: f32,
    turning_change: vec3<f32>,
    /// Pieces in a cell of water at rest.
    fill: f32,
    /// The point that it turns round.
    pivot: vec3<f32>,
    /// Speed of sound squared, over `STIFF`. Far less than in water, so that steps can be long.
    spring: f32,
    /// Thickness of the liquid in m²/s.
    thick: f32,
    /// How near to a wall the middle of a piece may come.
    skin: f32,
    /// m/s. Nothing may cross more than one cell in a step.
    fastest: f32,
    unused: f32,
}

struct Piece {
    place: vec3<f32>,
    /// How full the water around it is. 1 at rest.
    full: f32,
    speed: vec3<f32>,
    /// How much of it is air, which is only carried along. Below 0 it is nowhere.
    air: f32,
    /// How the speed changes around it: columns along x, y and z.
    along_x: vec4<f32>,
    along_y: vec4<f32>,
    along_z: vec4<f32>,
}

/// While pieces are added up: amount × speed and amount, in 1/`ONE`. After `push_cells`: speed and fullness, as the
/// bits of a fraction.
struct Sum { x: atomic<i32>, y: atomic<i32>, z: atomic<i32>, amount: atomic<i32> }
struct Cell { x: i32, y: i32, z: i32, amount: i32 }

@group(0) @binding(0) var<uniform> rules: Rules;
@group(0) @binding(1) var<storage, read_write> pieces: array<Piece>;
@group(0) @binding(2) var<storage, read_write> sums: array<Sum>;
@group(0) @binding(2) var<storage, read_write> cells: array<Cell>;
/// Last, how far each cell's middle is from the nearest wall, below zero inside walls. Before that, how strongly and
/// which way the walls around it push back, for a pressure of 1.
@group(0) @binding(3) var<storage, read> walls: array<vec4<f32>>;

/// Leaves room for 2000 pieces × m/s in a cell.
const ONE = 1048576.0;
const STIFF = 7.0;

fn index(at: vec3<i32>) -> u32 {
    let c = vec3<u32>(at);
    return c.x + rules.cells.x * (c.y + rules.cells.y * c.z);
}

/// Shares of the three cells along each axis, nearest first cell first.
fn shares(from_middle: vec3<f32>) -> array<vec3<f32>, 3> {
    let low = 0.5 - from_middle;
    let high = 0.5 + from_middle;
    return array(0.5 * low * low, 0.75 - from_middle * from_middle, 0.5 * high * high);
}

/// Over the density. Water pushes back when it is packed, and doesn't pull when it is torn.
fn pressure(full: f32) -> f32 {
    let packed = clamp(full, 1.0, 1.5);
    return rules.spring * (pow(packed, STIFF) - 1.0) / packed;
}

@compute @workgroup_size(64)
fn clear_cells(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x >= rules.cells.x * rules.cells.y * rules.cells.z { return; }
    cells[id.x] = Cell(0, 0, 0, 0);
}

@compute @workgroup_size(64)
fn give(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x >= rules.pieces { return; }
    let piece = pieces[id.x];
    if piece.air < 0.0 { return; }
    let at = piece.place / rules.cell;
    let middle = floor(at);
    let share = shares(at - middle - 0.5);
    let change = mat3x3<f32>(piece.along_x.xyz, piece.along_y.xyz, piece.along_z.xyz);
    let push = pressure(piece.full);
    let k = 4.0 * rules.dt / (rules.cell * rules.cell);
    let spread = change + k * (mat3x3<f32>(push, 0.0, 0.0, 0.0, push, 0.0, 0.0, 0.0, push)
        - rules.thick * (change + transpose(change)));
    let base = vec3<i32>(middle) - 1;
    for (var z = 0; z < 3; z++) {
        for (var y = 0; y < 3; y++) {
            for (var x = 0; x < 3; x++) {
                let w = share[x].x * share[y].y * share[z].z;
                let to = (vec3<f32>(f32(x), f32(y), f32(z)) + middle - 0.5 - at) * rules.cell;
                let gives = vec3<i32>(round(w * (piece.speed + spread * to) * ONE));
                let i = index(base + vec3(x, y, z));
                atomicAdd(&sums[i].x, gives.x);
                atomicAdd(&sums[i].y, gives.y);
                atomicAdd(&sums[i].z, gives.z);
                atomicAdd(&sums[i].amount, i32(round(w * ONE)));
            }
        }
    }
}

fn wall(at: vec3<i32>) -> f32 {
    return walls[index(clamp(at, vec3(0), vec3<i32>(rules.cells) - 1))].w;
}

@compute @workgroup_size(64)
fn push_cells(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x >= rules.cells.x * rules.cells.y * rules.cells.z { return; }
    let cell = cells[id.x];
    // Walls count as full, or water beside them would think that it has room and be packed there.
    let away = walls[id.x].w;
    let solid = clamp(0.5 - away / rules.cell, 0.0, 1.0);
    if cell.amount <= 0 {
        // The rest may hold a stray unit, whose bits would be no number.
        cells[id.x] = Cell(0, 0, 0, bitcast<i32>(solid));
        return;
    }
    let amount = f32(cell.amount) / ONE;
    var speed = vec3(f32(cell.x), f32(cell.y), f32(cell.z)) / f32(cell.amount);
    let at = vec3(id.x % rules.cells.x, id.x / rules.cells.x % rules.cells.y, id.x / rules.cells.x / rules.cells.y);
    let from_pivot = (vec3<f32>(at) + 0.5) * rules.cell - rules.pivot;
    let feels = rules.pull - 2.0 * cross(rules.turning, speed)
        - cross(rules.turning, cross(rules.turning, from_pivot)) - cross(rules.turning_change, from_pivot);
    let full = amount / rules.fill + solid;
    // Water pushes against a wall, so the wall has to push back as much, or water would creep along it for ever.
    speed += (feels + walls[id.x].xyz * pressure(full) * rules.fill / max(amount, 0.2 * rules.fill)) * rules.dt;
    if away < 0.0 {
        let i = vec3<i32>(at);
        let out = vec3(
            wall(i + vec3(1, 0, 0)) - wall(i - vec3(1, 0, 0)),
            wall(i + vec3(0, 1, 0)) - wall(i - vec3(0, 1, 0)),
            wall(i + vec3(0, 0, 1)) - wall(i - vec3(0, 0, 1)),
        );
        let steep = length(out);
        if steep > 1e-6 {
            speed -= min(dot(speed, out / steep), 0.0) * out / steep;
        }
    }
    cells[id.x] = Cell(bitcast<i32>(speed.x), bitcast<i32>(speed.y), bitcast<i32>(speed.z), bitcast<i32>(full));
}

/// Distance to the nearest wall, and the way out.
fn from_wall(place: vec3<f32>) -> vec4<f32> {
    let at = place / rules.cell - 0.5;
    let low = floor(at);
    let f = at - low;
    let i = vec3<i32>(low);
    var d: array<f32, 8>;
    for (var n = 0; n < 8; n++) {
        d[n] = wall(i + vec3(n & 1, (n >> 1u) & 1, n >> 2u));
    }
    let x00 = mix(d[0], d[1], f.x);
    let x10 = mix(d[2], d[3], f.x);
    let x01 = mix(d[4], d[5], f.x);
    let x11 = mix(d[6], d[7], f.x);
    let y0 = mix(x00, x10, f.y);
    let y1 = mix(x01, x11, f.y);
    let out = vec3(
        mix(mix(d[1] - d[0], d[3] - d[2], f.y), mix(d[5] - d[4], d[7] - d[6], f.y), f.z),
        mix(x10 - x00, x11 - x01, f.z),
        y1 - y0,
    );
    let steep = length(out);
    return vec4(select(vec3(0.0), out / steep, steep > 1e-6), mix(y0, y1, f.z));
}

@compute @workgroup_size(64)
fn take(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x >= rules.pieces { return; }
    var place = pieces[id.x].place;
    let air = pieces[id.x].air;
    if air < 0.0 { return; }
    let at = place / rules.cell;
    let middle = floor(at);
    let share = shares(at - middle - 0.5);
    let base = vec3<i32>(middle) - 1;
    var speed = vec3(0.0);
    var full = 0.0;
    var change = mat3x3<f32>();
    for (var z = 0; z < 3; z++) {
        for (var y = 0; y < 3; y++) {
            for (var x = 0; x < 3; x++) {
                let w = share[x].x * share[y].y * share[z].z;
                let cell = cells[index(base + vec3(x, y, z))];
                let v = w * vec3(bitcast<f32>(cell.x), bitcast<f32>(cell.y), bitcast<f32>(cell.z));
                let to = vec3<f32>(f32(x), f32(y), f32(z)) + middle - 0.5 - at;
                speed += v;
                full += w * bitcast<f32>(cell.amount);
                change += mat3x3<f32>(v * to.x, v * to.y, v * to.z);
            }
        }
    }
    change = change * (4.0 / rules.cell);
    // The cells were filled before the piece moved. How the water draws together says how full it is by the next step.
    full *= 1.0 - clamp(rules.dt * (change[0].x + change[1].y + change[2].z), -0.2, 0.2);
    let fast = length(speed);
    speed *= min(1.0, rules.fastest / max(fast, 1e-6));
    place += speed * rules.dt;
    let away = from_wall(place);
    if away.w < rules.skin {
        place += (rules.skin - away.w) * away.xyz;
        speed -= min(dot(speed, away.xyz), 0.0) * away.xyz;
    }
    // The cells round a piece must exist, whatever the walls say.
    place = clamp(place, vec3(1.01 * rules.cell), (vec3<f32>(rules.cells) - 1.01) * rules.cell);
    pieces[id.x] = Piece(place, full, speed, air, vec4(change[0], 0.0), vec4(change[1], 0.0), vec4(change[2], 0.0));
}
