// Light of the moment, from the list in `flashes.rs`. A material that asks for it has the list at binding 120.
import bevy_pbr::render::{mesh_view_bindings::view, pbr_types::PbrInput};
@if(IRRADIANCE_VOLUME) import bevy_pbr::light_probe::irradiance_volume::{from_outdoors, in_room};

struct Flash {
    place: vec3<f32>,
    /// Metres. Light doesn't get stronger nearer than this.
    size: f32,
    candelas: vec3<f32>,
    /// 0 outdoors. 1 for one that lights only smoke, because the rest has it from elsewhere. In a room, 2 more than its
    /// number.
    spare: f32,
}

struct Flashes {
    list: array<Flash, 16>,
    count: u32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(120) var<storage, read> flashes: Flashes;

/// How much of one gets to the surface that was lit last. Shadows would have to be drawn for each, but the light worked out
/// for rooms knows from which sides they are open.
fn gets_in(flash: Flash, way: vec3<f32>) -> f32 {
    @if(IRRADIANCE_VOLUME) {
        if flash.spare > 1.5 {
            return in_room(flash.spare - 2.0);
        }
        return from_outdoors(way);
    }
    @if(!IRRADIANCE_VOLUME)
    return 1.0;
}

/// What a surface sends to the eye of all of them, ready for the picture. To be asked after its other light.
fn lit_by_flashes(p: PbrInput) -> vec3<f32> {
    var sum = vec3(0.0);
    if flashes.count == 0u {
        return sum;
    }
    let color = p.material.base_color.rgb * (1.0 - p.material.metallic);
    let rough = clamp(p.material.perceptual_roughness, 0.1, 1.0);
    let spread = rough * rough * rough * rough;
    let mirrored = mix(vec3(0.03), p.material.base_color.rgb, p.material.metallic);
    let open = dot(p.diffuse_occlusion, vec3(0.3333));
    for (var i = 0u; i < min(flashes.count, 16u); i++) {
        let flash = flashes.list[i];
        if flash.spare > 0.5 && flash.spare < 1.5 {
            continue;
        }
        let way = flash.place - p.world_position.xyz;
        let far = dot(way, way) + flash.size * flash.size;
        let toward = way / sqrt(far);
        let faces = dot(p.N, toward);
        // Through cloth it comes from behind.
        let lit = max(faces, 0.0) * (1.0 - p.material.diffuse_transmission) + max(-faces, 0.0) * p.material.diffuse_transmission;
        var shown = color * (lit * open / 3.14159265);
        if faces > 0.0 {
            let half_way = normalize(p.V + toward);
            let up = saturate(dot(p.N, half_way));
            let bell = up * up * (spread - 1.0) + 1.0;
            let along = max(dot(toward, half_way), 0.1);
            let edge = 1.0 - along;
            let more = mirrored + (1.0 - mirrored) * (edge * edge * edge * edge * edge);
            shown += more * (spread / (3.14159265 * bell * bell) * 0.25 / (along * along) * faces);
        }
        // Held back where it is much too strong for the picture, as at night, or everything near would be plain white.
        let light = flash.candelas * (view.exposure / far * gets_in(flash, toward));
        sum += shown * light / (1.0 + 0.12 * light.r);
    }
    return sum;
}
