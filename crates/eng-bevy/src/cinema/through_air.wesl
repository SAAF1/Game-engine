// Haze for what is drawn after `haze.wesl`: spray, and films on something that has its haze already.
import super::air::{Air, light_left, sunlit};
import bevy_pbr::render::mesh_view_bindings::{light_probes, specular_environment_map, specular_environment_maps, environment_map_sampler, view};
import bevy_render::maths::quat_rotate;

/// The same as `horizon` in `haze.wesl`, from the sky that lights the scene.
fn horizon(air: Air, away: vec3<f32>) -> vec3<f32> {
    @if(ENVIRONMENT_MAP) {
        if light_probes.view_cubemap_index >= 0 {
            var ahead = normalize(vec3(away.x, 0.0, away.z) + vec3(1e-4, 0.0, 0.0));
            ahead = quat_rotate(light_probes.view_rotation, normalize(vec3(ahead.x, 0.035, ahead.z))) * vec3(1.0, 1.0, -1.0);
            @if(MULTIPLE_LIGHT_PROBES_IN_ARRAY)
            let sky = textureSampleLevel(specular_environment_maps[light_probes.view_cubemap_index], environment_map_sampler, ahead, 1.0).rgb;
            @else
            let sky = textureSampleLevel(specular_environment_map, environment_map_sampler, ahead, 1.0).rgb;
            return sky * air.tint * light_probes.intensity_for_view * view.exposure;
        }
    }
    return vec3(0.0);
}

/// `color` is premultiplied and covers `color.a` of a picture that has its haze already.
fn through_air(air: Air, color: vec4<f32>, world: vec3<f32>) -> vec4<f32> {
    if air.density <= 0.0 {
        return color;
    }
    let away = world - view.world_position;
    let left = light_left(air, away);
    let haze = horizon(air, away) + sunlit(air, normalize(away)) * view.exposure * left;
    return vec4(color.rgb * left + haze * (1.0 - left) * color.a, color.a);
}
