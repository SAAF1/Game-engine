// Ropes thinner than a pixel break into dots. Here they never get thinner than that.
import bevy_pbr::render::mesh_view_bindings::view;

/// The least width of a rope in the picture, in pixels.
const LEAST = 1.4;

/// The same in pixels of the small pictures that a finer one is joined from. A thinner rope would miss some of their pixels:
/// the thinnest have three sides, and look as narrow as three quarters of this from some sides.
const LEAST_OF_SMALL = 1.4;

/// How much finer the picture gets than what is drawn, as the square root of the pixels' widths: 1 if no finer.
fn finer() -> f32 {
    // Smoothing over frames asks for -1, and for less only where small pictures are joined into a finer one.
    return exp2(0.5 * min(view.mip_bias + 1.0, 0.0));
}

/// The least width in pixels as `pixel_at` counts them.
fn least() -> f32 { return max(LEAST, LEAST_OF_SMALL * step(finer(), 0.999) / finer()); }

/// The width of a pixel at `position`, in metres. Those that count are between the small ones and the finer ones.
fn pixel_at(position: vec3<f32>) -> f32 {
    let away = (view.clip_from_world * vec4(position, 1.0)).w;
    return finer() * 2.0 * away / (view.clip_from_view[1][1] * view.viewport.w);
}

/// 1 for a rope about a pixel wide, 0 for one wide enough to show its round shape. A thin one shows either its lit side
/// or its dark side in each pixel, which makes stripes, so it is lit as one flat strip that faces the camera.
fn flatness(position: vec3<f32>, look: f32) -> f32 {
    return select(0.0, 1.0 - smoothstep(0.7, 2.0, (look - 1.0) / pixel_at(position)), look > 1.0);
}

/// How far a corner of a rope moves outwards, in metres along its normal. `look` is the second number of its second
/// texture coordinates: 1 plus the rope's radius. Anything up to 1 is no rope. The sun's view keeps the true width.
fn stouter(position: vec3<f32>, look: f32) -> f32 {
    if look <= 1.0 || view.clip_from_view[3][3] == 1.0 {
        return 0.0;
    }
    return max(0.0, 0.5 * least() * pixel_at(position) - (look - 1.0));
}

/// How much of a pixel a rope covers `aside` of its middle, from 0 there to 1 at its edge. One widened to be found in
/// each small picture is solid only as far as it should look, and fades from there to its edge. `join.wesl` mixes it with
/// what is behind it.
fn covering(position: vec3<f32>, look: f32, aside: f32) -> f32 {
    let shown = max(2.0 * (look - 1.0) / pixel_at(position), LEAST);
    let fades = 2.0 * (least() - shown);
    if look <= 1.0 || fades <= 0.0 {
        return 1.0;
    }
    // As much as lies under a strip as wide as the fading edge.
    let from_middle = aside * least();
    let covered = (min(shown, from_middle + 0.5 * fades) - max(-shown, from_middle - 0.5 * fades)) / fades;
    // Never all of it, so that `join.wesl` can tell it from what may be behind a rope.
    return clamp(covered, 0.0, 0.98);
}

/// How far aside of a rope's middle a place on it looks from the eye, from 0 to 1. `normal` as it comes from the corners,
/// with how it changes from pixel to pixel, which is only around the rope and never along it.
fn aside_of_middle(normal: vec3<f32>, across: vec3<f32>, down: vec3<f32>, to_eye: vec3<f32>) -> f32 {
    let around = select(down, across, dot(across, across) > dot(down, down));
    let along = cross(normal, around);
    let side = cross(along, to_eye);
    return min(abs(dot(normal, side)) / max(length(side), 1e-12), 1.0);
}
