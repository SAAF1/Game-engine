// A whole man who is small in the picture, in one part. Each corner's alpha says what he is made of there:
// 0 hair, 1/3 skin, 2/3 cloth, 1 thin cloth. Written by `tools/characters`.
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

// x: sheen of cloth.
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> settings: vec4<f32>;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var p = pbr_input_from_standard_material(in, is_front);
    var made_of = 2.0;
@if(VERTEX_COLORS) {
    made_of = in.color.a * 3.0;
}
    // As the materials he wears up close.
    let skin = saturate(1.0 - abs(made_of - 1.0));
    let cloth = saturate(made_of - 1.0);
    p.material.reflectance = vec3(0.12 + 0.3 * skin + 0.18 * cloth);
    p.material.diffuse_transmission *= saturate(made_of - 2.0);
    let grazing = pow(1.0 - saturate(abs(dot(p.N, p.V))), 3.0);
    let color = p.material.base_color.rgb;
    p.material.base_color = vec4(color + cloth * grazing * settings.x * (color * 0.8 + 0.05), 1.0);
    p.specular_occlusion *= saturate(dot(p.diffuse_occlusion, vec3(0.3333)) * 1.2);

    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(p, apply_pbr_lighting(p));
    return out;
}
