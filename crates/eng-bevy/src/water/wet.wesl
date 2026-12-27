// "How wet is this place?", for any material. Filled in by `wet.rs`.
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
    /// How wet from 0 to 1, and how high the deck is there.
    squares: array<vec2<f32>, 256>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(110) var<storage, read> wet_ships: array<WetShip, 8>;

/// From 0, dry, to 1, dripping, at `world`, a place in Bevy's space. Smooth: add your own ragged edge.
fn wetness_at(world: vec3<f32>) -> f32 {
    var wet = 0.0;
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
        wet = max(wet, mix(mix(a.x, b.x, part.x), mix(c.x, d.x, part.x), part.y) * smoothstep(-0.4, -0.2, p.y - deck));
    }
    return wet;
}
