// The light of rooms on what the picture shows, once for each four or nine of its dots. `volume.wesl` works it out and says how it is
// read. Drawn before the picture, when it is known how far away everything is and where it faces.

import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;
import bevy_pbr::light_probe::irradiance_volume::{see, seen_there};
import bevy_pbr::render::{
    clustered_forward::{unpack_clusterable_object_index_ranges, view_fragment_cluster_index},
    mesh_view_bindings::{depth_prepass_texture, normal_prepass_texture, view},
};

struct Found {
    @location(0) x: vec4<f32>,
    @location(1) y: vec4<f32>,
    @location(2) z: vec4<f32>,
    /// Both rooms, the share of the second, and which volume it is in.
    @location(3) place: vec4<f32>,
}

@fragment
fn seen(in: FullscreenVertexOutput) -> Found {
    var out: Found;
    let dot_at = seen_there(vec2<i32>(in.position.xy), vec2<i32>(view.main_pass_viewport.zw));
    let there = dot_at + vec2<i32>(view.main_pass_viewport.xy);
    let code = textureLoad(depth_prepass_texture, there, 0);
    if code <= 0.0 {
        return out;
    }
    let uv = (vec2<f32>(dot_at) + 0.5) / view.main_pass_viewport.zw;
    let place = view.world_from_clip * vec4(uv * vec2(2.0, -2.0) + vec2(-1.0, 1.0), code, 1.0);
    let world = place.xyz / place.w;
    let N = normalize(textureLoad(normal_prepass_texture, there, 0).xyz * 2.0 - 1.0);
    let ahead = -view.clip_from_view[3][2] / code;
    var ranges = unpack_clusterable_object_index_ranges(view_fragment_cluster_index(vec2<f32>(there) + 0.5, ahead, false));
    let found = see(world, N, &ranges);
    out.x = vec4(found.light[0], found.open.x);
    out.y = vec4(found.light[1], found.open.y);
    out.z = vec4(found.light[2], found.open.z);
    out.place = vec4(found.rooms, found.place);
    return out;
}
