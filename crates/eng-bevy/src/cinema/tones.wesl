import bevy_core_pipeline::tonemapping::{applyAgXLog, saturation};

/// Glow and film's tones, worked out where the picture is built up instead of in two more steps over all of it. The same
/// numbers as Bevy's own `tone_mapping` gives for the grade in `mod.rs`, which bends shadows and lights alike. See `last.rs`.

struct Tones {
    white: mat3x3<f32>,
    gain: f32,
    power: f32,
    saturation: f32,
    /// How much of the finished picture is glow.
    glow: f32,
}

@group(2) @binding(0) var<uniform> tones: Tones;
@group(2) @binding(1) var table: texture_3d<f32>;
@group(2) @binding(2) var table_sampler: sampler;
/// Of the picture before this one.
@group(2) @binding(3) var glow: texture_2d<f32>;

fn toned(light: vec3<f32>) -> vec3<f32> {
    let graded = pow(max(tones.white * max(light, vec3(0.0)), vec3(0.0)) * tones.gain, vec3(tones.power));
@if(FILM)
    let at = applyAgXLog(graded) * (31.0 / 32.0) + 0.5 / 32.0;
@else
    let at = graded / (graded + 1.0) * (47.0 / 48.0) + 0.5 / 48.0;
    return saturation(textureSampleLevel(table, table_sampler, at, 0.0).rgb, tones.saturation);
}

/// `then` is where this pixel was in the picture that the glow comes from.
fn glowing(light: vec3<f32>, then: vec2<f32>) -> vec3<f32> {
    return toned(mix(light, textureSampleLevel(glow, table_sampler, then, 0.0).rgb, tones.glow));
}
