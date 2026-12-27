// "How wet is this place?", for any material. Filled in by `aboard.rs`.
//
// A material that wants to know binds the buffer `Wetted::buffer` as `#[storage(110, read_only)]` and calls
// `wetness_at`. The rest, how wet wood or iron looks, is its own business.

const ACROSS: u32 = 8u;
const ALONG: u32 = 32u;

struct WetShip {
    ship_from_render: mat4x4<f32>,
    low: vec3<f32>,
    in_use: f32,
    high: vec3<f32>,
    wettest: f32,
    /// How fast water runs down the deck as it lies now, across and along, m/s.
    runs: vec2<f32>,
    time: f32,
    spare: f32,
    /// How wet from 0 to 1, how high the deck is there, and how much water runs over it.
    squares: array<vec4<f32>, 256>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(110) var<storage, read> wet_ships: array<WetShip, 8>;

/// From 0, dry, to 1, dripping, at `world`, a place in Bevy's space. Smooth: add your own ragged edge.
fn wetness_at(world: vec3<f32>) -> f32 {
    return water_at(world).x;
}

/// How wet, as above, and how deep water of a sea that came aboard runs over the deck there, from 0 to 1.
fn water_at(world: vec3<f32>) -> vec2<f32> {
    var wet = vec2(0.0);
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
        // Rooms below deck stay dry.
        let deck = min(min(a.y, b.y), min(c.y, d.y));
        let here = mix(mix(a.xz, b.xz, part.x), mix(c.xz, d.xz, part.x), part.y);
        // Where there is no deck, its neighbor's height will do.
        let heights = select(vec4(deck), vec4(a.y, b.y, c.y, d.y), vec4(a.y, b.y, c.y, d.y) < vec4(1e8));
        let floor_here = mix(mix(heights.x, heights.y, part.x), mix(heights.z, heights.w, part.x), part.y);
        // Running water doesn't climb on what stands there.
        let runs = here.y * (1.0 - smoothstep(0.2, 0.4, p.y - floor_here));
        wet = max(wet, vec2(here.x, runs) * smoothstep(-0.4, -0.2, p.y - deck));
    }
    return wet;
}

/// How far water has run in the last second or so, two patterns that take turns: metres across and along for each, and
/// how much of the second one shows. Without turns, a pattern would be pulled out ever longer as the ship rolls.
fn running(world: vec3<f32>) -> array<vec3<f32>, 2> {
    var ship = 0u;
    for (var i = 0u; i < 8u; i++) {
        if wet_ships[i].in_use == 0.0 {
            break;
        }
        let p = (wet_ships[i].ship_from_render * vec4(world, 1.0)).xyz;
        if all(p.xz > wet_ships[i].low.xz) && all(p.xz < wet_ships[i].high.xz) {
            ship = i;
        }
    }
    let turn = wet_ships[ship].time / 1.6;
    let first = fract(turn);
    let second = fract(turn + 0.5);
    let runs = wet_ships[ship].runs * 1.6;
    return array(vec3(runs * (first - 0.5), abs(2.0 * first - 1.0)), vec3(runs * (second - 0.5), abs(2.0 * second - 1.0)));
}
