import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;
@if(RAIN) import super::rain::veil_before;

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

struct Output {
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

/// The depth at this pixel, and those of the nearest and the farthest thing around it, for the rain.
@if(RAIN) var<private> codes: vec3<f32>;

@fragment
fn fragment(in: FullscreenVertexOutput) -> Output {
    var out = joined(in);
    @if(RAIN) {
        // Not in the history, or it would be smeared.
        let veil = veil_before(in.uv, codes.x, codes.y, codes.z);
        out.picture = vec4(mix(out.picture.rgb, veil.rgb, veil.a), 1.0);
    }
    return out;
}

fn joined(in: FullscreenVertexOutput) -> Output {
    let last = vec2<i32>(join.small) - 1;
    // Where this pixel is in the small picture, and the sample next to it.
    let at = in.uv * join.small;
    let middle = floor(at - join.jitter);
    let scale = join.full / join.small;
    // The sample beside it, because `middle` leaves it less than half a small pixel away.
    let own_at = clamp(vec2<i32>(middle), vec2(0), last);
    var out: Output;
    if join.stretched != 0.0 {
        out.picture = vec4(textureLoad(picture, own_at, 0).rgb, 1.0);
        @if(RAIN) codes = vec3(textureLoad(depths, own_at, 0));
        return out;
    }

    // How much each sample counts is the product of two numbers, one for its column and one for its row.
    let aside_x = middle.x + vec3(-0.5, 0.5, 1.5) + join.jitter.x - at.x;
    let aside_y = middle.y + vec3(-0.5, 0.5, 1.5) + join.jitter.y - at.y;
    let far_x = aside_x * aside_x;
    let far_y = aside_y * aside_y;
    let within = scale * scale / (2.0 * REACH * REACH);
    var weights_x = exp(-far_x * within.x);
    var weights_y = exp(-far_y * within.y);
    var nears_x = exp(-far_x * NEARNESS);
    var nears_y = exp(-far_y * NEARNESS);
    var fars_x = far_x;
    var fars_y = far_y;

    var sum = vec3(0.0);
    var total = 0.0;
    var mean = vec3(0.0);
    var squares = vec3(0.0);
    var counted = 0.0;
    var nearest = -1.0;
    var nearest_at = vec2<i32>(0);
    var farthest = 1.0;
    for (var y = 0; y < 3; y++) {
        for (var x = 0; x < 3; x++) {
            let texel = clamp(vec2<i32>(middle) + vec2(x, y) - 1, vec2(0), last);
            let sample = textureLoad(picture, texel, 0);
            // Its depth still counts.
            let sound = select(1.0, 0.0, broken(sample));
            let color = to_tones(dim(select(sample.rgb, vec3(0.0), sound == 0.0)));
            let weight = sound * weights_x[x] * weights_y[y];
            sum += color * weight;
            total += weight;
            let near = sound * nears_x[x] * nears_y[y];
            mean += color * near;
            squares += color * color * near;
            counted += near;
            let depth = textureLoad(depths, texel, 0);
            @if(RAIN) codes.y = max(codes.y, depth);
            farthest = min(farthest, depth);
            if depth > nearest && fars_x[x] + fars_y[y] <= 1.0 {
                nearest = depth;
                nearest_at = texel;
            }
        }
    }
    @if(RAIN) codes = vec3(textureLoad(depths, own_at, 0), codes.y, farthest);
    // Without a history this is the color.
    counted = max(counted, 1e-9);
    mean /= counted;
    let soft = mean;
    var motion = textureLoad(motions, nearest_at, 0).rg;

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
    let restless = textureLoad(picture, own_at, 0).a > 1.5 && textureLoad(picture, nearest_at, 0).a > 1.5;

    let from_uv = in.uv - motion;
    let inside = all(from_uv == saturate(from_uv));
    if join.fresh != 0.0 || !inside {
        out.picture = vec4(undim(from_tones(soft)), 1.0);
        out.history = vec4(from_tones(soft), 0.3);
        out.nearest = vec2(nearest, farthest);
        return out;
    }

    let old = before(from_uv);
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
    let spread = sqrt(max(squares / counted - mean * mean, vec3(0.0)));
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

    let color = select(soft, sum / max(total, 1e-6), total > 1e-3);
    let share = min(total, 1.0);
    let both = mix(held, color, share / max(so_far + share, 1e-6));
    out.history = vec4(max(from_tones(both), vec3(0.0)), so_far + share);
    out.picture = vec4(undim(out.history.rgb), 1.0);
    out.nearest = vec2(nearest, farthest);
    return out;
}
