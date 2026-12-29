// See rain.rs. Drawn after smoothing over frames, with the steady camera. The depth is still that of the shaken one, and with
// fewer pixels where the picture is built out of smaller ones: `view.viewport` is about the depth.
import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;
import bevy_render::{maths::quat_rotate, view::View};
@if(TONES) import super::tones::toned;

const FLOCKS = 8u;
const NEAR_ROOFS = 4;
/// Noise repeats after this many steps.
const REPEAT = 255u;

struct Rain {
    flocks: array<vec4<f32>, 24>,
    falls: array<vec4<f32>, 8>,
    boxes: array<vec4<f32>, 3>,
    showers: vec4<f32>,
    roofs: array<mat4x4<f32>, 4>,
    on_roofs: array<mat4x4<f32>, 4>,
    rotation: vec4<f32>,
    lean: vec2<f32>,
    nits: f32,
    density: f32,
    to_sun: vec3<f32>,
    drop_size: f32,
    sun: vec3<f32>,
    shutter: f32,
    eye_speed: vec3<f32>,
    uneven: f32,
    drops: u32,
    splashes: u32,
    splash: u32,
    splashed: f32,
    sea: f32,
    dripping: vec4<f32>,
    passing: array<vec4<f32>, 4>,
    /// Pixels of the finished picture beside each other in one of the depth.
    finer: vec2<f32>,
    time: f32,
    /// For each of the two nearest lamps, where it is, and its candelas. Then w is 1, or 0 if there is none.
    lamps: array<vec4<f32>, 4>,
    to_flash: vec4<f32>,
    flash: vec4<f32>,
}

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var<uniform> rain: Rain;
@group(0) @binding(2) var depth: texture_depth_2d;
@group(0) @binding(3) var sky: texture_cube<f32>;
@group(0) @binding(4) var sky_sampler: sampler;
@group(0) @binding(5) var roofs: texture_2d_array<f32>;
/// Where water drips from in the box of a roof, and which roof.
@group(0) @binding(6) var<storage, read> drips: array<vec4<f32>>;
/// What `rain_far` drew.
@group(0) @binding(7) var far_rain: texture_2d<f32>;

/// Three random numbers for three whole ones.
fn random(seed: vec3<u32>) -> vec3<f32> {
    var v = seed * 1664525u + 1013904223u;
    v.x += v.y * v.z;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    v ^= v >> vec3(16u);
    v.x += v.y * v.z;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    return vec3<f32>(v >> vec3(8u)) / 16777216.0;
}

/// Light that rain sends to the eye from the direction `ray`. A drop shows nearly the whole sky around it, and what the sun
/// sends through it goes on almost the same way: against a low sun, rain glows. `open` is from [`reaches`].
fn light(ray: vec3<f32>, blur: f32, open: vec2<f32>) -> vec3<f32> {
    let up = quat_rotate(rain.rotation, normalize(vec3(ray.x, max(ray.y, 0.035), ray.z) + vec3(1e-4, 0.0, 0.0)));
    // Cubemaps are left-handed.
    let around = textureSampleLevel(sky, sky_sampler, up * vec3(1.0, 1.0, -1.0), blur).rgb * rain.nits;
    let ahead = vec2(dot(ray, rain.to_sun), dot(ray, rain.to_flash.xyz));
    let scattered = 0.0796 * 0.51 / pow(1.49 - 1.4 * ahead, vec2(1.5));
    return (around * open.y + rain.sun * scattered.x * open.x + rain.flash.rgb * scattered.y * open.y) * view.exposure;
}

/// The same for what lamps send to a drop at `place`, which the eye sees in the direction `ray`.
fn lamplight(place: vec3<f32>, ray: vec3<f32>) -> vec3<f32> {
    var sum = vec3(0.0);
    for (var i = 0; i < 4 && rain.lamps[i + 1].w > 0.0; i += 2) {
        let way = rain.lamps[i].xyz - place;
        // A lamp is no point.
        let far = dot(way, way) + 0.04;
        let ahead = dot(ray, way) / sqrt(far);
        sum += rain.lamps[i + 1].rgb * (0.0796 * 0.51 / (pow(1.49 - 1.4 * ahead, 1.5) * far));
    }
    return sum * view.exposure;
}

/// Where the picture of the shaken camera shows what a steady one sees at `spot`. See haze.wesl.
fn steady(spot: vec2<f32>) -> vec2<f32> {
    let there = view.unjittered_clip_from_world * (view.world_from_clip * vec4(spot, 0.001, 1.0));
    return 2.0 * spot - there.xy / there.w;
}

fn in_clip(uv: vec2<f32>) -> vec2<f32> {
    return uv * vec2(2.0, -2.0) + vec2(-1.0, 1.0);
}

/// From pixels of the finished picture.
fn on_picture(place: vec2<f32>) -> vec2<f32> {
    return (place / (view.viewport.zw * rain.finer)) * vec2(2.0, -2.0) + vec2(-1.0, 1.0);
}

/// The nearest pixel of the picture counts for those outside it, which would be infinitely far away.
fn depth_at(pixel: vec2<i32>) -> f32 {
    return textureLoad(depth, clamp(pixel, vec2(0), vec2<i32>(textureDimensions(depth)) - 1), 0);
}

/// How much of `place` the shaken `pixel` shows. One pixel alone would make rain flicker at the edges of near things.
fn counts(pixel: vec2<i32>, place: vec2<f32>) -> f32 {
    let part = saturate(1.5 - abs(vec2<f32>(pixel) + 0.5 - place)) * 0.5;
    return part.x * part.y;
}

/// The color of something thin before a picture whose tones are done already. It is mixed with tones instead of light, which
/// makes no difference to see for something so faint.
fn as_seen(light: vec3<f32>) -> vec3<f32> {
@if(TONES)
    return toned(light);
@else
    return light;
}

struct Streak {
    @builtin(position) position: vec4<f32>,
    /// From -1 to 1 across, and the same along.
    @location(0) at: vec2<f32>,
    @location(1) @interpolate(flat) color: vec4<f32>,
    @location(2) @interpolate(flat) shake: vec2<f32>,
}

/// Whether something straight above keeps this place dry. Rain really comes in slanting, but nothing here knows of walls,
/// and drops inside a house are worse than a dry step in front of its door.
fn sheltered(place: vec3<f32>) -> bool {
    for (var i = 0; i < NEAR_ROOFS; i++) {
        let roof = rain.roofs[i];
        if roof[3][3] == 0.0 {
            break;
        }
        if roof_over(roof, i, place) > 0.05 {
            return true;
        }
    }
    return false;
}

/// The same for rain that the wind carries: the way it came must be free as well, or the edge of the hatch caught it.
fn kept_dry(place: vec3<f32>, fall: vec3<f32>) -> bool {
    if sheltered(place) {
        return true;
    }
    // Nothing stands around open ground.
    if highest_roof(place) < -900.0 {
        return false;
    }
    let back = fall / min(fall.y, -0.5);
    var dry = false;
    // Metres up.
    for (var up = 0.15; up < 6.0; up *= 1.6) {
        dry = dry || highest_roof(place + back * up) > 0.05;
    }
    return dry;
}

/// Metres that the top of the thing `i` is above `place`.
fn roof_over(roof: mat4x4<f32>, i: i32, place: vec3<f32>) -> f32 {
    let at = roof * vec4(place, 1.0);
    if any(at.xz <= vec2(0.0)) || any(at.xz >= vec2(1.0)) {
        return -1000.0;
    }
    let size = vec2<f32>(textureDimensions(roofs));
    // The fourth number of the third row says which picture is its own.
    return textureLoad(roofs, vec2<i32>(at.xz * size), i32(round(at.w)) - 1, 0).r - at.y;
}

/// Metres that the highest of them is above `place`, or a large negative number where there is none.
fn highest_roof(place: vec3<f32>) -> f32 {
    var up = -1000.0;
    for (var i = 0; i < NEAR_ROOFS && rain.roofs[i][3][3] > 0.0; i++) {
        up = max(up, roof_over(rain.roofs[i], i, place));
    }
    return up;
}

/// How much of the sun, and of the sky, gets to a drop that falls into a hatch or a yard. 1 where nothing around is higher.
fn reaches(place: vec3<f32>) -> vec2<f32> {
    if highest_roof(place) < -900.0 {
        return vec2(1.0);
    }
    var sun = 1.0;
    for (var far = 0.6; far < 5.0; far *= 2.5) {
        sun = select(sun, 0.0, highest_roof(place + rain.to_sun * far) > 0.05);
    }
    var sky = 0.2;
    for (var i = 0; i < 4; i++) {
        let turn = f32(i) * 1.5708 + 0.4;
        sky += select(0.2, 0.0, highest_roof(place + vec3(cos(turn), 0.7, sin(turn))) > 0.05);
    }
    return vec2(sun, sky);
}

@vertex
fn streak(@builtin(vertex_index) corner: u32, @builtin(instance_index) drop: u32) -> Streak {
    var out: Streak;
    out.position = vec4(0.0, 0.0, -1.0, 1.0);
    // Rain is seen by its many faint streaks some way off, not by the few that pass before the eye.
    let which = array(0u, 1u, 1u, 2u, 2u, 2u)[drop % 6u];
    let flock = (drop / 6u) % FLOCKS;
    let own = random(vec3(drop, 17u, 91u));
    let kind = random(vec3(drop, 53u, 29u));
    let room = rain.boxes[which];
    let fall = rain.falls[flock];
    let inside = fract(own + rain.flocks[which * FLOCKS + flock].xyz);
    let away = room.xyz + (inside - 0.5) * room.w;
    let end = away - (fall.xyz - rain.eye_speed) * rain.shutter * (0.55 + 0.7 * kind.y);
    let ahead = -vec3(view.world_from_view[2].xyz);
    let near = min(dot(away, ahead), dot(end, ahead));
    if near < 0.25 {
        return out;
    }
    // Boxes begin and end softly.
    let edge = min(inside, 1.0 - inside);
    let distance = length(away);
    var shown = smoothstep(0.0, 0.12, min(edge.x, min(edge.y, edge.z))) * smoothstep(0.4, 5.0, distance);
    if shown <= 0.0 || beside_picture(away, end) || kept_dry(view.world_position + away, fall.xyz) {
        return out;
    }
    let size = rain.drop_size * fall.w * (0.45 + 0.5 * kind.x * kind.x * kind.x);
    // Few of them catch the light well: most are hardly there, and those few give the rain its depth.
    return drawn(corner, away, end, near, size, shown * mix(0.25, 0.8, kind.z * kind.z));
}

/// Whether nothing of a streak ahead of the eye can be seen. Most drops are beside the picture.
fn beside_picture(away: vec3<f32>, end: vec3<f32>) -> bool {
    let from_clip = view.unjittered_clip_from_world * vec4(view.world_position + end, 1.0);
    let to_clip = view.unjittered_clip_from_world * vec4(view.world_position + away, 1.0);
    let a = from_clip.xy / from_clip.w;
    let b = to_clip.xy / to_clip.w;
    return any(max(a, b) < vec2(-1.1)) || any(min(a, b) > vec2(1.1));
}

/// A drop that came from `end` to `away` while the shutter was open, both as seen from the eye and at least `near` metres ahead.
fn drawn(corner: u32, away: vec3<f32>, end: vec3<f32>, near: f32, size: f32, shown: f32) -> Streak {
    var out: Streak;
    let from_clip = view.unjittered_clip_from_world * vec4(view.world_position + end, 1.0);
    let to_clip = view.unjittered_clip_from_world * vec4(view.world_position + away, 1.0);
    let half_picture = 0.5 * view.viewport.zw * rain.finer;
    let from_spot = from_clip.xy / from_clip.w * half_picture;
    let to_spot = to_clip.xy / to_clip.w * half_picture;
    let path = to_spot - from_spot;
    // One that hangs is round.
    let along = select(vec2(0.0, 1.0), path / max(length(path), 1e-6), length(path) > 1e-3);
    // Pixels in a metre at that distance.
    let metre = 0.5 * view.clip_from_view[1][1] * view.viewport.w * rain.finer.y / near;
    // The camera is focused far away, so close to the lens a drop is a wide, faint streak.
    let blurred = size + 0.002 * (1.0 - smoothstep(0.5, 4.0, near));
    let wide = max(blurred * metre, 0.7);
    // A drop hides a spot only for a moment while the shutter is open. This is more than a real camera shows.
    let hidden = shown * size * metre / wide;
    let side = f32((corner & 1u) * 2u) - 1.0;
    let front = select(-1.0, 1.0, corner >= 2u);
    let spot = select(from_spot, to_spot, front > 0.0) + along * front * wide
        + vec2(-along.y, along.x) * side * wide;
    let clip = select(from_clip, to_clip, front > 0.0);
    out.position = vec4(spot / half_picture * clip.w, clip.zw);
    out.at = vec2(side, front);
    out.shake = steady(vec2(0.0));
    // Mostly the sky above and behind the drop.
    let ray = normalize(away);
    let place = view.world_position + away;
    let open = reaches(place);
    let around = light(normalize(ray + vec3(0.0, 0.5, 0.0)), 5.0, open) + light(ray, 5.0, open);
    out.color = vec4(as_seen(0.5 * around + lamplight(place, ray)), hidden);
    return out;
}

/// Metres per second that a drop of a few millimetres falls at most, and the seconds it needs to go with the wind.
const FASTEST = 8.5;
const YIELDS = 0.87;

/// Drops that gather below a yard, a rope or the foot of a sail, hang for a moment and fall.
@vertex
fn drip(@builtin(vertex_index) corner: u32, @builtin(instance_index) number: u32) -> Streak {
    var out: Streak;
    out.position = vec4(0.0, 0.0, -1.0, 1.0);
    let place = drips[number];
    var i = 0;
    while i < NEAR_ROOFS && rain.roofs[i][3][3] != place.w {
        i++;
    }
    let kind = random(vec3(number, 71u, 13u));
    if i == NEAR_ROOFS || place.w == 0.0 || kind.x > rain.dripping.w {
        return out;
    }
    // Each has its own beat. The less water there is, the longer it gathers.
    let beats = floor(3600.0 / (mix(9.0, 2.6, rain.dripping.w) * (0.7 + 0.8 * kind.y)));
    let turn = 3600.0 / beats;
    let hangs = 0.35;
    let age = fract(rain.time / turn + kind.z) * turn - hangs;
    let fallen = max(age, 0.0);
    let start = (rain.on_roofs[i] * vec4(place.xyz, 1.0)).xyz;
    let wind = rain.dripping.xyz;
    let held = exp(-fallen / YIELDS);
    // The logarithm of the hyperbolic cosine, for large numbers too.
    let steep = 9.81 * fallen / FASTEST;
    let down = FASTEST * FASTEST / 9.81 * (steep + log(1.0 + exp(-2.0 * steep)) - 0.6931472);
    // From here it no longer goes along with the ship, but not much faster either.
    let here = start + wind * (fallen - YIELDS * (1.0 - held)) - vec3(0.0, down, 0.0);
    let speed = wind * (1.0 - held) - vec3(0.0, FASTEST * tanh(min(steep, 20.0)), 0.0);
    let away = here - view.world_position;
    let distance = length(away);
    let end = away - (speed - rain.passing[i].xyz) * rain.shutter;
    let ahead = -vec3(view.world_from_view[2].xyz);
    let near = min(dot(away, ahead), dot(end, ahead));
    // One that passes before the lens would be a white bar.
    let shown = smoothstep(1.0, 5.0, distance) * (1.0 - smoothstep(25.0, 45.0, distance));
    if near < 0.25 || shown <= 0.0 || beside_picture(away, end) || sheltered(here) {
        return out;
    }
    // It grows until it is too heavy.
    let size = 0.0042 * (0.75 + 0.5 * kind.y) * sqrt(saturate(1.0 + age / hangs));
    return drawn(corner, away, end, near, size, mix(0.3, 0.7, kind.x * kind.z) * shown);
}

/// How much of the picture's depth at this place of a steady camera is behind `code`. `shake` is `steady` in the middle: a
/// shaken camera moves everything alike.
fn uncovered(position: vec2<f32>, code: f32, shake: vec2<f32>) -> f32 {
    let place = shown_at(on_picture(position) + shake);
    let middle = vec2<i32>(floor(place));
    var free = 0.0;
    for (var i = 0; i < 9; i++) {
        let at = middle + vec2(i % 3 - 1, i / 3 - 1);
        free += select(0.0, counts(at, place), code > depth_at(at));
    }
    return free;
}

@fragment
fn rain_drops(in: Streak) -> @location(0) vec4<f32> {
    let across = 1.0 - smoothstep(0.1, 1.0, abs(in.at.x));
    let along = 1.0 - smoothstep(0.55, 1.0, abs(in.at.y));
    let amount = in.color.a * across * along;
    // Too little to see, so don't look what is before it.
    if amount < 0.0005 {
        return vec4(0.0);
    }
    return vec4(in.color.rgb, amount * uncovered(in.position.xy, in.position.z, in.shake));
}

struct Splash {
    @builtin(position) position: vec4<f32>,
    /// From -1 to 1 across, and from 0 at the floor to 1.
    @location(0) at: vec2<f32>,
    @location(1) @interpolate(flat) color: vec4<f32>,
    /// How old it is, from 0 to 1, a random number, the size of a pixel, and how well its droplets show.
    @location(2) @interpolate(flat) state: vec4<f32>,
    @location(3) @interpolate(flat) shake: vec2<f32>,
}

/// Metres around the eye that splashes are drawn.
const SPLASHES = 14.0;

/// Each splash stands on the near roofs, decks or water, wherever the picture shows something at that height. They are placed in metres
/// on the nearest one, so that they move with it.
@vertex
fn splash(@builtin(vertex_index) corner: u32, @builtin(instance_index) number: u32) -> Splash {
    var out: Splash;
    out.position = vec4(0.0, 0.0, -1.0, 1.0);
    let beat = rain.splashed + random(vec3(number, 5u, 23u)).x;
    let age = fract(beat);
    let own = random(vec3(number, rain.splash + u32(beat), 41u));

    // Around a place somewhat ahead of the eye, on whatever is highest there.
    let ahead = -view.world_from_view[2].xyz;
    var there_from_here = mat4x4(vec4(1.0, 0.0, 0.0, 0.0), vec4(0.0, 1.0, 0.0, 0.0), vec4(0.0, 0.0, 1.0, 0.0), vec4(0.0, 0.0, 0.0, 1.0));
    var back = there_from_here;
    if rain.roofs[0][3][3] > 0.0 {
        there_from_here = rain.roofs[0];
        back = rain.on_roofs[0];
    }
    let middle = there_from_here * vec4(view.world_position + vec3(ahead.x, 0.0, ahead.z) * 0.4 * SPLASHES, 1.0);
    let size = vec2(length(back[0].xyz), length(back[2].xyz));
    let around = middle.xz * size;
    let spot = (around + (fract(own.xy - around / SPLASHES + 0.5) - 0.5) * SPLASHES) / size;
    var floor_at = (back * vec4(spot.x, middle.y, spot.y, 1.0)).xyz;
    let up = highest_roof(floor_at);
    // Beside all of them is the sea or its shore. How high exactly, only the picture knows.
    let outside = up <= -900.0;
    floor_at.y = select(floor_at.y + up, rain.sea, outside);
    // Which is higher is asked as the roof lies, for the low side of a deck that leans can be lower than an eye below it.
    let above = view.world_position - floor_at;
    if select((there_from_here * vec4(above, 0.0)).y, above.y, outside) < 0.0 {
        // From below only the ceiling can be seen there.
        return out;
    }
    var clip = view.unjittered_clip_from_world * vec4(floor_at, 1.0);
    if clip.w < 0.4 || any(abs(clip.xy) > vec2(clip.w)) {
        return out;
    }
    // Heights are rough. What the picture shows there says exactly where the floor is, or that something stands before it.
    let there = clip.xy / clip.w;
    let code = depth_at(vec2<i32>((there * vec2(0.5, -0.5) + 0.5) * view.viewport.zw));
    let seen = view.world_from_clip * vec4(there, max(code, 1e-7), 1.0);
    let place = seen.xyz / seen.w;
    let off = select(vec2(0.2, 1.0), vec2(2.5, 30.0), outside);
    if code <= 0.0 || abs(place.y - floor_at.y) > off.x || distance(place, floor_at) > off.y || kept_dry(place + vec3(0.0, 0.3, 0.0), rain.falls[FLOCKS / 2u].xyz) {
        return out;
    }
    if outside && highest_roof(place) > -900.0 {
        // The side of a ship stands before that piece of sea.
        return out;
    }
    floor_at = place;
    let away = distance(place, view.world_position);
    let kind = random(vec3(number, rain.splash + u32(beat), 67u));
    let tall = (0.022 + 0.055 * kind.x * kind.x) * (0.6 + 0.4 * rain.drop_size / 0.0024);
    // Pixels in a metre there.
    let metre = 0.5 * view.clip_from_view[1][1] * view.viewport.w * rain.finer.y / clip.w;
    let shown = (1.0 - smoothstep(0.65 * SPLASHES, 0.9 * SPLASHES, away)) * smoothstep(0.5, 1.2, away) * smoothstep(1.0, 4.0, tall * metre);
    if shown <= 0.0 {
        return out;
    }
    let side = f32((corner & 1u) * 2u) - 1.0;
    let top = select(-0.15, 1.1, corner >= 2u);
    // A little towards the eye, or the floor would cut its foot off.
    let near = floor_at + (view.world_position - floor_at) / away * 0.02;
    out.position = view.unjittered_clip_from_world * vec4(near + view.world_from_view[0].xyz * side * tall + vec3(0.0, top * tall, 0.0), 1.0);
    out.at = vec2(side, top);
    out.shake = steady(vec2(0.0));
    let ray = normalize(place - view.world_position);
    // Part of what a droplet shows is the dark floor below it.
    out.color = vec4(as_seen(0.7 * light(normalize(vec3(ray.x, 0.6, ray.z)), 5.0, reaches(place + vec3(0.0, 0.1, 0.0))) + lamplight(place, ray)), shown * mix(0.2, 0.75, kind.y * kind.y));
    // Few throw droplets that can be seen.
    out.state = vec4(age, own.z, 1.0 / (tall * metre), smoothstep(0.35, 1.0, kind.z));
    return out;
}

/// A small crown that opens, and a few droplets that fly out of it and fall.
@fragment
fn rain_splashes(in: Splash) -> @location(0) vec4<f32> {
    let age = in.state.x;
    let pixel = in.state.z;
    var amount = 0.0;
    for (var i = 0; i < 6; i++) {
        let own = fract(in.state.y * vec2(7.13, 13.7) * (f32(i) + 1.3));
        let aside = ((f32(i) + own.x) / 3.0 - 1.0) * 1.1;
        let up = (0.45 + 0.55 * own.y) * (1.0 - 0.4 * abs(aside));
        // Each lands in its own time, or they would end up in a row.
        let flown = age * (1.0 + 0.9 * own.x);
        let drop = vec2(aside * flown, up * 4.0 * flown * (1.0 - flown));
        let real = 0.03 + 0.06 * own.x * own.y;
        let shown = max(real, 0.8 * pixel);
        // Smaller than a pixel, it only brightens it.
        amount += step(flown, 1.0) * real * real / (shown * shown) * (1.0 - smoothstep(0.4, 1.0, distance(in.at, drop) / shown));
    }
    amount *= in.state.w;
    let open = 0.12 + 0.5 * age;
    let rim = 0.35 * sqrt(age) * (1.0 - age);
    let wall = 1.0 - smoothstep(0.0, 0.12 + pixel, abs(abs(in.at.x) - open * (0.6 + in.at.y)));
    amount += 0.5 * wall * step(0.0, in.at.y) * (1.0 - smoothstep(rim, rim + 0.15, in.at.y)) * (1.0 - age);
    let whole = saturate(amount) * smoothstep(0.0, 0.08, age) * (1.0 - smoothstep(0.75, 1.0, age));
    return vec4(in.color.rgb, in.color.a * whole * uncovered(in.position.xy, in.position.z, in.shake));
}

fn smooth_noise(at: vec2<f32>, seed: u32) -> f32 {
    let cell = floor(at);
    let part = smoothstep(vec2(0.0), vec2(1.0), at - cell);
    let a = vec2<u32>(vec2<i32>(cell)) & vec2(REPEAT);
    let b = (a + 1u) & vec2(REPEAT);
    let low = mix(random(vec3(a, seed)).x, random(vec3(b.x, a.y, seed)).x, part.x);
    let high = mix(random(vec3(a.x, b.y, seed)).x, random(vec3(b, seed)).x, part.x);
    return mix(low, high, part.y);
}

/// How thick far rain is in this direction, 1 on average. It changes slowly and little: single showers would hang in the
/// sky like curtains.
fn thickness(ray: vec3<f32>) -> f32 {
    // Along the way it falls, rain stays equally thick.
    let there = ray * rain.showers.z;
    let foot = rain.showers.xy + (there.xz + rain.lean * there.y) / rain.showers.w;
    return 1.0 + rain.uneven * (2.0 * smooth_noise(foot, 3u) - 1.0);
}

/// To a place that far off, seen by a steady camera.
fn towards(still: vec2<f32>) -> vec3<f32> {
    let far = view.world_from_clip * vec4(still, 0.001, 1.0);
    return far.xyz / far.w - view.world_position;
}

/// The light of far rain in every direction, and how thick it is. All of it is soft, so a small picture of it is enough.
@fragment
fn rain_far(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let ray = normalize(towards(steady(in_clip(in.uv))));
    return vec4(light(ray, 2.5, vec2(1.0)), thickness(ray));
}

/// All drops too far away to see one by one, in one direction.
struct Veil {
    light: vec3<f32>,
    /// How much light a metre of them takes away.
    dense: f32,
    /// Metres that a depth of 1 stands for, and how far there is rain at all.
    far: f32,
    most: f32,
}

fn veil_at(uv: vec2<f32>) -> Veil {
    let rain_there = textureSampleLevel(far_rain, sky_sampler, uv, 0.0);
    let spot = in_clip(uv);
    // As the camera sees it, one metre ahead.
    let there = vec3(spot / vec2(view.clip_from_view[0][0], view.clip_from_view[1][1]), -1.0);
    let long = length(there);
    let rise = dot(vec3(view.world_from_view[0].y, view.world_from_view[1].y, view.world_from_view[2].y), there) / long;
    // Clouds hang at 900 m.
    let most = min(900.0 / max(rise, 0.01), 20000.0);
    // Metres that a depth of 1 stands for in this direction.
    let far = view.clip_from_view[3][2] * long;
    return Veil(rain_there.rgb, rain.density * rain_there.a, far, most);
}

/// The part of the light that they take away before things at these depths. They begin where drops are streaks.
fn veiled(veil: Veil, depths: vec4<f32>) -> vec4<f32> {
    let seen = min(veil.far / max(depths, vec4(1e-9)), vec4(veil.most));
    return 1.0 - exp(-veil.dense * max(seen - 12.0, vec4(0.0)));
}

/// Their light, and how much of it is before what else there is at `uv`. `own` is the depth of the pixel that it is in, and
/// `nearest` and `farthest` are those of the nine around it.
fn veil_before(uv: vec2<f32>, own: f32, nearest: f32, farthest: f32) -> vec4<f32> {
    let there = veil_at(uv);
    var veil = 0.0;
    if nearest - farthest <= 0.03 * nearest {
        // No edge here, as nearly everywhere.
        veil = veiled(there, vec4(own)).x;
    } else {
        let place = shown_at(steady(in_clip(uv)));
        let middle = vec2<i32>(floor(place));
        for (var i = 0; i < 9; i++) {
            let at = middle + vec2(i % 3 - 1, i / 3 - 1);
            veil += counts(at, place) * veiled(there, vec4(depth_at(at))).x;
        }
    }
    return vec4(there.light, veil);
}

/// In pixels of the depth.
fn shown_at(still: vec2<f32>) -> vec2<f32> {
    return (still * vec2(0.5, -0.5) + 0.5) * view.viewport.zw;
}

/// Blended over the picture. Where that is joined out of smaller ones, `join.wesl` does it, sample by sample.
@fragment
fn rain_veil(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let middle = vec2<i32>(floor(shown_at(steady(in_clip(in.uv)))));
    var nearest = 0.0;
    var farthest = 1.0;
    for (var i = 0; i < 9; i++) {
        let code = depth_at(middle + vec2(i % 3 - 1, i / 3 - 1));
        nearest = max(nearest, code);
        farthest = min(farthest, code);
    }
    let there = veil_before(in.uv, depth_at(middle), nearest, farthest);
    return vec4(as_seen(there.rgb), there.a);
}
