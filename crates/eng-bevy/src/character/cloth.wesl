// Cloth: threads up close, and fuzz that catches light at the edges.
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};
import bevy_pbr::render::mesh_functions::get_tag;
import super::super::smoke::flashes::lit_by_flashes;
import super::dyes::{Dyes, choice, dyed};
import super::common::{slope_of, way};

// x: threads across the sheet. y: sheen. z: depth of the threads. w: how wet it is.
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> settings: vec4<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var<uniform> dyes: Dyes;

const PI: f32 = 3.14159265;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var p = pbr_input_from_standard_material(in, is_front);
    let man = get_tag(in.instance_index);
    p.material.base_color = vec4(dyed(p.material.base_color.rgb, dyes.about, dyes.colors[choice(dyes.about, man)], man), 1.0);
    if settings.z > 0.0 {
        let t = in.uv * settings.x;
        let wide = fwidth(t);
        // Threads narrower than about two pixels would only flicker.
        let near = 1.0 - smoothstep(0.25, 0.55, max(wide.x, wide.y));
        if near > 0.0 {
            // Plain weave: over one, under one. Each thread is a small arch.
            let cell = floor(t);
            let over = abs((cell.x + cell.y) % 2.0) < 0.5;
            let f = fract(t) * 2.0 - 1.0;
            let lean = select(vec2(f.x * 0.35, f.y), vec2(f.x, f.y * 0.35), over);
            let slope = slope_of(in.world_position.xyz, in.uv, p.world_normal);
            p.N = normalize(p.N + (way(slope.du) * lean.x + way(slope.dv) * lean.y) * 0.55 * near * settings.z);
            let gap = max(abs(f.x), abs(f.y));
            let dark = 1.0 - 0.45 * near * smoothstep(0.72, 1.0, gap);
            // No two threads were spun alike.
            let id = select(cell.y + 0.37, cell.x, over);
            let own = 1.0 + near * 0.16 * (fract(sin(id * 12.9898) * 43758.5453) - 0.5);
            p.material.base_color = vec4(p.material.base_color.rgb * dark * own, 1.0);
        }
    }
    let wet = settings.w;
    if wet > 0.0 {
        // Rain comes from above: shoulders are soaked first, and it creeps down from there.
        let soaked = wet * saturate(0.55 + 0.6 * wet + 0.5 * p.world_normal.y);
        let dry = p.material.base_color.rgb;
        p.material.base_color = vec4(mix(dry, pow(max(dry, vec3(0.0)), vec3(1.25)) * 0.55, soaked), 1.0);
        p.material.perceptual_roughness = mix(p.material.perceptual_roughness, 0.42, 0.8 * soaked);
    }
    let grazing = pow(1.0 - saturate(abs(dot(p.N, p.V))), 3.0);
    let color = p.material.base_color.rgb;
    p.material.base_color = vec4(color + grazing * settings.y * (1.0 - wet) * (color * 0.8 + 0.05), 1.0);
    p.specular_occlusion *= saturate(dot(p.diffuse_occlusion, vec3(0.3333)) * 1.2);

    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(p, apply_pbr_lighting(p) + vec4(lit_by_flashes(p), 0.0));
    return out;
}
