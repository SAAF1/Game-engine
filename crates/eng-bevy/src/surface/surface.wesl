import super::super::drops::drops;
import super::super::smoke::flashes::lit_by_flashes;
import super::thin::{aside_of_middle, covering, flatness};
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_functions::get_world_from_local,
    pbr_fragment::pbr_input_from_standard_material,
    mesh_view_bindings::lights,
    mesh_view_bindings::view,
    pbr_lighting,
    pbr_types::PbrInput,
    pbr_functions::{alpha_discard, apply_pbr_lighting, calculate_diffuse_color, calculate_F0_dielectric, main_pass_post_lighting_processing},
};

// Filled in by `mod.rs`.
/// What lies on a surface, see assets/coats/README.md.
struct Coat {
    color: vec3<f32>,
    roughness: f32,
    /// How much it lies everywhere, at free edges, at joints and at the foot.
    there: vec4<f32>,
    /// In runs, on what looks up and what looks down, and how high the foot goes.
    also: vec4<f32>,
    metal: f32,
    hides: f32,
    levels: f32,
    patchy: f32,
    size: f32,
    soft: f32,
    amount: f32,
    /// The place of the coat it lies on, or below 0.
    lies_on: f32,
}

struct SurfaceTerms {
    wear_color: vec3<f32>,
    wear: f32,
    variation: f32,
    grime: f32,
    soak: f32,
    patina_color: vec3<f32>,
    patina: f32,
    untile: u32,
    grain: vec2<f32>,
    coat_count: u32,
    /// The lowest place of the model.
    foot: f32,
    coats: array<Coat, 4>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> terms: SurfaceTerms;
/// A number for each corner of 128 x 128 x 128 cells, see `noise.rs`.
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var block: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var block_sampler: sampler;
/// Lumps of four sizes added up, the largest 16 to an edge.
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var rough: texture_3d<f32>;

/// Turns the block, so that its repeats never line up with a floor or a wall.
const SKEWED: mat3x3<f32> = mat3x3(0.7071068, 0.4082483, 0.5773503, -0.7071068, 0.4082483, 0.5773503, 0.0, -0.8164966, 0.5773503);

/// See `wet.rs`: rain, time, the number of wet places and how wet it is everywhere. Then how far down
/// sails are wet, and dry again, and last whether to look at every place. Then each place with its radius, and how wet it is.
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var<storage, read> places: array<vec4<f32>>;

/// Many small splashes add up to this and no more: it takes one that brings enough water by itself to leave puddles. The same
/// as in `wet.rs`.
const SOAKED = 0.7;
/// Where `cells` of `wet.rs` begin in `places`, and how many there are along each side: which places reach where.
const CELLS: u32 = 82;
const COUNT = vec3<u32>(16, 4, 16);

/// How wet what happened here has left this place. `ragged` is 0 on average.
fn splashed(here: vec3<f32>, ragged: f32) -> f32 {
    let all = places[1].w > 0.0;
    var near = 0xffffffffu >> (32u - u32(places[0].z));
    if !all {
        let cell = (here - places[CELLS].xyz) * places[CELLS + 1].xyz;
        if any(cell < vec3(0.0)) || any(cell >= vec3<f32>(COUNT)) {
            return 0.0;
        }
        let part = vec3<u32>(cell);
        let i = (part.y * COUNT.z + part.z) * COUNT.x + part.x;
        let two = places[CELLS + 2 + i / 2];
        let half = vec2<u32>(select(two.xy, two.zw, (i & 1u) == 1u));
        near = half.x | (half.y << 16u);
    }
    var dry = 1.0;
    var most = 0.0;
    while near != 0u {
        let i = firstTrailingBit(near);
        near &= near - 1u;
        let place = places[2 + 2 * i];
        let off = distance(here, place.xyz) / place.w + ragged;
        if off < 1.0 {
            let amount = places[3 + 2 * i].x;
            let wet = amount * (1.0 - smoothstep(0.35, 1.0, off));
            dry *= 1.0 - wet;
            most = max(most, wet);
            // The wettest come first, so no other one can add anything.
            if amount <= SOAKED && 1.0 - dry >= max(most, SOAKED) && !all {
                break;
            }
        }
    }
    return min(1.0 - dry, max(most, SOAKED));
}

/// See `soaked.rs`: how wet each cell of a box is, 0 to 1. Its walls count as wet as what lies beside them.
@group(constants::MATERIAL_BIND_GROUP) @binding(106) var soaked_cells: texture_3d<f32>;
/// Where the way into the box begins in `places`.
const SOAKED_INTO: u32 = 596;
/// Look this far in front of a surface, metres: the cells are coarser than what is seen.
const BEFORE = 0.1;

/// How wet running water has left this spot.
fn soaked_here(here: vec3<f32>, normal: vec3<f32>) -> f32 {
    if places[CELLS].w == 0.0 {
        return 0.0;
    }
    let into = mat4x4(places[SOAKED_INTO], places[SOAKED_INTO + 1], places[SOAKED_INTO + 2], places[SOAKED_INTO + 3]);
    let at = (into * vec4(here + BEFORE * normal, 1.0)).xyz;
    if any(at <= vec3(0.0)) || any(at >= vec3(1.0)) {
        return 0.0;
    }
    return textureSampleLevel(soaked_cells, block_sampler, at, 0.0).r;
}

/// See `cinema/roofs.rs`: metres that something is up over each spot of an object, along its own axes.
@group(constants::MATERIAL_BIND_GROUP) @binding(105) var roofs: texture_2d_array<f32>;
/// Where they begin in `places`: four columns for each.
const ROOFS: i32 = 66;

/// How much of the light from straight above is kept off here, by a deck or a boat.
fn roofed(here: vec3<f32>) -> f32 {
    var most = 0.0;
    for (var i = 0; i < i32(places[1].z); i++) {
        let first = ROOFS + 4 * i;
        let at = mat4x4(places[first], places[first + 1], places[first + 2], places[first + 3]) * vec4(here, 1.0);
        if any(at.xz <= vec2(0.0)) || any(at.xz >= vec2(1.0)) {
            continue;
        }
        let side = vec2<i32>(textureDimensions(roofs));
        let spot = at.xz * vec2<f32>(side) - 0.5;
        let low = vec2<i32>(floor(spot));
        var over: vec4<f32>;
        for (var n = 0; n < 4; n++) {
            let near = clamp(low + vec2(n & 1, n >> 1u), vec2(0), side - 1);
            over[n] = textureLoad(roofs, near, i32(round(at.w)) - 1, 0).r - at.y;
        }
        // The whole sky shines, so whatever is just below something still gets light from beside it.
        let kept = smoothstep(vec4(0.05), vec4(0.4), over);
        let f = fract(spot);
        most = max(most, mix(mix(kept.x, kept.y, f.x), mix(kept.z, kept.w, f.x), f.y));
    }
    return most;
}

/// Only the light of an overcast sky comes straight down.
fn lit_from_above() -> bool {
    return lights.n_directional_lights > 0u && lights.directional_lights[0].direction_to_light.y >= 0.999;
}

/// What the light from straight above adds, exactly as Bevy worked it out.
fn from_above(pbr: PbrInput) -> vec3<f32> {
    let material = pbr.material;
    let towards = max(dot(pbr.N, pbr.V), 0.0001);
    var input: pbr_lighting::LightingInput;
    input.layers[0].NdotV = towards;
    input.layers[0].N = pbr.N;
    input.layers[0].R = reflect(-pbr.V, pbr.N);
    input.layers[0].perceptual_roughness = material.perceptual_roughness;
    input.layers[0].roughness = pbr_lighting::perceptualRoughnessToRoughness(material.perceptual_roughness);
    input.P = pbr.world_position.xyz;
    input.V = pbr.V;
    input.diffuse_color = calculate_diffuse_color(material.base_color.rgb, material.metallic, 0.0, 0.0);
    input.metallic = material.metallic;
    input.F0_dielectric = calculate_F0_dielectric(material.reflectance);
    input.F0_metallic = material.base_color.rgb;
    input.F_ab = pbr_lighting::F_AB(material.perceptual_roughness, towards);
    return view.exposure * pbr_lighting::directional_light(0u, &input, true);
}

/// How much corners darken sunlight: 0 not at all, 1 fully.
const CORNERS_IN_SUN: f32 = 0.7;

/// Faces less steep than this, from 0 to 1, count as level: about 5 degrees. What runs down them would be lost in rounding.
const LEVEL: f32 = 0.004;

/// How much of a piece's shade is its own, and not that of its load.
const OWN: f32 = 0.3;
/// Metres to a pixel from which on lumps of a hand's width are left out.
const EVEN_FACE: f32 = 0.03;
/// Metres to a pixel from which on the finest lumps are all alike.
const EVEN_GRAIN: f32 = 0.17;

/// Smooth noise from 0 to 1, with lumps about one unit wide.
fn noise(p: vec3<f32>) -> f32 {
@if(CONSTANT_NOISE) {
    return 0.5;
}
@if(!WORKED_OUT_NOISE) {
    // The sampler blends the eight corners. It would do so in straight lines, so the way between them is bent first.
    let corner = floor(p);
    let part = p - corner;
    return textureSampleLevel(block, block_sampler, (corner + part * part * (3.0 - 2.0 * part) + 0.5) / 128.0, 0.0).r;
}
    // The same without the block, to measure what that saves. All eight corners of a cell are hashed at once.
    let cell = vec3<i32>(floor(p));
    let f = p - vec3<f32>(cell);
    let s = f * f * (3.0 - 2.0 * f);
    let low = bitcast<vec3<u32>>(cell) * vec3(0x8da6b343u, 0xd8163841u, 0xcb1ab31fu);
    let high = low + vec3(0x8da6b343u, 0xd8163841u, 0xcb1ab31fu);
    let across = vec4(low.x + low.y, high.x + low.y, low.x + high.y, high.x + high.y);
    let near = scramble(across + low.z);
    let far = scramble(across + high.z);
    let z = mix(vec4<f32>(near), vec4<f32>(far), s.z);
    let y = mix(z.xy, z.zw, s.y);
    return mix(y.x, y.y, s.x) / 16777215.0;
}

fn scramble(corners: vec4<u32>) -> vec4<u32> {
    var h = corners;
    h = (h ^ (h >> vec4(15u))) * 0x2c1b3c6du;
    h = (h ^ (h >> vec4(12u))) * 0x297a2d39u;
    return (h ^ (h >> vec4(15u))) >> vec4(8u);
}

/// The same with finer lumps on top. Lumps smaller than a pixel are left out, so nothing glitters.
fn rough_noise(p: vec3<f32>, pixel: f32) -> f32 {
@if(CONSTANT_NOISE) {
    return 0.5;
}
@if(!NOISE_BY_SIZE && !WORKED_OUT_NOISE) {
    // Smaller lumps vanish in the block's smaller copies.
    return textureSampleLevel(rough, block_sampler, SKEWED * p / 16.0 + 0.5 / 128.0, log2(max(10.0 * pixel, 1.0))).r;
}
    var sum = 0.0;
    var size = 0.5;
    var q = p;
    var width = pixel;
    for (var i = 0; i < 4; i++) {
        if width >= 0.8 {
            // This lump and all finer ones are flat: a half each.
            return (sum + size - 0.03125) / 0.9375;
        }
        sum += size * mix(noise(q), 0.5, smoothstep(0.3, 0.8, width));
        q = q * 2.13 + 17.3;
        width *= 2.13;
        size *= 0.5;
    }
    return sum / 0.9375;
}

/// Creases in cloth: sharp ridges between soft hollows, longer from top to bottom.
fn folds(p: vec3<f32>, pixel: f32) -> f32 {
    // From here on both kinds count for nothing.
    if pixel >= 0.4 {
        return 0.0;
    }
    let bent = p + 0.35 * noise(p * 0.8);
    let long = 1.0 - abs(2.0 * noise(bent * vec3(2.1, 0.8, 2.1)) - 1.0);
    var short = 0.0;
    if pixel < 0.2 {
        short = 1.0 - abs(2.0 * noise(bent.zxy * vec3(4.7, 4.7, 2.6) + 9.0) - 1.0);
    }
    return long * long * (1.0 - smoothstep(0.1, 0.4, pixel)) + 0.4 * short * short * (1.0 - smoothstep(0.05, 0.2, pixel));
}

@fragment
fn fragment(given: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var in = given;
    // How far down its sail this is, see `sails.rs`. Below 0 on everything else.
    var down = -1.0;
    // Which load a piece came in, how far wear and dirt have gone, and how uneven it was made.
    var load = -1.0;
    var aged = 1.0;
    var craft = 0.0;
@if(VERTEX_COLORS) {
    // Pieces of a model say with an alpha of 0 that this is their load, age and craft, see the cooker's README.
    if in.color.a < 0.5 {
        load = in.color.r;
        // 1 is used, as all else is: 0 is new, 3 a ruin.
        let old = 3.0 * in.color.g;
        aged = min(0.3 + 0.7 * old, 1.0) + 0.35 * max(old - 1.0, 0.0);
        craft = in.color.b;
    } else {
        down = in.color.r;
    }
    in.color = vec4(1.0);
}
    // Where this is on the model, in metres, so that the marks move with it.
    let place = get_world_from_local(in.instance_index);
    let offset = in.world_position.xyz - place[3].xyz;
    let at = vec3(
        dot(place[0].xyz, offset) / dot(place[0].xyz, place[0].xyz),
        dot(place[1].xyz, offset) / dot(place[1].xyz, place[1].xyz),
        dot(place[2].xyz, offset) / dot(place[2].xyz, place[2].xyz),
    );

    var pbr: PbrInput;
    if terms.untile == 0u {
        pbr = pbr_input_from_standard_material(in, is_front);
    } else {
        // Two copies of the picture, each shifted somewhere else in every spot of ground, fade into each other.
        // A copy only jumps to its next place while it is invisible.
        let spot = 9.0 * rough_noise(vec3(at.xz * 0.23, 5.0).xzy, 0.0);
        let k = floor(spot);
        let odd = fract(k * 0.5) > 0.25;
        let first = select(k, k + 1.0, odd);
        let second = select(k + 1.0, k, odd);
        var a = in;
        var b = in;
        a.uv += fract(vec2(0.37, 0.71) * first * 1.618);
        b.uv += fract(vec2(0.53, 0.29) * second * 2.414);
        pbr = pbr_input_from_standard_material(a, is_front);
        let other = pbr_input_from_standard_material(b, is_front);
        let part = select(fract(spot), 1.0 - fract(spot), odd);
        // Stones stay whole: the lighter of the two copies wins a little earlier.
        let lead = dot(other.material.base_color.rgb - pbr.material.base_color.rgb, vec3(0.5));
        let share = smoothstep(0.3, 0.7, part + clamp(lead, -0.2, 0.2) * 4.0 * part * (1.0 - part));
        pbr.material.base_color = mix(pbr.material.base_color, other.material.base_color, share);
        pbr.material.perceptual_roughness = mix(pbr.material.perceptual_roughness, other.material.perceptual_roughness, share);
        pbr.N = normalize(mix(pbr.N, other.N, share));
        pbr.diffuse_occlusion = mix(pbr.diffuse_occlusion, other.diffuse_occlusion, share);
    }
    pbr.material.base_color = alpha_discard(pbr.material.flags, pbr.material.alpha_cutoff, pbr.material.base_color);

    let up = dot(normalize(place[1].xyz), pbr.world_normal);
    let pixel = length(fwidth(at));
    let right = dpdx(at.xz);
    let below = dpdy(at.xz);

    // The second set of texture coordinates: a number for each piece, then dirt below a half and wear above it.
    var piece = 0.5;
    var edge = 0.0;
    var corner = 0.0;
    var rope = 0.0;
@if(VERTEX_UVS_B)
    let turns_across = dpdx(in.world_normal);
@if(VERTEX_UVS_B)
    let turns_down = dpdy(in.world_normal);
@if(VERTEX_UVS_B) {
    rope = f32(in.uv_b.y > 1.0);
    piece = in.uv_b.x;
    // Above 1 it is the radius of a rope, see `thin.wesl`.
    let look = select(in.uv_b.y, 0.47, in.uv_b.y > 1.0);
    let flat_rope = flatness(in.world_position.xyz, in.uv_b.y);
    if flat_rope > 0.0 {
        // The bumps can't be worked out on triangles thinner than a pixel, so they are left out.
        // A little upwards, because light aimed exactly at the camera makes Bevy take the root of a number below 0.
        pbr.N = normalize(mix(pbr.world_normal, normalize(pbr.V + vec3(0.0, 0.25, 0.0)), flat_rope));
        // A widened rope is wider than what casts its shadow, so it would shade itself in spots. Look from just outside.
        if lights.n_directional_lights > 0u {
            pbr.world_position += vec4(lights.directional_lights[0].direction_to_light * 0.2 * flat_rope, 0.0);
        }
    }
    edge = saturate(look * 2.0 - 1.0);
    corner = saturate(1.0 - look * 2.0);
}

    // Metres along the grain of wood and across it. They come from the picture's own coordinates, so they stay with each plank
    // and are the same at every detail level.
    let repeat = terms.grain.x + terms.grain.y;
    let along = dot(in.uv, terms.grain);
    let across = dot(in.uv, terms.grain.yx);
    var broad: f32;
    var patches: f32;
    if repeat > 0.0 && load >= 0.0 {
        // A board ages by itself and along its grain. Marks that run over several boards look like smudges.
        broad = rough_noise(vec3(across * 9.0, along * 0.5, piece * 60.0 + 3.1), pixel * 9.0);
        patches = rough_noise(vec3(across * 48.0, along * 1.1, piece * 60.0 + 23.0), pixel * 48.0);
    } else {
        broad = rough_noise(at * 0.9 + 3.1, pixel * 0.9);
        patches = rough_noise(at * 5.0, pixel * 5.0);
    }
    // This far away it is even, see the test in `noise.rs`.
    var grain = 0.5;
    if pixel < EVEN_GRAIN {
        grain = rough_noise(at * 38.0, pixel * 38.0);
    }

    var color = pbr.material.base_color.rgb;
    var rough = pbr.material.perceptual_roughness;

    // No two pieces have aged alike: brightness, then a little towards warm or cold.
    let ground = f32(terms.untile != 0u);
    var tone = fract(piece * 7.31) - 0.5;
    var shade = piece;
    if load >= 0.0 {
        // Pieces of one load look alike, and differ only a little. Each alone would look like dice.
        shade = mix(load, piece, OWN);
        tone = mix(fract(load * 7.31) - 0.5, tone, OWN);
    }
    color *= 1.0 + terms.variation * (2.0 * (shade - 0.5) + 0.9 * (broad - 0.5));
    color *= 1.0 + terms.variation * tone * vec3(0.35, 0.0, -0.4);

    let wears = min(terms.wear * aged, 1.0);
    let grime = terms.grime * aged;
    let patinas = terms.patina * aged;

    // Streaks along the grain of wood, as long as a hand to an arm.
    var chips = mix(patches, grain, 0.35 + 0.3 * tone);
    if repeat > 0.0 {
        chips = rough_noise(vec3(across * 22.0, along * 2.6, piece * 60.0), pixel * 8.0);
        // Wood ages in its own way plank by plank and streak by streak: some goes silver, some stays dark with old oil.
        let age = fract(piece * 13.7) + (broad - 0.5) * 0.5 + (chips - 0.5) * 0.7;
        let grey = vec3(dot(color, vec3(0.3, 0.6, 0.1)));
        // Sun and salt take the brown out of it and leave gray fibres.
        color = mix(color, grey * vec3(1.1, 1.0, 0.9), smoothstep(0.35, 0.9, age) * saturate(terms.variation * 1.7));
        color *= mix(1.0, 0.62, (1.0 - smoothstep(0.08, 0.32, age)) * saturate(terms.variation * 1.4));
        // Feet and brushes have polished some more than others.
        rough = saturate(rough + 0.18 * (fract(piece * 11.3) - 0.5));
        if load >= 0.0 {
            // It has dried out in long thin cracks.
            color *= 1.0 - 0.6 * smoothstep(0.64, 0.72, patches) * min(aged, 1.0);
        }
    }

    // What hands have made isn't flat: dents and bulges as wide as a hand, and in wood long flats along the grain. And edges aren't
    // straight: here and there they have crumbled, and the seam's shade gets in.
    if craft > 0.0 {
        let uneven = craft * (1.0 - smoothstep(0.3 * EVEN_FACE, EVEN_FACE, pixel));
        if uneven > 0.0 {
            let apart = 0.02;
            let fine = pixel * 6.0;
            var bend = vec3(0.0);
            if repeat > 0.0 {
@if(VERTEX_TANGENTS) {
                // Only across the grain: along it they are so long that the light doesn't tell.
                let dot_at = vec3(across * 6.0, along * 0.8, piece * 60.0 + 41.0);
                let over = rough_noise(dot_at + vec3(6.0 * apart, 0.0, 0.0), fine) - rough_noise(dot_at, fine);
                let side = select(in.world_tangent.xyz, cross(pbr.world_normal, in.world_tangent.xyz), terms.grain.x > 0.0);
                // No direction without a tangent, and none across it where it stands on the face.
                bend = side * inverseSqrt(max(dot(side, side), 1e-12)) * over;
}
            } else {
                let dot_at = at * 6.0 + 20.0 * piece;
                let slope = vec3(rough_noise(dot_at + vec3(6.0 * apart, 0.0, 0.0), fine), rough_noise(dot_at + vec3(0.0, 6.0 * apart, 0.0), fine),
                    rough_noise(dot_at + vec3(0.0, 0.0, 6.0 * apart), fine)) - rough_noise(dot_at, fine);
                bend = mat3x3(normalize(place[0].xyz), normalize(place[1].xyz), normalize(place[2].xyz)) * slope;
            }
            pbr.N = normalize(pbr.N - uneven * 1.6 * (bend - pbr.N * dot(bend, pbr.N)));
        }
        let crumbled = smoothstep(0.0, 0.1, min(edge, 0.24) - 0.24 + 0.55 * craft * (grain * 0.5 + patches * 0.9 - 0.42));
        color *= 1.0 - 0.55 * crumbled * smoothstep(0.0, 0.03, edge);
    }

    // Ground changes over tens of metres: straw and green, light and dark, whatever grows or lies there.
    if terms.untile != 0u {
        let field = rough_noise(at * 0.014 + 60.0, pixel * 0.014);
        let other = rough_noise(at * 0.021 + 90.0, pixel * 0.021);
        // Seen at a slant, a pixel is long but still narrow. Its long side alone would blur every clump away.
        let slant = pixel * mix(0.25, 1.0, abs(dot(normalize(pbr.V), pbr.world_normal)));
        let spots = rough_noise(at * 0.31 + 30.0, slant * 0.31);
        // Olive, green and straw in broad patches. Clumps of a metre or so fray their edges and stand out themselves.
        let clumps = (rough_noise(at * vec3(0.9, 1.6, 0.9) + 70.0, slant * 1.2) - 0.5) + 0.8 * (spots - 0.5);
        var tint = mix(vec3(0.6, 0.5, 0.46), vec3(0.95, 0.8, 0.7), smoothstep(0.4, 0.56, field + 0.5 * clumps));
        tint = mix(tint, vec3(1.55, 1.2, 0.98), smoothstep(0.5, 0.64, other + 0.6 * clumps));
        // Scanned grass is as green as on a lawn. On open hills most of it has dried.
        let dried = dot(color, vec3(0.3, 0.6, 0.1)) * vec3(1.08, 0.92, 0.78);
        color = mix(color, mix(color, dried, 0.65) * tint, saturate(terms.variation * 1.6));
        color *= clamp(1.0 + 3.6 * terms.variation * clumps, 0.45, 1.7);
    }

    // Wear follows edges, plank ends and places that hands and ropes reach. Some stretches are far gone and others
    // sound, and the scan's own light and dark breaks up the outline. Away from edges only a few areas have chipped.
    let light = dot(pbr.material.base_color.rgb, vec3(0.3, 0.6, 0.1));
    var sound = 0.5;
    if wears > 0.0 {
        sound = rough_noise(at * vec3(1.7, 2.6, 1.7) + 40.0, pixel * 2.2) + (fract(piece * 3.7) - 0.5) * 0.25;
    }
    let reach = edge * 0.75 + smoothstep(0.62, 0.8, sound) * 0.22;
    let worn = reach + (sound - 0.5) * 1.1 + (chips - 0.5) * 1.1 + (wears - 0.5) * 0.6 - 0.56;
    let wear = smoothstep(0.0, 0.1 + 0.1 * broad, worn) * saturate(wears * 2.0) * (1.0 - corner);
    // Paint that is about to go has thinned already.
    color = mix(color, color * 0.8 + terms.wear_color * 0.12, smoothstep(-0.16, 0.0, worn) * wears);
    color = mix(color, terms.wear_color * (0.55 + 0.9 * grain) * mix(1.0, saturate(light * 4.0), 0.35), wear);
    rough = mix(rough, mix(0.75, 0.38, pbr.material.metallic), wear);

    // Sun, spray and rubbing ropes strip dark tar and paint from the upright sides of ships and sheds in long patches,
    // some planks before others. In between it has run and stayed thick.
    let dark = 1.0 - smoothstep(0.07, 0.2, light);
    let side = dark * (1.0 - abs(up)) * (1.0 - corner);
    if repeat > 0.0 && side > LEVEL {
        let stripped = rough_noise(at * vec3(0.4, 0.9, 0.4) + 80.0, pixel * 0.9) + 0.35 * (chips - 0.5) + 0.25 * tone;
        let bare = smoothstep(0.44, 0.68, stripped) * side * saturate(2.4 * wears);
        // Old tar is dull, or low sun would shine on it in one even color.
        rough = mix(rough, max(rough, 0.85), side);
        color *= 1.0 - 0.45 * side * (1.0 - smoothstep(0.3, 0.46, stripped));
        color = mix(color, terms.wear_color * vec3(1.15, 0.92, 0.72) * (0.45 + 4.0 * light) * (0.6 + 0.8 * grain), bare);
    }

    // Dirt lies in corners, and water carries it down upright faces in runs of different lengths.
    let steep = 1.0 - abs(up);
    // It only counts as much as a face is steep.
    var run = 0.5;
    if steep > LEVEL {
        run = rough_noise(vec3(at.x * 14.0, at.y * 0.9 + 7.0 * piece, at.z * 14.0), pixel * 14.0);
    }
    let runs = smoothstep(0.55, 0.8, run + (broad - 0.5) * 0.5) * steep;

    // Coats, each on those before it. Dirt and damp come on top of them all.
    if terms.coat_count > 0u {
        // Between two pieces an edge wears less than a free one: 0.24, see `SEAM` in the cooker's `draw.mjs`.
        let joint = max(corner, smoothstep(0.04, 0.2, edge) * (1.0 - smoothstep(0.26, 0.42, edge)));
        let free = smoothstep(0.26, 0.7, edge);
        var lies = vec4(0.0);
        for (var i = 0u; i < min(terms.coat_count, 4u); i++) {
            let coat = terms.coats[i];
            let foot = 1.0 - smoothstep(0.0, 1.0, (at.y - terms.foot) / coat.also.w);
            let sum = dot(coat.there, vec4(1.0, free, joint, foot)) + dot(coat.also.xyz, vec3(runs, max(up, 0.0), max(-up, 0.0)));
            // The lumps are as wide as `size` at most, and go through the whole of what is patchy at 1.
            let lump = rough_noise(at / coat.size + 17.0 * f32(i + 1u), pixel / coat.size) - 0.5;
            let over = sum - 1.5 + coat.amount + 2.2 * coat.patchy * lump + 0.25 * coat.patchy * (chips - 0.5);
            var lie = smoothstep(-0.5, 0.5, over / coat.soft) * coat.hides;
            if coat.lies_on >= 0.0 {
                lie *= lies[u32(coat.lies_on)];
            }
            lies[i] = lie;
            color = mix(color, coat.color * (0.85 + 0.3 * grain), lie);
            rough = mix(rough, coat.roughness, lie);
            pbr.material.metallic = mix(pbr.material.metallic, coat.metal, lie);
            pbr.N = normalize(mix(pbr.N, pbr.world_normal, lie * coat.levels));
        }
    }

    let dirt = saturate(grime * (corner * 1.3 * (1.0 - ground) + smoothstep(0.55, 0.85, broad) * 0.35 + runs * 0.8));
    color = mix(color, color * vec3(0.3, 0.26, 0.21) + vec3(0.006, 0.005, 0.003), dirt);
    rough = mix(rough, 0.92, dirt * 0.6);

    // Inside, everything counts as a corner. Nothing grows there in the dark, and no rain gets in.
    let outside = max(ground, 1.0 - smoothstep(0.5, 0.75, corner));

    // Patina: green on copper, rust on iron, green growth on wood, earth or sand on ground. It starts in corners and in the runs, on some pieces first.
    if patinas > 0.0 {
        let grown = patinas * 1.1 + corner * mix(0.4, 1.1, ground) + edge * 0.12 + (run - 0.5) * 1.3 * steep + (broad - 0.5) * 1.5 + (patches - 0.5) * 0.9 + tone * 0.35 - 0.78;
        // On ground it is what lies underneath.
        var patina = smoothstep(0.0, 0.35, grown) * 0.85 * outside;
        var crust = 0.6 + 0.8 * grain;
        if load >= 0.0 && pbr.material.metallic > 0.01 {
            // It eats into metal: pits with sharp edges, dark where it is thick, and bright where it is young.
            patina = smoothstep(0.0, 0.08, grown - 0.1 + 0.9 * (grain - 0.5) + 0.5 * (patches - 0.5)) * 0.95;
            crust = mix(1.5, 0.35, smoothstep(0.05, 0.5, grown)) * (0.35 + 1.3 * grain);
        }
        color = mix(color, terms.patina_color * crust, patina);
        rough = mix(rough, 0.85, patina);
        pbr.N = normalize(mix(pbr.N, pbr.world_normal, 0.6 * patina * ground));
        pbr.material.metallic *= 1.0 - patina;
    }

    var soaked = 0.0;
    // Rain gets into a sail at its head and runs down it, in some lines faster than in others.
    if down >= 0.0 && places[1].x > 0.0 {
        let lines = rough_noise(at * vec3(3.1, 0.3, 3.1) + 20.0, pixel * 3.1);
        let uneven = 1.1 * (lines - 0.5) + 0.8 * (broad - 0.5) + 0.25 * (patches - 0.5) - down;
        let reached = smoothstep(-0.03, 0.07, 1.25 * places[1].x - 0.12 + uneven);
        let dry = smoothstep(-0.1, 0.1, 1.5 * places[1].y - 0.25 + uneven) * smoothstep(0.0, 0.1, places[1].y);
        // Where water has just run down it is darkest.
        soaked = reached * (1.0 - dry) * saturate(0.8 + 1.0 * (lines - 0.5) + 0.6 * (broad - 0.5));
    }

    // Water soaks in, lies on top as a film that shines, and stands in puddles on level places.
    var wet = select(places[0].w, 0.0, down >= 0.0);
    if places[0].z > 0.0 && outside > 0.0 {
        wet = max(wet, splashed(in.world_position.xyz, 0.9 * (broad - 0.5) + 0.35 * (patches - 0.5)));
    }
    wet *= outside;
    // Running water gets into corners and rooms too. Its edge is ragged, and on walls it is made of runs.
    var sheen = 1.0;
    if down < 0.0 {
        let near = soaked_here(in.world_position.xyz, pbr.world_normal);
        if near > 0.0 {
            let ragged = 0.9 * (broad - 0.5) + 0.7 * (patches - 0.5) + 0.8 * steep * (run - 0.5) + 0.2 * tone;
            let here = 0.92 * saturate(near + 3.2 * ragged * near * (1.0 - near));
            if here > wet {
                wet = here;
                // The film goes first. The wood stays dark for longer.
                sheen = smoothstep(0.3, 0.65, here);
            }
        }
    }
    var mirror = 0.0;
    if max(wet, soaked) > 0.0 {
        var film = saturate(wet * 2.0 - 0.4 + (broad - 0.5) * 1.2 + (patches - 0.5) * 0.5 + tone * 0.3) * saturate(0.75 + 0.5 * up);
        film = max(film, soaked);
        if sheen < 1.0 {
            film = max(film, smoothstep(0.02, 0.3, wet) * 0.75);
        }
        // Wet things keep about half their light and more of their color. Water fills the gray fibres of old wood, and the
        // brown below shows again.
        let wood = f32(terms.grain.x + terms.grain.y > 0.0) * terms.soak;
        let brown = mix(vec3(1.0), vec3(1.22, 0.92, 0.6), wood);
        color = mix(color, pow(max(color, vec3(0.0)), vec3(1.3)) * mix(0.5, 0.42, wood) * brown, film * select(terms.soak, 0.95, down >= 0.0));
        // Fibres hold no smooth film: wet cloth, rope and grass only gleam.
        let fibres = max(rope, max(ground * terms.soak, f32(pbr.material.diffuse_transmission > 0.0)));
        let gloss = mix(mix(0.12, 0.26, terms.soak), 0.5, fibres);
        // Water lies in the grain in long threads: here a glint, beside it a dull stretch.
        let threads = saturate(0.55 + 4.0 * (chips - 0.5)) * wood;
        rough = mix(rough, min(rough, gloss + 0.12 * (patches - 0.5) + 0.16 * (wood - 2.0 * threads)), film * sheen);
        // Water reflects half as much as the varnish-like default when looked down on.
        pbr.material.reflectance = mix(pbr.material.reflectance, vec3(0.35), film * sheen * (1.0 - pbr.material.metallic));
        // No two boards lie quite level, so each shows another part of the sky.
        let lean = 0.05 * tone * (1.0 - fibres) * normalize(place[0].xyz);
        pbr.N = normalize(mix(pbr.N, pbr.world_normal + lean, 0.6 * film * sheen * (1.0 - fibres)));

        // Level floors have shallow hollows a metre or two wide. Water fills them from the seams, and high boards stand out
        // of it longest. It runs away between pebbles and into earth.
        var wettest = 0.12 * film * (1.0 - fibres);
        let level = smoothstep(0.93, 0.99, up) * (1.0 - ground) * (1.0 - fibres);
        // Seams break it, and no two boards shine alike.
        mirror = 0.2 * film * sheen * level * (1.0 - 0.8 * corner) * (0.6 + 0.4 * fract(piece * 5.3)) * (1.0 + 0.6 * (2.0 * threads - wood));
        if level > 0.0 {
            // Smooth lumps, longer along the boards, so pools are round. Only what the boards do breaks their outline.
            let ground_plan = at * vec3(1.0, 0.0, 0.5) + 11.0;
            let hollow = 0.72 * noise(ground_plan) + 0.28 * noise(ground_plan * 2.3 + 5.0) + 0.03 * (patches - 0.5)
                + 0.06 * corner - 0.03 * edge - 0.05 * tone;
            // Even in a downpour it covers only about a tenth.
            let depth = hollow - 0.93 + 0.3 * wet;
            // Its rim is damp and dark before the mirror begins.
            color *= 1.0 - 0.3 * level * smoothstep(-0.1, 0.05, depth) * terms.soak;
            // It gets deeper over a hand's width, and only then a mirror.
            let puddle = level * smoothstep(0.0, 0.11, depth);
            rough = mix(rough, 0.06, puddle);
            mirror = mix(mirror, 0.4, puddle);
            // Water lies level, however the ship does.
            pbr.N = normalize(mix(pbr.N, vec3(0.0, 1.0, 0.0), puddle));
            // Light that would hide in the scan's own dents bounces off the water above them.
            pbr.specular_occlusion = mix(pbr.specular_occlusion, 1.0, puddle);
            wettest = max(wettest, puddle);
        }
        // Drops ring in puddles, and burst on anything that faces up.
        let open = outside * smoothstep(0.75, 0.95, up) * places[0].x;
        if open > 0.0 {
            let fallen = drops(at.xz, right, below, places[0].y, open);
            let rings = normalize(place[0].xyz) * fallen.slope.x + normalize(place[2].xyz) * fallen.slope.y;
            pbr.N = normalize(pbr.N - wettest * rings);
            rough = mix(rough, min(1.0, sqrt(sqrt(pow(rough, 4.0) + 2.0 * fallen.hidden))), wettest);
            color = mix(color, vec3(0.55), 0.6 * fallen.white * (1.0 - fibres));
        }
    }

    if pbr.material.diffuse_transmission > 0.0 && terms.untile == 0u {
        // Cloth is never clean or flat: old stains, thin and thick places, and small folds that catch the light.
        let old = smoothstep(0.46, 0.7, rough_noise(at * 0.75 + 12.0, pixel * 0.75));
        let damp = smoothstep(0.52, 0.62, rough_noise(at * vec3(2.4, 1.1, 2.4) + 50.0, pixel * 2.4));
        color *= mix(vec3(0.86, 0.85, 0.84), vec3(0.62, 0.58, 0.54), old) * mix(1.0, 0.86, damp);
        // Two layers of cloth, sewn: thread, shadow and dirt make a seam darker from the lit side too.
        color *= 1.0 - 0.45 * smoothstep(0.3, 0.7, corner);
        // Dirt that rain has washed down in streaks, folds, and thick and thin threads. They darken the cloth and hold
        // back the light behind it.
        let h = folds(at, pixel);
        let streak = smoothstep(0.42, 0.72, run) * steep;
        let marks = (1.0 - 0.3 * streak) * (1.0 - 0.3 * h) * (0.8 + 0.4 * grain);
        color *= 0.85 * marks * mix(vec3(1.0), vec3(1.0, 0.93, 0.82), streak);
        pbr.material.diffuse_transmission *= (0.7 + 0.6 * patches) * (1.0 - 0.3 * old) * (1.0 - 0.2 * damp);
        let slope = vec3(folds(at + vec3(0.03, 0.0, 0.0), pixel), folds(at + vec3(0.0, 0.03, 0.0), pixel), folds(at + vec3(0.0, 0.0, 0.03), pixel)) - h;
        let bend = mat3x3(normalize(place[0].xyz), normalize(place[1].xyz), normalize(place[2].xyz)) * slope;
        pbr.N = normalize(pbr.N - 0.8 * (bend - pbr.N * dot(bend, pbr.N)));
        // Where the sun skims along a sail, each fold would turn from lit to shaded with a hard edge. Cloth scatters
        // that light, so folds count less there.
        if lights.n_directional_lights > 0u {
            let toward = abs(dot(pbr.world_normal, lights.directional_lights[0].direction_to_light));
            pbr.N = normalize(mix(pbr.world_normal, pbr.N, 0.15 + 0.85 * smoothstep(0.05, 0.5, toward)));
        }
    }
    // Seams and reef bands are two layers of cloth.
    pbr.material.diffuse_transmission *= max(0.0, 1.0 - 1.3 * corner);

    // Corner shade only takes away light from the sky. Low sun is dimmed in corners too: whatever stands around them
    // hides part of the glow around the sun, and small bumps shade each other.
    if pbr.material.diffuse_transmission <= 0.0 {
        let shaded = dot(pbr.diffuse_occlusion, vec3(0.3333));
        color *= mix(1.0, shaded * shaded, CORNERS_IN_SUN);
        // Gaps between planks are deep and full of tar. From far away they are thinner than a pixel and would break up
        // into dots, so the edges beside them darken instead.
        let gap = max(smoothstep(0.15, 0.6, corner), smoothstep(0.1, 0.7, edge) * smoothstep(0.006, 0.02, pixel));
        if repeat > 0.0 {
            // Below 0.6 is any underside, above it a whole room.
            let tar = smoothstep(0.38, 0.56, corner) * (1.0 - smoothstep(0.62, 0.72, corner));
            color = mix(color * (1.0 - 0.6 * gap), min(color, vec3(0.016, 0.015, 0.014)), tar);
            // Tar shines a little, unless water lies on it already.
            rough = mix(rough, min(rough, 0.4), tar);
        }
    }

    pbr.material.base_color = vec4(max(color, vec3(0.0)), pbr.material.base_color.a);
    pbr.material.perceptual_roughness = clamp(rough, 0.04, 1.0);

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr);
    out.color += vec4(lit_by_flashes(pbr), 0.0);
    if places[1].z > 0.0 && lit_from_above() && pbr.N.y > 0.0 && pbr.material.diffuse_transmission <= 0.0 {
        let kept = roofed(in.world_position.xyz);
        if kept > 0.0 {
            out.color = vec4(max(out.color.rgb - kept * from_above(pbr), vec3(0.0)), out.color.a);
        }
    }
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    // Tells `gleam.wesl` how much of a mirror this is.
    out.color.a += mirror;
@if(VERTEX_UVS_B)
    if rope > 0.0 {
        // Tells `join.wesl` how much of a widened rope to show.
        let aside = aside_of_middle(in.world_normal, turns_across, turns_down, pbr.V);
        let covered = covering(in.world_position.xyz, in.uv_b.y, aside);
        out.color.a = select(out.color.a, covered, covered < 1.0);
    }
    return out;
}
