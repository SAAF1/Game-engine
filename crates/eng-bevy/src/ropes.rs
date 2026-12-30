//! Ropes, drawn in the curve they hang in. Physics only knows their two ends and how long they are.

use crate::scene::{CurrentFrame, Origin, to_render};
use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    platform::collections::{HashMap, HashSet},
    prelude::*,
};
use eng_core::{DVec3, Pose};
use eng_physics::JointKind;
use eng_sim::Name;

/// Half as thick as a rope is drawn, metres. Scenarios don't say yet.
const RADIUS: f32 = 0.015;
const PIECES: usize = 32;
const SIDES: usize = 8;
/// A rope is drawn anew when one end moved this far as seen from the other, metres.
const MOVED: f64 = 1e-4;

/// Points along a rope of this length that hangs from zero to `to`. Straight if it is tight.
pub fn curve(to: DVec3, length: f64, pieces: usize) -> Vec<DVec3> {
    let flat = DVec3::new(to.x, 0.0, to.z);
    let wide = flat.length();
    // How long it would be if both ends were equally high, squared.
    let level = (length - to.y) * (length + to.y);
    if length <= to.length() || level <= wide * wide {
        return (0..=pieces).map(|i| to * (i as f64 / pieces as f64)).collect();
    }
    if wide < 1e-6 * length {
        // The formula below would divide by zero. It goes straight down and up again.
        let lowest = 0.5 * (length - to.y);
        let up = |s: f64| (s - lowest).abs() - lowest;
        return along(length, lowest, pieces).map(|s| flat * (s / length) + DVec3::Y * up(s)).collect();
    }
    // It is `size * cosh(x / size)`. The ends are `half` to both sides of `middle`, counted in sizes.
    let half = half_width(level.sqrt() / wide);
    let size = wide / (2.0 * half);
    let first = ((to.y / length).atanh() - half).sinh();
    let place = |s: f64| {
        let here = first + s / size;
        let aside = size * (here.asinh() - first.asinh());
        // The difference of two heights above the lowest place, written so that it is also exact for one nearly tight.
        let up = s * (here + first) / (here.hypot(1.0) + first.hypot(1.0));
        flat * (aside / wide) + DVec3::Y * up
    };
    along(length, -first * size, pieces).map(place).collect()
}

/// Evenly spread, but one of them is the lowest place, so that a sharp bend there isn't cut off.
fn along(length: f64, lowest: f64, pieces: usize) -> impl Iterator<Item = f64> {
    let piece = length / pieces as f64;
    let nearest = (lowest / piece).round();
    (0..=pieces).map(move |i| if i > 0 && i < pieces && i as f64 == nearest { lowest } else { i as f64 * piece })
}

/// The `x` for which `sinh(x) / x` is this ratio above 1.
fn half_width(ratio: f64) -> f64 {
    // Both guesses are too big, and from there Newton's way never goes past it.
    let guess = (6.0 * (ratio - 1.0)).sqrt();
    let mut x = if ratio < 3.0 { guess } else { guess.min(2.0 * (2.0 * ratio).ln()) };
    for _ in 0..50 {
        let next = x - (x.sinh() - ratio * x) / (x.cosh() - ratio);
        if next.is_nan() || next >= x {
            break;
        }
        x = next;
    }
    x
}

/// A round rope along these points.
fn tube(points: &[DVec3]) -> Mesh {
    let points: Vec<Vec3> = points.iter().map(|p| p.as_vec3()).collect();
    let last = points.len() - 1;
    // It hangs in one upright plane, so what points out of that is square to it everywhere.
    let whole = points[last] - points[0];
    let side = Vec3::new(-whole.z, 0.0, whole.x).try_normalize().unwrap_or(Vec3::X);
    let (mut places, mut normals, mut uvs) = (Vec::new(), Vec::new(), Vec::new());
    for (i, point) in points.iter().enumerate() {
        let way =
            (points[(i + 1).min(last)] - points[i.saturating_sub(1)]).try_normalize().unwrap_or(side.cross(Vec3::Y));
        let over = side.cross(way);
        for k in 0..=SIDES {
            let part = k as f32 / SIDES as f32;
            let (sin, cos) = (part * std::f32::consts::TAU).sin_cos();
            let normal = side * cos + over * sin;
            places.push(*point + normal * RADIUS);
            normals.push(normal);
            uvs.push([part, i as f32 / last as f32]);
        }
    }
    let ring = SIDES as u32 + 1;
    let quads = (0..last as u32).flat_map(|i| (0..SIDES as u32).map(move |k| i * ring + k));
    let corners = quads.flat_map(|a| [a, a + 1, a + ring, a + 1, a + ring + 1, a + ring]);
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_indices(Indices::U32(corners.collect()))
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, places)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
}

/// A rope that is drawn.
struct Drawn {
    entity: Entity,
    mesh: Handle<Mesh>,
    to: DVec3,
    length: f64,
}

#[derive(Resource, Default)]
pub(crate) struct Ropes {
    drawn: HashMap<Name, Drawn>,
    /// Made with the first rope.
    look: Option<Handle<StandardMaterial>>,
}

/// Every rope of the frame, from where its ends are now. One that broke or was taken off is gone.
pub(crate) fn place_ropes(
    mut commands: Commands,
    (frame, origin): (Res<CurrentFrame>, Res<Origin>),
    mut ropes: ResMut<Ropes>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let frame = &frame.0;
    let ropes = &mut *ropes;
    let length = |kind: &JointKind| if let JointKind::Rope { longest, .. } = kind { Some(*longest) } else { None };
    let there: Vec<_> = frame.joints.iter().filter_map(|tied| Some((tied, length(&tied.kind)?))).collect();
    let names: HashSet<Name> = there.iter().map(|(tied, _)| tied.name).collect();
    ropes.drawn.retain(|name, rope| {
        let stays = names.contains(name);
        if !stays {
            commands.entity(rope.entity).despawn();
        }
        stays
    });
    if there.is_empty() {
        return;
    }
    let things: HashMap<Name, Pose> = frame.names.iter().copied().zip(frame.objects.iter().map(|o| o.value)).collect();
    for (tied, length) in there {
        let end = |(thing, place): &(Name, Pose)| Some(things.get(thing)?.point_to_world(place.position));
        let (Some(from), Some(to)) = (end(&tied.ends[0]), end(&tied.ends[1])) else { continue };
        let at = Transform::from_translation(to_render(from, &origin));
        let to = to - from;
        if let Some(rope) = ropes.drawn.get_mut(&tied.name) {
            commands.entity(rope.entity).insert(at);
            if rope.length != length || rope.to.distance(to) > MOVED {
                (rope.to, rope.length) = (to, length);
                // It may have been taken away on purpose.
                let _ = meshes.insert(&rope.mesh, tube(&curve(to, length, PIECES)));
            }
            continue;
        }
        let look = ropes.look.get_or_insert_with(|| {
            let base_color = Color::srgb(0.8, 0.71, 0.52);
            materials.add(StandardMaterial { base_color, perceptual_roughness: 0.95, ..default() })
        });
        let mesh = meshes.add(tube(&curve(to, length, PIECES)));
        let entity = commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(look.clone()), at)).id();
        ropes.drawn.insert(tied.name, Drawn { entity, mesh, to, length });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn long(points: &[DVec3]) -> f64 {
        points.windows(2).map(|two| two[0].distance(two[1])).sum()
    }

    /// How high a rope hangs `x` metres along the ground, worked out another way than [`curve`] does: the
    /// pull along the ground is searched for by halving, and then its height is read off the known formula.
    fn exact(to: DVec3, length: f64, x: f64) -> f64 {
        let wide = DVec3::new(to.x, 0.0, to.z).length();
        let level = (length * length - to.y * to.y).sqrt();
        let (mut low, mut high) = (1e-3 * wide, 1e6 * wide);
        for _ in 0..200 {
            let size = 0.5 * (low + high);
            if 2.0 * size * (wide / (2.0 * size)).sinh() > level { low = size } else { high = size }
        }
        let size = low;
        let lowest = 0.5 * wide - size * (to.y / level).asinh();
        size * (((x - lowest) / size).cosh() - (lowest / size).cosh())
    }

    #[test]
    fn it_hangs_like_a_rope() {
        for steep in [0.0_f64, 45.0, -45.0, 80.0] {
            for spare in [1.0001, 1.02, 1.5, 3.0] {
                let (sin, cos) = steep.to_radians().sin_cos();
                let to = DVec3::new(cos * 0.6, sin, cos * 0.8) * 5.0;
                let length = 5.0 * spare;
                let points = curve(to, length, PIECES);
                let what = format!("at {steep} degrees, {spare} times as long as it must be");
                assert!(points.iter().all(|p| p.is_finite()), "{what}: {points:?}");
                assert!(points[0].length() < 1e-9 && points[PIECES].distance(to) < 1e-6, "{what}: {points:?}");
                assert!((long(&points) / length - 1.0).abs() < 0.01, "{what}: {} m long", long(&points));
                for p in &points {
                    let height = exact(to, length, DVec3::new(p.x, 0.0, p.z).length());
                    assert!((p.y - height).abs() < 0.02 * length, "{what}: {} instead of {height}", p.y);
                }
            }
        }
    }

    #[test]
    fn one_place_above_the_other() {
        for aside in [0.0, 1e-12, 1e-7, 1e-5, 1e-3] {
            for height in [2.0, 0.0, -2.0] {
                let to = DVec3::new(aside, height, 0.0);
                let points = curve(to, 4.0, PIECES);
                assert!(points.iter().all(|p| p.is_finite()), "{points:?}");
                assert!(points[PIECES].distance(to) < 1e-6);
                let lowest = points.iter().map(|p| p.y).fold(f64::MAX, f64::min);
                assert!((lowest + 0.5 * (4.0 - height)).abs() < 0.01, "{aside} m aside and {height} m up: {lowest}");
            }
        }
    }

    #[test]
    fn a_tight_one_is_straight() {
        for to in
            [DVec3::new(3.0, 0.0, 4.0), DVec3::new(3.0, 3.0, 0.0), DVec3::Y * 5.0, DVec3::NEG_Y * 5.0, DVec3::ZERO]
        {
            // As long as the way, too short because it is stretched, and as much too long as rounding makes it.
            for length in [to.length(), 0.97 * to.length(), to.length() * (1.0 + 1e-9)] {
                for (i, p) in curve(to, length, PIECES).iter().enumerate() {
                    let straight = to * (i as f64 / PIECES as f64);
                    assert!(p.distance(straight) < 1e-3, "{to} with {length} m: {p} instead of {straight}");
                }
            }
        }
    }
}
