//! Whether walls are tight. A model with a gap between two planks lets in light, smoke and fog, each in its own way, and
//! none of them says where it came from.

use crate::{Lit, all, anywhere, bvh::Bvh, point};
use glam::Vec3;

/// Metres. Wider ones are meant to be there: windows, hatches, gun ports.
const WIDEST: f32 = 0.08;
/// Metres. Both sides of a crack are this close to where a ray leaves the room.
const NEAR: f32 = 0.5;
const FAR: f32 = 1e4;
/// Places that see more of the sky than this aren't shut in: corners beside a hull, porches.
const OPEN: f32 = 0.25;

/// A gap in a wall that is too narrow for a window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crack {
    pub at: Vec3,
    /// How many rays found their way out within half a metre of it.
    pub rays: usize,
}

/// Looks around from every place, `rays` times each, and finds out where that leads outdoors through a crack. The worst
/// come first.
pub(crate) fn cracks(bvh: &Bvh, lit: &Lit, places: &[Vec3], rays: usize) -> Vec<Crack> {
    let found = all(places.len(), |i| {
        let from = places[i];
        let ways = (0..rays).map(|ray| anywhere(point(ray, i)));
        let out: Vec<Vec3> = ways.filter(|way| !bvh.blocked(from, *way, FAR)).collect();
        if out.len() as f32 > OPEN * rays as f32 {
            return Vec::new();
        }
        out.into_iter().filter_map(|way| crack(bvh, lit, from, way)).collect()
    });
    let mut cracks: Vec<Crack> = Vec::new();
    for at in found.into_iter().flatten() {
        match cracks.iter_mut().find(|crack| crack.at.distance(at) < 0.5) {
            Some(crack) => crack.rays += 1,
            None => cracks.push(Crack { at, rays: 1 }),
        }
    }
    cracks.sort_by_key(|crack| std::cmp::Reverse(crack.rays));
    cracks
}

/// Where a ray that gets out squeezes between two sides that are close together.
fn crack(bvh: &Bvh, lit: &Lit, from: Vec3, way: Vec3) -> Option<Vec3> {
    let step = lit.fine.x * 0.5;
    let reach = lit.labels.as_vec3().length() * lit.fine.x;
    let steps = (reach / step) as usize;
    let out = (1..steps).map(|i| i as f32 * step).find(|far| lit.room_of(from + way * *far).is_none())?;
    let stopped = |aside: Vec3| bvh.hit(from + aside, way, out + NEAR).is_some_and(|hit| hit.distance > out - NEAR);
    let asides = asides(way);
    let narrow = |at: Vec3| (0..4).any(|i| stopped(at + asides[i]) && stopped(at + asides[i + 4]));
    // In the corner of a window it is narrow too, but a step away from there it isn't.
    let wide = || asides.iter().any(|aside| !stopped(*aside * 2.0) && !narrow(*aside * 2.0));
    (narrow(Vec3::ZERO) && !wide()).then(|| from + way * out)
}

/// All around a ray, half as far from it as the widest crack is wide. Opposite ones are four apart.
fn asides(way: Vec3) -> [Vec3; 8] {
    let (side, up) = way.any_orthonormal_pair();
    std::array::from_fn(|i| {
        let (sin, cos) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
        (side * cos + up * sin) * (WIDEST * 0.5)
    })
}

/// Whether what shines from `way` can only get to a spot on a wall through a crack.
pub(crate) fn squeezes(bvh: &Bvh, (at, normal): (Vec3, Vec3), way: Vec3) -> bool {
    let from = at + normal * normal.dot(way).signum() * 1e-3;
    if bvh.blocked(from, way, FAR) {
        return false;
    }
    let stopped = asides(way).map(|aside| bvh.blocked(from + aside, way, FAR));
    (0..4).any(|i| stopped[i] && stopped[i + 4])
}
