// A whole man who is small in the picture, in one part. Each corner's alpha says what he is made of there, in sixths:
// 0 hair, 1 eye, 2 skin, 4 cloth, 5 other cloth, 6 thin cloth. Written by `tools/characters`.
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};
import bevy_pbr::render::mesh_functions::get_tag;
import super::super::smoke::flashes::lit_by_flashes;
import super::dyes::{Dyes, choice, dyed, is_scalp};

// x: sheen of cloth.
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> settings: vec4<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var<uniform> dyes: array<Dyes, 7>;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var p = pbr_input_from_standard_material(in, is_front);
    var made_of = 4u;
@if(VERTEX_COLORS) {
    made_of = min(u32(round(in.color.a * 6.0)), 6u);
}
    let bare = p.material.base_color.rgb;
    if made_of == 2u && is_scalp(bare, dyes[2].about) > 0.5 {
        made_of = 0u;
    }
    let man = get_tag(in.instance_index);
    p.material.base_color = vec4(dyed(bare, dyes[made_of].about, dyes[made_of].colors[choice(dyes[made_of].about, man)], man), 1.0);
    // As the materials he wears up close.
    let skin = select(0.0, 1.0, made_of == 1u || made_of == 2u);
    let cloth = select(0.0, 1.0, made_of >= 4u);
    p.material.reflectance = vec3(0.12 + 0.3 * skin + 0.18 * cloth);
    p.material.diffuse_transmission *= select(0.0, 1.0, made_of == 6u);
    let grazing = pow(1.0 - saturate(abs(dot(p.N, p.V))), 3.0);
    let color = p.material.base_color.rgb;
    p.material.base_color = vec4(color + cloth * grazing * settings.x * (color * 0.8 + 0.05), 1.0);
    p.specular_occlusion *= saturate(dot(p.diffuse_occlusion, vec3(0.3333)) * 1.2);

    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(p, apply_pbr_lighting(p) + vec4(lit_by_flashes(p), 0.0));
    return out;
}
