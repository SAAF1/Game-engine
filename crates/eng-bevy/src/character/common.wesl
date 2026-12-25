// What skin and hair share: one list of the lights that reach a point, with their shadows.
import bevy_pbr::render::{
    clustered_forward as clustering,
    mesh_types::MESH_FLAGS_SHADOW_RECEIVER_BIT,
    mesh_view_bindings as bindings,
    mesh_view_types,
    pbr_lighting::getDistanceAttenuation,
    pbr_types::PbrInput,
    shadows,
};

@if(ATMOSPHERE)
import bevy_pbr::{
    atmosphere::functions::{calculate_visible_sun_ratio, clamp_to_surface},
    render::pbr_lighting::sample_transmittance_lut,
};

struct Lamp {
    // Towards the light.
    L: vec3<f32>,
    // What arrives, before angle and shadow.
    color: vec3<f32>,
    shadow: f32,
}

struct Lamps {
    suns: u32,
    first: u32,
    spots: u32,
    end: u32,
}

fn view_depth(p: PbrInput) -> f32 {
    let v = bindings::view.view_from_world;
    return dot(vec4(v[0].z, v[1].z, v[2].z, v[3].z), p.world_position);
}

fn lamps(p: PbrInput) -> Lamps {
    let cluster = clustering::view_fragment_cluster_index(p.frag_coord.xy, view_depth(p), p.is_orthographic);
    let range = clustering::unpack_clusterable_object_index_ranges(cluster);
    return Lamps(
        bindings::lights.n_directional_lights,
        range.first_point_light_index_offset,
        range.first_spot_light_index_offset,
        range.first_rect_light_index_offset,
    );
}

// `at` and `normal`: where to ask for shadow, which may lie a little beside the surface.
fn sun(p: PbrInput, i: u32, at: vec3<f32>, normal: vec3<f32>) -> Lamp {
    let light = &bindings::lights.directional_lights[i];
    var shadow = 1.0;
    if (p.flags & MESH_FLAGS_SHADOW_RECEIVER_BIT) != 0u
        && ((*light).flags & mesh_view_types::DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u {
        shadow = shadows::fetch_directional_shadow(i, vec4(at, 1.0), normal, view_depth(p), p.frag_coord.xy);
    }
    var color = (*light).color.rgb;
    // With a sky, the light's own colour is the sun above the air. The air dims and reddens it, most of all
    // when it is low. Bevy does the same to its own share of the light.
    @if(ATMOSPHERE) {
        let air = bindings::atmosphere;
        let place = clamp_to_surface(air, (air.world_to_atmosphere * vec4(p.world_position.xyz, 1.0)).xyz);
        let r = length(place);
        let height = dot((*light).direction_to_light.xyz, normalize(place));
        color *= sample_transmittance_lut(r, height)
            * calculate_visible_sun_ratio(air, r, height, (*light).sun_disk_angular_size);
    }
    return Lamp((*light).direction_to_light.xyz, color, shadow);
}

// Points and spots.
fn lamp(p: PbrInput, list: Lamps, i: u32, at: vec3<f32>, normal: vec3<f32>) -> Lamp {
    let id = clustering::get_clusterable_object_id(i);
    let light = &bindings::clustered_lights.data[id];
    let way = (*light).position_radius.xyz - p.world_position.xyz;
    let L = normalize(way);
    var color = (*light).color_inverse_square_range.rgb
        * getDistanceAttenuation(dot(way, way), (*light).color_inverse_square_range.w);
    let shadowed = (p.flags & MESH_FLAGS_SHADOW_RECEIVER_BIT) != 0u
        && ((*light).flags & mesh_view_types::POINT_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u;
    var shadow = 1.0;
    if i < list.spots {
        if shadowed {
            shadow = shadows::fetch_point_shadow(id, vec4(at, 1.0), normal, p.frag_coord.xy);
        }
    } else {
        // The cone, as Bevy's own spot_light works it out.
        var aim = vec3((*light).light_custom_data.x, 0.0, (*light).light_custom_data.y);
        aim.y = sqrt(max(0.0, 1.0 - aim.x * aim.x - aim.z * aim.z));
        if ((*light).flags & mesh_view_types::POINT_LIGHT_FLAGS_SPOT_LIGHT_Y_NEGATIVE) != 0u {
            aim.y = -aim.y;
        }
        let cone = saturate(dot(-aim, L) * (*light).light_custom_data.z + (*light).light_custom_data.w);
        color *= cone * cone;
        if shadowed {
            shadow = shadows::fetch_spot_shadow(id, vec4(at, 1.0), normal, (*light).shadow_map_near_z, p.frag_coord.xy);
        }
    }
    return Lamp(L, color, shadow);
}

// How the surface moves with the texture: metres per unit of u and of v.
struct Slope {
    du: vec3<f32>,
    dv: vec3<f32>,
}

fn slope_of(position: vec3<f32>, uv: vec2<f32>, N: vec3<f32>) -> Slope {
    let px = dpdx(position);
    let py = dpdy(position);
    let ux = dpdx(uv);
    let uy = dpdy(uv);
    let area = ux.x * uy.y - uy.x * ux.y;
    let k = select(1.0 / area, 0.0, abs(area) < 1e-14);
    let du = (px * uy.y - py * ux.y) * k;
    let dv = (py * ux.x - px * uy.x) * k;
    return Slope(du - N * dot(du, N), dv - N * dot(dv, N));
}

fn way(v: vec3<f32>) -> vec3<f32> {
    return v / max(length(v), 1e-9);
}
