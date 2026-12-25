// A single strand of hair is a ribbon that always faces the camera. The file holds only its middle line,
// each point twice. It is never drawn thinner than a pixel: a thinner strand fills a share of the pixels
// it passes through instead, or it would break into dots.
import bevy_pbr::render::mesh_view_bindings::view;

struct Ribbon {
    // From the middle line to this edge, in metres.
    aside: vec3<f32>,
    share: f32,
}

// `along`: which way the strand runs. `side`: -1 or 1. `radius`: in metres.
fn ribbon(middle: vec3<f32>, along: vec3<f32>, side: f32, radius: f32) -> Ribbon {
    // Shadow maps of the sun look in parallel.
    let parallel = view.clip_from_view[3].w == 1.0;
    let to_eye = select(view.world_position - middle, view.world_from_view[2].xyz, parallel);
    let depth = select(abs(dot(to_eye, view.world_from_view[2].xyz)), 1.0, parallel);
    let half_pixel = depth / (view.clip_from_view[1].y * view.viewport.w);
    let half = max(radius, half_pixel);
    let across = cross(along, to_eye);
    return Ribbon(across / max(length(across), 1e-9) * side * half, radius / half);
}
