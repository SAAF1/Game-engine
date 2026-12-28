// Wooden boxes to see the water against.

@group(0) @binding(0) var<uniform> eye: Eye;

struct Corner {
    @builtin(position) clip: vec4f,
    @location(0) place: vec3f,
    @location(1) normal: vec3f,
}

@vertex
fn corner(@location(0) place: vec3f, @location(1) normal: vec3f) -> Corner {
    return Corner(eye.clip * vec4f(place, 1.0), place, normal);
}

@fragment
fn wood(corner: Corner) -> @location(0) vec4f {
    let at = corner.place;
    let board = select(at.z, at.y, abs(corner.normal.y) < 0.5) / 0.16;
    let plank = fract(sin(floor(board) * 12.9898) * 43758.5453);
    let seam = smoothstep(0.0, 0.06, min(fract(board), 1.0 - fract(board)));
    let grain = 0.5 + 0.5 * sin(at.x * 3.0 + 9.0 * plank + 2.0 * sin(board * 25.0));
    var color = vec3f(0.36, 0.25, 0.15) * (0.75 + 0.35 * plank + 0.12 * grain) * (0.35 + 0.65 * seam);
    color *= 0.5 + 0.6 * max(dot(corner.normal, eye.sun.xyz), 0.0);
    return vec4f(color * select(1.0, 0.5, at.y < 1.79), 1.0);
}

// Behind all.
@fragment
fn heaven(@builtin(position) pixel: vec4f) -> @location(0) vec4f {
    let size = vec2f(2.0 / (eye.sun.w / eye.at.w) * vec2f(eye.right.w, eye.up.w));
    return vec4f(sky(normalize(way(eye, (pixel.xy / size * 2.0 - 1.0) * vec2f(1.0, -1.0)))), 1.0);
}

// A plain one, for trials without an engine.
fn sky(way: vec3f) -> vec3f {
    let high = clamp(way.y, 0.0, 1.0);
    let above = mix(vec3f(0.62, 0.68, 0.72), vec3f(0.22, 0.33, 0.46), pow(high, 0.6));
    return mix(vec3f(0.08, 0.07, 0.06), above, smoothstep(-0.15, 0.05, way.y));
}
