//! The water's meshes. The shader places their corners, so the vertices only hold which corner they are.
//!
//! **The sea** is made of rings around the camera, cut into sectors. It always has the same number of
//! triangles. The rings are fixed, spaced so that the error grows with distance about as fast as things
//! get smaller. The sectors follow the zoom: most of them lie inside the view, however narrow it is.
//!
//! **A patch** is a fine rectangle around a ship. A hull sits on the exact waves, so wrong water shows
//! there first. The sea leaves the rectangle out, and the patch's edge follows the sea's own coarse
//! triangles, so the two meet without a gap.

use super::sea::Swell;
use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    render::render_resource::ShaderType,
};
use std::f32::consts::{PI, TAU};

/// `RINGS` must be a multiple of 8, and the length of the radii in the shader is a quarter of it.
pub const RINGS: usize = 320;
pub const SECTORS: u32 = 176;
/// The share of the sectors that lies inside the view.
const IN_VIEW: f32 = 0.875;
/// Beyond the horizon for any camera up to 100 m high.
const EDGE: f32 = 40_000.0;
/// Close by, the surface may be off by this much, in metres. Gate 5 allows 0.05.
const NEAR_ERROR: f32 = 0.033;
/// From here on, in metres, the error may grow with distance.
const NEAR: f32 = 160.0;

/// Cells of a patch, along and across the ship.
pub const PATCH_CELLS: UVec2 = UVec2::new(96, 40);
/// Cells along one side of a square. The same number is in the shader.
pub const SQUARE_CELLS: u32 = 44;
/// How far a patch reaches beyond the hull, in metres. Behind it is the start of the wake.
pub const PATCH_SIDE: f32 = 10.0;
pub const PATCH_BEHIND: f32 = 25.0;

/// Where the sea's corners are for one view.
#[derive(ShaderType, Clone, Copy, Debug)]
pub struct Rings {
    /// Distance of each ring from the camera, four to a vector because uniforms are packed that way.
    pub radii: [Vec4; RINGS / 4],
    /// Under the camera, undisturbed, in Bevy's space.
    pub center: Vec2,
    /// Direction of the middle of the view, as an angle from +x towards +z.
    pub middle: f32,
    /// How far the view reaches to either side of `middle`.
    pub half_width: f32,
    pub rings: u32,
    pub sectors: u32,
}

/// What the camera sees, as far as the water cares.
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub eye: Vec3,
    /// Bevy's height of the sea's middle level.
    pub sea_level: f32,
    /// Directions through the corners of the picture and the middles of its edges, and straight ahead.
    pub rays: [Vec3; 9],
    /// Whether the point straight below or above the camera is in the picture.
    pub sees_pole: bool,
    /// Angle covered by one pixel in the middle of a picture with 1080 lines.
    pub pixel: f32,
    /// How high the shore's own waves may stand over the sea's middle level, if there is a shore.
    pub shore_waves: f32,
}

impl View {
    pub fn new(place: &Transform, lens: &Projection, sea_level: f32) -> Self {
        let clip = lens.get_clip_from_view();
        let (x, y) = (1.0 / clip.x_axis.x, 1.0 / clip.y_axis.y);
        let ray = |right: f32, up: f32| (place.rotation * Vec3::new(right * x, up * y, -1.0)).normalize();
        let rays = [
            ray(0.0, 0.0),
            ray(-1.0, -1.0),
            ray(0.0, -1.0),
            ray(1.0, -1.0),
            ray(1.0, 0.0),
            ray(1.0, 1.0),
            ray(0.0, 1.0),
            ray(-1.0, 1.0),
            ray(-1.0, 0.0),
        ];
        let sees_pole = [Vec3::Y, Vec3::NEG_Y].iter().any(|pole| {
            let v = place.rotation.inverse() * *pole;
            v.z < 0.0 && v.x.abs() <= -v.z * x && v.y.abs() <= -v.z * y
        });
        Self { eye: place.translation, sea_level, rays, sees_pole, pixel: 2.0 * y / 1080.0, shore_waves: 0.0 }
    }

    /// How steeply the steepest and the flattest ray in the picture fall towards the pole on this side: metres down,
    /// or up if `pole` is 1, for each metre along the water.
    pub fn falls(&self, pole: f32) -> [f32; 2] {
        let fall = |ray: Vec3| pole * ray.y / ray.xz().length().max(1e-6);
        if self.sees_pole && self.rays[0].y * pole > 0.0 {
            return [f32::INFINITY, self.rays.into_iter().map(fall).fold(f32::MAX, f32::min)];
        }
        let corners = [1, 3, 5, 7].map(|i| self.rays[i]);
        let (mut steepest, mut flattest) = (f32::MIN, f32::MAX);
        for (i, corner) in corners.into_iter().enumerate() {
            // Along an edge, rays are `a + s * b`, with `s` from -1 to 1. The one closest to the pole can lie
            // anywhere between the corners, if the camera is rolled.
            let next = corners[(i + 1) % 4];
            let (a, b) = ((corner + next) / 2.0, (next - corner) / 2.0);
            let (above, below) = (b.y * a.dot(a) - a.y * a.dot(b), a.y * b.dot(b) - b.y * a.dot(b));
            let closest = if below == 0.0 { 0.0 } else { (above / below).clamp(-1.0, 1.0) };
            for ray in [corner, a + closest * b] {
                steepest = steepest.max(fall(ray));
                flattest = flattest.min(fall(ray));
            }
        }
        [steepest, flattest]
    }

    /// Whether the lens is so narrow that these rings can't be right to a pixel. The normal lens has 50 degrees.
    pub fn traced(&self) -> bool {
        self.narrower_than(45.0)
    }

    /// Whether the lens is so narrow that a windy sea needs a finer mesh, for limits that count in pixels.
    pub fn spyglass(&self) -> bool {
        self.narrower_than(20.0)
    }

    fn narrower_than(&self, degrees: f32) -> bool {
        self.pixel < 2.0 * (degrees.to_radians() / 2.0).tan() / 1080.0
    }
}

impl Rings {
    /// `radii` come from [`radii`].
    pub fn new(view: &View, radii: &[Vec4; RINGS / 4]) -> Self {
        let angle = |ray: Vec3| ray.z.atan2(ray.x);
        let middle = angle(view.rays[0]);
        let widest = if view.sees_pole {
            PI
        } else {
            let away = |ray: &Vec3| (angle(*ray) - middle + PI).rem_euclid(TAU) - PI;
            view.rays.iter().map(|ray| away(ray).abs()).fold(0.0, f32::max)
        };
        // A little more than the view, because waves move the water sideways.
        let half_width = (widest * 1.05 + 0.01).min(IN_VIEW * PI);

        Self { radii: *radii, center: view.eye.xz(), middle, half_width, rings: RINGS as u32, sectors: SECTORS }
    }
}

/// Distance of each ring from the camera, four to a vector. Each step makes at most [`NEAR_ERROR`] close by, and
/// an error that grows evenly with distance far away, so it is about the same size everywhere in a picture.
/// How large it is follows from the number of rings.
///
/// Only the sea counts here. When the rings also followed the camera's height and tilt, all of them moved with
/// every small motion of the camera, and distant water visibly twitched.
pub fn radii(swell: &Swell) -> [Vec4; RINGS / 4] {
    // Size of a step at distance `d`, if the error may grow by `growth` for each metre.
    let step = |d: f32, growth: f32| {
        let error = (0.004 + 1.6 * growth * d).min(NEAR_ERROR) + growth * (d - NEAR).max(0.0);
        // A straight edge of length `e` misses a wave by up to `e² * bend / 8`.
        let exact = (8.0 * error / swell.bend.max(1e-4)).sqrt();
        // Nothing is left to draw once whole waves are smaller than that error.
        let flat = 1.0 + (error / swell.height.max(0.05)).powi(2);
        exact * flat
    };
    const SAMPLES: usize = 256;
    let distances: [f32; SAMPLES + 1] =
        std::array::from_fn(|i| EDGE * ((i as f32 / SAMPLES as f32 * 10.0).exp() - 1.0) / (10f32.exp() - 1.0));
    // How many steps it takes to reach each of those distances.
    let steps = |growth: f32| {
        let mut steps = [0.0; SAMPLES + 1];
        for i in 1..=SAMPLES {
            let (from, to) = (distances[i - 1], distances[i]);
            steps[i] = steps[i - 1] + (to - from) / step((from + to) / 2.0, growth);
        }
        steps
    };
    let (mut fine, mut coarse) = (1e-6_f32, 1.0_f32);
    for _ in 0..24 {
        let middle = (fine * coarse).sqrt();
        if steps(middle)[SAMPLES] > (RINGS - 1) as f32 { fine = middle } else { coarse = middle }
    }
    let steps = steps(coarse);
    let mut at = 0;
    let radii: [f32; RINGS] = std::array::from_fn(|ring| {
        let wanted = steps[SAMPLES] * ring.min(RINGS - 1) as f32 / (RINGS - 1) as f32;
        while at + 1 < SAMPLES && steps[at + 1] < wanted {
            at += 1;
        }
        let share = ((wanted - steps[at]) / (steps[at + 1] - steps[at])).clamp(0.0, 1.0);
        distances[at] + (distances[at + 1] - distances[at]) * share
    });
    std::array::from_fn(|i| Vec4::from_slice(&radii[i * 4..i * 4 + 4]))
}

/// How many cells wide the strips of [`corner_mesh`] are. A graphics card remembers at least the last 16 points or so.
/// In whole rings of hundreds it has forgotten each when the next ring asks for it, and works nearly all of them out
/// twice.
pub const STRIP: u32 = 8;

/// Vertices are (spoke, 0, ring). For [`super::corners`]. Fewer than two of either have no triangle between them.
/// The triangles come in strips this many cells wide, which lie beside each other.
pub fn corner_mesh(rings: u32, spokes: u32, strip: u32) -> Mesh {
    let places = (0..rings).flat_map(|ring| (0..spokes).map(move |s| [s as f32, 0.0, ring as f32]));
    let vertex = |ring: u32, spoke: u32| ring * spokes + spoke;
    // One less than none would be four billion, and more memory than any machine has.
    let (across, along) = (spokes.saturating_sub(1), rings.saturating_sub(1));
    let strips = (0..across).step_by(strip.max(1) as usize).map(|from| from..across.min(from.saturating_add(strip)));
    let cells = strips.flat_map(|strip| (0..along).flat_map(move |ring| strip.clone().map(move |s| (ring, s))));
    // Each from the eye outwards, so that water behind a crest is hidden before its pixels are worked out.
    let indices = cells.flat_map(|(ring, s)| {
        let (a, b) = (vertex(ring, s), vertex(ring, s + 1));
        let (c, d) = (vertex(ring + 1, s), vertex(ring + 1, s + 1));
        [a, b, d, a, d, c]
    });
    mesh(places.collect(), indices.collect())
}

/// Vertices are (sector, 0, ring).
pub fn sea_mesh() -> Mesh {
    let (rings, sectors) = (RINGS as u32, SECTORS);
    let corners = (0..rings).flat_map(|ring| (0..sectors).map(move |s| [s as f32, 0.0, ring as f32]));
    let vertex = |ring: u32, sector: u32| ring * sectors + sector % sectors;
    let mut indices = Vec::new();
    for ring in 0..rings - 1 {
        for s in 0..sectors {
            // The shader splits cells the same way in `sea_surface`.
            let (a, b) = (vertex(ring, s), vertex(ring, s + 1));
            let (c, d) = (vertex(ring + 1, s), vertex(ring + 1, s + 1));
            // The first ring is a single point.
            if ring > 0 {
                indices.extend([a, b, d]);
            }
            indices.extend([a, d, c]);
        }
    }
    mesh(corners.collect(), indices)
}

/// Vertices are (across, 0, along), from 0 to 1.
pub fn patch_mesh() -> Mesh {
    flat_mesh(PATCH_CELLS.x, PATCH_CELLS.y)
}

fn flat_mesh(along: u32, across: u32) -> Mesh {
    let corners = (0..=along)
        .flat_map(|z| (0..=across).map(move |x| [x as f32 / across as f32, 0.0, z as f32 / along as f32]))
        .collect();
    let vertex = |x: u32, z: u32| z * (across + 1) + x;
    let indices = (0..along)
        .flat_map(|z| (0..across).map(move |x| (x, z)))
        .flat_map(|(x, z)| {
            let (a, b, c, d) = (vertex(x, z), vertex(x + 1, z), vertex(x, z + 1), vertex(x + 1, z + 1));
            [a, c, d, a, d, b]
        })
        .collect();
    mesh(corners, indices)
}

/// For [`super::once`]. The shader stretches it over the whole picture.
pub fn one_triangle() -> Mesh {
    mesh(vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]], vec![0, 1, 2])
}

/// A square of [`super::breaker`], from 0 to 1.
pub fn square_mesh() -> Mesh {
    flat_mesh(SQUARE_CELLS, SQUARE_CELLS)
}

fn mesh(corners: Vec<[f32; 3]>, indices: Vec<u32>) -> Mesh {
    let normals = vec![[0.0, 1.0, 0.0]; corners.len()];
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, corners)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_indices(Indices::U32(indices))
}

#[cfg(test)]
mod tests {
    use super::*;
    use eng_ocean::SeaState;

    /// On a Mac this once filled 43 GB before it was stopped.
    #[test]
    fn a_mesh_without_corners_is_empty() {
        for (rings, spokes, triangles) in [(0, 0, 0), (0, 5, 0), (1, 5, 0), (5, 1, 0), (2, 2, 2), (3, 5, 16)] {
            for strip in [STRIP, u32::MAX] {
                let mesh = corner_mesh(rings, spokes, strip);
                assert_eq!(mesh.indices().unwrap().len(), triangles * 3, "{rings} by {spokes}");
            }
        }
    }

    #[test]
    fn strips_have_the_triangles_of_whole_rings() {
        let [strips, rings] = [STRIP, u32::MAX].map(|strip| {
            let mesh = corner_mesh(30, 45, strip);
            let corners: Vec<usize> = mesh.indices().unwrap().iter().collect();
            corners.chunks_exact(3).map(<[usize]>::to_vec).collect::<Vec<_>>()
        });
        assert_ne!(strips, rings);
        let sorted = |mut triangles: Vec<Vec<usize>>| {
            triangles.sort();
            triangles
        };
        assert_eq!(sorted(strips), sorted(rings));
    }

    fn view(fov_deg: f32, look: Vec3) -> View {
        let lens = Projection::Perspective(PerspectiveProjection { fov: fov_deg.to_radians(), ..default() });
        let place = Transform::from_xyz(0.0, 15.0, 0.0).looking_to(look, Vec3::Y);
        View::new(&place, &lens, 0.0)
    }

    fn swell() -> Swell {
        Swell::new(&SeaState::from_ron(include_str!("../../../../scenarios/m1.sea.ron")).unwrap())
    }

    #[test]
    fn triangles_stay_far_below_the_low_budget() {
        let count = |mesh: Mesh| mesh.indices().unwrap().len() / 3;
        let (sea, patch) = (count(sea_mesh()), count(patch_mesh()));
        println!("sea {sea} triangles, each patch {patch}");
        assert!(sea < 120_000 && patch < 8_000, "{sea}, {patch}");
    }

    #[test]
    fn rings_grow_outwards_and_reach_the_horizon() {
        for (fov, look) in [(50.0, Vec3::new(0.0, -0.1, -1.0)), (5.0, Vec3::NEG_Z), (60.0, Vec3::new(0.01, -1.0, 0.0))]
        {
            for swell in [swell(), Swell::new(&SeaState::default())] {
                let rings = Rings::new(&view(fov, look), &radii(&swell));
                let radii: Vec<f32> = rings.radii.iter().flat_map(|r| r.to_array()).collect();
                assert_eq!(radii[0], 0.0);
                assert!(radii.windows(2).all(|r| r[0] < r[1]), "{radii:?}");
                assert!((radii[RINGS - 1] - EDGE).abs() < 1.0);
            }
        }
    }

    /// Everything the shader places the sea with, as numbers.
    fn placed(height: f32, tilt: f32) -> ([Vec4; RINGS / 4], [f32; 4]) {
        let lens = Projection::Perspective(PerspectiveProjection { fov: 0.09, ..default() });
        let place = Transform::from_xyz(3.0, height, -4.0).looking_to(Vec3::new(0.2, tilt, -1.0), Vec3::Y);
        let rings = Rings::new(&View::new(&place, &lens, 0.0), &radii(&swell()));
        (rings.radii, [rings.center.x, rings.center.y, rings.middle, rings.half_width])
    }

    #[test]
    fn the_mesh_ignores_height() {
        for height in [-1.0, 2.0, 14.9, 15.0001, 40.0] {
            assert_eq!(placed(15.0, -0.02), placed(height, -0.02), "height {height}");
        }
    }

    #[test]
    fn sectors_follow_the_view() {
        let width = |fov, look| Rings::new(&view(fov, look), &radii(&swell())).half_width;
        assert!(width(5.0, Vec3::NEG_Z) < 0.1);
        assert!((0.4..0.6).contains(&width(50.0, Vec3::NEG_Z)));
        assert_eq!(width(50.0, Vec3::new(0.01, -1.0, 0.0)), IN_VIEW * PI, "looking down shows every direction");
    }
}
