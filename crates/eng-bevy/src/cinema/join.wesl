import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;
@if(RAIN) import super::rain::{Veil, veil_at, veiled};
@if(TONES) import super::tones::glowing;

/// Builds a full-size picture out of smaller ones. Each small one is shifted by part of a pixel, so together they hold
/// more detail than any of them. `history` is the picture so far, and its alpha says how much has gone into each pixel.

struct Join {
    /// How far this picture is shifted, in its own pixels.
    jitter: vec2<f32>,
    small: vec2<f32>,
    full: vec2<f32>,
    /// 1 if there is nothing to go on from.
    fresh: f32,
    /// 1 if this pixel only gets the nearest of the small ones, to measure what all else costs.
    stretched: f32,
}

@group(1) @binding(0) var<uniform> join: Join;
@group(1) @binding(1) var picture: texture_2d<f32>;
@group(1) @binding(2) var depths: texture_depth_2d;
@group(1) @binding(3) var motions: texture_2d<f32>;
@group(1) @binding(4) var history: texture_2d<f32>;
/// The depths of the nearest and the farthest thing around each full-size pixel in the last picture.
@group(1) @binding(5) var nearest_before: texture_2d<f32>;
@group(1) @binding(6) var smooth_sampler: sampler;
@group(1) @binding(7) var depth_sampler: sampler;

struct Output {
    /// To look at. The rest is for the next picture.
    @location(0) picture: vec4<f32>,
    @location(1) history: vec4<f32>,
    @location(2) nearest: vec2<f32>,
}

/// Pictures that count as much as all before them together. More would smear what motion vectors can't follow.
const MOST: f32 = 24.0;
const MOST_MOVING: f32 = 12.0;
/// Reach of one sample, in full-size pixels.
const REACH: f32 = 0.5;
/// How fast the colors around a pixel count less with their distance in small pixels, where the history is compared with
/// them, and where there is none.
const NEARNESS: f32 = 2.3;
/// Samples farther away than this (squared, in small pixels) say neither what may be here nor how it moves.
const BESIDE: f32 = 1.3;
/// How far the history may be from those colors, in standard deviations: where it shows the same thing, beside an edge, and
/// on restless water.
const FAR: f32 = 1.5;
const FAR_AT_EDGES: f32 = 1.0;
const FAR_ON_WATER: f32 = 1.0;
/// Pictures the history counts for beside an edge, and on restless water.
const MOST_AT_EDGES: f32 = 3.0;
const MOST_ON_WATER: f32 = 1.5;

/// Whether a color holds an infinity or no number at all. One such pixel would spread to its neighbors in every picture and
/// never go away. Looks at the bits, because Metal's fast maths may leave out any other test.
fn broken(color: vec4<f32>) -> bool {
    return any((bitcast<vec4<u32>>(color) & vec4(0x7f800000u)) == vec4(0x7f800000u));
}

// Bright pixels count less, or a single glint would flicker for many pictures.
fn dim(color: vec3<f32>) -> vec3<f32> { return color / (1.0 + max(color.r, max(color.g, color.b))); }
fn undim(color: vec3<f32>) -> vec3<f32> { return color / max(1.0 - max(color.r, max(color.g, color.b)), 1e-3); }

fn to_tones(c: vec3<f32>) -> vec3<f32> {
    return vec3(0.25 * c.r + 0.5 * c.g + 0.25 * c.b, 0.5 * c.r - 0.5 * c.b, -0.25 * c.r + 0.5 * c.g - 0.25 * c.b);
}
fn from_tones(c: vec3<f32>) -> vec3<f32> { return vec3(c.x + c.y - c.z, c.x + c.z, c.x - c.y - c.z); }

/// Sharper than a plain linear lookup, which would blur the history a little more each time.
fn before(uv: vec2<f32>) -> vec4<f32> {
    let at = uv * join.full;
    let middle = floor(at - 0.5) + 0.5;
    let f = at - middle;
    let w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
    let w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
    let w2 = f * (0.5 + f * (2.0 - 1.5 * f));
    let w3 = f * f * (-0.5 + 0.5 * f);
    let w12 = w1 + w2;
    let p0 = (middle - 1.0) / join.full;
    let p3 = (middle + 2.0) / join.full;
    let p12 = (middle + w2 / w12) / join.full;
    var sum = textureSampleLevel(history, smooth_sampler, vec2(p12.x, p0.y), 0.0) * w12.x * w0.y;
    sum += textureSampleLevel(history, smooth_sampler, vec2(p0.x, p12.y), 0.0) * w0.x * w12.y;
    sum += textureSampleLevel(history, smooth_sampler, p12, 0.0) * w12.x * w12.y;
    sum += textureSampleLevel(history, smooth_sampler, vec2(p3.x, p12.y), 0.0) * w3.x * w12.y;
    sum += textureSampleLevel(history, smooth_sampler, vec2(p12.x, p3.y), 0.0) * w12.x * w3.y;
    let all = w12.x * w0.y + w0.x * w12.y + w12.x * w12.y + w3.x * w12.y + w12.x * w3.y;
    return max(sum / all, vec4(0.0));
}

fn nearest_then(at: vec2<f32>) -> vec2<f32> {
    return textureLoad(nearest_before, clamp(vec2<i32>(at), vec2(0), vec2<i32>(join.full) - 1), 0).xy;
}

fn same_place(a: f32, b: f32) -> bool {
    return abs(a - b) <= 0.04 * max(a, b) + 1e-7;
}

/// The rain far off in this direction. It goes over each sample as far away as that is. Laid over the finished picture it
/// would cut ropes out of the sky along the edges of the small pixels, because only this picture's depths are known.
@if(RAIN) var<private> veil: Veil;

/// Evenly spread from 0 to 1, and different in neighbors.
fn random_at(place: vec2<f32>) -> f32 {
    return fract(52.9829189 * fract(dot(place, vec2(0.06711056, 0.00583715))));
}

/// A picture with its tones is stored in few bits. Noise as large as one step of them keeps slow changes from turning into
/// bands.
fn ready_to_store(color: vec3<f32>, place: vec2<f32>) -> vec4<f32> {
    let seen = max(sqrt(max(color, vec3(0.0))) + (random_at(place) - 0.5) / 255.0, vec3(0.0));
    return vec4(seen * seen, 1.0);
}

/// The light, or its tones if nothing works them out later.
fn shown(light: vec3<f32>, then: vec2<f32>, place: vec2<f32>) -> vec4<f32> {
@if(TONES)
    return ready_to_store(glowing(light, then), place);
@else
    return vec4(light, 1.0);
}

/// What the samples around a pixel add up to.
struct Around {
    sum: vec3<f32>,
    total: f32,
    mean: vec3<f32>,
    counted: f32,
    squares: vec3<f32>,
    /// What of `total` and `counted` shows the background, and what the solid things among the samples add up to.
    through: vec2<f32>,
    solid: vec3<f32>,
    solids: f32,
    /// Depth, place and alpha of the nearest thing. The first sample is always near enough to count.
    nearest: f32,
    nearest_at: vec2<i32>,
    nearest_alpha: f32,
    /// Alpha of the sample beside this pixel, and how much of it is behind far rain.
    own_alpha: f32,
    rained: f32,
    farthest: f32,
}

/// `behind` is how much of it is behind far rain. Returns the sample's alpha.
fn add(
    around: ptr<function, Around>,
    at: vec2<i32>,
    depth: f32,
    behind: f32,
    weights: vec2<f32>,
    nears: vec2<f32>,
    far: f32,
) -> f32 {
    let texel = clamp(at, vec2(0), vec2<i32>(join.small) - 1);
    let sample = textureLoad(picture, texel, 0);
    // Its depth still counts.
    let sound = select(1.0, 0.0, broken(sample));
    var light = select(sample.rgb, vec3(0.0), sound == 0.0);
    @if(RAIN) light = mix(light, veil.light, behind);
    let color = to_tones(dim(light));
    let weight = sound * weights.x * weights.y;
    // A widened rope only covers part of its sample, see `thin.wesl`.
    let covers = saturate(sample.a);
    (*around).sum += color * weight * covers;
    (*around).through.x += weight * (1.0 - covers);
    (*around).total += weight;
    // A thin dark rope whose color counts here but whose motion doesn't leaves a shadow beside it.
    let beside = far <= BESIDE;
    let near = select(0.0, sound * nears.x * nears.y, beside);
    (*around).mean += color * near * covers;
    (*around).squares += color * color * near * covers;
    (*around).through.y += near * (1.0 - covers);
    if sample.a > 0.99 {
        let there = sound * nears.x * nears.y;
        (*around).solid += color * there;
        (*around).solids += there;
    }
    (*around).counted += near;
    if depth > (*around).nearest && beside {
        (*around).nearest = depth;
        (*around).nearest_at = texel;
        (*around).nearest_alpha = sample.a;
    }
    return sample.a;
}

/// The four samples around it, depths and colors.
@if(!WIDE) fn look_around(at: vec2<f32>, middle: vec2<f32>) -> Around {
    let scale = join.full / join.small;
    // The first of them, and which one is beside this pixel.
    let past = step(middle + 0.5 + join.jitter, at);
    let first = middle - 1.0 + past;
    let own = 1.0 - past;
    let aside = first + 0.5 + join.jitter - at;
    let aside_x = vec2(aside.x, aside.x + 1.0);
    let aside_y = vec2(aside.y, aside.y + 1.0);
    let far_x = aside_x * aside_x;
    let far_y = aside_y * aside_y;
    let within = scale * scale / (2.0 * REACH * REACH);
    let weights_x = exp(-far_x * within.x);
    let weights_y = exp(-far_y * within.y);
    let nears_x = exp(-far_x * NEARNESS);
    let nears_y = exp(-far_y * NEARNESS);
    let found = textureGather(depths, depth_sampler, (first + 1.0) / join.small).wzxy;
    var rain = vec4(0.0);
    @if(RAIN) rain = veiled(veil, found);

    var around: Around;
    around.nearest = -1.0;
    around.farthest = min(min(found.x, found.y), min(found.z, found.w));
    around.rained = max(max(rain.x, rain.y), max(rain.z, rain.w));
    let start = vec2<i32>(first);
    let beside = i32(own.x + 2.0 * own.y);
    for (var i = 0; i < 4; i++) {
        let x = i & 1;
        let y = i >> 1u;
        let alpha = add(&around, start + vec2(x, y), found[i], rain[i],
            vec2(weights_x[x], weights_y[y]), vec2(nears_x[x], nears_y[y]), far_x[x] + far_y[y]);
        if i == beside {
            around.own_alpha = alpha;
        }
    }
    return around;
}

/// Nine depths and six colors. Costs more and breaks up a few more ropes, so it is only here to measure against.
@if(WIDE) fn look_around(at: vec2<f32>, middle: vec2<f32>) -> Around {
    let scale = join.full / join.small;
    // How much each sample counts is the product of two numbers, one for its column and one for its row.
    let aside_x = middle.x + vec3(-0.5, 0.5, 1.5) + join.jitter.x - at.x;
    let aside_y = middle.y + vec3(-0.5, 0.5, 1.5) + join.jitter.y - at.y;
    let far_x = aside_x * aside_x;
    let far_y = aside_y * aside_y;
    let within = scale * scale / (2.0 * REACH * REACH);
    let weights_x = exp(-far_x * within.x);
    let weights_y = exp(-far_y * within.y);
    let nears_x = exp(-far_x * NEARNESS);
    let nears_y = exp(-far_y * NEARNESS);

    // Four reads give the depths of all nine samples around it.
    let before_it = middle / join.small;
    let after_it = (middle + 1.0) / join.small;
    let a = textureGather(depths, depth_sampler, before_it);
    let b = textureGather(depths, depth_sampler, vec2(after_it.x, before_it.y));
    let c = textureGather(depths, depth_sampler, vec2(before_it.x, after_it.y));
    let d = textureGather(depths, depth_sampler, after_it);
    let lowest = min(min(a, b), min(c, d));

    // The colors of the sample itself, its four sides and the one corner on this pixel's side. The other corners are so far
    // away that they would count for nearly nothing.
    let to_right = aside_x.y <= 0.0;
    let to_below = aside_y.y <= 0.0;
    let corner_at = select(vec2(-1), vec2(1), vec2(to_right, to_below));
    let corner_weights = vec2(select(weights_x.x, weights_x.z, to_right), select(weights_y.x, weights_y.z, to_below));
    let corner_nears = vec2(select(nears_x.x, nears_x.z, to_right), select(nears_y.x, nears_y.z, to_below));
    let corner_far = select(far_x.x, far_x.z, to_right) + select(far_y.x, far_y.z, to_below);
    let corner_depth = select(select(a.w, b.z, to_right), select(c.x, d.y, to_right), to_below);

    // For the sample itself with those left, right and above, and for the two others.
    var rain_first = vec4(0.0);
    var rain_last = vec4(0.0);
    @if(RAIN) {
        rain_first = veiled(veil, vec4(a.y, a.x, b.y, a.z));
        rain_last = veiled(veil, vec4(c.y, corner_depth, 0.0, 0.0));
    }

    var around: Around;
    around.nearest = -1.0;
    around.farthest = min(min(lowest.x, lowest.y), min(lowest.z, lowest.w));
    around.rained = max(rain_first.x, rain_last.x);
    let own = vec2<i32>(middle);
    around.own_alpha = add(&around, own, a.y, rain_first.x, vec2(weights_x.y, weights_y.y), vec2(nears_x.y, nears_y.y), 0.0);
    add(&around, own + vec2(-1, 0), a.x, rain_first.y,
        vec2(weights_x.x, weights_y.y), vec2(nears_x.x, nears_y.y), far_x.x + far_y.y);
    add(&around, own + vec2(1, 0), b.y, rain_first.z,
        vec2(weights_x.z, weights_y.y), vec2(nears_x.z, nears_y.y), far_x.z + far_y.y);
    add(&around, own + vec2(0, -1), a.z, rain_first.w,
        vec2(weights_x.y, weights_y.x), vec2(nears_x.y, nears_y.x), far_x.y + far_y.x);
    add(&around, own + vec2(0, 1), c.y, rain_last.x,
        vec2(weights_x.y, weights_y.z), vec2(nears_x.y, nears_y.z), far_x.y + far_y.z);
    add(&around, own + corner_at, corner_depth, rain_last.y, corner_weights, corner_nears, corner_far);
    return around;
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> Output {
    @if(RAIN) veil = veil_at(in.uv);
    let last = vec2<i32>(join.small) - 1;
    // Where this pixel is in the small picture, and the sample next to it.
    let at = in.uv * join.small;
    let middle = floor(at - join.jitter);
    // The sample beside it, because `middle` leaves it less than half a small pixel away.
    let own_at = clamp(vec2<i32>(middle), vec2(0), last);
    var out: Output;
    if join.stretched != 0.0 {
        var light = textureLoad(picture, own_at, 0).rgb;
        @if(RAIN) light = mix(light, veil.light, veiled(veil, vec4(textureLoad(depths, own_at, 0))).x);
        out.picture = shown(light, in.uv, in.position.xy);
        return out;
    }

    var around = look_around(at, middle);
    if around.through.x + around.through.y > 0.0 {
        if around.solids <= 1e-6 {
            // Ropes side by side. What is behind them shows farther away, above, below or beside.
            for (var i = 0; i < 8 && around.solids < 2.0; i++) {
                let far = select(2, 4, i > 3) * (1 - 2 * (i & 1));
                let aside = select(vec2(0, far), vec2(far, 0), (i & 2) == 0);
                let there = textureLoad(picture, clamp(vec2<i32>(middle) + aside, vec2(0), last), 0);
                if there.a > 0.99 && !broken(there) {
                    var light = there.rgb;
                    @if(RAIN) light = mix(light, veil.light, around.rained);
                    around.solid += to_tones(dim(light));
                    around.solids += 1.0;
                }
            }
        }
        var behind = around.mean / max(around.counted - around.through.y, 1e-9);
        if around.solids > 0.0 {
            behind = around.solid / around.solids;
        }
        around.sum += behind * around.through.x;
        around.mean += behind * around.through.y;
        around.squares += behind * behind * around.through.y;
    }
    let nearest = around.nearest;
    let counted = max(around.counted, 1e-9);
    let mean = around.mean / counted;
    // Without a history this is the color.
    let soft = mean;
    let motion = textureLoad(motions, around.nearest_at, 0).rg;

    // The history only holds the same thing if it was as far away. At an edge each small picture sees now one side and now
    // the other, so there it is enough if this lies between the nearest and the farthest around it then.
    var trust = 0;
    if join.fresh == 0.0 {
        let then = nearest_then((in.uv - motion) * join.full);
        if same_place(then.x, nearest) {
            trust = 2;
        } else if nearest >= then.y * 0.96 {
            trust = 1;
        }
    }
    // Ripples run over the water on their own, and motion vectors can't follow them. Water says so with this alpha.
    let restless = around.own_alpha > 1.5 && around.nearest_alpha > 1.5;

    let from_uv = in.uv - motion;
    let inside = all(from_uv == saturate(from_uv));
    if join.fresh != 0.0 || !inside {
        out.picture = shown(undim(from_tones(soft)), in.uv, in.position.xy);
        out.history = vec4(from_tones(soft), 0.3);
        out.nearest = vec2(nearest, around.farthest);
        return out;
    }

    var old: vec4<f32>;
@if(WIDE)
    old = before(from_uv);
@if(!WIDE) {
        // On restless water it counts too little for one plain read to blur anything.
        if restless {
            old = textureSampleLevel(history, smooth_sampler, from_uv, 0.0);
        } else {
            old = before(from_uv);
        }
    }
    if broken(old) {
        trust = 0;
    }
    var so_far = select(old.a, 0.0, broken(old));
    if trust == 1 {
        so_far = min(so_far, MOST_AT_EDGES);
    } else if trust == 0 {
        so_far = min(so_far, 0.3);
    }
    if restless {
        so_far = min(so_far, MOST_ON_WATER);
    }
    let speed = length(motion * join.full);
    so_far = min(so_far, mix(MOST, MOST_MOVING, saturate(speed)));

    // The old color may not be far from the colors around it now, or it has nothing to do with them.
    let spread = sqrt(max(around.squares / counted - mean * mean, vec3(0.0)));
    var times = FAR;
    if restless {
        times = FAR_ON_WATER;
    } else if trust < 2 {
        times = select(0.0, FAR_AT_EDGES, trust == 1);
    }
    let reach = max(spread * times, vec3(0.004));
    let was = select(to_tones(old.rgb), soft, broken(old));
    let from_mean = was - mean;
    let over = abs(from_mean) / reach;
    let most = max(over.x, max(over.y, over.z));
    var held = was;
    if most > 1.0 {
        held = mean + from_mean / most;
    }
    if trust == 0 {
        held = soft;
    }

    let color = select(soft, around.sum / max(around.total, 1e-6), around.total > 1e-3);
    let share = min(around.total, 1.0);
    let both = mix(held, color, share / max(so_far + share, 1e-6));
    out.history = vec4(max(from_tones(both), vec3(0.0)), so_far + share);
    out.picture = shown(undim(out.history.rgb), from_uv, in.position.xy);
    out.nearest = vec2(nearest, around.farthest);
    return out;
}
