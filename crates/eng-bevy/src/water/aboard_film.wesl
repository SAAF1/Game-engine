// A film of water on deck, drawn over whatever is there. It is only there until the materials ask `wetness_at`
// themselves, see `aboard.wesl`.
import bevy_pbr::render::{
    forward_io::VertexOutput,
    mesh_types::MESH_FLAGS_SHADOW_RECEIVER_BIT,
    pbr_functions::{apply_pbr_lighting, calculate_view, main_pass_post_lighting_processing},
    pbr_types::pbr_input_new,
};
import super::super::cinema::{air::Air, through_air::through_air};
import super::film::noise;
import super::aboard::{running, water_at};

struct WetFilm {
    ship_from_render: mat4x4<f32>,
    air: Air,
    /// 0 where the surfaces themselves show that they are wet. Then this is only the water that runs over them.
    soaks: f32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> deck: WetFilm;

@group(constants::MATERIAL_BIND_GROUP) @binding(1) var foam: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var foam_sampler: sampler;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let water = water_at(in.world_position.xyz);
    let wetness = water.x;
    if max(wetness * deck.soaks, water.y) < 0.02 {
        discard;
    }
    let p = (deck.ship_from_render * vec4(in.world_position.xyz, 1.0)).xyz;
    let pixel = length(fwidth(p));
    let dx = dpdx(p.xz);
    let dy = dpdy(p.xz);
    let world_normal = normalize(select(-in.world_normal, in.world_normal, front));
    let up = (deck.ship_from_render * vec4(world_normal, 0.0)).y;
    if up < -0.3 {
        discard;
    }
    // Spots at first and at last, one wet surface in between. On upright planks it runs down.
    let runs = mix(vec3(9.0, 1.0, 9.0), vec3(5.0), smoothstep(0.3, 0.8, up));
    let broad = noise(p * 1.3 + 3.0);
    let spots = mix(noise(p * runs), 0.5, smoothstep(0.05, 0.2, pixel));
    let fine = mix(noise(p * runs * 3.7 + 7.0), 0.5, smoothstep(0.015, 0.06, pixel));
    let ragged = 0.45 * broad + 0.35 * spots + 0.2 * fine;
    let damp = deck.soaks * smoothstep(0.0, 0.3, 1.5 * wetness - ragged * 0.9);
    // Water runs off soon. What is left stands in shallow pools, and the rest is only dark.
    let pools = 0.6 * noise(p * vec3(0.9, 0.9, 0.35) + 11.0) + 0.25 * spots + 0.15 * fine;
    var film = deck.soaks * smoothstep(0.0, 0.1, 0.9 * wetness - pools - 0.36);
    // A sea that came aboard: clear, a hand deep, with ripples. White only in broken lines along its front.
    var white = 0.0;
    var waves = vec2(0.0);
    var stands = 0.0;
    let deep = water.y * smoothstep(0.5, 0.8, up);
    if deep > 0.01 {
        let runs = running(in.world_position.xyz);
        // Its edge has fingers a hand or two wide.
        let edge = deep - 0.3 * noise(p * 2.3 + 5.0) - 0.15 * noise(vec3(p.x + 0.6 * p.z, 2.0, p.z - 0.6 * p.x) * 5.0);
        let body = smoothstep(0.0, 0.1, edge);
        film = max(film, body);
        stands = body;
        for (var i = 0; i < 2; i++) {
            let q = p.xz - runs[i].xy + f32(i) * 0.77;
            // Large holes and small bubbles, turned against each other. The pattern says how much foam it takes to
            // turn a spot white.
            let large = textureSampleGrad(foam, foam_sampler, q * 0.31, dx * 0.31, dy * 0.31);
            let turned = vec2(q.x * 0.8 - q.y * 0.6, q.x * 0.6 + q.y * 0.8);
            let small = textureSampleGrad(foam, foam_sampler, turned * 1.1, dx * 1.1, dy * 1.1);
            let takes = 0.65 * large.x + 0.35 * small.x;
            let much = mix(0.16, 0.6, body * (1.0 - smoothstep(0.03, 0.22, edge)));
            white += (1.0 - runs[i].z) * body * smoothstep(takes - 0.07, takes + 0.07, much);
            waves += (1.0 - runs[i].z) * body * (large.zw + 0.4 * small.zw);
        }
    }
    var pbr = pbr_input_new();
    pbr.frag_coord = in.position;
    pbr.world_position = in.world_position;
    pbr.V = calculate_view(in.world_position, false);
    pbr.flags = MESH_FLAGS_SHADOW_RECEIVER_BIT;
    pbr.world_normal = world_normal;
    pbr.N = normalize(world_normal + (vec3(broad, spots, fine) - 0.5) * 0.06 + vec3(waves.x, 0.0, waves.y) * mix(0.35, 0.9, stands));
    pbr.material.base_color = vec4(vec3(0.75 * white), 1.0);
    pbr.material.perceptual_roughness = mix(mix(mix(0.5, 0.13, film), 0.06, stands), 0.7, white);
    pbr.material.reflectance = vec3(0.354);
    // Rails, sails and masts hide much of the sky from the deck.
    pbr.specular_occlusion = mix(0.4, mix(0.42, 0.6, deck.soaks), stands);
    var light = apply_pbr_lighting(pbr).rgb * max(max(0.18 * damp, film), white);
    // The picture can't hold more than 65504, and the sun in still water comes near.
    light = min(light, vec3(200.0));
    // Planks that are dark already need less of it to look wet, and show through more.
    let hides = mix(0.42, 0.74, deck.soaks);
    let color = vec4(light, mix(mix(0.42 * damp, hides, stands), 0.92, white));
    return through_air(deck.air, main_pass_post_lighting_processing(pbr, color), in.world_position.xyz);
}
