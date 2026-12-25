// Hair: a white shine near the root side, a second in the hair's own colour near the tip side, and
// light that comes through from behind.
import bevy_pbr::render::{
    forward_io::VertexOutput,
    mesh_view_bindings::view,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    pbr_types::PbrInput,
};
import super::common::{Lamp, lamp, lamps, sun};
import super::strands::{card_of, samples};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> settings: vec4<f32>;  // full, white shine, coloured shine, from behind

struct Drawn {
    @location(0) color: vec4<f32>,
    @if(MULTISAMPLED)
    @builtin(sample_mask) mask: u32,
}

// Shine of a bundle of threads running along `strand`.
fn threads(strand: vec3<f32>, H: vec3<f32>, sharpness: f32) -> f32 {
    let along = dot(strand, H);
    let across = sqrt(max(1.0 - along * along, 0.0));
    return smoothstep(-1.0, 0.0, along) * pow(across, sharpness);
}

// `tone`: how light this one hair is, about 0.5.
fn shine(p: PbrInput, l: Lamp, strand: vec3<f32>, own: f32, tone: f32) -> vec3<f32> {
    let color = p.material.base_color.rgb;
    let H = normalize(l.L + p.V);
    let facing = dot(p.N, l.L);
    let lit = saturate(facing * 0.6 + 0.4) * l.shadow;
    let first = threads(normalize(strand - p.N * (0.10 + own)), H, 90.0) * 0.032 * settings.y * tone * tone * 3.0;
    let second = threads(normalize(strand + p.N * (0.16 - own)), H, 20.0) * 0.18 * settings.z;
    // From behind, only near the outline, where little hair is in the way.
    let through = pow(saturate(dot(-p.V, l.L)), 6.0) * 0.35 * settings.w;
    // Round threads catch light beyond the edge where a flat card would go dark.
    let round = (saturate(facing * 0.7 + 0.3) - saturate(facing)) * 0.32;
    return l.color * ((vec3(first) + color * second + color * round) * lit
        + sqrt(color) * color * through * l.shadow);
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
    p.material.base_color.a = 1.0;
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
        let tone = p.material.base_color.g / max(in.color.g, 1e-3);
        let own = (card - 0.5) * 0.14 + (tone - 0.5) * 0.12;
        var more = vec3(0.0);
        let list = lamps(p);
        for (var i = 0u; i < list.suns; i++) {
            more += shine(p, sun(p, i, p.world_position.xyz, p.world_normal), strand, own, tone);
        }
        for (var i = list.first; i < list.end; i++) {
            more += shine(p, lamp(p, list, i, p.world_position.xyz, p.world_normal), strand, own, tone);
        }
        color = vec4(color.rgb + more * view.exposure, color.a);
    }
    var out: Drawn;
    @if(MULTISAMPLED)
    out.mask = mask;
    out.color = main_pass_post_lighting_processing(p, color);
    return out;
}
