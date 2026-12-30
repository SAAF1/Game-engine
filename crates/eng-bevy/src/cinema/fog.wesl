// Banks of fog, and the box of air before the camera that holds what they add to the picture. `fog.rs` explains both.

import super::clouds::{CELL, cloud_smooth};

struct Fog {
    /// How far the banks are shifted along x and z.
    shift: vec2<f32>,
    /// Metres above y = 0 at which Bevy's (0, 0, 0) lies.
    level: f32,
    /// In the middle of a bank the light that is left falls by 1/e in one over this many metres. 0 without any.
    thickest: f32,
    height: f32,
    /// Air counts as fog from this much of the pattern on.
    thinnest: f32,
}

// The same as in `crates/eng-env/src/fog.rs`, which explains it.
const FINER: f32 = 2.0;
const EDGE: f32 = 0.16;
const SWELLS: f32 = 0.7;
const LOST: f32 = 0.5;

/// How thick it is at a place, and metres from there to the top of the bank.
fn fog_at(fog: Fog, world: vec3<f32>) -> vec2<f32> {
    let high = world.y + fog.level;
    if high >= fog.height {
        return vec2(0.0);
    }
    var at = (world.xz + fog.shift) * (FINER / CELL);
    var pattern = 0.55 * cloud_smooth(at, 0u);
    at = vec2(2.0 * at.x + at.y, 2.0 * at.y - at.x);
    pattern += 0.3 * cloud_smooth(at, 1u);
    at = vec2(2.0 * at.x + at.y, 2.0 * at.y - at.x);
    pattern += 0.15 * cloud_smooth(at, 2u);
    let middle = smoothstep(fog.thinnest, fog.thinnest + EDGE, pattern);
    let top = fog.height * (1.0 - SWELLS + SWELLS * middle);
    return vec2(fog.thickest * middle * (1.0 - smoothstep(0.4 * top, top, high)), max(top - high, 0.0));
}

/// Whether all between two heights lies above the highest bank, where `fog_at` finds nothing.
fn over_fog(fog: Fog, one: f32, other: f32) -> bool {
    return min(one, other) + fog.level >= fog.height;
}

/// How much light gets down through it.
fn through_fog(fog: vec2<f32>, towards: vec3<f32>) -> f32 {
    return exp(-LOST * fog.x * fog.y / max(towards.y, 0.05));
}

/// Cells across, down and away from the camera.
const CELLS: vec3<u32> = vec3(128u, 64u, 64u);
/// How thick air is of which nothing is known, because a wall hides it.
const UNKNOWN: f32 = -1000.0;
/// Slices grow with the distance: the first is about 25 cm thick, and the last ends at 2 km.
const NEAR: f32 = 2.0;
const GROWS: f32 = 6.9088;

/// Metres straight ahead, for a share of the box from 0 to 1.
fn ahead_at(share: f32) -> f32 {
    return NEAR * (exp(GROWS * share) - 1.0);
}

fn share_at(ahead: f32) -> f32 {
    return min(log(ahead / NEAR + 1.0) / GROWS, 1.0);
}

/// How much of the fog this far away is in the box. Farther off its cells are higher than a bank, so that is worked out for
/// each dot instead, see `haze.wesl`.
fn in_box(ahead: f32) -> f32 {
    return 1.0 - smoothstep(600.0, 1900.0, ahead);
}

/// Slices lie side by side in the finished box.
const TILES: vec2<u32> = vec2(8u, 8u);
/// Below them, in dots, lies the light of rooms, see `indoors/seen.rs`.
const SEEN_BELOW: u32 = 512u;

/// What the box holds up to a place in the picture this many metres straight ahead: the light that fog sends from there on,
/// and the share of the light from behind that it takes away. A slice holds that up to its far end.
fn from_box(box: texture_2d<f32>, smoothly: sampler, uv: vec2<f32>, ahead: f32) -> vec4<f32> {
    let deep = share_at(ahead) * f32(CELLS.z);
    let slice = max(deep - 1.0, 0.0);
    let inside = clamp(uv, 0.5 / vec2<f32>(CELLS.xy), 1.0 - 0.5 / vec2<f32>(CELLS.xy));
    let first = u32(slice);
    let second = min(first + 1u, CELLS.z - 1u);
    let dots = vec2<f32>(CELLS.xy) / vec2<f32>(textureDimensions(box));
    let near = (vec2<f32>(vec2(first % TILES.x, first / TILES.x)) + inside) * dots;
    let far = (vec2<f32>(vec2(second % TILES.x, second / TILES.x)) + inside) * dots;
    let both = mix(textureSampleLevel(box, smoothly, near, 0.0), textureSampleLevel(box, smoothly, far, 0.0), fract(slice));
    // Nearer than the first slice's end there is less than all of it.
    return both * min(deep, 1.0);
}

/// What the two passes that fill the box go by.
struct Box {
    fog: Fog,
    /// Where one is one metre straight ahead of the camera, in the middle of the picture and to its right and upper edge.
    eye: vec3<f32>,
    ahead: vec3<f32>,
    right: vec3<f32>,
    up: vec3<f32>,
    /// From the world to the last picture, and how many there have been.
    before: mat4x4<f32>,
    known: u32,
    frame: u32,
    count: u32,
    /// How much of the sun's light it had before the fog around the camera was taken off.
    sun: f32,
    lamps: vec4<u32>,
    /// The camera's, and how many times as bright as in the last picture it makes things.
    exposure: f32,
    brighter: f32,
}

/// Where along its cell each picture looks, so that many of them together see all of it.
fn chance(cell: vec2<u32>, frame: u32) -> vec3<f32> {
    let spot = fract(52.9829189 * fract(dot(vec2<f32>(cell), vec2(0.06711056, 0.00583715))));
    return fract(vec3(0.7548777, 0.5698403, 0.6180340) * f32(frame % 256u) + vec3(0.5, 0.5, spot));
}
