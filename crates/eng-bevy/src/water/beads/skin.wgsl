// From the beads' sums to one skin: distances, evened out without crossing edges, then its shape.

@group(0) @binding(0) var<uniform> eye: Eye;
@group(0) @binding(1) var one: texture_2d<f32>;
@group(0) @binding(2) var two: texture_2d<f32>;
@group(0) @binding(3) var three: texture_2d<f32>;
// Speed times how full it is, and that.
@group(0) @binding(4) var flow: texture_3d<f32>;
@group(0) @binding(5) var smoothly: sampler;
// 0 where there is no water.
@group(0) @binding(6) var tiles: texture_2d<f32>;

@vertex
fn wet(@builtin(vertex_index) corner: u32, @builtin(instance_index) i: u32) -> @builtin(position) vec4f {
    return on_tile(tiles, textureDimensions(one), corner, i);
}

// The farthest of those it stands for, so that nothing seen is lost.
@fragment
fn scene_smaller(@builtin(position) at: vec4f) -> @builtin(frag_depth) f32 {
    let wide = u32(eye.at.w);
    let low = vec2u(at.xy) * wide;
    let last = textureDimensions(one) - 1u;
    var far = 1.0;
    for (var i = 0u; i < wide * wide; i++) {
        far = min(far, textureLoad(one, min(low + vec2u(i % wide, i / wide), last), 0).x);
    }
    return far;
}

// Its color. Few pixels in the middle are enough for what is seen through water.
@fragment
fn copy(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let wide = u32(eye.at.w);
    let low = vec2u(at.xy) * wide;
    let last = textureDimensions(one) - 1u;
    var sum = vec3f(0.0);
    for (var i = 0u; i < 4u; i++) {
        sum += min(textureLoad(one, min(low + vec2u(i & 1u, i >> 1u), last), 0).rgb, vec3f(60.0));
    }
    return vec4f(sum / 4.0, 1.0);
}

// Whether there is water on a tile or right beside it. Each time it takes four pixels at once.
@fragment
fn tell(@builtin(position) at: vec4f) -> @location(0) f32 {
    let size = vec2f(textureDimensions(one));
    let low = floor(at.xy) * f32(TILE);
    let across = TILE / 2u + 1u;
    var sum = 0.0;
    for (var i = 0u; i < across * across; i++) {
        sum += textureSampleLevel(one, smoothly, (low + 2.0 * vec2f(f32(i % across), f32(i / across))) / size, 0.0).x;
    }
    return select(0.0, 1.0, sum > 0.005);
}

@fragment
fn tell_all() -> @location(0) f32 {
    return 1.0;
}

// 0 where there is no water.
@fragment
fn join(@builtin(position) at: vec4f) -> @location(0) f32 {
    let sums = textureLoad(two, vec2u(at.xy), 0);
    if sums.x < 0.05 {
        return 0.0;
    }
    return 1.0 / max(nearness(eye, textureLoad(one, vec2u(at.xy), 0).x) + sums.y / sums.x, 1e-4);
}

const TAPS: i32 = 6;
const STEP: f32 = 0.12;

// How much the water at a pixel lies.
fn lies_at(at: vec2f) -> f32 {
    return textureLoad(three, vec2u(at), 0).z / max(textureLoad(two, vec2u(at), 0).x, 1e-3);
}

// Lying water is smooth. What falls keeps its lumps. `spare` leaves out what is even already.
fn even(at: vec2f, along: vec2f, most: f32, pixels: f32, spare: bool) -> f32 {
    let middle = textureLoad(one, vec2u(at), 0).x;
    let lies = lies_at(at);
    let metres = most * mix(0.6, 1.0, min(lies, 1.0));
    if middle <= 0.0 {
        return 0.0;
    }
    let size = vec2f(textureDimensions(one));
    let wide = clamp(metres * size.y / (2.0 * eye.up.w * middle), 1.0, pixels);
    let stride = max(wide / f32(TAPS), 1.0);
    if spare && lies > 0.97 {
        // As far as it would look, all is one straight level.
        let off = along * floor(wide);
        if all(at - off >= vec2f(0.0)) && all(at + off < size) && lies_at(at - off) > 0.97 && lies_at(at + off) > 0.97 {
            let a = textureLoad(one, vec2u(at - off), 0).x;
            let b = textureLoad(one, vec2u(at + off), 0).x;
            if abs(1.0 / a + 1.0 / b - 2.0 / middle) * middle * middle < 0.006 {
                return middle;
            }
        }
    }
    var sum = middle;
    var weight = 1.0;
    for (var side = -1.0; side < 2.0; side += 2.0) {
        for (var i = 1; i <= TAPS; i++) {
            let off = f32(i) * stride;
            let place = floor(at + along * side * off);
            if off > wide + 0.5 || any(place < vec2f(0.0)) || any(place >= size) {
                break;
            }
            let there = textureLoad(one, vec2u(place), 0).x;
            if there <= 0.0 || there > middle + STEP {
                continue;
            }
            let w = exp(-2.5 * off * off / (wide * wide));
            sum += w * max(there, middle - STEP);
            weight += w;
        }
    }
    return sum / weight;
}

@fragment
fn even_across(@builtin(position) at: vec4f) -> @location(0) f32 {
    return even(at.xy, vec2f(1.0, 0.0), 0.05, 12.0, false);
}
@fragment
fn even_down(@builtin(position) at: vec4f) -> @location(0) f32 {
    return even(at.xy, vec2f(0.0, 1.0), 0.05, 12.0, false);
}
@fragment
fn even_across_sparing(@builtin(position) at: vec4f) -> @location(0) f32 {
    return even(at.xy, vec2f(1.0, 0.0), 0.05, 12.0, true);
}
@fragment
fn even_down_sparing(@builtin(position) at: vec4f) -> @location(0) f32 {
    return even(at.xy, vec2f(0.0, 1.0), 0.05, 12.0, true);
}

fn place(at: vec2i, far: f32) -> vec3f {
    let share = (vec2f(at) + 0.5) / vec2f(textureDimensions(one)) * 2.0 - 1.0;
    return way(eye, share * vec2f(1.0, -1.0)) * far;
}

// To the neighbour that is on the same skin.
fn along(at: vec2i, far: f32, by: vec2i) -> vec3f {
    let last = vec2i(textureDimensions(one)) - 1;
    let a = textureLoad(one, clamp(at + by, vec2i(0), last), 0).x;
    let b = textureLoad(one, clamp(at - by, vec2i(0), last), 0).x;
    let here = place(at, far);
    let near_a = select(1e3, abs(a - far), a > 0.0);
    let near_b = select(1e3, abs(b - far), b > 0.0);
    if min(near_a, near_b) > 100.0 {
        return place(at + by, far) - here;
    }
    if near_a < near_b {
        return place(at + by, a) - here;
    }
    return here - place(at - by, b);
}

struct Shape {
    // The part of the normal to the right and upward in the picture, how much of the pixel the water covers, and how fast
    // it goes, see `pattern`.
    @location(0) shape: vec4f,
    // Metres of water, air, how much it lies, and the other way that it goes.
    @location(1) water: vec4f,
}

@fragment
fn shape(@builtin(position) pixel: vec4f) -> Shape {
    let at = vec2i(pixel.xy);
    let far = textureLoad(one, at, 0).x;
    if far <= 0.0 {
        return Shape(vec4f(0.0), vec4f(0.0));
    }
    let skin = textureLoad(two, at, 0);
    let lying = textureLoad(three, at, 0) / skin.x;
    var normal = normalize(cross(along(at, far, vec2i(1, 0)), along(at, far, vec2i(0, 1))));
    if dot(normal, place(at, far)) > 0.0 {
        normal = -normal;
    }
    // The water's own sides are smooth where its distances jump.
    let lie = min(lying.z, 1.0);
    let turned = clamp(lying.xy, vec2f(-0.95), vec2f(0.95));
    let toward = sqrt(max(1.0 - dot(turned, turned), 0.05));
    let round = normalize(eye.right.xyz * turned.x + eye.up.xyz * turned.y - eye.ahead.xyz * toward);
    normal = normalize(round + 0.9 * (1.0 - lie) * normal);
    let cover = max(smoothstep(0.1, 0.24, skin.x * (1.0 - lie)), min(lying.w * skin.x, 1.0));
    let cell = textureSampleLevel(flow, smoothly, (eye.at.xyz + place(at, far)) / eye.room.xyz, 0.0);
    let goes = pattern(cell.xyz / max(cell.w, 0.02));
    let turns = vec2f(dot(normal, eye.right.xyz), dot(normal, eye.up.xyz));
    return Shape(vec4f(turns, cover, goes.x), vec4f(skin.w, skin.z / skin.x, lie, goes.y));
}
