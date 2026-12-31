// Haze for what is drawn after `haze.wesl`: spray, and films on something that has its haze already.
import super::air::{Air, light_left, sunlit};
@if(VIEW_TRANSMISSION_TEXTURE) import super::fog::from_box;
@if(VIEW_TRANSMISSION_TEXTURE) import bevy_pbr::render::mesh_view_bindings::{view_transmission_sampler, view_transmission_texture};
import bevy_pbr::render::mesh_view_bindings::{light_probes, specular_environment_map, specular_environment_maps, environment_map_sampler, view};
import bevy_pbr::render::{mesh_view_bindings::lights, shadows::cloud_shade};
import bevy_render::maths::quat_rotate;

/// The light of the sky from some direction in the world, blurred more the higher `blur` is.
fn sky_light(way: vec3<f32>, blur: f32) -> vec3<f32> {
    @if(ENVIRONMENT_MAP) {
        if light_probes.view_cubemap_index >= 0 {
            let turned = quat_rotate(light_probes.view_rotation, way) * vec3(1.0, 1.0, -1.0);
            @if(MULTIPLE_LIGHT_PROBES_IN_ARRAY)
            let sky = textureSampleLevel(specular_environment_maps[light_probes.view_cubemap_index], environment_map_sampler, turned, blur).rgb;
            @else
            let sky = textureSampleLevel(specular_environment_map, environment_map_sampler, turned, blur).rgb;
            return sky * light_probes.intensity_for_view * view.exposure;
        }
    }
    return vec3(0.0);
}

/// The same as `horizon` in `haze.wesl`, from the sky that lights the scene.
fn horizon(air: Air, away: vec3<f32>) -> vec3<f32> {
    let ahead = normalize(vec3(away.x, 0.0, away.z) + vec3(1e-4, 0.0, 0.0));
    return sky_light(normalize(vec3(ahead.x, 0.035, ahead.z)), 1.0) * air.tint;
}

/// The fog before something, see `fog.rs`.
fn behind_fog(color: vec4<f32>, world: vec3<f32>) -> vec4<f32> {
    @if(VIEW_TRANSMISSION_TEXTURE) {
        let clip = view.clip_from_world * vec4(world, 1.0);
        let uv = clip.xy / clip.w * vec2(0.5, -0.5) + 0.5;
        let fog = from_box(view_transmission_texture, view_transmission_sampler, uv, clip.w);
        return vec4(color.rgb * (1.0 - fog.a) + fog.rgb * color.a, color.a);
    }
    @if(!VIEW_TRANSMISSION_TEXTURE)
    return color;
}

/// The haze leaves out less than this too, see `haze.rs`.
const LEAST: f32 = 2e-4;

/// `color` is premultiplied and covers `color.a` of a picture that has its haze and fog already.
fn through_air(air: Air, color: vec4<f32>, world: vec3<f32>) -> vec4<f32> {
    if air.density <= 0.0 {
        return behind_fog(color, world);
    }
    let away = world - view.world_position;
    let left = light_left(air, away);
    if 1.0 - left < LEAST {
        return behind_fog(color, world);
    }
    var sunny = 1.0;
    if lights.n_directional_lights > 0u && any(air.glow > vec3(0.0)) {
        // The pass looks at six places.
        sunny = 0.5 * (cloud_shade(0u, view.world_position + 0.25 * away) + cloud_shade(0u, view.world_position + 0.75 * away));
    }
    let haze = horizon(air, away) + sunlit(air, normalize(away)) * sunny * view.exposure * left;
    return behind_fog(vec4(color.rgb * left + haze * (1.0 - left) * color.a, color.a), world);
}
