// A film of water on deck, drawn over whatever is there. It is only there until the materials ask `wetness_at`
// themselves, see `wet.wesl`.
import bevy_pbr::render::{
    forward_io::VertexOutput,
    mesh_types::MESH_FLAGS_SHADOW_RECEIVER_BIT,
    pbr_functions::{apply_pbr_lighting, calculate_view, main_pass_post_lighting_processing},
    pbr_types::pbr_input_new,
};
import super::film::noise;
import super::wet::wetness_at;

struct DeckFilm {
    ship_from_render: mat4x4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> deck: DeckFilm;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let wetness = wetness_at(in.world_position.xyz);
    if wetness < 0.02 {
        discard;
    }
    let p = (deck.ship_from_render * vec4(in.world_position.xyz, 1.0)).xyz;
    let pixel = length(fwidth(p));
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
    let damp = smoothstep(0.0, 0.3, 1.5 * wetness - ragged * 0.9);
    // Water runs off soon. What is left stands in shallow pools, and the rest is only dark.
    let pools = 0.6 * noise(p * vec3(0.9, 0.9, 0.35) + 11.0) + 0.25 * spots + 0.15 * fine;
    let film = smoothstep(0.0, 0.1, 0.9 * wetness - pools - 0.36);
    var pbr = pbr_input_new();
    pbr.frag_coord = in.position;
    pbr.world_position = in.world_position;
    pbr.V = calculate_view(in.world_position, false);
    pbr.flags = MESH_FLAGS_SHADOW_RECEIVER_BIT;
    pbr.world_normal = world_normal;
    pbr.N = normalize(world_normal + (vec3(broad, spots, fine) - 0.5) * 0.06);
    pbr.material.base_color = vec4(0.0, 0.0, 0.0, 1.0);
    pbr.material.perceptual_roughness = mix(0.5, 0.13, film);
    pbr.material.reflectance = vec3(0.354);
    // Rails, sails and masts hide much of the sky from the deck.
    pbr.specular_occlusion = 0.4;
    let light = apply_pbr_lighting(pbr).rgb * max(0.18 * damp, film);
    return main_pass_post_lighting_processing(pbr, vec4(light, 0.42 * damp));
}
