// Wet wood, drawn over whatever is on a deck. Only for materials that don't show by themselves that they are wet. Water
// that stands or runs there is `aboard_surface.wesl`.
import bevy_pbr::render::{
    forward_io::VertexOutput,
    mesh_types::MESH_FLAGS_SHADOW_RECEIVER_BIT,
    pbr_functions::{apply_pbr_lighting, calculate_view, main_pass_post_lighting_processing},
    pbr_types::pbr_input_new,
};
import super::super::cinema::{air::Air, through_air::through_air};
import super::super::lumps::noise;
import super::aboard::wetness_at;

struct WetFilm {
    ship_from_render: mat4x4<f32>,
    air: Air,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> deck: WetFilm;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    // Must stay in front of the loop in `wetness_at`: the first look at the view. For hidden pixels Linux's software driver leaves
    // a loop too soon, and what was first looked up in there is lost after it. `tests/deck_film.rs` dies without this.
    let toward_eye = calculate_view(in.world_position, false);
    let p = (deck.ship_from_render * vec4(in.world_position.xyz, 1.0)).xyz;
    // The map's squares are as wide as a foot is long, twice over. A wet place's edge has tongues and fingers smaller than that.
    let strays = vec3(noise(p * 1.7 + 21.0) + 0.45 * noise(p * 5.3 + 2.0), 0.0, noise(p * 1.7 + 47.0) + 0.45 * noise(p * 5.3 + 31.0)) - vec3(0.725, 0.0, 0.725);
    let wetness = wetness_at(in.world_position.xyz + 0.65 * (strays * mat3x3(deck.ship_from_render[0].xyz, deck.ship_from_render[1].xyz, deck.ship_from_render[2].xyz)));
    if wetness < 0.02 {
        discard;
    }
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
    pbr.V = toward_eye;
    pbr.flags = MESH_FLAGS_SHADOW_RECEIVER_BIT;
    pbr.world_normal = world_normal;
    pbr.N = normalize(world_normal + (vec3(broad, spots, fine) - 0.5) * 0.06);
    pbr.material.base_color = vec4(vec3(0.0), 1.0);
    pbr.material.perceptual_roughness = mix(0.5, 0.13, film);
    pbr.material.reflectance = vec3(0.354);
    // Rails, sails and masts hide much of the sky from the deck.
    pbr.specular_occlusion = 0.4;
    var light = apply_pbr_lighting(pbr).rgb * max(0.18 * damp, film);
    // The picture can't hold more than 65504, and the sun in still water comes near.
    light = min(light, vec3(200.0));
    // Planks that are dark already need less of it to look wet, and show through more.
    let color = vec4(light, 0.42 * damp);
    return through_air(deck.air, main_pass_post_lighting_processing(pbr, color), in.world_position.xyz);
}
