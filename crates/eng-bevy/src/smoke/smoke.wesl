// See mod.rs and draw.rs. Every puff is a card that shows a stored picture, lit from six sides.
import super::flashes::Flashes;
import super::super::cinema::air::{Air, light_left, sunlit};
import super::super::cinema::clouds::cloud_light;
import super::super::indoors::walls::{in_this_room, light_in_room};
import super::super::cinema::fog::{CELLS, TILES, from_box};
import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;
import bevy_render::{maths::quat_rotate, view::View};

const PI = 3.14159265;

struct Smoke {
    air: Air,
    rotation: vec4<f32>,
    to_sun: vec3<f32>,
    nits: f32,
    sun: vec3<f32>,
    clouds: u32,
    flashes: Flashes,
    /// Those in the sky, see `cloud_light`.
    above: vec3<f32>,
    /// See `walls.wesl`.
    walls: mat4x4<f32>,
}

struct Puff {
    place: vec3<f32>,
    radius: f32,
    along: vec3<f32>,
    turn: f32,
    color: vec3<f32>,
    thick: f32,
    step: f32,
    last: f32,
    mirror: f32,
    fire: f32,
    cloud: u32,
    shade: u32,
    /// The room it came out in. -1 is outdoors.
    room: f32,
}

/// A soft ball that keeps light off: a puff, or a whole cloud with its puffs from `first` on.
struct Shade {
    place: vec3<f32>,
    radius: f32,
    thick: f32,
    first: u32,
    count: u32,
}

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var<uniform> terms: Smoke;
@group(0) @binding(2) var depth: texture_depth_2d;
@group(0) @binding(3) var<storage, read> puffs: array<Puff>;
@group(0) @binding(4) var sky: texture_cube<f32>;
@group(0) @binding(5) var sky_sampler: sampler;
/// Light from the right, from above and from in front, and how much is covered.
@group(0) @binding(6) var ahead: texture_2d_array<f32>;
/// Light from the left, from below and from behind, and how hot it glows.
@group(0) @binding(7) var behind: texture_2d_array<f32>;
@group(0) @binding(8) var step_sampler: sampler;
@group(0) @binding(9) var<storage, read> clouds: array<Shade>;
@group(0) @binding(10) var<storage, read> shades: array<Shade>;
/// Fog, see `fog.rs`. A single dot without any.
@group(0) @binding(11) var box: texture_2d<f32>;
/// See `walls.wesl`. A single dot without any.
@group(0) @binding(12) var rooms: texture_3d<f32>;
/// What `puff` drew.
@group(0) @binding(13) var small: texture_2d<f32>;

struct Card {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    /// The way to the sun, as the stored picture has right, up and front.
    @location(1) @interpolate(flat) to_sun: vec3<f32>,
    /// Sunlight that gets here through all the other smoke, over pi, and the same share for the light of the sky.
    @location(2) sun: vec4<f32>,
    /// The way to the flashes, as long as they are on one side, and their light over pi.
    @location(3) to_flash: vec3<f32>,
    @location(4) flash: vec3<f32>,
    @location(5) @interpolate(flat) up: vec3<f32>,
    /// Toward the sun, but level.
    @location(6) @interpolate(flat) level: vec3<f32>,
    /// The color of the haze in front, and how much light it leaves.
    @location(7) @interpolate(flat) haze: vec4<f32>,
    @location(8) @interpolate(flat) which: u32,
    /// The light of the sky: on average, how much more comes from above, and from the side of the sun.
    @location(9) @interpolate(flat) sky: vec3<f32>,
    @location(10) @interpolate(flat) sky_up: vec3<f32>,
    @location(11) @interpolate(flat) sky_level: vec3<f32>,
    /// The light of the fog in front, and how much it takes away.
    @location(12) fog: vec4<f32>,
    /// From the eye to here.
    @location(13) away: vec3<f32>,
}

fn sky_light(way: vec3<f32>, blur: f32) -> vec3<f32> {
    let turned = quat_rotate(terms.rotation, normalize(way));
    // Cubemaps are left-handed.
    return textureSampleLevel(sky, sky_sampler, turned * vec3(1.0, 1.0, -1.0), blur).rgb * terms.nits * view.exposure;
}

/// The light that a puff gets from around `way`: that of its room, or of the sky.
fn light_from(way: vec3<f32>, puff: Puff) -> vec3<f32> {
    if puff.room >= 0.0 && textureDimensions(rooms).x >= 3u {
        return light_in_room(rooms, sky_sampler, terms.walls, puff.place, puff.room, normalize(way)) * view.exposure;
    }
    return sky_light(way, 5.0);
}

fn horizon(away: vec3<f32>) -> vec3<f32> {
    let ahead = normalize(vec3(away.x, 0.0, away.z) + vec3(1e-4, 0.0, 0.0));
    return sky_light(vec3(ahead.x, 0.035, ahead.z), 1.0) * terms.air.tint;
}

/// How much one soft ball keeps off on the way from `place` to the sun, and up to the sky.
fn one_over(place: vec3<f32>, other: Shade) -> vec2<f32> {
    let way = other.place - place;
    let far = dot(way, way);
    let wide = 0.2 * other.radius * other.radius;
    let on = vec2(dot(way, terms.to_sun), way.y);
    let beside = max(vec2(far) - on * on, vec2(0.0));
    return other.thick * exp(-beside / wide) * smoothstep(vec2(0.0), vec2(other.radius), on);
}

/// How much smoke light goes through from `place` to the sun, and up to the sky.
fn smoke_over(place: vec3<f32>, puff: Puff) -> vec2<f32> {
    var sum = vec2(0.0);
    for (var i = 0u; i < terms.clouds; i++) {
        sum += select(one_over(place, clouds[i]), vec2(0.0), i == puff.cloud);
    }
    let own = clouds[puff.cloud];
    let count = select(0u, own.count, terms.clouds > 0u);
    for (var i = own.first; i < own.first + count; i++) {
        sum += select(one_over(place, shades[i]), vec2(0.0), i == puff.shade);
    }
    return sum;
}

/// The same between `place` and a thing that shines, which is `away` metres off to `toward`.
fn one_between(place: vec3<f32>, toward: vec3<f32>, away: f32, other: Shade) -> f32 {
    let way = other.place - place;
    let on = dot(way, toward);
    let beside = max(dot(way, way) - on * on, 0.0);
    let part = exp(-beside / (0.2 * other.radius * other.radius));
    return other.thick * part * smoothstep(0.0, other.radius, on) * (1.0 - smoothstep(away, away + other.radius, on));
}

fn smoke_between(place: vec3<f32>, toward: vec3<f32>, away: f32, puff: Puff) -> f32 {
    var sum = 0.0;
    for (var i = 0u; i < terms.clouds; i++) {
        sum += select(one_between(place, toward, away, clouds[i]), 0.0, i == puff.cloud);
    }
    let own = clouds[puff.cloud];
    let count = select(0u, own.count, terms.clouds > 0u);
    for (var i = own.first; i < own.first + count; i++) {
        sum += select(one_between(place, toward, away, shades[i]), 0.0, i == puff.shade);
    }
    return sum;
}

@vertex
fn card(@builtin(vertex_index) corner: u32, @builtin(instance_index) which: u32) -> Card {
    let puff = puffs[which];
    let at = vec2(f32(corner % 5u), f32(corner / 5u)) * 0.5 - 1.0;
    let to_eye = view.world_position - puff.place;
    let front = normalize(to_eye + vec3(0.0, 1e-4, 0.0));
    let camera_up = view.world_from_view[1].xyz;
    var right = normalize(cross(camera_up, front) + 1e-4 * view.world_from_view[0].xyz);
    var up = cross(front, right);
    var half = vec2(puff.radius);
    let along = puff.along - front * dot(puff.along, front);
    if dot(puff.along, puff.along) > 0.0 {
        // Seen from its end it is as wide as long.
        let long = length(along);
        right = normalize(along + 1e-3 * right);
        up = cross(front, right);
        half.x *= max(long, 0.45);
    } else {
        let turned = vec2(cos(puff.turn), sin(puff.turn));
        right = right * turned.x + up * turned.y;
        up = cross(front, right);
    }
    // Which of the two stays upright doesn't matter: only a fire has a right end.
    up *= puff.mirror;
    let place = puff.place + right * at.x * half.x + up * at.y * half.y;

    var out: Card;
    out.clip = view.clip_from_world * vec4(place, 1.0);
    out.uv = vec2(at.x, -at.y) * 0.5 + 0.5;
    out.which = which;
    out.away = place - view.world_position;
    let as_seen = transpose(mat3x3(right, up, front));
    out.to_sun = as_seen * terms.to_sun;
    out.up = as_seen * vec3(0.0, 1.0, 0.0);
    let sideways = normalize(vec3(terms.to_sun.x, 0.0, terms.to_sun.z) + vec3(1e-4, 0.0, 0.0));
    out.level = as_seen * sideways;

    // Halfway to the edge: beyond, there is hardly anything.
    let inside = mix(puff.place, place, 0.6);
    let over = smoke_over(inside, puff);
    // Light goes on through white smoke long after it has lost its way.
    // Of a room it is only known how much light there is in all, the sun's included.
    let sun = select(terms.sun * cloud_light(puff.place, terms.to_sun, terms.above), vec3(0.0), puff.room >= 0.0);
    out.sun = vec4(sun * view.exposure / (PI * (1.0 + 5.0 * over.x)), 1.0 / (1.0 + 1.0 * over.y));

    var sum = vec3(0.0);
    var sides = vec3(0.0);
    for (var i = 0u; i < terms.flashes.count; i++) {
        let flash = terms.flashes.list[i];
        let way = flash.place - inside;
        let far = dot(way, way) + flash.size * flash.size;
        let between = smoke_between(inside, way / sqrt(far), sqrt(far), puff);
        // Of a gun most is lost in the smoke right around the fire.
        let light = flash.candelas * (select(0.3, 1.0, flash.spare == 1.0) / (far * (1.0 + 5.0 * between)));
        sum += light;
        sides += light.r * way / sqrt(far);
    }
    out.flash = sum * view.exposure / PI;
    out.to_flash = as_seen * (sides / max(sum.r, 1e-6));

    let above = light_from(vec3(0.0, 1.0, 0.0), puff);
    let below = light_from(vec3(0.0, -1.0, 0.0), puff);
    let sunward = light_from(sideways + vec3(0.0, 0.3, 0.0), puff);
    let leeward = light_from(-sideways + vec3(0.0, 0.3, 0.0), puff);
    out.sky = 0.2 * (above + below) + 0.3 * (sunward + leeward);
    // Below a cloud it is darker than the sea alone would make it: the cloud itself shades the sea there.
    out.sky_up = 0.8 * (above - below) + 0.25 * out.sky;
    out.sky_level = 0.5 * (sunward - leeward);

    let away = -to_eye;
    let left = select(1.0, light_left(terms.air, away), terms.air.density > 0.0);
    let sunny = cloud_light(view.world_position + 0.5 * away, terms.to_sun, terms.above);
    out.haze = vec4(horizon(away) + sunlit(terms.air, -front) * sunny * view.exposure * left, left);
    if all(textureDimensions(box) == CELLS.xy * TILES) && out.clip.w > 0.0 {
        out.fog = from_box(box, sky_sampler, out.clip.xy / out.clip.w * vec2(0.5, -0.5) + 0.5, out.clip.w);
    }
    return out;
}

/// The pixel of the scene that one of the small picture stands for. Every other one takes the other corner, so that a thin
/// thing isn't lost to all of them.
fn stands_for(pixel: vec2<i32>) -> vec2<i32> {
    return min(pixel * 2 + ((pixel.x + pixel.y) & 1), vec2<i32>(textureDimensions(depth)) - 1);
}

/// Metres ahead of the eye.
fn far_at(pixel: vec2<i32>) -> f32 {
    return view.clip_from_view[3][2] / max(textureLoad(depth, pixel, 0), 1e-7);
}

struct Step {
    ahead: vec4<f32>,
    behind: vec4<f32>,
}

fn step_at(uv: vec2<f32>, puff: Puff) -> Step {
    let slope_x = dpdx(uv);
    let slope_y = dpdy(uv);
    let first = i32(floor(puff.step));
    let next = min(first + 1, i32(puff.last));
    let part = fract(puff.step);
    return Step(
        mix(textureSampleGrad(ahead, step_sampler, uv, first, slope_x, slope_y), textureSampleGrad(ahead, step_sampler, uv, next, slope_x, slope_y), part),
        mix(textureSampleGrad(behind, step_sampler, uv, first, slope_x, slope_y), textureSampleGrad(behind, step_sampler, uv, next, slope_x, slope_y), part),
    );
}

/// How much of the light from `way` the puff sends to the eye.
fn from_way(way: vec3<f32>, plus: vec3<f32>, minus: vec3<f32>) -> f32 {
    return dot(way * way, select(minus, plus, way > vec3(0.0)));
}

@fragment
fn puff(in: Card) -> @location(0) vec4<f32> {
    let puff = puffs[in.which];
    let stored = step_at(in.uv, puff);
    let cover = stored.ahead.a;
    // How deep the puff is here, and which part of that is between the eye and what is solid.
    let from_middle = in.uv * 2.0 - 1.0;
    let half = 0.6 * puff.radius * sqrt(max(1.0 - dot(from_middle, from_middle), 0.04));
    let middle = 1.0 / in.clip.w;
    let solid = far_at(stands_for(vec2<i32>(in.clip.xy)));
    let nearest = max(middle - half, 0.3);
    let farthest = min(middle + half, solid);
    var shown = clamp((farthest - nearest) / (2.0 * half), 0.0, 1.0);
    if shown > 0.0 {
        // A puff beside a wall would reach through it, and wind doesn't know of walls either.
        let ray = in.away / middle;
        let near = view.world_position + ray * mix(nearest, farthest, 0.25);
        let far = view.world_position + ray * mix(nearest, farthest, 0.75);
        shown *= 0.5
            * (in_this_room(rooms, terms.walls, near, puff.room) + in_this_room(rooms, terms.walls, far, puff.room));
    }
    // Stored as the root of the depth, times what makes 1 of an 8, and light as a share of 1.25.
    let recorded = puff.last < 64.0;
    let depth_here = select(cover, 8.0 * cover * cover, recorded);
    let thick = puff.thick * depth_here * shown * smoothstep(0.2, 1.2, middle);
    let covered = 1.0 - exp(-thick);
    var plus = 1.25 * stored.ahead.rgb / max(cover, 0.02);
    let minus = 1.25 * stored.behind.rgb / max(cover, 0.02);
    // Light from in front was recorded without creases. Where little gets in from the sides is one.
    let open = clamp(0.45 * (plus.x + plus.y + minus.x + minus.y), 0.4, 1.0);
    plus.z *= open * open;
    let all = dot(plus + minus, vec3(1.0 / 6.0));
    let turned = (plus - minus) / 6.0;
    var light = in.sun.rgb * from_way(in.to_sun, plus, minus);
    let sky = in.sky * all + in.sky_up * dot(turned, in.up) + in.sky_level * dot(turned, in.level);
    light += max(sky, vec3(0.0)) * in.sun.a;
    let one_side = dot(in.to_flash, in.to_flash);
    light += in.flash * (from_way(in.to_flash, plus, minus) + (1.0 - min(one_side, 1.0)) * all);
    var color = light * puff.color * covered;
    // Fire shines whether or not it covers anything.
    let hot = stored.behind.a;
    color += puff.fire * view.exposure * shown * hot * hot * vec3(1.0, 0.12 + 0.4 * hot, 0.01 + 0.12 * hot * hot);
    color = color * in.haze.a + in.haze.rgb * (1.0 - in.haze.a) * covered;
    return vec4(color * (1.0 - in.fog.a) + in.fog.rgb * covered, covered);
}

/// Lays the small picture over the scene. Of the four pixels around, those count that are as far away as this one.
@fragment
fn join(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let pixel = vec2<i32>(in.position.xy);
    let place = in.position.xy * 0.5 - 0.5;
    let first = vec2<i32>(floor(place));
    let part = fract(place);
    let most = vec2<i32>(textureDimensions(small)) - 1;
    let here = far_at(pixel);
    var sum = vec4(0.0);
    var weight = 0.0;
    for (var i = 0; i < 4; i++) {
        let on = vec2(i & 1, i >> 1u);
        let texel = clamp(first + on, vec2(0), most);
        let share = mix(1.0 - part, part, vec2<f32>(on));
        let apart = abs(far_at(stands_for(texel)) - here) / here;
        let counts = (share.x * share.y + 1e-3) / (0.02 + apart);
        sum += textureLoad(small, texel, 0) * counts;
        weight += counts;
    }
    return sum / weight;
}
