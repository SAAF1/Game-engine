// Pieces that come, and pieces that leave. Runs once for each picture, together with `moves.wgsl`.
//
// A map seen from above tells how deep the water is and how fast it runs. Over blocks of a few squares the pieces are
// brought near it, softly: within a block they are free, or they would look no better than the map.

struct News {
    squares: vec2<u32>,
    blocks: vec2<u32>,
    /// Of the map, in the box.
    corner: vec2<f32>,
    side: f32,
    /// How many of `born` are new.
    born: u32,
    /// Pieces outside of these are gone.
    low: vec3<f32>,
    seed: u32,
    high: vec3<f32>,
    /// What part of the pieces that are missing comes at once, and of those that are too many leaves.
    comes: f32,
    leaves: f32,
    /// What part of the difference in speed goes at once.
    along: f32,
    /// What part of the air is left.
    airy: f32,
    unused: f32,
}

struct Born { place: vec3<f32>, unused: f32, speed: vec3<f32>, air: f32 }

/// At first: how many pieces there are, and their speeds added up in 1/`FINE`. Then: the part of them that leaves and
/// what is added to their speeds, as the bits of fractions.
struct Block { count: atomic<i32>, x: atomic<i32>, z: atomic<i32>, unused: i32 }

@group(1) @binding(0) var<uniform> news: News;
/// For each square the height of its floor in the box, how deep the water is, and its speed along x and z.
@group(1) @binding(1) var<storage, read> told: array<vec4<f32>>;
@group(1) @binding(2) var<storage, read> born: array<Born>;
@group(1) @binding(3) var<storage, read_write> blocks: array<Block>;
/// How many pieces are missing, how many have been put somewhere, and for each missing one its block.
@group(1) @binding(4) var<storage, read_write> asks: array<atomic<u32>>;

const FINE = 256.0;
/// Squares along a block's side.
const WIDE = 5u;
/// No floor for the map's water, as in `following.rs`.
const NO_FLOOR = 50.0;
/// Shallower water than this is no matter for pieces, metres.
const THIN = 0.02;
/// Pieces this far above the map's water are still falling, metres.
const FALLING = 0.4;

fn chance(seed: u32) -> f32 {
    var x = seed * 0x9e3779b9u;
    x = (x ^ (x >> 15u)) * 0x85ebca6bu;
    x = (x ^ (x >> 13u)) * 0xc2b2ae35u;
    return f32((x ^ (x >> 16u)) >> 8u) / 16777216.0;
}

/// The block that a piece counts for, or -1.
fn block_of(place: vec3<f32>) -> i32 {
    let at = vec2<i32>(floor((place.xz - news.corner) / news.side));
    if any(at < vec2(0)) || any(at >= vec2<i32>(news.squares)) { return -1; }
    let square = vec2<u32>(at);
    let here = told[square.y * news.squares.x + square.x];
    if here.x > NO_FLOOR || place.y > here.x + here.y + FALLING { return -1; }
    return i32(square.y / WIDE * news.blocks.x + square.x / WIDE);
}

@compute @workgroup_size(64)
fn clear_blocks(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x == 0u {
        atomicStore(&asks[0], 0u);
        atomicStore(&asks[1], 0u);
    }
    if id.x >= news.blocks.x * news.blocks.y { return; }
    atomicStore(&blocks[id.x].count, 0);
    atomicStore(&blocks[id.x].x, 0);
    atomicStore(&blocks[id.x].z, 0);
}

@compute @workgroup_size(64)
fn count_pieces(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x >= rules.pieces { return; }
    let piece = pieces[id.x];
    if piece.air < 0.0 { return; }
    if any(piece.place < news.low) || any(piece.place > news.high) {
        pieces[id.x].air = -1.0;
        return;
    }
    let block = block_of(piece.place);
    if block < 0 { return; }
    atomicAdd(&blocks[block].count, 1);
    atomicAdd(&blocks[block].x, i32(piece.speed.x * FINE));
    atomicAdd(&blocks[block].z, i32(piece.speed.z * FINE));
}

@compute @workgroup_size(16)
fn weigh_blocks(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x >= news.blocks.x * news.blocks.y { return; }
    let first = vec2(id.x % news.blocks.x, id.x / news.blocks.x) * WIDE;
    var wants = 0.0;
    var runs = vec2(0.0);
    for (var z = first.y; z < min(first.y + WIDE, news.squares.y); z++) {
        for (var x = first.x; x < min(first.x + WIDE, news.squares.x); x++) {
            let here = told[z * news.squares.x + x];
            if here.x < NO_FLOOR && here.y > THIN {
                wants += here.y;
                runs += here.y * here.zw;
            }
        }
    }
    runs /= max(wants, 1e-6);
    // Pieces in a cell over its volume.
    wants *= news.side * news.side * rules.fill / (rules.cell * rules.cell * rules.cell);
    let has = f32(atomicLoad(&blocks[id.x].count));
    let speed = vec2(f32(atomicLoad(&blocks[id.x].x)), f32(atomicLoad(&blocks[id.x].z))) / (FINE * max(has, 1.0));
    let missing = u32(max(wants - has, 0.0) * news.comes + chance(id.x + news.seed));
    let start = atomicAdd(&asks[0], missing);
    let room = arrayLength(&asks) - 2u;
    for (var i = start; i < min(start + missing, room); i++) {
        atomicStore(&asks[i + 2u], id.x);
    }
    let leaves = max(has - wants, 0.0) / max(has, 1.0) * news.leaves;
    let faster = select(vec2(0.0), (runs - speed) * news.along, wants > 0.0);
    atomicStore(&blocks[id.x].count, bitcast<i32>(leaves));
    atomicStore(&blocks[id.x].x, bitcast<i32>(faster.x));
    atomicStore(&blocks[id.x].z, bitcast<i32>(faster.y));
}

fn begin(id: u32, place: vec3<f32>, speed: vec3<f32>, air: f32) {
    pieces[id] = Piece(place, 1.0, speed, air, vec4(0.0), vec4(0.0), vec4(0.0));
}

@compute @workgroup_size(64)
fn renew(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x >= rules.pieces { return; }
    let piece = pieces[id.x];
    let seed = id.x * 16u + news.seed;
    if piece.air >= 0.0 {
        pieces[id.x].air = piece.air * news.airy;
        let block = block_of(piece.place);
        if block < 0 { return; }
        if chance(seed) < bitcast<f32>(atomicLoad(&blocks[block].count)) {
            pieces[id.x].air = -1.0;
            return;
        }
        pieces[id.x].speed.x += bitcast<f32>(atomicLoad(&blocks[block].x));
        pieces[id.x].speed.z += bitcast<f32>(atomicLoad(&blocks[block].z));
        return;
    }
    // Looked at first, or every free piece would add to it for ever.
    let wanted = news.born + min(atomicLoad(&asks[0]), arrayLength(&asks) - 2u);
    if atomicLoad(&asks[1]) >= wanted { return; }
    let turn = atomicAdd(&asks[1], 1u);
    if turn < news.born {
        let piece = born[turn];
        begin(id.x, piece.place, piece.speed, piece.air);
    } else if turn < wanted {
        let block = atomicLoad(&asks[turn - news.born + 2u]);
        let first = vec2(block % news.blocks.x, block / news.blocks.x) * WIDE;
        var deepest = vec4(0.0);
        var at = vec2(0u);
        for (var i = 0u; i < 5u; i++) {
            let off = vec2(chance(seed + 2u * i + 1u), chance(seed + 2u * i + 2u)) * f32(WIDE);
            let square = min(first + vec2<u32>(off), news.squares - 1u);
            let here = told[square.y * news.squares.x + square.x];
            if here.x < NO_FLOOR && here.y > max(deepest.y, THIN) {
                deepest = here;
                at = square;
            }
        }
        if deepest.y <= THIN { return; }
        let off = vec3(chance(seed + 11u), chance(seed + 12u), chance(seed + 13u));
        let from_above = news.corner + (vec2<f32>(at) + off.xy) * news.side;
        let up = deepest.x + rules.skin + off.z * max(deepest.y - rules.skin, 0.0);
        begin(id.x, vec3(from_above.x, up, from_above.y), vec3(deepest.z, 0.0, deepest.w), 0.0);
    }
}
