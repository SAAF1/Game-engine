// What a wave throws over a ship's rail, as one sheet from the outside of her planks to where it comes down on deck, see
// `over_rail.rs`. Its light, its ripples and its foam are those of the sea, see `water.wesl`.
import bevy_pbr::render::{
    forward_io::Vertex,
    mesh_types::MESH_FLAGS_SHADOW_RECEIVER_BIT,
    mesh_view_bindings::view,
    pbr_functions::{apply_pbr_lighting, calculate_view, main_pass_post_lighting_processing},
    pbr_lighting::F_AB,
    pbr_types::pbr_input_new,
    view_transformations::position_world_to_clip,
};
import super::super::cinema::through_air::through_air;
import super::swash::noise_at;
import super::water::{Foam, facing, foam, foam_color, glint_shape, sea, tile, water_mirrors};

/// The same as in `over_rail.rs`.
const MOST: u32 = 4u;

struct Spill {
    /// The middle of the rail there.
    place: vec3<f32>,
    /// Seconds since the first of it was over the rail.
    ago: f32,
    /// Level, away from the ship.
    outward: vec3<f32>,
    /// Seconds for which more comes.
    lasts: f32,
    /// How fast it passes the rail, m/s.
    inward: f32,
    upward: f32,
    /// How deep it falls, metres, and for how many seconds. Before that it climbed for so many.
    falls: f32,
    flight: f32,
    climbed: f32,
    half: f32,
    /// How much comes over each metre of rail in all, m².
    much: f32,
    seed: f32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(20) var<uniform> spills: array<Spill, MOST>;

const G: f32 = 9.81;

struct Seen {
    @builtin(position) position: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    /// Where in the water: metres along the rail, and metres that passed it before this did. It never changes.
    @location(2) mark: vec2<f32>,
    /// How thick the sheet is, metres, and what part of its fall is over.
    @location(3) thick: f32,
    @location(4) fallen: f32,
    @location(5) @interpolate(flat) seed: f32,
}

/// The same water is always as fast as it was when it passed the rail, and no two parts of a wave are alike.
fn way(s: Spill, metres: f32, born: f32) -> vec3<f32> {
    let age = s.ago - born;
    let q = vec2(metres, born * 3.0) + s.seed;
    let broad = noise_at(q, 0.8) - 0.5;
    let narrow = noise_at(q + 31.0, 2.6) - 0.5;
    let ends = metres / s.half;
    let faster = 1.0 + 0.6 * broad + 0.35 * narrow - 0.25 * ends * ends;
    // What comes last has less behind it.
    let late = saturate(born / s.lasts);
    let flies = max(age, 0.0);
    let inward = s.inward * faster * flies - 0.25 * min(age, 0.0) - 0.12;
    let high = s.upward * (0.95 + 0.22 * broad + 0.06 * narrow - 0.3 * ends * ends - 0.6 * late * late) * age - 0.5 * G * age * age;
    let along = vec3(-s.outward.z, 0.0, s.outward.x);
    // Its top is lumpy, and lumps move on with the water.
    let lumps = (0.16 * narrow + 0.1 * (noise_at(q + 63.0, 5.5) - 0.5)) * smoothstep(-0.25, 0.05, age);
    return along * metres * (1.0 + 0.1 * flies) - s.outward * inward + vec3(0.0, high + lumps, 0.0);
}

@vertex
fn vertex(in: Vertex) -> Seen {
    var out: Seen;
    out.position = vec4(2.0, 2.0, 2.0, 1.0);
    let s = spills[u32(in.position.z)];
    // It goes on below the deck, whose planks and water cut it off.
    let oldest = min(s.ago, s.flight * 1.35);
    let youngest = max(s.ago - s.lasts, -s.climbed);
    if s.much <= 0.0 || youngest >= oldest {
        return out;
    }
    let ends = 2.0 * in.position.x - 1.0;
    let metres = ends * s.half * 1.15;
    let born = s.ago - mix(oldest, youngest, in.position.y);
    let age = s.ago - born;
    let here = way(s, metres, born);
    let aside = way(s, metres + 0.06, born) - here;
    let later = way(s, metres, born + 0.02) - here;
    out.world = s.place + here;
    out.position = position_world_to_clip(out.world);
    out.normal = normalize(cross(aside, later) + vec3(0.0, 1e-6, 0.0));
    out.mark = vec2(metres, born * 3.0);
    // What passes each second, as the calculation lets it land, spread over how fast it moves here.
    let part = saturate(born / s.lasts);
    let passes = s.much * 12.0 * part * (1.0 - part) * (1.0 - part) / s.lasts;
    let speed = length(vec2(s.inward, s.upward - G * age));
    let lumps = 0.35 + 1.3 * noise_at(out.mark + s.seed + 7.0, 1.7);
    out.thick = passes / max(speed, 1.0) * 1.4 * saturate(1.0 - ends * ends) * lumps;
    out.fallen = age / s.flight;
    out.seed = s.seed;
    return out;
}

@fragment
fn fragment(in: Seen) -> @location(0) vec4<f32> {
    let to_eye = calculate_view(vec4(in.world, 1.0), false);
    let finer = exp2(0.8 * view.mip_bias);
    let dx = dpdx(in.mark) * finer;
    let dy = dpdy(in.mark) * finer;
    var normal = normalize(in.normal);
    normal *= select(-1.0, 1.0, dot(normal, to_eye) >= 0.0);

    // It thins out into threads and holes, the more the longer it falls.
    let q = in.mark + in.seed;
    let threads = 0.5 * noise_at(vec2(q.x, 0.45 * q.y), 3.2) + 0.3 * noise_at(vec2(q.x, 0.5 * q.y) + 5.0, 7.5) + 0.2 * noise_at(q + 11.0, 17.0);
    let falls = smoothstep(-0.1, 1.0, in.fallen);
    let left = in.thick - mix(0.022, 0.12, falls) * threads;
    let whole = smoothstep(0.0, mix(0.008, 0.03, falls), left);

    // Clear and green where it stands over the rail, beaten white where it is thin and where it comes down.
    let thin = 1.0 - smoothstep(0.01, 0.06, left);
    let amount = saturate(0.28 + 0.5 * falls + 0.35 * thin + 0.5 * (threads - 0.5));
    let froth = foam(q, amount, 0.0, dx, dy);
    let bubbles = saturate(froth.cover);
    let ripples = tile(1u, q, dx, dy) + tile(2u, q, dx, dy) + tile(3u, q, dx, dy);
    let hidden = max(ripples.z - dot(ripples.xy, ripples.xy), 0.0);
    let aside = normalize(cross(normal, vec3(0.0, 1.0, 0.0)) + vec3(1e-5, 0.0, 0.0));
    let upward = cross(aside, normal);
    let tilt = ripples.xy + froth.slope;
    normal = normalize(normal - aside * tilt.x - upward * tilt.y);
    let square = clamp(abs(dot(normal, to_eye)), 0.05, 1.0);

    let airy = saturate(0.25 + 0.6 * falls);
    let color = mix(vec3(0.012, 0.048, 0.044), vec3(0.10, 0.18, 0.175), 0.7 * airy);
    let murk = 1.0 - exp(-(2.0 + 9.0 * airy) * max(left, 0.0) / square);
    let hides = max(murk, bubbles);

    var pbr = pbr_input_new();
    pbr.frag_coord = in.position;
    pbr.world_position = vec4(in.world, 1.0);
    pbr.V = to_eye;
    pbr.flags = MESH_FLAGS_SHADOW_RECEIVER_BIT;
    pbr.world_normal = normal;
    pbr.N = facing(normal, to_eye);
    let rough = sqrt(sqrt(sea.roughness + 2.0 * hidden + 1e-5));
    pbr.material.base_color = vec4(mix(color * hides, foam_color(froth.thick), bubbles), 1.0);
    pbr.material.perceptual_roughness = mix(rough, 0.95, bubbles);
    pbr.diffuse_occlusion = vec3(saturate(0.55 + 0.6 * threads));
    let bell = mix(glint_shape(pbr.N, to_eye, rough), 1.0, bubbles);
    pbr.material.reflectance = vec3(0.354 * sqrt(bell));
    let usual = F_AB(pbr.material.perceptual_roughness, square);
    let share = water_mirrors(square, 0.5 * hidden);
    let corrected = mix(share / (0.02 * bell * usual.x + usual.y), 1.0, bubbles) * 0.99 / min(0.99 * bell, 1.0);
    pbr.specular_occlusion = 0.8 * corrected;
    let light = min(apply_pbr_lighting(pbr).rgb, vec3(200.0));

    let cover = whole * (1.0 - (1.0 - hides) * (1.0 - share));
    // What is left out must not leave its depth, see `over_rail.rs`.
    if !(cover >= 0.04) {
        discard;
    }
    let shaded = main_pass_post_lighting_processing(pbr, vec4(light * whole, cover));
    return through_air(sea.air, shaded, in.world);
}
