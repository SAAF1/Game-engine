// Hair as cards.
import bevy_pbr::render::{
    forward_io::VertexOutput,
    mesh_view_bindings::view,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};
import bevy_pbr::render::mesh_functions::get_tag;
import super::dyes::{Dyes, choice, dyed};
import super::shine::shine;
import super::strands::{card_of, samples};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> settings: vec4<f32>;  // full, white shine, coloured shine, from behind
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var<uniform> dyes: Dyes;

struct Drawn {
    @location(0) color: vec4<f32>,
    @if(MULTISAMPLED)
    @builtin(sample_mask) mask: u32,
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> Drawn {
    var p = pbr_input_from_standard_material(in, is_front);
    var card = 0.0;
    @if(VERTEX_COLORS)
    card = card_of(in.color);
    let mask = samples(in.position.xy, in.uv, card);
    if mask == 0u {
        discard;
    }
    var tone = 0.5;
    @if(VERTEX_COLORS)
    tone = p.material.base_color.g / max(in.color.g, 1e-3);
    let man = get_tag(in.instance_index);
    p.material.base_color = vec4(dyed(p.material.base_color.rgb, dyes.about, dyes.colors[choice(dyes.about, man)], man), 1.0);
    let full = settings.x > 0.5;
    // Seen from behind, a card still belongs to the same round tuft.
    p.N = normalize(in.world_normal);
    if dot(p.N, p.V) < 0.0 {
        p.N = normalize(p.N - 1.6 * dot(p.N, p.V) * p.V);
    }
    var color = apply_pbr_lighting(p);

    @if(VERTEX_TANGENTS && VERTEX_COLORS)
    if full {
        let strand = normalize(cross(in.world_normal, in.world_tangent.xyz) * in.world_tangent.w);
        // Every tuft shines at a slightly different place.
        let own = (card - 0.5) * 0.14 + (tone - 0.5) * 0.12;
        let more = shine(p, strand, own, tone, settings);
        color = vec4(color.rgb + more * view.exposure, color.a);
    }
    var out: Drawn;
    @if(MULTISAMPLED)
    out.mask = mask;
    out.color = main_pass_post_lighting_processing(p, color);
    return out;
}
