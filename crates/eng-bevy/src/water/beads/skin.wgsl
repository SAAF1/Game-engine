// From the beads' sums to one skin: distances, evened out without crossing edges, then its shape.

@group(0) @binding(0) var<uniform> eye: Eye;
@group(0) @binding(1) var one: texture_2d<f32>;
@group(0) @binding(2) var two: texture_2d<f32>;
@group(0) @binding(3) var three: texture_2d<f32>;

// The farthest of four, so that nothing seen is lost.
@fragment
fn scene_smaller(@builtin(position) at: vec4f) -> @builtin(frag_depth) f32 {
    let low = vec2u(at.xy) * 2u;
    let last = textureDimensions(one) - 1u;
    var far = 1.0;
    for (var i = 0u; i < 4u; i++) {
        far = min(far, textureLoad(one, min(low + vec2u(i & 1u, i >> 1u), last), 0).x);
    }
    return far;
}

// 0 where there is no water.
@fragment
fn join(@builtin(position) at: vec4f) -> @location(0) f32 {
    let front = textureLoad(one, vec2u(at.xy), 0).x;
    let sums = textureLoad(two, vec2u(at.xy), 0);
    return select(0.0, 1.0 / max(front, 1e-4) + sums.y / max(sums.x, 1e-4), front > 0.0 && sums.x > 0.12);
}

const TAPS: i32 = 6;
const STEP: f32 = 0.12;

// Lying water is smooth. What falls keeps its lumps.
fn even(at: vec2f, along: vec2f, most: f32, pixels: f32) -> f32 {
    let middle = textureLoad(one, vec2u(at), 0).x;
    let lies = textureLoad(three, vec2u(at), 0).z / max(textureLoad(two, vec2u(at), 0).x, 1e-3);
    let metres = most * mix(0.25, 1.0, min(lies, 1.0));
    if middle <= 0.0 {
        return 0.0;
    }
    let size = vec2f(textureDimensions(one));
    let wide = clamp(metres * size.y / (2.0 * eye.up.w * middle), 1.0, pixels);
    let stride = max(wide / f32(TAPS), 1.0);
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

// The first reaches far and skips pixels, the second fills in what that left.
@fragment
fn even_across_1(@builtin(position) at: vec4f) -> @location(0) f32 {
    return even(at.xy, vec2f(1.0, 0.0), 0.1, 24.0);
}
@fragment
fn even_down_1(@builtin(position) at: vec4f) -> @location(0) f32 {
    return even(at.xy, vec2f(0.0, 1.0), 0.1, 24.0);
}
@fragment
fn even_across_2(@builtin(position) at: vec4f) -> @location(0) f32 {
    return even(at.xy, vec2f(1.0, 0.0), 0.04, 6.0);
}
@fragment
fn even_down_2(@builtin(position) at: vec4f) -> @location(0) f32 {
    return even(at.xy, vec2f(0.0, 1.0), 0.04, 6.0);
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
    // The normal, and how much of the pixel it covers.
    @location(0) shape: vec4f,
    // Metres of water, air, how much it lies.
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
    let flat = smoothstep(0.2, 0.7, normal.y);
    let lie = min(lying.z, 1.0);
    let lies = normalize(normal + vec3f(lying.x, 0.0, lying.y) * flat);
    // The beads' own sides are round where the distances of falling ones only jump.
    let turned = clamp(lying.xy, vec2f(-0.9), vec2f(0.9));
    let toward = sqrt(max(1.0 - dot(turned, turned), 0.1));
    let round = normalize(eye.right.xyz * turned.x + eye.up.xyz * turned.y - eye.ahead.xyz * toward);
    normal = normalize(mix(normalize(round + 0.5 * normal), lies, lie));
    let thick = mix(skin.w, lying.w / max(lying.z, 1e-3), lie);
    // A thin rim is still water if there is more behind it.
    let solid = max(smoothstep(0.2, 0.36, skin.x), smoothstep(0.006, 0.02, skin.w));
    let cover = mix(1.0 - exp(-90.0 * skin.w), solid, lie);
    return Shape(vec4f(normal, cover), vec4f(thick, skin.z / skin.x, lie, 0.0));
}
