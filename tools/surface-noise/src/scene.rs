//! 20 m plank wall scene configuration, camera projection, and `SurfaceTerms` uniforms.

use bytemuck::{Pod, Zeroable};

/// Wall width in metres (20 m ship hull / bulwark plank wall).
pub const WALL_WIDTH_M: f32 = 20.0;

/// Wall height in metres (exact 16:10 ratio matching 1280 x 800 so all pixels shade the wall).
pub const WALL_HEIGHT_M: f32 = 12.5;

/// Benchmark framebuffer dimensions (matches Milestone 2 16:10 render target aspect).
pub const BENCH_WIDTH: u32 = 1280;
pub const BENCH_HEIGHT: u32 = 800;

/// The three camera distances tested in the trial (close-up, eye-level deck, full 20 m wall).
pub const DISTANCES_M: [f32; 3] = [0.3, 2.0, 20.0];

/// Number of timed runs per (variant, distance) after warmup.
pub const BENCH_RUNS: usize = 5;

/// Number of untimed warmup frames per (variant, distance) to settle JIT / driver caches.
pub const WARMUP_RUNS: usize = 2;

/// Orientation of the 20 m x 12.5 m plank quad.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurfaceOrientation {
    /// Vertical wall in the XY plane (`at = (x, y, z_offset)`, `up = 0.0`).
    VerticalWall,
    /// Horizontal deck in the XZ plane (`at = (x, 0.0, z)`, `up = 1.0`), exercising 2D `hollow`.
    HorizontalDeck,
}

/// GPU uniform buffer matching the WGSL `SceneUniforms` struct (std140-compatible 16-byte alignment).
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct SceneUniforms {
    /// Column-major 4x4 perspective view-projection matrix.
    pub view_proj: [[f32; 4]; 4],
    /// `(wall_width_m, wall_height_m, wall_z_offset_m, is_horizontal_deck)`
    pub wall_params: [f32; 4],
    /// `wear_color.rgb`, `wear`
    pub wear_color_and_wear: [f32; 4],
    /// `variation`, `grime`, `soak`, `wetness`
    pub surface_scalars: [f32; 4],
    /// `patina_color.rgb`, `patina`
    pub patina_color_and_patina: [f32; 4],
    /// `grain.xy`, `layer_pass_index` (0 = broad/patches/grain/sound, 1 = run/hollow/chips/pixel), `pad`
    pub grain_and_pass: [f32; 4],
    /// Model-space XYZ origin shift in metres (zero for the standard 20 m wall, shifted for ensemble parity).
    pub origin_offset: [f32; 4],
}

impl SceneUniforms {
    /// Builds uniforms for the 20 m x 12.5 m weathered painted oak plank wall at `distance_m`.
    ///
    /// Uses realistic ship-plank `SurfaceTerms` (wear, variation, grime, patina, wetness, wood grain)
    /// so every `rough_noise` call in `surface.wesl` executes on every fragment.
    pub fn for_wall(distance_m: f32, orientation: SurfaceOrientation, layer_pass: u32) -> Self {
        Self::for_wall_shifted(distance_m, orientation, layer_pass, [0.0, 0.0, 0.0])
    }

    /// Same as [`Self::for_wall`] with an extra model-space origin offset in metres.
    pub fn for_wall_shifted(
        distance_m: f32,
        orientation: SurfaceOrientation,
        layer_pass: u32,
        offset_m: [f32; 3],
    ) -> Self {
        let view_proj = perspective_facing_wall(distance_m, orientation);
        let is_deck = match orientation {
            SurfaceOrientation::VerticalWall => 0.0,
            SurfaceOrientation::HorizontalDeck => 1.0,
        };
        Self {
            view_proj,
            wall_params: [WALL_WIDTH_M, WALL_HEIGHT_M, 0.0, is_deck],
            // Weathered painted oak planking (modeled on assets/surfaces/painted + deck).
            wear_color_and_wear: [0.38, 0.27, 0.17, 0.55],
            surface_scalars: [0.28, 0.60, 0.70, 0.55],
            patina_color_and_patina: [0.13, 0.16, 0.10, 0.25],
            grain_and_pass: [1.6, 0.0, layer_pass as f32, 0.0],
            origin_offset: [offset_m[0], offset_m[1], offset_m[2], 0.0],
        }
    }
}

/// Perspective view-projection matrix framing the center `(10.0, 6.25)` of the 20 m x 12.5 m surface
/// from `distance_m` away. At `distance_m == 20.0`, the entire 20 m x 12.5 m surface fills 100% of
/// the 16:10 viewport; at `2.0 m` and `0.3 m`, a `2.0 x 1.25 m` or `0.30 x 0.1875 m` patch fills it.
fn perspective_facing_wall(distance_m: f32, orientation: SurfaceOrientation) -> [[f32; 4]; 4] {
    let tan_half_fovy = (WALL_HEIGHT_M * 0.5) / 20.0; // 0.3125
    let aspect = WALL_WIDTH_M / WALL_HEIGHT_M; // 1.6
    let fy = 1.0 / tan_half_fovy; // 3.2
    let fx = fy / aspect; // 2.0

    let near = 0.05_f32;
    let far = 100.0_f32;
    let a = far / (far - near);
    let b = -(far * near) / (far - near);

    // For VerticalWall: quad sits at (x in [0, 20], y in [0, 12.5], z = 0).
    // Camera is at (10.0, 6.25, distance_m) looking down -Z with +Y up.
    // View coords: vx = x - 10, vy = y - 6.25, vz = z - d  (so -vz = d at z = 0).
    //
    // For HorizontalDeck: quad sits at (x in [0, 20], y = 0, z in [0, 12.5]).
    // Camera is at (10.0, distance_m, 6.25) looking down -Y with +Z up-on-screen.
    // View coords: vx = x - 10, vy = z - 6.25, vz = y - d  (so -vz = d at y = 0).
    let cx = WALL_WIDTH_M * 0.5;
    let cy = WALL_HEIGHT_M * 0.5;
    let d = distance_m;

    match orientation {
        SurfaceOrientation::VerticalWall => {
            [[fx, 0.0, 0.0, 0.0], [0.0, fy, 0.0, 0.0], [0.0, 0.0, -a, -1.0], [-fx * cx, -fy * cy, a * d + b, d]]
        }
        SurfaceOrientation::HorizontalDeck => {
            [[fx, 0.0, 0.0, 0.0], [0.0, 0.0, -a, -1.0], [0.0, fy, 0.0, 0.0], [-fx * cx, -fy * cy, a * d + b, d]]
        }
    }
}
