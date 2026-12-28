// Skin: light sinks in and comes out redder a few millimetres on, two layers of shine, and pores.
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::view,
    pbr_bindings,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    pbr_types::PbrInput,
};
import bevy_pbr::render::mesh_functions::get_tag;
import super::super::smoke::flashes::lit_by_flashes;
import super::dyes::{Dyes, choice, dyed, is_scalp};
import super::common::{Lamp, lamp, lamps, slope_of, sun, way};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> settings: vec4<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var pores: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var pores_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var<uniform> dyes: Dyes;
// Of the hair that is painted on his scalp, under the real one.
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var<uniform> painted: Dyes;

const PI: f32 = 3.14159265;
// How far each colour creeps round a curve into the dark. Red goes farthest.
const CREEP: vec3<f32> = vec3(0.14, 0.07, 0.05);
// What is left of white light after a few millimetres of flesh.
const THROUGH: vec3<f32> = vec3(0.62, 0.13, 0.055);

// Light that went in at one place and came out at another, less the plain light Bevy already added.
// `l`: with the shadow a little beside the surface. `plain`: the shadow Bevy used.
fn sunk(p: PbrInput, l: Lamp, plain: f32, thin: f32) -> vec3<f32> {
    let color = p.material.base_color.rgb;
    let sharp = dot(p.N, l.L);
    let round = dot(p.world_normal, l.L);
    let facing = mix(vec3(round), vec3(sharp), vec3(0.35, 0.75, 0.88));
    let wrapped = saturate((facing + CREEP) / ((1.0 + CREEP) * (1.0 + CREEP)));
    // Past a shadow's edge red fades last.
    let shade = pow(vec3(l.shadow), vec3(0.78, 0.94, 1.0));
    let behind = saturate(0.25 - round) * thin * THROUGH;
    return color * l.color / PI * (wrapped * shade - saturate(sharp) * plain + behind * mix(0.4, 1.0, l.shadow));
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var p = pbr_input_from_standard_material(in, is_front);
    let man = get_tag(in.instance_index);
    let bare = p.material.base_color.rgb;
    let skin = dyed(bare, dyes.about, dyes.colors[choice(dyes.about, man)], man);
    let scalp = dyed(bare, painted.about, painted.colors[choice(painted.about, man)], man);
    p.material.base_color = vec4(mix(skin, scalp, is_scalp(bare, dyes.about)), 1.0);
    let thin = p.material.metallic;
    p.material.metallic = 0.0;
    let full = settings.z > 0.5;

    if full && settings.y > 0.0 {
        let slope = slope_of(in.world_position.xyz, in.uv, p.world_normal);
        let grain = textureSample(pores, pores_sampler, in.uv * settings.x).xyz;
        let lean = (grain.xy * 2.0 - 1.0) * settings.y;
        p.N = normalize(p.N - way(slope.du) * lean.x - way(slope.dv) * lean.y);
        let depth = grain.z;
        // Pores are dull and a little darker.
        p.material.clearcoat *= mix(0.5, 1.0, depth);
        p.material.base_color = vec4(p.material.base_color.rgb * mix(vec3(0.86, 0.80, 0.80), vec3(1.0), depth), 1.0);
    }
    if full {
        p.clearcoat_N = p.N;
        p.material.clearcoat_perceptual_roughness = clamp(p.material.perceptual_roughness * 0.56, 0.089, 1.0);
    }
    // How deep a place lies on him: from his sheet alone. What Bevy found in the picture is in `diffuse_occlusion` too,
    // already tinted by his skin. It darkens whole feet beside a deck, where nothing of what follows belongs.
    let deep = textureSampleBias(pbr_bindings::occlusion_texture, pbr_bindings::occlusion_sampler, in.uv, view.mip_bias).r;
    // Deep inside a nostril or an ear no lamp's shadow is fine enough, so the depth itself darkens it.
    let open = smoothstep(0.12, 0.5, deep);
    p.material.base_color = vec4(p.material.base_color.rgb * mix(0.12, 1.0, open), 1.0);
    p.material.reflectance *= open;
    p.material.clearcoat *= open;
    // Light from everywhere can't reach far into nostrils and ears, and neither can its reflection.
    p.specular_occlusion *= saturate(dot(p.diffuse_occlusion, vec3(0.3333)) * 1.3);
    // What bounces about in a crease comes out red.
    p.diffuse_occlusion *= pow(vec3(max(deep, 0.01)), vec3(-0.25, 0.05, 0.1));

    var color = apply_pbr_lighting(p) + vec4(lit_by_flashes(p), 0.0);

    if full && settings.w > 0.0 {
        var more = vec3(0.0);
        let list = lamps(p);
        let beside = p.world_position.xyz + p.world_normal * 0.003;
        for (var i = 0u; i < list.suns; i++) {
            let plain = sun(p, i, p.world_position.xyz, p.world_normal).shadow;
            more += sunk(p, sun(p, i, beside, p.world_normal), plain, thin);
        }
        for (var i = list.first; i < list.end; i++) {
            let plain = lamp(p, list, i, p.world_position.xyz, p.world_normal).shadow;
            more += sunk(p, lamp(p, list, i, beside, p.world_normal), plain, thin);
        }
        color = vec4(max(color.rgb + more * settings.w * view.exposure, vec3(0.0)), color.a);
    }
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(p, color);
    return out;
}
