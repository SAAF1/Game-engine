// The long path of light that a lamp draws on the water.
import bevy_pbr::render::pbr_types::PbrInput;
import super::super::character::common::{lamp, lamps};

/// What ripples mirror of the lamps, which Bevy's own share leaves out: `glint_shape` makes that fit the sun or moon alone.
/// Real slopes follow a bell curve (Beckmann), so the path stays narrow and has no wide pale tails.
fn lamp_glints(p: PbrInput) -> vec3<f32> {
    let list = lamps(p);
    var sum = vec3(0.0);
    if list.first == list.end {
        return sum;
    }
    // The water's roughness is chosen to spread the wide sky, and would make a pool of a lamp. Half of it leaves streaks.
    let rough = 0.5 * p.material.perceptual_roughness * p.material.perceptual_roughness;
    let spread = max(rough * rough, 1e-6);
    let NoV = max(dot(p.N, p.V), 0.02);
    for (var i = list.first; i < list.end; i++) {
        let one = lamp(p, list, i, p.world_position.xyz, p.world_normal);
        let NoL = dot(p.N, one.L);
        if NoL <= 0.0 || one.shadow <= 0.0 {
            continue;
        }
        let H = normalize(p.V + one.L);
        let up = max(dot(p.N, H) * dot(p.N, H), 0.001);
        let facets = exp((up - 1.0) / (up * spread)) / (3.14159265 * spread * up * up);
        let mirrored = 0.02 + 0.98 * pow(1.0 - saturate(dot(p.V, H)), 5.0);
        // Bumps hide each other at flat angles, with Smith's formula as in Bevy.
        let hidden = 0.5 / (NoL * sqrt(NoV * NoV * (1.0 - spread) + spread) + NoV * sqrt(NoL * NoL * (1.0 - spread) + spread));
        sum += one.color * one.shadow * facets * mirrored * hidden * NoL;
    }
    return sum;
}
