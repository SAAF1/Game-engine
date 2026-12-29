// Takes the place of Bevy 0.20.1's `irradiance_volume.wesl` (MIT or Apache-2.0), put there by `replaced.rs`. Bevy finds the
// volume a dot is in, and this reads it the way `eng-light` packed it: first which rooms the dot belongs to, then only
// the light points of those rooms. Nothing leaks through a wall, however thin. Whatever is in no volume gets the sky.

import package::light_probe::{light_probe_iterator_new, light_probe_iterator_next};
import package::render::mesh_view_bindings::{irradiance_volumes, irradiance_volume, irradiance_volume_sampler, light_probes};
import package::render::clustered_forward::ClusterableObjectIndexRanges;
import package::render::shadows::shade_around;
import package::render::mesh_view_bindings::{globals, lights, view};
import package::render::view_transformations::{depth_ndc_to_view_z, ndc_to_frag_coord, position_world_to_ndc, position_world_to_view};
@if(DEPTH_PREPASS) import package::render::mesh_view_bindings::depth_prepass_texture;
import package::render::utils::interleaved_gradient_noise;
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

/// As [`between`], but the share that comes from outdoors.
fn out_between(which: i32, at: vec3<f32>) -> f32 {
    @if(MULTIPLE_LIGHT_PROBES_IN_ARRAY)
    return textureSampleLevel(irradiance_volumes[which], irradiance_volume_sampler, at, 0.0).a;
    @else
    return textureSampleLevel(irradiance_volume, irradiance_volume_sampler, at, 0.0).a;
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

/// The light in rooms was worked out in full sun. This takes away the sun's part of it as far as clouds do. How much is
/// the sun's, the light points don't know. Indoors it is about the share that comes in from outside, and in the open what
/// is more than the sky alone gives.
fn under_clouds(light: vec3<f32>, world_position: vec3<f32>, N: vec3<f32>) -> vec3<f32> {
    if (lights.n_directional_lights == 0u) {
        return light;
    }
    let shade = shade_around(0u, world_position);
    if (shade >= 1.0) {
        return light;
    }
    let weights = vec3(0.2126, 0.7152, 0.0722);
    let sun = lights.directional_lights[0].color.rgb * (max(lights.directional_lights[0].direction_to_light.y, 0.0) / 3.14159265);
    let share = dot(sun, weights) / max(dot(sun + open_sky(vec3(0.0, 1.0, 0.0)), weights), 1e-3);
    let sky = open_sky(N);
    let open = saturate(dot(light, weights) / max(dot(sky, weights), 1e-3));
    return light - (1.0 - shade) * mix(share * light, max(light - sky, vec3(0.0)), open);
}

/// Which light points count at a place, and where to read them.
struct Spot {
    which: i32,
    /// From the world to the rooms, without the scale.
    turned: mat3x3<f32>,
    /// Across the six sides, up, and in the first and the second room.
    at: vec4<f32>,
    /// The first and the second room.
    rooms: vec2<f32>,
    side: f32,
    /// How much of the second room.
    share: f32,
    intensity: f32,
    /// How much of all this counts. None outside of every volume.
    weight: f32,
}

var<private> last_spot: Spot;
var<private> last_place: vec3<f32>;
var<private> last_front: vec3<f32>;

/// The room is that of the air in front, to where `front` points. What is mirrored asks for the same place again, and so do
/// lamps, for which bumps don't count: only another side is another place.
fn spot_at(
    world_position: vec3<f32>,
    front: vec3<f32>,
    clusterable_object_index_ranges: ptr<function, ClusterableObjectIndexRanges>,
) -> Spot {
    // It is zero before the first time.
    if (dot(last_front, front) < 0.5 || any(last_place != world_position)) {
        last_spot = find_spot(world_position, front, clusterable_object_index_ranges);
        last_place = world_position;
        last_front = front;
    }
    return last_spot;
}

fn find_spot(
    world_position: vec3<f32>,
    front: vec3<f32>,
    clusterable_object_index_ranges: ptr<function, ClusterableObjectIndexRanges>,
) -> Spot {
    var spot: Spot;
    var iterator = light_probe_iterator_new(world_position, true, clusterable_object_index_ranges);
    let found = light_probe_iterator_next(&iterator);
    if (found.texture_index < 0) {
        return spot;
    }
    spot.which = found.texture_index;
    spot.intensity = found.intensity;
    spot.weight = found.weight;
    let points = dot_of(spot.which, vec3(0, 0, 0));
    let labels = dot_of(spot.which, vec3(1, 0, 0));
    let space = dot_of(spot.which, vec3(2, 0, 0));
    let scaled = mat3x3<f32>(found.light_from_world[0].xyz, found.light_from_world[1].xyz, found.light_from_world[2].xyz);
    spot.turned = mat3x3<f32>(scaled[0] * space.xyz, scaled[1] * space.xyz, scaled[2] * space.xyz);
    // Metres from the low corner, turned along with whatever carries the rooms.
    let unit = (found.light_from_world * vec4(world_position, 1.0)).xyz + 0.5;
    // What the eye sees is in the same air as what is just before it.
    let back = spot.turned * normalize(view.world_position - world_position);
    var box = clamp((unit * space.xyz + back * space.w) / labels.w, vec3(0.0), labels.xyz - 0.001);
    var belongs = dot_of(spot.which, vec3<i32>(box) + vec3(0, 0, 1));
    // Inside something solid, where a thing is drawn deeper than its shape is, or a wall is seen from beside it: further out it
    // is asked again. `front` alone comes last, because from a slanted edge it can reach through a thin floor.
    if (belongs.z < -0.5) {
        let first = box;
        let ahead = spot.turned * normalize(front);
        for (var i = 1; i <= 4; i += 1) {
            let way = select(1.5 * f32(i) * back, ahead * (space.w / labels.w + f32(i) - 3.0), i > 2);
            let further = clamp(first + way, vec3(0.0), labels.xyz - 0.001);
            let found = dot_of(spot.which, vec3<i32>(further) + vec3(0, 0, 1));
            if (belongs.z < -0.5 && found.z > -0.5) {
                belongs = found;
                box = further;
            }
        }
        belongs.z += select(0.0, 2.0, belongs.z < -0.5);
    }
    // Three digits of 15: how fast the share changes along x, y and z.
    let digits = belongs.w + 1687.0;
    let slope = (vec3(digits % 15.0, floor(digits / 15.0) % 15.0, floor(digits / 225.0)) - 7.0) * (0.25 / 7.0);
    spot.share = select(0.0, saturate(belongs.z + dot(slope, fract(box) - 0.5)), belongs.x != belongs.y);

    // Half a dot from the edges of each block, or the next block would shine in.
    let place = clamp(unit, vec3(0.0), vec3(1.0)) * (points.xyz - 1.0) + 0.5;
    let dots = 1.0 / size_of(spot.which);
    let first = 1.0 + labels.z + place.z;
    spot.at = vec4(place.x, place.y, first + belongs.x * points.z, first + belongs.y * points.z) * dots.xyzz;
    spot.rooms = belongs.xy;
    spot.side = points.x * dots.x;
    return spot;
}

/// The light from three ways: x, y and z, each from its low side where `low` is one.
fn from_sides(spot: Spot, low: vec3<f32>) -> mat3x3<f32> {
    let across = (vec3(0.0, 2.0, 4.0) + low) * spot.side + spot.at.x;
    var light = mat3x3<f32>(
        between(spot.which, vec3(across.x, spot.at.yz)),
        between(spot.which, vec3(across.y, spot.at.yz)),
        between(spot.which, vec3(across.z, spot.at.yz)),
    );
    if (spot.share > 0.0) {
        light = light * (1.0 - spot.share) + mat3x3<f32>(
            between(spot.which, vec3(across.x, spot.at.yw)),
            between(spot.which, vec3(across.y, spot.at.yw)),
            between(spot.which, vec3(across.z, spot.at.yw)),
        ) * spot.share;
    }
    return light;
}

/// The light in rooms from the way `N`, times how much of it counts here, and how much that is.
fn room_light(
    world_position: vec3<f32>,
    front: vec3<f32>,
    N: vec3<f32>,
    clusterable_object_index_ranges: ptr<function, ClusterableObjectIndexRanges>,
) -> vec4<f32> {
    let spot = spot_at(world_position, front, clusterable_object_index_ranges);
    if (spot.weight <= 0.0) {
        return vec4(0.0);
    }
    let toward = spot.turned * N;
    let light = from_sides(spot, select(vec3(0.0), vec3(1.0), toward < vec3(0.0))) * (toward * toward);
    return vec4(light * spot.intensity, 1.0) * spot.weight;
}

/// Below the first share nothing gets in, from the second on all of it. The light points are too coarse to say through which
/// chink light comes, and a flash is so strong that a hundredth of it would show.
const CHINK: vec2<f32> = vec2(0.02, 0.3);

/// How much of a light outdoors, somewhere along `way`, gets to the place that was lit last. All of it in the open.
fn from_outdoors(way: vec3<f32>) -> f32 {
    let spot = last_spot;
    if (spot.weight <= 0.0) {
        return 1.0;
    }
    let toward = spot.turned * way;
    let across = (vec3(0.0, 2.0, 4.0) + select(vec3(0.0), vec3(1.0), toward < vec3(0.0))) * spot.side + spot.at.x;
    var out = vec3(
        out_between(spot.which, vec3(across.x, spot.at.yz)),
        out_between(spot.which, vec3(across.y, spot.at.yz)),
        out_between(spot.which, vec3(across.z, spot.at.yz)),
    );
    if (spot.share > 0.0) {
        out = mix(out, vec3(
            out_between(spot.which, vec3(across.x, spot.at.yw)),
            out_between(spot.which, vec3(across.y, spot.at.yw)),
            out_between(spot.which, vec3(across.z, spot.at.yw)),
        ), spot.share);
    }
    let open = dot(out, toward * toward);
    return mix(1.0, open * smoothstep(CHINK.x, CHINK.y, open), spot.weight);
}

/// How much of the place that was lit last is in a room.
fn in_room(room: f32) -> f32 {
    let same = vec2<f32>(last_spot.rooms == vec2(room));
    return mix(same.x, same.y, last_spot.share) * last_spot.weight;
}

/// The same for a lamp in a room. That number is one more than the room's, and 0 stands for outdoors.
fn past_walls(room: f32, way: vec3<f32>) -> f32 {
    if (room > 0.5) {
        return in_room(room - 1.0);
    }
    return from_outdoors(way);
}

/// Metres that small things throw a soft shadow, away from where most of the room's light comes from.
const SOFT_REACH: f32 = 2.0;
/// Metres that things are taken to go on behind what the picture shows of them.
const SOFT_DEPTH: f32 = 0.5;
/// How wide a window is as seen from the middle of a room: the tangent of half of it.
const SOFT_WIDTH: f32 = 0.35;
const SOFT_STEPS: u32 = 6;

/// How much of the light from `way` something close by takes, as far as the picture shows it. The light points stand too
/// far apart to know about chairs, balls and feet. Another way in each picture, which smoothing adds up.
fn taken_close_by(world_position: vec3<f32>, N: vec3<f32>, way: vec3<f32>) -> f32 {
    @if(DEPTH_PREPASS && !NOTHING_CLOSE_BY) {
        let from_camera = -position_world_to_view(world_position).z;
        let here = floor(ndc_to_frag_coord(position_world_to_ndc(world_position).xy));
        let chance = interleaved_gradient_noise(here, globals.frame_count);
        let other = interleaved_gradient_noise(here + vec2(37.0, 17.0), globals.frame_count);
        let side = normalize(select(cross(way, vec3(0.0, 1.0, 0.0)), cross(way, vec3(1.0, 0.0, 0.0)), abs(way.y) > 0.9));
        let angle = 6.2831853 * chance;
        let along = normalize(way + (side * cos(angle) + cross(side, way) * sin(angle)) * (SOFT_WIDTH * sqrt(other)));
        if (dot(along, N) <= 0.0) {
            return 0.0;
        }
        // Clear of the surface itself, whose depth is known to a dot. In the camera's space a straight way stays straight.
        let start = view.clip_from_world * vec4(world_position + N * (0.004 + 0.004 * from_camera), 1.0);
        let ahead = view.clip_from_world * vec4(along * SOFT_REACH, 0.0);
        let size = vec2<i32>(view.viewport.zw);
        for (var k = 0u; k < SOFT_STEPS; k += 1u) {
            let far = (f32(k) + fract(chance + other)) / f32(SOFT_STEPS);
            let clip = start + ahead * (far * far);
            let ndc = clip.xyz / clip.w;
            let dot = vec2<i32>(ndc_to_frag_coord(ndc.xy));
            if (clip.w <= 0.0 || any(dot < vec2(0)) || any(dot >= size)) {
                break;
            }
            let behind = depth_ndc_to_view_z(textureLoad(depth_prepass_texture, dot + vec2<i32>(view.viewport.xy), 0)) - depth_ndc_to_view_z(ndc.z);
            if (behind > 0.0 && behind < SOFT_DEPTH) {
                return 1.0 - far * far * far * far;
            }
        }
        return 0.0;
    }
    @if(!DEPTH_PREPASS || NOTHING_CLOSE_BY)
    return 0.0;
}

fn irradiance_volume_light(
    world_position: vec3<f32>,
    N: vec3<f32>,
    clusterable_object_index_ranges: ptr<function, ClusterableObjectIndexRanges>,
) -> vec3<f32> {
    let spot = spot_at(world_position, N, clusterable_object_index_ranges);
    if (spot.weight <= 0.0) {
        return open_sky(N);
    }
    let toward = spot.turned * N;
    let low = select(vec3(0.0), vec3(1.0), toward < vec3(0.0));
    let near = from_sides(spot, low);
    var light = near * (toward * toward);
    let sky = open_sky(N);
    // In the open the sun throws its own shadows, and the rest comes from everywhere. Only indoors is there more to find.
    let weights = vec3(0.2126, 0.7152, 0.0722);
    let indoors = 1.0 - smoothstep(0.35, 0.6, spot.intensity * dot(light, weights) / max(dot(sky, weights), 1e-3));
    if (indoors > 0.0) {
        // What one side gets more than the other comes from somewhere: a window, a door. The rest comes from all around.
        let more = near - from_sides(spot, 1.0 - low);
        let aimed = clamp(more * abs(toward), vec3(0.0), light);
        let aim = (weights * more) * (1.0 - 2.0 * low);
        if (aimed.g > 0.02 * light.g) {
            light -= aimed * (indoors * taken_close_by(world_position, N, normalize(aim * spot.turned)));
        }
    }
    return mix(sky, under_clouds(light * spot.intensity, world_position, N), spot.weight);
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
    @if(NOTHING_MIRRORED)
    return sky;
    @if(!NOTHING_MIRRORED) {
    let room = room_light(world_position, N, way, clusterable_object_index_ranges);
    if (room.w <= 0.0) {
        return sky;
    }
    let weights = vec3(0.2126, 0.7152, 0.0722);
    let light = room.rgb / room.w;
    let as_sky = dot(light, weights) / max(dot(open_sky(way), weights), 1e-3);
    // Far more light than the sky has isn't the sky's either, but that of a lamp.
    let open = smoothstep(0.0, 1.0, as_sky) * (1.0 - smoothstep(2.0, 4.0, as_sky));
    return mix(sky, mix(under_clouds(light, world_position, way), sky, open), room.w);
    }
}

}
