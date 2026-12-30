// How far one sees in each column of the box of air, so that no light is worked out for air behind walls.

import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;
import bevy_pbr::render::mesh_view_bindings::view;
import super::fog::CELLS;

@group(2) @binding(1) var depth: texture_depth_2d;

/// Looks at every fourth dot of the picture. Through a narrower gap nobody misses the fog.
const EVERY: i32 = 4;

/// Metres straight ahead. The columns beside it count too, because the picture is smoothed over them.
@fragment
fn reach(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let size = view.main_pass_viewport.zw;
    let wide = size / vec2<f32>(CELLS.xy);
    let first = vec2<i32>(floor(in.position.xy - 1.5) * wide);
    let last = vec2<i32>(ceil((floor(in.position.xy) + 2.0) * wide));
    let corner = vec2<i32>(view.main_pass_viewport.xy);
    var far = 1.0;
    for (var y = first.y; y <= last.y; y += EVERY) {
        for (var x = first.x; x <= last.x; x += EVERY) {
            far = min(far, textureLoad(depth, corner + clamp(vec2(x, y), vec2(0), vec2<i32>(size) - 1), 0));
        }
    }
    return vec4(view.clip_from_view[3][2] / max(far, 1e-9), 0.0, 0.0, 1.0);
}
