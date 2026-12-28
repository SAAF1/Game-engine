// Draws each piece of liquid as a plain shaded ball, and walls as plain boxes. For measuring and for a first look.

struct Eye {
    to_picture: mat4x4<f32>,
    right: vec3<f32>,
    radius: f32,
    up: vec3<f32>,
    unused: f32,
    place: vec3<f32>,
    unused_2: f32,
}

struct Piece {
    place: vec3<f32>,
    full: f32,
    speed: vec3<f32>,
    air: f32,
    along: array<vec4<f32>, 3>,
}

@group(0) @binding(0) var<uniform> eye: Eye;
@group(0) @binding(1) var<storage, read> pieces: array<Piece>;

const SUN = vec3<f32>(0.42, 0.82, 0.38);

struct Ball {
    @builtin(position) at: vec4<f32>,
    @location(0) corner: vec2<f32>,
    @location(1) color: vec3<f32>,
}

@vertex
fn ball(@builtin(vertex_index) corner: u32, @builtin(instance_index) i: u32) -> Ball {
    let piece = pieces[i];
    let to = vec2(f32(corner & 1u), f32(corner >> 1u)) * 2.0 - 1.0;
    let place = piece.place + (eye.right * to.x + eye.up * to.y) * select(eye.radius, 0.0, piece.air < 0.0);
    // Paler the faster it is.
    let fast = clamp(length(piece.speed) / 6.0, 0.0, 1.0);
    let color = mix(vec3(0.02, 0.13, 0.22), vec3(0.55, 0.75, 0.82), fast);
    return Ball(eye.to_picture * vec4(place, 1.0), to, color);
}

@fragment
fn ball_color(ball: Ball) -> @location(0) vec4<f32> {
    let off = dot(ball.corner, ball.corner);
    if off > 1.0 { discard; }
    let out = eye.right * ball.corner.x + eye.up * ball.corner.y + cross(eye.right, eye.up) * sqrt(1.0 - off);
    let light = 0.35 + 0.75 * max(dot(out, SUN), 0.0);
    return vec4(ball.color * light, 1.0);
}

struct Wall {
    @builtin(position) at: vec4<f32>,
    @location(0) color: vec3<f32>,
}

@vertex
fn wall(@location(0) place: vec3<f32>, @location(1) out: vec3<f32>, @location(2) color: vec3<f32>) -> Wall {
    return Wall(eye.to_picture * vec4(place, 1.0), color * (0.45 + 0.6 * max(dot(out, SUN), 0.0)));
}

@fragment
fn wall_color(wall: Wall) -> @location(0) vec4<f32> {
    return vec4(wall.color, 1.0);
}
