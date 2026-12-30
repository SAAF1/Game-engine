import bevy_pbr::render::{
    forward_io::Vertex,
    mesh_types::MESH_FLAGS_SHADOW_RECEIVER_BIT,
    mesh_view_bindings::view,
    pbr_functions::apply_pbr_lighting,
    pbr_types::pbr_input_new,
};

// Filled in by `mirror.rs`.
struct Draw {
    world_from_local: mat4x4<f32>,
    normal_from_local: mat3x3<f32>,
    color: vec4<f32>,
    emissive: vec4<f32>,
    level: f32,
    lowest: f32,
    roughness: f32,
    metallic: f32,
    /// Where the material's own texture is clearer than this, nothing is drawn.
    cutoff: f32,
}

@group(2) @binding(0) var<uniform> mesh: Draw;
@group(3) @binding(0) var color_picture: texture_2d<f32>;
@group(3) @binding(1) var color_sampler: sampler;

struct Varyings {
    @builtin(position) position: vec4<f32>,
    /// Where it really is, not mirrored. Light and shadows need that.
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @if(VERTEX_UVS_A)
    @location(2) uv: vec2<f32>,
}

fn mirror(p: vec3<f32>) -> vec3<f32> {
    return vec3(p.x, 2.0 * mesh.level - p.y, p.z);
}

@vertex
fn vertex(in: Vertex) -> Varyings {
    var out: Varyings;
    out.world = (mesh.world_from_local * vec4(in.position, 1.0)).xyz;
    out.normal = mesh.normal_from_local * in.normal;
    @if(VERTEX_UVS_A)
    out.uv = in.uv;
    // The water looks it up without the jitter that temporal anti-aliasing adds.
    out.position = view.unjittered_clip_from_world * vec4(mirror(out.world), 1.0);
    // Waves that turn to the eye mirror what is high up, and its mirror image lies far below the screen. So this
    // picture shows twice the screen's height, squeezed: ripples blur a reflection up and down anyway.
    // `mirrored_ship` in `water.wesl` undoes it.
    out.position.y = 0.5 * (out.position.y + out.position.w);
    return out;
}

@fragment
fn fragment(in: Varyings) -> @location(0) vec4<f32> {
    if in.world.y < mesh.lowest {
        discard;
    }
    var color = mesh.color;
    @if(VERTEX_UVS_A) {
        color *= textureSample(color_picture, color_sampler, in.uv);
    }
    if color.a < mesh.cutoff {
        discard;
    }
    // The reflection sees the ship from the camera's own mirror image.
    let to_eye = normalize(mirror(view.world_position) - in.world);
    var normal = normalize(in.normal);
    if dot(normal, to_eye) < 0.0 {
        normal = -normal;
    }
    var pbr = pbr_input_new();
    pbr.frag_coord = in.position;
    pbr.world_position = vec4(in.world, 1.0);
    pbr.world_normal = normal;
    pbr.N = normal;
    pbr.V = to_eye;
    pbr.flags = MESH_FLAGS_SHADOW_RECEIVER_BIT;
    pbr.material.base_color = vec4(color.rgb, 1.0);
    pbr.material.emissive = mesh.emissive;
    pbr.material.perceptual_roughness = mesh.roughness;
    pbr.material.metallic = mesh.metallic;
    return vec4(apply_pbr_lighting(pbr).rgb, 1.0);
}
