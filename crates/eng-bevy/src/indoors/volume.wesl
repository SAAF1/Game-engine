// Takes the place of Bevy 0.20.1's `irradiance_volume.wesl` (MIT or Apache-2.0), put there by `replaced.rs`. Bevy finds the
// volume a dot is in, and this reads it the way `eng-light` packed it: first which rooms the dot belongs to, then only
// the light points of those rooms. Nothing leaks through a wall, however thin. Whatever is in no volume gets the sky.
//
// That is much work for each dot. So `seen.wesl` does it once for four or nine of them, before the picture is drawn, and what is
// drawn with `SEEN_ROOMS` only looks that up: see the second half.

import package::light_probe::{light_probe_iterator_new, light_probe_iterator_next};
import package::render::mesh_view_bindings::{irradiance_volumes, irradiance_volume, irradiance_volume_sampler, light_probes};
import package::render::clustered_forward::ClusterableObjectIndexRanges;
import package::render::shadows::shade_around;
import package::render::mesh_view_bindings::{globals, lights, view};
import package::render::view_transformations::{depth_ndc_to_view_z, ndc_to_frag_coord, position_world_to_ndc, position_world_to_view};
@if(DEPTH_PREPASS) import package::render::mesh_view_bindings::depth_prepass_texture;
@if(SEEN_ROOMS && NINTH_OF_ROOMS) import package::render::mesh_view_bindings::normal_prepass_texture;
@if(SEEN_ROOMS) import package::render::mesh_view_bindings::{view_transmission_sampler, view_transmission_texture};
@if(SEEN_ROOMS) import eng_bevy::cinema::fog::SEEN_BELOW;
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
///
/// `sky` is what the sky gives from the same side, and `above` what it gives from straight above.
fn under_clouds(light: vec3<f32>, shade: f32, sky: vec3<f32>, above: vec3<f32>) -> vec3<f32> {
    let weights = vec3(0.2126, 0.7152, 0.0722);
    let sun = lights.directional_lights[0].color.rgb * (max(lights.directional_lights[0].direction_to_light.y, 0.0) / 3.14159265);
    let share = dot(sun, weights) / max(dot(sun + above, weights), 1e-3);
    let open = saturate(dot(light, weights) / max(dot(sky, weights), 1e-3));
    return light - (1.0 - shade) * mix(share * light, max(light - sky, vec3(0.0)), open);
}

/// How much of the sun clouds let through around here.
fn shade_here(world_position: vec3<f32>) -> f32 {
    if (lights.n_directional_lights == 0u) {
        return 1.0;
    }
    return shade_around(0u, world_position);
}

/// Below the first share nothing gets in, from the second on all of it. The light points are too coarse to say through which
/// chink light comes, and a flash is so strong that a hundredth of it would show.
const CHINK: vec2<f32> = vec2(0.02, 0.3);

/// How many dots of the picture there are each way for one that `seen.wesl` works out, and which of them that is. Where
/// there are three it is the middle one.
@if(NINTH_OF_ROOMS) const APART: i32 = 3;
@if(!NINTH_OF_ROOMS) const APART: i32 = 2;
const FIRST: i32 = APART / 3;

fn seen_size(whole: vec2<i32>) -> vec2<i32> {
    return (whole + APART - 1) / APART;
}

/// The dot of the picture that stands for this one of the small picture.
fn seen_there(small: vec2<i32>, whole: vec2<i32>) -> vec2<i32> {
    return min(small * APART + FIRST, whole - 1);
}

}

@if(IRRADIANCE_VOLUMES_ARE_USABLE && !SEEN_ROOMS) {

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
        // Shapes cut corners: a curved wall may be drawn half a metre deeper than its shape. Never past the eye.
        let most = distance(view.world_position, world_position) / labels.w;
        for (var i = 1; i <= 6; i += 1) {
            let way = select(min(1.5 * f32(i), most) * back, ahead * (space.w / labels.w + f32(i) - 5.0), i > 4);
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
    return let_in(dot(out, toward * toward), spot.weight);
}

fn let_in(open: f32, weight: f32) -> f32 {
    return mix(1.0, open * smoothstep(CHINK.x, CHINK.y, open), weight);
}

/// How much of the place that was lit last is in a room.
fn in_room(room: f32) -> f32 {
    let same = vec2<f32>(last_spot.rooms == vec2(room));
    return mix(same.x, same.y, last_spot.share) * last_spot.weight;
}

/// Metres that small things throw a soft shadow, away from where most of the room's light comes from.
const SOFT_REACH: f32 = 2.0;
/// Metres that things are taken to go on behind what the picture shows of them.
const SOFT_DEPTH: f32 = 0.5;
/// How wide a window is as seen from the middle of a room: the tangent of half of it.
const SOFT_WIDTH: f32 = 0.35;
const SOFT_STEPS: u32 = 4;
/// Ways that each worked out dot looks. With one alone the back edges of ladder steps flickered.
const SOFT_RAYS: u32 = 3;
/// How many dots of the picture lie between two that are worked out. The noise is told, or it would see only every other one
/// of its own dots and draw lines.
var<private> apart: f32 = 1.0;

/// How much of the light from `way` something close by takes, as far as the picture shows it. The light points stand too
/// far apart to know about chairs, balls and feet. Another way in each picture, which smoothing adds up.
fn taken_close_by(world_position: vec3<f32>, N: vec3<f32>, way: vec3<f32>) -> f32 {
    @if(DEPTH_PREPASS) {
        let from_camera = -position_world_to_view(world_position).z;
        // Only some dots are worked out, see `APART`.
        let here = floor(ndc_to_frag_coord(position_world_to_ndc(world_position).xy));
        let chance = interleaved_gradient_noise(here / apart, globals.frame_count);
        let other = interleaved_gradient_noise(here / apart + vec2(37.0, 17.0), globals.frame_count);
        let side = normalize(select(cross(way, vec3(0.0, 1.0, 0.0)), cross(way, vec3(1.0, 0.0, 0.0)), abs(way.y) > 0.9));
        let size = vec2<i32>(view.viewport.zw);
        // Clear of the surface itself, whose depth is known to a dot. In the camera's space a straight way stays straight.
        let start = view.clip_from_world * vec4(world_position + N * (0.004 + 0.004 * from_camera), 1.0);
        var taken = 0.0;
        // Spread evenly, or an edge flickers where one alone now hits and now doesn't.
        for (var ray = 0u; ray < SOFT_RAYS; ray += 1u) {
            let turn = (f32(ray) + chance) / f32(SOFT_RAYS);
            let angle = 6.2831853 * turn;
            let wide = fract(other + 0.618034 * f32(ray));
            let along = normalize(way + (side * cos(angle) + cross(side, way) * sin(angle)) * (SOFT_WIDTH * sqrt(wide)));
            if (dot(along, N) <= 0.0) {
                continue;
            }
            let ahead = view.clip_from_world * vec4(along * SOFT_REACH, 0.0);
            var hit = 0.0;
            for (var k = 0u; k < SOFT_STEPS; k += 1u) {
                let far = (f32(k) + fract(chance + wide)) / f32(SOFT_STEPS);
                let clip = start + ahead * (far * far);
                let ndc = clip.xyz / clip.w;
                let at = vec2<i32>(ndc_to_frag_coord(ndc.xy));
                if (hit <= 0.0 && clip.w > 0.0 && all(at >= vec2(0)) && all(at < size)) {
                    let behind = depth_ndc_to_view_z(textureLoad(depth_prepass_texture, at + vec2<i32>(view.viewport.xy), 0)) - depth_ndc_to_view_z(ndc.z);
                    if (behind > 0.0 && behind < SOFT_DEPTH) {
                        hit = 1.0 - far * far * far * far;
                    }
                }
            }
            taken += hit;
        }
        return taken / f32(SOFT_RAYS);
    }
    @if(!DEPTH_PREPASS)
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
    let indoors = is_indoors(light * spot.intensity, sky);
    if (indoors > 0.0) {
        light -= indoors * less_close_by(near, from_sides(spot, 1.0 - low), light, toward, world_position, N);
    }
    light *= spot.intensity;
    let shade = shade_here(world_position);
    if (shade < 1.0) {
        light = under_clouds(light, shade, sky, open_sky(vec3(0.0, 1.0, 0.0)));
    }
    return mix(sky, light, spot.weight);
}

/// In the open the sun throws its own shadows, and the rest comes from everywhere. Only indoors is there more to find.
fn is_indoors(light: vec3<f32>, sky: vec3<f32>) -> f32 {
    let weights = vec3(0.2126, 0.7152, 0.0722);
    return 1.0 - smoothstep(0.35, 0.6, dot(light, weights) / max(dot(sky, weights), 1e-3));
}

/// What something close by takes of `light`, which `near` gives, the sides that a surface faces. `far` is that from the
/// opposite ones.
fn less_close_by(
    near: mat3x3<f32>,
    far: mat3x3<f32>,
    light: vec3<f32>,
    toward: vec3<f32>,
    world_position: vec3<f32>,
    N: vec3<f32>,
) -> vec3<f32> {
    // What one side gets more than the other comes from somewhere: a window, a door. The rest comes from all around.
    let more = near - far;
    let aimed = clamp(more * abs(toward), vec3(0.0), light);
    if (aimed.g <= 0.02 * light.g) {
        return vec3(0.0);
    }
    let aim = (vec3(0.2126, 0.7152, 0.0722) * more) * select(vec3(1.0), vec3(-1.0), toward < vec3(0.0));
    return aimed * taken_close_by(world_position, N, normalize(aim * last_spot.turned));
}

/// The light from the three sides that count for a surface at a place that is seen: those it faces, and across it those
/// that it mirrors, as bright as in the picture. `open` is how much of a light outdoors gets there from each.
struct Seen {
    light: mat3x3<f32>,
    open: vec3<f32>,
    rooms: vec3<f32>,
    /// Which of Bevy's volumes it is in, twice, and how much of all this counts.
    place: f32,
}

fn whole_between(which: i32, at: vec3<f32>) -> vec4<f32> {
    @if(MULTIPLE_LIGHT_PROBES_IN_ARRAY)
    return textureSampleLevel(irradiance_volumes[which], irradiance_volume_sampler, at, 0.0);
    @else
    return textureSampleLevel(irradiance_volume, irradiance_volume_sampler, at, 0.0);
}

/// All six sides at once: from low x, y and z, and from high.
struct Sides {
    low: mat3x4<f32>,
    high: mat3x4<f32>,
}

fn all_sides(spot: Spot) -> Sides {
    return Sides(
        mat3x4<f32>(from_side(spot, 0.0), from_side(spot, 2.0), from_side(spot, 4.0)),
        mat3x4<f32>(from_side(spot, 1.0), from_side(spot, 3.0), from_side(spot, 5.0)),
    );
}

/// The three sides that something turned `toward` faces.
fn facing(sides: Sides, toward: vec3<f32>) -> mat3x4<f32> {
    return mat3x4<f32>(
        select(sides.low[0], sides.high[0], toward.x < 0.0),
        select(sides.low[1], sides.high[1], toward.y < 0.0),
        select(sides.low[2], sides.high[2], toward.z < 0.0),
    );
}

fn colors(sides: mat3x4<f32>) -> mat3x3<f32> {
    return mat3x3<f32>(sides[0].rgb, sides[1].rgb, sides[2].rgb);
}

/// What air gets, half from above and half from below, and with it the share of the open that gets there. Air has no side, so
/// whichever way is most open.
fn light_in_air(
    world_position: vec3<f32>,
    clusterable_object_index_ranges: ptr<function, ClusterableObjectIndexRanges>,
) -> vec4<f32> {
    let up = vec3(0.0, 1.0, 0.0);
    let spot = spot_at(world_position, up, clusterable_object_index_ranges);
    let above = open_sky(up);
    let below = open_sky(-up);
    if (spot.weight <= 0.0) {
        return vec4(0.5 * (above + below), 1.0);
    }
    let sides = all_sides(spot);
    let toward = spot.turned * up;
    let of_it = toward * toward;
    var from_above = facing(sides, toward) * of_it;
    var from_below = facing(sides, -toward) * of_it;
    var open = from_above.a;
    for (var i = 0; i < 3; i += 2) {
        let beside = spot.turned[i];
        open = max(open, (facing(sides, beside) * (beside * beside)).a);
        open = max(open, (facing(sides, -beside) * (beside * beside)).a);
    }
    from_above *= spot.intensity;
    from_below *= spot.intensity;
    let shade = shade_here(world_position);
    if (shade < 1.0) {
        from_above = vec4(under_clouds(from_above.rgb, shade, above, above), 0.0);
        from_below = vec4(under_clouds(from_below.rgb, shade, below, above), 0.0);
    }
    return vec4(0.5 * mix(above + below, from_above.rgb + from_below.rgb, spot.weight), let_in(open, spot.weight));
}

/// One of the six sides.
fn from_side(spot: Spot, side: f32) -> vec4<f32> {
    let across = side * spot.side + spot.at.x;
    let first = whole_between(spot.which, vec3(across, spot.at.yz));
    if (spot.share <= 0.0) {
        return first;
    }
    return mix(first, whole_between(spot.which, vec3(across, spot.at.yw)), spot.share);
}

fn see(
    world_position: vec3<f32>,
    N: vec3<f32>,
    clusterable_object_index_ranges: ptr<function, ClusterableObjectIndexRanges>,
) -> Seen {
    var seen: Seen;
    apart = f32(APART);
    let spot = spot_at(world_position, N, clusterable_object_index_ranges);
    if (spot.weight <= 0.0) {
        return seen;
    }
    let toward = spot.turned * N;
    let away = spot.turned * reflect(normalize(world_position - view.world_position), N);
    let sides = all_sides(spot);
    // What clouds and things close by leave of it.
    let near = colors(facing(sides, toward));
    let plain = near * (toward * toward);
    let sky = open_sky(N);
    var light = plain;
    let indoors = is_indoors(plain * spot.intensity, sky);
    if (indoors > 0.0) {
        light -= indoors * less_close_by(near, colors(facing(sides, -toward)), plain, toward, world_position, N);
    }
    light *= spot.intensity;
    let shade = shade_here(world_position);
    if (shade < 1.0) {
        light = under_clouds(light, shade, sky, open_sky(vec3(0.0, 1.0, 0.0)));
    }
    let left = saturate(light / max(plain * spot.intensity, vec3(1e-9))) * (spot.intensity * view.exposure);

    let up = max(toward, vec3(0.0));
    let down = max(-toward, vec3(0.0));
    let up_there = max(away, vec3(0.0));
    let down_there = max(-away, vec3(0.0));
    let high = up * up + 0.3 * up_there * up_there;
    let low = down * down + 0.3 * down_there * down_there;
    let much = low / max(high + low, vec3(1e-6));
    let x = mix(sides.low[0], sides.high[0], much.x);
    let y = mix(sides.low[1], sides.high[1], much.y);
    let z = mix(sides.low[2], sides.high[2], much.z);
    seen.light = mat3x3<f32>(x.rgb * left, y.rgb * left, z.rgb * left);
    seen.open = vec3(x.a, y.a, z.a);
    seen.rooms = vec3(spot.rooms, spot.share);
    for (var i = 0; i < min(light_probes.irradiance_volume_count, 8); i += 1) {
        if (light_probes.irradiance_volumes[i].cubemap_index == spot.which) {
            seen.place = 2.0 * f32(i) + spot.weight;
        }
    }
    return seen;
}

fn less_clouds(light: vec3<f32>, world_position: vec3<f32>, way: vec3<f32>) -> vec3<f32> {
    let shade = shade_here(world_position);
    if (shade >= 1.0) {
        return light;
    }
    return under_clouds(light, shade, open_sky(way), open_sky(vec3(0.0, 1.0, 0.0)));
}

}

@if(IRRADIANCE_VOLUMES_ARE_USABLE && SEEN_ROOMS) {

/// What `seen.wesl` found at the place that is drawn. Its four pictures lie side by side below the box of air.
var<private> here: Seen;
var<private> known: bool;
/// From the world to the rooms, by rows.
var<private> turned: mat3x3<f32>;

struct Seen {
    light: mat3x3<f32>,
    open: vec3<f32>,
    rooms: vec3<f32>,
    weight: f32,
}

/// How far from the plane of the surface, as a share of the distance, something still counts as the same surface.
const SAME: f32 = 0.02;
/// One that faces another way counts as this much further off.
@if(NINTH_OF_ROOMS) const ROUND_AN_EDGE: f32 = 0.1;

fn seen_at(at: vec2<f32>, size: vec2<f32>, which: f32) -> vec4<f32> {
    let place = vec2(which * size.x, f32(SEEN_BELOW)) + clamp(at, vec2(0.5), size - 0.5);
    return textureSampleLevel(view_transmission_texture, view_transmission_sampler, place / vec2<f32>(textureDimensions(view_transmission_texture)), 0.0);
}

/// Between those of the four dots around it that lie on the same surface, or else from the one that lies nearest to it.
fn spot_at(
    world_position: vec3<f32>,
    N: vec3<f32>,
    clusterable_object_index_ranges: ptr<function, ClusterableObjectIndexRanges>,
) -> bool {
    if (known) {
        return true;
    }
    known = true;
    let whole = vec2<i32>(view.main_pass_viewport.zw);
    let size = vec2<f32>(seen_size(whole));
    let clip = view.clip_from_world * vec4(world_position, 1.0);
    let ndc = clip.xyz / clip.w;
    let dot_at = clamp(vec2<i32>((ndc.xy * vec2(0.5, -0.5) + 0.5) * view.main_pass_viewport.zw), vec2(0), whole - 1);
    let first = max(dot_at - FIRST, vec2(0)) / APART;
    // On a plane the code for the distance changes evenly over the picture.
    let faces = (view.view_from_world * vec4(N, 0.0)).xyz;
    let across = faces.xy / vec2(view.clip_from_view[0][0], view.clip_from_view[1][1]);
    let slope = across * vec2(2.0, -2.0) / view.main_pass_viewport.zw;
    let lens = vec2(view.clip_from_view[2][0], view.clip_from_view[2][1]);
    let here_faces = dot(across, ndc.xy + lens) - faces.z;
    let to_dots = vec2<i32>(view.main_pass_viewport.xy);
    var best = first;
    var least = 1e9;
    var all_same = true;
    var shares = vec4(0.0);
    let between = max(vec2<f32>(dot_at - FIRST - APART * first) / f32(APART), vec2(0.0));
    for (var i = 0; i < 4; i += 1) {
        let one = vec2(i & 1, i >> 1u);
        let small_at = min(first + one, vec2<i32>(size) - 1);
        let there = seen_there(small_at, whole);
        let code = textureLoad(depth_prepass_texture, to_dots + there, 0);
        let plane = ndc.z * (1.0 + dot(slope, vec2<f32>(there - dot_at)) / select(here_faces, 1e-4, abs(here_faces) < 1e-4));
        var off = abs(code - plane) / ndc.z;
        // The dots lie so far apart that one round an edge may be close to the plane, and yet be lit from another side.
        @if(NINTH_OF_ROOMS) {
            let faces_there = textureLoad(normal_prepass_texture, to_dots + there, 0).xyz * 2.0 - 1.0;
            off += select(ROUND_AN_EDGE, 0.0, dot(faces_there, N) > 0.7);
        }
        // One that this dot doesn't need doesn't matter.
        let share = mix(1.0 - between, between, vec2<f32>(one));
        all_same = all_same && (off < SAME || share.x * share.y <= 0.0);
        shares[i] = select(0.0, share.x * share.y, off < SAME);
        if (off < least) {
            least = off;
            best = small_at;
        }
    }
    let at = select(vec2<f32>(best) + 0.5, vec2<f32>(first) + between + 0.5, all_same);
    var x = seen_at(at, size, 0.0);
    var y = seen_at(at, size, 1.0);
    var z = seen_at(at, size, 2.0);
    let sum = dot(shares, vec4(1.0));
    // At an edge. One dot alone would show its noise there.
    if (!all_same && sum > 0.0) {
        x = vec4(0.0);
        y = vec4(0.0);
        z = vec4(0.0);
        for (var i = 0; i < 4; i += 1) {
            if (shares[i] > 0.0) {
                let one = vec2<f32>(first + vec2(i & 1, i >> 1u)) + 0.5;
                x += seen_at(one, size, 0.0) * (shares[i] / sum);
                y += seen_at(one, size, 1.0) * (shares[i] / sum);
                z += seen_at(one, size, 2.0) * (shares[i] / sum);
            }
        }
    }
    let place = seen_at(vec2<f32>(best) + 0.5, size, 3.0);
    here.light = mat3x3<f32>(x.rgb, y.rgb, z.rgb) * (1.0 / view.exposure);
    here.open = vec3(x.a, y.a, z.a);
    here.rooms = place.xyz;
    let volume = floor(0.5 * place.w);
    here.weight = place.w - 2.0 * volume;
    let rows = light_probes.irradiance_volumes[i32(volume)].light_from_world_transposed;
    turned = mat3x3<f32>(normalize(rows[0].xyz), normalize(rows[1].xyz), normalize(rows[2].xyz));
    return true;
}

/// The light in rooms from the way `N`, times how much of it counts here, and how much that is.
fn room_light(
    world_position: vec3<f32>,
    front: vec3<f32>,
    N: vec3<f32>,
    clusterable_object_index_ranges: ptr<function, ClusterableObjectIndexRanges>,
) -> vec4<f32> {
    let found = spot_at(world_position, front, clusterable_object_index_ranges);
    if (here.weight <= 0.0) {
        return vec4(0.0);
    }
    let toward = N * turned;
    return vec4(here.light * (toward * toward), 1.0) * here.weight;
}

/// How much of a light outdoors, somewhere along `way`, gets to the place that was lit last. All of it in the open.
fn from_outdoors(way: vec3<f32>) -> f32 {
    if (here.weight <= 0.0) {
        return 1.0;
    }
    let toward = way * turned;
    let open = dot(here.open, toward * toward);
    return mix(1.0, open * smoothstep(CHINK.x, CHINK.y, open), here.weight);
}

/// How much of the place that was lit last is in a room.
fn in_room(room: f32) -> f32 {
    let same = vec2<f32>(here.rooms.xy == vec2(room));
    return mix(same.x, same.y, here.rooms.z) * here.weight;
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

/// Clouds are in it already.
fn less_clouds(light: vec3<f32>, world_position: vec3<f32>, way: vec3<f32>) -> vec3<f32> {
    return light;
}

}

@if(IRRADIANCE_VOLUMES_ARE_USABLE) {

/// The same for a lamp in a room. That number is one more than the room's, and 0 stands for outdoors.
fn past_walls(room: f32, way: vec3<f32>) -> f32 {
    if (room > 0.5) {
        return in_room(room - 1.0);
    }
    return from_outdoors(way);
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
    let as_sky = dot(light, weights) / max(dot(open_sky(way), weights), 1e-3);
    // Far more light than the sky has isn't the sky's either, but that of a lamp.
    let open = smoothstep(0.0, 1.0, as_sky) * (1.0 - smoothstep(2.0, 4.0, as_sky));
    return mix(sky, mix(less_clouds(light, world_position, way), sky, open), room.w);
}

}
