// Which parts of a hair card are hair. A pixel usually sees many hairs, so what counts is how much of it
// they cover. That share decides how many pixels, or samples of a pixel, a card fills. Every card fills
// different ones, so cards behind each other add up, without sorting. The depth pass, the shadows and the
// picture must agree, or holes appear: all of them ask here.
import bevy_pbr::render::{mesh_view_bindings::view, pbr_bindings};

// `card`: 0 to 1, different for every card.
fn threshold(pixel: vec2<f32>, uv: vec2<f32>, card: f32) -> f32 {
    // TAA shifts the picture by a different part of a pixel each frame, in eight even steps sideways. Moving
    // the noise by the same step makes the frames it averages fill different pixels. Without TAA it is 0.
    let step = view.clip_from_view[2].x * view.viewport.z * 0.5;
    let noise = fract(52.9829189 * fract(dot(floor(pixel), vec2(0.06711056, 0.00583715))) + card + step);
    // Close enough to see single hairs, their edge is just an edge.
    let texels = max(length(dpdx(uv)), length(dpdy(uv))) * f32(textureDimensions(pbr_bindings::base_color_texture).y);
    return mix(0.5, noise, saturate(texels * 1.5 - 0.25));
}

fn cover(uv: vec2<f32>) -> f32 {
    return textureSampleBias(pbr_bindings::base_color_texture, pbr_bindings::base_color_sampler, uv, view.mip_bias).a;
}

// The four samples of the pixel that are hair, one bit each. Without multisampling: all or none.
fn samples(pixel: vec2<f32>, uv: vec2<f32>, card: f32) -> u32 {
    let share = cover(uv);
    let first = threshold(pixel, uv, card);
    @if(!MULTISAMPLED)
    return select(0u, 0xffffffffu, share > first);
    @if(MULTISAMPLED) {
        var mask = 0u;
        for (var i = 0u; i < 4u; i++) {
            if share > fract(first + f32(i) * 0.25) {
                mask |= 1u << i;
            }
        }
        return mask;
    }
}

// The workshop writes each card's own number into the alpha of its colour, which stays close to 1.
fn card_of(color: vec4<f32>) -> f32 {
    return saturate((1.0 - color.a) * 10.0);
}
