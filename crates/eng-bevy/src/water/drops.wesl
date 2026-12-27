// Water thrown into the air, see `splash.rs`. Every card is a cluster of drops. Where it is follows from the time alone.
import bevy_pbr::render::{
    forward_io::Vertex,
    mesh_functions::get_tag,
    mesh_types::MESH_FLAGS_SHADOW_RECEIVER_BIT,
    mesh_view_bindings::{lights, view},
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    pbr_types::{pbr_input_new, STANDARD_MATERIAL_FLAGS_FOG_ENABLED_BIT},
    view_transformations::position_world_to_clip,
};

struct Strike {
    place: vec3<f32>,
    size: f32,
    water: vec3<f32>,
    ago: f32,
    push: vec2<f32>,
    radius: f32,
    seed: f32,
    /// 0 for a round pit, 1 for a tall and narrow one.
    slender: f32,
    height: f32,
    share: f32,
    /// 0 for something that fell in, and half the length of the part of a hull that was struck.
    half: f32,
    outward: vec2<f32>,
    rail: f32,
    /// Above 0 if the sea came over that rail: how deep it then falls. Below 0 if water runs out of a hole in the side:
    /// how deep it falls, times -1. Then `slender` is how much, and `radius` how far the hull bulges out below the hole.
    pours: f32,
}

struct Air {
    strikes: array<Strike, 32>,
    wind: vec2<f32>,
    cards: f32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> air: Air;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var clusters: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var cluster_sampler: sampler;

const TAU: f32 = 6.283185307;
const G: f32 = 9.81;
/// Seconds for which a wave that hit a hull goes on throwing water up.
const SLAP: f32 = 0.6;
/// Seconds after which a drop leaves a hole in the side again. No fall takes longer, and an hour has a whole number.
const AGAIN: f32 = 0.9;
/// Seconds the picture's shutter is open.
const SHUTTER: f32 = 0.012;

struct Drop {
    @builtin(position) position: vec4<f32>,
    @location(0) world: vec3<f32>,
    /// Of the torn sheet, and of the drops it turns into.
    @location(1) uv: vec4<f32>,
    /// How far it has come apart, how much of it covers, and whether it is mist.
    @location(2) @interpolate(flat) state: vec3<f32>,
    @location(3) @interpolate(flat) right: vec3<f32>,
    @location(4) @interpolate(flat) up: vec3<f32>,
    /// Which way is out of the splash, and how dense the rest of it is there.
    @location(5) @interpolate(flat) out_of: vec4<f32>,
}

/// From 0 to 1, always the same for the same three.
fn chance(card: u32, seed: f32, which: u32) -> f32 {
    var h = card * 747796405u + u32(seed) * 2891336453u + which * 1181783497u + 277803737u;
    h = ((h >> ((h >> 28u) + 4u)) ^ h) * 277803737u;
    h = ((h >> 22u) ^ h) * 747796405u;
    return f32((h ^ (h >> 16u)) >> 8u) / 16777215.0;
}

fn in_tile(tile: u32, corner: vec2<f32>) -> vec2<f32> {
    return (vec2(f32(tile % 4u), f32(tile / 4u)) + 0.5 + corner * 0.49) / 4.0;
}

@vertex
fn vertex(in: Vertex) -> Drop {
    var out: Drop;
    out.position = vec4(2.0, 2.0, 2.0, 1.0);
    let s = air.strikes[get_tag(in.instance_index)];
    var card = u32(in.position.z);
    if s.size <= 0.0 || in.position.z >= s.share * air.cards {
        return out;
    }
    let seed = s.seed;
    let drains = s.pours < 0.0;
    var since = 0.0;
    var thins = 1.0;
    // Where the stream meets the sea it splashes a little.
    let foot = drains && card % 4u == 3u;
    let drop = sqrt(max(-2.0 * s.pours, 0.0) / G);
    if drains {
        // Each card leaves again and again, looks different each time, and rests while little runs.
        let turns = s.ago / AGAIN + chance(card, seed, 14u);
        since = fract(turns) * AGAIN;
        let needs = 0.5 * chance(card, seed, 15u);
        thins = smoothstep(needs, needs + 0.2, s.slender);
        card += 1600u * (u32(turns) % 1000u);
        if thins == 0.0 || since > select(drop, 0.45, foot) {
            return out;
        }
    }
    let beat = sqrt(s.size / G);
    let fastest = sqrt(2.0 * G * s.height);
    let kind = card % 16u;
    let one = chance(card, seed, 0u);
    let two = chance(card, seed, 1u);
    let three = chance(card, seed, 2u);
    // The rim breaks into tongues, and no two of them are alike.
    let tongues = floor(13.0 + 9.0 * chance(0u, seed, 90u));
    let tongue = floor(chance(card, seed, 3u) * tongues);
    let its = u32(tongue);
    let strong = 0.4 + 0.6 * chance(its, seed, 91u);
    let aside = (chance(its, seed, 92u) - 0.5) * 0.7 + (chance(card, seed, 4u) - 0.5) * (0.25 + 0.5 * two);
    let angle = (tongue + 0.5 + aside) / tongues * TAU;
    var radial = vec3(cos(angle), 0.0, sin(angle));
    var born: f32;
    var speed: f32;
    var tilt: f32;
    var from_middle: f32;
    var slows: f32;
    var size: f32;
    var mist = 0.0;
    let wall = s.half > 0.0;
    let away_from_hull = vec3(s.outward.x, 0.0, s.outward.y);
    var starts = vec3(0.0);
    var strong_here = 1.0;
    let pours = s.pours > 0.0;
    if drains {
        born = s.ago - since;
        slows = 1.0;
        size = mix(0.07, 0.15, chance(card, seed, 5u)) * mix(0.7, 1.3, s.slender);
    } else if pours {
        // The top of the wave tips over the rail, whole at first, and tears as it falls on board.
        let along_hull = vec3(-s.outward.y, 0.0, s.outward.x);
        let part = 2.0 * (tongue + 0.5 + aside) / tongues - 1.0;
        starts = along_hull * part * s.half * 1.2 - vec3(0.0, (s.pours - 1.1) * two, 0.0);
        born = SLAP * one;
        radial = normalize(-away_from_hull + along_hull * 0.5 * (part + chance(card, seed, 10u) - 0.5));
        speed = fastest * mix(0.6, 1.5, strong * three);
        tilt = mix(1.2, 0.35, two * strong);
        from_middle = 0.3 * three * s.size;
        slows = 1.5;
        size = s.size * mix(0.12, 0.42, pow(chance(card, seed, 5u), 2.0));
        if kind == 15u {
            mist = 1.0;
            size = s.size * mix(0.3, 0.6, three);
        }
    } else if wall {
        // A sheet that climbs the planks, torn along its top. Some of it bounces off.
        let along_hull = vec3(-s.outward.y, 0.0, s.outward.x);
        let part = 2.0 * (tongue + 0.5 + aside) / tongues - 1.0;
        starts = along_hull * part * s.half * 1.3;
        strong_here = strong * (1.0 - 0.55 * part * part);
        born = SLAP * one * mix(0.5, 1.0, abs(part));
        radial = normalize(away_from_hull + along_hull * (0.9 * part + 1.2 * (chance(card, seed, 10u) - 0.5)));
        speed = fastest * strong_here * mix(1.0, 0.45, one) * mix(0.3, 1.0, sqrt(two));
        tilt = 0.1 + 0.25 * chance(its, seed, 93u) + 0.6 * three * three;
        from_middle = 0.05 + 0.25 * three * s.size;
        slows = mix(0.45, 2.0, three * three);
        size = s.size * mix(0.09, 0.32, pow(chance(card, seed, 5u), 2.0)) * mix(1.25, 0.7, two);
        if kind == 15u {
            mist = 1.0;
            slows = 0.32;
            size = s.size * mix(0.3, 0.7, three);
        }
    } else if kind < 12u {
        // The crown: what leaves first flies highest.
        born = 1.2 * beat * one * one;
        speed = fastest * strong * mix(1.0, 0.35, one) * mix(0.25, 1.0, sqrt(two));
        tilt = mix(0.62, 0.2, s.slender) * (0.75 + 0.5 * chance(its, seed, 93u)) + 0.12 * (three - 0.5);
        from_middle = s.radius + s.size * mix(0.45, 0.2, s.slender) * one;
        slows = mix(0.5, 2.6, three * three);
        // Few large sheets low down and many small clusters above.
        size = s.size * mix(0.07, 0.24, pow(chance(card, seed, 5u), 2.0)) * mix(1.2, 0.75, two);
    } else if kind < 15u {
        // Then the pit closes and a jet shoots up from its middle.
        born = beat * (1.5 + 0.9 * one);
        speed = fastest * mix(0.72, 1.05, s.slender) * mix(1.0, 0.3, one) * mix(0.4, 1.0, sqrt(two));
        tilt = 0.09 * three + 0.03;
        from_middle = 0.12 * s.size * chance(card, seed, 6u);
        slows = 2.0;
        size = s.size * mix(0.08, 0.17, chance(card, seed, 5u));
    } else {
        // Drops too small to see, which the wind takes along.
        born = 1.1 * beat * one;
        speed = fastest * mix(0.5, 1.15, two);
        tilt = mix(0.7, 0.3, s.slender) * three;
        from_middle = s.radius + 0.2 * s.size;
        slows = 0.32;
        size = s.size * mix(0.2, 0.45, three);
        mist = 1.0;
    }
    let age = s.ago - born;
    if age < 0.0 {
        return out;
    }
    let leaves = radial * sin(tilt) + vec3(0.0, cos(tilt), 0.0);
    let v = leaves * speed + vec3(s.push.x, 0.0, s.push.y) * mix(1.0, 0.4, one) + s.water;
    let carried = vec3(air.wind.x, 0.0, air.wind.y) * 0.6;
    let left = exp(-age / slows);
    let falls = vec3(0.0, -G * slows, 0.0);
    let final_speed = carried + falls;
    let way = final_speed * age + (v - final_speed) * slows * (1.0 - left);
    var velocity = final_speed + (v - final_speed) * left;
    let deepest = select(0.6 * s.size + 0.5, s.pours - 0.1 + starts.y, pours);
    if !drains && velocity.y < 0.0 && way.y < -deepest {
        return out;
    }
    var place = s.place + s.water * born + starts + radial * from_middle + way;
    if drains {
        // An arc beside the hole, wherever that is now. Low down the stream has spread.
        let along_hull = vec3(-s.outward.y, 0.0, s.outward.x);
        let speeds = (0.4 + 1.1 * s.slender) * mix(0.85, 1.05, one);
        let fell = 0.5 * G * age * age;
        // A hull that gets wider below pushes it out.
        let least = s.radius * smoothstep(0.0, 0.7, -fell / s.pours) + 0.04;
        let aside = (two - 0.5) * (0.12 + 0.4 * age);
        place = s.place + away_from_hull * max(speeds * age, least) + along_hull * aside + carried * 0.2 * age * age
            - vec3(0.0, fell + 0.05 * three, 0.0);
        velocity = s.water + away_from_hull * speeds - vec3(0.0, G * age, 0.0);
        if foot {
            let hops = away_from_hull * (0.9 * one + 0.1) + along_hull * 1.6 * (two - 0.5) + vec3(0.0, 2.0 * three, 0.0);
            place = s.place + away_from_hull * max(speeds * drop, s.radius + 0.04) + vec3(0.0, s.pours - fell, 0.0)
                + hops * age;
            velocity = s.water + hops - vec3(0.0, G * age, 0.0);
        }
    } else if wall && !pours {
        // Nothing flies through the planks. Only above the rail does the wind carry it across the deck.
        let base = s.place + s.water * s.ago;
        let clear = dot(place - base, away_from_hull);
        if clear < 0.06 && place.y - base.y < s.rail {
            if velocity.y < 0.0 && clear < -0.3 {
                return out;
            }
            place += away_from_hull * (0.06 - clear);
        }
    }
    var flight = select(2.0 * fastest / G, fastest / G + sqrt(2.0 * (s.height + max(s.pours, 0.0)) / G), pours);
    if drains {
        // It stays whole for most of the way.
        flight = select(3.0 * drop, 0.6, foot);
    }
    let part = saturate(age / flight);
    let lives = mix(1.0, 1.6, mist) * flight;
    let fades = 1.0 - smoothstep(0.75 * lives, lives, age);
    size *= mix(1.0 + 1.9 * part, 1.0 + 4.0 * part, mist);

    // Never less than about a pixel, but then see-through.
    let away = (view.clip_from_world * vec4(place, 1.0)).w;
    let pixel = 2.0 * max(away, 0.01) / (view.clip_from_view[1][1] * view.viewport.w);
    let drawn = max(size, 1.3 * pixel);
    let covers = thins * fades * (size / drawn) * (size / drawn);

    // A picture shows drops as streaks along their way.
    let to_eye = normalize(view.world_position - place);
    let across = velocity - to_eye * dot(velocity, to_eye);
    let fast = length(across);
    let turn = TAU * chance(card, seed, 7u);
    let level = normalize(cross(vec3(0.0, 1.0, 0.0), to_eye) + vec3(1e-4, 0.0, 0.0));
    let any = level * cos(turn) + cross(to_eye, level) * sin(turn);
    let along = normalize(mix(any, across / max(fast, 1e-3), smoothstep(0.2, 1.5, fast)));
    let side = cross(along, to_eye) * select(-1.0, 1.0, chance(card, seed, 8u) < 0.5);
    let long = drawn + min(0.5 * SHUTTER * fast, 1.5 * drawn);
    // Clusters are drawn stretched too, because water leaves in threads.
    let threads = select(mix(1.7, 1.0, max(smoothstep(0.0, 0.5, part), mist)), 3.0, drains && !foot);
    out.world = place + side * in.position.x * drawn / sqrt(threads) + along * in.position.y * long * threads;
    out.position = position_world_to_clip(out.world);
    let pick = chance(card, seed, 9u);
    let tile = select(u32(pick * 5.99), 12u + u32(pick * 3.99), mist > 0.5);
    out.uv = vec4(in_tile(tile, in.position.xy), in_tile(select(6u + u32(pick * 5.99), tile, mist > 0.5), in.position.xy));
    out.state = vec3(part, covers, mist);
    // Water in front of the sun keeps light from what is behind it, most of all low down where it is dense.
    let middle = s.place + s.water * s.ago;
    let from_axis = place - middle;
    let wide = s.radius + 0.8 * s.size + 0.5 * fastest * s.ago * sin(0.5);
    var outward = vec3(from_axis.x, 0.0, from_axis.z) / max(wide, 0.05);
    var dense = exp(-max(from_axis.y, 0.0) / (0.45 * s.height)) * (1.0 - 0.7 * part);
    if wall {
        // A sheet has lumps and hollows. Without them it is one flat, bright patch.
        let lump = vec3(chance(its, seed, 94u), chance(card, seed, 11u), chance(card, seed, 12u)) - 0.5;
        outward = 0.6 * away_from_hull + 1.5 * lump;
        dense = select(max(dense, 0.0) + 0.5 * chance(card, seed, 13u) * (1.0 - part), 0.0, drains);
    }
    out.out_of = vec4(outward, dense);
    out.right = side;
    out.up = along;
    return out;
}

@fragment
fn fragment(in: Drop) -> @location(0) vec4<f32> {
    // The slopes of the water's skin, how thick it is, and that squared.
    let sheet = textureSample(clusters, cluster_sampler, in.uv.xy);
    let drops = textureSample(clusters, cluster_sampler, in.uv.zw);
    // Threads thin out and break into round drops, and the small ones are gone first.
    let broken = smoothstep(0.12, 0.42, in.state.x);
    let water = mix(sheet, drops, broken);
    let least = mix(mix(0.1, 0.6, in.state.x / 0.42), mix(0.15, 0.5, in.state.x), broken);
    let soft = 0.05 + 1.2 * sqrt(max(water.a - water.b * water.b, 0.0));
    var alpha = smoothstep(least - soft, least + soft, water.b) * smoothstep(0.0, 0.06, water.b);
    if in.state.z > 0.5 {
        alpha = 0.014 * water.b * (1.0 - in.state.x) * smoothstep(0.0, 0.08, in.state.x);
    }
    alpha *= in.state.y;
    if alpha < 0.004 {
        discard;
    }
    let to_eye = normalize(view.world_position - in.world);
    let bump = (water.rg * 2.0 - 1.0) * 1.3;
    let skin = normalize(in.right * bump.x + in.up * bump.y + to_eye);
    var pbr = pbr_input_new();
    pbr.frag_coord = in.position;
    pbr.world_position = vec4(in.world, 1.0);
    pbr.V = to_eye;
    pbr.flags = MESH_FLAGS_SHADOW_RECEIVER_BIT;
    // Light finds its way around in broken water, so it is brighter above than below but never dark. The splash as a
    // whole has a bright and a dark side too.
    let normal = normalize(skin + 0.9 * in.out_of.xyz + vec3(0.0, 0.5, 0.0));
    pbr.world_normal = normal;
    pbr.N = normal;
    let thick = smoothstep(least, least + 0.5, water.b);
    var through = 1.0;
    if lights.n_directional_lights > 0u {
        let sun = lights.directional_lights[0].direction_to_light;
        let behind = 0.5 - 0.5 * clamp(dot(in.out_of.xyz, normalize(vec3(sun.x, 1e-3, sun.z))), -1.0, 1.0);
        through = exp(-2.6 * in.out_of.w * behind);
    }
    // Thin water lets what is behind it show, so it takes on the dark of the sea.
    let white = mix(vec3(0.3, 0.35, 0.36), vec3(0.78, 0.8, 0.81), max(thick, in.state.z)) * mix(0.45, 1.0, through);
    pbr.material.base_color = vec4(white, 1.0);
    pbr.material.perceptual_roughness = mix(0.3, 1.0, in.state.z);
    pbr.material.reflectance = vec3(0.354);
    pbr.material.flags = STANDARD_MATERIAL_FLAGS_FOG_ENABLED_BIT;
    var light = apply_pbr_lighting(pbr).rgb;
    if lights.n_directional_lights > 0u {
        // Drops bend light on, so they glow in front of the sun, most of all at their thin edges.
        let sun = lights.directional_lights[0];
        let toward = saturate(dot(-to_eye, sun.direction_to_light));
        let thin = (1.0 - thick) * (1.0 - thick);
        light += sun.color.rgb * view.exposure * through * mix(0.02, 0.2, thin) * pow(toward, 8.0);
    }
    if in.state.z < 0.5 {
        alpha *= mix(0.7, 1.0, thick);
    }
    return main_pass_post_lighting_processing(pbr, vec4(light * alpha, alpha));
}
