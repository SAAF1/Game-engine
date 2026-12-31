// Smooths the box of air over time and adds it up from the camera on.

import super::fog::{Box, CELLS, TILES, UNKNOWN, ahead_at, over_fog, share_at};
import super::super::smoke::flashes::Flashes;

@group(0) @binding(0) var<uniform> box: Box;
@group(0) @binding(1) var cells: texture_2d<f32>;
@group(0) @binding(2) var last: texture_3d<f32>;
@group(0) @binding(3) var smoothly: sampler;
@group(0) @binding(4) var next: texture_storage_3d<rgba16float, write>;
@group(0) @binding(5) var sums: texture_storage_2d<rgba16float, write>;
@group(0) @binding(6) var<storage, read> flashes: Flashes;

/// The share of a new picture in what is kept, once there have been a few.
const NEW: f32 = 0.08;

/// What a metre of air as thick as `thick` sends on from all flashes. `long` is how far its cell goes.
fn flashed(at: vec3<f32>, thick: f32, long: f32) -> vec3<f32> {
    var sum = vec3(0.0);
    for (var i = 0u; i < min(flashes.count, 16u); i++) {
        let flash = flashes.list[i];
        // Lamps are in the box already.
        if flash.spare > 0.5 {
            continue;
        }
        let way = flash.place - at;
        let far = dot(way, way) + flash.size * flash.size + 0.08 * long * long;
        sum += flash.candelas * box.exposure * (exp(-thick * sqrt(far)) / far);
    }
    return sum * (0.0795775 * thick);
}

@compute @workgroup_size(8, 8, 1)
fn gather(@builtin(global_invocation_id) id: vec3<u32>) {
    let uv = (vec2<f32>(id.xy) + 0.5) / vec2<f32>(CELLS.xy);
    let ray = box.ahead + box.right * (2.0 * uv.x - 1.0) + box.up * (1.0 - 2.0 * uv.y);
    let along = length(ray);
    // How steeply the lowest way through this cell and those beside it climbs.
    let lowest = ray.y - 3.0 * (abs(box.right.y) / f32(CELLS.x) + abs(box.up.y) / f32(CELLS.y));
    var sum = vec3(0.0);
    var left = 1.0;
    for (var slice = 0u; slice < CELLS.z; slice++) {
        let flat_at = vec2(slice % TILES.x, slice / TILES.x) * CELLS.xy + id.xy;
        // Above all fog, also beside this cell and before it, there is only what came before. It is written all the same, or
        // what was there two pictures ago would show again.
        let start = ahead_at((f32(slice) - 1.0) / f32(CELLS.z));
        let end = ahead_at(f32(slice + 1u) / f32(CELLS.z));
        if start > 0.0 && over_fog(box.fog, box.eye.y + lowest * start, box.eye.y + lowest * end) {
            textureStore(next, vec3(id.xy, slice), vec4(0.0));
            textureStore(sums, flat_at, vec4(sum, 1.0 - left));
        } else {
            var air = textureLoad(cells, flat_at, 0);
            let open = air.a > 0.0;
            let hidden = air.a < 0.5 * UNKNOWN;
            air.a = select(abs(air.a), UNKNOWN, hidden);
            let middle = ahead_at((f32(slice) + 0.5) / f32(CELLS.z));
            let was = box.before * vec4(box.eye + ray * middle, 1.0);
            let place = vec3(was.xy / max(was.w, 1e-3) * vec2(0.5, -0.5) + 0.5, share_at(max(was.w, 0.0)));
            if box.known > 0u && was.w > 0.0 && all(place.xy > vec2(0.0)) && all(place.xy < vec2(1.0)) {
                let old = textureSampleLevel(last, smoothly, place, 0.0) * vec4(vec3(box.brighter), 1.0);
                // Less than nothing means that part of it was hidden all along.
                if old.a >= 0.0 {
                    air = mix(old, air, select(max(NEW, 1.0 / f32(box.known + 1u)), 0.0, hidden));
                }
            }
            textureStore(next, vec3(id.xy, slice), air);
            air.a = max(air.a, 0.0);
            let long = along * (ahead_at(f32(slice + 1u) / f32(CELLS.z)) - ahead_at(f32(slice) / f32(CELLS.z)));
            // Not smoothed: they are over after a few pictures.
            if open && flashes.count > 0u {
                air += vec4(flashed(box.eye + ray * middle, air.a, long), 0.0);
            }
            let passes = exp(-air.a * long);
            // What the slice adds, less what it takes from its own light on the way out.
            sum += left * air.rgb * select(long, (1.0 - passes) / max(air.a, 1e-9), air.a > 1e-7);
            left *= passes;
            textureStore(sums, flat_at, vec4(sum, 1.0 - left));
        }
    }
}
