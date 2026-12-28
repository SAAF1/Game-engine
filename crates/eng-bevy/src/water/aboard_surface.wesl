// Water that lies on a ship's deck, see `aboard_surface.rs`. Its light, its ripples and its foam are those of the sea
// outside, see `water.wesl`.
import bevy_pbr::render::{
    mesh_functions::{get_world_from_local, mesh_position_local_to_world},
    mesh_types::MESH_FLAGS_SHADOW_RECEIVER_BIT,
    mesh_view_bindings::view,
    pbr_functions::{apply_pbr_lighting, calculate_view, main_pass_post_lighting_processing},
    pbr_lighting::F_AB,
    pbr_types::pbr_input_new,
    view_transformations::{depth_ndc_to_view_z, position_world_to_clip},
};
@if(DEPTH_PREPASS)
import bevy_pbr::prepass::utils::prepass_depth;
import super::super::cinema::{flats::{Flats, MOST_FLATS, faces, meets, shines}, through_air::{sky_light, through_air}};
import super::swash::noise_at;
import super::water::{SLATE, Foam, facing, foam, foam_color, sea, smooth_glint, tile, unseen_tilt, water_mirrors};

struct Deck {
    ship_from_render: mat4x4<f32>,
    corner: vec2<f32>,
    side: f32,
    time: f32,
    size: vec2<u32>,
    large: Flats,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(20) var<uniform> deck: Deck;
/// For every square how high the water's surface is, how deep it is, how much of it is foam, and its speed in one
/// number. Then for every row how far the ship's inside reaches to the left and right, and how high her sides are.
@group(constants::MATERIAL_BIND_GROUP) @binding(21) var<storage, read> squares: array<vec4<f32>>;

struct Corner {
    @builtin(instance_index) instance_index: u32,
    @location(0) position: vec3<f32>,
}

struct Seen {
    @builtin(position) position: vec4<f32>,
    @location(0) world: vec3<f32>,
    /// In the ship's space.
    @location(1) place: vec3<f32>,
    @location(2) slope: vec2<f32>,
    /// How deep it is, less than 0 beyond its edge, and how much of it is foam.
    @location(3) deep: vec2<f32>,
    @location(4) speed: vec2<f32>,
    /// How far the ship's inside reaches here, and how high her sides are.
    @location(5) rails: vec3<f32>,
    /// How far a lump of tumbling water stands out here, -1 to 1.
    @location(6) lump: f32,
}

/// See `pack` in `aboard.rs`.
fn unpacked(both: f32) -> vec2<f32> {
    let high = floor(both / 4096.0);
    return (vec2(both - 4096.0 * high, high) / 4095.0 - 0.5) * 8.0;
}

/// Seconds after which a pattern that the water carries along starts again, or it would be pulled out ever longer.
const TURN: f32 = 0.5;

/// How far the water has carried two patterns that take turns, and how much of the second one shows.
fn carried(speed: vec2<f32>) -> array<vec3<f32>, 2> {
    let first = fract(deck.time / TURN);
    let second = fract(deck.time / TURN + 0.5);
    let runs = speed * TURN;
    return array(vec3(runs * (first - 0.5), 1.0 - abs(2.0 * first - 1.0)), vec3(runs * (second - 0.5), 1.0 - abs(2.0 * second - 1.0)));
}

/// Tumbling water isn't smooth, metres.
fn heap(place: vec2<f32>, speed: vec2<f32>) -> f32 {
    let runs = carried(speed);
    var high = 0.0;
    for (var i = 0; i < 2; i++) {
        let at = place - runs[i].xy + f32(i) * 7.3;
        high += runs[i].z * (0.65 * noise_at(at, 2.5) + 0.35 * noise_at(at + 3.7, 5.0) - 0.5);
    }
    return high;
}

@vertex
fn vertex(in: Corner) -> Seen {
    // Quadratic B-splines through the nine nearest squares: smooth, and so is their slope.
    let at = (in.position.xz - deck.corner) / deck.side;
    let last = vec2<i32>(deck.size) - 1;
    let middle = clamp(vec2<i32>(floor(at)), vec2(0), last);
    let f = at - vec2<f32>(middle) - 0.5;
    var shares = array(0.5 * (0.5 - f) * (0.5 - f), 0.75 - f * f, 0.5 * (0.5 + f) * (0.5 + f));
    var rises = array(f - 0.5, -2.0 * f, f + 0.5);
    var sum = vec3(0.0);
    var slope = vec2(0.0);
    var speed = vec2(0.0);
    for (var z = 0; z < 3; z++) {
        for (var x = 0; x < 3; x++) {
            let square = clamp(middle + vec2(x, z) - 1, vec2(0), last);
            let here = squares[u32(square.y) * deck.size.x + u32(square.x)];
            let share = shares[x].x * shares[z].y;
            sum += share * here.xyz;
            speed += share * unpacked(here.w);
            slope += here.x * vec2(rises[x].x * shares[z].y, shares[x].x * rises[z].y) / deck.side;
        }
    }
    // Deep white water has lumps, a thin film has none.
    let lumpy = 0.3 * smoothstep(0.2, 0.9, sum.z) * smoothstep(0.02, 0.25, sum.y);
    var lump = 0.0;
    if lumpy > 0.0 {
        let p = in.position.xz;
        let high = heap(p, speed);
        sum.x += lumpy * high;
        lump = 2.0 * high;
        slope += lumpy * (vec2(heap(p + vec2(0.05, 0.0), speed), heap(p + vec2(0.0, 0.05), speed)) - high) / 0.05;
    }
    var out: Seen;
    out.place = vec3(in.position.x, sum.x, in.position.z);
    out.world = mesh_position_local_to_world(get_world_from_local(in.instance_index), vec4(out.place, 1.0)).xyz;
    out.position = position_world_to_clip(out.world);
    out.slope = slope;
    out.deep = sum.yz;
    out.speed = speed;
    out.lump = lump;
    let row = clamp(i32(floor(at.y - 0.5)), 0, last.y - 1);
    let rows = deck.size.x * deck.size.y + u32(row);
    out.rails = mix(squares[rows].xyz, squares[rows + 1u].xyz, saturate(at.y - 0.5 - f32(row)));
    return out;
}

@fragment
fn fragment(in: Seen) -> @location(0) vec4<f32> {
    // The first look at the view must stay in front of every loop, see `aboard_film.wesl`.
    let to_eye = calculate_view(vec4(in.world, 1.0), false);
    let away = distance(in.world, view.world_position);
    let p = in.place.xz;
    let finer = exp2(0.8 * view.mip_bias);
    let dx = dpdx(p) * finer;
    let dy = dpdy(p) * finer;
    let pixel = sqrt(length(dx) * length(dy));
    let fast = length(in.speed);

    // How much water one looks through before there is something solid: planks, a gun, a leg.
    var through = max(in.deep.x, 0.0) / max(to_eye.y, 0.15);
    @if(DEPTH_PREPASS) {
        let here = (view.view_from_world * vec4(in.world, 1.0)).z;
        let behind = depth_ndc_to_view_z(max(prepass_depth(in.position, 0u), 1e-6));
        through = clamp(away * (behind / min(here, -1e-3) - 1.0), 0.0, 20.0);
    }

    // Its edge has lobes an arm wide with fingers on them.
    let torn = 0.5 * noise_at(p + 9.0, 0.9) + 0.32 * noise_at(p, 2.25) + 0.18 * noise_at(p + 5.0, 6.0);
    let thin = min(in.deep.x, through * max(to_eye.y, 0.25)) - 0.045 * torn;
    let body = smoothstep(0.0, 0.012, thin) * smoothstep(0.0, 0.03, min(p.x - in.rails.x, in.rails.y - p.x) + 0.06);

    // Foam gathers at the edge, on steep faces and where the calculation says so.
    let steep = length(in.slope);
    let rim = (1.0 - smoothstep(0.006, 0.02 + 0.01 * torn, thin)) * (0.5 + 0.3 * min(fast, 1.2));
    let face = smoothstep(0.35, 0.9, steep) * smoothstep(0.3, 1.2, fast);
    // Between the lumps of a tumbling front one sees into the water.
    // A thin sheet carries only threads.
    let tumbles = in.deep.y * (0.95 + 0.45 * in.lump) * mix(0.36, 1.0, max(smoothstep(0.1, 0.4, in.deep.x), smoothstep(0.25, 0.8, steep)));
    let amount = saturate(max(tumbles, max(rim, 0.8 * face)));

    // Ripples and foam ride on the water. A steep front has as much of them down its face as on level water.
    let runs = carried(in.speed);
    let upward = in.speed / max(fast, 0.3);
    let along = p - 0.8 * upward * in.deep.x;
    let long_x = dpdx(along) * finer;
    let long_y = dpdy(along) * finer;
    // The mesh covers the whole deck. After the last of the slopes, since those need their neighbours.
    if body <= 0.0 {
        return vec4(0.0);
    }
    var froth = Foam(0.0, 0.0, vec2(0.0), 0.0);
    var ripples = vec4(0.0);
    for (var i = 0; i < 2; i++) {
        let at = along - runs[i].xy + f32(i) * 13.7;
        let share = runs[i].z;
        let own = foam(at, amount, 0.0, long_x, long_y);
        froth = Foam(froth.cover + share * own.cover, froth.thick + share * own.thick, froth.slope + share * own.slope, froth.lump + share * own.lump);
        ripples += share * (tile(1u, at, long_x, long_y) + 1.2 * tile(2u, at, long_x, long_y) + tile(3u, at, long_x, long_y));
    }
    let bubbles = saturate(froth.cover) * smoothstep(0.0, 0.006, thin);
    // A thin film lies as still as the planks do.
    let stirred = smoothstep(0.0, 0.12, in.deep.x) * (0.45 + 0.55 * smoothstep(0.1, 1.5, fast));
    let hidden = stirred * stirred * max(ripples.z - dot(ripples.xy, ripples.xy), 0.0);
    var slope = in.slope + stirred * ripples.xy;
    // Into Bevy's space: the inverse of a turn is its transpose.
    let turn = transpose(mat3x3(deck.ship_from_render[0].xyz, deck.ship_from_render[1].xyz, deck.ship_from_render[2].xyz));
    var normal = turn * normalize(vec3(-slope.x, 1.0, -slope.y));
    let lean = unseen_tilt(0.5 * hidden, to_eye);
    normal = normalize(normal + vec3(lean.x, 0.0, lean.y));
    normal = normalize(normal - turn * vec3(froth.slope.x, 0.0, froth.slope.y));

    // Light that went into the water and came out again. Full of air it is pale and green.
    let airy = saturate(0.7 * in.deep.y + 0.35 * bubbles);
    // A sheet over the planks holds few bubbles: one sees them through it.
    let cloudy = airy * smoothstep(0.04, 0.3, in.deep.x);
    let clear = mix(vec3(0.004, 0.015, 0.016), vec3(0.012, 0.048, 0.044), 0.35 + 0.4 * smoothstep(0.1, 0.7, steep));
    let color = mix(clear, vec3(0.08, 0.15, 0.145), 0.6 * cloudy);
    let murk = 1.0 - exp(-(0.9 + 6.0 * cloudy) * through);
    let hides = max(murk, bubbles);

    var pbr = pbr_input_new();
    pbr.frag_coord = in.position;
    pbr.world_position = vec4(in.world, 1.0);
    pbr.V = to_eye;
    pbr.flags = MESH_FLAGS_SHADOW_RECEIVER_BIT;
    pbr.world_normal = normal;
    pbr.N = facing(normal, to_eye);
    let rough = sqrt(sqrt(sea.roughness * stirred + 2.0 * hidden + 1e-5));
    pbr.material.base_color = vec4(mix(color * hides, foam_color(froth.thick), bubbles), 1.0);
    pbr.material.perceptual_roughness = mix(rough, 0.95, bubbles);
    // Little light reaches the hollows.
    let hollow = mix(1.0, saturate(0.72 + 0.5 * in.lump), smoothstep(0.2, 0.8, in.deep.y));
    pbr.diffuse_occlusion = vec3(hollow);
    let bell = mix(smooth_glint(pbr.N, to_eye, rough), 1.0, bubbles);
    pbr.material.reflectance = vec3(0.354 * sqrt(bell));
    let square = max(dot(pbr.N, to_eye), 0.0001);
    let usual = F_AB(pbr.material.perceptual_roughness, square);
    let share = water_mirrors(square, 0.5 * hidden);
    let corrected = mix(share / (0.02 * bell * usual.x + usual.y), 1.0, bubbles) * 0.99 / min(0.99 * bell, 1.0);

    // The ship around it takes the place of the sky: her sides, then the nearest sail.
    let ray = reflect(-to_eye, pbr.N);
    let level_ray = normalize(vec3(ray.x, max(ray.y, 0.01), ray.z));
    let across = (deck.ship_from_render * vec4(level_ray, 0.0)).xyz;
    let to_side = select(p.x - in.rails.x, in.rails.y - p.x, across.x > 0.0) / max(abs(across.x), 1e-3);
    let above_rail = in.place.y + across.y * to_side - in.rails.z;
    let side = 1.0 - smoothstep(-0.12 - 0.3 * rough, 0.12 + 0.3 * rough, above_rail);
    var most = 0.0;
    var which = 0u;
    var fills = 0.0;
    for (var i = 0u; i < u32(MOST_FLATS); i++) {
        let met = meets(deck.large.flats[i], in.world, level_ray, 0.06);
        let much = select(0.0, met.y / (1.0 + met.x), i < deck.large.count);
        if much > most {
            most = much;
            which = i;
            fills = met.y;
        }
    }
    let sail = deck.large.flats[which];
    let blocked = 1.0 - (1.0 - side) * (1.0 - fills);
    pbr.specular_occlusion = corrected * mix(0.9 * (1.0 - blocked), 0.8, bubbles);
    var light = apply_pbr_lighting(pbr).rgb;
    // Wood in the shade gives back a little of the light that comes from above.
    let wood = vec3(0.10, 0.075, 0.05) * sky_light(vec3(0.0, 1.0, 0.0), 16.0);
    let cloth = view.exposure * shines(sail, in.world, sky_light(faces(sail, in.world), 16.0) / view.exposure);
    light += share * (1.0 - bubbles) * (side * wood + (1.0 - side) * fills * cloth);
    light *= mix(SLATE, vec3(1.0), bubbles);
    // The sun in still water comes near what the picture can hold.
    light = min(light, vec3(200.0));

    let shown = (1.0 - hides) * (1.0 - share);
    let cover = body * (1.0 - shown);
    let shaded = main_pass_post_lighting_processing(pbr, vec4(light * body, cover));
    return through_air(sea.air, shaded, in.world);
}
