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
    /// For two squares each: how wet it is, and how high the deck is there.
    squares: array<vec4<f32>, 512>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(110) var<storage, read> wet_ships: array<WetShip, 8>;

/// The wetness and the height of the deck of one square.
fn square_of(ship: u32, k: u32) -> vec2<f32> {
    let both = wet_ships[ship].squares[k / 2u];
    return select(both.xy, both.zw, k % 2u == 1u);
}

/// From 0, dry, to 1, dripping, at `world`, a place in Bevy's space. Smooth: add your own ragged edge.
fn wetness_at(world: vec3<f32>) -> f32 {
    var found = 0.0;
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
        let a = square_of(i, k);
        let b = square_of(i, k + 1u);
        let c = square_of(i, k + ACROSS);
        let d = square_of(i, k + ACROSS + 1u);
        let shares = vec4((1.0 - part.x) * (1.0 - part.y), part.x * (1.0 - part.y), (1.0 - part.x) * part.y, part.x * part.y);
        // Rooms below deck stay dry.
        let deck = min(min(a.y, b.y), min(c.y, d.y));
        found = max(found, dot(vec4(a.x, b.x, c.x, d.x), shares) * smoothstep(-0.4, -0.2, p.y - deck));
    }
    return found;
}
