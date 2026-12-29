// Takes the place of Bevy 0.20.1's `irradiance_volume.wesl` (MIT or Apache-2.0), put there by `replaced.rs`. Bevy finds the
// volume a dot is in, and this reads it the way `eng-light` packed it: first which rooms the dot belongs to, then only
// the light points of those rooms. Nothing leaks through a wall, however thin. Whatever is in no volume gets the sky.

import package::light_probe::{light_probe_iterator_new, light_probe_iterator_next};
import package::render::mesh_view_bindings::{irradiance_volumes, irradiance_volume, irradiance_volume_sampler, light_probes};
import package::render::clustered_forward::ClusterableObjectIndexRanges;
import bevy_render::maths::quat_rotate;
@if(ENVIRONMENT_MAP) import package::render::mesh_view_bindings::{diffuse_environment_map, diffuse_environment_maps, environment_map_sampler};

@if(IRRADIANCE_VOLUMES_ARE_USABLE) {

fn dot_of(which: i32, at: vec3<i32>) -> vec4<f32> {
    @if(MULTIPLE_LIGHT_PROBES_IN_ARRAY)
    return textureLoad(irradiance_volumes[which], at, 0);
    @else
    return textureLoad(irradiance_volume, at, 0);
}

fn between(which: i32, at: vec3<f32>) -> vec3<f32> {
    @if(MULTIPLE_LIGHT_PROBES_IN_ARRAY)
    return textureSampleLevel(irradiance_volumes[which], irradiance_volume_sampler, at, 0.0).rgb;
    @else
    return textureSampleLevel(irradiance_volume, irradiance_volume_sampler, at, 0.0).rgb;
}

fn size_of(which: i32) -> vec3<f32> {
    @if(MULTIPLE_LIGHT_PROBES_IN_ARRAY)
    return vec3<f32>(textureDimensions(irradiance_volumes[which]));
    @else
    return vec3<f32>(textureDimensions(irradiance_volume));
}

/// What a white matte surface that faces `N` glows with from the sky alone.
fn open_sky(N: vec3<f32>) -> vec3<f32> {
    @if(ENVIRONMENT_MAP) {
        if (light_probes.view_cubemap_index < 0) {
            return vec3(0.0);
        }
        let way = quat_rotate(light_probes.view_rotation, N) * vec3(1.0, 1.0, -1.0);
        @if(MULTIPLE_LIGHT_PROBES_IN_ARRAY)
        return textureSampleLevel(diffuse_environment_maps[light_probes.view_cubemap_index], environment_map_sampler, way, 0.0).rgb * light_probes.intensity_for_view;
        @else
        return textureSampleLevel(diffuse_environment_map, environment_map_sampler, way, 0.0).rgb * light_probes.intensity_for_view;
    }
    @if(!ENVIRONMENT_MAP)
    return vec3(0.0);
}

/// The light in rooms from the way `N`, times how much of it counts here, and how much that is.
/// The room is that of the air in front of `front`.
fn room_light(
    world_position: vec3<f32>,
    front: vec3<f32>,
    N: vec3<f32>,
    clusterable_object_index_ranges: ptr<function, ClusterableObjectIndexRanges>,
) -> vec4<f32> {
    var iterator = light_probe_iterator_new(world_position, true, clusterable_object_index_ranges);
    let found = light_probe_iterator_next(&iterator);
    if (found.texture_index < 0) {
        return vec4(0.0);
    }
    let which = found.texture_index;
    let points = dot_of(which, vec3(0, 0, 0));
    let labels = dot_of(which, vec3(1, 0, 0));
    let space = dot_of(which, vec3(2, 0, 0));
    let turned = mat3x3<f32>(found.light_from_world[0].xyz, found.light_from_world[1].xyz, found.light_from_world[2].xyz);
    // Metres from the low corner, turned along with whatever carries the rooms.
    let unit = (found.light_from_world * vec4(world_position, 1.0)).xyz + 0.5;
    let ahead = (turned * front) * space.xyz;
    let toward = (turned * N) * space.xyz;

    let box = clamp((unit * space.xyz + ahead * space.w) / labels.w, vec3(0.0), labels.xyz - 0.001);
    let belongs = dot_of(which, vec3<i32>(box) + vec3(0, 0, 1));
    // Three digits of 15: how fast the share changes along x, y and z.
    let digits = belongs.w + 1687.0;
    let slope = (vec3(digits % 15.0, floor(digits / 15.0) % 15.0, floor(digits / 225.0)) - 7.0) * (0.25 / 7.0);
    let share = saturate(belongs.z + dot(slope, fract(box) - 0.5));

    // Half a dot from the edges of each block, or the next block would shine in.
    let place = clamp(unit, vec3(0.0), vec3(1.0)) * (points.xyz - 1.0) + 0.5;
    let dots = 1.0 / size_of(which);
    let face = vec3(0.0, 2.0, 4.0) + select(vec3(0.0), vec3(1.0), toward < vec3(0.0));
    let across = (face * points.x + place.x) * dots.x;
    let up = place.y * dots.y;
    let squares = toward * toward;
    let first = 1.0 + labels.z + place.z;

    let a = (first + belongs.x * points.z) * dots.z;
    var light = between(which, vec3(across.x, up, a)) * squares.x
        + between(which, vec3(across.y, up, a)) * squares.y
        + between(which, vec3(across.z, up, a)) * squares.z;
    if (belongs.x != belongs.y && share > 0.0) {
        let b = (first + belongs.y * points.z) * dots.z;
        let other = between(which, vec3(across.x, up, b)) * squares.x
            + between(which, vec3(across.y, up, b)) * squares.y
            + between(which, vec3(across.z, up, b)) * squares.z;
        light = mix(light, other, share);
    }
    return vec4(light * found.intensity, 1.0) * found.weight;
}

fn irradiance_volume_light(
    world_position: vec3<f32>,
    N: vec3<f32>,
    clusterable_object_index_ranges: ptr<function, ClusterableObjectIndexRanges>,
) -> vec3<f32> {
    let room = room_light(world_position, N, N, clusterable_object_index_ranges);
    if (room.w >= 1.0) {
        return room.rgb;
    }
    return room.rgb + open_sky(N) * (1.0 - room.w);
}

/// What is mirrored where the picture of the sky says `sky`. Little light from that way means that walls are there and not
/// the sky, and then the light of the room is mirrored, blurred.
fn mirrored(
    world_position: vec3<f32>,
    N: vec3<f32>,
    way: vec3<f32>,
    sky: vec3<f32>,
    clusterable_object_index_ranges: ptr<function, ClusterableObjectIndexRanges>,
) -> vec3<f32> {
    let room = room_light(world_position, N, way, clusterable_object_index_ranges);
    if (room.w <= 0.0) {
        return sky;
    }
    let weights = vec3(0.2126, 0.7152, 0.0722);
    let light = room.rgb / room.w;
    let open = smoothstep(0.0, 1.0, dot(light, weights) / max(dot(open_sky(way), weights), 1e-3));
    return mix(sky, mix(light, sky, open), room.w);
}

}
