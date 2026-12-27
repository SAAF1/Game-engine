// See gleam.rs. `surface.wesl` says in the alpha of a pixel how much of a mirror it is: from 1 (dry) through 1.2 (a wet film)
// to 1.4 (a puddle).
import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;
import bevy_render::{maths::quat_rotate, view::View};
import super::flats::{Flats, MOST_FLATS, faces, meets, shines};

struct Gleam {
    rotation: vec4<f32>,
    nits: f32,
    one_ray: u32,
    large: Flats,
}

/// The way of a reflection, looked along in steps that grow: from 10 cm to about 20 m in all, or to 8 m where the large things
/// farther away are in the list. A puddle needs short ones, or they jump over a bulwark. Several ways are averaged, each with
/// other steps. Where pictures are smoothed over time, each picture looks one way and the next ones look the others.
const FIRST = 0.1;
const FINE = vec2(28.0, 1.22);
const COARSE = vec2(13.0, 1.55);
const FINE_WITH_FLATS = 23.0;
const COARSE_WITH_FLATS = 11.0;
const WAYS = 3;
/// How far the ways spread in a film and in a puddle, which rain keeps restless, as slopes of the water.
const ROUGH = vec2(0.06, 0.025);
/// Less than this is not worth looking for.
const LEAST = 0.03;
/// Neither are large things below this.
const LEAST_OF_FLATS = 0.004;

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var<uniform> gleam: Gleam;
@group(0) @binding(2) var picture: texture_2d<f32>;
@group(0) @binding(3) var depth: texture_depth_2d;
@group(0) @binding(4) var sky: texture_cube<f32>;
@group(0) @binding(5) var sky_sampler: sampler;
/// With what `depth` leaves out: shallow water.
@group(0) @binding(6) var finished: texture_depth_2d;

fn clamped(pixel: vec2<i32>) -> vec2<i32> {
    return clamp(pixel, vec2(0), vec2<i32>(textureDimensions(depth)) - 1);
}

/// From the eye to what a pixel shows.
fn from_eye(pixel: vec2<i32>) -> vec3<f32> {
    let spot = (vec2<f32>(pixel) + 0.5) / view.viewport.zw * vec2(2.0, -2.0) + vec2(-1.0, 1.0);
    let place = view.world_from_clip * vec4(spot, max(textureLoad(depth, clamped(pixel), 0), 1e-7), 1.0);
    return place.xyz / place.w - view.world_position;
}

/// The one of two steps to the sides that stays on the same surface. At the edge of the picture there is only one: a step
/// out of it would have no length, and what has none has no direction either.
fn along(pixel: vec2<i32>, here: vec3<f32>, side: vec2<i32>) -> vec3<f32> {
    let forth = from_eye(pixel + side) - here;
    let back = here - from_eye(pixel - side);
    if any(clamped(pixel + side) != pixel + side) {
        return back;
    }
    if any(clamped(pixel - side) != pixel - side) {
        return forth;
    }
    return select(back, forth, dot(forth, forth) < dot(back, back));
}

struct Spot {
    pixel: vec2<f32>,
    /// Metres that the place is behind what the picture shows there.
    behind: f32,
    seen: bool,
}

fn look(place: vec3<f32>) -> Spot {
    let clip = view.clip_from_world * vec4(view.world_position + place, 1.0);
    let spot = clip.xy / max(clip.w, 1e-3);
    let pixel = (spot * vec2(0.5, -0.5) + 0.5) * view.viewport.zw;
    let near = view.clip_from_view[3][2];
    let shown = near / max(textureLoad(depth, clamped(vec2<i32>(floor(pixel))), 0), 1e-7);
    return Spot(pixel, clip.w - shown, clip.w > 0.05 && all(abs(spot) < vec2(1.0)));
}

fn colour(pixel: vec2<f32>) -> vec3<f32> {
    return textureLoad(picture, clamped(vec2<i32>(floor(pixel))), 0).rgb;
}

/// Metres to what lies in the way from `here`, or a negative number where the picture shows nothing there.
fn hit(here: vec3<f32>, ray: vec3<f32>, near: f32, steps: vec2<f32>, start: f32) -> f32 {
    var reach = start;
    var before = 0.0;
    var hidden = false;
    for (var i = 0; i < i32(steps.x); i++) {
        let spot = look(here + ray * reach);
        // A step out of the picture may have passed something at its edge.
        let was = hidden;
        hidden = spot.behind > near || !spot.seen;
        if hidden && !was {
            // The way went behind something: where, and does it touch that or pass far behind its edge?
            var last = before;
            var next = reach;
            for (var k = 0; k < 4; k++) {
                let middle = 0.5 * (last + next);
                let there = look(here + ray * middle);
                if there.behind > near || !there.seen {
                    next = middle;
                } else {
                    last = middle;
                }
            }
            let there = look(here + ray * next);
            if there.seen && there.behind < 0.1 + 0.05 * next + 2.0 * near {
                return next;
            }
        }
        if !spot.seen {
            break;
        }
        before = reach;
        reach *= steps.y;
    }
    return -1.0;
}

fn sky_there(ray: vec3<f32>, blur: f32) -> vec3<f32> {
    // Cubemaps are left-handed.
    let turned = quat_rotate(gleam.rotation, ray) * vec3(1.0, 1.0, -1.0);
    return textureSampleLevel(sky, sky_sampler, turned, blur).rgb * gleam.nits * view.exposure;
}

/// 0 at the edge of the picture, where it can't be trusted, to 1 inside.
fn inside_picture(pixel: vec2<f32>) -> f32 {
    let border = min(pixel, view.viewport.zw - pixel) / view.viewport.w;
    return smoothstep(0.0, 0.15, min(border.x, border.y));
}

/// The large flat thing that a ray meets: its color, and in the last number how much of the ray's cone it fills.
fn flat_thing(here: vec3<f32>, ray: vec3<f32>, rough: f32) -> vec4<f32> {
    let start = view.world_position + here;
    var free = 1.0;
    var most = 0.0;
    var which = 0u;
    var reach = 0.0;
    for (var i = 0u; i < min(gleam.large.count, u32(MOST_FLATS)); i++) {
        let met = meets(gleam.large.flats[i], start, ray, rough);
        free *= 1.0 - met.y;
        // The nearest one is seen, unless the ray hardly touches it.
        let counts = met.y / (1.0 + met.x);
        if counts > most {
            most = counts;
            which = i;
            reach = met.x;
        }
    }
    if most <= 0.0 {
        return vec4(0.0);
    }
    let sky = sky_there(faces(gleam.large.flats[which], start), 16.0) / view.exposure;
    var light = view.exposure * shines(gleam.large.flats[which], start, sky);
    // Where the picture shows it, it knows its folds and shadows. A sail bellies, so it needn't be exactly there.
    let spot = look(here + ray * reach);
    if spot.seen && abs(spot.behind) < 1.5 + 0.05 * reach {
        light = mix(light, colour(spot.pixel), inside_picture(spot.pixel));
    }
    return vec4(light, 1.0 - free);
}

/// Evenly spread numbers for neighboring pixels. Where pictures are smoothed over time, others in each.
fn dither(pixel: vec2<i32>) -> f32 {
    let turn = select(0.0, 5.588238 * f32(view.frame_count % 64u), view.mip_bias < 0.0);
    return fract(52.9829189 * fract(dot(vec2<f32>(pixel) + turn, vec2(0.06711056, 0.00583715))));
}

/// What stands on a wet floor takes the place of the sky in it. Everything else stays as it is.
@fragment
fn mirror(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let pixel = vec2<i32>(in.position.xy);
    let old = textureLoad(picture, pixel, 0);
    // Restless water writes 2.
    if old.a <= 1.01 || old.a >= 1.5 {
        return old;
    }
    let done = vec4(old.rgb, 1.0);
    // Shallow water adds its alpha to that of the ground below. It has a mirror of its own.
    if textureLoad(finished, pixel, 0) > textureLoad(depth, pixel, 0) * 1.0001 {
        return done;
    }
    let wet = saturate((old.a - 1.0) * 2.5);
    let puddle = saturate(2.0 * wet - 1.0);
    let film = saturate(2.0 * wet);

    let here = from_eye(pixel);
    let away = length(here);
    let to_eye = -here / away;
    let down = along(pixel, here, vec2(0, 1));
    let floor_up = normalize(cross(down, along(pixel, here, vec2(1, 0))));
    var up = normalize(mix(select(-floor_up, floor_up, floor_up.y > 0.0), vec3(0.0, 1.0, 0.0), puddle));
    let facing = saturate(dot(up, to_eye));
    var share = (0.02 + 0.98 * pow(1.0 - facing, 5.0)) * film * 0.7;
    // Fades to nothing where it isn't looked for any more.
    let searched = smoothstep(LEAST, 2.0 * LEAST, share);
    let listed = gleam.large.count > 0u;
    share *= select(searched, smoothstep(LEAST_OF_FLATS, 2.0 * LEAST_OF_FLATS, share), listed);
    if share <= 0.0 {
        return done;
    }
    // A film is nowhere quite level: where it is thicker, it shows something a little higher or lower.
    let flat_eye = normalize(vec3(to_eye.x, 0.0, to_eye.z) + vec3(1e-4, 0.0, 0.0));
    up = normalize(up + flat_eye * 0.1 * (film - 0.6) * (1.0 - puddle));

    // What a large thing puts in place of the sky.
    var far = vec3(0.0);
    if listed {
        var ray = reflect(-to_eye, up);
        ray += up * max(0.0, 0.01 - dot(ray, up));
        let thing = flat_thing(here, ray, mix(ROUGH.x, ROUGH.y, puddle));
        if thing.a > 0.0 {
            far = thing.a * (thing.rgb - sky_there(ray, mix(2.0, 0.3, puddle)));
        }
    }
    if searched <= 0.0 {
        return vec4(max(old.rgb + share * far, 0.25 * old.rgb), 1.0);
    }

    // The depth is only known to a pixel. Seen from low down, the floor itself would seem to stand in the way.
    let near = 0.001 * away + min(length(down), 0.03 * away);
    // Short steps begin where the puddle is still too shallow to see, or its edge would show in the reflection.
    let deep = puddle > 0.05;
    let apart = dither(pixel);
    var change = vec3(0.0);
    // Ways that meet nothing count too: they keep the sky, or what is far away. So no reflection in a film ends at a sharp line.
    let ways = select(WAYS, 1, gleam.one_ray != 0u && view.mip_bias < 0.0);
    for (var i = 0; i < ways; i++) {
        let part = (f32(i) + apart) / f32(ways);
        let round = 6.2832 * fract(1.618 * f32(i) + 7.0 * apart);
        let off = mix(ROUGH.x, ROUGH.y, puddle) * sqrt(-log(1.0 - 0.95 * part)) * vec2(cos(round), sin(round));
        var ray = reflect(-to_eye, normalize(up + vec3(off.x, 0.0, off.y)));
        // Into the floor there is nothing to see.
        ray += up * max(0.0, 0.01 - dot(ray, up));
        let steps = select(select(COARSE, FINE, deep), select(vec2(COARSE_WITH_FLATS, COARSE.y), vec2(FINE_WITH_FLATS, FINE.y), deep), listed);
        let reach = hit(here, ray, near, steps, (FIRST + near) * pow(steps.y, fract(apart + 0.618 * f32(i))));
        if reach < 0.0 {
            change += far;
            continue;
        }
        let end = look(here + ray * reach);
        let gone = select(vec2(8.0, 20.0), vec2(4.0, 9.0), listed);
        let sure = inside_picture(end.pixel) * (1.0 - smoothstep(gone.x, gone.y, reach)) / (1.0 + mix(0.3, 0.2, puddle) * reach);
        change += mix(far, colour(end.pixel) - sky_there(ray, mix(2.0, 0.3, puddle)), sure);
    }
    change = mix(far, change / f32(ways), select(1.0, searched, listed));
    return vec4(max(old.rgb + share * change, 0.25 * old.rgb), 1.0);
}
