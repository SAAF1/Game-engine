//! WGSL shader assembly for all four noise variants and both render modes (shaded wall + float layers).
//!
//! Notably, `NoiseVariant::Tex3dSkip` compiles the exact drop-in `surface_noise.wesl` file verbatim
//! so there is zero drift between the benchmarked shader and the deliverable `.wesl`.

/// The six noise implementations compared in the trial.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NoiseVariant {
    /// Baseline: exact `hash` / `noise` / `rough_noise` copied from `surface.wesl`.
    Old,
    /// Variant A: single 64^3 R8Unorm 3D texture lookup per octave (all 4 octaves always sampled).
    Tex3d,
    /// Variant B: 64^3 R8Unorm 3D texture + early-out skip when `width >= 0.8` (`surface_noise.wesl`).
    Tex3dSkip,
    /// Variant C: baseline integer hash + early-out skip when `width >= 0.8` (clean ablation).
    HashSkip,
    /// Variant D: vectorized `vec4<u32>` exact-same 2-round hash (3 axis muls, 1 scale) + early-out skip.
    VecHashSkip,
    /// Variant E: vectorized `vec4<u32>` 1-round hash + early-out skip (minimum ALU, zero tiling).
    FastHashSkip,
}

impl NoiseVariant {
    /// All six variants in comparison order.
    pub const ALL: [Self; 6] =
        [Self::Old, Self::Tex3d, Self::Tex3dSkip, Self::HashSkip, Self::VecHashSkip, Self::FastHashSkip];

    /// Short CLI / table identifier.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Old => "old",
            Self::Tex3d => "tex3d",
            Self::Tex3dSkip => "tex3d_skip",
            Self::HashSkip => "hash_skip",
            Self::VecHashSkip => "vec_hash_skip",
            Self::FastHashSkip => "fast_hash_skip",
        }
    }

    /// Whether this variant binds the 3D noise texture at `@group(2)`.
    pub const fn uses_texture(self) -> bool {
        matches!(self, Self::Tex3d | Self::Tex3dSkip)
    }
}

/// Drop-in plain WGSL noise module shipped at `tools/surface-noise/surface_noise.wesl`.
pub const DROP_IN_SURFACE_NOISE_WGSL: &str = include_str!("../surface_noise.wesl");

/// Builds the full shaded 20 m plank-wall WGSL shader for `variant` and texture size `tex_size`.
pub fn build_wall_shader(variant: NoiseVariant, tex_size: u32) -> String {
    let noise_block = noise_module_wgsl(variant, tex_size);
    format!("{COMMON_HEADER}\n{noise_block}\n{VERTEX_SHADER}\n{WALL_FRAGMENT_SHADER}")
}

/// Builds the diagnostic `Rgba32Float` per-layer shader for statistical parity and tiling checks.
pub fn build_layers_shader(variant: NoiseVariant, tex_size: u32) -> String {
    let noise_block = noise_module_wgsl(variant, tex_size);
    format!("{COMMON_HEADER}\n{noise_block}\n{VERTEX_SHADER}\n{LAYERS_FRAGMENT_SHADER}")
}

/// Builds a pure noise-only microbenchmark shader (the 7 `rough_noise` calls without lighting/pow/sin).
pub fn build_noise_only_shader(variant: NoiseVariant, tex_size: u32) -> String {
    let noise_block = noise_module_wgsl(variant, tex_size);
    format!("{COMMON_HEADER}\n{noise_block}\n{VERTEX_SHADER}\n{NOISE_ONLY_FRAGMENT_SHADER}")
}

/// Returns the standalone WGSL noise module (`noise` + `rough_noise`) for a given variant.
pub fn noise_module_wgsl(variant: NoiseVariant, tex_size: u32) -> String {
    match variant {
        NoiseVariant::Old => OLD_NOISE_WGSL.to_string(),
        NoiseVariant::HashSkip => HASH_SKIP_NOISE_WGSL.to_string(),
        NoiseVariant::VecHashSkip => VEC_HASH_SKIP_NOISE_WGSL.to_string(),
        NoiseVariant::FastHashSkip => FAST_HASH_SKIP_NOISE_WGSL.to_string(),
        NoiseVariant::Tex3d => tex3d_no_skip_wgsl(tex_size),
        NoiseVariant::Tex3dSkip => {
            if tex_size == 64 {
                // Use the exact drop-in file verbatim for the primary 64^3 configuration.
                DROP_IN_SURFACE_NOISE_WGSL.to_string()
            } else {
                DROP_IN_SURFACE_NOISE_WGSL.replace("1.0 / 64.0", &format!("1.0 / {tex_size}.0"))
            }
        }
    }
}

fn tex3d_no_skip_wgsl(tex_size: u32) -> String {
    format!(
        r#"
@group(2) @binding(101) var surface_noise_tex: texture_3d<f32>;
@group(2) @binding(102) var surface_noise_sampler: sampler;

const SURFACE_NOISE_INV_SIZE: f32 = 1.0 / {tex_size}.0;

fn noise(p: vec3<f32>) -> f32 {{
    let cell = floor(p);
    let f = p - cell;
    let s = f * f * (3.0 - 2.0 * f);
    let uvw = (cell + s + 0.5) * SURFACE_NOISE_INV_SIZE;
    return textureSampleLevel(surface_noise_tex, surface_noise_sampler, uvw, 0.0).r;
}}

fn rough_noise(p: vec3<f32>, pixel: f32) -> f32 {{
    var sum = 0.0;
    var size = 0.5;
    var q = p;
    var width = pixel;
    for (var i = 0; i < 4; i++) {{
        sum += size * mix(noise(q), 0.5, smoothstep(0.3, 0.8, width));
        q = q * 2.13 + 17.3;
        width *= 2.13;
        size *= 0.5;
    }}
    return sum / 0.9375;
}}
"#
    )
}

const OLD_NOISE_WGSL: &str = r#"
fn hash(p: vec3<i32>) -> f32 {
    var h = bitcast<u32>(p.x) * 0x8da6b343u + bitcast<u32>(p.y) * 0xd8163841u + bitcast<u32>(p.z) * 0xcb1ab31fu;
    h = (h ^ (h >> 15u)) * 0x2c1b3c6du;
    h = (h ^ (h >> 12u)) * 0x297a2d39u;
    return f32((h ^ (h >> 15u)) >> 8u) / 16777215.0;
}

fn noise(p: vec3<f32>) -> f32 {
    let cell = vec3<i32>(floor(p));
    let f = fract(p);
    let s = f * f * (3.0 - 2.0 * f);
    let x = vec4(
        mix(hash(cell), hash(cell + vec3(1, 0, 0)), s.x),
        mix(hash(cell + vec3(0, 1, 0)), hash(cell + vec3(1, 1, 0)), s.x),
        mix(hash(cell + vec3(0, 0, 1)), hash(cell + vec3(1, 0, 1)), s.x),
        mix(hash(cell + vec3(0, 1, 1)), hash(cell + vec3(1, 1, 1)), s.x),
    );
    let y = mix(x.xz, x.yw, s.y);
    return mix(y.x, y.y, s.z);
}

fn rough_noise(p: vec3<f32>, pixel: f32) -> f32 {
    var sum = 0.0;
    var size = 0.5;
    var q = p;
    var width = pixel;
    for (var i = 0; i < 4; i++) {
        sum += size * mix(noise(q), 0.5, smoothstep(0.3, 0.8, width));
        q = q * 2.13 + 17.3;
        width *= 2.13;
        size *= 0.5;
    }
    return sum / 0.9375;
}
"#;

const HASH_SKIP_NOISE_WGSL: &str = r#"
fn hash(p: vec3<i32>) -> f32 {
    var h = bitcast<u32>(p.x) * 0x8da6b343u + bitcast<u32>(p.y) * 0xd8163841u + bitcast<u32>(p.z) * 0xcb1ab31fu;
    h = (h ^ (h >> 15u)) * 0x2c1b3c6du;
    h = (h ^ (h >> 12u)) * 0x297a2d39u;
    return f32((h ^ (h >> 15u)) >> 8u) / 16777215.0;
}

fn noise(p: vec3<f32>) -> f32 {
    let cell = vec3<i32>(floor(p));
    let f = fract(p);
    let s = f * f * (3.0 - 2.0 * f);
    let x = vec4(
        mix(hash(cell), hash(cell + vec3(1, 0, 0)), s.x),
        mix(hash(cell + vec3(0, 1, 0)), hash(cell + vec3(1, 1, 0)), s.x),
        mix(hash(cell + vec3(0, 0, 1)), hash(cell + vec3(1, 0, 1)), s.x),
        mix(hash(cell + vec3(0, 1, 1)), hash(cell + vec3(1, 1, 1)), s.x),
    );
    let y = mix(x.xz, x.yw, s.y);
    return mix(y.x, y.y, s.z);
}

fn rough_noise(p: vec3<f32>, pixel: f32) -> f32 {
    if pixel >= 0.8 {
        return 0.5;
    }
    var sum = 0.5 * mix(noise(p), 0.5, smoothstep(0.3, 0.8, pixel));
    var width = pixel * 2.13;
    if width >= 0.8 {
        return (sum + 0.21875) / 0.9375;
    }
    var q = p * 2.13 + 17.3;
    sum += 0.25 * mix(noise(q), 0.5, smoothstep(0.3, 0.8, width));
    width *= 2.13;
    if width >= 0.8 {
        return (sum + 0.09375) / 0.9375;
    }
    q = q * 2.13 + 17.3;
    sum += 0.125 * mix(noise(q), 0.5, smoothstep(0.3, 0.8, width));
    width *= 2.13;
    if width >= 0.8 {
        return (sum + 0.03125) / 0.9375;
    }
    q = q * 2.13 + 17.3;
    sum += 0.0625 * mix(noise(q), 0.5, smoothstep(0.3, 0.8, width));
    return sum / 0.9375;
}
"#;

const VEC_HASH_SKIP_NOISE_WGSL: &str = r#"
fn noise(p: vec3<f32>) -> f32 {
    let cell = vec3<i32>(floor(p));
    let f = p - vec3<f32>(cell);
    let s = f * f * (3.0 - 2.0 * f);
    let x0 = bitcast<u32>(cell.x) * 0x8da6b343u;
    let y0 = bitcast<u32>(cell.y) * 0xd8163841u;
    let z0 = bitcast<u32>(cell.z) * 0xcb1ab31fu;
    let x1 = x0 + 0x8da6b343u;
    let y1 = y0 + 0xd8163841u;
    let z1 = z0 + 0xcb1ab31fu;
    let xy = vec4<u32>(x0 + y0, x1 + y0, x0 + y1, x1 + y1);
    var h0 = xy + z0;
    var h1 = xy + z1;
    h0 = (h0 ^ (h0 >> vec4<u32>(15u))) * 0x2c1b3c6du;
    h1 = (h1 ^ (h1 >> vec4<u32>(15u))) * 0x2c1b3c6du;
    h0 = (h0 ^ (h0 >> vec4<u32>(12u))) * 0x297a2d39u;
    h1 = (h1 ^ (h1 >> vec4<u32>(12u))) * 0x297a2d39u;
    h0 = (h0 ^ (h0 >> vec4<u32>(15u))) >> vec4<u32>(8u);
    h1 = (h1 ^ (h1 >> vec4<u32>(15u))) >> vec4<u32>(8u);
    let vz = mix(vec4<f32>(h0), vec4<f32>(h1), s.z);
    let vy = mix(vz.xy, vz.zw, s.y);
    return mix(vy.x, vy.y, s.x) * (1.0 / 16777215.0);
}

fn rough_noise(p: vec3<f32>, pixel: f32) -> f32 {
    if pixel >= 0.8 {
        return 0.5;
    }
    var sum = 0.5 * mix(noise(p), 0.5, smoothstep(0.3, 0.8, pixel));
    var width = pixel * 2.13;
    if width >= 0.8 {
        return (sum + 0.21875) / 0.9375;
    }
    var q = p * 2.13 + 17.3;
    sum += 0.25 * mix(noise(q), 0.5, smoothstep(0.3, 0.8, width));
    width *= 2.13;
    if width >= 0.8 {
        return (sum + 0.09375) / 0.9375;
    }
    q = q * 2.13 + 17.3;
    sum += 0.125 * mix(noise(q), 0.5, smoothstep(0.3, 0.8, width));
    width *= 2.13;
    if width >= 0.8 {
        return (sum + 0.03125) / 0.9375;
    }
    q = q * 2.13 + 17.3;
    sum += 0.0625 * mix(noise(q), 0.5, smoothstep(0.3, 0.8, width));
    return sum / 0.9375;
}
"#;

const FAST_HASH_SKIP_NOISE_WGSL: &str = r#"
fn noise(p: vec3<f32>) -> f32 {
    let cell = vec3<i32>(floor(p));
    let f = p - vec3<f32>(cell);
    let s = f * f * (3.0 - 2.0 * f);
    let x0 = bitcast<u32>(cell.x) * 0x8da6b343u;
    let y0 = bitcast<u32>(cell.y) * 0xd8163841u;
    let z0 = bitcast<u32>(cell.z) * 0xcb1ab31fu;
    let x1 = x0 + 0x8da6b343u;
    let y1 = y0 + 0xd8163841u;
    let z1 = z0 + 0xcb1ab31fu;
    let xy = vec4<u32>(x0 + y0, x1 + y0, x0 + y1, x1 + y1);
    var h0 = xy + z0;
    var h1 = xy + z1;
    h0 = (h0 ^ (h0 >> vec4<u32>(15u))) * 0x2c1b3c6du;
    h1 = (h1 ^ (h1 >> vec4<u32>(15u))) * 0x2c1b3c6du;
    h0 = (h0 ^ (h0 >> vec4<u32>(15u))) >> vec4<u32>(8u);
    h1 = (h1 ^ (h1 >> vec4<u32>(15u))) >> vec4<u32>(8u);
    let vz = mix(vec4<f32>(h0), vec4<f32>(h1), s.z);
    let vy = mix(vz.xy, vz.zw, s.y);
    return mix(vy.x, vy.y, s.x) * (1.0 / 16777215.0);
}

fn rough_noise(p: vec3<f32>, pixel: f32) -> f32 {
    if pixel >= 0.8 {
        return 0.5;
    }
    var sum = 0.5 * mix(noise(p), 0.5, smoothstep(0.3, 0.8, pixel));
    var width = pixel * 2.13;
    if width >= 0.8 {
        return (sum + 0.21875) / 0.9375;
    }
    var q = p * 2.13 + 17.3;
    sum += 0.25 * mix(noise(q), 0.5, smoothstep(0.3, 0.8, width));
    width *= 2.13;
    if width >= 0.8 {
        return (sum + 0.09375) / 0.9375;
    }
    q = q * 2.13 + 17.3;
    sum += 0.125 * mix(noise(q), 0.5, smoothstep(0.3, 0.8, width));
    width *= 2.13;
    if width >= 0.8 {
        return (sum + 0.03125) / 0.9375;
    }
    q = q * 2.13 + 17.3;
    sum += 0.0625 * mix(noise(q), 0.5, smoothstep(0.3, 0.8, width));
    return sum / 0.9375;
}
"#;

const COMMON_HEADER: &str = r#"
struct SceneUniforms {
    view_proj: mat4x4<f32>,
    wall_params: vec4<f32>,
    wear_color_and_wear: vec4<f32>,
    surface_scalars: vec4<f32>,
    patina_color_and_patina: vec4<f32>,
    grain_and_pass: vec4<f32>,
    origin_offset: vec4<f32>,
};

@group(0) @binding(0) var<uniform> scene: SceneUniforms;

struct VertexOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) at: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) up: f32,
};

fn plank_hash(a: i32, b: i32) -> f32 {
    var h = bitcast<u32>(a) * 0x8da6b343u + bitcast<u32>(b) * 0xd8163841u + 0x9e3779b9u;
    h = (h ^ (h >> 15u)) * 0x2c1b3c6du;
    h = (h ^ (h >> 12u)) * 0x297a2d39u;
    return f32((h ^ (h >> 15u)) >> 8u) / 16777215.0;
}

struct PlankAttrs {
    piece: f32,
    edge: f32,
    corner: f32,
    seam: f32,
};

// Procedural 20 m x 12.5 m staggered ship-plank layout (0.25 m tall strakes, ~3.6 m plank lengths).
// Supplies realistic per-plank `piece`, `edge`, and `corner` matching `VERTEX_UVS_B` in surface.wesl.
fn plank_attrs(xy: vec2<f32>) -> PlankAttrs {
    let plank_h = 0.25;
    let plank_l = 3.6;
    let row = i32(floor(xy.y / plank_h));
    let local_y = fract(xy.y / plank_h);
    let stagger = plank_hash(row, 17) * plank_l;
    let col = i32(floor((xy.x + stagger) / plank_l));
    let local_x = fract((xy.x + stagger) / plank_l);

    let piece = plank_hash(col, row);

    // Distance from horizontal plank seams and vertical butt joints.
    let dist_y = min(local_y, 1.0 - local_y) * plank_h;
    let dist_x = min(local_x, 1.0 - local_x) * plank_l;
    let dist_edge = min(dist_y, dist_x);

    // Narrow bevel/caulked seam darkening between planks.
    let seam = 1.0 - smoothstep(0.002, 0.007, dist_edge);

    // Wear concentrates along plank edges and ends; dirt gathers near the lower deck joint & seams.
    let edge_wear = 1.0 - smoothstep(0.006, 0.055, dist_edge);
    let bottom_corner = 1.0 - smoothstep(0.0, 0.65, xy.y);
    let seam_dirt = (1.0 - smoothstep(0.004, 0.018, dist_y)) * 0.45;
    let corner = saturate(max(bottom_corner, seam_dirt));

    // Encode `uv_b.y` exactly as `surface.wesl`: < 0.5 for corners, > 0.5 for worn edges.
    let uv_b_y = saturate(0.5 + 0.5 * edge_wear - 0.5 * corner);
    let edge = saturate(uv_b_y * 2.0 - 1.0);
    let corner_out = saturate(1.0 - uv_b_y * 2.0);
    return PlankAttrs(piece, edge, corner_out, seam);
}
"#;

const VERTEX_SHADER: &str = r#"
@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> VertexOut {
    var corners = array<vec2<f32>, 6>(
        vec2(0.0, 0.0),
        vec2(1.0, 0.0),
        vec2(1.0, 1.0),
        vec2(0.0, 0.0),
        vec2(1.0, 1.0),
        vec2(0.0, 1.0),
    );
    let uv01 = corners[vid];
    let w = scene.wall_params.x;
    let h = scene.wall_params.y;
    let z_off = scene.wall_params.z;
    let is_deck = scene.wall_params.w > 0.5;

    var pos = vec3(uv01.x * w, uv01.y * h, z_off);
    var up = 0.0;
    if is_deck {
        pos = vec3(uv01.x * w, 0.0, uv01.y * h);
        up = 1.0;
    }

    var out: VertexOut;
    out.clip_pos = scene.view_proj * vec4(pos, 1.0);
    out.at = pos + scene.origin_offset.xyz;
    // Tile scan UVs every 1.6 m (matching painted.surface.json "size": 1.6).
    out.uv = vec2((uv01.x * w + scene.origin_offset.x) / 1.6, (uv01.y * h + scene.origin_offset.y) / 1.6);
    out.up = up;
    return out;
}
"#;

const WALL_FRAGMENT_SHADER: &str = r#"
@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let at = in.at;
    let up = in.up;
    let pixel = length(fwidth(at));

    let planar = select(at.xy, at.xz, up > 0.5);
    let plank = plank_attrs(planar);
    let piece = plank.piece;
    let edge = plank.edge;
    let corner = plank.corner;

    // Exact 3 primary noise calls from `crates/eng-bevy/src/surface/surface.wesl`.
    let broad = rough_noise(at * 0.9 + 3.1, pixel * 0.9);
    let patches = rough_noise(at * 5.0, pixel * 5.0);
    let grain = rough_noise(at * 38.0, pixel * 38.0);

    // Lightweight base painted-wood scan stand-in (identical across all variants).
    let fiber = sin(planar.y * 190.0 + planar.x * 2.5 + piece * 40.0) * 0.03;
    let base_color = vec3(0.46, 0.42, 0.36) * (1.0 + fiber) * (1.0 - 0.65 * plank.seam);
    var color = base_color;
    var rough = 0.55;
    var metallic = 0.0;

    let wear_color = scene.wear_color_and_wear.rgb;
    let wear_term = scene.wear_color_and_wear.w;
    let variation = scene.surface_scalars.x;
    let grime = scene.surface_scalars.y;
    let soak = scene.surface_scalars.z;
    let wetness = scene.surface_scalars.w;
    let patina_color = scene.patina_color_and_patina.rgb;
    let patina_term = scene.patina_color_and_patina.w;
    let grain_dir = scene.grain_and_pass.xy;

    // Piece-to-piece variation (surface.wesl lines 94-96).
    let tone = fract(piece * 7.31) - 0.5;
    color *= 1.0 + variation * (2.0 * (piece - 0.5) + 0.9 * (broad - 0.5));
    color *= 1.0 + variation * tone * vec3(0.35, 0.0, -0.4);

    // Wear along edges and grain (surface.wesl lines 100-117).
    let light = dot(base_color, vec3(0.3, 0.6, 0.1));
    let sound = rough_noise(at * vec3(1.7, 2.6, 1.7) + 40.0, pixel * 2.2) + (fract(piece * 3.7) - 0.5) * 0.25;
    var chips = mix(patches, grain, 0.35 + 0.3 * tone);
    let repeat = grain_dir.x + grain_dir.y;
    if repeat > 0.0 {
        let along = dot(in.uv, grain_dir);
        let across = dot(in.uv, grain_dir.yx);
        chips = rough_noise(vec3(across * 22.0, along * 2.6, piece * 60.0), pixel * 8.0);
    }
    let reach = edge * 0.75 + smoothstep(0.62, 0.8, sound) * 0.22;
    let worn = reach + (sound - 0.5) * 1.1 + (chips - 0.5) * 1.1 + (wear_term - 0.5) * 0.6 - 0.56;
    let wear = smoothstep(0.0, 0.1 + 0.1 * broad, worn) * saturate(wear_term * 2.0) * (1.0 - corner);
    color = mix(color, color * 0.8 + wear_color * 0.12, smoothstep(-0.16, 0.0, worn) * wear_term);
    color = mix(color, wear_color * (0.55 + 0.9 * grain) * mix(1.0, saturate(light * 4.0), 0.35), wear);
    rough = mix(rough, mix(0.75, 0.38, metallic), wear);

    // Dirt in corners and vertical runs (surface.wesl lines 120-125).
    let steep = 1.0 - abs(up);
    let run = rough_noise(vec3(at.x * 14.0, at.y * 0.9 + 7.0 * piece, at.z * 14.0), pixel * 14.0);
    let runs = smoothstep(0.55, 0.8, run + (broad - 0.5) * 0.5) * steep;
    let dirt = saturate(grime * (corner * 1.3 + smoothstep(0.55, 0.85, broad) * 0.35 + runs * 0.8));
    color = mix(color, color * vec3(0.3, 0.26, 0.21) + vec3(0.006, 0.005, 0.003), dirt);
    rough = mix(rough, 0.92, dirt * 0.6);

    // Patina (surface.wesl lines 128-134).
    if patina_term > 0.0 {
        let grown = patina_term * 1.1 + corner * 0.4 + edge * 0.12 + (run - 0.5) * 1.3 * steep + (broad - 0.5) * 1.5 + (patches - 0.5) * 0.9 + tone * 0.35 - 0.78;
        let patina = smoothstep(0.0, 0.35, grown) * 0.85;
        color = mix(color, patina_color * (0.6 + 0.8 * grain), patina);
        rough = mix(rough, 0.85, patina);
        metallic *= 1.0 - patina;
    }

    // Wetness & puddles (surface.wesl lines 137-152).
    if wetness > 0.0 {
        let film = saturate(wetness * 2.0 - 0.4 + (broad - 0.5) * 1.2 + (patches - 0.5) * 0.5) * saturate(0.75 + 0.5 * up);
        let hollow = rough_noise(at * vec3(0.8, 0.0, 0.55) + 11.0, pixel * 0.8) * 0.85 + patches * 0.15;
        let puddle = smoothstep(0.93, 0.99, up) * smoothstep(0.0, 0.05, hollow - 0.8 + wetness * 0.42 - edge * 0.03);
        color = mix(color, pow(max(color, vec3(0.0)), vec3(1.35)) * 0.24, film * soak);
        rough = mix(rough, mix(0.12, 0.35, soak * (1.0 - wetness)), film * 0.95);
        rough = mix(rough, 0.04, puddle);
        color *= 1.0 - 0.45 * puddle;
    }

    color = max(color, vec3(0.0));
    rough = clamp(rough, 0.04, 1.0);

    // Simple late-sun directional + sky fill lighting so roughness/wetness and wear read clearly.
    let n = select(vec3(0.0, 0.0, 1.0), vec3(0.0, 1.0, 0.0), up > 0.5);
    let sun_dir = normalize(vec3(0.45, 0.55, 0.70));
    let view_dir = n;
    let half_vec = normalize(sun_dir + view_dir);
    let ndotl = max(dot(n, sun_dir), 0.0);
    let ndoth = max(dot(n, half_vec), 0.0);
    let spec_power = mix(128.0, 8.0, rough * rough);
    let spec = pow(ndoth, spec_power) * mix(0.28, 0.02, rough);
    let lit = color * (vec3(0.24, 0.28, 0.34) + vec3(1.15, 1.02, 0.86) * ndotl) + vec3(1.0, 0.95, 0.85) * spec;

    // Simple ACES-like filmic compress so bright highlights stay within [0, 1].
    let mapped = lit / (lit + vec3(0.55));
    return vec4(mapped, 1.0);
}
"#;

const LAYERS_FRAGMENT_SHADER: &str = r#"
@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let at = in.at;
    let up = in.up;
    let pixel = length(fwidth(at));
    let planar = select(at.xy, at.xz, up > 0.5);
    let plank = plank_attrs(planar);
    let piece = plank.piece;
    let grain_dir = scene.grain_and_pass.xy;

    if scene.grain_and_pass.z < 0.5 {
        let broad = rough_noise(at * 0.9 + 3.1, pixel * 0.9);
        let patches = rough_noise(at * 5.0, pixel * 5.0);
        let grain = rough_noise(at * 38.0, pixel * 38.0);
        let sound = rough_noise(at * vec3(1.7, 2.6, 1.7) + 40.0, pixel * 2.2);
        return vec4(broad, patches, grain, sound);
    } else {
        let patches = rough_noise(at * 5.0, pixel * 5.0);
        let run = rough_noise(vec3(at.x * 14.0, at.y * 0.9 + 7.0 * piece, at.z * 14.0), pixel * 14.0);
        let hollow = rough_noise(at * vec3(0.8, 0.0, 0.55) + 11.0, pixel * 0.8) * 0.85 + patches * 0.15;
        let along = dot(in.uv, grain_dir);
        let across = dot(in.uv, grain_dir.yx);
        let chips = rough_noise(vec3(across * 22.0, along * 2.6, piece * 60.0), pixel * 8.0);
        return vec4(run, hollow, chips, pixel);
    }
}
"#;

const NOISE_ONLY_FRAGMENT_SHADER: &str = r#"
@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let at = in.at;
    let pixel = length(fwidth(at));
    let piece = fract(floor(at.y * 4.0) * 0.37 + floor(at.x * 0.28) * 0.71);
    let grain_dir = scene.grain_and_pass.xy;
    let along = dot(in.uv, grain_dir);
    let across = dot(in.uv, grain_dir.yx);

    let broad = rough_noise(at * 0.9 + 3.1, pixel * 0.9);
    let patches = rough_noise(at * 5.0, pixel * 5.0);
    let grain = rough_noise(at * 38.0, pixel * 38.0);
    let sound = rough_noise(at * vec3(1.7, 2.6, 1.7) + 40.0, pixel * 2.2);
    let chips = rough_noise(vec3(across * 22.0, along * 2.6, piece * 60.0), pixel * 8.0);
    let run = rough_noise(vec3(at.x * 14.0, at.y * 0.9 + 7.0 * piece, at.z * 14.0), pixel * 14.0);
    let hollow = rough_noise(at * vec3(0.8, 0.0, 0.55) + 11.0, pixel * 0.8);
    let v = (broad + patches + grain + sound + chips + run + hollow) * (1.0 / 7.0);
    return vec4(v, v, v, 1.0);
}
"#;
