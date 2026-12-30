// Works out the box of air, one cell with each dot of a flat picture: 8 x 8 slices side by side. Only such a pass may read
// Bevy's lights and shadows.

import super::air::{Air, sunlit};
import super::fog::{Box, CELLS, TILES, UNKNOWN, ahead_at, chance, fog_at, in_box, through_fog};
import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;
import bevy_pbr::{
    render::mesh_view_bindings::{clustered_lights, lights, view},
    render::mesh_view_types::POINT_LIGHT_FLAGS_SHADOWS_ENABLED_BIT,
    render::shadow_sampling::{sample_shadow_cubemap_hardware, sample_shadow_map_hardware},
    render::shadows::{cloud_shade, get_cascade_index, world_to_directional_light_local},
};
@if(IRRADIANCE_VOLUME) import bevy_pbr::light_probe::irradiance_volume::{from_outdoors, irradiance_volume_light, past_walls};
@if(IRRADIANCE_VOLUME)
import bevy_pbr::render::clustered_forward::{
    fragment_cluster_index, unpack_clusterable_object_index_ranges, view_z_to_z_slice,
};
@if(!IRRADIANCE_VOLUME) import bevy_pbr::light_probe::irradiance_volume::open_sky;

@group(2) @binding(0) var<uniform> box: Box;
@group(2) @binding(1) var depth: texture_depth_2d;
/// For each column of cells how far one sees in it and in those beside it, as metres straight ahead.
@group(2) @binding(2) var farthest: texture_2d<f32>;

fn in_sun(at: vec3<f32>, deep: f32) -> f32 {
    let map = get_cascade_index(0u, -deep);
    let light = &lights.directional_lights[0];
    if map >= (*light).num_cascades {
        return 1.0;
    }
    let place = world_to_directional_light_local(0u, map, vec4(at, 1.0));
    if place.w == 0.0 {
        return 1.0;
    }
    return sample_shadow_map_hardware(place.xy, place.z, i32((*light).depth_texture_base_index + map));
}

fn past_lamp(number: u32, from_lamp: vec3<f32>) -> f32 {
    let lamp = &clustered_lights.data[number];
    if ((*lamp).flags & POINT_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) == 0u {
        return 1.0;
    }
    // It draws no shadows, but says which room it is in. `all_around` has looked up this place.
    if (*lamp).spot_light_tan_angle < 0.0 {
        @if(IRRADIANCE_VOLUME)
        return past_walls(-1.0 - (*lamp).spot_light_tan_angle, -normalize(from_lamp));
        @if(!IRRADIANCE_VOLUME)
        return 1.0;
    }
    let along = abs(from_lamp);
    let zw = -max(along.x, max(along.y, along.z)) * (*lamp).light_custom_data.xy + (*lamp).light_custom_data.zw;
    return sample_shadow_cubemap_hardware(from_lamp * vec3(1.0, 1.0, -1.0), zw.x / zw.y, number);
}

/// What comes from sky and rooms, half from above and half from below: fog is lit from all sides.
fn all_around(at: vec3<f32>, uv: vec2<f32>, far: f32) -> vec3<f32> {
    let up = vec3(0.0, 1.0, 0.0);
    @if(IRRADIANCE_VOLUME) {
        let cell = vec3(vec2<u32>(uv * vec2<f32>(lights.cluster_dimensions.xy)),
            view_z_to_z_slice(lights.cluster_factors.zw, lights.cluster_dimensions.z, -far, false));
        var ranges = unpack_clusterable_object_index_ranges(fragment_cluster_index(cell, lights.cluster_dimensions));
        return 0.5 * (irradiance_volume_light(at, up, &ranges) + irradiance_volume_light(at, -up, &ranges));
    }
    @if(!IRRADIANCE_VOLUME)
    return 0.5 * (open_sky(up) + open_sky(-up));
}

/// The share of the open that gets to where `all_around` looked last. Air has no side, so whichever way is most open.
@if(IRRADIANCE_VOLUME)
fn openness() -> f32 {
    let x = vec3(1.0, 0.0, 0.0);
    let z = vec3(0.0, 0.0, 1.0);
    let beside = max(max(from_outdoors(x), from_outdoors(-x)), max(from_outdoors(z), from_outdoors(-z)));
    return max(beside, from_outdoors(vec3(0.0, 1.0, 0.0)));
}

/// The light a metre of air sends to the camera, and how much it takes away: less than zero in rooms, where no flash gets to.
/// Fog comes in through what is open, and thins out from there.
@fragment
fn fill(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let dot_at = vec2<u32>(in.position.xy);
    let cell = dot_at % CELLS.xy;
    let tile = dot_at / CELLS.xy;
    let slice = tile.y * TILES.x + tile.x;
    let part = chance(cell, box.frame);
    let uv = (vec2<f32>(cell) + part.xy) / vec2<f32>(CELLS.xy);
    // Nobody sees what lies behind a wall. One slice more is worked out, for when the camera moves.
    if ahead_at((f32(slice) - 1.0) / f32(CELLS.z)) > textureLoad(farthest, vec2<i32>(cell), 0).r {
        return vec4(0.0, 0.0, 0.0, UNKNOWN);
    }
    let start = ahead_at(f32(slice) / f32(CELLS.z));
    let end = ahead_at(f32(slice + 1u) / f32(CELLS.z));
    // Behind a wall in the middle of the cell there may be other light.
    let code = textureLoad(depth, vec2<i32>(uv * view.main_pass_viewport.zw + view.main_pass_viewport.xy), 0);
    let solid = view.clip_from_view[3][2] / max(code, 1e-9);
    var far = mix(start, select(end, solid, solid > start && solid < end), part.z);
    let ray = box.ahead + box.right * (2.0 * uv.x - 1.0) + box.up * (1.0 - 2.0 * uv.y);
    var at = box.eye + ray * far;
    var fog = fog_at(box.fog, at) * vec2(in_box(far), 1.0);
    if fog.x <= 0.0 {
        return vec4(0.0);
    }
    var light = vec3(0.0);
    var open = 1.0;
    @if(IRRADIANCE_VOLUME) {
        // Seen from a room, nothing of the air behind its wall may show. But where the wall is seen from the side, the cells
        // behind it lie beside others that do show, and are smoothed into them. So they get what is before the wall.
        if far > solid {
            let before = max(solid - 0.1, 0.0);
            light = all_around(box.eye + ray * before, uv, before);
            open = openness();
            if open < 0.5 {
                far = before;
                at = box.eye + ray * far;
            } else {
                open = -1.0;
            }
        }
        if far <= solid || open < 0.0 {
            light = all_around(at, uv, far);
            open = openness();
        }
        fog.x *= open;
        if fog.x <= 0.0 {
            return vec4(0.0);
        }
    }
    @if(!IRRADIANCE_VOLUME) {
        light = all_around(at, uv, far);
    }
    if box.sun > 0.0 && lights.n_directional_lights > 0u {
        let sun = &lights.directional_lights[0];
        let towards = (*sun).direction_to_light.xyz;
        var air: Air;
        air.sun = towards;
        air.glow = (*sun).color.rgb * (box.sun * 0.0795775);
        let shade = cloud_shade(0u, at) * in_sun(at, far);
        // What goes straight through thins out. The rest of it wanders on from drop to drop, evenly to all sides.
        let straight = through_fog(fog, towards);
        light += shade * (straight * sunlit(air, normalize(ray)) + (1.0 - straight) * (0.25 + 0.75 * towards.y) * air.glow);
    }
    for (var i = 0u; i < box.count; i++) {
        let lamp = &clustered_lights.data[box.lamps[i]];
        let apart = at - (*lamp).position_radius.xyz;
        let square = max(dot(apart, apart), 0.04);
        let fades = saturate(1.0 - square * (*lamp).color_inverse_square_range.w);
        if fades > 0.0 {
            light += (*lamp).color_inverse_square_range.rgb
                * (0.0795775 * fades * fades / square * exp(-fog.x * sqrt(square)) * past_lamp(box.lamps[i], apart));
        }
    }
    return vec4(light * (fog.x * view.exposure), select(-fog.x, fog.x, open > 0.5));
}
