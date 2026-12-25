import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_functions::get_world_from_local,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
};

// Filled in by `mod.rs`.
struct SurfaceTerms {
    wear_color: vec3<f32>,
    wear: f32,
    variation: f32,
    grime: f32,
    soak: f32,
    wetness: f32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> terms: SurfaceTerms;

fn hash(p: vec3<i32>) -> f32 {
    var h = bitcast<u32>(p.x) * 0x8da6b343u + bitcast<u32>(p.y) * 0xd8163841u + bitcast<u32>(p.z) * 0xcb1ab31fu;
    h = (h ^ (h >> 15u)) * 0x2c1b3c6du;
    h = (h ^ (h >> 12u)) * 0x297a2d39u;
    return f32((h ^ (h >> 15u)) >> 8u) / 16777215.0;
}

/// Smooth noise from 0 to 1, with lumps about one unit wide.
fn noise(p: vec3<f32>) -> f32 {
    let cell = vec3<i32>(floor(p));
    let f = fract(p);
    let s = f * f * (3.0 - 2.0 * f);
    let x = vec4(
        mix(hash(cell), hash(cell + vec3(1, 0, 0)), s.x),
        mix(hash(cell + vec3(0, 1, 0)), hash(cell + vec3(1, 1, 0)), s.x),
        mix(hash(cell + vec3(0, 0, 1)), hash(cell + vec3(1, 0, 1)), s.x),
        mix(hash(cell + vec3(0, 1, 1)), hash(cell + vec3(1, 1, 1)), s.x),
    );
    let y = mix(x.xz, x.yw, s.y);
    return mix(y.x, y.y, s.z);
}

/// The same with finer lumps on top. Lumps smaller than a pixel are left out, so nothing glitters.
fn rough_noise(p: vec3<f32>, pixel: f32) -> f32 {
    var sum = 0.0;
    var size = 0.5;
    var q = p;
    var width = pixel;
    for (var i = 0; i < 4; i++) {
        sum += size * mix(noise(q), 0.5, smoothstep(0.3, 0.8, width));
        q = q * 2.13 + 17.3;
        width *= 2.13;
        size *= 0.5;
    }
    return sum / 0.9375;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, is_front);
    pbr.material.base_color = alpha_discard(pbr.material.flags, pbr.material.alpha_cutoff, pbr.material.base_color);

    // Where this is on the model, in metres, so that the marks move with it.
    let place = get_world_from_local(in.instance_index);
    let offset = in.world_position.xyz - place[3].xyz;
    let at = vec3(
        dot(place[0].xyz, offset) / dot(place[0].xyz, place[0].xyz),
        dot(place[1].xyz, offset) / dot(place[1].xyz, place[1].xyz),
        dot(place[2].xyz, offset) / dot(place[2].xyz, place[2].xyz),
    );
    let up = dot(normalize(place[1].xyz), pbr.world_normal);
    let pixel = length(fwidth(at));

    // The second set of texture coordinates: a number for each piece, then dirt below a half and wear above it.
    var piece = 0.5;
    var edge = 0.0;
    var corner = 0.0;
@if(VERTEX_UVS_B) {
    piece = in.uv_b.x;
    edge = saturate(in.uv_b.y * 2.0 - 1.0);
    corner = saturate(1.0 - in.uv_b.y * 2.0);
}

    let broad = rough_noise(at * 0.9 + 3.1, pixel * 0.9);
    let patches = rough_noise(at * 5.0, pixel * 5.0);
    let grain = rough_noise(at * 38.0, pixel * 38.0);

    var color = pbr.material.base_color.rgb;
    var rough = pbr.material.perceptual_roughness;

    // No two pieces have aged alike: brightness, then a little towards warm or cold.
    let tone = fract(piece * 7.31) - 0.5;
    color *= 1.0 + terms.variation * (2.0 * (piece - 0.5) + 0.9 * (broad - 0.5));
    color *= 1.0 + terms.variation * tone * vec3(0.35, 0.0, -0.4);

    // Wear eats in from the edges, in patches, and the scan's own light and dark breaks up its outline.
    let light = dot(pbr.material.base_color.rgb, vec3(0.3, 0.6, 0.1));
    let worn = edge * 0.6 + (patches - 0.5) * 2.0 + (grain - 0.5) * 0.9 + (terms.wear - 0.5) * 0.8 - 0.44;
    let wear = smoothstep(0.02, 0.22, worn) * saturate(terms.wear * 2.0);
    color = mix(color, terms.wear_color * (0.55 + 0.9 * grain) * mix(1.0, saturate(light * 4.0), 0.35), wear);
    rough = mix(rough, mix(0.75, 0.38, pbr.material.metallic), wear);

    // Dirt lies in corners, runs down upright faces, and gathers low down.
    let streaks = rough_noise(vec3(at.x * 9.0, at.y * 0.7, at.z * 9.0), pixel * 9.0) * (1.0 - abs(up));
    let dirt = saturate(terms.grime * (corner * 1.3 + smoothstep(0.52, 0.8, patches) * 0.5 + smoothstep(0.5, 0.85, streaks) * 0.7));
    color = mix(color, color * vec3(0.3, 0.26, 0.21) + vec3(0.006, 0.005, 0.003), dirt);
    rough = mix(rough, 0.92, dirt * 0.6);

    // Water: soaks in and darkens, leaves a film that shines, and stands in puddles on flat places.
    if terms.wetness > 0.0 {
        let film = saturate(terms.wetness * 1.6 - 0.35 + (broad - 0.5) * 1.6 + (patches - 0.5) * 0.5) * saturate(0.75 + 0.5 * up);
        let puddle = smoothstep(0.93, 0.99, up) * smoothstep(0.0, 0.12, broad * 0.75 + patches * 0.25 - 0.97 + terms.wetness * 0.66) * (1.0 - edge * 0.6);
        color = mix(color, pow(max(color, vec3(0.0)), vec3(1.25)) * 0.36, film * terms.soak);
        rough = mix(rough, mix(0.16, 0.4, terms.soak * (1.0 - terms.wetness)), film * 0.95);
        rough = mix(rough, 0.07, puddle);
        color *= 1.0 - 0.3 * puddle;
        pbr.N = normalize(mix(pbr.N, pbr.world_normal, 0.4 * film + 0.6 * puddle));
    }

    pbr.material.base_color = vec4(max(color, vec3(0.0)), pbr.material.base_color.a);
    pbr.material.perceptual_roughness = clamp(rough, 0.05, 1.0);

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
