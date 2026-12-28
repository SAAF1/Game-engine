//! See `wet.rs`.
import bevy_pbr::render::{
    forward_io::VertexOutput,
    mesh_types::MESH_FLAGS_SHADOW_RECEIVER_BIT,
    mesh_view_bindings::view,
    pbr_functions::{apply_pbr_lighting, calculate_view, main_pass_post_lighting_processing},
    pbr_types::pbr_input_new,
};
import super::super::cinema::{air::Air, through_air::through_air};
import super::swash::{between, climb_of, climbed, early, faces, filled_at, kind_of, noise_at, run_up, unpacked, Bed, RISING, ShoreTerm};

struct Wet {
    shore: ShoreTerm,
    noise_origin: vec2<f32>,
    level: f32,
    waves: u32,
    air: Air,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> wet: Wet;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var<storage, read> interiors: array<vec4<f32>>;

fn node(at: vec2<u32>) -> Bed {
    return unpacked(interiors[wet.shore.first + at.y * wet.shore.size.x + at.x]);
}

struct Wetness {
    /// 0 to 1: dark, because water has soaked it.
    soaked: f32,
    /// 0 to 1: under a film of water that still shines.
    shiny: f32,
    /// 0 to 1: foam that the last wave left where it turned back.
    foam: f32,
}

/// What the last waves have left at a height above the sea's middle level.
fn left_by_waves(place: vec2<f32>, height: f32, bed: Bed, usual: f32) -> Wetness {
    // The same count as `swash` in `water.wesl`.
    let turns = 256.0 + wet.shore.turns + wet.shore.rate * bed.time + early(place).y;
    let number = floor(turns);
    var out = Wetness(0.0, 0.0, 0.0);
    for (var back = 0u; back < wet.waves; back++) {
        let up = max(usual * climb_of(place, number - f32(back)), 0.01);
        let part = turns - number + f32(back);
        let highest = up * climbed(min(part, RISING));
        let reached = smoothstep(-0.05, 0.02, highest - height);
        if reached <= 0.0 {
            continue;
        }
        // Seconds since the water has run back past here. Below zero while it is still here.
        let dry = (part - RISING * (1.0 + sqrt(saturate(1.0 - height / up)))) / wet.shore.rate;
        out.soaked = max(out.soaked, reached * exp(-max(dry, 0.0) / 60.0));
        out.shiny = max(out.shiny, reached * exp(-max(dry, 0.0) / 6.0));
        let turned = (1.0 - smoothstep(0.0, 0.12 * up + 0.02, abs(highest - height - 0.03))) * step(RISING, part);
        out.foam = max(out.foam, turned * exp(-max(part - RISING, 0.0) / wet.shore.rate / 3.0));
    }
    return out;
}

/// Ground that waves run up: dark and shiny as far as they came, damp a little further.
@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let world = in.world_position.xyz;
    let height = world.y - wet.level;
    let at = (world.xz - wet.shore.low) * wet.shore.nodes_per_metre;
    let pixel = length(fwidth(world));
    if height > 1.67 * wet.shore.run_up + 0.4 || any(at < vec2(0.0)) || any(at >= vec2<f32>(wet.shore.size - 1u)) {
        discard;
    }
    let n = vec2<u32>(at);
    let f = fract(at);
    let bed = between(
        between(node(n), node(n + vec2(1u, 0u)), f.x),
        between(node(n + vec2(0u, 1u)), node(n + vec2(1u, 1u)), f.x),
        f.y,
    );
    let place = world.xz + wet.noise_origin;
    // Too small to see, the ragged edges turn into an even tone.
    let fine = mix(noise_at(place, 4.0), 0.5, smoothstep(0.1, 0.3, pixel)) - 0.5;
    let grains = mix(noise_at(place, 16.0), 0.5, smoothstep(0.02, 0.08, pixel));
    let ragged = height + 0.08 * fine + 0.05 * (grains - 0.5);
    // Spray and the highest waves of the last hour.
    let usual = run_up(wet.shore, kind_of(bed.steep, wet.shore.longness)) * faces(bed.coast, wet.shore.travel);
    let damp = 1.0 - smoothstep(0.6 * usual, 1.45 * usual + 0.3, ragged + 0.3 * usual * (noise_at(place, 0.25) - 0.5));
    let left = left_by_waves(place, ragged, bed, usual);

    var pbr = pbr_input_new();
    pbr.frag_coord = in.position;
    pbr.world_position = in.world_position;
    pbr.V = calculate_view(in.world_position, false);
    pbr.flags = MESH_FLAGS_SHADOW_RECEIVER_BIT;
    pbr.world_normal = normalize(select(-in.world_normal, in.world_normal, front));
    // Every pebble shines another way. Without that the whole beach turns into one pale mirror.
    let bumps = vec3(noise_at(place, 16.0), noise_at(place + 5.0, 16.0), noise_at(place + 9.0, 16.0)) - 0.5;
    // Only where the last water still fills the gaps between them it lies smooth, and mirrors the sky.
    let filled = left.shiny * filled_at(place);
    let uneven = mix(mix(1.1, 0.6, left.shiny), 0.05, filled);
    pbr.N = normalize(pbr.world_normal + uneven * bumps * (1.0 - smoothstep(0.02, 0.1, pixel)));
    // Thin threads round open patches, as bubbles hang between stones.
    let lace = 1.0 - abs(2.0 * noise_at(place + 0.1 * bumps.xy, 7.0) - 1.0);
    let foam = 0.7 * smoothstep(1.25, 1.75, left.foam + 0.55 * lace + 0.35 * grains);
    pbr.material.base_color = vec4(vec3(0.72, 0.75, 0.75) * foam, 1.0);
    pbr.material.perceptual_roughness = mix(mix(mix(0.6, 0.2, left.shiny), 0.08, filled), 0.95, foam);
    // Water reflects 2% of light that hits it straight on.
    pbr.material.reflectance = vec3(0.354);
    let shine = left.soaked * mix(mix(0.2, 0.8, left.shiny), 1.0, filled) * mix(1.0, 0.22, smoothstep(0.02, 0.1, pixel) * (1.0 - filled));
    let light = apply_pbr_lighting(pbr).rgb * max(shine, foam);
    let cover = max(max(0.64 * left.soaked, 0.28 * damp), foam);
    return through_air(wet.air, main_pass_post_lighting_processing(pbr, vec4(light, cover)), world);
}
