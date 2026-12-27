// What light does on hair, whether cards or single strands: a white shine near the root side, a second in
// the hair's own colour near the tip side, and light that comes through from behind.
import bevy_pbr::render::pbr_types::PbrInput;
import super::common::{Lamp, lamp, lamps, sun};

// Shine of a bundle of threads running along `strand`.
fn threads(strand: vec3<f32>, H: vec3<f32>, sharpness: f32) -> f32 {
    let along = dot(strand, H);
    let across = sqrt(max(1.0 - along * along, 0.0));
    return smoothstep(-1.0, 0.0, along) * pow(across, sharpness);
}

// `tone`: how light this one hair is, about 0.5. `own`: how far its shine lies from its neighbours'.
// `settings`: unused, white shine, coloured shine, from behind.
fn one(p: PbrInput, l: Lamp, strand: vec3<f32>, own: f32, tone: f32, settings: vec4<f32>) -> vec3<f32> {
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

fn shine(p: PbrInput, strand: vec3<f32>, own: f32, tone: f32, settings: vec4<f32>) -> vec3<f32> {
    var all = vec3(0.0);
    let list = lamps(p);
    for (var i = 0u; i < list.suns; i++) {
        all += one(p, sun(p, i, p.world_position.xyz, p.world_normal), strand, own, tone, settings);
    }
    for (var i = list.first; i < list.end; i++) {
        all += one(p, lamp(p, list, i, p.world_position.xyz, p.world_normal), strand, own, tone, settings);
    }
    return all;
}
