// Smooths the box of air over time and adds it up from the camera on.

import super::fog::{Box, CELLS, TILES, ahead_at, share_at};

@group(0) @binding(0) var<uniform> box: Box;
@group(0) @binding(1) var cells: texture_2d<f32>;
@group(0) @binding(2) var last: texture_3d<f32>;
@group(0) @binding(3) var smoothly: sampler;
@group(0) @binding(4) var next: texture_storage_3d<rgba16float, write>;
@group(0) @binding(5) var sums: texture_storage_2d<rgba16float, write>;

/// The share of a new picture in what is kept, once there have been a few.
const NEW: f32 = 0.08;

@compute @workgroup_size(8, 8, 1)
fn gather(@builtin(global_invocation_id) id: vec3<u32>) {
    let uv = (vec2<f32>(id.xy) + 0.5) / vec2<f32>(CELLS.xy);
    let ray = box.ahead + box.right * (2.0 * uv.x - 1.0) + box.up * (1.0 - 2.0 * uv.y);
    let along = length(ray);
    var sum = vec3(0.0);
    var left = 1.0;
    for (var slice = 0u; slice < CELLS.z; slice++) {
        let flat_at = vec2(slice % TILES.x, slice / TILES.x) * CELLS.xy + id.xy;
        var air = textureLoad(cells, flat_at, 0);
        let middle = ahead_at((f32(slice) + 0.5) / f32(CELLS.z));
        let was = box.before * vec4(box.eye + ray * middle, 1.0);
        let place = vec3(was.xy / max(was.w, 1e-3) * vec2(0.5, -0.5) + 0.5, share_at(max(was.w, 0.0)));
        if box.known > 0u && was.w > 0.0 && all(place.xy > vec2(0.0)) && all(place.xy < vec2(1.0)) {
            air = mix(textureSampleLevel(last, smoothly, place, 0.0), air, max(NEW, 1.0 / f32(box.known + 1u)));
        }
        textureStore(next, vec3(id.xy, slice), air);
        let long = along * (ahead_at(f32(slice + 1u) / f32(CELLS.z)) - ahead_at(f32(slice) / f32(CELLS.z)));
        let passes = exp(-air.a * long);
        // What the slice adds, less what it takes from its own light on the way out.
        sum += left * air.rgb * select(long, (1.0 - passes) / max(air.a, 1e-9), air.a > 1e-7);
        left *= passes;
        textureStore(sums, flat_at, vec4(sum, 1.0 - left));
    }
}
