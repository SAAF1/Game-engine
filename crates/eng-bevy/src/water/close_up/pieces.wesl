// Pieces of liquid as pictures of how far away they are and how much of them lies behind each other. See draw.rs.
import bevy_render::view::View;

struct Terms {
    render_from_box: mat4x4<f32>,
    piece: f32,
}

/// As in `moves.wgsl`.
struct Piece {
    place: vec3<f32>,
    full: f32,
    speed: vec3<f32>,
    air: f32,
    along_x: vec4<f32>,
    along_y: vec4<f32>,
    along_z: vec4<f32>,
}

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var<uniform> terms: Terms;
@group(0) @binding(2) var<storage, read> pieces: array<Piece>;
@group(0) @binding(3) var solid: texture_depth_2d;
@group(0) @binding(4) var from_far: texture_2d<f32>;
@group(0) @binding(5) var from_much: texture_2d<f32>;

struct Seen {
    @builtin(position) position: vec4<f32>,
    @location(0) off: vec2<f32>,
    /// Of its middle, seen from the eye, and its radius.
    @location(1) @interpolate(flat) middle: vec4<f32>,
    /// Metres of water in it where it is thickest, how much is air, and its speed along the box's x and z.
    @location(2) @interpolate(flat) holds: vec4<f32>,
}

@vertex
fn piece(@builtin(vertex_index) corner: u32, @builtin(instance_index) index: u32) -> Seen {
    var out: Seen;
    let piece = pieces[index];
    if piece.air < 0.0 {
        out.position = vec4(0.0, 0.0, -1.0, 1.0);
        return out;
    }
    // Torn off it is a drop, among others part of a whole.
    let whole = smoothstep(0.1, 0.6, piece.full);
    let radius = terms.piece * mix(0.2, 1.25, whole);
    let middle = view.view_from_world * terms.render_from_box * vec4(piece.place, 1.0);
    let runs = (view.view_from_world * terms.render_from_box * vec4(piece.speed, 0.0)).xy;
    // Drawn out along its way.
    let fast = length(runs);
    let way = select(vec2(1.0, 0.0), runs / max(fast, 1e-3), fast > 0.1);
    let long = min(1.0 + 0.5 * fast * (1.0 - 0.8 * whole), 3.5);
    let square = array(vec2(-1.0, -1.0), vec2(1.0, -1.0), vec2(1.0, 1.0), vec2(-1.0, -1.0), vec2(1.0, 1.0), vec2(-1.0, 1.0));
    let off = square[corner];
    let across = vec2(-way.y, way.x);
    let to = radius * (way * off.x * long + across * off.y / sqrt(long));
    out.off = off;
    out.middle = vec4(middle.xyz, radius);
    let volume = terms.piece * terms.piece * terms.piece;
    out.holds = vec4(volume / (2.094 * radius * radius * sqrt(long)), saturate(piece.air), piece.speed.xz);
    out.position = view.clip_from_view * vec4(middle.xy + to, middle.z, 1.0);
    return out;
}

/// Less than 0 where nothing of the piece is seen, else its front.
fn front(in: Seen) -> f32 {
    let left = 1.0 - dot(in.off, in.off);
    let z = in.middle.z + in.middle.w * sqrt(max(left, 0.0));
    let deep = textureLoad(solid, vec2<i32>(in.position.xy), 0);
    let behind = -view.clip_from_view[3][2] / max(deep, 1e-7);
    if left < 0.0 || z < behind || z > -0.05 {
        return -1.0;
    }
    return -z;
}

struct Front {
    @location(0) far: f32,
    @builtin(frag_depth) depth: f32,
}

@fragment
fn far(in: Seen) -> Front {
    let far = front(in);
    if far < 0.0 {
        discard;
    }
    return Front(far, view.clip_from_view[3][2] / far);
}

@fragment
fn much(in: Seen) -> @location(0) vec4<f32> {
    if front(in) < 0.0 {
        discard;
    }
    let holds = in.holds.x * sqrt(max(1.0 - dot(in.off, in.off), 0.0));
    return holds * vec4(1.0, in.holds.yzw);
}

struct Even {
    @location(0) far: f32,
    @location(1) much: vec4<f32>,
}

/// How wide it is evened out, in pieces, and how far behind a piece may lie to count as the same skin.
const WIDE: f32 = 4.0;
const SAME: f32 = 4.0;
const MOST: i32 = 10;

fn evened(pixel: vec2<i32>, way: vec2<i32>) -> Even {
    let own = textureLoad(from_far, pixel, 0).x;
    let much = textureLoad(from_much, pixel, 0);
    let last = vec2<i32>(textureDimensions(from_far)) - 1;
    if own <= 0.0 {
        return Even(0.0, vec4(0.0));
    }
    // In pixels.
    let reach = WIDE * terms.piece * view.clip_from_view[1][1] * 0.5 * view.viewport.w / own;
    let taps = clamp(i32(ceil(reach)), 1, MOST);
    let stride = max(reach / f32(taps), 1.0);
    let same = SAME * terms.piece;
    var sum = vec2(own, 1.0);
    var holds = vec4(much);
    var shares = 1.0;
    for (var i = 1; i <= taps; i++) {
        let share = exp(-3.0 * f32(i * i) / f32(taps * taps));
        let off = way * i32(round(f32(i) * stride));
        let a = textureLoad(from_far, clamp(pixel + off, vec2(0), last), 0).x;
        let b = textureLoad(from_far, clamp(pixel - off, vec2(0), last), 0).x;
        holds += share * (textureLoad(from_much, clamp(pixel + off, vec2(0), last), 0) + textureLoad(from_much, clamp(pixel - off, vec2(0), last), 0));
        shares += 2.0 * share;
        // Both sides or none, or edges would bend.
        if a > own - same && b > own - same && a > 0.0 && b > 0.0 {
            sum += share * vec2(min(a, own + same) + min(b, own + same), 2.0);
        }
    }
    return Even(sum.x / sum.y, holds / shares);
}

@fragment
fn across(@builtin(position) at: vec4<f32>) -> Even {
    return evened(vec2<i32>(at.xy), vec2(1, 0));
}

@fragment
fn down(@builtin(position) at: vec4<f32>) -> Even {
    return evened(vec2<i32>(at.xy), vec2(0, 1));
}
