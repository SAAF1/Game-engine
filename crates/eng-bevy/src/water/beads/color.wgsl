// Puts the skin into the picture. A stand-in with a plain sky: in the engine the sea's own light does this.

@group(0) @binding(0) var<uniform> eye: Eye;
@group(0) @binding(1) var scene: texture_2d<f32>;
@group(0) @binding(2) var scene_depth: texture_2d<f32>;
@group(0) @binding(3) var skin: texture_2d<f32>;
@group(0) @binding(4) var shapes: texture_2d<f32>;
@group(0) @binding(5) var waters: texture_2d<f32>;

fn sky(way: vec3f) -> vec3f {
    let high = clamp(way.y, 0.0, 1.0);
    let above = mix(vec3f(0.62, 0.68, 0.72), vec3f(0.22, 0.33, 0.46), pow(high, 0.6));
    return mix(vec3f(0.08, 0.07, 0.06), above, smoothstep(-0.15, 0.05, way.y));
}

fn behind(at: vec2f, way: vec3f) -> vec3f {
    let pixel = vec2u(clamp(at, vec2f(0.0), vec2f(textureDimensions(scene)) - 1.0));
    return select(sky(way), textureLoad(scene, pixel, 0).rgb, textureLoad(scene_depth, pixel, 0).x > 0.0);
}

@fragment
fn color(@builtin(position) pixel: vec4f) -> @location(0) vec4f {
    let size = vec2f(textureDimensions(scene));
    let long = way(eye, (pixel.xy / size * 2.0 - 1.0) * vec2f(1.0, -1.0));
    let ahead = normalize(long);
    let depth = textureLoad(scene_depth, vec2u(pixel.xy), 0).x;
    let back = behind(pixel.xy, ahead);

    // The four smaller pixels around, without joining a near one to a far one.
    let place = pixel.xy / eye.at.w - 0.5;
    let low = vec2i(floor(place));
    let part = place - floor(place);
    let last = vec2i(textureDimensions(skin)) - 1;
    var far: vec4f;
    var weights: vec4f;
    var nearest = 1e6;
    for (var i = 0; i < 4; i++) {
        let on = vec2i(i & 1, i >> 1u);
        far[i] = textureLoad(skin, clamp(low + on, vec2i(0), last), 0).x;
        let w = select(1.0 - part, part, on == vec2i(1));
        weights[i] = w.x * w.y;
        if far[i] > 0.0 {
            nearest = min(nearest, far[i]);
        }
    }
    let wall = eye.ahead.w / max(depth, 1e-6);
    if nearest > wall {
        return vec4f(shown(back), 1.0);
    }
    var shape = vec4f(0.0);
    var water = vec4f(0.0);
    var at = 0.0;
    var sum = 0.0;
    var near = 0.0;
    var cover = 0.0;
    for (var i = 0; i < 4; i++) {
        if far[i] <= 0.0 {
            continue;
        }
        let pixel = clamp(low + vec2i(i & 1, i >> 1u), vec2i(0), last);
        let w = weights[i] + 1e-4;
        let there = textureLoad(shapes, pixel, 0);
        // Water farther back covers the pixel too, only its shape is another.
        cover += w * there.a;
        // Lying water keeps its edges, falling water runs together.
        let kind = textureLoad(waters, pixel, 0);
        let joined = w * (there.a + 1e-3) * mix(1.0, exp(-20.0 * (far[i] - nearest)), kind.z);
        shape += joined * there;
        water += joined * kind;
        at += w * min(far[i], nearest + 0.15);
        sum += joined;
        near += w;
    }
    cover = min(cover, 1.0);
    water /= sum;
    at /= near;
    if at > wall || cover <= 0.0 {
        return vec4f(shown(back), 1.0);
    }
    let normal = normalize(shape.xyz);
    let thick = min(water.x, (wall - at) * length(long) + 0.03);
    let facing = max(-dot(normal, ahead), 0.02);
    let mirrors = 0.02 + 0.98 * pow(1.0 - min(facing, 1.0), 5.0);
    let bends = vec2f(dot(normal, eye.right.xyz), -dot(normal, eye.up.xyz)) * 0.25 * min(thick, 0.3) / at;
    let through = exp(-vec3f(4.2, 2.1, 1.7) * thick);
    let below = behind(pixel.xy + bends * size.y / (2.0 * eye.up.w), ahead);
    let half_way = normalize(eye.sun.xyz - ahead);
    let glint = pow(max(dot(half_way, normal), 0.0), 180.0) * 1.4;
    let lit = 0.42 + 0.55 * smoothstep(-0.5, 1.0, dot(normal, eye.sun.xyz));
    var color = mix(below * through + vec3f(0.03, 0.075, 0.08) * (1.0 - through), sky(reflect(ahead, normal)), mirrors);
    color += glint;
    let white = clamp((water.y - 0.35) * 3.0, 0.0, 1.0) * 0.9 * (1.0 - exp(-30.0 * thick));
    color = mix(color, vec3f(0.8, 0.82, 0.83) * lit, white);
    return vec4f(shown(mix(back, color, cover)), 1.0);
}

fn shown(color: vec3f) -> vec3f {
    return clamp(color * 1.25, vec3f(0.0), vec3f(1.0));
}
