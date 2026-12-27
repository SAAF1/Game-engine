//! Cubemaps on the CPU: sampling, shrinking, and blurring them the way rough surfaces reflect.

use glam::{Vec3, Vec3Swizzles};
use std::f32::consts::PI;

pub struct Cube {
    pub size: usize,
    /// +x, -x, +y, -y, +z, -z. Cubemaps are left-handed, so their z is the world's -z.
    pub faces: [Vec<Vec3>; 6],
}

/// World direction of a place on a face, both from -1 to 1.
fn direction(face: usize, u: f32, v: f32) -> Vec3 {
    let d = match face {
        0 => Vec3::new(1.0, -v, -u),
        1 => Vec3::new(-1.0, -v, u),
        2 => Vec3::new(u, 1.0, v),
        3 => Vec3::new(u, -1.0, -v),
        4 => Vec3::new(u, -v, 1.0),
        _ => Vec3::new(-u, -v, -1.0),
    };
    Vec3::new(d.x, d.y, -d.z).normalize()
}

fn place(world: Vec3) -> (usize, f32, f32) {
    let d = Vec3::new(world.x, world.y, -world.z);
    let a = d.abs();
    let (face, u, v, m) = if a.x >= a.y && a.x >= a.z {
        if d.x > 0.0 { (0, -d.z, -d.y, a.x) } else { (1, d.z, -d.y, a.x) }
    } else if a.y >= a.z {
        if d.y > 0.0 { (2, d.x, d.z, a.y) } else { (3, d.x, -d.z, a.y) }
    } else if d.z > 0.0 {
        (4, d.x, -d.y, a.z)
    } else {
        (5, -d.x, -d.y, a.z)
    };
    (face, u / m, v / m)
}

impl Cube {
    pub fn from_fn(size: usize, color: impl Fn(Vec3) -> Vec3 + Sync) -> Self {
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
        let faces = std::array::from_fn(|face| {
            let mut pixels = vec![Vec3::ZERO; size * size];
            std::thread::scope(|scope| {
                let rows = size.div_ceil(threads);
                for (part, pixels) in pixels.chunks_mut(rows * size).enumerate() {
                    let color = &color;
                    scope.spawn(move || {
                        for (i, pixel) in pixels.iter_mut().enumerate() {
                            let (x, y) = (i % size, i / size + part * rows);
                            let side = |i: usize| (i as f32 + 0.5) / size as f32 * 2.0 - 1.0;
                            *pixel = color(direction(face, side(x), side(y)));
                        }
                    });
                }
            });
            pixels
        });
        Self { size, faces }
    }

    /// Each pixel with its direction and how much of the sphere it covers.
    pub fn pixels(&self) -> impl Iterator<Item = (Vec3, f32, Vec3)> {
        let side = move |i: usize| (i as f32 + 0.5) / self.size as f32 * 2.0 - 1.0;
        self.faces.iter().enumerate().flat_map(move |(face, pixels)| {
            pixels.iter().enumerate().map(move |(i, color)| {
                let (u, v) = (side(i % self.size), side(i / self.size));
                let area = 4.0 / (self.size * self.size) as f32 / (1.0 + u * u + v * v).powf(1.5);
                (direction(face, u, v), area, *color)
            })
        })
    }

    pub fn half(&self) -> Self {
        let size = self.size / 2;
        let faces = std::array::from_fn(|face| {
            let old = &self.faces[face];
            let at = |x: usize, y: usize| old[y * self.size + x];
            let mix = |i: usize| {
                let (x, y) = (i % size * 2, i / size * 2);
                (at(x, y) + at(x + 1, y) + at(x, y + 1) + at(x + 1, y + 1)) / 4.0
            };
            (0..size * size).map(mix).collect()
        });
        Self { size, faces }
    }

    /// This cube and its halves, down to one pixel.
    pub fn levels(self) -> Vec<Self> {
        let mut all = vec![self];
        while all[all.len() - 1].size > 1 {
            all.push(all[all.len() - 1].half());
        }
        all
    }

    /// Blends the four nearest pixels of one face.
    pub fn sample(&self, world: Vec3) -> Vec3 {
        let (face, u, v) = place(world);
        let last = self.size as f32 - 1.0;
        let at = |v: f32| ((v + 1.0) / 2.0 * self.size as f32 - 0.5).clamp(0.0, last);
        let (x, y) = (at(u), at(v));
        let (x0, y0) = (x as usize, y as usize);
        let (x1, y1) = ((x0 + 1).min(self.size - 1), (y0 + 1).min(self.size - 1));
        let pixel = |x: usize, y: usize| self.faces[face][y * self.size + x];
        let (fx, fy) = (x.fract(), y.fract());
        pixel(x0, y0).lerp(pixel(x1, y0), fx).lerp(pixel(x0, y1).lerp(pixel(x1, y1), fx), fy)
    }

    /// The light a matte surface gathers from each direction, divided by pi.
    pub fn diffuse(&self, size: usize) -> Self {
        let lights: Vec<_> = self.pixels().collect();
        Self::from_fn(size, |normal| {
            let light: Vec3 = lights.iter().map(|(d, area, c)| *c * area * d.dot(normal).max(0.0)).sum();
            light / PI
        })
    }
}

/// What surfaces of rising roughness reflect, as Bevy expects: level `i` of `n` is for the perceptual
/// roughness `i / (n - 1)`. `levels` come from [`Cube::levels`].
pub fn reflections(levels: &[Cube]) -> Vec<Cube> {
    let last = levels.len() - 1;
    let one = |i: usize| {
        let size = levels[i].size;
        let alpha = (i as f32 / last as f32).powi(2);
        if i == 0 {
            return Cube::from_fn(size, |d| levels[0].sample(d));
        }
        const SAMPLES: usize = 512;
        // Half vectors around the normal, spread as GGX reflects.
        let half: Vec<Vec3> = (0..SAMPLES)
            .map(|i| {
                let turn = 2.0 * PI * (i as f32 * 0.618_034).fract();
                let share = (i as f32 + 0.5) / SAMPLES as f32;
                let cos2 = (1.0 - share) / (1.0 + (alpha * alpha - 1.0) * share);
                let sin = (1.0 - cos2).max(0.0).sqrt();
                Vec3::new(sin * turn.cos(), sin * turn.sin(), cos2.sqrt())
            })
            .collect();
        let pixel = 4.0 * PI / (6 * levels[0].size * levels[0].size) as f32;
        Cube::from_fn(size, |normal| {
            let (side, up) = normal.any_orthonormal_pair();
            let (mut sum, mut weight) = (Vec3::ZERO, 0.0);
            for h in &half {
                // Seen from straight above, so the view is the normal.
                let light = Vec3::new(2.0 * h.z * h.x, 2.0 * h.z * h.y, 2.0 * h.z * h.z - 1.0);
                if light.z <= 0.0 {
                    continue;
                }
                // Blurrier levels where samples are far apart, against speckles.
                let d = h.z * h.z * (alpha * alpha - 1.0) + 1.0;
                let density = alpha * alpha / (PI * d * d) / 4.0;
                let level = 0.5 * (1.0 / (SAMPLES as f32 * density) / pixel).log2() + 1.0;
                let level = (level.max(0.0) as usize).min(last);
                sum += levels[level].sample(side * light.x + up * light.y + normal * light.z) * light.z;
                weight += light.z;
            }
            sum / weight
        })
    };
    (0..levels.len()).map(one).collect()
}

/// Radians to the right of straight ahead (-z), and radians above the horizon.
pub fn bearing_and_height(d: Vec3) -> (f32, f32) {
    (d.x.atan2(-d.z), d.y.atan2(d.xz().length()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directions_and_places_match() {
        for face in 0..6 {
            for (u, v) in [(0.3, -0.6), (-0.9, 0.2), (0.0, 0.0)] {
                let (f, u2, v2) = place(direction(face, u, v));
                assert_eq!(f, face);
                assert!((u - u2).abs() < 1e-5 && (v - v2).abs() < 1e-5);
            }
        }
        let cube = Cube::from_fn(16, |d| d);
        assert!(cube.pixels().all(|(d, _, c)| d.distance(c) < 1e-6));
        let sphere: f32 = cube.pixels().map(|p| p.1).sum();
        assert!((sphere / (4.0 * PI) - 1.0).abs() < 0.01);
    }

    #[test]
    fn an_even_sky_stays_even() {
        let levels = Cube::from_fn(32, |_| Vec3::ONE).levels();
        for level in reflections(&levels).iter().chain([&levels[2].diffuse(4)]) {
            assert!(level.pixels().all(|(_, _, c)| c.distance(Vec3::ONE) < 0.02), "at {}", level.size);
        }
    }

    #[test]
    fn rougher_surfaces_blur_more() {
        let sky = Cube::from_fn(64, |d| if d.y > 0.95 { Vec3::splat(20.0) } else { Vec3::ZERO });
        let up: Vec<f32> = reflections(&sky.levels()).iter().map(|l| l.sample(Vec3::Y).x).collect();
        // The last level is a single pixel per face, too coarse to compare.
        assert!(up[..6].windows(2).all(|w| w[1] < w[0]), "{up:?}");
        assert!(up[0] > 19.0 && up[6] < 4.0, "{up:?}");
    }
}
