import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

/// Builds a full-size picture out of smaller ones. Each small one is shifted by part of a pixel, so together they hold
/// more detail than any of them. `history` is the picture so far, and its alpha says how much has gone into each pixel.

struct Join {
    /// How far this picture is shifted, in its own pixels.
    jitter: vec2<f32>,
    small: vec2<f32>,
    full: vec2<f32>,
    /// 1 if there is nothing to go on from.
    fresh: f32,
    spare: f32,
}

@group(0) @binding(0) var<uniform> join: Join;
@group(0) @binding(1) var picture: texture_2d<f32>;
@group(0) @binding(2) var depths: texture_depth_2d;
@group(0) @binding(3) var motions: texture_2d<f32>;
@group(0) @binding(4) var history: texture_2d<f32>;
/// The nearest thing around each full-size pixel in the last picture: its depth and its motion.
@group(0) @binding(5) var nearest_before: texture_2d<f32>;
@group(0) @binding(6) var smooth_sampler: sampler;

struct Output {
    @location(0) picture: vec4<f32>,
    @location(1) history: vec4<f32>,
    @location(2) nearest: vec4<f32>,
}

/// Pictures that count as much as all before them together. More would smear what motion vectors can't follow.
const MOST: f32 = 24.0;
const MOST_MOVING: f32 = 12.0;
/// Reach of one sample, in full-size pixels.
const REACH: f32 = 0.5;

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

fn nearest_then(at: vec2<f32>) -> vec4<f32> {
    return textureLoad(nearest_before, clamp(vec2<i32>(at), vec2(0), vec2<i32>(join.full) - 1), 0);
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> Output {
    let last = vec2<i32>(join.small) - 1;
    // Where this pixel is in the small picture, and the sample next to it.
    let at = in.uv * join.small;
    let middle = floor(at - join.jitter);
    let scale = join.full / join.small;

    var sum = vec3(0.0);
    var total = 0.0;
    var soft_sum = vec3(0.0);
    var soft_all = 0.0;
    var mean = vec3(0.0);
    var squares = vec3(0.0);
    var nearest = -1.0;
    var farthest = 2.0;
    var nearest_at = vec2<i32>(0);
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let cell = middle + vec2(f32(x), f32(y));
            let texel = clamp(vec2<i32>(cell), vec2(0), last);
            let color = to_tones(dim(textureLoad(picture, texel, 0).rgb));
            let away = (cell + 0.5 + join.jitter - at) * scale;
            let far = dot(away, away);
            let weight = exp(-far / (2.0 * REACH * REACH));
            sum += color * weight;
            total += weight;
            let soft = exp(-far / (scale.x * scale.x * 0.5));
            soft_sum += color * soft;
            soft_all += soft;
            mean += color;
            squares += color * color;
            let depth = textureLoad(depths, texel, 0);
            farthest = min(farthest, depth);
            if depth > nearest {
                nearest = depth;
                nearest_at = texel;
            }
        }
    }
    let soft = soft_sum / soft_all;
    // Something stands in front of something else here.
    let edge = f32(nearest > farthest * 1.05 + 1e-7);
    var motion = textureLoad(motions, nearest_at, 0).rg;

    // A thin rope is missing from many of the small pictures. If the last ones had something nearer here that moves to
    // this very place, it is still there.
    var thin = 0.0;
    var kept = 0.0;
    if join.fresh == 0.0 {
        for (var i = 0; i < 5; i++) {
            let aside = vec2(select(0.0, f32(i * 2 - 3) * 1.5, i == 1 || i == 2), select(0.0, f32(i * 2 - 7) * 1.5, i > 2));
            let one = nearest_then((in.uv - motion) * join.full + aside);
            if one.w <= 0.0 || one.x <= nearest * 1.02 + 1e-7 {
                continue;
            }
            let same = nearest_then((in.uv - one.yz) * join.full);
            if same.w > 0.0 && abs(same.x - one.x) < one.x * 0.05 {
                motion = same.yz;
                kept = same.x;
                thin = same.w - 0.04;
                break;
            }
        }
    }

    var out: Output;
    let from_uv = in.uv - motion;
    let inside = all(from_uv == saturate(from_uv));
    if join.fresh != 0.0 || !inside {
        out.picture = vec4(undim(from_tones(soft)), 1.0);
        out.history = vec4(from_tones(soft), 0.3);
        out.nearest = vec4(nearest, motion, edge);
        return out;
    }

    let old = before(from_uv);
    var so_far = old.a;
    let speed = length(motion * join.full);
    so_far = min(so_far, mix(MOST, MOST_MOVING, saturate(speed)));

    // The old color may not be far from the colors around it now, or it has nothing to do with them.
    mean /= 9.0;
    let spread = sqrt(max(squares / 9.0 - mean * mean, vec3(0.0)));
    // A small picture that missed the rope shows only what is behind it, so its colors say nothing about the rope.
    let reach = max(spread * select(1.25, 100.0, thin > 0.0), vec3(0.004));
    let was = to_tones(old.rgb);
    let from_mean = was - mean;
    let over = abs(from_mean) / reach;
    let most = max(over.x, max(over.y, over.z));
    var held = was;
    if most > 1.0 {
        held = mean + from_mean / most;
    }

    let color = select(soft, sum / max(total, 1e-6), total > 1e-3);
    let share = min(total, 1.0);
    let joined = mix(held, color, share / (so_far + share));
    out.history = vec4(max(from_tones(joined), vec3(0.0)), so_far + share);
    out.picture = vec4(undim(out.history.rgb), 1.0);
    out.nearest = select(vec4(nearest, motion, edge), vec4(kept, motion, thin), thin > 0.0);
    return out;
}
