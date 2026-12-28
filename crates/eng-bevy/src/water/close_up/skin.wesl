// The one skin over pieces of liquid, see draw.rs. Its light, its ripples and its foam are those of the sea, see `water.wesl`.
import bevy_pbr::render::{
    mesh_types::MESH_FLAGS_SHADOW_RECEIVER_BIT,
    mesh_view_bindings::view,
    pbr_functions::{apply_pbr_lighting, calculate_view, main_pass_post_lighting_processing},
    pbr_lighting::F_AB,
    pbr_types::pbr_input_new,
};
import super::super::super::cinema::{flats::{Flats, MOST_FLATS, faces, meets, shines}, through_air::{sky_light, through_air}};
import super::super::water::{SLATE, Foam, facing, foam, foam_color, sea, smooth_glint, tile, unseen_tilt, water_mirrors};

struct Skin {
    ship_from_render: mat4x4<f32>,
    /// How far the hull's inside reaches to both sides, how high her sides are, and how large a piece is.
    rails: vec4<f32>,
    time: f32,
    large: Flats,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(20) var<uniform> skin: Skin;
/// How far in front of the eye the skin is, 0 where there is none.
@group(constants::MATERIAL_BIND_GROUP) @binding(22) var far: texture_2d<f32>;
/// Metres of water behind each other, and that times its air and its speed.
@group(constants::MATERIAL_BIND_GROUP) @binding(23) var much: texture_2d<f32>;

@vertex
fn vertex(@location(0) position: vec3<f32>) -> @builtin(position) vec4<f32> {
    return vec4(position.xy, 0.5, 1.0);
}

struct Drawn {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
}

/// From the eye, in its own axes.
fn seen(pixel: vec2<i32>, away: f32) -> vec3<f32> {
    let spot = (vec2<f32>(pixel) + 0.5 - view.viewport.xy) / view.viewport.zw * vec2(2.0, -2.0) + vec2(-1.0, 1.0);
    let at = view.view_from_clip * vec4(spot, 0.5, 1.0);
    return at.xyz / -at.z * away;
}

/// The one of two steps to the sides that stays on the same surface.
fn along(pixel: vec2<i32>, here: vec3<f32>, side: vec2<i32>) -> vec3<f32> {
    let last = vec2<i32>(textureDimensions(far)) - 1;
    let a = textureLoad(far, clamp(pixel + side, vec2(0), last), 0).x;
    let b = textureLoad(far, clamp(pixel - side, vec2(0), last), 0).x;
    let forth = seen(pixel + side, a) - here;
    let back = here - seen(pixel - side, b);
    let good = vec2(a > 0.0, b > 0.0);
    if all(good) {
        // On one surface both together are smoother.
        let off = abs(vec2(forth.z, back.z));
        if abs(off.x - off.y) < skin.rails.w * 0.5 {
            return forth + back;
        }
        return select(back, forth, off.x < off.y);
    }
    return select(select(vec3(vec2<f32>(side), 0.0) * vec3(1.0, -1.0, 1.0) * 0.01, back, good.y), forth, good.x);
}

const TURN: f32 = 0.5;

/// How far the water has carried two patterns that take turns, and how much of each shows. See `aboard_surface.wesl`.
fn carried(speed: vec2<f32>) -> array<vec3<f32>, 2> {
    let first = fract(skin.time / TURN);
    let second = fract(skin.time / TURN + 0.5);
    let runs = speed * TURN;
    return array(vec3(runs * (first - 0.5), 1.0 - abs(2.0 * first - 1.0)), vec3(runs * (second - 0.5), 1.0 - abs(2.0 * second - 1.0)));
}

@fragment
fn fragment(@builtin(position) position: vec4<f32>) -> Drawn {
    let pixel = vec2<i32>(position.xy);
    let away_front = textureLoad(far, pixel, 0).x;
    let holds = textureLoad(much, pixel, 0);
    let here = seen(pixel, max(away_front, 0.05));
    let world = (view.world_from_view * vec4(here, 1.0)).xyz;
    let to_eye = calculate_view(vec4(world, 1.0), false);
    let place = (skin.ship_from_render * vec4(world, 1.0)).xyz;
    let turn = transpose(mat3x3(skin.ship_from_render[0].xyz, skin.ship_from_render[1].xyz, skin.ship_from_render[2].xyz));
    if away_front <= 0.0 || holds.x < 0.004 {
        discard;
    }
    let right = along(pixel, here, vec2(1, 0));
    let below = along(pixel, here, vec2(0, 1));
    var shape = normalize(cross(below, right));
    shape = select(shape, -shape, shape.z < 0.0);
    let smooth_world = normalize((view.world_from_view * vec4(shape, 0.0)).xyz);
    let own = normalize(transpose(turn) * smooth_world);

    let through = holds.x;
    let air = saturate(holds.y / max(holds.x, 1e-4));
    let speed = holds.zw / max(holds.x, 1e-4);
    let fast = length(speed);
    let body = smoothstep(0.004, 0.02, through);

    // Foam rides on the water. The slope is the same everywhere, or the pattern would break up on every little bump.
    let p = place.xz + vec2(0.6, 0.35) * place.y;
    let finer = exp2(0.8 * view.mip_bias);
    let wide = finer * away_front * 2.0 / (view.clip_from_view[1][1] * view.viewport.w);
    let dx = vec2(wide, 0.0);
    let dy = vec2(0.0, wide / max(abs(dot(smooth_world, to_eye)), 0.25));
    let thin = 1.0 - smoothstep(0.01, 0.06, through);
    let amount = saturate(1.1 * smoothstep(0.2, 0.9, air) + 0.35 * thin * smoothstep(0.5, 2.0, fast));
    let runs = carried(speed);
    var froth = Foam(0.0, 0.0, vec2(0.0), 0.0);
    var ripples = vec4(0.0);
    for (var i = 0; i < 2; i++) {
        let at = p - runs[i].xy + f32(i) * 13.7;
        let share = runs[i].z;
        let spot = foam(at, amount, 0.0, dx, dy);
        froth = Foam(froth.cover + share * spot.cover, froth.thick + share * spot.thick, froth.slope + share * spot.slope, froth.lump + share * spot.lump);
        ripples += share * (1.2 * tile(2u, at, dx, dy) + tile(3u, at, dx, dy));
    }
    let bubbles = saturate(froth.cover);
    let stirred = 0.45 + 0.55 * smoothstep(0.1, 1.5, fast);
    let hidden = stirred * stirred * max(ripples.z - dot(ripples.xy, ripples.xy), 0.0);
    let bump = -stirred * ripples.xy - froth.slope;
    let sideways = normalize(cross(own, vec3(0.0, 0.0, 1.0) + 0.001));
    let forth = cross(sideways, own);
    var normal = turn * normalize(own + sideways * bump.x + forth * bump.y);
    let lean = unseen_tilt(0.5 * hidden, to_eye);
    normal = normalize(normal + vec3(lean.x, 0.0, lean.y));

    // Light that went into the water and came out again. Full of air it is pale and green.
    let airy = saturate(0.8 * air + 0.35 * bubbles);
    let cloudy = airy * smoothstep(0.03, 0.25, through);
    let color = mix(vec3(0.0088, 0.0348, 0.0328), vec3(0.08, 0.15, 0.145), 0.6 * cloudy);
    let murk = 1.0 - exp(-(0.9 + 6.0 * cloudy) * through);
    let hides = max(murk, bubbles);

    var pbr = pbr_input_new();
    let depth = view.clip_from_view[3][2] / away_front;
    pbr.frag_coord = vec4(position.xy, depth, 1.0);
    pbr.world_position = vec4(world, 1.0);
    pbr.V = to_eye;
    pbr.flags = MESH_FLAGS_SHADOW_RECEIVER_BIT;
    pbr.world_normal = normal;
    pbr.N = facing(normal, to_eye);
    let rough = sqrt(sqrt(sea.roughness * stirred + 2.0 * hidden + 1e-5));
    pbr.material.base_color = vec4(mix(color * hides, foam_color(froth.thick), bubbles), 1.0);
    pbr.material.perceptual_roughness = mix(rough, 0.95, bubbles);
    pbr.diffuse_occlusion = vec3(mix(1.0, saturate(0.72 + 0.5 * froth.lump), bubbles));
    let bell = mix(smooth_glint(pbr.N, to_eye, rough), 1.0, bubbles);
    pbr.material.reflectance = vec3(0.354 * sqrt(bell));
    let square = max(dot(pbr.N, to_eye), 0.0001);
    let usual = F_AB(pbr.material.perceptual_roughness, square);
    let share = water_mirrors(square, 0.5 * hidden);
    let corrected = mix(share / (0.02 * bell * usual.x + usual.y), 1.0, bubbles) * 0.99 / min(0.99 * bell, 1.0);

    // The ship around it takes the place of the sky: her sides, then the nearest sail.
    let ray = reflect(-to_eye, pbr.N);
    let level_ray = normalize(vec3(ray.x, max(ray.y, 0.01), ray.z));
    let toward = (skin.ship_from_render * vec4(level_ray, 0.0)).xyz;
    let to_side = max(select(place.x - skin.rails.x, skin.rails.y - place.x, toward.x > 0.0), 0.0) / max(abs(toward.x), 1e-3);
    let above_rail = place.y + toward.y * to_side - skin.rails.z;
    let side = 1.0 - smoothstep(-0.12 - 0.3 * rough, 0.12 + 0.3 * rough, above_rail);
    var most = 0.0;
    var which = 0u;
    var fills = 0.0;
    for (var i = 0u; i < u32(MOST_FLATS); i++) {
        let met = meets(skin.large.flats[i], world, level_ray, 0.06);
        let part = select(0.0, met.y / (1.0 + met.x), i < skin.large.count);
        if part > most {
            most = part;
            which = i;
            fills = met.y;
        }
    }
    let sail = skin.large.flats[which];
    let blocked = 1.0 - (1.0 - side) * (1.0 - fills);
    pbr.specular_occlusion = corrected * mix(0.9 * (1.0 - blocked), 0.8, bubbles);
    var light = apply_pbr_lighting(pbr).rgb;
    let wood = vec3(0.10, 0.075, 0.05) * sky_light(vec3(0.0, 1.0, 0.0), 16.0);
    let cloth = view.exposure * shines(sail, world, sky_light(faces(sail, world), 16.0) / view.exposure);
    light += share * (1.0 - bubbles) * (side * wood + (1.0 - side) * fills * cloth);
    light *= mix(SLATE, vec3(1.0), bubbles);
    light = min(light, vec3(200.0));

    let shown = (1.0 - hides) * (1.0 - share);
    let cover = body * (1.0 - shown);
    let shaded = main_pass_post_lighting_processing(pbr, vec4(light * body, cover));
    return Drawn(through_air(sea.air, shaded, world), depth);
}
