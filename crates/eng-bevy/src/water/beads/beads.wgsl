// Draws the beads twice: first how near the nearest one is, then all that lie close behind that, added up.

@group(0) @binding(0) var<uniform> eye: Eye;
@group(0) @binding(1) var<storage, read> drawn: array<Drawn>;
@group(0) @binding(2) var front: texture_2d<f32>;

struct Corner {
    @builtin(position) place: vec4f,
    @location(0) ahead: vec3f,
    @location(1) @interpolate(flat) bead: u32,
}

// Seen from the side the thinnest would fall between pixels.
fn radii_of(bead: Drawn) -> vec2f {
    let pixel = eye.sun.w * dot(bead.place - eye.at.xyz, eye.ahead.xyz);
    return max(unpack2x16float(bead.radii), vec2f(0.8 * pixel));
}

const NEAREST: f32 = 0.15;
// Metres behind the front that still belong to the same skin.
const SKIN: f32 = 0.14;

@vertex
fn corner(@builtin(vertex_index) which: u32, @builtin(instance_index) i: u32) -> Corner {
    let bead = drawn[i];
    let radii = radii_of(bead);
    let normal = normalize(unpack4x8snorm(bead.normal).xyz);
    let off = bead.place - eye.at.xyz;
    let far = dot(off, eye.ahead.xyz);
    var out: Corner;
    out.bead = i;
    if far < NEAREST {
        out.place = vec4f(0.0, 0.0, -1.0, 1.0);
        return out;
    }
    // As far as it reaches along each axis of the picture. The nearer plane lets the scene hide what is all behind it.
    let along = vec3f(dot(normal, eye.right.xyz), dot(normal, eye.up.xyz), dot(normal, eye.ahead.xyz));
    let reach = sqrt(radii.x * radii.x * (1.0 - along * along) + radii.y * radii.y * along * along);
    let near = max(far - reach.z, 0.1);
    let at = (vec2f(f32(which & 1u), f32(which >> 1u)) * 2.0 - 1.0) * reach.xy * 1.12;
    let place = eye.at.xyz + (off + eye.right.xyz * at.x + eye.up.xyz * at.y) * (near / far);
    out.place = eye.clip * vec4f(place, 1.0);
    out.ahead = (place - eye.at.xyz) / near;
    return out;
}

struct Hit {
    // 0 in the middle, 1 at the edge.
    edge: f32,
    half: f32,
    far: f32,
}

fn hit(corner: Corner) -> Hit {
    let bead = drawn[corner.bead];
    let radii = radii_of(bead);
    let normal = normalize(unpack4x8snorm(bead.normal).xyz);
    let wide = 1.0 / (radii.x * radii.x);
    let high = 1.0 / (radii.y * radii.y);
    let o = eye.at.xyz - bead.place;
    let d = corner.ahead;
    let on = dot(o, normal);
    let dn = dot(d, normal);
    let a = (dot(d, d) - dn * dn) * wide + dn * dn * high;
    let b = (dot(o, d) - on * dn) * wide + on * dn * high;
    let c = (dot(o, o) - on * on) * wide + on * on * high;
    let t = -b / a;
    let edge = clamp(c + b * t, 0.0, 1.0);
    let half = sqrt((1.0 - edge) / a);
    return Hit(edge, half, max(t - 0.6 * half, 0.05));
}

@fragment
fn nearest(corner: Corner) -> @location(0) f32 {
    let hit = hit(corner);
    return select(0.0, 1.0 / hit.far, hit.edge < 0.45);
}

struct Sums {
    // Weight, distance behind the front, air, thickness.
    @location(0) skin: vec4f,
    // Two slopes where it lies, else how far its side turns to the right and up. Then lying, how deep.
    @location(1) lying: vec4f,
}

@fragment
fn close_behind(corner: Corner) -> Sums {
    let hit = hit(corner);
    let inverse = textureLoad(front, vec2u(corner.place.xy), 0).x;
    let behind = hit.far - 1.0 / max(inverse, 1e-4);
    let bead = drawn[corner.bead];
    let kinds = unpack4x8snorm(bead.kinds);
    let rim = 1.0 - hit.edge;
    if inverse <= 0.0 || behind > SKIN {
        return Sums(vec4f(0.0, 0.0, 0.0, 0.6 * hit.half * rim * length(corner.ahead)), vec4f(0.0));
    }
    let w = rim * rim;
    let side = (corner.ahead * (hit.far - 0.4 * hit.half) + eye.at.xyz - bead.place) / radii_of(bead).x;
    let turned = vec2f(dot(side, eye.right.xyz), dot(side, eye.up.xyz));
    let steep = max(-normalize(corner.ahead).y, 0.25);
    return Sums(
        vec4f(w, w * behind, w * kinds.x, 1.2 * hit.half * w * length(corner.ahead)),
        w * vec4f(mix(turned, kinds.zw, kinds.y), kinds.y, kinds.y * bead.depth / steep),
    );
}
