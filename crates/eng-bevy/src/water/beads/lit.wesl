// The skin over beads, see engine.rs. Its light, its ripples and its foam are those of the sea, see `water.wesl`.
import bevy_pbr::render::{
    mesh_types::MESH_FLAGS_SHADOW_RECEIVER_BIT,
    mesh_view_bindings::view,
    pbr_functions::{apply_pbr_lighting, calculate_view, main_pass_post_lighting_processing},
    pbr_lighting::F_AB,
    pbr_types::pbr_input_new,
};
@if(DEPTH_PREPASS) import bevy_pbr::prepass::utils::prepass_depth;
import super::super::super::cinema::{flats::{Flats, MOST_FLATS, faces, meets, shines}, through_air::{sky_light, through_air}};
import super::super::water::{FACES, SLATE, Foam, noise, facing, foam, foam_color, sea, smooth_glint, tile, unseen_tilt, water_mirrors};

struct Skin {
    box_from_render: mat4x4<f32>,
    corner: vec3<f32>,
    time: f32,
    size: vec3<f32>,
    coarse: f32,
    /// See `Newer` in engine.rs.
    newer: vec2<f32>,
    large: Flats,
    in_full: u32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(20) var<uniform> skin: Skin;
/// The scene, smaller.
@group(constants::MATERIAL_BIND_GROUP) @binding(21) var copy: texture_2d<f32>;
/// Metres along the way the eye looks, 0 without water. This and the next have the same size.
@group(constants::MATERIAL_BIND_GROUP) @binding(22) var far: texture_2d<f32>;
/// See `Shape` in `skin.wgsl`.
@group(constants::MATERIAL_BIND_GROUP) @binding(23) var shapes: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(24) var waters: texture_2d<f32>;
/// See `open.rs`.
@group(constants::MATERIAL_BIND_GROUP) @binding(25) var opens: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(26) var smoothly: sampler;

/// 0 where there is no water. See `on_tile` in `look.wgsl`.
@group(constants::MATERIAL_BIND_GROUP) @binding(27) var tiles: texture_2d<f32>;
const TILE: f32 = 16.0;

/// Which tile, then which corner of it.
@vertex
fn vertex(@location(0) which: vec3<f32>) -> @builtin(position) vec4<f32> {
    if textureLoad(tiles, vec2<i32>(which.xy), 0).x <= 0.0 {
        return vec4(0.0, 0.0, -1.0, 1.0);
    }
    let corner = u32(which.z);
    let pixel = (which.xy + vec2(f32(corner & 1u), f32(corner >> 1u))) * TILE * skin.coarse;
    return vec4((pixel / view.viewport.zw * 2.0 - 1.0) * vec2(1.0, -1.0), 0.5, 1.0);
}

struct Drawn {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
}

/// From the eye, in its own axes.
fn seen(pixel: vec2<f32>, away: f32) -> vec3<f32> {
    let spot = (pixel - view.viewport.xy) / view.viewport.zw * vec2(2.0, -2.0) + vec2(-1.0, 1.0);
    let at = view.view_from_clip * vec4(spot, 0.5, 1.0);
    return at.xyz / -at.z * away;
}

struct Joined {
    away: f32,
    cover: f32,
    /// To the right, upward and toward the eye.
    normal: vec3<f32>,
    thick: f32,
    air: f32,
    lies: f32,
    /// How fast the foam's pattern goes.
    speed: vec2<f32>,
}

/// The four smaller pixels around, without joining a near one to a far one. No cover if there is no water.
fn joined(pixel: vec2<f32>) -> Joined {
    let place = pixel / skin.coarse - 0.5;
    let low = vec2<i32>(floor(place));
    let part = place - floor(place);
    let last = vec2<i32>(textureDimensions(far)) - 1;
    var ways: vec4<f32>;
    var nearest = 1e6;
    for (var i = 0; i < 4; i++) {
        ways[i] = textureLoad(far, clamp(low + vec2(i & 1, i >> 1u), vec2(0), last), 0).x;
        nearest = min(nearest, select(1e6, ways[i], ways[i] > 0.0));
    }
    var out: Joined;
    if nearest > 1e5 {
        return out;
    }
    var shape = vec4(0.0);
    var water = vec4(0.0);
    var away = 0.0;
    var sum = 0.0;
    var near = 0.0;
    for (var i = 0; i < 4; i++) {
        if ways[i] <= 0.0 {
            continue;
        }
        let on = vec2(i & 1, i >> 1u);
        let there = clamp(low + on, vec2(0), last);
        let each = select(1.0 - part, part, on == vec2(1));
        let w = each.x * each.y + 1e-4;
        let own = textureLoad(shapes, there, 0);
        let kind = textureLoad(waters, there, 0);
        // Water farther back covers the pixel too, only its shape is another. Lying water keeps its edges, falling water
        // runs together.
        out.cover += w * own.z;
        let share = w * (own.z + 1e-3) * mix(1.0, exp(-20.0 * (ways[i] - nearest)), kind.z);
        shape += share * own;
        water += share * kind;
        away += w * min(ways[i], nearest + 0.15);
        sum += share;
        near += w;
    }
    shape /= sum;
    water /= sum;
    out.away = away / near;
    out.cover = min(out.cover, 1.0);
    out.normal = normalize(vec3(shape.xy, sqrt(max(1.0 - dot(shape.xy, shape.xy), 0.01))));
    out.thick = water.x;
    out.air = saturate(water.y);
    out.lies = saturate(water.z);
    out.speed = vec2(shape.w, water.w);
    return out;
}

const TURN: f32 = 0.5;

/// How far the water has carried two patterns that take turns, and how much of each shows. See `aboard_surface.wesl`.
fn carried(speed: vec2<f32>) -> array<vec3<f32>, 2> {
    let first = fract(skin.time / TURN);
    let second = fract(skin.time / TURN + 0.5);
    let runs = speed * TURN;
    return array(vec3(runs * (first - 0.5), 1.0 - abs(2.0 * first - 1.0)), vec3(runs * (second - 0.5), 1.0 - abs(2.0 * second - 1.0)));
}

/// The part of the sky's light that reaches a place, for all directions together last and how it differs with them first.
fn open(place: vec3<f32>) -> vec4<f32> {
    return textureSampleLevel(opens, smoothly, place / skin.size, 0.0);
}

fn behind(pixel: vec2<f32>) -> vec3<f32> {
    let size = vec2<f32>(textureDimensions(copy));
    let at = clamp(pixel / skin.coarse, vec2(0.5), size - 0.5) / size;
    return textureSampleLevel(copy, smoothly, at, 0.0).rgb;
}

@fragment
fn fragment(@builtin(position) position: vec4<f32>) -> Drawn {
    let water = joined(position.xy);
    if water.cover <= 0.004 {
        discard;
    }
    let long = seen(position.xy, 1.0);
    let here = long * water.away;
    let world = (view.world_from_view * vec4(here, 1.0)).xyz;
    let to_eye = calculate_view(vec4(world, 1.0), false);
    let place = (skin.box_from_render * vec4(world, 1.0)).xyz;
    let turn = transpose(mat3x3(skin.box_from_render[0].xyz, skin.box_from_render[1].xyz, skin.box_from_render[2].xyz));
    let smooth_world = normalize((view.world_from_view * vec4(water.normal, 0.0)).xyz);
    let own = normalize(transpose(turn) * smooth_world);

    var through = max(water.thick, 0.001);
    // A sheet that falls and is this thin has torn to strings.
    var cover = water.cover * mix(smoothstep(0.0015, 0.007, water.thick), 1.0, water.lies);
    @if(DEPTH_PREPASS) {
        let own_depth = prepass_depth(position, 0u);
        let wall = view.clip_from_view[3][2] / max(own_depth, 1e-6);
        let free = max(wall - water.away, 0.0) * length(long);
        // Water can't lie where there is no floor: the cells are coarser than what one sees. So the place straight below it,
        // a little deeper than it is, must be hidden by something.
        let down = through * max(abs(dot(to_eye, turn[1])), 0.25) + 0.1;
        let under = view.view_from_world * vec4(world - turn[1] * down, 1.0);
        let spot = view.clip_from_view * under;
        let pixel = (spot.xy / spot.w * vec2(0.5, -0.5) + 0.5) * view.viewport.zw + view.viewport.xy;
        // Seams of 2 cm don't count, or they would dot its picture.
        let seam = clamp(0.012 * view.clip_from_view[1][1] * view.viewport.w / water.away, 2.0, 24.0);
        if all(pixel > view.viewport.xy + seam) && all(pixel < view.viewport.xy + view.viewport.zw - seam) {
            var nearest = 0.0;
            for (var i = 0; i < 4; i++) {
                let beside = vec2(f32(i & 1), f32(i >> 1u)) * 2.0 - 1.0;
                nearest = max(nearest, prepass_depth(vec4(pixel + beside * seam, 0.0, 1.0), 0u));
            }
            let floor_there = view.clip_from_view[3][2] / max(nearest, 1e-6);
            cover *= 1.0 - water.lies * smoothstep(0.0, 0.1, floor_there + under.z);
        }
        through = min(through, free + 0.02);
    }
    if cover <= 0.004 {
        discard;
    }
    let fast = length(water.speed);
    let deep = through * mix(1.0, max(abs(dot(to_eye, smooth_world)), 0.15), water.lies);

    // Foam rides on the water. The slope is the same everywhere, or the pattern would break up on every little bump.
    let ship = place + skin.corner;
    let p = ship.xz + vec2(0.28, 0.16) * ship.y;
    let finer = exp2(0.8 * view.mip_bias);
    let wide = finer * water.away * 2.0 / (view.clip_from_view[1][1] * view.viewport.w);
    let dx = vec2(wide, 0.0);
    let dy = vec2(0.0, wide / max(abs(dot(smooth_world, to_eye)), 0.25));
    // A thin sheet carries only threads, and torn water is never all white.
    let threads = mix(0.68, mix(0.36, 1.0, smoothstep(0.03, 0.25, deep)), water.lies);
    // Foam gathers at the edge of water that runs.
    let here_and_there = smoothstep(0.5, 0.8, 0.6 * noise(p, 1.7) + 0.4 * noise(p + 21.0, 6.0));
    let edge = here_and_there * water.lies * (1.0 - smoothstep(0.004, 0.016, deep)) * smoothstep(0.4, 1.8, fast);
    // What falls takes in air and tears to strings.
    let torn = 0.45 * (1.0 - water.lies) * smoothstep(1.0, 5.0, fast);
    let amount = saturate(max(1.15 * smoothstep(0.15, 0.85, water.air) * threads, max(0.6 * edge, torn)));
    let runs = carried(water.speed);
    var froth = Foam(0.0, 0.0, vec2(0.0), 0.0);
    for (var i = 0; i < 2; i++) {
        let at = p - runs[i].xy + f32(i) * 13.7;
        let share = runs[i].z;
        let spot = foam(at, amount, 0.0, dx, dy);
        froth = Foam(froth.cover + share * spot.cover, froth.thick + share * spot.thick, froth.slope + share * spot.slope, froth.lump + share * spot.lump);
    }
    // Water that falls carries its foam in its strands: a pattern from outside would run around every bump of it.
    let strings = smoothstep(0.35, 0.95, water.air + 0.6 * torn + 0.22 * (saturate(froth.cover) - 0.5));
    froth.cover = mix(strings, froth.cover, water.lies);
    froth.thick = mix(strings, froth.thick, water.lies);
    froth.slope *= water.lies;
    froth.lump *= water.lies;
    let bubbles = saturate(froth.cover) * mix(1.0 - exp(-120.0 * through), smoothstep(0.0, 0.006, deep), water.lies);
    // Froth is dull and has bumps of its own: of the ripples in it only the largest show, and no sail.
    let whole = select(0.0, 1.0, skin.in_full > 0u);
    let fine = max(1.0 - smoothstep(0.6, 0.9, bubbles), whole);
    let glossy = max(1.0 - smoothstep(0.75, 0.95, bubbles), whole);
    var ripples = vec4(0.0);
    for (var i = 0; i < 2; i++) {
        let at = p - runs[i].xy + f32(i) * 13.7;
        var spot = tile(1u, at, dx, dy);
        if fine > 0.0 {
            spot += fine * (1.2 * tile(2u, at, dx, dy) + tile(3u, at, dx, dy));
        }
        ripples += runs[i].z * spot;
    }
    // Even a film has waves while it runs, else it lies as still as the planks.
    let film = 0.7 * smoothstep(0.2, 1.5, fast) * smoothstep(0.0, 0.008, deep);
    let stirred = mix(0.3, max(smoothstep(0.0, 0.12, deep) * (0.45 + 0.55 * smoothstep(0.1, 1.5, fast)), film), water.lies);
    let hidden = stirred * stirred * max(ripples.z - dot(ripples.xy, ripples.xy), 0.0);
    let bump = -stirred * ripples.xy - froth.slope;
    let sideways = normalize(cross(own, vec3(0.0, 0.0, 1.0) + 0.001));
    let forth = cross(sideways, own);
    var normal = turn * normalize(own + sideways * bump.x + forth * bump.y);
    let lean = unseen_tilt(0.5 * hidden, to_eye);
    normal = normalize(normal + vec3(lean.x, 0.0, lean.y));

    // Light that went into the water and came out again. Full of air it is pale and green.
    let airy = saturate(0.7 * water.air + 0.35 * bubbles);
    let cloudy = airy * smoothstep(0.03, 0.25, deep);
    let clear = mix(vec3(0.004, 0.015, 0.016), vec3(0.012, 0.048, 0.044), mix(0.7, 0.35, water.lies));
    // What runs over a deck or falls in a body is stirred up and full of fine bubbles.
    let running = skin.newer.x * water.lies * smoothstep(0.3, 1.6, fast) * smoothstep(0.01, 0.06, deep);
    let falling = skin.newer.y * (1.0 - water.lies) * smoothstep(0.02, 0.1, through);
    let murk = 1.0 - exp(-(0.9 + 6.0 * cloudy + 3.5 * running + 7.0 * falling) * through);
    let color = mix(clear, vec3(0.08, 0.15, 0.145), saturate(0.6 * cloudy + 0.2 * running + 0.3 * falling));
    let hides = max(murk, bubbles);

    // Outside the cells nothing is in the way.
    let sky = open(place + 0.15 * own);
    // What comes back from the walls lights a room a little too.
    let lit = mix(0.12, 1.0, saturate(sky.w));

    var pbr = pbr_input_new();
    let depth = view.clip_from_view[3][2] / water.away;
    pbr.frag_coord = vec4(position.xy, depth, 1.0);
    pbr.world_position = vec4(world, 1.0);
    pbr.V = to_eye;
    pbr.flags = MESH_FLAGS_SHADOW_RECEIVER_BIT;
    pbr.world_normal = normal;
    pbr.N = facing(normal, to_eye);
    let rough = sqrt(sqrt(sea.roughness * stirred + 2.0 * hidden + 1e-5));
    pbr.material.base_color = vec4(mix(color * hides, foam_color(froth.thick), bubbles), 1.0);
    pbr.material.perceptual_roughness = mix(rough, 0.95, bubbles);
    pbr.diffuse_occlusion = vec3(lit * mix(1.0, saturate(0.72 + 0.5 * froth.lump), bubbles));
    let bell = mix(smooth_glint(pbr.N, to_eye, rough), 1.0, bubbles);
    pbr.material.reflectance = vec3(0.354 * sqrt(bell));
    let square = max(dot(pbr.N, to_eye), 0.0001);
    let usual = F_AB(pbr.material.perceptual_roughness, square);
    // As on the sea, sides of ripples that face the eye mirror less. A film too thin for ripples only wets the wood.
    let film_mirrors = mix(1.0, smoothstep(0.003, 0.02, deep), water.lies);
    let faces_eye = -stirred * dot(turn * (sideways * ripples.x + forth * ripples.y), to_eye);
    let sides = mix(1.0, clamp(1.0 - FACES * faces_eye, 0.25, 2.2), water.lies);
    let share = water_mirrors(square, 0.5 * hidden) * sides * mix(0.3, 1.0, film_mirrors);
    let corrected = mix(share / (0.02 * bell * usual.x + usual.y), 1.0, bubbles) * 0.99 / min(0.99 * bell, 1.0);

    // What stands around it takes the place of the sky: walls, then the nearest sail.
    let ray = reflect(-to_eye, pbr.N);
    let level_ray = normalize(vec3(ray.x, max(ray.y, 0.01), ray.z));
    let sees = sky.w + dot(sky.xyz, normalize(transpose(turn) * ray));
    let side = 1.0 - smoothstep(0.25, 0.75, sees);
    var most = 0.0;
    var which = 0u;
    var fills = 0.0;
    // Behind a wall no sail is seen.
    let sails = select(0u, min(skin.large.count, u32(MOST_FLATS)), glossy > 0.0 && (side < 1.0 || skin.in_full > 0u));
    for (var i = 0u; i < sails; i++) {
        let met = meets(skin.large.flats[i], world, level_ray, 0.06);
        let part = met.y / (1.0 + met.x);
        if part > most {
            most = part;
            which = i;
            fills = met.y;
        }
    }
    fills *= glossy;
    let sail = skin.large.flats[which];
    let blocked = 1.0 - (1.0 - side) * (1.0 - fills);
    pbr.specular_occlusion = corrected * mix(0.9 * (1.0 - blocked), 0.8 * lit, bubbles);
    var light = apply_pbr_lighting(pbr).rgb;
    let wood = vec3(0.10, 0.075, 0.05) * lit * sky_light(vec3(0.0, 1.0, 0.0), 16.0);
    let cloth = view.exposure * shines(sail, world, sky_light(faces(sail, world), 16.0) / view.exposure);
    light += share * (1.0 - bubbles) * (side * wood + (1.0 - side) * fills * cloth);
    light *= mix(SLATE, vec3(1.0), bubbles);
    light = min(light, vec3(200.0));

    // What is seen through it. Where the water bends it by much this is the smaller copy, else the picture itself.
    // Wet wood is darker than dry.
    // Along its edge it stands up against the wood, bends the light away and leaves a dark line.
    let line = skin.newer.x * water.lies * smoothstep(0.0, 0.004, deep) * (1.0 - smoothstep(0.006, 0.025, deep));
    let shown = (1.0 - hides) * (1.0 - share) * mix(1.0, 0.72, water.lies * (1.0 - bubbles)) * (1.0 - 0.45 * line);
    let slope = water.normal.xy + 0.4 * (view.view_from_world * vec4(normal - smooth_world, 0.0)).xy;
    let bends = vec2(slope.x, -slope.y) * mix(0.25, 0.1, water.lies) * min(through, 0.3) / water.away * 0.5 * view.viewport.w * view.clip_from_view[1][1];
    let bent = smoothstep(0.7, 3.0, length(bends));
    let below = behind(position.xy + bends) * exp(-vec3(1.2, 0.35, 0.3) * through);
    let hidden_back = 1.0 - shown * (1.0 - bent);
    let ownly = cover * (1.0 - shown);
    let shaded = through_air(sea.air, main_pass_post_lighting_processing(pbr, vec4(light * cover, ownly)), world);
    return Drawn(vec4(shaded.rgb + cover * shown * bent * below, cover * hidden_back), depth);
}
