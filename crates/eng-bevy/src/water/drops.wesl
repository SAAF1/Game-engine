// Water thrown into the air, see `splash.rs`. Every card is a cluster of drops. Where it is follows from the time alone.
import bevy_pbr::render::{
    forward_io::Vertex,
    mesh_functions::get_tag,
    mesh_types::MESH_FLAGS_SHADOW_RECEIVER_BIT,
    mesh_view_bindings::{lights, view},
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    pbr_types::{pbr_input_new, STANDARD_MATERIAL_FLAGS_FOG_ENABLED_BIT},
    shadows::cloud_shade,
    view_transformations::position_world_to_clip,
};
import super::super::cinema::{air::Air, through_air::through_air};
import super::super::lumps::{endless_noise, noise};
import super::inside::{leaves_above, Hull};

struct Strike {
    place: vec3<f32>,
    size: f32,
    water: vec3<f32>,
    ago: f32,
    push: vec2<f32>,
    radius: f32,
    seed: f32,
    /// 0 for a round pit, 1 for a tall and narrow one. For a hull: 0 if a wave climbs her side, 1 if her bow comes down
    /// on it and throws it out.
    slender: f32,
    height: f32,
    share: f32,
    /// 0 for something that fell in, and half the length of the part of a hull that was struck.
    half: f32,
    outward: vec2<f32>,
    rail: f32,
    /// Above 0 if the sea came over that rail: how deep it then falls. Below 0 if water runs out of a hole in the side:
    /// how deep it falls, times -1. Then `slender` is how much, and `radius` how far the hull bulges out below the hole.
    /// For a wave against a hull, `radius` is how far out her rail is now from where the wave struck and has drifted
    /// since, and `rail` how high above that. `push` is the same for the place in her side that was struck.
    /// Above 0, `radius` is how fast that comes in over the rail, `rail` how many seconds it falls, and `slender` for how
    /// many it goes on. `ago` counts from when it is over the rail, and `push.x` is how many seconds it climbed before. With `push.y` above 0 there are only drops, no sheet, and they are fewer toward both ends and toward its beginning and end, because the next one overlaps it. See `Comes` in `blows.rs`: the water on deck follows the same.
    pours: f32,
    /// How strongly it is drawn, from 0 to 1.
    much: f32,
    /// How much larger its cards are, because there are fewer.
    grows: f32,
}

struct Thrown {
    hulls: array<Hull, 8>,
    strikes: array<Strike, 32>,
    wind: vec2<f32>,
    cards: f32,
    /// 1 to draw every card whole, also where nothing is on it, to measure what that costs.
    whole: u32,
    air: Air,
    hull_count: u32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> thrown: Thrown;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var clusters: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var cluster_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var<storage, read> interiors: array<vec4<f32>>;

const TAU: f32 = 6.283185307;
const G: f32 = 9.81;
/// Seconds for which a wave that hit a hull goes on throwing water up.
const SLAP: f32 = 0.6;
/// Seconds after which a drop leaves a hole in the side again. No fall takes longer, not even 15 m, and an hour has a whole
/// number.
const AGAIN: f32 = 1.8;
/// What covers less can't be seen.
const LEAST: f32 = 0.004;
/// The same of one card among very many, where nobody can tell.
const FAINT: f32 = 0.012;
/// Of the cards of mist that a large splash could have, the part it gets, once that is no longer one white mass.
const DENSER: f32 = 0.22;
/// The same once it is speckled, when each hides even less.
const SPARSE: f32 = 0.08;
/// Cards of a splash that is so small that it keeps all its mist.
const FEW: f32 = 160.0;
/// Of the mist in the picture of clusters.
const THICKEST: f32 = 0.79;
/// How far from its middle there is anything on each picture of a sheet or of drops, as a part of half a card.
const REACHES = array<vec2<f32>, 12>(
    vec2(0.83, 0.93), vec2(0.87, 0.87), vec2(0.50, 0.87), vec2(0.69, 0.89),
    vec2(0.73, 0.89), vec2(0.74, 0.90), vec2(0.90, 0.87), vec2(0.78, 0.92),
    vec2(0.81, 0.88), vec2(0.89, 0.85), vec2(0.66, 0.86), vec2(0.85, 0.93),
);
/// How much of what is behind it mist hides at most. Only a wave between hull and sea is beaten to it.
const MIST: f32 = 0.11;
/// Seconds the picture's shutter is open.
const SHUTTER: f32 = 0.012;

struct Drop {
    @builtin(position) position: vec4<f32>,
    @location(0) world: vec3<f32>,
    /// Of the torn sheet, and of the drops it turns into.
    @location(1) uv: vec4<f32>,
    /// How far it has come apart, how much of it covers, and what it is: 0 for drops, 1 for mist, 2 for the sheet. For
    /// that, `uv` is where in it, in metres and from 0 to 1.
    @location(2) state: vec3<f32>,
    @location(3) @interpolate(flat) right: vec3<f32>,
    @location(4) up: vec3<f32>,
    /// Which way is out of the splash, and how dense the rest of it is there.
    @location(5) out_of: vec4<f32>,
    /// How much single drops show in mist.
    @location(6) @interpolate(flat) lumps: f32,
}

/// From 0 to 1, always the same for the same three.
fn chance(card: u32, seed: f32, which: u32) -> f32 {
    var h = card * 747796405u + u32(seed) * 2891336453u + which * 1181783497u + 277803737u;
    h = ((h >> ((h >> 28u) + 4u)) ^ h) * 277803737u;
    h = ((h >> 22u) ^ h) * 747796405u;
    return f32((h ^ (h >> 16u)) >> 8u) / 16777215.0;
}

/// Moves an even number from 0 to 1 toward the middle, so that few are left at both ends. Two of these, half beside each
/// other, are even again.
fn toward_middle(even: f32) -> f32 {
    return select(1.0 - sqrt(0.5 * (1.0 - even)), sqrt(0.5 * even), even < 0.5);
}

fn in_tile(tile: u32, corner: vec2<f32>) -> vec2<f32> {
    return (vec2(f32(tile % 4u), f32(tile / 4u)) + 0.5 + corner * 0.49) / 4.0;
}

/// How much mist hides at most where its picture is 1. `fine` is how much of its single drops shows.
fn mist_hides(dense: f32, fine: f32, part: f32) -> f32 {
    return min(dense * (0.45 + 2.5 * fine), 1.0) * (1.0 - part) * smoothstep(0.0, 0.08, part);
}

/// How far from the middle of a card mist is thicker than `least`, as a part of half a card.
fn mist_reaches(least: f32) -> f32 {
    return 0.96 - 0.57 * sqrt(least);
}

/// How far something thrown at `v` has come after `age` seconds in the wind, and how fast it is then.
struct Flight {
    way: vec3<f32>,
    velocity: vec3<f32>,
}

fn fly(v: vec3<f32>, age: f32, slows: f32) -> Flight {
    let left = exp(-age / slows);
    let last = vec3(thrown.wind.x, 0.0, thrown.wind.y) * 0.6 - vec3(0.0, G * slows, 0.0);
    return Flight(last * age + (v - last) * slows * (1.0 - left), last + (v - last) * left);
}

/// Where the top of a wave is `age` seconds after it came over a rail: how far in, and how high above where it was. Before
/// that it is still outside, on the wave's back or on its way up the side. Some of it is faster than the rest, by `fast`.
fn tips(s: Strike, age: f32, fast: f32, leaps: f32) -> vec2<f32> {
    let up = leaps * sqrt(2.0 * G * s.height);
    let flies = age > 0.0 || s.push.x > 0.0;
    return vec2(s.radius * fast * age, select(0.25 * up * age, (up - 0.5 * G * age) * age, flies));
}

/// A wave is no straight wall: how much faster than all of it the piece `metres` along the rail is that comes over it
/// `born` seconds after the first, inward and upward, and how many seconds later this place gets any. `part` is -1 and 1
/// at its ends. The middle of the hit is ahead of them.
fn its_part(s: Strike, metres: f32, part: f32, born: f32) -> vec3<f32> {
    let broad = noise(vec3(metres * 0.8, born * 1.7, s.seed * 1.37));
    let when = noise(vec3(metres * 0.9, s.seed * 0.37, 5.0));
    return vec3((1.0 - 0.45 * part * part) * (0.45 + 1.1 * broad), 0.72 + 0.5 * broad, 0.3 * s.slender * part * part + 0.5 * when);
}

/// Metres behind the rail at which the wave's back turns into the sheet that falls over it.
const BACK: f32 = 1.1;
/// Seconds for which it heaps up outside before any of it is over. The same as in `splash.rs`.
const HEAPS: f32 = 0.3;

/// The top of a wave on its way over a rail, one body from the sea outside down to the planks. `at.x` runs along the rail,
/// `at.y` around it: below, from what came first to what comes last, and back above.
fn over_rail(at: vec2<f32>, s: Strike) -> Drop {
    var out: Drop;
    out.position = vec4(2.0, 2.0, 2.0, 1.0);
    let lasts = s.slender;
    let part = 2.0 * at.x - 1.0;
    let metres = part * s.half * 1.35;
    let outside = select(BACK / s.radius, s.push.x + 0.05, s.push.x > 0.0);
    if s.much <= 0.0 || s.ago - lasts >= s.rail {
        return out;
    }
    // Where nothing is yet, or no longer, it has no thickness.
    let youngest = clamp(s.ago - lasts, -outside, s.rail);
    let oldest = clamp(s.ago - its_part(s, metres, part, 0.0).z, youngest, s.rail);
    let any = smoothstep(0.0, 0.12, oldest - youngest);
    let way_back = 1.0 - abs(2.0 * at.y - 1.0);
    let above = select(-1.0, 1.0, at.y > 0.5);
    let age = mix(oldest, youngest, way_back);
    let born = s.ago - age;
    let away = vec3(s.outward.x, 0.0, s.outward.y);
    let along = vec3(-s.outward.y, 0.0, s.outward.x);
    // It comes in tongues, and those in fingers.
    let its = its_part(s, metres, part, born);
    let broad = (its.y - 0.72) / 0.5;
    let narrow = noise(vec3(metres * 3.1, born * 5.0, s.seed * 0.71));
    let fast = its.x + 0.3 * (narrow - 0.5);
    // Some of it flies higher than the rest.
    let up = sqrt(2.0 * G * s.height);
    var way = tips(s, age, fast, its.y) + vec2(0.0, up * max(age, 0.0) * 0.35 * (narrow - 0.6));
    let flow = normalize(vec3(0.0, up - G * max(age, 0.0), 0.0) - away * s.radius);
    // Thick in the middle, and it thins out as it falls.
    let thick = 0.55 * s.size * sqrt(saturate(4.0 * way_back * (1.0 - 0.6 * way_back))) * saturate(1.05 - part * part) * 1.3
        * mix(1.0, 0.35, smoothstep(0.3, 1.0, age / s.rail)) * (0.4 + 0.8 * broad + 0.7 * (narrow - 0.4) * step(0.0, above));
    // It lies on the planks, not in them.
    way.y = max(way.y + 0.12 * (narrow - 0.5) * smoothstep(0.0, 0.3, age), 0.05 - s.pours);
    // The sea heaps up before the edge, and this heap is what comes over it: thick, highest in the middle, and its back
    // goes down into the sea outside.
    let stands = smoothstep(-HEAPS, 0.1, s.ago - 0.4 * its_part(s, metres, part, 0.0).z) * (1.0 - smoothstep(0.6 * lasts, lasts + 0.2, s.ago));
    let inside = max(way.x, 0.0) / 0.9;
    way.y += 0.6 * s.size * stands * saturate(1.05 - part * part) * (0.35 + 0.9 * broad) * exp(-inside * inside) * mix(0.25, 1.0, step(0.0, above));
    let behind = min(way.x, 0.0);
    way.y -= 0.9 * behind * behind;
    // Toward its ends the wave is lower.
    way.y -= 0.35 * s.height * part * part * (1.0 - smoothstep(0.0, 0.3, age));
    let place = s.place + s.water * s.ago + along * metres * (1.0 + 0.12 * max(age, 0.0)) - away * way.x + vec3(0.0, way.y, 0.0)
        + cross(along, flow) * sign(cross(along, flow).y) * max(above * 0.5 * thick, -0.15) * any;
    out.world = place;
    out.position = position_world_to_clip(place);
    out.uv = vec4(metres, born * s.radius * 1.6, at.x, born / lasts);
    out.state = vec3(age / s.rail, s.much * any * smoothstep(0.0, 0.15, s.ago + max(s.push.x, HEAPS)), 3.0);
    out.out_of = vec4(-away, 0.0);
    // The seconds of its fall, to know where outside it begins.
    out.right = vec3(s.rail / max(s.push.x, BACK / s.radius), 0.0, s.seed);
    out.up = flow;
    return out;
}

/// How far out from where a wave met a hull, and has drifted since, water has to stay that is `up` metres above that, so
/// that it doesn't come through the planks. A hull gets wider toward its rail, and it rolls into what it has thrown up.
/// Above the rail the way in is free.
fn planks(s: Strike, up: f32, beside: f32) -> f32 {
    if s.rail <= 0.0 {
        return -100.0;
    }
    // Her side is round, so halfway up it is farther out than a straight line would be.
    let wide = mix(s.push.x, s.radius, sqrt(saturate((up - s.push.y) / max(s.rail - s.push.y, 0.1)))) + beside;
    return mix(wide, -100.0, smoothstep(s.rail + 0.1, s.rail + 40.0, up));
}

/// Before water breaks into drops it is one sheet. `at.x` runs around the pit or along the hull, `at.y` from what left
/// first, the rim, to what leaves last.
fn sheet(at: vec2<f32>, s: Strike) -> Drop {
    var out: Drop;
    out.position = vec4(2.0, 2.0, 2.0, 1.0);
    let beat = sqrt(s.size / G);
    let fastest = sqrt(2.0 * G * s.height);
    let wall = s.half > 0.0;
    let lasts = select(1.2 * beat, SLAP, wall);
    let flight = 2.0 * fastest / G;
    if s.pours < 0.0 || s.much <= 0.0 || s.ago > lasts + flight {
        return out;
    }
    // What hasn't left yet waits at the water.
    let born = min(at.y * lasts, s.ago);
    let age = s.ago - born;
    let away = vec3(s.outward.x, 0.0, s.outward.y);
    let along = vec3(-s.outward.y, 0.0, s.outward.x);
    let part = 2.0 * at.x - 1.0;
    let angle = at.x * TAU;
    var place: vec3<f32>;
    var metres: f32;
    if wall {
        metres = part * s.half * 1.3;
        place = along * metres;
    } else {
        place = vec3(cos(angle), 0.0, sin(angle)) * (s.radius + 0.4 * s.size * at.y);
        metres = angle * (s.radius + 0.3 * s.size);
    }
    // The rim has broad tongues and narrow fingers.
    let broad = endless_noise(place / (0.55 * s.size) + s.seed * 1.37);
    let narrow = endless_noise(place / (select(0.2, 0.13, wall) * s.size) + s.seed * 0.71);
    var strong = 0.45 + 0.4 * broad + 0.4 * (narrow - 0.6) * pow(1.0 - at.y, 3.0);
    var radial = vec3(cos(angle), 0.0, sin(angle));
    var tilt = mix(0.62, 0.2, s.slender) * (0.8 + 0.4 * broad);
    var speed = fastest * mix(1.0, 0.35, at.y);
    if wall {
        radial = normalize(away + along * 0.8 * part);
        tilt = mix(0.12 + 0.3 * broad, 0.3 + 0.35 * narrow, s.slender) + 0.2 * at.y;
        strong = (0.55 + 0.35 * broad + 0.5 * (narrow - 0.6) * pow(1.0 - at.y, 3.0) + 0.3 * s.slender) * (1.0 - 0.6 * part * part);
        speed = fastest * mix(1.0, 0.45, at.y);
    }
    let leaves = radial * sin(tilt) + vec3(0.0, cos(tilt), 0.0);
    let pushed = select(vec3(s.push.x, 0.0, s.push.y), vec3(0.0), wall);
    let thrown = fly(leaves * speed * strong + pushed * mix(1.0, 0.4, at.y) + s.water, age, 1.4);
    place += s.place + s.water * born + thrown.way;
    if wall {
        let base = s.place + s.water * s.ago;
        place += away * max(planks(s, place.y - base.y, 0.25) - dot(place - base, away), 0.0);
    }
    out.world = place;
    out.position = position_world_to_clip(place);
    // A ring has no ends.
    out.uv = vec4(metres, at.y * lasts * fastest, select(0.5, at.x, wall), at.y);
    let old = age / max(flight, 1e-3);
    out.state = vec3(old, s.much * (1.0 - smoothstep(0.75, 1.0, (s.ago - 0.5 * born) / max(flight, 1e-3))), 2.0);
    // Where it stands on the water keeps light from the rest.
    out.out_of = vec4(select(radial, away, wall), 0.6 * at.y);
    // Water between hull and wave is beaten white, and so is what a fast ball throws up. A crate lifts it whole.
    let beats = select(s.slender, 1.0, wall);
    out.right = vec3(select(mix(0.35, 0.8, s.slender), 0.8, wall), beats, s.seed);
    out.up = normalize(thrown.velocity - s.water + vec3(0.0, 1e-3, 0.0));
    return out;
}

@vertex
fn vertex(in: Vertex) -> Drop {
    var out: Drop;
    out.position = vec4(2.0, 2.0, 2.0, 1.0);
    let s = thrown.strikes[get_tag(in.instance_index)];
    if in.position.z < 0.0 {
        if s.pours > 0.0 {
            if s.push.y > 0.0 {
                return out;
            }
            return over_rail(in.position.xy, s);
        }
        if s.size > 0.0 {
            return sheet(in.position.xy, s);
        }
        return out;
    }
    var card = u32(in.position.z);
    if s.size <= 0.0 || s.much <= 0.0 || in.position.z >= s.share * thrown.cards {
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
        // Little water is a thin stream, not a gap between drops.
        let needs = 0.12 * chance(card, seed, 15u);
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
    var leads = vec3(0.0);
    let pours = s.pours > 0.0;
    if drains {
        born = s.ago - since;
        slows = 1.0;
        size = mix(0.07, 0.15, chance(card, seed, 5u)) * mix(0.4, 1.3, sqrt(s.slender));
    } else if pours {
        // What tears off the sheet that falls over the rail, and what splashes up where that lands.
        let along_hull = vec3(-s.outward.y, 0.0, s.outward.x);
        var part = 2.0 * (tongue + 0.5 + aside) / tongues - 1.0;
        var metres = part * s.half * 1.25;
        let late = its_part(s, metres, part, 0.0).z;
        var leaves_at = late + max(s.slender - late, 0.0) * one;
        if s.push.y > 0.0 {
            part = 2.0 * toward_middle(saturate(0.5 * part + 0.5)) - 1.0;
            metres = part * s.half;
            leaves_at = s.slender * toward_middle(one);
        }
        let its_way = its_part(s, metres, part, leaves_at);
        let fast = its_way.x;
        starts = along_hull * metres;
        radial = -away_from_hull;
        slows = 4.0;
        from_middle = 0.0;
        size = s.size * mix(0.07, 0.26, pow(chance(card, seed, 5u), 2.0));
        if kind < 9u {
            // Most stay close to it, some are thrown high above it.
            let up = its_way.y * fastest * mix(0.9, 1.8, two * two);
            born = leaves_at;
            leads = -away_from_hull * s.radius * fast * mix(0.7, 1.45, three) + vec3(0.0, up, 0.0) + along_hull * 0.7 * (part + chance(card, seed, 10u) - 0.5);
            // The first of it is torn from the start.
            thins = max(smoothstep(0.0, 0.3, (s.ago - born) / s.rail), 1.0 - smoothstep(0.05, 0.2, one));
            if kind >= 7u {
                mist = 1.0;
                size = s.size * mix(0.3, 0.6, three);
            }
        } else {
            born = leaves_at + s.rail;
            starts -= away_from_hull * s.radius * fast * s.rail + vec3(0.0, s.pours - 0.05, 0.0);
            leads = -away_from_hull * s.radius * mix(-0.2, 1.3, three) + vec3(0.0, 0.5 + 2.4 * two * two, 0.0) + along_hull * 2.0 * (chance(card, seed, 10u) - 0.5);
            if kind >= 14u {
                mist = 1.0;
                size = s.size * mix(0.25, 0.5, three);
            }
        }
    } else if wall {
        // A sheet that climbs the planks, torn along its top. Some of it bounces off.
        let along_hull = vec3(-s.outward.y, 0.0, s.outward.x);
        let part = 2.0 * (tongue + 0.5 + aside) / tongues - 1.0;
        starts = along_hull * part * s.half * 1.3;
        strong_here = mix(strong, 1.0, 0.45 * s.slender) * (1.0 - 0.55 * part * part);
        born = SLAP * one * mix(0.5, 1.0, abs(part));
        radial = normalize(away_from_hull + along_hull * (0.9 * part + 1.2 * (chance(card, seed, 10u) - 0.5)));
        speed = fastest * strong_here * mix(1.0, 0.45, one) * mix(mix(0.3, 0.55, s.slender), 1.0, sqrt(two));
        tilt = mix(0.12, 0.35, s.slender) + 0.3 * chance(its, seed, 93u) + 0.6 * three * three;
        from_middle = 0.05 + 0.25 * three * s.size;
        slows = mix(0.45, 2.0, three * three);
        // Large pieces only in the first moment. After that fine drops and mist carry it.
        size = s.size * mix(0.06, mix(0.26, 0.13, smoothstep(0.1, 0.4, one)), pow(chance(card, seed, 5u), 2.0)) * mix(1.25, 0.7, two);
        if kind >= 10u && kind < 13u {
            // Froth that stays low, all along the planks where the wave meets them.
            starts = along_hull * (2.0 * two - 1.0) * s.half * 1.4;
            speed *= 0.35;
            tilt = 0.4 + 0.7 * three;
            size = s.size * mix(0.07, 0.2, chance(card, seed, 5u));
        }
        if kind >= 13u {
            mist = 1.0;
            // A bow's burst takes its mist up with it, along a wave's it soon stops in the air.
            slows = mix(0.32, 0.9, s.slender * two);
            size = s.size * mix(0.2, 0.6, three);
        }
    } else if kind < 12u {
        // The crown: what leaves first flies highest.
        born = 1.2 * beat * one * one;
        speed = fastest * strong * mix(1.0, 0.35, one) * mix(0.25, 1.0, sqrt(two));
        tilt = mix(0.62, 0.2, s.slender) * (0.75 + 0.5 * chance(its, seed, 93u)) + 0.12 * (three - 0.5);
        from_middle = s.radius + s.size * mix(0.45, 0.2, s.slender) * one;
        slows = mix(0.5, 2.6, three * three);
        // Few large clusters low down and many small ones above.
        size = s.size * mix(0.05, 0.22, pow(chance(card, seed, 5u), 3.0)) * mix(1.2, 0.75, two);
        if kind >= 9u && chance(card, seed, 17u) < s.slender {
            // The faster it struck, the more is torn to mist, which stops in the air and goes with the wind.
            mist = 1.0;
            slows = mix(0.35, 1.1, three * strong);
            size = s.size * mix(0.2, 0.55, three);
            // What flies highest flies straight up, so it ends in a few points and not in a block.
            tilt *= mix(1.2, 0.35, sqrt(two) * strong);
        }
    } else {
        // Then the pit closes and a jet shoots up from its middle.
        born = beat * (1.5 + 0.9 * one);
        speed = fastest * mix(0.72, 1.05, s.slender) * mix(1.0, 0.3, one) * mix(0.4, 1.0, sqrt(two));
        tilt = 0.09 * three + 0.03;
        from_middle = 0.12 * s.size * chance(card, seed, 6u);
        slows = 2.0;
        size = s.size * mix(0.08, 0.17, chance(card, seed, 5u));
    }
    if pours && s.push.y > 0.0 {
        // While more comes, more cards are needed. They come in softly.
        thins *= saturate(4.0 * (1.0 - in.position.z / (s.share * thrown.cards)));
    }
    let age = s.ago - born;
    if age < 0.0 {
        return out;
    }
    let leaves = radial * sin(tilt) + vec3(0.0, cos(tilt), 0.0);
    let pushed = select(vec3(s.push.x, 0.0, s.push.y), vec3(0.0), wall);
    let v = select(leaves * speed + pushed * mix(1.0, 0.4, one) + s.water, leads, pours);
    let trims = thrown.whole == 0u;
    let all_cards = thrown.cards;
    // How much the single drops in mist show, less where a card stands for several.
    var lumps = 1.0;
    let carried = vec3(thrown.wind.x, 0.0, thrown.wind.y) * 0.6;
    let thrown = fly(v, age, slows);
    let way = thrown.way;
    var velocity = thrown.velocity;
    let deepest = select(0.6 * s.size + 0.5, s.pours - 0.05 + starts.y, pours);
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
        let least = s.radius * smoothstep(0.0, 0.5, -fell / s.pours) + 0.04 + 0.1 * saturate(-fell / s.pours);
        let aside = (two - 0.5) * (0.07 + 0.2 * age);
        place = s.place + away_from_hull * max(speeds * age, least) + along_hull * aside + carried * 0.2 * age * age
            - vec3(0.0, fell + 0.05 * three, 0.0);
        // Its streaks run as it is seen from on board.
        velocity = away_from_hull * speeds - vec3(0.0, G * age, 0.0);
        if foot {
            let hops = away_from_hull * (0.9 * one + 0.1) + along_hull * 1.6 * (two - 0.5) + vec3(0.0, 2.0 * three, 0.0);
            place = s.place + away_from_hull * max(speeds * drop, s.radius + 0.04) + vec3(0.0, s.pours - fell, 0.0)
                + hops * age;
            velocity = hops - vec3(0.0, G * age, 0.0);
        }
    } else if wall && !pours {
        // Nothing flies through the planks. Only above the rail does the wind carry it across the deck.
        let base = s.place + s.water * s.ago;
        let clear = dot(place - base, away_from_hull);
        let least = planks(s, place.y - base.y, 0.06 + 0.35 * three * s.size);
        if clear < least {
            if velocity.y < 0.0 && clear < least - 0.4 && place.y - base.y < s.rail {
                return out;
            }
            place += away_from_hull * (least - clear);
        }
    }
    var flight = select(2.0 * fastest / G, s.rail, pours);
    if drains {
        // It stays whole for most of the way.
        flight = select(3.0 * drop, 0.6, foot);
    }
    let part = saturate(age / max(flight, 1e-3));
    let lives = mix(1.0, 1.6, mist) * flight;
    let fades = 1.0 - smoothstep(0.75 * lives, lives, age);
    // Nothing larger holds together for long.
    size = min(size, select(select(0.6, select(0.3, 0.26, pours), wall), 1.0, mist > 0.5));
    size *= s.grows * mix(1.0 + select(1.9, 1.1, wall) * part, 1.0 + 3.0 * part, mist);

    // Never less than about a pixel, but then see-through.
    let away = (view.clip_from_world * vec4(place, 1.0)).w;
    let pixel = 2.0 * max(away, 0.01) / (view.clip_from_view[1][1] * view.viewport.w);
    let drawn = max(size, 1.3 * pixel);
    let covers = s.much * thins * fades * (size / drawn) * (size / drawn);
    // Mist grows as it thins out, so what nobody can see any more would cover the most pixels.
    if covers * mix(1.0, MIST * THICKEST * (1.0 - part), mist) < LEAST {
        return out;
    }
    let middle = s.place + s.water * s.ago;
    let from_axis = place - middle;
    // What runs out of a hole isn't thrown up at all.
    let high = max(s.height, 0.05);
    // A burst is one white mass at first, low down for longer.
    let low = exp(-max(from_axis.y, 0.0) / (0.3 * high));
    var burst = MIST * (1.0 + select(select(0.4 * s.slender, s.slender, wall), 0.0, pours) * (5.0 + 6.0 * low) * (1.0 - smoothstep(0.0, 0.3 + 0.3 * low, part)));
    let pick = chance(card, seed, 9u);
    // Fast drops are drawn out along their way. No two cards change over at the same moment.
    let four = u32(pick * 3.99);
    let to_eye = normalize(view.world_position - place);
    let across = velocity - to_eye * dot(velocity, to_eye);
    let fast = length(across);
    let streaks = fast > mix(0.8, 2.6, chance(card, seed, 16u));
    let broken = select(8u + four % 2u, 6u + four % 2u + 4u * (four / 2u), streaks);
    let tile = select(u32(pick * 5.99), 12u + u32(pick * 3.99), mist > 0.5);
    if trims && mist > 0.5 {
        // Hundreds of cards that each hide next to nothing are the dearest way to draw a fog, and it looks like smoke. Few
        // that each hide more have the same water and are lumpy like spray. Which ones go, goes softly.
        let kept = clamp(max(burst, FEW / (s.share * all_cards)), mix(DENSER, SPARSE, smoothstep(0.02, 0.2, part)), 1.0);
        let stays = 1.0 - smoothstep(0.8 * kept, 1.2 * kept, chance(card, seed, 18u) * select(1.0, 0.8, kept >= 1.0));
        burst = burst * stays / kept;
        lumps = sqrt(kept);
    }
    // Most of a card is empty, and what is empty costs nearly as much as what isn't. So it is only as large as what can
    // be seen on it.
    var corner = in.position.xy;
    if trims {
        var reaches: vec2<f32>;
        if covers < FAINT {
            return out;
        }
        if mist > 0.5 {
            let fine = (1.0 - smoothstep(3.0, 6.0, 4.0 * drawn)) * (1.0 - smoothstep(0.12, 0.4, part)) * lumps;
            let least = FAINT / max(covers * mist_hides(burst, fine, part), 1e-6);
            if least >= THICKEST {
                return out;
            }
            reaches = vec2(mist_reaches(least));
        } else {
            // First the sheet, then its drops, and both while one turns into the other. See `cluster`.
            reaches = max(REACHES[tile] * step(part, 0.2), REACHES[broken] * step(0.02, part));
        }
        // Small pictures are blurred ones.
        corner *= min(reaches + 0.02 + 2.0 * pixel / drawn, vec2(1.0));
    }

    // A picture shows drops as streaks along their way.
    let turn = TAU * chance(card, seed, 7u);
    let level = normalize(cross(vec3(0.0, 1.0, 0.0), to_eye) + vec3(1e-4, 0.0, 0.0));
    let any = select(level * cos(turn) + cross(to_eye, level) * sin(turn), cross(level, to_eye), drains && !foot);
    let along = normalize(mix(any, across / max(fast, 1e-3), smoothstep(0.2, 1.5, fast)));
    let side = cross(along, to_eye) * select(-1.0, 1.0, chance(card, seed, 8u) < 0.5);
    let long = drawn + min(0.5 * SHUTTER * fast, 1.5 * drawn);
    // Clusters are drawn stretched too, because water leaves in threads.
    let threads = select(mix(1.25, 1.0, max(smoothstep(0.0, 0.3, part), mist)), 3.0, drains && !foot);
    out.world = place + side * corner.x * drawn / sqrt(threads) + along * corner.y * long * threads;
    out.position = position_world_to_clip(out.world);
    out.uv = vec4(in_tile(tile, corner), in_tile(broken, corner));
    if mist > 0.5 {
        // Its drops are finer: four pictures of them side by side, those around the corner of 6, 7, 10 and 11.
        out.uv = vec4(out.uv.xy, (vec2(3.0, 2.0) + corner * 0.98) / 4.0);
    }
    out.state = vec3(part, covers, mist);
    out.lumps = lumps;
    // Water in front of the sun keeps light from what is behind it, most of all low down where it is dense.
    let wide = s.radius + 0.8 * s.size + 0.5 * fastest * s.ago * sin(0.5);
    var outward = vec3(from_axis.x, 0.0, from_axis.z) / max(wide, 0.05);
    var dense = exp(-max(from_axis.y, 0.0) / (0.45 * high)) * (1.0 - 0.7 * part);
    if wall {
        // A sheet has lumps and hollows. Without them it is one flat, bright patch.
        let lump = vec3(chance(its, seed, 94u), chance(card, seed, 11u), chance(card, seed, 12u)) - 0.5;
        outward = 0.6 * away_from_hull + 1.5 * lump;
        dense = select(max(dense, 0.0) + 0.5 * chance(card, seed, 13u) * (1.0 - part), 0.0, drains);
    }
    out.out_of = vec4(outward, select(dense, burst, mist > 0.5));
    out.right = side;
    out.up = along;
    return out;
}

/// What the light falls on.
struct Skin {
    normal: vec3<f32>,
    color: vec3<f32>,
    rough: f32,
    /// How much of what is behind is hidden, and how much of this one's own light is there.
    hides: f32,
    shows: f32,
    /// How much of the sun behind it comes through, from 0 to 1.
    glows: f32,
}

/// The sheet: see-through where it is whole, white where air is beaten in and where it tears.
fn torn(in: Drop, to_eye: vec3<f32>, across: vec3<f32>, down: vec3<f32>, pixel: f32) -> Skin {
    // It is pulled out along its way, so what it is made of is long and narrow.
    let p = vec3(in.uv.x, in.uv.y * 0.4, in.right.z * 1.7);
    let ripple = mix(noise(p * vec3(6.3, 5.0, 1.0) + 3.0), 0.5, smoothstep(0.08, 0.3, pixel));
    let fine = mix(noise(p * vec3(19.0, 27.0, 1.0) + 9.0), 0.5, smoothstep(0.035, 0.12, pixel));
    let grain = mix(noise(p * vec3(47.0, 61.0, 1.0) + 17.0), 0.5, smoothstep(0.015, 0.05, pixel));
    let large = noise(p * 1.9);
    // Beaten water is all lumps and crumbs, whole water is smooth.
    let calm = 0.45 * large + 0.35 * ripple + 0.2 * fine;
    let rough = 0.15 * large + 0.15 * ripple + 0.4 * fine + 0.3 * grain;
    let water = saturate(0.5 + mix(1.5, 2.1, in.right.y) * (mix(calm, rough, in.right.y) - 0.5));
    // Holes open first at the rim, and everywhere as it gets thin.
    let ends = in.right.y * smoothstep(0.55, 1.0, abs(2.0 * in.uv.z - 1.0));
    let thins = smoothstep(0.03, mix(0.55, 0.5, in.right.y), in.state.x);
    let tears = mix(0.12, 0.36, in.right.y) + mix(0.75, 0.55, in.right.y) * thins + mix(0.3 + 0.5 * smoothstep(0.05, 0.25, in.state.x), 0.3, in.right.y) * (1.0 - smoothstep(0.0, 0.4, in.uv.w)) + 0.3 * ends;
    let whole = smoothstep(tears - 0.05, tears + mix(0.07, 0.25, in.right.y), water) * in.state.y
        // Then drops carry on. What is left of a sheet for longer looks like flakes.
        * (1.0 - smoothstep(select(0.35, 0.1, in.right.x > 0.5), select(0.6, 0.3, in.right.x > 0.5), in.state.x));
    let rim = max(1.0 - smoothstep(0.02, 0.16, water - tears), 0.6 * in.right.y);
    let beaten = smoothstep(0.75 - 0.6 * in.right.x, 1.0 - 0.45 * in.right.x, 0.5 * ripple + 0.3 * fine + 0.2 * large + 0.15);
    let white = max(0.85 * rim, beaten);

    // The slope of the lumps, from how high they are at the pixels beside this one.
    let skin = cross(across, down);
    let flat_one = normalize(skin * sign(dot(skin, to_eye)) + to_eye * 1e-6);
    let bumps = (vec3(ripple, fine, large) - 0.5) * vec3(1.6, 1.2, 1.0);
    let normal = normalize(flat_one + in.up * bumps.x + cross(in.up, flat_one) * (bumps.y + bumps.z));
    // Seen along the sheet there is more water in the way.
    let deep = 1.0 - pow(0.8, 1.0 / max(abs(dot(normal, to_eye)), 0.15));

    var out: Skin;
    out.normal = normalize(normal + white * (0.6 * in.out_of.xyz + vec3(0.0, 0.5, 0.0)));
    let beaten_white = vec3(0.88, 0.9, 0.91) * mix(1.0, 0.45 + 0.75 * water, in.right.y);
    out.color = mix(vec3(0.02, 0.05, 0.05), beaten_white, white);
    out.rough = mix(0.08, 0.7, white);
    out.hides = whole * mix(deep, mix(0.95, 0.8 - 0.35 * smoothstep(0.05, 0.4, in.state.x), in.right.y), white);
    // A mirror is as bright on thin water as on deep.
    out.shows = whole * mix(0.7, 1.0, white);
    // Light from behind comes through, scattered where it is white and bent where it is clear.
    var sun = vec3(0.0, 1.0, 0.0);
    if lights.n_directional_lights > 0u {
        sun = lights.directional_lights[0].direction_to_light;
    }
    let shaded = exp(-1.5 * in.out_of.w);
    let toward = saturate(dot(-to_eye, sun));
    out.glows = shaded * (0.16 * white * saturate(-dot(normal, sun)) + 0.12 * (1.0 - white) * pow(toward, 8.0));
    return out;
}

/// How high the lumps of falling water stand, from 0 to 1: drawn out in strands along its way, `p.y`. `far` leaves out what
/// is smaller than a pixel.
fn strands(p: vec3<f32>, far: vec2<f32>) -> vec3<f32> {
    // Strands wander, they are no comb.
    let q = vec3(p.x + 0.3 * noise(vec3(p.xy * vec2(1.6, 2.4), p.z)), p.yz);
    let broad = noise(q * vec3(4.3, 1.5, 1.0) + 3.0);
    let fine = mix(noise(q * vec3(11.0, 5.0, 1.0) + 9.0), 0.5, far.x);
    let grain = mix(noise(q * vec3(37.0, 17.0, 1.0) + 17.0), 0.5, far.y);
    return vec3(broad, fine, grain);
}

/// The top of a wave on its way over a rail: thick, clear and green while it stands there, white where it falls.
fn poured(in: Drop, to_eye: vec3<f32>, across: vec3<f32>, down: vec3<f32>, pixel: f32) -> Skin {
    let p = vec3(in.uv.xy, in.right.z * 1.7);
    let far = vec2(smoothstep(0.04, 0.14, pixel), smoothstep(0.015, 0.05, pixel));
    let last = smoothstep(0.5, 1.0, in.uv.w);
    let sums = vec3(0.4, 0.35, 0.25);
    // What comes last is no longer pulled out by what falls before it: lumps and crumbs, not strands.
    let crumbs = vec3(p.x * 0.8, p.y * mix(1.0, 2.6, last), p.z);
    let here = mix(strands(p, far), strands(crumbs.yxz, far), last);
    let high = dot(here, sums);
    let water = saturate(0.5 + 1.9 * (high - 0.5));
    let age = in.state.x;
    // Torn at both ends, where it began and where it stops, and in holes on its way down.
    let ends = smoothstep(0.55, 1.0, abs(2.0 * in.uv.z - 1.0));
    let first = 1.0 - smoothstep(0.0, 0.3, in.uv.w);
    let outside = 1.0 - smoothstep(-1.1, -0.7, age * in.right.x);
    let tears = -0.05 + 0.42 * smoothstep(0.1, 1.0, age) + 0.6 * ends + 0.45 * first + 0.6 * last + 0.7 * outside;
    // Fine drops along the edges, so they end softly.
    // What has reached the planks belongs to the water there.
    let whole = smoothstep(tears - 0.12, tears + 0.42, water + 0.25 * (here.z - 0.5)) * in.state.y * (1.0 - 0.85 * smoothstep(0.7, 1.0, age));
    // Only where it is torn it is white. The rest stays the sea's own water to the end.
    let beaten = smoothstep(0.5, 1.0, 0.45 * smoothstep(0.1, 1.0, age) + 0.9 * (high - 0.3) + 0.35 * first + 0.3 * last);
    let white = max(beaten, 0.85 * (1.0 - smoothstep(0.03, 0.26, water - tears)) * smoothstep(-0.4, 0.1, age));

    // The slope of its lumps, along its way and across it.
    let skin = cross(across, down);
    let flat_one = normalize(skin * sign(dot(skin, to_eye)) + to_eye * 1e-6);
    let step_far = max(0.02, pixel);
    let slope = vec2(dot(strands(p + vec3(step_far, 0.0, 0.0), far), sums), dot(strands(p + vec3(0.0, step_far, 0.0), far), sums)) - high;
    let aside = normalize(cross(flat_one, in.up) + 1e-5);
    let side = aside * select(-1.0, 1.0, dot(aside, vec3(in.out_of.z, 0.0, -in.out_of.x)) > 0.0);
    let bumps = clamp((1.0 - last) * slope * 0.16 / step_far, vec2(-1.5), vec2(1.5));
    let normal = normalize(flat_one - side * bumps.x - in.up * bumps.y);
    let deep = 1.0 - pow(0.35, 1.0 / max(abs(dot(normal, to_eye)), 0.2));

    var out: Skin;
    out.normal = normalize(normal + white * vec3(0.0, 0.35, 0.0));
    // Light goes in and out of beaten water many times: bright on its lumps, blue-green and dark between them.
    out.color = mix(vec3(0.05, 0.13, 0.115), mix(vec3(0.2, 0.29, 0.3), vec3(0.66, 0.7, 0.71), smoothstep(0.15, 0.75, water)), white);
    out.rough = mix(0.08, 0.6, white);
    out.hides = whole * mix(deep, 0.94, white);
    out.shows = whole * mix(max(deep, 0.7), 0.97, white);
    var sun = vec3(0.0, 1.0, 0.0);
    if lights.n_directional_lights > 0u {
        sun = lights.directional_lights[0].direction_to_light;
    }
    out.glows = 0.1 * white * (1.0 - whole * 0.7) * saturate(-dot(normal, sun)) + 0.1 * (1.0 - white) * pow(saturate(dot(-to_eye, sun)), 4.0);
    return out;
}

/// A cluster of drops, or mist.
fn cluster(in: Drop, to_eye: vec3<f32>, sheet: vec4<f32>, drops: vec4<f32>, metres: f32) -> Skin {
    // Threads thin out and break into round drops, and the small ones are gone first.
    let broken = smoothstep(0.02, 0.2, in.state.x);
    var water = mix(sheet, drops, broken);
    let least = mix(mix(0.1, 0.6, in.state.x / 0.42), mix(0.15, 0.5, in.state.x), broken);
    let soft = 0.05 + 1.2 * sqrt(max(water.a - water.b * water.b, 0.0));
    var alpha = smoothstep(least - soft, least + soft, water.b) * smoothstep(0.0, 0.06, water.b);
    let mist = in.state.z > 0.5;
    if mist && thrown.whole == 0u {
        // It ends softly wherever it is and gets speckled as it ages.
        water = sheet;
        water.b *= mix(1.0, min(3.0 * drops.b, 1.0), broken);
    }
    // Drops of mist wider than a few centimetres would look like snowballs. A card that large is only fog.
    let near = 1.0 - smoothstep(3.0, 6.0, metres);
    if mist {
        // It is full of drops too small to fly far. They make it more than a fog.
        let blurs = 0.08 + 1.2 * sqrt(max(drops.a - drops.b * drops.b, 0.0));
        let fine = near * in.lumps * smoothstep(0.3 - blurs, 0.3 + blurs, drops.b) * smoothstep(0.0, 0.06, drops.b);
        alpha = mist_hides(in.out_of.w, fine * (1.0 - smoothstep(0.12, 0.4, in.state.x)), in.state.x) * water.b;
    }
    alpha *= in.state.y;
    var out: Skin;
    // Most of a card is empty, so that is found out before anything else.
    if !(alpha >= select(FAINT, LEAST, thrown.whole != 0u)) {
        out.hides = 0.0;
        return out;
    }
    let bump = (select(water.rg, 0.5 * (water.rg + drops.rg), mist) * 2.0 - 1.0) * 1.3;
    let skin = normalize(in.right * bump.x + in.up * bump.y + to_eye);
    let thick = smoothstep(least, least + 0.5, water.b);
    var through = 1.0;
    var toward = 0.0;
    var sunward = vec3(0.0);
    if lights.n_directional_lights > 0u {
        let sun = lights.directional_lights[0].direction_to_light;
        let behind = 0.5 - 0.5 * clamp(dot(in.out_of.xyz, normalize(vec3(sun.x, 1e-3, sun.z))), -1.0, 1.0);
        through = select(exp(-2.6 * in.out_of.w * behind), 1.0, in.state.z > 0.5);
        toward = saturate(dot(-to_eye, sun));
        sunward = sun;
    }
    // Light finds its way around in broken water, so it is brighter above than below but never dark. The splash as a
    // whole has a bright and a dark side too.
    // In dense water it goes from drop to drop and comes out on all sides, also where the sun is beside it.
    let dense = max(thick, in.state.z);
    out.normal = normalize(skin + 0.9 * in.out_of.xyz + vec3(0.0, 0.5, 0.0) + 0.9 * dense * through * sunward);
    // Thin water lets what is behind it show, so it takes on the dark of the sea.
    let white = mix(vec3(0.5, 0.55, 0.56), vec3(0.92, 0.94, 0.95), dense);
    // Between the drops of mist it is a little darker, as if they were in each other's shadow.
    out.color = white * mix(0.75, 1.0, through) * select(1.0, mix(0.85, 1.0, saturate(2.0 * drops.b + 1.0 - near)), mist);
    out.rough = mix(0.3, 1.0, in.state.z);
    // Only what is thick or full of air hides what is behind it.
    out.hides = alpha * select(mix(0.35, 1.0, thick) * mix(1.0, 0.6, broken), 1.0, mist);
    out.shows = out.hides;
    // Drops bend light on, so they glow in front of the sun, most of all at their thin edges.
    let thin = (1.0 - thick) * (1.0 - thick);
    out.glows = through * mix(0.02, 0.2, thin) * pow(toward, 8.0);
    return out;
}

/// Whether it is inside a ship, as in `water.wesl`. A wave that hits her side is thrown up along a line that only follows
/// her roughly, and would come through the planks.
fn inside_a_ship(world: vec3<f32>) -> bool {
    for (var i = 0u; i < thrown.hull_count; i++) {
        let p = (thrown.hulls[i].ship_from_render * vec4(world, 1.0)).xyz;
        if any(p < thrown.hulls[i].low) || any(p > thrown.hulls[i].high) {
            continue;
        }
        let cells = thrown.hulls[i].cells;
        let cell = min(vec2<u32>(floor((p.xz - thrown.hulls[i].low.xz) * thrown.hulls[i].cells_per_metre)), cells - 1u);
        let list = interiors[thrown.hulls[i].first_cell + cell.y * cells.x + cell.x];
        var out = 0.0;
        for (var at = u32(list.x); at < u32(list.x) + 3u * u32(list.y); at += 3u) {
            out += leaves_above(p, interiors[at], interiors[at + 1u], interiors[at + 2u].xy);
        }
        if out != 0.0 {
            return true;
        }
    }
    return false;
}

@fragment
fn fragment(in: Drop) -> @location(0) vec4<f32> {
    // The slopes of the water's skin, how thick it is, and that squared.
    let across = dpdx(in.world);
    let down = dpdy(in.world);
    let pixel = length(fwidth(in.uv.xy));
    let first_x = dpdx(in.uv.xy);
    let first_y = dpdy(in.uv.xy);
    let dx = dpdx(in.uv.zw);
    let dy = dpdy(in.uv.zw);
    // Each of the two only where it is looked at. Most of what is drawn here is empty, so that counts.
    var sheet = vec4(0.5, 0.5, 0.0, 0.0);
    var drops = sheet;
    let mist = in.state.z > 0.5 && in.state.z < 1.5;
    let both = thrown.whole != 0u;
    if both || mist || (in.state.z < 0.5 && in.state.x < 0.2) {
        sheet = textureSampleGrad(clusters, cluster_sampler, in.uv.xy, first_x, first_y);
    }
    if !both && mist && !(sheet.b * mist_hides(in.out_of.w, in.lumps, in.state.x) * in.state.y >= FAINT) {
        discard;
    }
    if both || mist || (in.state.z < 0.5 && in.state.x > 0.02) {
        drops = textureSampleGrad(clusters, cluster_sampler, in.uv.zw, dx, dy);
    }
    let to_eye = normalize(view.world_position - in.world);
    var skin: Skin;
    if in.state.z > 2.5 {
        skin = poured(in, to_eye, across, down, pixel);
    } else if in.state.z > 1.5 {
        skin = torn(in, to_eye, across, down, pixel);
    } else {
        // How wide the picture of clusters would be here, metres.
        let metres = (length(across) + length(down)) / max(length(dx) + length(dy), 1e-6);
        skin = cluster(in, to_eye, sheet, drops, metres);
    }
    // The other way round, something that isn't a number would be drawn.
    if !(skin.hides >= LEAST) || inside_a_ship(in.world) {
        discard;
    }
    var pbr = pbr_input_new();
    pbr.frag_coord = in.position;
    pbr.world_position = vec4(in.world, 1.0);
    pbr.V = to_eye;
    pbr.flags = MESH_FLAGS_SHADOW_RECEIVER_BIT;
    pbr.world_normal = skin.normal;
    pbr.N = skin.normal;
    pbr.material.base_color = vec4(skin.color, 1.0);
    pbr.material.perceptual_roughness = skin.rough;
    pbr.material.reflectance = vec3(0.354);
    pbr.material.flags = STANDARD_MATERIAL_FLAGS_FOG_ENABLED_BIT;
    var light = apply_pbr_lighting(pbr).rgb;
    if lights.n_directional_lights > 0u {
        light += lights.directional_lights[0].color.rgb * cloud_shade(0u, in.world) * view.exposure * skin.glows;
    }
    // The picture can't hold more than 65504, and the sun in a wet skin comes near.
    light = min(light, vec3(200.0));
    return through_air(thrown.air, main_pass_post_lighting_processing(pbr, vec4(light * skin.shows, skin.hides)), in.world);
}
