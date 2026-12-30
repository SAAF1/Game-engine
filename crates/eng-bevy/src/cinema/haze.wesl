import super::air::{Air, light_left, sunlit};
import super::clouds::cloud_light;
import super::fog::{CELLS, Fog, fog_at, from_box, in_box};
import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;
import bevy_render::{maths::quat_rotate, view::View};

struct Haze {
    air: Air,
    fog: Fog,
    /// Turns a direction in the world into one in the sky.
    rotation: vec4<f32>,
    nits: f32,
    mist: f32,
    /// Where Bevy's (0, 0, 0) lies in the mist, in metres.
    mist_origin: vec3<f32>,
    low_clouds: f32,
    /// Less cover than this isn't drawn.
    least: f32,
    /// Those that throw shadows, see `cloud_light`.
    clouds: vec3<f32>,
    boxed: u32,
    drift: Drift,
    /// Toward lightning, and how strong it is now, from 0 to 1.
    flash: vec4<f32>,
}

/// See `haze.rs`.
struct Drift {
    first: vec2<f32>,
    second: vec2<f32>,
    fade: f32,
    moving: u32,
}

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var<uniform> terms: Haze;
/// Of everything drawn so far, also of shallow water, which leaves itself out of the depth that is drawn first.
@group(0) @binding(2) var depth: texture_depth_2d;
@group(0) @binding(3) var sky: texture_cube<f32>;
@group(0) @binding(4) var sky_sampler: sampler;
@group(0) @binding(5) var sharp_sky: texture_cube<f32>;
@group(0) @binding(6) var box: texture_2d<f32>;

/// As `SKY` in `lightning.rs`.
const LIT_AIR: f32 = 3.0;

/// Light of the sky 2 degrees above the horizon, in the direction one looks. Lower, the map blends into the sea.
fn horizon(away: vec3<f32>) -> vec3<f32> {
    var ahead = normalize(vec3(away.x, 0.0, away.z) + vec3(1e-4, 0.0, 0.0));
    ahead = quat_rotate(terms.rotation, normalize(vec3(ahead.x, 0.035, ahead.z)));
    // Cubemaps are left-handed. The second level is smooth enough to hide clouds.
    return textureSampleLevel(sky, sky_sampler, ahead * vec3(1.0, 1.0, -1.0), 1.0).rgb * terms.air.tint * terms.nits * view.exposure
        * (1.0 + LIT_AIR * terms.flash.w);
}

/// What the scanned sky shows in a direction once its clouds have drifted `by` heights. On a flat layer of clouds that is a
/// plain shift, small toward the horizon by itself.
fn drifted(away: vec3<f32>, by: vec2<f32>) -> vec3<f32> {
    let source = normalize(vec3(away.xz - by * max(away.y, 0.0), away.y).xzy);
    return textureSampleLevel(sharp_sky, sky_sampler, quat_rotate(terms.rotation, source) * vec3(1.0, 1.0, -1.0), 0.0).rgb;
}

/// The sky with clouds that move. The sun in it stays where the light comes from: around it everything stands still.
fn moving_sky(away: vec3<f32>) -> vec3<f32> {
    let aside = acos(clamp(dot(away, terms.air.sun), -1.0, 1.0));
    let loose = smoothstep(0.03, 0.5, aside);
    var light = drifted(away, terms.drift.first * loose);
    if terms.drift.fade > 0.0 {
        light = mix(light, drifted(away, terms.drift.second * loose), smoothstep(0.0, 1.0, terms.drift.fade));
    }
    return light * terms.nits * view.exposure;
}

fn spot(uv: vec2<f32>) -> vec2<f32> {
    return uv * vec2(2.0, -2.0) + vec2(-1.0, 1.0);
}

fn from_eye(spot: vec2<f32>, distance_code: f32) -> vec3<f32> {
    let place = view.world_from_clip * vec4(spot, distance_code, 1.0);
    return place.xyz / place.w - view.world_position;
}

fn random(at: vec2<i32>, seed: u32) -> f32 {
    var h = (u32(at.x) * 0x8da6b343u) ^ (u32(at.y) * 0xd8163841u) ^ (seed * 0xcb1ab31fu);
    h = (h ^ (h >> 15u)) * 0x2c1b3c6du;
    h = (h ^ (h >> 12u)) * 0x297a2d39u;
    h ^= h >> 15u;
    return f32(h >> 8u) / 16777216.0;
}

/// Smooth, from 0 to 1. Repeats every 256 to the side.
fn cloud(at: vec3<f32>) -> f32 {
    let cell = vec3<i32>(floor(at));
    var part = fract(at);
    part = part * part * (3.0 - 2.0 * part);
    var levels: array<f32, 2>;
    for (var up = 0; up < 2; up++) {
        let seed = u32(cell.y + up + 1024);
        let low = cell.xz & vec2(255);
        let high = (cell.xz + 1) & vec2(255);
        let near = mix(random(low, seed), random(vec2(high.x, low.y), seed), part.x);
        let far = mix(random(vec2(low.x, high.y), seed), random(high, seed), part.x);
        levels[up] = mix(near, far, part.z);
    }
    return mix(levels[0], levels[1], part.y);
}

/// Metres to the layers of mist.
const LAYERS = array(130.0, 190.0, 280.0, 410.0);

/// The share of the light that gets through the mist on the way to something `away` from the eye. It hangs in patches that
/// stay where they are in the world but for the wind, and begins some metres up, so the sea below stays clear.
fn through_mist(away: vec3<f32>) -> f32 {
    let far = length(away);
    let eye = view.world_position + terms.mist_origin;
    // Farther layers lie even lower, or even higher.
    let nearest = eye.y + away.y * (LAYERS[0] / far);
    var left = 1.0;
    if terms.mist > 0.0 && far > 0.75 * LAYERS[0] && nearest > 2.0 && nearest < 145.0 {
        for (var i = 0; i < 4; i++) {
            let reach = LAYERS[i];
            let behind = smoothstep(0.75 * reach, 1.25 * reach, far);
            let at = eye + away * (reach / far);
            let hangs = smoothstep(2.0, 16.0, at.y) * exp(-max(at.y - 16.0, 0.0) / 28.0);
            if behind * hangs > 0.01 {
                let place = at / vec3(64.0, 24.0, 64.0);
                let much = 0.65 * cloud(place) + 0.35 * cloud(place * vec3(2.0, 3.0, 2.0));
                left *= 1.0 - 0.6 * terms.mist * behind * hangs * smoothstep(0.4, 0.75, much);
            }
        }
    }
    return left;
}

/// The billows of a row of clouds, about 0.5 on average. `up` goes from 0 at the row's foot to 1 at its head.
fn billows(way: vec2<f32>, up: f32, row: f32, stretch: f32) -> f32 {
    let at = vec3(way.x * stretch + 31.0 * row, 1.6 * up + 5.0 * row, way.y * stretch + 17.0 * row);
    let mean = 0.46 * cloud(at) + 0.24 * cloud(at * vec3(2.3, 2.07, 2.3)) + 0.14 * cloud(at * vec3(5.1, 4.6, 5.1))
        + 0.1 * cloud(at * vec3(11.0, 9.9, 11.0)) + 0.06 * cloud(at * vec3(23.0, 20.7, 23.0));
    // Averaging makes them all alike: spread them again.
    return 0.5 + 1.45 * (mean - 0.5);
}

/// The low clouds end here, see [`steepness`].
const HIGHEST: f32 = 0.26;

/// The tangent of the angle above the horizon.
fn steepness(away: vec3<f32>) -> f32 {
    return away.y / max(length(away.xz), 1e-4);
}

/// Small clouds with flat feet, painted on the sky in rows that get closer and smaller toward the horizon: their color, times
/// how much of the sky they cover, and that. `low_sky` is the light of [`horizon`].
fn low_clouds(away: vec3<f32>, low_sky: vec3<f32>) -> vec4<f32> {
    const FIRST: f32 = 0.028;
    let level = length(away.xz);
    let steep = steepness(away);
    if terms.low_clouds <= 0.0 || steep < FIRST || steep > HIGHEST {
        return vec4(0.0);
    }
    let way = away.xz / level;
    // Not all at quite the same height.
    let height = steep - 0.016 * cloud(vec3(way.x * 4.0 + 40.0, 3.5, way.y * 4.0 + 40.0)) - FIRST;
    if height <= 0.0 {
        return vec4(0.0);
    }
    let row = floor(sqrt(height / FIRST));
    let size = FIRST * (2.0 * row + 1.0);
    let up = (height - FIRST * row * row) / size;
    let stretch = 2.3 / sqrt(size);
    let billow = billows(way, up, row, stretch);
    let thick = billow - mix(0.7, 0.47, terms.low_clouds) - 0.3 * pow(max(up - 0.2, 0.0), 1.5) - 0.5 * (1.0 - smoothstep(0.0, 0.14, up));
    if thick <= 0.0 {
        return vec4(0.0);
    }
    // Bright where it gets thinner toward the sun, and toward the top.
    let side = vec2(-way.y, way.x);
    let nearer = normalize(way + 0.012 * clamp(3.0 * dot(side, terms.air.sun.xz), -1.0, 1.0) * side);
    let bright = smoothstep(0.0, 1.0, 0.5 + 2.8 * (billow - billows(nearer, up + 0.12, row, stretch)) + (up - 0.3) - 0.8 * thick);
    // Only what the sun reaches takes the horizon's color. The rest is lit by the sky above. Without any sun, clouds this
    // low are grey rags, a little darker than the closed sky behind them.
    let light = dot(low_sky, vec3(0.2126, 0.7152, 0.0722));
    let sunny = any(terms.air.glow > vec3(0.0));
    let belly = light * select(vec3(0.62, 0.66, 0.72), vec3(0.56, 0.65, 0.84), sunny);
    let head = select(light * vec3(0.98, 1.0, 1.03), low_sky * vec3(2.6, 2.05, 1.5), sunny);
    let color = mix(belly, head, bright);
    let covers = 0.92 * smoothstep(0.0, 0.13, thick) * smoothstep(0.01, 0.06, steep) * (1.0 - smoothstep(0.17, HIGHEST, steep));
    return vec4(color * covers, covers);
}

/// Sunlight that the air sends on, where no cloud keeps the sun off it, on the way to something `away` from the eye.
fn sunlit_air(away: vec3<f32>, pixel: vec2<f32>) -> vec3<f32> {
    let light = sunlit(terms.air, normalize(away)) * view.exposure;
    // Thicker than anything: no clouds.
    if terms.clouds.z > 1.5 {
        return light;
    }
    let far = length(away);
    let reach = away * (min(far, 1.3 / max(terms.air.density, 1e-6)) / far);
    let chance = fract(52.9829189 * fract(dot(pixel, vec2(0.06711056, 0.00583715))));
    var sum = 0.0;
    for (var i = 0; i < 6; i++) {
        sum += cloud_light(view.world_position + reach * ((f32(i) + chance) / 6.0), terms.air.sun, terms.clouds);
    }
    return light * (sum / 6.0);
}

/// Mist over the haze behind it. `through` is what [`through_mist`] says, and `low_sky` the light of [`horizon`].
fn with_mist(haze: vec3<f32>, amount: f32, through: f32, low_sky: vec3<f32>, sunny: vec3<f32>) -> vec4<f32> {
    if through == 1.0 {
        return vec4(haze, amount);
    }
    let covered = 1.0 - (1.0 - amount) * through;
    let mist = low_sky + sunny;
    return vec4((haze * amount * through + mist * (1.0 - through)) / max(covered, 1e-6), covered);
}

fn beside_sun(away: vec3<f32>) -> bool {
    return terms.clouds.z < 1.5 && dot(away, terms.air.sun) > 0.95;
}

/// Radians from the sun that the cloud before it hides.
const VEIL: f32 = 0.12;

/// What lies over the sky: haze, low clouds, and a veil before the sun. Less than none where there is nothing.
fn over_sky(in: FullscreenVertexOutput) -> vec4<f32> {
    // The sky has its haze already. Only its lowest part runs into the color of the farthest sea, so no line parts them.
    let away = normalize(from_eye(spot(in.uv), 0.001));
    // As far down as up: below the horizon, looking into a wave's trough, there is no bright sky to blend into.
    let low = away.y / terms.air.band;
    let covered = exp(-low * low) * (1.0 - light_left(terms.air, vec3(20000.0, 0.0, 0.0)));
    let through = through_mist(away * 20000.0);
    // Most of the sky: nothing to blend.
    if covered < terms.least && through == 1.0 && !beside_sun(away) && (terms.low_clouds <= 0.0 || steepness(away) > HIGHEST) {
        return vec4(0.0, 0.0, 0.0, -1.0);
    }
    let low_sky = horizon(away);
    let front = with_mist(low_sky, covered, through, low_sky, sunlit_air(away * 20000.0, in.position.xy));
    var behind = low_clouds(away, low_sky);
    // A sky keeps its sun when a shadow drifts over the eye. The cloud that throws it hangs right there. It only takes light
    // away: where the sky's own clouds hide the sun already, there is nothing to cover.
    if beside_sun(away) {
        let aside = acos(clamp(dot(away, terms.air.sun), -1.0, 1.0));
        let hidden = 1.0 - cloud_light(view.world_position, terms.air.sun, terms.clouds);
        let weights = vec3(0.2126, 0.7152, 0.0722);
        let shows = dot(moving_sky(away), weights) / max(dot(1.6 * low_sky, weights), 1e-6);
        let covers = hidden * exp(-aside * aside / (VEIL * VEIL)) * smoothstep(1.0, 2.0, shows);
        behind = mix(behind, vec4(1.6 * low_sky, 1.0), covers);
    }
    behind *= 1.0 - front.a;
    let all = front.a + behind.a;
    return vec4((front.rgb * front.a + behind.rgb) / max(all, 1e-6), all);
}

/// The light that fog sends to the eye from before what is seen here, and the share of the light from behind that it takes.
fn in_fog(in: FullscreenVertexOutput, distance_code: f32) -> vec4<f32> {
    // Cells are far larger than dots. Read a little beside, each time elsewhere, their edges don't show.
    let pixel = in.position.xy + 5.588238 * f32(view.frame_count % 64u);
    let chance = fract(52.9829189 * fract(dot(pixel, vec2(0.06711056, 0.00583715)))) - 0.5;
    let other = fract(chance * 7.0 + 0.5) - 0.5;
    let beside = in.uv + vec2(chance, other) * 0.6 / vec2<f32>(CELLS.xy);
    return from_box(box, sky_sampler, beside, view.clip_from_view[3][2] / max(distance_code, 1e-9));
}

/// Metres. Banks farther off are one with the horizon.
const FARTHEST: f32 = 12000.0;

/// The share of the light from behind that gets through the fog too far away for the box.
fn through_far_fog(in: FullscreenVertexOutput, distance_code: f32) -> f32 {
    let one = from_eye(spot(in.uv), view.clip_from_view[3][2]);
    let eye = view.world_position;
    let high = terms.fog.height - terms.fog.level - eye.y;
    // The part of the way that lies lower than fog goes.
    var start = 600.0;
    var end = min(FARTHEST, view.clip_from_view[3][2] / max(distance_code, 1e-9));
    if one.y > 0.0 {
        end = min(end, high / one.y);
    } else if high < 0.0 {
        start = max(start, high / min(one.y, -1e-6));
    }
    if end <= start {
        return 1.0;
    }
    let chance = fract(52.9829189 * fract(dot(in.position.xy, vec2(0.06711056, 0.00583715))));
    let longer = pow(end / start, 1.0 / 5.0);
    var thick = 0.0;
    var from_here = start;
    for (var i = 0; i < 5; i++) {
        let to_there = from_here * longer;
        let ahead = mix(from_here, to_there, chance);
        thick += fog_at(terms.fog, eye + one * ahead).x * (1.0 - in_box(ahead)) * (to_there - from_here);
        from_here = to_there;
    }
    return exp(-thick * length(one));
}

/// The light that a strike adds to the sky, 1 being white paper in the sun. Clouds light up from inside, mostly right before
/// it. A scanned sky doesn't say how thick they are, but their shapes are in how bright it is beside its surroundings.
fn lit_by_strike(away: vec3<f32>) -> vec3<f32> {
    let aside = acos(clamp(dot(away, terms.flash.xyz), -1.0, 1.0));
    let near = 0.4 * exp(-aside * aside / 0.03) + 0.2 * exp(-aside * aside / 0.3) + 0.03;
    let weights = vec3(0.2126, 0.7152, 0.0722);
    let way = quat_rotate(terms.rotation, away) * vec3(1.0, 1.0, -1.0);
    let around = dot(textureSampleLevel(sky, sky_sampler, way, 3.0).rgb, weights);
    let here = dot(textureSampleLevel(sharp_sky, sky_sampler, way, 0.0).rgb, weights);
    return vec3(0.78, 0.87, 1.0) * (near * terms.flash.w * clamp(here / max(around, 1e-9), 0.35, 1.8));
}

/// Laid over the picture: the light of haze and fog, and how much they hide.
@fragment
fn haze(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let distance_code = textureLoad(depth, vec2<i32>(in.position.xy), 0);
    var strike = vec3(0.0);
    if terms.flash.w > 0.0 && distance_code == 0.0 {
        strike = lit_by_strike(normalize(from_eye(spot(in.uv), 0.001)));
    }
    let far = by_distance(in, distance_code);
    var light = vec4(far.rgb * max(far.a, 0.0), max(far.a, 0.0));
    if terms.boxed == 1u {
        let through = through_far_fog(in, distance_code);
        if through < 1.0 {
            let away = from_eye(spot(in.uv), max(distance_code, 0.001));
            light = mix(vec4(horizon(away), 1.0), light, through);
        }
        let fog = in_fog(in, distance_code);
        return vec4(fog.rgb + (light.rgb + strike) * (1.0 - fog.a), 1.0 - (1.0 - fog.a) * (1.0 - light.a));
    }
    if far.a < 0.0 && terms.flash.w == 0.0 {
        discard;
    }
    return vec4(light.rgb + strike, light.a);
}

/// The color of the haze and how much of it there is. Less than none where nothing needs to be drawn.
fn by_distance(in: FullscreenVertexOutput, distance_code: f32) -> vec4<f32> {
    if distance_code == 0.0 {
        let over = over_sky(in);
        if terms.drift.moving == 1u {
            let sky = moving_sky(normalize(from_eye(spot(in.uv), 0.001)));
            return vec4(mix(sky, over.rgb, max(over.a, 0.0)), 1.0);
        }
        return over;
    }
    let away = from_eye(spot(in.uv), distance_code);
    let left = light_left(terms.air, away);
    let through = through_mist(away);
    if 1.0 - left < terms.least && through == 1.0 {
        return vec4(0.0, 0.0, 0.0, -1.0);
    }
    let low_sky = horizon(away);
    // The sky behind has the sunlight already, so at the far end only its own color is left.
    let sunny = sunlit_air(away, in.position.xy);
    let color = low_sky + sunny * left;
    return with_mist(color, 1.0 - left, through, low_sky, sunny);
}
