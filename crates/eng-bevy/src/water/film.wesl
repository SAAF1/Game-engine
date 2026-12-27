import super::super::cinema::{air::Air, through_air::through_air};
import bevy_pbr::render::{
    forward_io::VertexOutput,
    mesh_types::MESH_FLAGS_SHADOW_RECEIVER_BIT,
    mesh_view_bindings::view,
    pbr_functions::{apply_pbr_lighting, calculate_view, main_pass_post_lighting_processing},
    pbr_types::pbr_input_new,
};

const STATIONS: u32 = 32u;

// Filled in by `film.rs`.
struct Film {
    ship_from_render: mat4x4<f32>,
    lines: array<vec4<f32>, 64>,
    low: vec3<f32>,
    time: f32,
    high: vec3<f32>,
    speed: f32,
    run_up: f32,
    air: Air,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> film: Film;

fn hash(p: vec3<i32>) -> f32 {
    var h = bitcast<u32>(p.x) * 0x8da6b343u + bitcast<u32>(p.y) * 0xd8163841u + bitcast<u32>(p.z) * 0xcb1ab31fu;
    h = (h ^ (h >> 15u)) * 0x2c1b3c6du;
    h = (h ^ (h >> 12u)) * 0x297a2d39u;
    return f32((h ^ (h >> 15u)) >> 8u) / 16777215.0;
}

/// Smooth noise from 0 to 1, with lumps about one unit wide.
fn noise(p: vec3<f32>) -> f32 {
    let cell = vec3<i32>(floor(p));
    let f = fract(p);
    let s = f * f * (3.0 - 2.0 * f);
    let x = vec4(
        mix(hash(cell), hash(cell + vec3(1, 0, 0)), s.x),
        mix(hash(cell + vec3(0, 1, 0)), hash(cell + vec3(1, 1, 0)), s.x),
        mix(hash(cell + vec3(0, 0, 1)), hash(cell + vec3(1, 0, 1)), s.x),
        mix(hash(cell + vec3(0, 1, 1)), hash(cell + vec3(1, 1, 1)), s.x),
    );
    let y = mix(x.xz, x.yw, s.y);
    return mix(y.x, y.y, s.z);
}

fn line_at(p: vec3<f32>) -> vec3<f32> {
    let at = saturate((p.z - film.low.z) / (film.high.z - film.low.z)) * f32(STATIONS - 1u);
    let first = min(u32(at), STATIONS - 2u);
    let part = at - f32(first);
    let starboard = mix(film.lines[first], film.lines[first + 1u], part);
    let port = mix(film.lines[STATIONS + first], film.lines[STATIONS + first + 1u], part);
    return mix(port, starboard, smoothstep(-0.5, 0.5, p.x)).xyz;
}

/// Ground that waves run up: dark and shiny as far as they came, damp a little further.
fn wet_ground(in: VertexOutput, p: vec3<f32>, normal: vec3<f32>, pixel: f32) -> vec4<f32> {
    let broad = noise(p * 0.12) * 0.7 + noise(p * 0.5) * 0.3;
    let fine = mix(noise(p * 3.0), 0.5, smoothstep(0.1, 0.4, pixel));
    let reach = film.run_up * (0.55 + 0.9 * broad + 0.15 * fine);
    let above = p.y - reach;
    if above > 0.35 {
        discard;
    }
    let damp = 1.0 - smoothstep(-0.02, 0.22, above);
    let wet = 1.0 - smoothstep(-0.28, 0.0, above);
    var pbr = pbr_input_new();
    pbr.frag_coord = in.position;
    pbr.world_position = in.world_position;
    pbr.V = calculate_view(in.world_position, false);
    pbr.flags = MESH_FLAGS_SHADOW_RECEIVER_BIT;
    pbr.world_normal = normal;
    // Every pebble shines another way. Without that the whole beach turns into one pale mirror.
    let bumps = vec3(noise(p * 14.0), noise(p * 14.0 + 5.0), noise(p * 14.0 + 9.0)) - 0.5;
    pbr.N = normalize(normal + 1.1 * bumps * (1.0 - smoothstep(0.02, 0.1, pixel)));
    pbr.material.base_color = vec4(0.0, 0.0, 0.0, 1.0);
    pbr.material.perceptual_roughness = mix(0.6, 0.3, wet);
    pbr.material.reflectance = vec3(0.354);
    let light = apply_pbr_lighting(pbr).rgb * wet * mix(0.45, 0.12, smoothstep(0.02, 0.1, pixel));
    return through_air(film.air, main_pass_post_lighting_processing(pbr, vec4(light, 0.5 * damp)), in.world_position.xyz);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let p = (film.ship_from_render * vec4(in.world_position.xyz, 1.0)).xyz;
    let pixel = length(fwidth(p));
    let world_normal = normalize(select(-in.world_normal, in.world_normal, front));
    if film.run_up > 0.0 {
        return wet_ground(in, p, world_normal, pixel);
    }
    let normal = normalize((film.ship_from_render * vec4(world_normal, 0.0)).xyz);
    // Only the outside gets wet, not decks and rooms below the waterline.
    let middle = 0.5 * (film.low + film.high);
    let half_size = 0.5 * (film.high - film.low);
    let outward = normalize((p - middle).xz / (half_size.xz * half_size.xz) + vec2(1e-6));
    let outside = smoothstep(0.0, 0.2, dot(normal.xz, outward)) * (1.0 - smoothstep(0.75, 0.9, normal.y));
    let lines = line_at(p);
    // Water piles up against a moving bow and runs up the planks there.
    let from_bow = p.z - film.low.z;
    let piled = 0.55 * film.speed * film.speed / 19.6 * exp(-from_bow / (0.8 + 0.9 * film.speed));
    let now = lines.z + piled;
    if outside <= 0.0 || p.y > lines.x + piled + 1.6 {
        discard;
    }

    // Water runs down in streaks, so its edge is never level. Too small to see, they turn into an even tone.
    let broad = noise(p * vec3(0.7, 0.3, 0.7));
    let streaks = mix(noise(p * vec3(7.0, 0.9, 7.0) + 5.0), 0.5, smoothstep(0.05, 0.14, pixel));
    let drips = mix(noise(p * vec3(26.0, 2.2, 26.0) + 9.0), 0.5, smoothstep(0.014, 0.04, pixel));
    let ragged = 0.55 * (broad - 0.35) + 0.5 * (streaks - 0.5) + 0.22 * (drips - 0.5);
    let to_soaked = p.y - (lines.x + piled) - 0.15 - 0.6 * ragged;
    let to_dripping = p.y - (lines.y + piled) - 0.08 - 0.5 * ragged;
    // Dark wood right above the water, then a long stretch that is drying from the top.
    let soaked = 1.0 - smoothstep(-0.55, 0.3, to_soaked);
    let film_of_water = 1.0 - smoothstep(-0.35, 0.1, to_dripping);

    // Foam is left behind when a wave falls, and slides down in threads.
    let above = max(p.y - lines.z - (0.6 * streaks + 0.3 * drips + 0.8 * noise(p * vec3(1.7, 0.5, 1.7) + 3.0) - 0.85) * 0.25, 0.0);
    let sliding = p + vec3(0.0, 0.35 * film.time, 0.0);
    let threads = noise(sliding * vec3(9.0, 1.1, 9.0)) * 0.6 + noise(sliding * vec3(31.0, 5.0, 31.0)) * 0.4;
    let left_behind = 1.0 - smoothstep(0.0, max(lines.y - lines.z, 0.05) + 0.25, above);
    // White belongs into the water and the bow wave. On the planks only a ragged seam and thin threads of it stay.
    let lapping = exp(-above / 0.05);
    let much = 0.5 * left_behind * (0.3 + 0.9 * broad) + 0.4 * lapping;
    let sharp = mix(0.14, 0.35, smoothstep(0.01, 0.06, pixel));
    let foam = mix(0.3, 0.6, lapping) * smoothstep(1.0 - sharp, 1.0 + sharp, min(much, 0.72) + threads * 0.8) * step(p.y, lines.y + piled + 0.4);

    var pbr = pbr_input_new();
    pbr.frag_coord = in.position;
    pbr.world_position = in.world_position;
    pbr.V = calculate_view(in.world_position, false);
    pbr.flags = MESH_FLAGS_SHADOW_RECEIVER_BIT;
    pbr.world_normal = world_normal;
    // Thin water is wavy.
    let lens = (vec3(streaks, drips, threads) - 0.5) * 0.12 * film_of_water;
    pbr.N = normalize(world_normal + lens);
    pbr.material.base_color = vec4(vec3(0.72, 0.75, 0.75) * foam, 1.0);
    pbr.material.perceptual_roughness = mix(mix(0.5, 0.14, film_of_water), 0.95, foam);
    pbr.material.reflectance = vec3(0.354);
    let shine = max(max(0.35 * soaked, film_of_water), foam);
    // The film adds its shine and foam, and takes away light that wet wood swallows.
    let light = apply_pbr_lighting(pbr).rgb * shine;
    let cover = max(0.62 * soaked, foam);
    let fades = outside * (1.0 - smoothstep(200.0, 280.0, distance(in.world_position.xyz, view.world_position)));
    return through_air(film.air, main_pass_post_lighting_processing(pbr, vec4(light, cover) * fades), in.world_position.xyz);
}
