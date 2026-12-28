// Beads that are alone, as small clear drops at full size over the finished picture.

@group(0) @binding(0) var<uniform> eye: Eye;
@group(0) @binding(1) var<storage, read> drawn: array<Drawn>;
@group(0) @binding(2) var scene_depth: texture_2d<f32>;
@group(0) @binding(3) var skin: texture_2d<f32>;

struct Corner {
    @builtin(position) place: vec4f,
    @location(0) at: vec2f,
    @location(1) @interpolate(flat) shows: vec2f,
}

@vertex
fn corner(@builtin(vertex_index) which: u32, @builtin(instance_index) i: u32) -> Corner {
    let bead = drawn[i];
    var out: Corner;
    out.place = vec4f(0.0, 0.0, -1.0, 1.0);
    let far = dot(bead.place - eye.at.xyz, eye.ahead.xyz);
    if bead.drop <= 0.0 || far < 0.15 {
        return out;
    }
    let middle = eye.clip * vec4f(bead.place, 1.0);
    let seen = middle.xy / middle.w;
    if any(abs(seen) > vec2f(1.0)) {
        return out;
    }
    let share = seen * vec2f(0.5, -0.5) + 0.5;
    let wall = textureLoad(scene_depth, vec2u(share * vec2f(textureDimensions(scene_depth) - 1u)), 0).x;
    let water = textureLoad(skin, vec2u(share * vec2f(textureDimensions(skin) - 1u)), 0).x;
    if eye.ahead.w / max(wall, 1e-6) < far || water > 0.0 && water < far {
        return out;
    }
    // Never thinner than a pixel, but then fainter.
    let pixel = eye.sun.w / eye.at.w * far;
    let size = max(bead.drop, 0.7 * pixel);
    out.at = vec2f(f32(which & 1u), f32(which >> 1u)) * 2.0 - 1.0;
    out.place = eye.clip * vec4f(bead.place + (eye.right.xyz * out.at.x + eye.up.xyz * out.at.y) * size, 1.0);
    out.shows = vec2f(pow(bead.drop / size, 2.0), unpack4x8snorm(bead.kinds).x);
    return out;
}

@fragment
fn drop(corner: Corner) -> @location(0) vec4f {
    let r = dot(corner.at, corner.at);
    let inside = (1.0 - smoothstep(0.75, 1.0, r)) * corner.shows.x;
    // The world stands on its head in a drop: bright below, dark at the rim above. And the sun is in it.
    let from_sun = corner.at - vec2f(-0.35, 0.4);
    let sun = 1.0 - smoothstep(0.0, 0.09, dot(from_sun, from_sun));
    let bright = 0.35 + 0.35 * clamp(-corner.at.y, -1.0, 1.0) + 0.6 * sun;
    let solid = mix(0.12 + 0.55 * r * r, 0.75, corner.shows.y * 0.5) * inside;
    return vec4f(vec3f(0.78, 0.86, 0.9) * bright * solid, solid);
}
