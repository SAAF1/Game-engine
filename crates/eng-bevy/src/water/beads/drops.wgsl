// Beads that are alone, as small clear drops at full size over the finished picture.

@group(0) @binding(0) var<uniform> eye: Eye;
@group(0) @binding(1) var<storage, read> drawn: array<Drawn>;
@group(0) @binding(2) var scene_depth: texture_2d<f32>;
@group(0) @binding(3) var skin: texture_2d<f32>;
// Smaller, see `copy` in skin.wgsl.
@group(0) @binding(4) var scene: texture_2d<f32>;
@group(0) @binding(5) var sky: texture_cube<f32>;
@group(0) @binding(6) var smoothly: sampler;
// See open.rs.
@group(0) @binding(7) var opens: texture_3d<f32>;

struct Corner {
    @builtin(position) place: vec4f,
    @location(0) at: vec2f,
    // How solid it looks, air, and how much longer than wide it is.
    @location(1) @interpolate(flat) shows: vec3f,
    // Its middle in the picture, and which way it is long.
    @location(2) @interpolate(flat) lies: vec4f,
    // What is white and lies flat has this color.
    @location(3) @interpolate(flat) white: vec3f,
}

// The eye sees a drop on its whole way in this time, seconds.
const SMEARS: f32 = 0.012;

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
    let goes = select(vec3f(0.0), unpack4x8snorm(bead.normal).xyz * FASTEST * SMEARS, bead.radii == 0u);
    let across = vec2f(dot(goes, eye.right.xyz), dot(goes, eye.up.xyz));
    let long = length(across) / 2.0;
    let on = select(vec2f(0.0, 1.0), across / (2.0 * long), long > 1e-4);
    let corner = on * out.at.y * (size + long) + vec2f(on.y, -on.x) * out.at.x * size;
    out.place = eye.clip * vec4f(bead.place + eye.right.xyz * corner.x + eye.up.xyz * corner.y, 1.0);
    let longer = 1.0 + long / size;
    out.shows = vec3f(pow(bead.drop / size, 2.0) / sqrt(longer), unpack4x8snorm(bead.kinds).x, longer);
    out.lies = vec4f(share * vec2f(textureDimensions(scene_depth)), on);
    let open = textureSampleLevel(opens, smoothly, bead.place / eye.room.xyz, 0.0).w;
    // Somewhere in it the brightest of the sky shows.
    out.white = 0.85 * min(1.8 * open, 1.0) * textureSampleLevel(sky, smoothly, vec3f(0.0, 1.0, 0.0), 0.0).rgb * eye.now.w;
    return out;
}

@fragment
fn drop(corner: Corner) -> @location(0) vec4f {
    let r = dot(corner.at, corner.at);
    let inside = (1.0 - smoothstep(0.7, 1.0, r)) * corner.shows.x;
    // A drop is a lens: it shows much of what is behind it, upside down and turned around. A long one does so across.
    let size = vec2f(textureDimensions(scene_depth));
    let off = corner.place.xy - corner.lies.xy;
    let away = off * (3.0 + 5.0 * r);
    let there = clamp(corner.lies.xy - away, vec2f(0.0), size - 1.0);
    var color = textureLoad(scene, min(vec2u(there / eye.at.w), textureDimensions(scene) - 1u), 0).rgb;
    // Dark at the edge away from the light, a bright point toward it, lost when it is smeared.
    let on = corner.lies.zw;
    let at = on * corner.at.y + vec2f(on.y, -on.x) * corner.at.x;
    let light = normalize(vec2f(dot(eye.sun.xyz, eye.right.xyz), dot(eye.sun.xyz, eye.up.xyz)) + vec2f(1e-4));
    let sharp = 1.0 / corner.shows.z;
    color *= 1.0 - 0.6 * smoothstep(0.3, 1.0, r) * (0.5 - 0.5 * dot(at, light)) * sharp;
    let to_sun = at - 0.5 * light;
    color += 2.0 * corner.white * (1.0 - smoothstep(0.02, 0.1, dot(to_sun, to_sun))) * sharp;
    // The whole sky lights it a little from above, also what is smeared.
    color += 0.3 * corner.white * (1.0 - r);
    color = mix(color, corner.white, corner.shows.y * 0.35);
    return vec4f(color, 1.0) * inside * mix(0.6, 0.9, sharp);
}
