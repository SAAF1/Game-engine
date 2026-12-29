// Takes the place of Bevy 0.20.1's `shadows.wesl` (MIT or Apache-2.0), put there by `replaced.rs`. New are the clouds,
// `cloud_shade`, with `fetch_directional_shadow` around what had that name before, and what says "Ours".

import eng_bevy::cinema::clouds::cloud_light;
@if(IRRADIANCE_VOLUME) import package::light_probe::irradiance_volume::{past_walls, spot_at};
@if(IRRADIANCE_VOLUME) import package::render::clustered_forward::{unpack_clusterable_object_index_ranges, view_fragment_cluster_index};
import package::render::{
    mesh_view_types::POINT_LIGHT_FLAGS_SPOT_LIGHT_Y_NEGATIVE,
    mesh_view_bindings as view_bindings,
    shadow_sampling::{
        D3D_SAMPLE_POINT_COEFFS, D3D_SAMPLE_POINT_POSITIONS, POINT_SHADOW_SCALE, SPOT_SHADOW_TEXEL_SIZE,
        sample_shadow_cubemap, sample_shadow_cubemap_at_offset, sample_shadow_cubemap_pcss,
        sample_shadow_map, sample_shadow_map_pcss,
    }
};

import bevy_render::{
    color_operations::hsv_to_rgb,
    maths::{orthonormalize, PI_2}
};

const flip_z: vec3<f32> = vec3<f32>(1.0, 1.0, -1.0);
const TURNED_AWAY: f32 = -0.5;

/// Ours: how much of a lamp's light its room lets out to a surface. 0 is outdoors, and rooms begin after that.
fn from_its_room(
    room: f32,
    surface_to_light: vec3<f32>,
    frag_position: vec4<f32>,
    surface_normal: vec3<f32>,
    frag_coord_xy: vec2<f32>,
) -> f32 {
    @if(IRRADIANCE_VOLUME) {
        let view_z = (view_bindings::view.view_from_world * vec4(frag_position.xyz, 1.0)).z;
        let flat = view_bindings::view.clip_from_view[3].w == 1.0;
        var ranges = unpack_clusterable_object_index_ranges(view_fragment_cluster_index(frag_coord_xy, view_z, flat));
        let here = spot_at(frag_position.xyz, surface_normal, &ranges);
        return past_walls(room, normalize(surface_to_light));
    }
    @if(!IRRADIANCE_VOLUME)
    return 1.0;
}

fn fetch_point_shadow(
    light_id: u32,
    frag_position: vec4<f32>,
    surface_normal: vec3<f32>,
    frag_coord_xy: vec2<f32>,
) -> f32 {
    let light = &view_bindings::clustered_lights.data[light_id];

    // because the shadow maps align with the axes and the frustum planes are at 45 degrees
    // we can get the worldspace depth by taking the largest absolute axis
    let surface_to_light = (*light).position_radius.xyz - frag_position.xyz;
    // Ours: no light gets this far, or only to the other side, so there is nothing to look up. What is bumpy leans a little.
    let far = dot(surface_to_light, surface_to_light);
    if (far * (*light).color_inverse_square_range.w >= 1.0) {
        return 1.0;
    }
    if (dot(surface_normal, surface_to_light) < TURNED_AWAY * sqrt(far)) {
        return 0.0;
    }
    // Ours: a lamp that draws no shadows says which room it is in instead.
    if ((*light).spot_light_tan_angle < 0.0) {
        return from_its_room(-1.0 - (*light).spot_light_tan_angle, surface_to_light, frag_position, surface_normal, frag_coord_xy);
    }
    let surface_to_light_abs = abs(surface_to_light);
    let distance_to_light = max(surface_to_light_abs.x, max(surface_to_light_abs.y, surface_to_light_abs.z));

    // The normal bias here is already scaled by the texel size at 1 world unit from the light.
    // The texel size increases proportionally with distance from the light so multiplying by
    // distance to light scales the normal bias to the texel size at the fragment distance.
    let normal_offset = (*light).shadow_normal_bias * distance_to_light * surface_normal.xyz;
    let depth_offset = (*light).shadow_depth_bias * normalize(surface_to_light.xyz);
    let offset_position = frag_position.xyz + normal_offset + depth_offset;

    // similar largest-absolute-axis trick as above, but now with the offset fragment position
    var frag_ls = offset_position.xyz - (*light).position_radius.xyz ;
    // Ours: a shadow may be a few pictures old, and all around it has turned since. See `lamps/turns.rs`.
    let turned = (*light).spot_light_tan_angle;
    if (turned > 0.0) {
        let digits = vec3(turned % 256.0, floor(turned / 256.0) % 256.0, floor(turned / 65536.0));
        let back = (digits - 128.0) * 0.0005;
        frag_ls += cross(back, frag_ls + 0.5 * cross(back, frag_ls));
    }
    let abs_position_ls = abs(frag_ls);
    let major_axis_magnitude = max(abs_position_ls.x, max(abs_position_ls.y, abs_position_ls.z));

    // NOTE: These simplifications come from multiplying:
    // projection * vec4(0, 0, -major_axis_magnitude, 1.0)
    // and keeping only the terms that have any impact on the depth.
    // Projection-agnostic approach:
    let zw = -major_axis_magnitude * (*light).light_custom_data.xy + (*light).light_custom_data.zw;
    let depth = zw.x / zw.y;

    // If soft shadows are enabled, use the PCSS path. Cubemaps assume a
    // left-handed coordinate space, so we have to flip the z-axis when
    // sampling.
    if ((*light).soft_shadow_size > 0.0) {
        return sample_shadow_cubemap_pcss(
            frag_ls * flip_z,
            distance_to_light,
            depth,
            light_id,
            (*light).soft_shadow_size,
            frag_coord_xy,
        );
    }

    // Do the lookup, using HW PCF and comparison. Cubemaps assume a left-handed
    // coordinate space, so we have to flip the z-axis when sampling.
    @if(!SHADOW_FILTER_METHOD_GAUSSIAN)
    return sample_shadow_cubemap(frag_ls * flip_z, distance_to_light, depth, light_id, frag_coord_xy);
    @if(SHADOW_FILTER_METHOD_GAUSSIAN)
    return smooth_shadow(frag_ls * flip_z, distance_to_light, depth, light_id);
}

/// Ours: Bevy's `sample_shadow_cubemap_gaussian`, but where the four outermost of its eight spots are all lit or all dark, the
/// others are too, and that is nearly everywhere.
@if(SHADOW_FILTER_METHOD_GAUSSIAN)
fn smooth_shadow(light_local: vec3<f32>, distance_to_light: f32, depth: f32, light_id: u32) -> f32 {
    let basis = orthonormalize(normalize(light_local)) * POINT_SHADOW_SCALE * distance_to_light;
    var spots = array(7u, 4u, 6u, 3u, 0u, 1u, 2u, 5u);
    var where_at = D3D_SAMPLE_POINT_POSITIONS;
    var counts = D3D_SAMPLE_POINT_COEFFS;
    var sum = 0.0;
    for (var i = 0u; i < 4u; i++) {
        let n = spots[i];
        sum += sample_shadow_cubemap_at_offset(where_at[n], counts[n], basis[0], basis[1], light_local, depth, light_id);
    }
    // Together they count this much.
    const OUTER = 0.079001 + 0.114946 + 0.107982 + 0.130251;
    if (sum < 1e-4 || sum > OUTER - 1e-4) {
        return sum / OUTER;
    }
    for (var i = 4u; i < 8u; i++) {
        let n = spots[i];
        sum += sample_shadow_cubemap_at_offset(where_at[n], counts[n], basis[0], basis[1], light_local, depth, light_id);
    }
    return sum;
}

fn fetch_spot_shadow(
    light_id: u32,
    frag_position: vec4<f32>,
    surface_normal: vec3<f32>,
    near_z: f32,
    frag_coord_xy: vec2<f32>,
) -> f32 {
    let light = &view_bindings::clustered_lights.data[light_id];

    let surface_to_light = (*light).position_radius.xyz - frag_position.xyz;

    // construct the light view matrix
    var spot_dir = vec3<f32>((*light).light_custom_data.x, 0.0, (*light).light_custom_data.y);
    // reconstruct spot dir from x/z and y-direction flag
    spot_dir.y = sqrt(max(0.0, 1.0 - spot_dir.x * spot_dir.x - spot_dir.z * spot_dir.z));
    if (((*light).flags & POINT_LIGHT_FLAGS_SPOT_LIGHT_Y_NEGATIVE) != 0u) {
        spot_dir.y = -spot_dir.y;
    }

    // view matrix z_axis is the reverse of transform.forward()
    let fwd = -spot_dir;
    let distance_to_light = dot(fwd, surface_to_light);
    let offset_position =
        -surface_to_light
        + ((*light).shadow_depth_bias * normalize(surface_to_light))
        + (surface_normal.xyz * (*light).shadow_normal_bias) * distance_to_light;

    let light_inv_rot = orthonormalize(fwd);

    // because the matrix is a pure rotation matrix, the inverse is just the transpose, and to calculate
    // the product of the transpose with a vector we can just post-multiply instead of pre-multiplying.
    // this allows us to keep the matrix construction code identical between CPU and GPU.
    let projected_position = offset_position * light_inv_rot;

    // divide xy by perspective matrix "f" and by -projected.z (projected.z is -projection matrix's w)
    // to get ndc coordinates
    let f_div_minus_z = 1.0 / ((*light).spot_light_tan_angle * -projected_position.z);
    let shadow_xy_ndc = projected_position.xy * f_div_minus_z;
    // convert to uv coordinates
    let shadow_uv = shadow_xy_ndc * vec2<f32>(0.5, -0.5) + vec2<f32>(0.5, 0.5);

    let depth = near_z / -projected_position.z;

    // If soft shadows are enabled, use the PCSS path.
    let array_index = i32(light_id) + view_bindings::lights.spot_light_shadowmap_offset;
    if ((*light).soft_shadow_size > 0.0) {
        return sample_shadow_map_pcss(
            shadow_uv,
            depth,
            array_index,
            frag_coord_xy,
            SPOT_SHADOW_TEXEL_SIZE,
            (*light).soft_shadow_size,
        );
    }

    return sample_shadow_map(
        shadow_uv,
        depth,
        array_index,
        frag_coord_xy,
        SPOT_SHADOW_TEXEL_SIZE,
    );
}

fn get_cascade_index(light_id: u32, view_z: f32) -> u32 {
    let light = &view_bindings::lights.directional_lights[light_id];

    for (var i: u32 = 0u; i < (*light).num_cascades; i = i + 1u) {
        if (-view_z < (*light).cascades[i].far_bound) {
            return i;
        }
    }
    return (*light).num_cascades;
}

/// Converts from world space to the uv position in the light's shadow map.
///
/// The depth is stored in the return value's z coordinate. If the return value's
/// w coordinate is 0.0, then we landed outside the shadow map entirely.
fn world_to_directional_light_local(
    light_id: u32,
    cascade_index: u32,
    offset_position: vec4<f32>
) -> vec4<f32> {
    let light = &view_bindings::lights.directional_lights[light_id];
    let cascade = &(*light).cascades[cascade_index];

    let offset_position_clip = (*cascade).clip_from_world * offset_position;
    if (offset_position_clip.w <= 0.0) {
        return vec4(0.0);
    }
    let offset_position_ndc = offset_position_clip.xyz / offset_position_clip.w;
    // No shadow outside the orthographic projection volume
    if (any(offset_position_ndc.xy < vec2<f32>(-1.0)) || offset_position_ndc.z < 0.0
            || any(offset_position_ndc > vec3<f32>(1.0))) {
        return vec4(0.0);
    }

    // compute texture coordinates for shadow lookup, compensating for the Y-flip difference
    // between the NDC and texture coordinates
    let flip_correction = vec2<f32>(0.5, -0.5);
    let light_local = offset_position_ndc.xy * flip_correction + vec2<f32>(0.5, 0.5);

    let depth = offset_position_ndc.z;

    return vec4(light_local, depth, 1.0);
}

fn sample_directional_cascade(
    light_id: u32,
    cascade_index: u32,
    frag_position: vec4<f32>,
    surface_normal: vec3<f32>,
    frag_coord_xy: vec2<f32>,
) -> f32 {
    let light = &view_bindings::lights.directional_lights[light_id];
    let cascade = &(*light).cascades[cascade_index];

    // The normal bias is scaled to the texel size.
    let normal_offset = (*light).shadow_normal_bias * (*cascade).texel_size * surface_normal.xyz;
    let depth_offset = (*light).shadow_depth_bias * (*light).direction_to_light.xyz;
    let offset_position = vec4<f32>(frag_position.xyz + normal_offset + depth_offset, frag_position.w);

    let light_local = world_to_directional_light_local(light_id, cascade_index, offset_position);
    if (light_local.w == 0.0) {
        return 1.0;
    }

    let array_index = i32((*light).depth_texture_base_index + cascade_index);
    let texel_size = (*cascade).texel_size;

    // If soft shadows are enabled, use the PCSS path.
    if ((*light).soft_shadow_size > 0.0) {
        return sample_shadow_map_pcss(
            light_local.xy,
            light_local.z,
            array_index,
            frag_coord_xy,
            texel_size,
            (*light).soft_shadow_size,
        );
    }

    return sample_shadow_map(
        light_local.xy,
        light_local.z,
        array_index,
        frag_coord_xy,
        texel_size,
    );
}

/// Metres.
const NEAR_THE_EYE: f32 = 80.0;
/// As in `clouds.rs`.
const SHADE_STEPS: f32 = 200.0;

var<private> shade_known: bool;
var<private> shaded_at: vec3<f32>;
var<private> shade_there: f32;

/// The share of the sun's light that clouds let through to `world`. `drift_clouds` in `clouds.rs` puts where they are into
/// numbers of the light that only Bevy's own atmosphere reads.
///
/// The light in rooms asks about the same place again where the sun shines, so the last answer is kept.
fn cloud_shade(light_id: u32, world: vec3<f32>) -> f32 {
    let light = &view_bindings::lights.directional_lights[light_id];
    let color = (*light).color;
    if (color.a >= 0.0) {
        return 1.0;
    }
    if (!shade_known || any(shaded_at != world)) {
        let packed = -color.a / max(color.r, max(color.g, color.b));
        let thinnest = packed % 2.0;
        let clouds = vec3((*light).sun_disk_angular_size, (*light).sun_disk_intensity, thinnest);
        shade_there = cloud_light(world, (*light).direction_to_light, clouds);
        shaded_at = world;
        shade_known = true;
    }
    return shade_there;
}

/// The same for all that a place gets by way of other things. Clouds are far larger than a room or a ship, so near the eye
/// one answer does for everything, and `drift_clouds` has that ready.
fn shade_around(light_id: u32, world: vec3<f32>) -> f32 {
    let color = view_bindings::lights.directional_lights[light_id].color;
    if (color.a >= 0.0) {
        return 1.0;
    }
    if (distance(world, view_bindings::view.world_position) < NEAR_THE_EYE) {
        return floor(-color.a / max(color.r, max(color.g, color.b)) / 2.0) / SHADE_STEPS;
    }
    return cloud_shade(light_id, world);
}

fn fetch_directional_shadow(
    light_id: u32,
    frag_position: vec4<f32>,
    surface_normal: vec3<f32>,
    view_z: f32,
    frag_coord_xy: vec2<f32>,
) -> f32 {
    let sunlit = fetch_mapped_shadow(light_id, frag_position, surface_normal, view_z, frag_coord_xy);
    // Clouds take nothing away where the sun doesn't get to anyway, as below a deck.
    if (sunlit <= 0.0) {
        return 0.0;
    }
    return sunlit * cloud_shade(light_id, frag_position.xyz);
}

fn fetch_mapped_shadow(
    light_id: u32,
    frag_position: vec4<f32>,
    surface_normal: vec3<f32>,
    view_z: f32,
    frag_coord_xy: vec2<f32>,
) -> f32 {
    let light = &view_bindings::lights.directional_lights[light_id];
    let cascade_index = get_cascade_index(light_id, view_z);

    if (cascade_index >= (*light).num_cascades) {
        return 1.0;
    }

    var shadow = sample_directional_cascade(
        light_id,
        cascade_index,
        frag_position,
        surface_normal,
        frag_coord_xy,
    );

    // Blend with the next cascade, if there is one.
    let next_cascade_index = cascade_index + 1u;
    if (next_cascade_index < (*light).num_cascades) {
        let this_far_bound = (*light).cascades[cascade_index].far_bound;
        let next_near_bound = (1.0 - (*light).cascades_overlap_proportion) * this_far_bound;
        if (-view_z >= next_near_bound) {
            let next_shadow = sample_directional_cascade(
                light_id,
                next_cascade_index,
                frag_position,
                surface_normal,
                frag_coord_xy,
            );
            shadow = mix(shadow, next_shadow, (-view_z - next_near_bound) / (this_far_bound - next_near_bound));
        }
    }
    return shadow;
}

fn cascade_debug_visualization(
    output_color: vec3<f32>,
    light_id: u32,
    view_z: f32,
) -> vec3<f32> {
    let overlay_alpha = 0.95;
    let cascade_index = get_cascade_index(light_id, view_z);
    let cascade_color_hsv = vec3(
        f32(cascade_index) / f32(u32(constants::MAX_CASCADES_PER_LIGHT) + 1u) * PI_2,
        1.0,
        0.5
    );
    let cascade_color = hsv_to_rgb(cascade_color_hsv);
    return vec3<f32>(
        (1.0 - overlay_alpha) * output_color.rgb + overlay_alpha * cascade_color
    );
}
