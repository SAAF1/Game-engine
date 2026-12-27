// "How wet is this place?", for any material. Filled in by `aboard.rs`.
//
// A material that wants to know binds the buffer `Wetted::buffer` as `#[storage(110, read_only)]` and calls
// `wetness_at`. The rest, how wet wood or iron looks, is its own business.

const ACROSS: u32 = 16u;
const ALONG: u32 = 64u;

struct WetShip {
    ship_from_render: mat4x4<f32>,
    low: vec3<f32>,
    in_use: f32,
    high: vec3<f32>,
    wettest: f32,
    /// Of the simulation, seconds.
    time: f32,
    spare_a: f32,
    spare_b: f32,
    spare_c: f32,
    /// How wet it is and how much of the water is foam in one number, how high the deck is there, how deep water stands on
    /// it, metres, and how fast that runs across and along, in one number again. See `pack` in `aboard.rs`.
    squares: array<vec4<f32>, 1024>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(110) var<storage, read> wet_ships: array<WetShip, 8>;

/// What a sea that came aboard left at some place.
struct Water {
    /// From 0, dry, to 1, dripping.
    wet: f32,
    /// How deep water stands on the deck there, metres, and how much of it is foam, from 0 to 1.
    depth: f32,
    foam: f32,
    /// How far the place is above the planks, metres.
    above: f32,
    /// How fast the water runs, across and along the ship, m/s.
    speed: vec2<f32>,
    time: f32,
}

/// From 0, dry, to 1, dripping, at `world`, a place in Bevy's space. Smooth: add your own ragged edge.
fn wetness_at(world: vec3<f32>) -> f32 {
    return water_at(world).wet;
}

/// Two parts from 0 to 1 that were put into one number.
fn unpack(both: f32) -> vec2<f32> {
    let high = floor(both / 4096.0);
    return vec2(both - 4096.0 * high, high) / 4095.0;
}

/// How wet, as above, and the water that stands or runs there.
fn water_at(world: vec3<f32>) -> Water {
    var found = Water(0.0, 0.0, 0.0, 0.0, vec2(0.0), 0.0);
    for (var i = 0u; i < 8u; i++) {
        // The ships in use come first.
        if wet_ships[i].in_use == 0.0 {
            break;
        }
        let p = (wet_ships[i].ship_from_render * vec4(world, 1.0)).xyz;
        let low = wet_ships[i].low;
        let high = wet_ships[i].high;
        if any(p.xz < low.xz) || any(p.xz > high.xz) || p.y > high.y + 1.5 {
            continue;
        }
        let at = clamp((p.xz - low.xz) / (high.xz - low.xz) * vec2(f32(ACROSS), f32(ALONG)) - 0.5, vec2(0.0), vec2(f32(ACROSS - 1u), f32(ALONG - 1u)));
        let first = vec2<u32>(min(at, vec2(f32(ACROSS) - 1.001, f32(ALONG) - 1.001)));
        let part = at - vec2<f32>(first);
        let k = first.y * ACROSS + first.x;
        let a = wet_ships[i].squares[k];
        let b = wet_ships[i].squares[k + 1u];
        let c = wet_ships[i].squares[k + ACROSS];
        let d = wet_ships[i].squares[k + ACROSS + 1u];
        let shares = vec4((1.0 - part.x) * (1.0 - part.y), part.x * (1.0 - part.y), (1.0 - part.x) * part.y, part.x * part.y);
        // Rooms below deck stay dry.
        let floors = vec4(a.y, b.y, c.y, d.y);
        let deck = min(min(a.y, b.y), min(c.y, d.y));
        let wet_foam = mat4x2(unpack(a.x), unpack(b.x), unpack(c.x), unpack(d.x)) * shares;
        let wet = wet_foam.x * smoothstep(-0.4, -0.2, p.y - deck);
        if wet <= found.wet {
            continue;
        }
        // Where there is no deck, its neighbor's height will do.
        let floor_here = dot(select(vec4(deck), floors, floors < vec4(1e8)), shares);
        let speed = (mat4x2(unpack(a.w), unpack(b.w), unpack(c.w), unpack(d.w)) * shares - 0.5) * 8.0;
        let depth = dot(vec4(a.z, b.z, c.z, d.z), shares) * step(-0.4, p.y - deck);
        found = Water(wet, depth, wet_foam.y, p.y - floor_here, speed, wet_ships[i].time);
    }
    return found;
}

/// How far water has run in the last second or so, two patterns that take turns: metres across and along for each, and
/// how much of the second one shows. Without turns, a pattern would be pulled out ever longer.
fn running(water: Water) -> array<vec3<f32>, 2> {
    let turn = water.time / 0.9;
    let first = fract(turn);
    let second = fract(turn + 0.5);
    let runs = water.speed * 0.9;
    return array(vec3(runs * (first - 0.5), abs(2.0 * first - 1.0)), vec3(runs * (second - 0.5), abs(2.0 * second - 1.0)));
}
