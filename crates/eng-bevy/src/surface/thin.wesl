// Ropes thinner than a pixel break into dots. Here they never get thinner than that.
import bevy_pbr::render::mesh_view_bindings::view;

/// The least width of a rope in the picture, in pixels.
const LEAST = 1.4;

/// The width of a pixel at `position`, in metres.
fn pixel_at(position: vec3<f32>) -> f32 {
    let away = (view.clip_from_world * vec4(position, 1.0)).w;
    // Smoothing over frames asks for -1, and for less only where small pictures are joined into a finer one. The pixels
    // that count are those of the finer one.
    let finer = exp2(0.5 * min(view.mip_bias + 1.0, 0.0));
    return finer * 2.0 * away / (view.clip_from_view[1][1] * view.viewport.w);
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
    return max(0.0, 0.5 * LEAST * pixel_at(position) - (look - 1.0));
}
