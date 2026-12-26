// Eyes: a clear, wet front with the iris lying behind it. The light bends on its way in.
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_bindings,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};
import super::common::slope_of;

// Middle of the iris, its radius, and how deep it lies: 0 is flat.
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> iris: vec4<f32>;

// Depth of the iris behind the middle of the front, in metres.
const DEPTH: f32 = 0.0030;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var p = pbr_input_from_standard_material(in, is_front);
    let out_from_middle = length(in.uv - iris.xy) / iris.z;
    let clear = 1.0 - smoothstep(0.92, 1.06, out_from_middle);
    let ux = dpdx(in.uv);
    let uy = dpdy(in.uv);
    let slope = slope_of(in.world_position.xyz, in.uv, p.world_normal);

    if iris.w > 0.0 && clear > 0.0 {
        let inside = refract(-p.V, p.N, 1.0 / 1.376);
        let depth = DEPTH * iris.w * saturate(1.0 - out_from_middle * out_from_middle);
        let across = inside * (depth / max(-dot(inside, p.N), 0.3));
        let shift = vec2(
            dot(across, slope.du) / max(dot(slope.du, slope.du), 1e-12),
            dot(across, slope.dv) / max(dot(slope.dv, slope.dv), 1e-12),
        );
        let behind = textureSampleGrad(
            pbr_bindings::base_color_texture, pbr_bindings::base_color_sampler, in.uv + shift, ux, uy).rgb;
        var lid = vec3(1.0);
        @if(VERTEX_COLORS)
        lid = in.color.rgb;
        // The dark ring lies in the white and doesn't move.
        let seen = mix(p.material.base_color.rgb, behind * lid, clear);
        p.material.base_color = vec4(seen, 1.0);
    }
    // The white is damp, the front is a mirror.
    p.material.perceptual_roughness = mix(0.22, 0.07, clear);
    // The front mirrors mostly what lies ahead and above, where lids, lashes and brow are: they shade the
    // reflection more than the ball itself.
    @if(VERTEX_COLORS)
    p.specular_occlusion *= pow(saturate(in.color.g), 2.5);
    // What an iris mirrors is mostly the man's surroundings at eye level, darker than the sky Bevy reflects.
    p.specular_occlusion *= mix(1.0, 0.35, clear);

    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(p, apply_pbr_lighting(p));
    return out;
}
